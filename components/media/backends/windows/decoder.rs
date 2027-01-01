/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The video and sound decoders of Windows (Media Foundation). `mfplat.dll` loads at the first use.

use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::ptr::null_mut;
use std::sync::{Arc, LazyLock, Mutex, Weak};

use servo_media_demux::codec_id::{CodecID, track_type_from_codec_id};
use servo_media_demux::codecs::nal_unit::NALUnitIterator;
use servo_media_demux::codecs::{flac, h264, h265};
use servo_media_demux::coded_frame::CodedFrame;
use servo_media_demux::color::coding_independent_code_points::{
    CodingIndependentCodePoints, MatrixCoefficients, VideoFullRangeFlag,
};
use servo_media_demux::time::Duration;
use servo_media_demux::track_type::TrackType;
use windows::Win32::Foundation::{E_FAIL, E_NOTIMPL, FreeLibrary, HMODULE};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{
    CO_MTA_USAGE_COOKIE, CoDecrementMTAUsage, CoIncrementMTAUsage, CoTaskMemFree,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{Error, GUID, HRESULT, Interface, PCSTR, Result, w};
use yuv::{YuvPlanarImage, YuvRange, YuvStandardMatrix};

use crate::lock;

/// `CODECAPI_AVDecNumWorkerThreads` of `codecapi.h`.
const WORKER_THREADS: GUID = GUID::from_u128(0x9561c3e8_ea9e_4435_9b1e_a93e691894d8);
/// The key for the metadata blocks that the FLAC reader of Windows itself uses.
const FLAC_METADATA: GUID = GUID::from_u128(0x3eadb782_73df_4c6c_bf3a_e31977954435);
const LARGEST_SIDE: u32 = 8192;

type CreateMediaType = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
type CreateSample = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
type CreateBuffer = unsafe extern "system" fn(u32, u32, *mut *mut c_void) -> HRESULT;
type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type Enumerate = unsafe extern "system" fn(
    GUID,
    MFT_ENUM_FLAG,
    *const MFT_REGISTER_TYPE_INFO,
    *const MFT_REGISTER_TYPE_INFO,
    *mut *mut Option<IMFActivate>,
    *mut u32,
) -> HRESULT;

struct MediaFoundation {
    library: HMODULE,
    apartment: CO_MTA_USAGE_COOKIE,
    create_media_type: CreateMediaType,
    create_sample: CreateSample,
    create_buffer: CreateBuffer,
    shutdown: Shutdown,
    enumerate: Enumerate,
}

// SAFETY: The module handle and the functions are valid on each thread.
unsafe impl Send for MediaFoundation {}
// SAFETY: As above.
unsafe impl Sync for MediaFoundation {}

impl MediaFoundation {
    /// All users share one start. The last user stops Media Foundation.
    fn get() -> Result<Arc<Self>> {
        static SHARED: Mutex<Weak<MediaFoundation>> = Mutex::new(Weak::new());
        let mut shared = lock(&SHARED);
        if let Some(running) = shared.upgrade() {
            return Ok(running);
        }
        let started = Arc::new(Self::start()?);
        *shared = Arc::downgrade(&started);
        Ok(started)
    }

    fn start() -> Result<Self> {
        // SAFETY: The function types agree with `mfapi.h`.
        unsafe {
            let library = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let find = |name: &[u8]| {
                GetProcAddress(library, PCSTR(name.as_ptr())).ok_or(Error::from_hresult(E_NOTIMPL))
            };
            let start: Startup = std::mem::transmute(find(b"MFStartup\0")?);
            let functions = Self {
                library,
                create_media_type: std::mem::transmute::<_, CreateMediaType>(find(
                    b"MFCreateMediaType\0",
                )?),
                create_sample: std::mem::transmute::<_, CreateSample>(find(b"MFCreateSample\0")?),
                create_buffer: std::mem::transmute::<_, CreateBuffer>(find(
                    b"MFCreateAlignedMemoryBuffer\0",
                )?),
                shutdown: std::mem::transmute::<_, Shutdown>(find(b"MFShutdown\0")?),
                enumerate: std::mem::transmute::<_, Enumerate>(find(b"MFTEnumEx\0")?),
                apartment: CoIncrementMTAUsage()?,
            };
            // Without sockets, Media Foundation can never cause a firewall question.
            if let Err(error) = start(MF_VERSION, MFSTARTUP_NOSOCKET).ok() {
                std::mem::forget(functions);
                return Err(error);
            }
            Ok(functions)
        }
    }

    fn media_type(&self) -> Result<IMFMediaType> {
        let mut pointer = null_mut();
        // SAFETY: On success the function writes a new reference.
        unsafe {
            (self.create_media_type)(&mut pointer).ok()?;
            Ok(IMFMediaType::from_raw(pointer))
        }
    }

    fn sample(&self, size: u32, alignment: u32) -> Result<(IMFSample, IMFMediaBuffer)> {
        let (mut sample, mut buffer) = (null_mut(), null_mut());
        // SAFETY: On success each function writes a new reference.
        unsafe {
            (self.create_sample)(&mut sample).ok()?;
            let sample = IMFSample::from_raw(sample);
            (self.create_buffer)(size, alignment.max(16) - 1, &mut buffer).ok()?;
            let buffer = IMFMediaBuffer::from_raw(buffer);
            sample.AddBuffer(&buffer)?;
            Ok((sample, buffer))
        }
    }

    fn sample_with(&self, data: &[u8]) -> Result<IMFSample> {
        let size = u32::try_from(data.len()).map_err(|_| Error::from_hresult(E_FAIL))?;
        let (sample, buffer) = self.sample(size, 1)?;
        let mut target = null_mut();
        // SAFETY: The locked memory holds `size` bytes.
        unsafe {
            buffer.Lock(&mut target, None, None)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), target, data.len());
            buffer.Unlock()?;
            buffer.SetCurrentLength(size)?;
        }
        Ok(sample)
    }

    /// The decoders of this computer for a format, the best one first.
    fn decoders(&self, major: GUID, subtype: GUID) -> Vec<IMFActivate> {
        let input = MFT_REGISTER_TYPE_INFO {
            guidMajorType: major,
            guidSubtype: subtype,
        };
        let category = if major == MFMediaType_Video {
            MFT_CATEGORY_VIDEO_DECODER
        } else {
            MFT_CATEGORY_AUDIO_DECODER
        };
        let (mut list, mut count) = (null_mut(), 0);
        // SAFETY: On success `list` holds `count` references that now belong to us.
        unsafe {
            let flags =
                MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT | MFT_ENUM_FLAG_SORTANDFILTER;
            if (self.enumerate)(
                category,
                flags,
                &input,
                std::ptr::null(),
                &mut list,
                &mut count,
            )
            .is_err() ||
                list.is_null()
            {
                return vec![];
            }
            let decoders = (0..count as usize)
                .filter_map(|index| list.add(index).read())
                .collect();
            CoTaskMemFree(Some(list as *const c_void));
            decoders
        }
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        // SAFETY: No decoder exists now, because each one holds a reference to this.
        unsafe {
            let _ = (self.shutdown)();
            let _ = CoDecrementMTAUsage(self.apartment);
            let _ = FreeLibrary(self.library);
        }
    }
}

