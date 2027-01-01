/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The bytes of one media file. Only the part near the readers stays in memory.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use servo_media_demux::decoder_error::{DecoderError, DecoderErrorCategory, DecoderErrorOr};
use servo_media_demux::media_stream::{
    Availability, AvailableRangesChangeObserver, ByteRange, MediaStream, MediaStreamCursor,
    MediaStreamCursorControl, ReadBlocked, ReadBlockedChangeHandler, StreamSeekMode,
};

use crate::lock;

const BLOCK_SIZE: u64 = 256 * 1024;
/// A file up to this size stays in memory as a whole.
const SMALL_FILE_SIZE: u64 = 8 * 1024 * 1024;
const WINDOW_BEHIND: u64 = 1024 * 1024;
const WINDOW_AHEAD: u64 = 8 * 1024 * 1024;
/// Before the first play, this is sufficient for the headers and the first picture.
const WINDOW_AHEAD_BEFORE_PLAY: u64 = 2 * 1024 * 1024;
/// A new request costs more than the download of this many bytes.
const SKIP_LIMIT: u64 = 512 * 1024;
const MAXIMUM_SPILL_SIZE: u64 = 4 * 1024 * 1024 * 1024;
const MAXIMUM_EARLY_ENDS: u32 = 3;

/// How the bytes that are not in memory come back.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    /// No response came yet.
    Unknown,
    /// The server sends a part of the file on request.
    Ranges,
    /// The server sends the file one time. A temporary file keeps what memory does not.
    Once,
}

struct CursorEntry {
    id: u64,
    position: u64,
    wanted: u64,
    is_blocking: bool,
    is_aborted: bool,
    is_blocked: bool,
    blocked_handler: Option<ReadBlockedChangeHandler>,
}

struct State {
    /// Each block starts at a multiple of `BLOCK_SIZE` and holds its first bytes.
    blocks: BTreeMap<u64, Vec<u8>>,
    size: Option<u64>,
    source: Source,
    /// Where the next byte of the download goes, while a download runs.
    download: Option<u64>,
    /// The bytes that still come from an earlier request are of no use.
    ignores_input: bool,
    spill: Option<File>,
    spill_size: u64,
    early_ends: u32,
    has_failed: bool,
    has_played: bool,
    is_closed: bool,
    cursors: Vec<CursorEntry>,
    next_cursor_id: u64,
    observer: Option<AvailableRangesChangeObserver>,
}

impl State {
    fn first_missing_byte(&self, position: u64) -> u64 {
        let mut position = position;
        loop {
            let start = position / BLOCK_SIZE * BLOCK_SIZE;
            let Some(block) = self.blocks.get(&start) else {
                return position;
            };
            let end = start + block.len() as u64;
            if end <= position {
                return position;
            }
            position = end;
            if block.len() as u64 != BLOCK_SIZE {
                return position;
            }
        }
    }

    fn is_past_end(&self, position: u64) -> bool {
        self.size.is_some_and(|size| position >= size)
    }

    fn has_bytes(&self, position: u64, length: u64) -> bool {
        let end = position.saturating_add(length);
        let end = self.size.map_or(end, |size| end.min(size));
        position >= end || self.first_missing_byte(position) >= end
    }

    fn copy(&self, mut position: u64, target: &mut [u8]) -> usize {
        let mut copied = 0;
        while copied < target.len() {
            let start = position / BLOCK_SIZE * BLOCK_SIZE;
            let Some(block) = self.blocks.get(&start) else {
                break;
            };
            let Some(bytes) = block.get((position - start) as usize..) else {
                break;
            };
            let count = bytes.len().min(target.len() - copied);
            if count == 0 {
                break;
            }
            target[copied..copied + count].copy_from_slice(&bytes[..count]);
            copied += count;
            position += count as u64;
        }
        copied
    }

