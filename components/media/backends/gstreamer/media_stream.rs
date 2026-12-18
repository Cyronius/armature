/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::any::Any;
use std::sync::{Arc, LazyLock, Mutex};

use glib::BoolError;
use gstreamer;
use gstreamer::prelude::*;
use servo_media_streams::registry::{
    MediaStreamId, get_stream, register_stream, unregister_stream,
};
use servo_media_streams::{
    MediaOutput, MediaSocket, MediaStream, MediaStreamType, VideoFrameSource,
};

use super::BACKEND_BASE_TIME;

pub static RTP_CAPS_OPUS: LazyLock<gstreamer::Caps> = LazyLock::new(|| {
    gstreamer::Caps::builder("application/x-rtp")
        .field("media", "audio")
        .field("encoding-name", "OPUS")
        .build()
});

pub static RTP_CAPS_VP8: LazyLock<gstreamer::Caps> = LazyLock::new(|| {
    gstreamer::Caps::builder("application/x-rtp")
        .field("media", "video")
        .field("encoding-name", "VP8")
        .build()
});

pub struct GStreamerMediaStream {
    id: Option<MediaStreamId>,
    type_: MediaStreamType,
    elements: Vec<gstreamer::Element>,
    pipeline: Option<gstreamer::Pipeline>,
    owns_pipeline: bool,
}

impl MediaStream for GStreamerMediaStream {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_mut_any(&mut self) -> &mut dyn Any {
        self
    }

    fn set_id(&mut self, id: MediaStreamId) {
        self.id = Some(id);
    }

    fn ty(&self) -> MediaStreamType {
        self.type_
    }
}

impl GStreamerMediaStream {
    pub fn new(type_: MediaStreamType, mut elements: Vec<gstreamer::Element>) -> Self {
        elements.push(
            gstreamer::ElementFactory::make("tee")
                .property("allow-not-linked", true)
                .build()
                .expect("GStreamer core tee element"),
        );
        Self {
            id: None,
            type_,
            elements,
            pipeline: None,
            owns_pipeline: false,
        }
    }

    pub fn caps(&self) -> &gstreamer::Caps {
        match self.type_ {
            MediaStreamType::Audio => &RTP_CAPS_OPUS,
            MediaStreamType::Video => &RTP_CAPS_VP8,
        }
    }

    pub fn caps_with_payload(&self, payload: i32) -> gstreamer::Caps {
        match self.type_ {
            MediaStreamType::Audio => gstreamer::Caps::builder("application/x-rtp")
                .field("media", "audio")
                .field("encoding-name", "OPUS")
                .field("payload", payload)
                .build(),
            MediaStreamType::Video => gstreamer::Caps::builder("application/x-rtp")
                .field("media", "video")
                .field("encoding-name", "VP8")
                .field("payload", payload)
                .build(),
        }
    }

    pub fn src_element(&self) -> gstreamer::Element {
        self.elements.last().unwrap().clone()
    }

    pub fn attach_to_pipeline(&mut self, pipeline: &gstreamer::Pipeline) {
        assert!(self.pipeline.is_none());
        let elements: Vec<_> = self.elements.iter().collect();
        pipeline.add_many(&elements[..]).unwrap();
        gstreamer::Element::link_many(&elements[..]).unwrap();
        for element in elements {
            element.sync_state_with_parent().unwrap();
        }
        self.pipeline = Some(pipeline.clone());
    }

    pub fn pipeline_or_new(&mut self) -> gstreamer::Pipeline {
        match self.pipeline {
            Some(ref pipeline) => pipeline.clone(),
            _ => {
                let pipeline =
                    gstreamer::Pipeline::with_name("gstreamermediastream fresh pipeline");
                let clock = gstreamer::SystemClock::obtain();
                pipeline.set_start_time(gstreamer::ClockTime::NONE);
                pipeline.set_base_time(*BACKEND_BASE_TIME);
                pipeline.use_clock(Some(&clock));
                self.attach_to_pipeline(&pipeline);
                self.owns_pipeline = true;
                pipeline
            },
        }
    }