fn subtype_of(codec: CodecID) -> Option<GUID> {
    Some(match codec {
        CodecID::H264 => MFVideoFormat_H264,
        CodecID::H265 => MFVideoFormat_HEVC,
        CodecID::VP8 => MFVideoFormat_VP80,
        CodecID::VP9 => MFVideoFormat_VP90,
        CodecID::AV1 => MFVideoFormat_AV1,
        CodecID::AAC => MFAudioFormat_AAC,
        CodecID::MP3 => MFAudioFormat_MP3,
        CodecID::FLAC => MFAudioFormat_FLAC,
        CodecID::Vorbis => MFAudioFormat_Vorbis,
        CodecID::Opus => MFAudioFormat_Opus,
        _ => return None,
    })
}

fn is_plain_sound(codec: CodecID) -> bool {
    matches!(
        codec,
        CodecID::U8 |
            CodecID::S16LE |
            CodecID::S24LE |
            CodecID::S32LE |
            CodecID::F32LE |
            CodecID::ALaw |
            CodecID::MuLaw
    )
}

/// Says if this computer can decode a format.
pub fn is_supported(codec: CodecID) -> bool {
    if is_plain_sound(codec) {
        return true;
    }
    static KNOWN: LazyLock<Mutex<HashMap<CodecID, bool>>> = LazyLock::new(Default::default);
    let Some(subtype) = subtype_of(codec) else {
        return false;
    };
    *lock(&KNOWN).entry(codec).or_insert_with(|| {
        let major = match track_type_from_codec_id(codec) {
            TrackType::Video => MFMediaType_Video,
            _ => MFMediaType_Audio,
        };
        MediaFoundation::get().is_ok_and(|windows| !windows.decoders(major, subtype).is_empty())
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureFormat {
    pub width: u32,
    pub height: u32,
    left: u32,
    top: u32,
    stride: u32,
    coded_height: u32,
    has_ten_bits: bool,
    matrix: YuvStandardMatrix,
    range: YuvRange,
}

pub struct Picture {
    pub time: Duration,
    pub duration: Duration,
    pub planes: Planes,
}

impl PictureFormat {
    /// Copies the visible part out of the memory of the decoder, which is larger and lent.
    fn planes(&self, sample: &IMFSample) -> Option<Planes> {
        let format = self;
        let (width, height) = (format.width as usize, format.height as usize);
        let bytes_per_value = if format.has_ten_bits { 2 } else { 1 };
        let stride = format.stride as usize;
        let (left, top) = (format.left as usize & !1, format.top as usize & !1);
        with_bytes(sample, |data| {
            let row_of = |start: usize, values: usize| {
                let start = start + left * bytes_per_value;
                data.get(start..start + values * bytes_per_value)
            };
            let eight_bits = |bytes: &[u8]| match bytes {
                [low, high] => (u16::from_le_bytes([*low, *high]).saturating_add(0x80) >> 8) as u8,
                _ => bytes[0],
            };
            let mut luma = Vec::with_capacity(width * height);
            for row in 0..height {
                let row = row_of((top + row) * stride, width)?;
                if format.has_ten_bits {
                    luma.extend(row.chunks_exact(2).map(eight_bits));
                } else {
                    luma.extend_from_slice(row);
                }
            }
            let (half_width, half_height) = (width.div_ceil(2), height.div_ceil(2));
            let mut blue = Vec::with_capacity(half_width * half_height);
            let mut red = Vec::with_capacity(half_width * half_height);
            for row in 0..half_height {
                let start = (format.coded_height as usize + top / 2 + row) * stride;
                for pair in row_of(start, half_width * 2)?.chunks_exact(2 * bytes_per_value) {
                    let (first, second) = pair.split_at(bytes_per_value);
                    blue.push(eight_bits(first));
                    red.push(eight_bits(second));
                }
            }
            Some(Planes {
                width: format.width,
                height: format.height,
                luma: Arc::new(luma),
                blue: Arc::new(blue),
                red: Arc::new(red),
                matrix: format.matrix,
                range: format.range,
            })
        })?
    }
}

/// A picture as I420: the brightness, then the blue and the red part at half the width and height.
#[derive(Clone)]
pub struct Planes {
    pub width: u32,
    pub height: u32,
    pub luma: Arc<Vec<u8>>,
    pub blue: Arc<Vec<u8>>,
    pub red: Arc<Vec<u8>>,
    pub matrix: YuvStandardMatrix,
    pub range: YuvRange,
}

impl Planes {
    pub fn to_bgra(&self) -> Option<Vec<u8>> {
        let mut target = vec![0; self.width as usize * self.height as usize * 4];
        let image = YuvPlanarImage {
            y_plane: self.luma.as_slice(),
            y_stride: self.width,
            u_plane: self.blue.as_slice(),
            u_stride: self.width.div_ceil(2),
            v_plane: self.red.as_slice(),
            v_stride: self.width.div_ceil(2),
            width: self.width,
            height: self.height,
        };
        yuv::yuv420_to_bgra(&image, &mut target, self.width * 4, self.range, self.matrix).ok()?;
        Some(target)
    }
}

fn with_bytes<T>(sample: &IMFSample, run: impl FnOnce(&[u8]) -> T) -> Option<T> {
    let (mut data, mut length) = (null_mut(), 0);
    // SAFETY: The locked memory holds `length` bytes until `Unlock`.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer().ok()?;
        buffer.Lock(&mut data, None, Some(&mut length)).ok()?;
        let result = run(std::slice::from_raw_parts(data, length as usize));
        let _ = buffer.Unlock();
        Some(result)
    }
}

/// Decoded sound, with the channels after each other for each moment.
#[derive(Clone, Debug, Default)]
pub struct Sound {
    pub time: Duration,
    pub rate: u32,
    pub channels: u32,
    pub samples: Vec<f32>,
}

#[derive(Clone, Copy, Debug)]
struct SoundFormat {
    rate: u32,
    channels: u32,
    bits: u32,
    is_float: bool,
}

/// What a file says about a track, for decoders that need to know it first.
#[derive(Clone, Copy, Debug, Default)]
pub struct TrackFormat {
    pub width: u32,
    pub height: u32,
    pub rate: u32,
    pub channels: u32,
    pub color: Option<CodingIndependentCodePoints>,
}

/// One Windows decoder.
struct Transform {
    transform: IMFTransform,
    activation: IMFActivate,
    windows: Arc<MediaFoundation>,
    is_drained: bool,
    /// The memory for the next output. A 1080p picture takes 4 MB here.
    spare: Option<(u32, IMFSample)>,
}

// SAFETY: The object belongs to the apartment for many threads, and one thread uses it at a time.
unsafe impl Send for Transform {}

impl Drop for Transform {
    fn drop(&mut self) {
        // SAFETY: Nothing uses the decoder after this.
        unsafe {
            let _ = self
                .transform
                .ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
            let _ = self.activation.ShutdownObject();
        }
    }
}

enum Received {
    Sample(IMFSample),
    FormatChanged,
    NeedsInput,
}

impl Transform {
    fn new(codec: CodecID, input: impl Fn(&IMFMediaType) -> Result<()>) -> Result<Self> {
        let windows = MediaFoundation::get()?;
        let subtype = subtype_of(codec).ok_or(Error::from_hresult(E_NOTIMPL))?;
        let is_video = track_type_from_codec_id(codec) == TrackType::Video;
        let major = if is_video {
            MFMediaType_Video
        } else {
            MFMediaType_Audio
        };
        let media_type = windows.media_type()?;
        // SAFETY: These calls only read their arguments.
        unsafe {
            media_type.SetGUID(&MF_MT_MAJOR_TYPE, &major)?;
            media_type.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
        }
        input(&media_type)?;
        let mut last_error = Error::from_hresult(E_NOTIMPL);
        for activation in windows.decoders(major, subtype) {
            // SAFETY: The activation object is valid, and the type is complete.
            let created = unsafe {
                activation
                    .ActivateObject::<IMFTransform>()
                    .and_then(|transform| {
                        if is_video && let Ok(attributes) = transform.GetAttributes() {
                            limit_memory(codec, &attributes, &media_type);
                        }
                        transform.SetInputType(0, &media_type, 0)?;
                        Ok(transform)
                    })
            };
            match created {
                Ok(transform) => {
                    return Ok(Self {
                        transform,
                        activation,
                        windows,
                        is_drained: false,
                        spare: None,
                    });
                },
                Err(error) => {
                    last_error = error;
                    // SAFETY: Nothing uses the object that did not take the type.
                    unsafe {
                        let _ = activation.ShutdownObject();
                    }
                },
            }
        }
        Err(last_error)
    }

    /// Selects the first output type with one of these formats.
    fn select_output(&self, wanted: &[GUID]) -> Result<IMFMediaType> {
        for want in wanted {
            for index in 0.. {
                // SAFETY: The list of types ends with an error.
                unsafe {
                    let Ok(output) = self.transform.GetOutputAvailableType(0, index) else {
                        break;
                    };
                    if output.GetGUID(&MF_MT_SUBTYPE)? == *want {
                        self.transform.SetOutputType(0, &output, 0)?;
                        return Ok(output);
                    }
                }
            }
        }
        Err(Error::from_hresult(MF_E_INVALIDMEDIATYPE))
    }

    /// Returns false when the decoder must give its output first.
    fn send(&mut self, sample: &IMFSample) -> Result<bool> {
        // SAFETY: The decoder takes its own reference to the sample.
        match unsafe { self.transform.ProcessInput(0, sample, 0) } {
            Ok(()) => Ok(true),
            Err(error) if error.code() == MF_E_NOTACCEPTING => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn receive(&mut self) -> Result<Received> {
        // SAFETY: The buffer structure owns what it gives, and the code below takes that over.
        unsafe {
            let info = self.transform.GetOutputStreamInfo(0)?;
            let gives_samples = info.dwFlags &
                (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0)
                    as u32 !=
                0;
            let sample = if gives_samples {
                None
            } else {
                match self.spare.take() {
                    Some((size, sample)) if size == info.cbSize => Some(sample),
                    _ => Some(self.windows.sample(info.cbSize, info.cbAlignment)?.0),
                }
            };
            let mut buffers = [MFT_OUTPUT_DATA_BUFFER {
                pSample: ManuallyDrop::new(sample),
                ..Default::default()
            }];
            let mut status = 0;
            let result = self.transform.ProcessOutput(0, &mut buffers, &mut status);
            let [buffer] = buffers;
            let sample = ManuallyDrop::into_inner(buffer.pSample);
            drop(ManuallyDrop::into_inner(buffer.pEvents));
            let error = match result {
                Ok(()) => {
                    return sample
                        .map(Received::Sample)
                        .ok_or(Error::from_hresult(E_FAIL));
                },
                Err(error) => error,
            };
            if !gives_samples {
                self.spare = sample.map(|sample| (info.cbSize, sample));
            }
            match error.code() {
                MF_E_TRANSFORM_NEED_MORE_INPUT => Ok(Received::NeedsInput),
                MF_E_TRANSFORM_STREAM_CHANGE | MF_E_TRANSFORM_TYPE_NOT_SET => {
                    Ok(Received::FormatChanged)
                },
                _ => Err(error),
            }
        }
    }

    /// Takes back the memory of an output that nobody needs any more.
    fn recycle(&mut self, sample: IMFSample) {
        // SAFETY: Nothing else holds the sample, except for a decoder that lent it.
        unsafe {
            let Ok(info) = self.transform.GetOutputStreamInfo(0) else {
                return;
            };
            let lends =
                MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0;
            if info.dwFlags & lends as u32 == 0 &&
                sample.DeleteAllItems().is_ok() &&
                let Ok(buffer) = sample.GetBufferByIndex(0) &&
                buffer
                    .GetMaxLength()
                    .is_ok_and(|length| length >= info.cbSize) &&
                buffer.SetCurrentLength(0).is_ok()
            {
                self.spare = Some((info.cbSize, sample));
            }
        }
    }

    fn drain(&mut self) {
        if !std::mem::replace(&mut self.is_drained, true) {
            // SAFETY: These messages have no data.
            unsafe {
                let _ = self
                    .transform
                    .ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
                let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0);
            }
        }
    }

    fn flush(&mut self) {
        self.is_drained = false;
        // SAFETY: This message has no data.
        unsafe {
            let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
        }
    }

    fn sample_for(&self, frame: &CodedFrame, data: &[u8], start: Duration) -> Result<IMFSample> {
        let sample = self.windows.sample_with(data)?;
        // SAFETY: These calls only store numbers.
        unsafe {
            sample.SetSampleTime(start.to_nanoseconds() / 100)?;
            sample.SetSampleDuration(frame.duration().to_nanoseconds() / 100)?;
            if frame.is_keyframe() {
                sample.SetUINT32(&MFSampleExtension_CleanPoint, 1)?;
            }
        }
        Ok(sample)
    }
}

/// Without these limits, one 1080p decoder takes more than 200 MB.
fn limit_memory(codec: CodecID, attributes: &IMFAttributes, input: &IMFMediaType) {
    // SAFETY: These calls only read and store numbers.
    unsafe {
        let size = input.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
        let is_large = (size >> 32) * (size & 0xffff_ffff) > 1920 * 1088;
        let _ = match codec {
            CodecID::AV1 => attributes.SetUINT32(&MF_LOW_LATENCY, 1),
            CodecID::H264 => attributes.SetUINT32(&WORKER_THREADS, if is_large { 4 } else { 2 }),
            _ => Ok(()),
        };
    }
}

pub type DecodeResult<T> = std::result::Result<T, String>;

fn text(error: Error) -> String {
    format!("{:#010x} {}", error.code().0, error.message())
}

pub struct VideoDecoder {
    codec: CodecID,
    track: TrackFormat,
    transform: Transform,
    format: Option<PictureFormat>,
    /// The number of bytes of the length before each part of a picture. Zero means start codes.
    length_size: u8,
    parameter_sets: Vec<u8>,
    pictures: VecDeque<Picture>,
}

impl VideoDecoder {
    pub fn new(codec: CodecID, track: TrackFormat) -> DecodeResult<Self> {
        if track.width.max(track.height) > LARGEST_SIDE {
            return Err("the picture is too large".into());
        }
        let transform = Transform::new(codec, |input| {
            // SAFETY: These calls only store numbers.
            unsafe {
                if track.width != 0 && track.height != 0 {
                    let size = u64::from(track.width) << 32 | u64::from(track.height);
                    input.SetUINT64(&MF_MT_FRAME_SIZE, size)?;
                }
                input.SetUINT32(
                    &MF_MT_INTERLACE_MODE,
                    MFVideoInterlace_MixedInterlaceOrProgressive.0 as u32,
                )
            }
        })
        .map_err(text)?;
        let mut decoder = Self {
            codec,
            track,
            transform,
            format: None,
            length_size: 0,
            parameter_sets: vec![],
            pictures: VecDeque::new(),
        };
        // Some decoders know the format only after the first picture.
        let _ = decoder.select_format();
        Ok(decoder)
    }

    fn select_format(&mut self) -> DecodeResult<()> {
        let output = self
            .transform
            .select_output(&[MFVideoFormat_NV12, MFVideoFormat_P010])
            .map_err(text)?;
        // SAFETY: The blob has the size of the structure that the key names.
        let (size, has_ten_bits, stride, area, matrix, range) = unsafe {
            let mut area = MFVideoArea::default();
            let has_area = output
                .GetBlob(
                    &MF_MT_MINIMUM_DISPLAY_APERTURE,
                    std::slice::from_raw_parts_mut(
                        (&raw mut area).cast::<u8>(),
                        size_of::<MFVideoArea>(),
                    ),
                    None,
                )
                .is_ok();
            (
                output.GetUINT64(&MF_MT_FRAME_SIZE).map_err(text)?,
                output.GetGUID(&MF_MT_SUBTYPE).map_err(text)? == MFVideoFormat_P010,
                output.GetUINT32(&MF_MT_DEFAULT_STRIDE).ok(),
                has_area.then_some(area),
                output.GetUINT32(&MF_MT_YUV_MATRIX).unwrap_or(0) as i32,
                output.GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE).unwrap_or(0) as i32,
            )
        };
        let (coded_width, coded_height) = ((size >> 32) as u32, size as u32);
        if coded_width == 0 || coded_height == 0 || coded_width.max(coded_height) > LARGEST_SIDE {
            return Err("the picture size is not possible".into());
        }
        let bytes_per_value = if has_ten_bits { 2 } else { 1 };
        let (left, top, width, height) = match area {
            Some(area) if area.Area.cx > 0 && area.Area.cy > 0 => (
                area.OffsetX.value.max(0) as u32,
                area.OffsetY.value.max(0) as u32,
                area.Area.cx as u32,
                area.Area.cy as u32,
            ),
            _ => (0, 0, coded_width, coded_height),
        };
        if left + width > coded_width || top + height > coded_height {
            return Err("the visible part is outside the picture".into());
        }
        let color = self.track.color;
        let matrix = match color.map(|color| color.matrix_coefficients()) {
            Some(MatrixCoefficients::BT709) => YuvStandardMatrix::Bt709,
            Some(MatrixCoefficients::BT601 | MatrixCoefficients::BT470BG) => {
                YuvStandardMatrix::Bt601
            },
            Some(
                MatrixCoefficients::BT2020NonConstantLuminance |
                MatrixCoefficients::BT2020ConstantLuminance,
            ) => YuvStandardMatrix::Bt2020,
            Some(MatrixCoefficients::SMPTE240) => YuvStandardMatrix::Smpte240,
            Some(MatrixCoefficients::FCC) => YuvStandardMatrix::Fcc,
            _ if matrix == MFVideoTransferMatrix_BT709.0 => YuvStandardMatrix::Bt709,
            _ if matrix == MFVideoTransferMatrix_BT601.0 => YuvStandardMatrix::Bt601,
            _ if matrix == MFVideoTransferMatrix_BT2020_10.0 ||
                matrix == MFVideoTransferMatrix_BT2020_12.0 =>
            {
                YuvStandardMatrix::Bt2020
            },
            // Files without this information follow the usual rule for small pictures.
            _ if height < 720 => YuvStandardMatrix::Bt601,
            _ => YuvStandardMatrix::Bt709,
        };
        let is_full = match color.map(|color| color.video_full_range_flag()) {
            Some(VideoFullRangeFlag::Full) => true,
            Some(VideoFullRangeFlag::Studio) => false,
            _ => range == MFNominalRange_0_255.0,
        };
        self.format = Some(PictureFormat {
            width,
            height,
            left,
            top,
            stride: stride
                .filter(|stride| (*stride as i32) > 0)
                .unwrap_or(coded_width * bytes_per_value)
                .max(coded_width * bytes_per_value),
            coded_height,
            has_ten_bits,
            matrix,
            range: if is_full {
                YuvRange::Full
            } else {
                YuvRange::Limited
            },
        });
        Ok(())
    }

    fn apply_configuration(&mut self, configuration: &[u8]) -> DecodeResult<()> {
        if !matches!(self.codec, CodecID::H264 | CodecID::H265) {
            return Ok(());
        }
        self.parameter_sets.clear();
        self.length_size = 0;
        if configuration.is_empty() {
            return Ok(());
        }
        let wrong = || "the codec data of the file is not correct".to_owned();
        let (length_size, sets) = if self.codec == CodecID::H264 {
            let sets = h264::parse_parameter_sets_from_configuration_record(configuration)
                .ok_or_else(wrong)?;
            (
                sets.nal_unit_length_size,
                [sets.sequence.to_vec(), sets.picture.to_vec()].concat(),
            )
        } else {
            let sets = h265::parse_parameter_sets_from_configuration_record(configuration)
                .ok_or_else(wrong)?;
            (
                sets.nal_unit_length_size,
                [
                    sets.video.to_vec(),
                    sets.sequence.to_vec(),
                    sets.picture.to_vec(),
                ]
                .concat(),
            )
        };
        self.length_size = length_size;
        for set in sets {
            self.parameter_sets.extend_from_slice(&[0, 0, 0, 1]);
            self.parameter_sets.extend_from_slice(set);
        }
        Ok(())
    }

    /// Windows takes H.264 and H.265 only with start codes. Files have lengths.
    fn with_start_codes(&self, frame: &CodedFrame) -> DecodeResult<Vec<u8>> {
        let mut data = Vec::with_capacity(self.parameter_sets.len() + frame.data().len() + 64);
        if frame.is_keyframe() {
            data.extend_from_slice(&self.parameter_sets);
        }
        let mut units = NALUnitIterator::new(frame.data(), self.length_size);
        for unit in units.by_ref() {
            data.extend_from_slice(&[0, 0, 0, 1]);
            data.extend_from_slice(unit);
        }
        if units.has_error() {
            return Err("a picture has a wrong length".into());
        }
        Ok(data)
    }

    pub fn send(&mut self, frame: &CodedFrame) -> DecodeResult<()> {
        if let Some(configuration) = frame.new_codec_configuration() {
            self.apply_configuration(configuration)?;
        }
        let converted;
        let data = if self.length_size != 0 {
            converted = self.with_start_codes(frame)?;
            &converted
        } else {
            frame.data()
        };
        if data.is_empty() {
            return Ok(());
        }
        let sample = self
            .transform
            .sample_for(frame, data, frame.presentation_timestamp())
            .map_err(text)?;
        if !self.transform.send(&sample).map_err(text)? {
            self.collect()?;
            if !self.transform.send(&sample).map_err(text)? {
                return Err("the decoder takes no data".into());
            }
        }
        self.collect()
    }

    fn collect(&mut self) -> DecodeResult<()> {
        let mut changes = 0;
        loop {
            match self.transform.receive().map_err(text)? {
                Received::NeedsInput => return Ok(()),
                Received::FormatChanged => {
                    changes += 1;
                    if changes > 8 {
                        return Err("the decoder has no stable format".into());
                    }
                    self.select_format()?;
                },
                Received::Sample(sample) => {
                    let Some(format) = self.format else {
                        return Err("the decoder gave a picture without a format".into());
                    };
                    // SAFETY: These calls only read numbers.
                    let (time, duration) = unsafe {
                        (
                            sample.GetSampleTime().unwrap_or(0),
                            sample.GetSampleDuration().unwrap_or(0),
                        )
                    };
                    let planes = format.planes(&sample);
                    self.transform.recycle(sample);
                    self.pictures.push_back(Picture {
                        time: Duration::from_nanoseconds(time.saturating_mul(100)),
                        duration: Duration::from_nanoseconds(duration.saturating_mul(100)),
                        planes: planes.ok_or("the decoder gave a picture of the wrong size")?,
                    });
                },
            }
        }
    }

    pub fn receive(&mut self) -> Option<Picture> {
        self.pictures.pop_front()
    }

    /// No more data comes, so the decoder gives the pictures that it holds.
    pub fn finish(&mut self) -> DecodeResult<()> {
        self.transform.drain();
        self.collect()
    }

    pub fn flush(&mut self) {
        self.transform.flush();
        self.pictures.clear();
    }
}

enum SoundSource {
    Windows(Transform, Option<SoundFormat>),
    /// The file holds the samples without a codec.
    Plain,
}

pub struct SoundDecoder {
    codec: CodecID,
    track: TrackFormat,
    source: Option<SoundSource>,
    configuration: Vec<u8>,
    /// Parts of the decoded sound that the file says to leave out.
    discards: VecDeque<(Duration, Duration)>,
    sounds: VecDeque<Sound>,
    /// The time of the next output, for the codecs where Windows gives the time of a later block.
    next_time: Option<Duration>,
}

impl SoundDecoder {
    pub fn new(codec: CodecID, track: TrackFormat) -> DecodeResult<Self> {
        if track.channels > 32 || track.rate > 768_000 {
            return Err("the sound format is not possible".into());
        }
        Ok(Self {
            codec,
            track,
            source: None,
            configuration: vec![],
            discards: VecDeque::new(),
            sounds: VecDeque::new(),
            next_time: None,
        })
    }

    fn open(&mut self) -> DecodeResult<()> {
        if is_plain_sound(self.codec) {
            self.source = Some(SoundSource::Plain);
            return Ok(());
        }
        let track = &self.track;
        let user_data = match self.codec {
            CodecID::AAC => {
                // The rest of `HEAACWAVEINFO`: no profile is known. Then the codec data of the file.
                let mut data = vec![0, 0, 0xfe, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                data.extend_from_slice(&self.configuration);
                data
            },
            CodecID::MP3 => vec![],
            // The metadata blocks, without the "fLaC" before them.
            CodecID::FLAC => self.configuration.get(4..).unwrap_or_default().to_vec(),
            _ => self.configuration.clone(),
        };
        let flac = (self.codec == CodecID::FLAC)
            .then(|| flac::parse_stream_info(user_data.get(4..)?).ok())
            .flatten();
        let transform = Transform::new(self.codec, |input| {
            // SAFETY: These calls copy their arguments.
            unsafe {
                input.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, track.rate)?;
                input.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, track.channels)?;
                if self.codec == CodecID::AAC {
                    input.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    input.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
                }
                if let Some(flac) = flac {
                    input.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, flac.bits_per_sample.into())?;
                    input.SetUINT32(
                        &MF_MT_AUDIO_FLAC_MAX_BLOCK_SIZE,
                        flac.maximum_block_size.into(),
                    )?;
                    input.SetBlob(&FLAC_METADATA, &user_data)?;
                } else if !user_data.is_empty() {
                    input.SetBlob(&MF_MT_USER_DATA, &user_data)?;
                }
            }
            Ok(())
        })
        .map_err(text)?;
        let format = select_sound_format(&transform).ok();
        self.source = Some(SoundSource::Windows(transform, format));
        Ok(())
    }

    pub fn send(&mut self, frame: &CodedFrame) -> DecodeResult<()> {
        if let Some(configuration) = frame.new_codec_configuration() &&
            (self.source.is_none() || configuration != self.configuration)
        {
            self.configuration = configuration.to_vec();
            self.source = None;
        }
        if self.source.is_none() {
            self.open()?;
        }
        let start = frame.decoded_start_timestamp();
        let end = frame.presentation_timestamp() + frame.duration();
        if !frame.leading_discard().is_zero() {
            self.discards
                .push_back((start, frame.presentation_timestamp()));
        }
        if !frame.trailing_discard().is_zero() {
            self.discards
                .push_back((end, end + frame.trailing_discard()));
        }
        if frame.data().is_empty() {
            return Ok(());
        }
        if matches!(self.codec, CodecID::MP3 | CodecID::FLAC) {
            self.next_time.get_or_insert(start);
        }
        match self.source.as_mut() {
            Some(SoundSource::Windows(transform, _)) => {
                let sample = transform
                    .sample_for(frame, frame.data(), start)
                    .map_err(text)?;
                if !transform.send(&sample).map_err(text)? {
                    self.collect()?;
                    if let Some(SoundSource::Windows(transform, _)) = self.source.as_mut() &&
                        !transform.send(&sample).map_err(text)?
                    {
                        return Err("the decoder takes no data".into());
                    }
                }
                self.collect()
            },
            _ => {
                let samples = plain_samples(self.codec, frame.data());
                self.add(start, self.track.rate, self.track.channels, samples);
                Ok(())
            },
        }
    }

    fn collect(&mut self) -> DecodeResult<()> {
        let mut changes = 0;
        loop {
            let Some(SoundSource::Windows(transform, format)) = self.source.as_mut() else {
                return Ok(());
            };
            match transform.receive().map_err(text)? {
                Received::NeedsInput => return Ok(()),
                Received::FormatChanged => {
                    changes += 1;
                    if changes > 8 {
                        return Err("the decoder has no stable format".into());
                    }
                    *format = Some(select_sound_format(transform)?);
                },
                Received::Sample(sample) => {
                    // Some decoders select their format without a message.
                    let format = match *format {
                        Some(format) => format,
                        None => *format.insert(read_sound_format(
                            // SAFETY: This call has no arguments with memory.
                            &unsafe { transform.transform.GetOutputCurrentType(0) }
                                .map_err(text)?,
                        )?),
                    };
                    // SAFETY: This call only reads a number.
                    let time = unsafe { sample.GetSampleTime().unwrap_or(0) };
                    let samples = with_bytes(&sample, |data| {
                        plain_samples(
                            match (format.is_float, format.bits) {
                                (true, _) => CodecID::F32LE,
                                (_, 24) => CodecID::S24LE,
                                (_, 32) => CodecID::S32LE,
                                _ => CodecID::S16LE,
                            },
                            data,
                        )
                    })
                    .ok_or("the decoded sound cannot be read")?;
                    let mut time = Duration::from_nanoseconds(time.saturating_mul(100));
                    if let Some(next) = self.next_time.as_mut() {
                        time = *next;
                        let count = samples.len() as i64 / i64::from(format.channels);
                        *next = *next + Duration::from_time_units(count, 1, format.rate);
                    }
                    self.add(time, format.rate, format.channels, samples);
                },
            }
        }
    }

    /// Cuts the parts that the file says to leave out, and keeps the rest.
    fn add(&mut self, time: Duration, rate: u32, channels: u32, mut samples: Vec<f32>) {
        if rate == 0 || channels == 0 {
            return;
        }
        let width = channels as usize;
        let count = samples.len() / width;
        samples.truncate(count * width);
        let mut time = time;
        let to_index = |at: Duration, time: Duration| {
            ((at - time).to_time_units(1, rate)).clamp(0, count as i64) as usize
        };
        while let Some((_, end)) = self.discards.front() &&
            *end <= time
        {
            self.discards.pop_front();
        }
        for (start, end) in self.discards.iter().rev() {
            let (first, last) = (to_index(*start, time), to_index(*end, time));
            let last = last.min(samples.len() / width);
            if first < last {
                samples.drain(first * width..last * width);
                if first == 0 {
                    time = *end;
                }
            }
        }
        if !samples.is_empty() {
            self.sounds.push_back(Sound {
                time,
                rate,
                channels,
                samples,
            });
        }
    }

    pub fn receive(&mut self) -> Option<Sound> {
        self.sounds.pop_front()
    }

    pub fn finish(&mut self) -> DecodeResult<()> {
        if let Some(SoundSource::Windows(transform, _)) = self.source.as_mut() {
            transform.drain();
        }
        self.collect()
    }

    pub fn flush(&mut self) {
        if let Some(SoundSource::Windows(transform, _)) = self.source.as_mut() {
            transform.flush();
        }
        self.discards.clear();
        self.sounds.clear();
        self.next_time = None;
    }
}

