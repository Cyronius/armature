/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Connects a player to a media element.

use std::cell::Cell;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use servo_base::generic_channel::{GenericCallback, TryReceiveError, channel};
use servo_config::pref;
use servo_media_player::audio::AudioRenderer;
use servo_media_player::metadata::Metadata;
use servo_media_player::video::{
    Buffer, ColorMatrix, VideoFrame, VideoFrameData, VideoFrameRenderer,
};
use servo_media_player::{PlaybackState, PlayerError, PlayerEvent, SeekLock};
use servo_media_streams::registry::MediaStreamId;
use servo_media_traits::{MediaInstance, MediaInstanceError};
use yuv::{YuvRange, YuvStandardMatrix};

use crate::decoder::Planes;
use crate::lock;
use crate::player::{Event, Host, Player};
use crate::sound::{OutputFormat, Target};
use crate::stream::PushResult;

pub(crate) struct PagePlayer {
    id: usize,
    player: Player,
    callback: GenericCallback<PlayerEvent>,
    is_closed: Arc<AtomicBool>,
    wants_to_play: Cell<bool>,
    is_suspended: Cell<bool>,
    is_muted: Cell<bool>,
    is_tab_muted: Cell<bool>,
}

impl PagePlayer {
    pub(crate) fn new(
        id: usize,
        callback: GenericCallback<PlayerEvent>,
        video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
        audio_renderer: Option<Arc<Mutex<dyn AudioRenderer>>>,
    ) -> Self {
        let is_closed = Arc::new(AtomicBool::new(false));
        let host = ElementHost {
            callback: callback.clone(),
            video_renderer,
            is_closed: is_closed.clone(),
        };
        let target = match audio_renderer {
            Some(renderer) => {
                let rate = lock(&renderer).sample_rate();
                Target::Page {
                    format: OutputFormat { rate, channels: 2 },
                    render: Arc::new(move |samples| lock(&renderer).render(samples, 2)),
                }
            },
            None if pref!(media_sound_device_enabled) => Target::Device,
            None => Target::Silence,
        };
        Self {
            id,
            player: Player::new(Box::new(host), target),
            callback,
            is_closed,
            wants_to_play: Cell::new(false),
            is_suspended: Cell::new(false),
            is_muted: Cell::new(false),
            is_tab_muted: Cell::new(false),
        }
    }

    fn update_playing(&self) {
        self.player
            .set_playing(self.wants_to_play.get() && !self.is_suspended.get());
    }

    fn update_muted(&self) {
        self.player
            .set_muted(self.is_muted.get() || self.is_tab_muted.get());
    }

    fn close(&self) {
        self.is_closed.store(true, Ordering::Relaxed);
        self.player.close();
    }
}

impl Drop for PagePlayer {
    fn drop(&mut self) {
        self.close();
    }
}

impl servo_media_player::Player for PagePlayer {
    fn play(&self) -> Result<(), PlayerError> {
        self.wants_to_play.set(true);
        self.update_playing();
        Ok(())
    }

    fn pause(&self) -> Result<(), PlayerError> {
        self.wants_to_play.set(false);
        self.update_playing();
        Ok(())
    }

    fn paused(&self) -> bool {
        !self.player.is_playing()
    }

    fn can_resume(&self) -> bool {
        true
    }

    fn stop(&self) -> Result<(), PlayerError> {
        self.close();
        Ok(())
    }

    fn seek(&self, time: f64) -> Result<(), PlayerError> {
        self.player.seek(time);
        Ok(())
    }

    fn seekable(&self) -> Vec<Range<f64>> {
        self.player.seekable()
    }

    fn set_mute(&self, is_muted: bool) -> Result<(), PlayerError> {
        self.is_muted.set(is_muted);
        self.update_muted();
        Ok(())
    }

    fn muted(&self) -> bool {
        self.is_muted.get()
    }

    fn set_volume(&self, volume: f64) -> Result<(), PlayerError> {
        self.player.set_volume(volume);
        Ok(())
    }

    fn volume(&self) -> f64 {
        self.player.volume()
    }

    fn set_input_size(&self, size: u64) -> Result<(), PlayerError> {
        self.player.set_size(size);
        Ok(())
    }

    fn set_seekable(&self, is_seekable: bool) -> Result<(), PlayerError> {
        self.player.set_ranges_supported(is_seekable);
        // The element keeps each new response back until the player asks for it.
        self.callback
            .send(PlayerEvent::NeedData)
            .map_err(|error| PlayerError::Backend(error.to_string()))
    }

    fn set_download_buffering_enabled(&self, _: bool) -> Result<(), PlayerError> {
        Ok(())
    }

    fn set_playback_rate(&self, rate: f64) -> Result<(), PlayerError> {
        self.player.set_speed(rate);
        Ok(())
    }

    fn playback_rate(&self) -> f64 {
        self.player.speed()
    }