    pub fn create_video() -> MediaStreamId {
        let videotestsrc = gstreamer::ElementFactory::make("videotestsrc")
            .property_from_str("pattern", "ball")
            .property("is-live", true)
            .build()
            .unwrap();
        Self::create_video_from(videotestsrc)
    }

    /// Attaches encoding adapters to the stream, returning the source element when successful.
    pub fn encoded(&mut self) -> Result<gstreamer::Element, BoolError> {
        let pipeline = self
            .pipeline
            .as_ref()
            .expect("GStreamerMediaStream::encoded() should not be called without a pipeline");
        let src = self.src_element();
        let elements = rtp_elements(self.type_, self.caps(), None)?;
        pipeline.add_many(&elements)?;
        gstreamer::Element::link_many(std::iter::once(&src).chain(&elements))?;
        for element in &elements {
            element.sync_state_with_parent()?;
        }
        Ok(elements.last().expect("RTP chain has a capsfilter").clone())
    }

    pub(crate) fn rtp_branch(
        &mut self,
        output: &RtpOutput,
    ) -> Result<RtpBranch, servo_media_webrtc::WebRtcError> {
        let input_pipeline = self.pipeline_or_new();
        let tee = self.src_element();
        let queue = gstreamer::ElementFactory::make("queue")
            .property_from_str("leaky", "downstream")
            .build()?;
        let proxy_sink = gstreamer::ElementFactory::make("proxysink").build()?;
        let proxy_src = gstreamer::ElementFactory::make("proxysrc")
            .property("proxysink", &proxy_sink)
            .build()?;
        let tee_pad = tee
            .request_pad_simple("src_%u")
            .ok_or("Cannot request media source pad")?;
        let mut branch = RtpBranch {
            input_pipeline,
            output_pipeline: output.pipeline.clone(),
            tee,
            tee_pad,
            input: [queue, proxy_sink],
            proxy_src,
            selector: output.selector.clone(),
            selector_pad: None,
        };
        let sink = branch
            .selector
            .request_pad_simple("sink_%u")
            .ok_or("Cannot request RTP input pad")?;
        branch.selector_pad = Some(sink.clone());
        branch.output_pipeline.add(&branch.proxy_src)?;
        branch
            .proxy_src
            .static_pad("src")
            .ok_or("Proxy source has no source pad")?
            .link(&sink)?;
        branch.input_pipeline.add_many(&branch.input)?;
        gstreamer::Element::link_many(&branch.input)?;
        branch.tee_pad.link(
            &branch.input[0]
                .static_pad("sink")
                .ok_or("Queue has no sink pad")?,
        )?;
        for element in std::iter::once(&branch.proxy_src).chain(&branch.input) {
            element.sync_state_with_parent()?;
        }
        branch.input_pipeline.set_state(gstreamer::State::Playing)?;
        Ok(branch)
    }

    pub fn create_video_from(source: gstreamer::Element) -> MediaStreamId {
        let videoconvert = gstreamer::ElementFactory::make("videoconvert")
            .build()
            .unwrap();
        let queue = gstreamer::ElementFactory::make("queue").build().unwrap();

        register_stream(Arc::new(Mutex::new(GStreamerMediaStream::new(
            MediaStreamType::Video,
            vec![source, videoconvert, queue],
        ))))
    }

    pub(crate) fn create_video_frame_source() -> Option<(MediaStreamId, Box<dyn VideoFrameSource>)>
    {
        let source = gstreamer::ElementFactory::make("appsrc")
            .property("is-live", true)
            .property("format", gstreamer::Format::Time)
            .property("do-timestamp", true)
            .build()
            .ok()?
            .downcast::<gstreamer_app::AppSrc>()
            .ok()?;
        let stream = Self::create_video_from(source.clone().upcast());
        Some((stream, Box::new(GStreamerVideoFrameSource(source))))
    }

    pub fn create_audio() -> MediaStreamId {
        let audiotestsrc = gstreamer::ElementFactory::make("audiotestsrc")
            .property_from_str("wave", "sine")
            .property("is-live", true)
            .build()
            .unwrap();

        Self::create_audio_from(audiotestsrc)
    }