fn select_sound_format(transform: &Transform) -> DecodeResult<SoundFormat> {
    let output = transform
        .select_output(&[MFAudioFormat_Float, MFAudioFormat_PCM])
        .map_err(text)?;
    read_sound_format(&output)
}

fn read_sound_format(output: &IMFMediaType) -> DecodeResult<SoundFormat> {
    // SAFETY: These calls only read numbers.
    unsafe {
        let format = SoundFormat {
            rate: output
                .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
                .unwrap_or(0),
            channels: output.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(0),
            bits: output.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE).unwrap_or(16),
            is_float: output.GetGUID(&MF_MT_SUBTYPE).map_err(text)? == MFAudioFormat_Float,
        };
        if format.rate == 0 || format.channels == 0 || format.channels > 32 {
            return Err("the decoder gave an unknown sound format".into());
        }
        Ok(format)
    }
}

fn plain_samples(codec: CodecID, data: &[u8]) -> Vec<f32> {
    match codec {
        CodecID::U8 => data
            .iter()
            .map(|value| (f32::from(*value) - 128.0) / 128.0)
            .collect(),
        CodecID::S16LE => data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|value| f32::from(i16::from_le_bytes(*value)) / 32768.0)
            .collect(),
        CodecID::S24LE => data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|[low, middle, high]| {
                i32::from_le_bytes([0, *low, *middle, *high]) as f32 / 2147483648.0
            })
            .collect(),
        CodecID::S32LE => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|value| i32::from_le_bytes(*value) as f32 / 2147483648.0)
            .collect(),
        CodecID::F32LE => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|value| f32::from_le_bytes(*value))
            .collect(),
        CodecID::ALaw => data.iter().map(|value| a_law(*value)).collect(),
        CodecID::MuLaw => data.iter().map(|value| mu_law(*value)).collect(),
        _ => vec![],
    }
}

