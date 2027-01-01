/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reads the container of AVIF images: <https://aomediacodec.github.io/av1-avif/>,
//! on top of HEIF (ISO 23008-12) and the ISO base media file format (ISO 14496-12).

use std::borrow::Cow;

type FourCC = [u8; 4];

const MAX_ITEMS: usize = 4096;
const MAX_FRAMES: usize = 1 << 16;

/// A forward reader in which every access is checked.
#[derive(Clone, Copy)]
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, length: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(length)?;
        self.0 = tail;
        Some(head)
    }

    fn uint(&mut self, length: usize) -> Option<u64> {
        Some(
            self.bytes(length)?
                .iter()
                .fold(0, |value, byte| (value << 8) | u64::from(*byte)),
        )
    }

    fn u8(&mut self) -> Option<u8> {
        self.uint(1).map(|value| value as u8)
    }

    fn u16(&mut self) -> Option<u16> {
        self.uint(2).map(|value| value as u16)
    }

    fn u32(&mut self) -> Option<u32> {
        self.uint(4).map(|value| value as u32)
    }

    fn four_cc(&mut self) -> Option<FourCC> {
        self.bytes(4)?.try_into().ok()
    }

    /// The version and flags at the start of a full box.
    fn version_and_flags(&mut self) -> Option<(u8, u32)> {
        let value = self.u32()?;
        Some(((value >> 24) as u8, value & 0xff_ffff))
    }

    fn next_box(&mut self) -> Option<(FourCC, Reader<'a>)> {
        let mut size = u64::from(self.u32()?);
        let kind = self.four_cc()?;
        let mut header = 8;
        if size == 1 {
            size = self.uint(8)?;
            header = 16;
        }
        let length = match size {
            0 => self.0.len(),
            _ => usize::try_from(size.checked_sub(header)?).ok()?,
        };
        let content = self.bytes(length)?;
        Some((kind, Reader(content)))
    }

    /// The content of the first child box of this kind.
    fn child(&self, wanted: &FourCC) -> Option<Reader<'a>> {
        let mut reader = *self;
        while let Some((kind, content)) = reader.next_box() {
            if kind == *wanted {
                return Some(content);
            }
        }
        None
    }
}

/// Code points of <https://www.itu.int/rec/T-REC-H.273>.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Cicp {
    pub primaries: u8,
    pub transfer: u8,
    pub matrix: u8,
    pub full_range: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ColorBoxes<'a> {
    pub cicp: Option<Cicp>,
    pub icc: Option<&'a [u8]>,
}

impl<'a> ColorBoxes<'a> {
    fn add(&mut self, mut content: Reader<'a>) -> Option<()> {
        match &content.four_cc()? {
            b"nclx" if self.cicp.is_none() => {
                self.cicp = Some(Cicp {
                    primaries: content.u16()? as u8,
                    transfer: content.u16()? as u8,
                    matrix: content.u16()? as u8,
                    full_range: content.u8()? & 0x80 != 0,
                });
            },
            b"prof" | b"rICC" if self.icc.is_none() => self.icc = Some(content.0),
            _ => {},
        }
        Some(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The changes to make after decoding, in this order: crop, rotation, mirror.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Transform {
    /// Width, height, horizontal offset and vertical offset, as fractions.
    clean_aperture: Option<[(i64, i64); 4]>,
    /// Turns of 90 degrees, anti-clockwise.
    pub quarter_turns: u8,
    /// `Some(false)` exchanges top and bottom, `Some(true)` exchanges left and right.
    pub mirror: Option<bool>,
}

impl Transform {
    /// <https://aomediacodec.github.io/av1-avif/#clean-aperture-property>. An aperture that
    /// does not lie on whole pixels in the image is ignored.
    pub(crate) fn crop(&self, width: u32, height: u32) -> Option<CropRect> {
        let [crop_width, crop_height, x, y] = self.clean_aperture?;
        let axis = |size: u32, (length, length_d): (i64, i64), (offset, offset_d): (i64, i64)| {
            if length_d <= 0 || offset_d <= 0 || length % length_d != 0 {
                return None;
            }
            let length = length / length_d;
            let doubled = (i64::from(size) - length)
                .checked_mul(offset_d)?
                .checked_add(offset.checked_mul(2)?)?;
            let start = doubled / offset_d.checked_mul(2)?;
            if length < 1 ||
                doubled < 0 ||
                doubled % (offset_d * 2) != 0 ||
                start + length > i64::from(size)
            {
                return None;
            }
            Some((start as u32, length as u32))
        };
        let (x, width) = axis(width, crop_width, x)?;
        let (y, height) = axis(height, crop_height, y)?;
        Some(CropRect {
            x,
            y,
            width,
            height,
        })
    }
}

/// An image made of equal tiles, or of a single one.
#[derive(Debug)]
pub(crate) struct CodedImage<'a> {
    pub columns: usize,
    /// The size of the whole image. Without it the size of the single tile counts.
    pub size: Option<(u32, u32)>,
    pub tiles: Vec<Cow<'a, [u8]>>,
    pub operating_point: u8,
}

#[derive(Debug)]
pub(crate) struct StillImage<'a> {
    pub color: CodedImage<'a>,
    pub alpha: Option<CodedImage<'a>>,
    pub premultiplied: bool,
    pub color_boxes: ColorBoxes<'a>,
    pub transform: Transform,
}

#[derive(Debug)]
pub(crate) struct Sample<'a> {
    pub data: &'a [u8],
    /// In units of the time scale of the track.
    pub duration: u32,
}