    pub fn create_audio_from(source: gstreamer::Element) -> MediaStreamId {
        let queue = gstreamer::ElementFactory::make("queue").build().unwrap();
        let audioconvert = gstreamer::ElementFactory::make("audioconvert")
            .build()
            .unwrap();
        let audioresample = gstreamer::ElementFactory::make("audioresample")
            .build()
            .unwrap();
        let queue2 = gstreamer::ElementFactory::make("queue").build().unwrap();

        register_stream(Arc::new(Mutex::new(GStreamerMediaStream::new(
            MediaStreamType::Audio,
            vec![source, queue, audioconvert, audioresample, queue2],
        ))))
    }

    pub fn create_proxy(ty: MediaStreamType) -> (MediaStreamId, GstreamerMediaSocket) {
        let proxy_sink = gstreamer::ElementFactory::make("proxysink")
            .build()
            .unwrap();
        let proxy_src = gstreamer::ElementFactory::make("proxysrc")
            .property("proxysink", &proxy_sink)
            .build()
            .unwrap();
        let stream = match ty {
            MediaStreamType::Audio => Self::create_audio_from(proxy_src),
            MediaStreamType::Video => Self::create_video_from(proxy_src),
        };

        (stream, GstreamerMediaSocket { proxy_sink })
    }
}

struct GStreamerVideoFrameSource(gstreamer_app::AppSrc);

impl VideoFrameSource for GStreamerVideoFrameSource {
    fn push_frame(&self, width: u32, height: u32, rgba: Arc<[u8]>) -> bool {
        let (Ok(width), Ok(height)) = (i32::try_from(width), i32::try_from(height)) else {
            return false;
        };
        if width == 0
            || height == 0
            || (width as usize)
                .checked_mul(height as usize)
                .and_then(|pixels| pixels.checked_mul(4))
                != Some(rgba.len())
        {
            return false;
        }
        // Avoid accumulating readbacks while there is no consumer or it has fallen behind.
        if self.0.current_level_bytes() >= rgba.len() as u64 * 2 {
            return false;
        }
        let caps = gstreamer::Caps::builder("video/x-raw")
            .field("format", "RGBA")
            .field("width", width)
            .field("height", height)
            .field("framerate", gstreamer::Fraction::new(0, 1))
            .build();
        let buffer = gstreamer::Buffer::from_slice(rgba);
        let sample = gstreamer::Sample::builder()
            .buffer(&buffer)
            .caps(&caps)
            .build();
        self.0.push_sample(&sample).is_ok()
    }
}

fn rtp_elements(
    kind: MediaStreamType,
    caps: &gstreamer::Caps,
    payload: Option<(i32, u32)>,
) -> Result<Vec<gstreamer::Element>, BoolError> {
    let (encoder, mut payloader) = match kind {
        MediaStreamType::Video => (
            gstreamer::ElementFactory::make("vp8enc")
                .property("deadline", 1i64)
                .property_from_str("error-resilient", "default")
                .property("cpu-used", -16i32)
                .property("lag-in-frames", 0i32)
                .build()?,
            gstreamer::ElementFactory::make("rtpvp8pay")
                .property_from_str("picture-id-mode", "15-bit"),
        ),
        MediaStreamType::Audio => (
            gstreamer::ElementFactory::make("opusenc").build()?,
            gstreamer::ElementFactory::make("rtpopuspay"),
        ),
    };
    if let Some((payload, ssrc)) = payload {
        payloader = payloader
            .property("pt", payload as u32)
            .property("ssrc", ssrc);
    }
    Ok(vec![
        encoder,
        payloader.property("mtu", 1200u32).build()?,
        gstreamer::ElementFactory::make("queue").build()?,
        gstreamer::ElementFactory::make("capsfilter")
            .property("caps", caps)
            .build()?,
    ])
}

/// Keeps the encoder and RTP sequence alive while the sender changes tracks.
pub(crate) struct RtpOutput {
    pipeline: gstreamer::Pipeline,
    selector: gstreamer::Element,
    elements: Vec<gstreamer::Element>,
}