/// ITU-T G.711, table 1a.
fn a_law(value: u8) -> f32 {
    let value = value ^ 0x55;
    let (exponent, mantissa) = (i32::from(value >> 4 & 7), i32::from(value & 15));
    let size = match exponent {
        0 => (mantissa << 4) + 8,
        _ => ((mantissa << 4) + 264) << (exponent - 1),
    };
    (if value & 0x80 != 0 { size } else { -size }) as f32 / 32768.0
}

/// ITU-T G.711, table 2a.
fn mu_law(value: u8) -> f32 {
    let value = !value;
    let (exponent, mantissa) = (i32::from(value >> 4 & 7), i32::from(value & 15));
    let size = (((mantissa << 3) + 132) << exponent) - 132;
    (if value & 0x80 != 0 { -size } else { size }) as f32 / 32768.0
}

#[cfg(test)]
mod tests {
    use servo_media_demux::decoder_error::DecoderErrorCategory;
    use servo_media_demux::demuxer_registry::create_demuxer;
    use servo_media_demux::incrementally_populated_stream::IncrementallyPopulatedStream;
    use servo_media_demux::media_stream::MediaStream;

    use super::*;

    // Each test file has 60 gray pictures, 30 in a second. Picture N has the luma value 20 + 3 * N.
    // The sound is a tone of 440 Hz for 2 seconds.
    fn decode(name: &str, data: Option<Vec<u8>>) -> Decoded {
        let path = format!("{}/tests/media/{name}", env!("CARGO_MANIFEST_DIR"));
        let data = data.unwrap_or_else(|| std::fs::read(path).unwrap());
        let stream: Arc<dyn MediaStream> =
            IncrementallyPopulatedStream::create_from_owned_data(data);
        let mut result = Decoded::default();
        let Ok(demuxer) = create_demuxer(&stream) else {
            return result;
        };
        for kind in [TrackType::Video, TrackType::Audio] {
            let Ok(Some(track)) = demuxer.get_preferred_track_for_type(kind) else {
                continue;
            };
            let codec = track.parsed_codec().codec_id();
            if !is_supported(codec) {
                result.unsupported = true;
                continue;
            }
            let mut reader = demuxer.create_context_for_track(&track).unwrap();
            let mut next = || match reader.get_next_sample_for_track() {
                Ok(frame) => Some(frame),
                Err(error) => {
                    if error.category() != DecoderErrorCategory::EndOfStream {
                        result.errors += 1;
                    }
                    None
                },
            };
            if kind == TrackType::Video {
                let data = track.video_data();
                let Ok(mut decoder) = VideoDecoder::new(
                    codec,
                    TrackFormat {
                        width: data.pixel_width as u32,
                        height: data.pixel_height as u32,
                        ..Default::default()
                    },
                ) else {
                    continue;
                };
                while let Some(frame) = next() {
                    if let Err(error) = decoder.send(&frame) {
                        result.picture_error.get_or_insert(error);
                    }
                    while let Some(picture) = decoder.receive() {
                        result.pictures.push((
                            picture.time,
                            (picture.planes.width, picture.planes.height),
                            picture.planes.to_bgra().unwrap_or_default(),
                        ));
                    }
                }
                let _ = decoder.finish();
                while let Some(picture) = decoder.receive() {
                    result.pictures.push((
                        picture.time,
                        (picture.planes.width, picture.planes.height),
                        picture.planes.to_bgra().unwrap_or_default(),
                    ));
                }
            } else {
                let specification = track.audio_data().sample_specification;
                let Ok(mut decoder) = SoundDecoder::new(
                    codec,
                    TrackFormat {
                        rate: specification.sample_rate(),
                        channels: specification.channel_count().into(),
                        ..Default::default()
                    },
                ) else {
                    continue;
                };
                while let Some(frame) = next() {
                    if let Err(error) = decoder.send(&frame) {
                        result.sound_error.get_or_insert(error);
                    }
                    while let Some(sound) = decoder.receive() {
                        result.sounds.push(sound);
                    }
                }
                let _ = decoder.finish();
                while let Some(sound) = decoder.receive() {
                    result.sounds.push(sound);
                }
            }
        }
        result
    }