    fn store(&mut self, mut position: u64, mut data: &[u8]) {
        while !data.is_empty() {
            let start = position / BLOCK_SIZE * BLOCK_SIZE;
            let offset = (position - start) as usize;
            let count = data.len().min(BLOCK_SIZE as usize - offset);
            let block = self
                .blocks
                .entry(start)
                .or_insert_with(|| Vec::with_capacity(BLOCK_SIZE as usize));
            // A block has no holes, so bytes after a hole are left out.
            if offset <= block.len() && offset + count > block.len() {
                let known = block.len() - offset;
                block.extend_from_slice(&data[known..count]);
            }
            if block.is_empty() {
                self.blocks.remove(&start);
            }
            data = &data[count..];
            position += count as u64;
        }
    }

    fn ahead(&self) -> u64 {
        if self.has_played {
            WINDOW_AHEAD
        } else {
            WINDOW_AHEAD_BEFORE_PLAY
        }
    }

    fn is_small(&self) -> bool {
        self.size.is_some_and(|size| size <= SMALL_FILE_SIZE)
    }

    fn can_reload(&self) -> bool {
        self.source == Source::Ranges || self.spill.is_some()
    }

    fn evict(&mut self) {
        if self.is_small() || !self.can_reload() {
            return;
        }
        let ahead = WINDOW_AHEAD + BLOCK_SIZE;
        let windows: Vec<_> = self
            .cursors
            .iter()
            .filter(|cursor| cursor.is_blocking)
            .map(|cursor| {
                let start = cursor.position.min(cursor.wanted);
                (
                    start.saturating_sub(WINDOW_BEHIND),
                    cursor.wanted.max(start) + ahead,
                )
            })
            .collect();
        if windows.is_empty() {
            return;
        }
        let download = self.download;
        self.blocks.retain(|start, _| {
            let end = start + BLOCK_SIZE;
            download.is_some_and(|download| (*start..end).contains(&download)) ||
                windows
                    .iter()
                    .any(|window| *start < window.1 && end > window.0)
        });
    }

    /// The next byte that a reader needs soon, and is not on its way.
    fn next_request(&self) -> Option<u64> {
        let mut best: Option<(bool, u64)> = None;
        for cursor in self.cursors.iter().filter(|cursor| cursor.is_blocking) {
            let position = cursor.position;
            if self.is_past_end(position) || cursor.is_aborted {
                continue;
            }
            let missing = self.first_missing_byte(position);
            if self.is_past_end(missing) {
                continue;
            }
            let is_near = missing.saturating_sub(position) < self.ahead() / 2;
            if !cursor.is_blocked && !is_near {
                continue;
            }
            if let Some(download) = self.download &&
                missing >= download &&
                missing - download <= SKIP_LIMIT
            {
                // The running download reaches these bytes soon.
                if cursor.is_blocked {
                    return None;
                }
                continue;
            }
            let candidate = (!cursor.is_blocked, missing);
            if best.is_none_or(|best| candidate < best) {
                best = Some(candidate);
            }
        }
        let (is_not_urgent, missing) = best?;
        // A download for a later part of the file ends first, unless a reader waits.
        (!is_not_urgent || self.download.is_none()).then(|| self.fill_start(missing))
    }

    /// A block fills from its start, so a download starts there too.
    fn fill_start(&self, position: u64) -> u64 {
        let start = position / BLOCK_SIZE * BLOCK_SIZE;
        start +
            self.blocks
                .get(&start)
                .map_or(0, |block| block.len() as u64)
    }

    /// The download is so far before the readers that it can stop.
    fn has_enough(&self) -> bool {
        let Some(download) = self.download else {
            return true;
        };
        if self.is_small() {
            return false;
        }
        let served = self
            .cursors
            .iter()
            .filter(|cursor| cursor.is_blocking && cursor.position <= download)
            .map(|cursor| cursor.position)
            .max();
        served.is_some_and(|position| download - position >= self.ahead())
    }

    fn notify(&self) {
        if let Some(observer) = &self.observer {
            observer();
        }
    }
}