impl RtpOutput {
    pub(crate) fn new(
        pipeline: &gstreamer::Pipeline,
        kind: MediaStreamType,
        caps: &gstreamer::Caps,
        payload: i32,
        ssrc: u32,
    ) -> Result<Self, servo_media_webrtc::WebRtcError> {
        let selector = gstreamer::ElementFactory::make("input-selector")
            .property_from_str("sync-mode", "clock")
            .build()?;
        let mut elements = vec![selector.clone()];
        elements.extend(rtp_elements(kind, caps, Some((payload, ssrc)))?);
        let output = Self {
            pipeline: pipeline.clone(),
            selector,
            elements,
        };
        pipeline.add_many(&output.elements)?;
        gstreamer::Element::link_many(&output.elements)?;
        Ok(output)
    }

    pub(crate) fn source_pad(&self) -> gstreamer::Pad {
        self.elements
            .last()
            .and_then(|element| element.static_pad("src"))
            .expect("The capsfilter always exposes a source pad")
    }

    pub(crate) fn start(&self) -> Result<(), servo_media_webrtc::WebRtcError> {
        for element in self.elements.iter().rev() {
            element.sync_state_with_parent()?;
        }
        Ok(())
    }
}

impl Drop for RtpOutput {
    fn drop(&mut self) {
        for element in self.elements.iter().rev() {
            remove_element(&self.pipeline, element);
        }
    }
}

/// One independently removable RTP consumer of a MediaStream source.
pub(crate) struct RtpBranch {
    input_pipeline: gstreamer::Pipeline,
    output_pipeline: gstreamer::Pipeline,
    tee: gstreamer::Element,
    tee_pad: gstreamer::Pad,
    input: [gstreamer::Element; 2],
    proxy_src: gstreamer::Element,
    selector: gstreamer::Element,
    selector_pad: Option<gstreamer::Pad>,
}

impl RtpBranch {
    pub(crate) fn select(&self) {
        self.selector.set_property("active-pad", &self.selector_pad);
    }
}

impl Drop for RtpBranch {
    fn drop(&mut self) {
        self.tee.release_request_pad(&self.tee_pad);
        if let Some(pad) = &self.selector_pad {
            self.selector.release_request_pad(pad);
        }
        remove_element(&self.output_pipeline, &self.proxy_src);
        for element in self.input.iter().rev() {
            remove_element(&self.input_pipeline, element);
        }
    }
}

fn remove_element(pipeline: &gstreamer::Pipeline, element: &gstreamer::Element) {
    if element.parent().is_some() {
        let _ = element.set_state(gstreamer::State::Null);
        let _ = pipeline.remove(element);
    }
}

impl Drop for GStreamerMediaStream {
    fn drop(&mut self) {
        if self.owns_pipeline
            && let Some(pipeline) = &self.pipeline
        {
            let _ = pipeline.set_state(gstreamer::State::Null);
        }
        if let Some(ref id) = self.id {
            unregister_stream(id);
        }
    }
}

#[derive(Default)]
pub struct MediaSink {
    streams: Vec<Arc<Mutex<dyn MediaStream>>>,
}

impl MediaOutput for MediaSink {
    fn add_stream(&mut self, stream: &MediaStreamId) {
        let stream = get_stream(stream).expect("Media streams registry does not contain such ID");
        {
            let mut stream = stream.lock().unwrap();
            let stream = stream
                .as_mut_any()
                .downcast_mut::<GStreamerMediaStream>()
                .unwrap();
            let pipeline = stream.pipeline_or_new();
            let last_element = stream.elements.last();
            let last_element = last_element.as_ref().unwrap();
            let sink = match stream.type_ {
                MediaStreamType::Audio => "autoaudiosink",
                MediaStreamType::Video => "autovideosink",
            };
            let sink = gstreamer::ElementFactory::make(sink).build().unwrap();
            pipeline.add(&sink).unwrap();
            gstreamer::Element::link_many(&[last_element, &sink][..]).unwrap();

            pipeline.set_state(gstreamer::State::Playing).unwrap();
            sink.sync_state_with_parent().unwrap();
        }
        self.streams.push(stream.clone());
    }
}

pub struct GstreamerMediaSocket {
    proxy_sink: gstreamer::Element,
}

impl GstreamerMediaSocket {
    pub fn proxy_sink(&self) -> &gstreamer::Element {
        &self.proxy_sink
    }
}

impl MediaSocket for GstreamerMediaSocket {
    fn as_any(&self) -> &dyn Any {
        self
    }
}