#[derive(Debug)]
pub(crate) struct Sequence<'a> {
    pub time_scale: u32,
    pub color: Vec<Sample<'a>>,
    pub alpha: Option<Vec<Sample<'a>>>,
    pub premultiplied: bool,
    pub color_boxes: ColorBoxes<'a>,
    /// How often the sequence plays, or `None` for ever.
    pub plays: Option<u32>,
}

#[derive(Debug)]
pub(crate) enum Avif<'a> {
    Still(StillImage<'a>),
    Sequence(Sequence<'a>),
}

/// Whether the brands of the file name AVIF.
pub(crate) fn is_avif(data: &[u8]) -> bool {
    brands(data).is_some()
}

/// Returns whether the major brand of the file is an image sequence.
fn brands(data: &[u8]) -> Option<bool> {
    let (kind, mut content) = Reader(data).next_box()?;
    if kind != *b"ftyp" {
        return None;
    }
    let major = content.four_cc()?;
    content.u32()?;
    let is_avif = |brand: &[u8]| brand == b"avif" || brand == b"avis";
    (is_avif(&major) || content.0.chunks_exact(4).any(is_avif)).then_some(major == *b"avis")
}

pub(crate) fn parse(data: &[u8]) -> Option<Avif<'_>> {
    let prefers_sequence = brands(data)?;
    let file = Reader(data);
    // A damaged sequence must not become its still picture, so only one of them is read.
    match file.child(b"meta") {
        Some(meta) if !prefers_sequence => Some(Avif::Still(parse_still(data, meta)?)),
        _ => Some(Avif::Sequence(parse_sequence(data, file.child(b"moov")?)?)),
    }
}

enum Property<'a> {
    CleanAperture([(i64, i64); 4]),
    Rotation(u8),
    Mirror(bool),
    Color(Reader<'a>),
    Auxiliary(&'a [u8]),
    OperatingPoint(u8),
    /// Describes the image, and needs no action here.
    Descriptive,
    Unknown,
}

impl<'a> Property<'a> {
    fn parse(kind: FourCC, mut content: Reader<'a>) -> Option<Self> {
        Some(match &kind {
            b"clap" => {
                let mut fraction = || {
                    let numerator = i64::from(content.u32()? as i32);
                    Some((numerator, i64::from(content.u32()?)))
                };
                Self::CleanAperture([fraction()?, fraction()?, fraction()?, fraction()?])
            },
            b"irot" => Self::Rotation(content.u8()? & 3),
            b"imir" => Self::Mirror(content.u8()? & 1 != 0),
            b"colr" => Self::Color(content),
            b"auxC" => {
                content.version_and_flags()?;
                let end = content.0.iter().position(|byte| *byte == 0)?;
                Self::Auxiliary(&content.0[..end])
            },
            b"a1op" => Self::OperatingPoint(content.u8()?),
            // The decoder gives the best layer, also if the file asks for a lower one.
            b"lsel" | b"ispe" | b"pixi" | b"pasp" | b"av1C" | b"a1lx" | b"clli" | b"mdcv" |
            b"cclv" | b"amve" => Self::Descriptive,
            _ => Self::Unknown,
        })
    }
}

#[derive(Default)]
struct Item {
    id: u32,
    kind: FourCC,
    in_item_data: bool,
    extents: Vec<(u64, u64)>,
    properties: Vec<usize>,
    unsupported: bool,
}

struct Meta<'a> {
    file: &'a [u8],
    item_data: &'a [u8],
    items: Vec<Item>,
    properties: Vec<Property<'a>>,
    /// Kind, source item and destination item.
    references: Vec<(FourCC, u32, u32)>,
}