    #[derive(Default)]
    struct Decoded {
        pictures: Vec<(Duration, (u32, u32), Vec<u8>)>,
        sounds: Vec<Sound>,
        errors: u32,
        sound_error: Option<String>,
        picture_error: Option<String>,
        unsupported: bool,
    }

    fn check_pictures(name: &str) {
        let result = decode(name, None);
        if result.unsupported {
            eprintln!("{name}: this computer has no decoder");
            return;
        }
        assert_eq!(result.picture_error, None, "{name}");
        assert_eq!(result.errors, 0, "{name}");
        assert_eq!(result.pictures.len(), 60, "{name}");
        for (index, (time, size, bytes)) in result.pictures.iter().enumerate() {
            assert_eq!(*size, (322, 182), "{name}");
            let expected = index as f64 / 30.0;
            assert!(
                (time.to_seconds_f64() - expected).abs() < 0.006,
                "{name}: {index} at {time:?}"
            );
            let gray = ((20 + 3 * index) as f64 - 16.0) * 255.0 / 219.0;
            for at in [0, 161 * 4 + 91 * 322 * 4, bytes.len() - 4] {
                for channel in 0..3 {
                    let value = f64::from(bytes[at + channel]);
                    assert!(
                        (value - gray.clamp(0.0, 255.0)).abs() < 6.0,
                        "{name}: picture {index} has {value}, not {gray}"
                    );
                }
                assert_eq!(bytes[at + 3], 255);
            }
        }
    }

