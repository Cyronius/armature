/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! AV1 software decoding via `rav1d` (the dav1d C ABI exported by the
//! Rust port) and MP4 sample extraction via `mp4parse`.

use std::io::Cursor;
use std::ptr::NonNull;

use rav1d::include::dav1d::data::Dav1dData;
use rav1d::include::dav1d::dav1d::Dav1dSettings;
use rav1d::include::dav1d::picture::Dav1dPicture;
use rav1d::src::lib::{
    dav1d_close, dav1d_data_create, dav1d_data_unref, dav1d_default_settings, dav1d_flush,
    dav1d_get_picture, dav1d_open, dav1d_picture_unref, dav1d_send_data,
};

/// One decoded frame in RGBA8 (tightly packed, row-major).
#[derive(Clone)]
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

struct Av1Decoder {
    ctx: Option<rav1d::include::dav1d::dav1d::Dav1dContext>,
    pending: Option<Dav1dData>,
}

impl Drop for Av1Decoder {
    fn drop(&mut self) {
        if self.ctx.is_some() {
            // SAFETY: ctx came from dav1d_open and is consumed here.
            unsafe {
                dav1d_close(NonNull::new(&mut self.ctx));
            }
        }
    }
}

impl Av1Decoder {
    fn new() -> Result<Self, String> {
        let mut settings = std::mem::MaybeUninit::<Dav1dSettings>::uninit();
        // SAFETY: settings.as_mut_ptr() is valid to write defaults into.
        unsafe {
            dav1d_default_settings(NonNull::new(settings.as_mut_ptr()).ok_or("null settings")?);
        }
        // SAFETY: initialized by dav1d_default_settings above.
        let settings = unsafe { settings.assume_init() };
        let mut ctx: Option<rav1d::include::dav1d::dav1d::Dav1dContext> = None;
        // SAFETY: ctx/settings are valid, non-null out-params.
        let mut settings = settings;
        // SAFETY: ctx/settings are valid, non-null out-params.
        let res = unsafe { dav1d_open(NonNull::new(&mut ctx), NonNull::new(&mut settings)) };
        if res.0 != 0 {
            return Err(format!("dav1d_open failed: {}", res.0));
        }
        Ok(Self { ctx, pending: None })
    }

    fn is_again(res: rav1d::Dav1dResult) -> bool {
        // Dav1dResult is a negated errno; EAGAIN is 11 on Linux, 35 on macOS.
        #[cfg(target_os = "macos")]
        const EAGAIN: i32 = -35;
        #[cfg(not(target_os = "macos"))]
        const EAGAIN: i32 = -11;
        res.0 == EAGAIN
    }

    /// Send one access unit; returns frames that became ready.
    fn send(&mut self, data: &[u8]) -> Result<Vec<DecodedFrame>, String> {
        // NOTE: rav1d 1.1.0's Dav1dData -> Rav1dData conversion ignores the
        // data pointer/size and only honors the ref-counted field, so a
        // plain borrowed buffer would deliver nothing. Allocate through
        // dav1d_data_create, which sets up the ref-counted buffer.
        if self.pending.is_none() {
            let mut dav1d_data = Dav1dData::default();
            // SAFETY: dav1d_data_create initializes the struct and returns
            // a writable buffer of `data.len()` bytes owned by it.
            let out_ptr = unsafe { dav1d_data_create(NonNull::new(&mut dav1d_data), data.len()) };
            if out_ptr.is_null() {
                return Err("dav1d_data_create failed".to_string());
            }
            // SAFETY: out_ptr is writable for data.len() bytes.
            unsafe {
                std::ptr::copy_nonoverlapping(data.as_ptr(), out_ptr, data.len());
            }
            self.pending = Some(dav1d_data);
        }
        // Try to hand the pending buffer to the decoder, collecting frames
        // after each attempt until it is accepted.
        let mut frames = Vec::new();
        for _ in 0..200 {
            let ctx = self.ctx.ok_or("decoder closed")?;
            let mut pending = self.pending.take().expect("pending data");
            // SAFETY: ctx from dav1d_open; pending is a valid Dav1dData.
            // On EAGAIN the buffer is handed back to us in `pending`.
            let res = unsafe { dav1d_send_data(Some(ctx), NonNull::new(&mut pending)) };
            if res.0 == 0 {
                frames.extend(self.collect()?);
                return Ok(frames);
            }
            if Self::is_again(res) {
                self.pending = Some(pending);
                frames.extend(self.collect()?);
                std::thread::sleep(std::time::Duration::from_millis(1));
                continue;
            }
            // SAFETY: pending still owns its buffer on failure paths that
            // did not consume it; unref to avoid leaking.
            unsafe {
                dav1d_data_unref(NonNull::new(&mut pending));
            }
            return Err(format!("dav1d_send_data failed: {}", res.0));
        }
        Err("dav1d_send_data still busy after retries".to_string())
    }

    fn collect(&mut self) -> Result<Vec<DecodedFrame>, String> {
        let ctx = self.ctx.ok_or("decoder closed")?;
        let mut frames = Vec::new();
        // Frames are produced by worker threads asynchronously; retry
        // briefly on EAGAIN before concluding nothing is ready.
        let mut idle_rounds = 0u32;
        loop {
            let mut pic = Dav1dPicture::default();
            // SAFETY: ctx from dav1d_open; pic is a valid out-param.
            let res = unsafe { dav1d_get_picture(Some(ctx), NonNull::new(&mut pic)) };
            if res.0 != 0 {
                if Self::is_again(res) {
                    idle_rounds += 1;
                    if idle_rounds > 100 {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    continue;
                }
                return Err(format!("dav1d_get_picture failed: {}", res.0));
            }
            idle_rounds = 0;
            frames.push(unsafe { picture_to_rgba(&pic) });
            // SAFETY: pic was filled by dav1d_get_picture.
            unsafe {
                dav1d_picture_unref(NonNull::new(&mut pic));
            }
        }
        Ok(frames)
    }

    fn flush(&mut self) -> Result<Vec<DecodedFrame>, String> {
        let ctx = self.ctx.ok_or("decoder closed")?;
        // SAFETY: ctx from dav1d_open.
        unsafe {
            dav1d_flush(ctx);
        }
        self.collect()
    }
}

/// # Safety
/// `pic` must be a live `Dav1dPicture` from `dav1d_get_picture`.
#[allow(unused_unsafe)]
unsafe fn picture_to_rgba(pic: &Dav1dPicture) -> DecodedFrame {
    let w = pic.p.w.max(0) as u32;
    let h = pic.p.h.max(0) as u32;
    let bpc = pic.p.bpc.max(0) as u32;
    let layout = pic.p.layout;
    // SAFETY: caller guarantees pic is valid; planes are valid for the
    // duration of this call.
    unsafe {
        let plane = |i: usize| -> *const u8 {
            pic.data[i].map_or(std::ptr::null(), |p| p.as_ptr() as *const u8)
        };
        let stride_y = if pic.stride[0] != 0 {
            pic.stride[0] as usize
        } else {
            w as usize
        };
        let stride_uv = if pic.stride[1] != 0 {
            pic.stride[1] as usize
        } else {
            stride_y
        };
        let y_ptr = plane(0);
        let u_ptr = plane(1);
        let v_ptr = plane(2);
        let bytes_per_sample = (bpc.div_ceil(8).max(1)) as usize;
        let sample = |ptr: *const u8, stride: usize, x: u32, y: u32| -> f32 {
            if ptr.is_null() {
                return 0.0;
            }
            let off = y as usize * stride + x as usize * bytes_per_sample;
            // SAFETY: within the plane bounds for picture dimensions.
            let raw = if bytes_per_sample == 1 {
                (unsafe { *ptr.add(off) }) as u32
            } else {
                let lo = (unsafe { *ptr.add(off) }) as u32;
                let hi = unsafe { *ptr.add(off + 1) } as u32;
                lo | (hi << 8)
            };
            raw as f32 / (1u32 << bpc) as f32
        };
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        // Chroma subsampling divisors per Dav1dPixelLayout (I420=0,
        // I422=1, I444=2, I400=3 in dav1d's enum ordering).
        let (shift_x, shift_y): (u32, u32) = match layout {
            x if x == rav1d::include::dav1d::headers::DAV1D_PIXEL_LAYOUT_I444 => (0, 0),
            x if x == rav1d::include::dav1d::headers::DAV1D_PIXEL_LAYOUT_I422 => (1, 0),
            x if x == rav1d::include::dav1d::headers::DAV1D_PIXEL_LAYOUT_I400 => (0, 0),
            _ => (1, 1),
        };
        for y in 0..h {
            for x in 0..w {
                let yy = sample(y_ptr, stride_y, x, y);
                let (uu, vv) = if layout == rav1d::include::dav1d::headers::DAV1D_PIXEL_LAYOUT_I400
                {
                    (0.5, 0.5)
                } else {
                    (
                        sample(u_ptr, stride_uv, x >> shift_x, y >> shift_y),
                        sample(v_ptr, stride_uv, x >> shift_x, y >> shift_y),
                    )
                };
                // BT.601 limited-range YUV -> RGB.
                let c = yy - 16.0 / 255.0;
                let d = uu - 128.0 / 255.0;
                let e = vv - 128.0 / 255.0;
                let r = (c * 1.164 + e * 1.596).clamp(0.0, 1.0);
                let g = (c * 1.164 - d * 0.392 - e * 0.813).clamp(0.0, 1.0);
                let b = (c * 1.164 + d * 2.017).clamp(0.0, 1.0);
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = (r * 255.0) as u8;
                rgba[i + 1] = (g * 255.0) as u8;
                rgba[i + 2] = (b * 255.0) as u8;
                rgba[i + 3] = 255;
            }
        }
        DecodedFrame {
            width: w,
            height: h,
            rgba,
        }
    }
}

pub struct Mp4VideoTrack {
    pub width: u32,
    pub height: u32,
    pub timescale: u64,
    pub samples: Vec<(u64, Vec<u8>)>, // (pts in timescale units, sample bytes)
    pub is_av1: bool,
}

/// Extract the first video track's samples from MP4 bytes via `mp4parse`.
pub fn mp4_video_track(data: &[u8]) -> Result<Option<Mp4VideoTrack>, String> {
    let mut cursor = Cursor::new(data);
    let ctx = mp4parse::read_mp4(&mut cursor).map_err(|e| format!("mp4parse: {e:?}"))?;
    for track in &ctx.tracks {
        if track.track_type != mp4parse::TrackType::Video {
            continue;
        }
        let (mut width, mut height, mut is_av1) = (0u32, 0u32, false);
        if let Some(stsd) = &track.stsd {
            for desc in &stsd.descriptions {
                if let mp4parse::SampleEntry::Video(video) = desc {
                    width = video.width as u32;
                    height = video.height as u32;
                    is_av1 = matches!(video.codec_type, mp4parse::CodecType::AV1);
                }
            }
        }
        let timescale = track
            .timescale
            .as_ref()
            .map(|t| t.0)
            .unwrap_or(ctx.timescale.map(|t| t.0).unwrap_or(1));
        // Sample sizes.
        let (constant_size, sizes): (u32, &[u32]) = match &track.stsz {
            Some(stsz) => (stsz.sample_size, &stsz.sample_sizes),
            None => (0, &Vec::new()),
        };
        let sample_size = |i: usize| -> usize {
            if constant_size != 0 {
                constant_size as usize
            } else {
                sizes.get(i).copied().unwrap_or(0) as usize
            }
        };
        // Chunk offsets and samples-per-chunk ranges.
        let offsets: &[u64] = match &track.stco {
            Some(stco) => &stco.offsets,
            None => continue,
        };
        let stsc = match &track.stsc {
            Some(stsc) => &stsc.samples,
            None => continue,
        };
        let samples_per_chunk = |chunk: u32| -> u32 {
            // stsc entries are 1-based first_chunk ranges.
            let mut per = 0;
            for entry in stsc.iter() {
                if entry.first_chunk <= chunk {
                    per = entry.samples_per_chunk;
                }
            }
            per
        };
        // Decode timestamps from stts deltas.
        let mut deltas: Vec<u64> = Vec::new();
        if let Some(stts) = &track.stts {
            forrun(&stts.samples, &mut deltas);
        }
        fn forrun(samples: &[mp4parse::Sample], out: &mut Vec<u64>) {
            for s in samples {
                for _ in 0..s.sample_count {
                    out.push(s.sample_delta as u64);
                }
            }
        }
        let mut samples = Vec::new();
        let mut sample_index = 0usize;
        let mut pts: u64 = 0;
        for (chunk_idx, chunk_offset) in offsets.iter().enumerate() {
            let mut offset = *chunk_offset;
            for _ in 0..samples_per_chunk(chunk_idx as u32 + 1) {
                let size = sample_size(sample_index);
                if size == 0 || (offset as usize + size) > data.len() {
                    continue;
                }
                samples.push((pts, data[offset as usize..offset as usize + size].to_vec()));
                pts += deltas.get(sample_index).copied().unwrap_or(0);
                offset += size as u64;
                sample_index += 1;
            }
        }
        return Ok(Some(Mp4VideoTrack {
            width,
            height,
            timescale: timescale.max(1),
            samples,
            is_av1,
        }));
    }
    Ok(None)
}

/// Decode all samples of an AV1 MP4 track to RGBA frames with timestamps
/// in seconds.
pub fn decode_av1_track(track: &Mp4VideoTrack) -> Result<Vec<(f64, DecodedFrame)>, String> {
    let mut decoder = Av1Decoder::new()?;
    let mut frames = Vec::new();
    for (pts, sample) in &track.samples {
        for frame in decoder.send(sample)? {
            frames.push((frame, *pts));
        }
    }
    for frame in decoder.flush()? {
        frames.push((frame, track.samples.last().map(|s| s.0).unwrap_or(0)));
    }
    Ok(frames
        .into_iter()
        .map(|(f, pts)| (pts as f64 / track.timescale as f64, f))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_av1_ivf_fixture() {
        // 64x64 solid-red AV1 frames generated with libaom-av1. IVF
        // framing: 12-byte file header, then per-frame 12-byte headers
        // (size: u32 LE) followed by the frame bytes.
        let data = include_bytes!("../tests/fixtures/test.ivf");
        assert!(data.len() > 12);
        let mut decoder = Av1Decoder::new().unwrap();
        let mut off = 32usize; // IVF file header
        let mut frames = 0;
        while off + 12 <= data.len() {
            let size = u32::from_le_bytes(data[off..off + 4].try_into().unwrap()) as usize;
            off += 12;
            assert!(off + size <= data.len());
            let decoded = decoder.send(&data[off..off + size]).unwrap();
            for f in decoded {
                assert_eq!(f.width, 64);
                assert_eq!(f.height, 64);
                assert_eq!(f.rgba.len(), 64 * 64 * 4);
                // Solid red: first pixel should be strongly red.
                assert!(f.rgba[0] > 150, "r={}", f.rgba[0]);
                assert!(f.rgba[1] < 100, "g={}", f.rgba[1]);
                frames += 1;
            }
            off += size;
        }
        frames += decoder.flush().unwrap().len();
        assert!(frames >= 1, "expected at least one decoded frame");
    }

    #[test]
    fn extracts_mp4_av1_samples() {
        let data = include_bytes!("../tests/fixtures/test.mp4");
        let track = mp4_video_track(data).unwrap().expect("video track");
        assert!(track.is_av1);
        assert_eq!(track.width, 64);
        assert_eq!(track.height, 64);
        assert!(!track.samples.is_empty());
        let frames = decode_av1_track(&track).unwrap();
        assert!(!frames.is_empty());
        assert_eq!(frames[0].1.width, 64);
    }
}