impl<'a> Meta<'a> {
    fn item(&self, id: u32) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    fn item_mut(&mut self, id: u32) -> Option<&mut Item> {
        if let Some(index) = self.items.iter().position(|item| item.id == id) {
            return self.items.get_mut(index);
        }
        if self.items.len() >= MAX_ITEMS {
            return None;
        }
        self.items.push(Item {
            id,
            ..Default::default()
        });
        self.items.last_mut()
    }

    fn properties_of(&self, item: &Item) -> impl Iterator<Item = &Property<'a>> {
        item.properties
            .iter()
            .filter_map(|index| self.properties.get(*index))
    }

    fn data(&self, item: &Item) -> Option<Cow<'a, [u8]>> {
        let source = if item.in_item_data {
            self.item_data
        } else {
            self.file
        };
        let extent = |(offset, length): &(u64, u64)| {
            let rest = source.get(usize::try_from(*offset).ok()?..)?;
            match length {
                0 => Some(rest),
                _ => rest.get(..usize::try_from(*length).ok()?),
            }
        };
        if let [single] = item.extents.as_slice() {
            return extent(single).map(Cow::Borrowed);
        }
        let mut data = Vec::new();
        for part in &item.extents {
            let part = extent(part)?;
            if data.len() + part.len() > self.file.len() {
                return None;
            }
            data.extend_from_slice(part);
        }
        (!data.is_empty()).then_some(Cow::Owned(data))
    }

    fn coded_image(&self, item: &Item) -> Option<CodedImage<'a>> {
        if item.unsupported {
            return None;
        }
        let operating_point = self
            .properties_of(item)
            .find_map(|property| match property {
                Property::OperatingPoint(point) => Some(*point),
                _ => None,
            })
            .unwrap_or(0);
        if item.kind == *b"av01" {
            return Some(CodedImage {
                columns: 1,
                size: None,
                tiles: vec![self.data(item)?],
                operating_point,
            });
        }
        if item.kind != *b"grid" {
            return None;
        }

        let description = self.data(item)?;
        let mut description = Reader(&description);
        description.u8()?;
        let field = if description.u8()? & 1 != 0 { 4 } else { 2 };
        let rows = usize::from(description.u8()?) + 1;
        let columns = usize::from(description.u8()?) + 1;
        let size = (
            description.uint(field)? as u32,
            description.uint(field)? as u32,
        );
        let tiles = self
            .references
            .iter()
            .filter(|(kind, from, _)| kind == b"dimg" && *from == item.id)
            .map(|(_, _, to)| {
                let tile = self.item(*to)?;
                (tile.kind == *b"av01" && !tile.unsupported).then_some(())?;
                self.data(tile)
            })
            .collect::<Option<Vec<_>>>()?;
        (tiles.len() == rows * columns).then_some(CodedImage {
            columns,
            size: Some(size),
            tiles,
            operating_point,
        })
    }

    fn is_alpha(&self, item: &Item) -> bool {
        self.properties_of(item).any(|property| {
            matches!(
                property,
                Property::Auxiliary(
                    b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha" | b"urn:mpeg:hevc:2015:auxid:1"
                )
            )
        })
    }
}