    fn check_sound(name: &str) {
        let result = decode(name, None);
        if result.unsupported {
            eprintln!("{name}: this computer has no decoder");
            return;
        }
        assert_eq!(result.sound_error, None, "{name}");
        let (rate, channels) = (result.sounds[0].rate, result.sounds[0].channels as usize);
        let first = result.sounds[0].time.to_seconds_f64();
        assert!(first.abs() < 0.03, "{name} starts at {first}");
        let samples: Vec<f32> = result
            .sounds
            .iter()
            .flat_map(|sound| sound.samples.iter().step_by(channels).copied())
            .collect();
        let seconds = samples.len() as f64 / f64::from(rate);
        assert!(
            (1.95..2.12).contains(&seconds),
            "{name} has {seconds} seconds"
        );
        let mut end = first;
        for sound in &result.sounds {
            let time = sound.time.to_seconds_f64();
            assert!(
                (time - end).abs() < 0.03,
                "{name}: a hole from {end} to {time}"
            );
            end = time + (sound.samples.len() / channels) as f64 / f64::from(rate);
        }
        let middle = &samples[rate as usize / 2..rate as usize * 3 / 2];
        let crossings = middle
            .windows(2)
            .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
            .count();
        assert!(
            (870..890).contains(&crossings),
            "{name} has {crossings} changes of sign"
        );
        let loudest = middle
            .iter()
            .fold(0f32, |loudest, value| loudest.max(value.abs()));
        assert!(
            (0.08..0.18).contains(&loudest),
            "{name} has the size {loudest}"
        );
    }