    fn push_data(&self, data: Vec<u8>) -> Result<(), PlayerError> {
        match self.player.push(&data) {
            PushResult::Continue => Ok(()),
            PushResult::Enough => Err(PlayerError::EnoughData),
        }
    }

    fn end_of_stream(&self) -> Result<(), PlayerError> {
        self.player.end_of_response();
        Ok(())
    }

    fn buffered(&self) -> Vec<Range<f64>> {
        self.player.buffered()
    }

    fn set_stream(&self, _: &MediaStreamId, _: bool) -> Result<(), PlayerError> {
        Err(PlayerError::SetStreamFailed)
    }

    fn render_use_gl(&self) -> bool {
        false
    }

    fn set_audio_track(&self, index: i32, is_enabled: bool) -> Result<(), PlayerError> {
        let index = usize::try_from(index).map_err(|_| PlayerError::SetTrackFailed)?;
        self.player.select_track(false, index, is_enabled);
        Ok(())
    }

    fn set_video_track(&self, index: i32, is_enabled: bool) -> Result<(), PlayerError> {
        let index = usize::try_from(index).map_err(|_| PlayerError::SetTrackFailed)?;
        self.player.select_track(true, index, is_enabled);
        Ok(())
    }
}

impl MediaInstance for PagePlayer {
    fn get_id(&self) -> usize {
        self.id
    }

    fn mute(&self, is_muted: bool) -> Result<(), MediaInstanceError> {
        self.is_tab_muted.set(is_muted);
        self.update_muted();
        Ok(())
    }

    fn suspend(&self) -> Result<(), MediaInstanceError> {
        self.is_suspended.set(true);
        self.update_playing();
        Ok(())
    }

    fn resume(&self) -> Result<(), MediaInstanceError> {
        self.is_suspended.set(false);
        self.update_playing();
        Ok(())
    }
}

struct ElementHost {
    callback: GenericCallback<PlayerEvent>,
    video_renderer: Option<Arc<Mutex<dyn VideoFrameRenderer>>>,
    is_closed: Arc<AtomicBool>,
}

impl ElementHost {
    fn show(&self, planes: Planes) -> Option<PlayerEvent> {
        let renderer = self.video_renderer.as_ref()?;
        let (width, height) = (planes.width as i32, planes.height as i32);
        let frame = VideoFrame::new(width, height, Arc::new(planes))?;
        lock(renderer).render(frame);
        Some(PlayerEvent::VideoFrameUpdated)
    }
}

impl Host for ElementHost {
    fn send(&self, event: Event) {
        let event = match event {
            Event::Described(description) => PlayerEvent::MetadataUpdated(Metadata {
                duration: description.duration,
                width: description.width,
                height: description.height,
                format: String::new(),
                is_seekable: true,
                video_tracks: description.video_tracks,
                audio_tracks: description.audio_tracks,
                is_live: false,
                title: None,
            }),
            Event::DurationChanged(duration) => PlayerEvent::DurationChanged(duration),
            Event::PlayingChanged(true) => PlayerEvent::StateChanged(PlaybackState::Playing),
            Event::PlayingChanged(false) => PlayerEvent::StateChanged(PlaybackState::Paused),
            Event::Picture(planes) => match self.show(planes) {
                Some(event) => event,
                None => return,
            },
            Event::Position(position) => PlayerEvent::PositionChanged(position),
            Event::SeekDone(position) => PlayerEvent::SeekDone(position),
            Event::Ended => PlayerEvent::EndOfStream,
            Event::Failed(message) => PlayerEvent::Error(message),
        };
        let _ = self.callback.send(event);
    }

    fn request(&self, position: u64, started: &mut dyn FnMut(bool)) {
        let Some((lock_channel, answers)) = channel() else {
            return;
        };
        let event = PlayerEvent::SeekData(position, SeekLock { lock_channel });
        if self.callback.send(event).is_err() {
            return;
        }
        // A closed element never answers, so this thread looks for that too.
        while !self.is_closed.load(Ordering::Relaxed) {
            match answers.try_recv_timeout(Duration::from_millis(100)) {
                Ok((is_ok, acknowledge)) => {
                    started(is_ok);
                    let _ = acknowledge.send(());
                    return;
                },
                Err(TryReceiveError::Empty) => {},
                Err(TryReceiveError::ReceiveError(_)) => return,
            }
        }
    }
}

impl Buffer for Planes {
    fn to_vec(&self) -> Option<VideoFrameData> {
        Some(VideoFrameData::Planar {
            luma: self.luma.clone(),
            blue: self.blue.clone(),
            red: self.red.clone(),
            matrix: match self.matrix {
                YuvStandardMatrix::Bt709 => ColorMatrix::Bt709,
                YuvStandardMatrix::Bt2020 => ColorMatrix::Bt2020,
                _ => ColorMatrix::Bt601,
            },
            is_full_range: self.range == YuvRange::Full,
        })
    }

    fn to_bgra(&self) -> Option<Vec<u8>> {
        Planes::to_bgra(self)
    }
}