fn parse_still<'a>(file: &'a [u8], mut content: Reader<'a>) -> Option<StillImage<'a>> {
    content.version_and_flags()?;
    let mut meta = Meta {
        file,
        item_data: content.child(b"idat").map_or(&[], |data| data.0),
        items: Vec::new(),
        properties: Vec::new(),
        references: Vec::new(),
    };
    parse_item_infos(&mut meta, content.child(b"iinf")?)?;
    parse_item_locations(&mut meta, content.child(b"iloc")?)?;
    parse_item_properties(&mut meta, content.child(b"iprp")?)?;
    if let Some(references) = content.child(b"iref") {
        parse_item_references(&mut meta, references)?;
    }

    let mut primary = content.child(b"pitm")?;
    let (version, _) = primary.version_and_flags()?;
    let primary = primary.uint(if version == 0 { 2 } else { 4 })? as u32;
    let item = meta.item(primary)?;

    let mut color_boxes = ColorBoxes::default();
    let mut transform = Transform::default();
    for property in meta.properties_of(item) {
        match property {
            Property::CleanAperture(aperture) => transform.clean_aperture = Some(*aperture),
            Property::Rotation(turns) => transform.quarter_turns = *turns,
            Property::Mirror(horizontal) => transform.mirror = Some(*horizontal),
            Property::Color(content) => color_boxes.add(*content)?,
            _ => {},
        }
    }
    // A grid may carry its colours on its tiles only.
    if item.kind == *b"grid" && color_boxes.cicp.is_none() && color_boxes.icc.is_none() {
        let first_tile = meta
            .references
            .iter()
            .find(|(kind, from, _)| kind == b"dimg" && *from == primary)
            .and_then(|(_, _, to)| meta.item(*to))?;
        for property in meta.properties_of(first_tile) {
            if let Property::Color(content) = property {
                color_boxes.add(*content)?;
            }
        }
    }

    let alpha = meta
        .references
        .iter()
        .filter(|(kind, _, to)| kind == b"auxl" && *to == primary)
        .filter_map(|(_, from, _)| meta.item(*from))
        .find(|item| meta.is_alpha(item));
    Some(StillImage {
        color: meta.coded_image(item)?,
        premultiplied: alpha
            .is_some_and(|alpha| meta.references.contains(&(*b"prem", primary, alpha.id))),
        alpha: match alpha {
            Some(alpha) => Some(meta.coded_image(alpha)?),
            None => None,
        },
        color_boxes,
        transform,
    })
}

fn parse_item_infos(meta: &mut Meta<'_>, mut content: Reader<'_>) -> Option<()> {
    let (version, _) = content.version_and_flags()?;
    content.uint(if version == 0 { 2 } else { 4 })?;
    while let Some((kind, mut entry)) = content.next_box() {
        if kind != *b"infe" {
            continue;
        }
        let (version, _) = entry.version_and_flags()?;
        if version < 2 {
            continue;
        }
        let id = entry.uint(if version == 2 { 2 } else { 4 })? as u32;
        let protection = entry.u16()?;
        let item = meta.item_mut(id)?;
        item.kind = entry.four_cc()?;
        item.unsupported |= protection != 0;
    }
    Some(())
}

fn parse_item_locations(meta: &mut Meta<'_>, mut content: Reader<'_>) -> Option<()> {
    let (version, _) = content.version_and_flags()?;
    let sizes = content.u16()?;
    let offset_size = usize::from(sizes >> 12);
    let length_size = usize::from((sizes >> 8) & 15);
    let base_size = usize::from((sizes >> 4) & 15);
    let index_size = match version {
        1 | 2 => usize::from(sizes & 15),
        _ => 0,
    };
    if [offset_size, length_size, base_size, index_size]
        .iter()
        .any(|size| *size > 8)
    {
        return None;
    }
    let id_size = if version < 2 { 2 } else { 4 };
    let count = content.uint(id_size)?;
    for _ in 0..count {
        let id = content.uint(id_size)? as u32;
        let method = match version {
            1 | 2 => content.u16()? & 15,
            _ => 0,
        };
        content.u16()?;
        let base = content.uint(base_size)?;
        let extent_count = content.u16()?;
        let mut extents = Vec::new();
        for _ in 0..extent_count {
            content.uint(index_size)?;
            let offset = base.checked_add(content.uint(offset_size)?)?;
            extents.push((offset, content.uint(length_size)?));
        }
        let item = meta.item_mut(id)?;
        item.in_item_data = method == 1;
        item.unsupported |= method > 1;
        item.extents = extents;
    }
    Some(())
}