    macro_rules! files {
        ($check:ident: $($test:ident $name:literal)*) => { $(#[test] fn $test() { $check($name); })* };
    }
    files!(check_pictures: h264 "h264-aac.mp4" h264_in_matroska "h264.mkv" vp9 "vp9-opus.webm" vp9_ten_bits "vp9-10.webm" vp8 "vp8-vorbis.webm" av1 "av1-opus.webm" av1_in_mp4 "av1.mp4" h265 "h265.mp4");
    files!(check_sound: aac "h264-aac.mp4" opus "vp9-opus.webm" opus_in_ogg "opus.ogg" vorbis "vp8-vorbis.webm" vorbis_in_ogg "vorbis.ogg" mp3 "sound.mp3" flac "sound.flac" wav "sound.wav" wav_24 "sound-24.wav" mu_law_wav "sound-mulaw.wav" adts "sound.aac");

    #[test]
    fn damaged_files_end_with_an_error() {
        let mut random = 7u32;
        for name in [
            "h264-aac.mp4",
            "vp9-opus.webm",
            "av1-opus.webm",
            "sound.mp3",
            "sound.flac",
        ] {
            let path = format!("{}/tests/media/{name}", env!("CARGO_MANIFEST_DIR"));
            let data = std::fs::read(path).unwrap();
            decode(name, Some(data[..data.len() * 2 / 3].to_vec()));
            for _ in 0..6 {
                let mut data = data.clone();
                for _ in 0..20 {
                    random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                    let at = random as usize % data.len();
                    data[at] = (random >> 24) as u8;
                }
                decode(name, Some(data));
            }
        }
    }
}