/// What the thread that gets the data must do next.
#[derive(Debug, PartialEq)]
pub enum Work {
    /// Ask the page for the bytes from this position.
    Request(u64),
    Close,
}

#[derive(Debug, PartialEq)]
pub enum PushResult {
    Continue,
    /// The download can stop. A later request gets the rest.
    Enough,
}

pub struct WindowedStream {
    state: Mutex<State>,
    changed: Condvar,
}

impl WindowedStream {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                blocks: BTreeMap::new(),
                size: None,
                source: Source::Unknown,
                download: Some(0),
                ignores_input: false,
                spill: None,
                spill_size: 0,
                early_ends: 0,
                has_failed: false,
                has_played: false,
                is_closed: false,
                cursors: vec![],
                next_cursor_id: 0,
                observer: None,
            }),
            changed: Condvar::new(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    fn finish(&self, mut state: MutexGuard<'_, State>) {
        state.evict();
        self.changed.notify_all();
        state.notify();
    }

    pub fn set_ranges_supported(&self, supported: bool) {
        let mut state = self.lock();
        state.source = if supported {
            Source::Ranges
        } else {
            Source::Once
        };
        self.changed.notify_all();
    }

    pub fn set_size(&self, size: u64) {
        let mut state = self.lock();
        if state.size != Some(size) {
            state.size = Some(size);
            self.finish(state);
        }
    }

    pub fn set_has_played(&self) {
        let mut state = self.lock();
        if !state.has_played {
            state.has_played = true;
            self.changed.notify_all();
        }
    }

    pub fn push(&self, data: &[u8]) -> PushResult {
        let mut state = self.lock();
        if state.ignores_input || state.is_closed {
            return PushResult::Continue;
        }
        let Some(position) = state.download else {
            return PushResult::Continue;
        };
        state.store(position, data);
        let end = position + data.len() as u64;
        if state.size.is_some_and(|size| end > size) {
            state.size = Some(end);
        }
        state.download = Some(end);
        if state.source == Source::Once && end > SMALL_FILE_SIZE && end <= MAXIMUM_SPILL_SIZE {
            self.spill(&mut state, position, data);
        }
        let can_stop = state.source == Source::Ranges && state.has_enough();
        if can_stop {
            state.download = None;
        }
        self.finish(state);
        if can_stop {
            PushResult::Enough
        } else {
            PushResult::Continue
        }
    }

    fn spill(&self, state: &mut State, position: u64, data: &[u8]) {
        if state.spill.is_none() {
            if state.spill_size != 0 {
                return;
            }
            let Some(mut file) = create_temporary_file() else {
                return;
            };
            let mut written = 0;
            for block in state.blocks.values() {
                if written >= position {
                    break;
                }
                let count = (block.len() as u64).min(position - written) as usize;
                if file.write_all(&block[..count]).is_err() {
                    return;
                }
                written += count as u64;
            }
            state.spill_size = written;
            state.spill = Some(file);
        }
        if state.spill_size != position {
            return;
        }
        let Some(file) = &mut state.spill else {
            return;
        };
        if file
            .seek(SeekFrom::Start(position))
            .and_then(|_| file.write_all(data))
            .is_ok()
        {
            state.spill_size += data.len() as u64;
        }
    }

    /// The response of the server ended.
    pub fn end_of_response(&self) {
        let mut state = self.lock();
        if state.ignores_input {
            return;
        }
        let Some(position) = state.download.take() else {
            return;
        };
        let is_early = state.size.is_some_and(|size| position < size);
        if !is_early {
            state.size = Some(position);
        } else if state.source == Source::Ranges && state.early_ends < MAXIMUM_EARLY_ENDS {
            state.early_ends += 1;
        } else {
            state.size = Some(position);
        }
        self.finish(state);
    }

    pub fn close(&self) {
        let mut state = self.lock();
        state.is_closed = true;
        state.observer = None;
        for cursor in &mut state.cursors {
            cursor.is_aborted = true;
        }
        self.changed.notify_all();
    }

    /// Waits until the page must send other bytes. Bytes of the temporary file come from here.
    pub fn wait_for_work(&self) -> Work {
        let mut state = self.lock();
        loop {
            if state.is_closed {
                return Work::Close;
            }
            if let Some(position) = state.next_request() {
                if position < state.spill_size {
                    self.load_from_spill(&mut state, position);
                    self.finish(state);
                    state = self.lock();
                    continue;
                }
                if state.source == Source::Ranges {
                    state.ignores_input = true;
                    return Work::Request(position);
                }
                if state.source == Source::Once && state.download.is_none() {
                    state.has_failed = true;
                    self.changed.notify_all();
                }
            }
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn load_from_spill(&self, state: &mut State, position: u64) {
        let count = (state.spill_size - position).min(BLOCK_SIZE) as usize;
        let mut data = vec![0; count];
        let Some(file) = &mut state.spill else {
            return;
        };
        if file
            .seek(SeekFrom::Start(position))
            .and_then(|_| file.read_exact(&mut data))
            .is_err()
        {
            state.has_failed = true;
            return;
        }
        state.store(position, &data);
    }

    /// The page started (or refused) the download that `Work::Request` asked for.
    pub fn request_started(&self, position: u64, is_ok: bool) {
        let mut state = self.lock();
        state.ignores_input = false;
        state.download = is_ok.then_some(position);
        state.has_failed |= !is_ok;
        self.changed.notify_all();
    }

    #[cfg(test)]
    fn bytes_in_memory(&self) -> usize {
        self.lock().blocks.values().map(Vec::len).sum()
    }
}

#[cfg(windows)]
fn create_temporary_file() -> Option<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = format!(
        "armature-media-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    const FILE_ATTRIBUTE_TEMPORARY: u32 = 0x100;
    const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;
    // Windows deletes this file when it closes, also after a crash.
    File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .attributes(FILE_ATTRIBUTE_TEMPORARY)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(std::env::temp_dir().join(name))
        .ok()
}

#[cfg(not(windows))]
fn create_temporary_file() -> Option<File> {
    None
}

/// `MediaStream` needs a shared pointer to make a cursor.
pub struct SharedStream(pub Arc<WindowedStream>);

impl MediaStream for SharedStream {
    fn create_cursor(&self) -> Box<dyn MediaStreamCursor> {
        let mut state = self.0.lock();
        let id = state.next_cursor_id;
        state.next_cursor_id += 1;
        let is_aborted = state.is_closed;
        state.cursors.push(CursorEntry {
            id,
            position: 0,
            wanted: 0,
            is_blocking: true,
            is_aborted,
            is_blocked: false,
            blocked_handler: None,
        });
        Box::new(Cursor {
            position: 0,
            control: Arc::new(CursorControl {
                stream: self.0.clone(),
                id,
            }),
        })
    }

    fn availability(&self) -> Availability {
        let state = self.0.lock();
        let mut byte_ranges: Vec<ByteRange> = vec![];
        for (start, block) in &state.blocks {
            let (start, end) = (*start as usize, *start as usize + block.len());
            match byte_ranges.last_mut() {
                Some(last) if last.end == start => last.end = end,
                _ => byte_ranges.push(ByteRange { start, end }),
            }
        }
        Availability {
            byte_ranges,
            expected_size: state.size,
            is_closed: state.size.is_some(),
        }
    }

    fn expected_size(&self) -> Option<u64> {
        self.0.lock().size
    }

    fn is_closed(&self) -> bool {
        self.0.lock().size.is_some()
    }

    fn set_available_ranges_change_observer(
        &self,
        observer: Option<AvailableRangesChangeObserver>,
    ) {
        self.0.lock().observer = observer;
    }
}

struct CursorControl {
    stream: Arc<WindowedStream>,
    id: u64,
}

impl CursorControl {
    fn with_entry<T>(&self, state: &mut State, run: impl FnOnce(&mut CursorEntry) -> T) -> T {
        run(state
            .cursors
            .iter_mut()
            .find(|cursor| cursor.id == self.id)
            .expect("the control removes its entry"))
    }

    /// Waits for the bytes. Returns how many of them exist.
    fn wait(&self, position: u64, length: u64) -> DecoderErrorOr<(MutexGuard<'_, State>, usize)> {
        let mut state = self.stream.lock();
        let has_moved = self.with_entry(&mut state, |entry| {
            let old = entry.position;
            entry.position = position;
            entry.wanted = position.saturating_add(length);
            old / BLOCK_SIZE != position / BLOCK_SIZE
        });
        if has_moved {
            state.evict();
            self.stream.changed.notify_all();
        }
        let mut was_blocked = false;
        let result = loop {
            let (is_aborted, is_blocking) =
                self.with_entry(&mut state, |entry| (entry.is_aborted, entry.is_blocking));
            if is_aborted {
                break Err(error(DecoderErrorCategory::Aborted, "the read was stopped"));
            }
            if state.has_bytes(position, length) {
                let end = position.saturating_add(length);
                let end = state.size.map_or(end, |size| end.min(size));
                break Ok(end.saturating_sub(position) as usize);
            }
            if !is_blocking {
                break Ok(state.first_missing_byte(position).saturating_sub(position) as usize);
            }
            if state.has_failed {
                break Err(error(
                    DecoderErrorCategory::PermanentlyUnavailable,
                    "the data does not come",
                ));
            }
            self.set_blocked(&mut state, true, !was_blocked);
            was_blocked = true;
            self.stream.changed.notify_all();
            state = self.stream.changed.wait(state).unwrap();
            self.set_blocked(&mut state, false, false);
        };
        if was_blocked {
            self.set_blocked(&mut state, false, true);
        }
        result.map(|count| (state, count))
    }

    fn set_blocked(&self, state: &mut State, is_blocked: bool, tells: bool) {
        self.with_entry(state, |entry| {
            entry.is_blocked = is_blocked;
            if tells && let Some(handler) = &mut entry.blocked_handler {
                handler(if is_blocked {
                    ReadBlocked::Yes
                } else {
                    ReadBlocked::No
                });
            }
        });
    }
}

impl Drop for CursorControl {
    fn drop(&mut self) {
        let mut state = self.stream.lock();
        state.cursors.retain(|cursor| cursor.id != self.id);
        state.evict();
    }
}

impl MediaStreamCursorControl for CursorControl {
    fn abort(&self) {
        let mut state = self.stream.lock();
        self.with_entry(&mut state, |entry| entry.is_aborted = true);
        self.stream.changed.notify_all();
    }

    fn reset_abort(&self) {
        let mut state = self.stream.lock();
        let is_closed = state.is_closed;
        self.with_entry(&mut state, |entry| entry.is_aborted = is_closed);
    }

    fn is_aborted(&self) -> bool {
        let mut state = self.stream.lock();
        self.with_entry(&mut state, |entry| entry.is_aborted)
    }

    fn set_blocked_change_handler(&self, handler: Option<ReadBlockedChangeHandler>) {
        let mut state = self.stream.lock();
        self.with_entry(&mut state, |entry| entry.blocked_handler = handler);
    }
}

struct Cursor {
    position: u64,
    control: Arc<CursorControl>,
}

fn error(category: DecoderErrorCategory, description: &str) -> DecoderError {
    DecoderError::with_description(category, description)
}

impl MediaStreamCursor for Cursor {
    fn set_is_blocking(&mut self, is_blocking: bool) {
        let mut state = self.control.stream.lock();
        self.control
            .with_entry(&mut state, |entry| entry.is_blocking = is_blocking);
    }

    fn seek(&mut self, offset: i64, mode: StreamSeekMode) -> DecoderErrorOr<()> {
        let base = match mode {
            StreamSeekMode::SetPosition => 0,
            StreamSeekMode::FromCurrentPosition => self.position,
            StreamSeekMode::FromEndPosition => self.blocking_size() as u64,
        };
        self.position = base
            .checked_add_signed(offset)
            .ok_or_else(|| DecoderError::corrupted("a seek goes outside the file"))?;
        Ok(())
    }

    fn read_into(&mut self, bytes: &mut [u8]) -> DecoderErrorOr<usize> {
        let (state, count) = self.control.wait(self.position, bytes.len() as u64)?;
        if count == 0 && !bytes.is_empty() {
            return Err(if state.is_past_end(self.position) {
                error(DecoderErrorCategory::EndOfStream, "the file ended")
            } else {
                error(
                    DecoderErrorCategory::NeedsMoreInput,
                    "the bytes are not here",
                )
            });
        }
        let count = state.copy(self.position, &mut bytes[..count]);
        self.position += count as u64;
        Ok(count)
    }

    fn read_bytes(&mut self, size: usize) -> DecoderErrorOr<Box<[u8]>> {
        self.expect_bytes(size)?;
        let mut bytes = vec![];
        bytes
            .try_reserve_exact(size)
            .map_err(|_| error(DecoderErrorCategory::Memory, "not enough memory"))?;
        bytes.resize(size, 0);
        self.read_until_filled(&mut bytes)?;
        Ok(bytes.into_boxed_slice())
    }

    fn read_and_discard(&mut self, size: usize) -> DecoderErrorOr<()> {
        self.expect_bytes(size)?;
        self.position += size as u64;
        Ok(())
    }

    fn position(&self) -> usize {
        self.position as usize
    }

    fn size(&self) -> Option<u64> {
        self.control.stream.lock().size
    }

    fn blocking_size(&self) -> usize {
        let stream = &self.control.stream;
        let state = stream
            .changed
            .wait_while(stream.lock(), |state| {
                state.size.is_none() && !state.has_failed && !state.is_closed
            })
            .unwrap();
        state.size.unwrap_or(0) as usize
    }

    fn control(&self) -> Arc<dyn MediaStreamCursorControl> {
        self.control.clone()
    }
}

impl Cursor {
    fn expect_bytes(&self, size: usize) -> DecoderErrorOr<()> {
        let end = self.position.saturating_add(size as u64);
        let past_end = || {
            error(
                DecoderErrorCategory::EndOfStream,
                "the bytes are past the end of the file",
            )
        };
        if self.size().is_some_and(|known| end > known) {
            return Err(past_end());
        }
        let (state, count) = self.control.wait(self.position, size as u64)?;
        if count >= size {
            return Ok(());
        }
        Err(if state.is_past_end(end) {
            past_end()
        } else {
            error(
                DecoderErrorCategory::NeedsMoreInput,
                "the bytes are not here",
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn byte(position: u64) -> u8 {
        (position.wrapping_mul(2654435761) >> 13) as u8
    }

    fn part(start: u64, count: usize) -> Vec<u8> {
        (start..start + count as u64).map(byte).collect()
    }

    // Plays the role of the page and its server.
    fn serve(stream: Arc<WindowedStream>, size: u64, ranges: bool) -> std::thread::JoinHandle<u32> {
        stream.set_ranges_supported(ranges);
        stream.set_size(size);
        let send = move |stream: &WindowedStream, mut position: u64| {
            while position < size {
                let count = (size - position).min(40_000) as usize;
                if stream.push(&part(position, count)) == PushResult::Enough {
                    return;
                }
                position += count as u64;
            }
            stream.end_of_response();
        };
        std::thread::spawn(move || {
            let mut requests = 0;
            send(&stream, 0);
            while let Work::Request(position) = stream.wait_for_work() {
                requests += 1;
                stream.request_started(position, true);
                send(&stream, position);
            }
            requests
        })
    }

    fn check(cursor: &mut Box<dyn MediaStreamCursor>, position: u64, count: usize) {
        cursor.seek_to_position(position as usize).unwrap();
        assert!(*cursor.read_bytes(count).unwrap() == *part(position, count));
    }

    #[test]
    fn a_large_file_with_ranges_stays_small_in_memory() {
        const SIZE: u64 = 60_000_000;
        let stream = WindowedStream::new();
        let server = serve(stream.clone(), SIZE, true);
        stream.set_has_played();
        let shared = SharedStream(stream.clone());
        let (mut video, mut sound) = (shared.create_cursor(), shared.create_cursor());
        let mut position = 0;
        while position + 300_000 < SIZE {
            check(&mut video, position, 90_000);
            check(&mut sound, position + 200_000, 1_000);
            assert!(stream.bytes_in_memory() < 12_000_000);
            position += 91_003;
        }
        check(&mut video, 1_000_000, 90_000);
        check(&mut sound, 50_000_000, 90_000);
        video.seek_to_position(SIZE as usize).unwrap();
        assert_eq!(
            video.read_bytes(1).unwrap_err().category(),
            DecoderErrorCategory::EndOfStream
        );
        stream.close();
        let requests = server.join().unwrap();
        assert!((5..60).contains(&requests), "{requests} requests");
    }

    #[test]
    fn a_large_file_without_ranges_uses_a_temporary_file() {
        const SIZE: u64 = 30_000_000;
        let stream = WindowedStream::new();
        let server = serve(stream.clone(), SIZE, false);
        stream.set_has_played();
        let shared = SharedStream(stream.clone());
        let mut cursor = shared.create_cursor();
        check(&mut cursor, SIZE - 1000, 1000);
        let mut position = 0;
        while position + 100_000 < SIZE {
            check(&mut cursor, position, 90_000);
            position += 91_003;
        }
        check(&mut cursor, 12_345, 100_000);
        assert!(stream.bytes_in_memory() < 12_000_000);
        stream.close();
        assert_eq!(server.join().unwrap(), 0);
    }

    #[test]
    fn a_small_file_stays_in_memory() {
        let stream = WindowedStream::new();
        let server = serve(stream.clone(), 5_000_000, true);
        let mut cursor = SharedStream(stream.clone()).create_cursor();
        check(&mut cursor, 4_900_000, 100_000);
        check(&mut cursor, 0, 100_000);
        assert_eq!(stream.bytes_in_memory(), 5_000_000);
        stream.close();
        assert_eq!(server.join().unwrap(), 0);
    }

    #[test]
    fn a_stopped_read_and_a_failed_download_end_the_wait() {
        let stream = WindowedStream::new();
        stream.set_size(1000);
        let mut cursor = SharedStream(stream.clone()).create_cursor();
        let control = cursor.control();
        let reader = std::thread::spawn(move || cursor.read_bytes(10).unwrap_err().category());
        std::thread::sleep(std::time::Duration::from_millis(20));
        control.abort();
        assert_eq!(reader.join().unwrap(), DecoderErrorCategory::Aborted);
        let mut cursor = SharedStream(stream.clone()).create_cursor();
        let reader = std::thread::spawn(move || cursor.read_bytes(10).unwrap_err().category());
        std::thread::sleep(std::time::Duration::from_millis(20));
        stream.request_started(0, false);
        assert_eq!(
            reader.join().unwrap(),
            DecoderErrorCategory::PermanentlyUnavailable
        );
    }

    #[test]
    fn a_response_that_ends_early_sets_the_size() {
        let stream = WindowedStream::new();
        stream.set_ranges_supported(false);
        stream.set_size(1000);
        stream.push(&part(0, 600));
        stream.end_of_response();
        let mut cursor = SharedStream(stream.clone()).create_cursor();
        check(&mut cursor, 500, 100);
        assert_eq!(
            cursor.read_bytes(1).unwrap_err().category(),
            DecoderErrorCategory::EndOfStream
        );
    }
}