fn parse_item_properties<'a>(meta: &mut Meta<'a>, mut content: Reader<'a>) -> Option<()> {
    let (kind, mut container) = content.next_box()?;
    if kind != *b"ipco" {
        return None;
    }
    while let Some((kind, content)) = container.next_box() {
        meta.properties.push(Property::parse(kind, content)?);
    }
    while let Some((kind, mut content)) = content.next_box() {
        if kind != *b"ipma" {
            continue;
        }
        let (version, flags) = content.version_and_flags()?;
        let count = content.u32()?;
        for _ in 0..count {
            let id = content.uint(if version == 0 { 2 } else { 4 })? as u32;
            let associations = content.u8()?;
            for _ in 0..associations {
                let (essential, index) = if flags & 1 != 0 {
                    let value = content.u16()?;
                    (value >> 15 != 0, usize::from(value & 0x7fff))
                } else {
                    let value = content.u8()?;
                    (value >> 7 != 0, usize::from(value & 0x7f))
                };
                // Index 0 means that there is no property.
                let Some(index) = index.checked_sub(1) else {
                    continue;
                };
                let unknown = matches!(meta.properties.get(index), None | Some(Property::Unknown));
                let item = meta.item_mut(id)?;
                item.unsupported |= essential && unknown;
                item.properties.push(index);
            }
        }
    }
    Some(())
}

fn parse_item_references(meta: &mut Meta<'_>, mut content: Reader<'_>) -> Option<()> {
    let (version, _) = content.version_and_flags()?;
    let id_size = if version == 0 { 2 } else { 4 };
    while let Some((kind, mut content)) = content.next_box() {
        let from = content.uint(id_size)? as u32;
        let count = content.u16()?;
        for _ in 0..count {
            let to = content.uint(id_size)? as u32;
            meta.references.push((kind, from, to));
        }
    }
    Some(())
}

struct Track<'a> {
    id: u32,
    handler: FourCC,
    /// The track that this one is an auxiliary of.
    auxiliary_of: Option<u32>,
    /// The track that is premultiplied by this one.
    premultiplied_by: Option<u32>,
    time_scale: u32,
    plays: Option<u32>,
    color_boxes: ColorBoxes<'a>,
    samples: Vec<Sample<'a>>,
}

fn parse_sequence<'a>(file: &'a [u8], movie: Reader<'a>) -> Option<Sequence<'a>> {
    let mut tracks = Vec::new();
    let mut boxes = movie;
    while let Some((kind, content)) = boxes.next_box() {
        if kind == *b"trak" && tracks.len() < 16 && is_picture_track(&content) {
            tracks.push(parse_track(file, content)?);
        }
    }
    let color = tracks
        .iter()
        .position(|track| track.handler == *b"pict" && track.auxiliary_of.is_none())?;
    let color = tracks.swap_remove(color);
    let alpha = tracks
        .into_iter()
        .find(|track| track.handler == *b"auxv" && track.auxiliary_of == Some(color.id));
    Some(Sequence {
        time_scale: color.time_scale,
        premultiplied: alpha
            .as_ref()
            .is_some_and(|alpha| color.premultiplied_by == Some(alpha.id)),
        alpha: alpha.map(|track| track.samples),
        color_boxes: color.color_boxes,
        plays: color.plays,
        color: color.samples,
    })
}

fn is_picture_track(track: &Reader<'_>) -> bool {
    let description = || {
        let media = track.child(b"mdia")?;
        let table = media.child(b"minf")?.child(b"stbl")?;
        let mut descriptions = table.child(b"stsd")?;
        descriptions.bytes(8)?;
        descriptions.child(b"av01")
    };
    description().is_some()
}

fn parse_track<'a>(file: &'a [u8], track: Reader<'a>) -> Option<Track<'a>> {
    let mut header = track.child(b"tkhd")?;
    let (version, _) = header.version_and_flags()?;
    let time_size = if version == 1 { 8 } else { 4 };
    header.bytes(time_size * 2)?;
    let id = header.u32()?;
    header.u32()?;
    let duration = header.uint(time_size)?;
    let endless = duration == u64::MAX >> (64 - time_size * 8);

    let reference = |kind: &FourCC| track.child(b"tref")?.child(kind)?.u32();
    let media = track.child(b"mdia")?;
    let mut media_header = media.child(b"mdhd")?;
    let (version, _) = media_header.version_and_flags()?;
    media_header.bytes(if version == 1 { 16 } else { 8 })?;
    let time_scale = media_header.u32()?;
    let mut handler = media.child(b"hdlr")?;
    handler.bytes(8)?;

    let table = media.child(b"minf")?.child(b"stbl")?;
    let mut descriptions = table.child(b"stsd")?;
    descriptions.bytes(8)?;
    let mut entry = descriptions.child(b"av01")?;
    entry.bytes(78)?;
    let mut color_boxes = ColorBoxes::default();
    while let Some((kind, content)) = entry.next_box() {
        if kind == *b"colr" {
            color_boxes.add(content)?;
        }
    }

    Some(Track {
        id,
        handler: handler.four_cc()?,
        auxiliary_of: reference(b"auxl"),
        premultiplied_by: reference(b"prem"),
        time_scale,
        plays: if endless {
            None
        } else {
            parse_plays(track, duration)
        },
        color_boxes,
        samples: parse_samples(file, table)?,
    })
}

/// How often the edit list plays the track. Without an edit list it plays for ever.
fn parse_plays(track: Reader<'_>, duration: u64) -> Option<u32> {
    let mut edits = track.child(b"edts")?.child(b"elst")?;
    let (version, flags) = edits.version_and_flags()?;
    edits.u32()?;
    let segment = edits.uint(if version == 1 { 8 } else { 4 })?;
    if flags & 1 == 0 || segment == 0 {
        return Some(1);
    }
    Some(duration.div_ceil(segment).clamp(1, u64::from(u32::MAX)) as u32)
}

fn parse_samples<'a>(file: &'a [u8], table: Reader<'a>) -> Option<Vec<Sample<'a>>> {
    let mut sizes = table.child(b"stsz")?;
    sizes.u32()?;
    let common_size = sizes.u32()?;
    let sample_count = sizes.u32()? as usize;
    if sample_count == 0 || sample_count > MAX_FRAMES {
        return None;
    }

    let (mut offsets, offset_size) = match table.child(b"stco") {
        Some(offsets) => (offsets, 4),
        None => (table.child(b"co64")?, 8),
    };
    offsets.bytes(8)?;
    let mut chunks = table.child(b"stsc")?;
    chunks.bytes(8)?;
    let mut times = table.child(b"stts")?;
    times.bytes(8)?;

    let mut samples = Vec::with_capacity(sample_count);
    let (mut same_duration, mut duration) = (0, 0);
    let (mut chunk, mut per_chunk) = (0, 0);
    let mut next_run = chunks.u32();
    while samples.len() < sample_count {
        chunk += 1;
        let mut offset = offsets.uint(offset_size)?;
        if next_run == Some(chunk) {
            per_chunk = chunks.u32()?;
            chunks.u32()?;
            next_run = chunks.u32();
        }
        for _ in 0..per_chunk {
            if samples.len() == sample_count {
                break;
            }
            while same_duration == 0 {
                same_duration = times.u32()?;
                duration = times.u32()?;
            }
            same_duration -= 1;
            let size = match common_size {
                0 => sizes.u32()?,
                size => size,
            };
            let end = offset.checked_add(u64::from(size))?;
            let data = file.get(usize::try_from(offset).ok()?..usize::try_from(end).ok()?)?;
            samples.push(Sample { data, duration });
            offset = end;
        }
    }
    Some(samples)
}
