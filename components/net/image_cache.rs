/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod svg_image;

use std::borrow::Cow;
use std::cell::OnceCell;
use std::cmp::min;
use std::collections::hash_map::Entry::{Occupied, Vacant};
use std::collections::{HashMap, HashSet, VecDeque};
use std::mem;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;

use imsz::imsz_from_reader;
use log::{debug, error, warn};
use malloc_size_of::{MallocConditionalSizeOf, MallocSizeOf as MallocSizeOfTrait, MallocSizeOfOps};
use malloc_size_of_derive::MallocSizeOf;
use mime::Mime;
use net_traits::image_cache::{
    FontResolver, Image, ImageCache, ImageCacheFactory, ImageCacheResponseCallback,
    ImageCacheResponseMessage, ImageCacheResult, ImageLoadListener, ImageOrMetadataAvailable,
    ImageResponse, PendingImageId, RasterizationCompleteResponse, VectorImage,
    VectorImageNaturalDimensions,
};
use net_traits::request::CorsSettings;
use net_traits::{FetchResponseMsg, Metadata, NetworkError};
use paint_api::{CrossProcessPaintApi, ImageUpdate, SerializableImageData};
use parking_lot::Mutex;
use pixels::{CorsStatus, ImageFrame, ImageMetadata, PixelFormat, RasterImage, load_from_memory};
use profile_traits::mem::{Report, ReportKind};
use profile_traits::path;
use rustc_hash::{FxHashMap, FxHashSet};
use servo_base::cross_process_instant::CrossProcessInstant;
use servo_base::generic_channel::GenericSharedMemory;
use servo_base::id::{PipelineId, WebViewId};
pub use servo_base::panic::SUPPRESS_ABORT_IN_PANIC_HOOK;
use servo_base::threadpool::ThreadPool;
use servo_svg::document::SvgTree;
use servo_svg::{ViewportSize, parse as svg_parser, tiny_skia};
use servo_url::{ImmutableOrigin, ServoUrl};
use uuid::Uuid;
use webrender_api::units::DeviceIntSize;
use webrender_api::{
    ImageDescriptor, ImageDescriptorFlags, ImageFormat, ImageKey as WebRenderImageKey,
};

use self::svg_image::SvgImage;
use crate::image_cache::KeyCacheState::PipelineClosed;

/// Returns `true` if embedder's custom panic hook handler should *not* treat the panic
/// as a fatal error that requires termination of the engine.
///
/// This is needed to catch and silence panics during SVG processing. `servoshell`
/// registers a custom panic hook that aborts the process in `hard_fail` mode
/// even when using `catch_unwind`.
pub fn should_panic_hook_suppress_termination() -> bool {
    SUPPRESS_ABORT_IN_PANIC_HOOK.get()
}

// We bake in rippy.png as a fallback, in case the embedder does not provide a broken
// image icon resource. This version is 229 bytes, so don't exchange it against
// something of higher resolution.
const FALLBACK_RIPPY: &[u8] = include_bytes!("resources/rippy.png");

/// The current SVG stack relies on `usvg` to provide the natural dimensions of
/// the SVG, which it automatically infers from the width/height/viewBox properties
/// of the SVG. Since these can be arbitrarily large, this can cause us to allocate
/// a pixmap with very large dimensions leading to the process being killed due to
/// memory exhaustion. For example, the `/css/css-transforms/perspective-svg-001.html`
/// test uses very large values for viewBox. Hence, we just clamp the maximum
/// width/height of the pixmap allocated for rasterization.
const MAX_SVG_PIXMAP_DIMENSION: u32 = 5000;

/// Armature: native SVG rasters up to this many pixels are drawn on the calling thread.
const MAX_SYNC_SVG_RASTER_PIXELS: u64 = 256 * 256;

//
// TODO(gw): Remaining work on image cache:
//     * Make use of the prefetch support in various parts of the code.
//     * Profile time in GetImageIfAvailable - might be worth caching these
//       results per paint / layout.
//
// MAYBE(Yoric):
//     * For faster lookups, it might be useful to store the LoadKey in the
//       DOM once we have performed a first load.

// ======================================================================
// Helper functions.
// ======================================================================

/// How the `width` or `height` attribute of an outermost `<svg>` element contributes to
/// the natural dimensions of an SVG image.
/// See <https://svgwg.org/svg2-draft/coords.html#SizingSVGInCSS>.
#[derive(Clone, Copy, MallocSizeOf, PartialEq)]
enum OutermostSvgSize {
    /// The attribute is missing or can't be parsed, so it behaves as `auto`.
    Auto,
    /// A negative length is invalid, so it also behaves as `auto`.
    Negative,
    /// A percentage, as a fraction. It can't be resolved against anything when determining
    /// the natural dimensions, so it doesn't give a natural dimension.
    Percentage(f32),
    /// An absolute length in CSS pixels, which is the natural dimension. A length of zero
    /// disables rendering of the element.
    Absolute(f32),
}

impl OutermostSvgSize {
    fn parse(value: Option<&str>) -> Self {
        let Some(length) = value.and_then(|value| value.trim().parse::<svgtypes::Length>().ok())
        else {
            return Self::Auto;
        };
        if !length.number.is_finite() {
            return Self::Auto;
        }
        if length.number < 0. {
            return Self::Negative;
        }
        // The CSS absolute length conversions. Font-relative units are resolved against a
        // `font-size` of `medium`, with `ex` taken as half an `em` like usvg does.
        let pixels_per_unit = match length.unit {
            svgtypes::LengthUnit::Percent => return Self::Percentage(length.number as f32 / 100.),
            svgtypes::LengthUnit::None | svgtypes::LengthUnit::Px => 1.,
            svgtypes::LengthUnit::Em => 16.,
            svgtypes::LengthUnit::Ex => 8.,
            svgtypes::LengthUnit::In => 96.,
            svgtypes::LengthUnit::Cm => 96. / 2.54,
            svgtypes::LengthUnit::Mm => 96. / 25.4,
            svgtypes::LengthUnit::Pt => 4. / 3.,
            svgtypes::LengthUnit::Pc => 16.,
        };
        Self::Absolute((length.number * pixels_per_unit) as f32)
    }

    fn natural_dimension(self) -> Option<f32> {
        match self {
            Self::Absolute(length) => Some(length),
            Self::Auto | Self::Negative | Self::Percentage(_) => None,
        }
    }

    /// The length this resolves to in a viewport of the given length, unless it is absolute.
    fn resolve_against_viewport(self, viewport_length: f32) -> Option<f32> {
        match self {
            Self::Absolute(_) => None,
            Self::Auto | Self::Negative => Some(viewport_length),
            Self::Percentage(fraction) => Some(fraction * viewport_length),
        }
    }
}

/// An SVG image without a `viewBox`, whose outermost `<svg>` element lacks an absolute width
/// or height. The parser resolves such sizes against a fixed size of 100 by 100 and then shrinks the
/// image to its content, but they should be resolved against the viewport that the image is
/// drawn in, with its content at its own scale. So the image is parsed again for each size it
/// is rasterized at, with those sizes replaced by the size of the viewport.
#[derive(Clone, MallocSizeOf)]
struct ViewportDependentSvg {
    #[conditional_malloc_size_of]
    text: Arc<String>,
    width: OutermostSvgSize,
    height: OutermostSvgSize,
    force_viewport_size: bool,
}

impl ViewportDependentSvg {
    fn tree_for_viewport(
        &self,
        viewport_width: f32,
        viewport_height: f32,
        svg_parser_options: &svg_parser::Options,
    ) -> Option<SvgImage> {
        let document = parse_xml(&self.text).ok()?;
        let text = with_outermost_svg_sizes(
            &self.text,
            &document,
            self.force_viewport_size
                .then_some(viewport_width)
                .or_else(|| self.width.resolve_against_viewport(viewport_width))
                .map(Some),
            self.force_viewport_size
                .then_some(viewport_height)
                .or_else(|| self.height.resolve_against_viewport(viewport_height))
                .map(Some),
        );
        let resolved_document = match &text {
            Cow::Borrowed(_) => document,
            Cow::Owned(text) => parse_xml(text).ok()?,
        };
        SvgImage::parse(&resolved_document, svg_parser_options).ok()
    }
}

const INVALID_SVG_DOCUMENT: &str = "Not a valid SVG document";

fn parse_xml(text: &str) -> Result<svg_parser::roxmltree::Document<'_>, &'static str> {
    let options = svg_parser::roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    svg_parser::roxmltree::Document::parse_with_options(text, options).map_err(|error| {
        warn!("Error when parsing SVG data: {error}");
        INVALID_SVG_DOCUMENT
    })
}

/// Returns `text`, the source of `document`, with the `width` and `height` attributes of its
/// root element changed: `None` keeps an attribute, `Some(None)` removes it and
/// `Some(Some(length))` sets it to that length.
fn with_outermost_svg_sizes<'a>(
    text: &'a str,
    document: &svg_parser::roxmltree::Document,
    width: Option<Option<f32>>,
    height: Option<Option<f32>>,
) -> Cow<'a, str> {
    if width.is_none() && height.is_none() {
        return Cow::Borrowed(text);
    }
    let root = document.root_element();
    let element_start = root.range().start;
    // New attributes go right after the element name.
    let after_element_name = text[element_start..]
        .find(|character: char| character.is_whitespace() || matches!(character, '/' | '>'))
        .map_or(element_start, |offset| element_start + offset);
    let mut edits: Vec<_> = [("width", width), ("height", height)]
        .into_iter()
        .filter_map(|(name, value)| {
            let range = root
                .attributes()
                .find(|attribute| attribute.namespace().is_none() && attribute.name() == name)
                .map_or(after_element_name..after_element_name, |attribute| {
                    attribute.range()
                });
            let replacement =
                value?.map_or_else(String::new, |length| format!(" {name}=\"{length}\" "));
            Some((range, replacement))
        })
        .collect();
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut text = text.to_owned();
    for (range, replacement) in edits {
        text.replace_range(range, &replacement);
    }
    Cow::Owned(text)
}

/// <https://svgwg.org/svg2-draft/coords.html#SizingSVGInCSS>
fn natural_dimensions_of_outermost_svg_element(
    width: OutermostSvgSize,
    height: OutermostSvgSize,
    view_box: Option<svgtypes::ViewBox>,
) -> VectorImageNaturalDimensions {
    let width = width.natural_dimension();
    let height = height.natural_dimension();
    // > If the width and height sizing properties on the outermost svg element are both
    // > absolute values, the natural aspect ratio is width / height.
    // > Otherwise, if a positive-sized viewBox is specified, the natural aspect ratio is
    // > the aspect ratio of the viewBox.
    // A degenerate ratio, where either part is zero, counts as no natural aspect ratio.
    // See <https://drafts.csswg.org/css-images/#natural-aspect-ratio>.
    let ratio = match (width, height) {
        (Some(width), Some(height)) => Some(width / height),
        _ => view_box.map(|view_box| (view_box.w / view_box.h) as f32),
    }
    .filter(|ratio| ratio.is_normal());
    VectorImageNaturalDimensions {
        width,
        height,
        ratio,
    }
}

struct ParsedSvgDocument {
    tree: SvgImage,
    natural_dimensions: VectorImageNaturalDimensions,
    viewport_dependent: Option<ViewportDependentSvg>,
    background: Option<svgtypes::Color>,
}

/// The CSS background color of the outermost `<svg>` element, from its `style` attribute.
/// The SVG rasterizer doesn't paint it, but the root element's background is part of the image.
fn root_background_color(root: &svg_parser::roxmltree::Node) -> Option<svgtypes::Color> {
    let style = root.attribute("style")?;
    let mut background = None;
    for declaration in style.split(';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        if name != "background" && name != "background-color" {
            continue;
        }
        let value = value.trim().trim_end_matches("!important").trim();
        if let Ok(color) = value.parse::<svgtypes::Color>() {
            background = Some(color);
        }
    }
    background.filter(|color| color.alpha > 0)
}

/// View attributes selected by an SVG fragment identifier. Only attributes supplied by the
/// fragment replace those on the outermost `<svg>` element.
struct SvgViewFragment {
    view_box: Option<String>,
    preserve_aspect_ratio: Option<String>,
    transform: Option<String>,
}

impl SvgViewFragment {
    fn from_url_fragment(
        fragment: &str,
        document: &svg_parser::roxmltree::Document,
    ) -> Option<Self> {
        let decoded = percent_encoding::percent_decode_str(fragment)
            .decode_utf8()
            .ok()?;
        let mut components = decoded.split('&');
        let view = components.next()?.trim();
        // An SVG view can be followed by time segments, but not by a spatial segment.
        if components.any(|component| !component.starts_with("t=")) {
            return None;
        }

        if let Some(attributes) = view
            .strip_prefix("svgView(")
            .and_then(|view| view.strip_suffix(')'))
        {
            let mut result = Self {
                view_box: None,
                preserve_aspect_ratio: None,
                transform: None,
            };
            if attributes.trim().is_empty() {
                return None;
            }
            for attribute in attributes.split(';') {
                let attribute = attribute.trim();
                if let Some(value) = attribute
                    .strip_prefix("viewBox(")
                    .and_then(|value| value.strip_suffix(')'))
                {
                    if result.view_box.is_some() {
                        return None;
                    }
                    result.view_box = Some(Self::view_box(value)?);
                } else if let Some(value) = attribute
                    .strip_prefix("preserveAspectRatio(")
                    .and_then(|value| value.strip_suffix(')'))
                {
                    if result.preserve_aspect_ratio.is_some() {
                        return None;
                    }
                    result.preserve_aspect_ratio = Some(Self::preserve_aspect_ratio(value)?);
                } else if let Some(value) = attribute
                    .strip_prefix("transform(")
                    .and_then(|value| value.strip_suffix(')'))
                {
                    if result.transform.is_some() {
                        return None;
                    }
                    result.transform = Some(Self::transform(value)?);
                } else {
                    return None;
                }
            }
            return Some(result);
        }

        // A bare name addresses a predefined `<view>` in the referenced SVG.
        let node = document.descendants().find(|node| {
            node.is_element() &&
                node.tag_name().name() == "view" &&
                node.tag_name().namespace() == Some("http://www.w3.org/2000/svg") &&
                node.attribute("id") == Some(view)
        })?;
        Some(Self {
            view_box: node.attribute("viewBox").and_then(Self::view_box),
            preserve_aspect_ratio: node
                .attribute("preserveAspectRatio")
                .and_then(Self::preserve_aspect_ratio),
            transform: None,
        })
    }

    fn view_box(value: &str) -> Option<String> {
        let box_ = value.parse::<svgtypes::ViewBox>().ok()?;
        if ![box_.x, box_.y, box_.w, box_.h]
            .iter()
            .all(|value| value.is_finite()) ||
            box_.w < 0. ||
            box_.h < 0.
        {
            return None;
        }
        Some(format!("{} {} {} {}", box_.x, box_.y, box_.w, box_.h))
    }

    fn preserve_aspect_ratio(value: &str) -> Option<String> {
        let value = value.trim();
        if !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character.is_ascii_whitespace()) ||
            value.parse::<svgtypes::AspectRatio>().is_err()
        {
            return None;
        }
        Some(value.to_owned())
    }

    fn transform(value: &str) -> Option<String> {
        let value = value.trim();
        if !value.chars().all(|character| {
            character.is_ascii_alphanumeric() ||
                character.is_ascii_whitespace() ||
                matches!(character, '.' | ',' | '+' | '-' | '(' | ')')
        }) {
            return None;
        }
        let mut transforms = svgtypes::TransformListParser::from(value);
        transforms.next()?.ok()?;
        if transforms.any(|transform| transform.is_err()) {
            return None;
        }
        Some(value.to_owned())
    }
}

fn with_outermost_svg_view(
    text: &str,
    document: &svg_parser::roxmltree::Document,
    view: &SvgViewFragment,
) -> String {
    let root = document.root_element();
    let element_start = root.range().start;
    let after_element_name = text[element_start..]
        .find(|character: char| character.is_whitespace() || matches!(character, '/' | '>'))
        .map_or(element_start, |offset| element_start + offset);
    let mut edits: Vec<_> = [
        ("viewBox", view.view_box.as_ref()),
        ("preserveAspectRatio", view.preserve_aspect_ratio.as_ref()),
        ("transform", view.transform.as_ref()),
    ]
    .into_iter()
    .filter_map(|(name, value)| {
        let range = root
            .attributes()
            .find(|attribute| attribute.namespace().is_none() && attribute.name() == name)
            .map_or(after_element_name..after_element_name, |attribute| {
                attribute.range()
            });
        Some((range, format!(" {name}=\"{}\" ", value?)))
    })
    .collect();
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    let mut text = text.to_owned();
    for (range, replacement) in edits {
        text.replace_range(range, &replacement);
    }
    text
}

/// A rectangular media fragment in the source image's CSS pixel coordinates.
/// <https://www.w3.org/TR/media-frags/#naming-space>
#[derive(Clone, Copy, Debug, MallocSizeOf)]
struct SpatialFragment {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl SpatialFragment {
    fn from_url_fragment(fragment: &str, image_width: f32, image_height: f32) -> Option<Self> {
        // An SVG view specification cannot be combined with a spatial media fragment.
        // <https://svgwg.org/svg2-draft/linking.html#SVGFragmentIdentifiersDefinitions>
        if fragment.split('&').any(|part| {
            percent_encoding::percent_decode_str(part)
                .decode_utf8()
                .is_ok_and(|part| part.starts_with("svgView("))
        }) {
            return None;
        }
        let mut result = None;
        for component in fragment.split('&') {
            let Some((name, value)) = component.split_once('=') else {
                continue;
            };
            let (Ok(name), Ok(value)) = (
                percent_encoding::percent_decode_str(name).decode_utf8(),
                percent_encoding::percent_decode_str(value).decode_utf8(),
            ) else {
                continue;
            };
            if name != "xywh" {
                continue;
            }
            let (percent, coordinates) = match value.split_once(':') {
                Some(("pixel", coordinates)) => (false, coordinates),
                Some(("percent", coordinates)) => (true, coordinates),
                Some(_) => continue,
                None => (false, value.as_ref()),
            };
            let coordinates = coordinates
                .split(',')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>();
            let Ok(coordinates) = coordinates else {
                continue;
            };
            let [x, y, width, height] = coordinates.as_slice() else {
                continue;
            };
            if *width == 0 ||
                *height == 0 ||
                percent && [x, y, width, height].iter().any(|n| **n > 100)
            {
                continue;
            }
            let (x, y, width, height) = if percent {
                (
                    *x as f32 * image_width / 100.,
                    *y as f32 * image_height / 100.,
                    *width as f32 * image_width / 100.,
                    *height as f32 * image_height / 100.,
                )
            } else {
                (*x as f32, *y as f32, *width as f32, *height as f32)
            };
            if x >= image_width || y >= image_height {
                continue;
            }
            result = Some(Self {
                x,
                y,
                width: width.min(image_width - x),
                height: height.min(image_height - y),
            });
        }
        result
    }
}

fn parse_svg_document_in_memory(
    bytes: &[u8],
    url_fragment: Option<&str>,
    svg_parser_options: &svg_parser::Options,
) -> Result<ParsedSvgDocument, &'static str> {
    // The resolved render scene omits whether the root `width`, `height` and `viewBox` attributes were
    // given, so parse the XML first and read them from the document.
    let decompressed;
    let bytes = if bytes.starts_with(&[0x1f, 0x8b]) {
        decompressed = svg_parser::decompress_svgz(bytes).map_err(|_| INVALID_SVG_DOCUMENT)?;
        &decompressed
    } else {
        bytes
    };
    let text = std::str::from_utf8(bytes).map_err(|_| INVALID_SVG_DOCUMENT)?;
    let document = parse_xml(text)?;
    let root = document.root_element();
    let view =
        url_fragment.and_then(|fragment| SvgViewFragment::from_url_fragment(fragment, &document));
    let width = OutermostSvgSize::parse(root.attribute("width"));
    let height = OutermostSvgSize::parse(root.attribute("height"));
    let view_box_attribute = view
        .as_ref()
        .and_then(|view| view.view_box.as_deref())
        .or_else(|| root.attribute("viewBox"));
    let view_box =
        view_box_attribute.and_then(|view_box| view_box.parse::<svgtypes::ViewBox>().ok());
    let natural_dimensions = natural_dimensions_of_outermost_svg_element(width, height, view_box);
    // > A negative value for <width> or <height> is an error and invalidates the 'viewBox'
    // > attribute. A value of zero disables rendering of the element.
    // <https://svgwg.org/svg2-draft/coords.html#ViewBoxAttribute>
    let view_box_disables_rendering = view_box_attribute.is_some_and(|view_box| {
        let numbers: Vec<f64> = svgtypes::NumberListParser::from(view_box)
            .map_while(Result::ok)
            .collect();
        matches!(numbers[..], [_, _, width, height] if width == 0. || height == 0.)
    });

    let to_parse_error = |error| {
        warn!("Error when parsing SVG data: {error}");
        INVALID_SVG_DOCUMENT
    };
    if view_box_disables_rendering || [width, height].contains(&OutermostSvgSize::Absolute(0.)) {
        // A width or height of zero, of the element or of its `viewBox`, disables rendering.
        // The parser rejects some of these documents, so render an empty document instead.
        return Ok(ParsedSvgDocument {
            tree: SvgImage::empty(),
            natural_dimensions,
            viewport_dependent: None,
            background: None,
        });
    }

    // The parser rejects negative sizes, which behave as `auto`, so remove them.
    let remove_if_negative =
        |size: OutermostSvgSize| (size == OutermostSvgSize::Negative).then_some(None);
    let text = with_outermost_svg_sizes(
        text,
        &document,
        remove_if_negative(width),
        remove_if_negative(height),
    );
    let text = if let Some(view) = view.as_ref() {
        let revised;
        let view_document = match &text {
            Cow::Borrowed(_) => &document,
            Cow::Owned(text) => {
                revised = parse_xml(text)?;
                &revised
            },
        };
        Cow::Owned(with_outermost_svg_view(&text, view_document, view))
    } else {
        text
    };
    let tree = match &text {
        Cow::Borrowed(_) => SvgImage::parse(&document, svg_parser_options),
        Cow::Owned(text) => SvgImage::parse(&parse_xml(text)?, svg_parser_options),
    }
    .map_err(to_parse_error)?;
    let has_absolute_size = |size| matches!(size, OutermostSvgSize::Absolute(_));
    // A non-scaling stroke is outlined in the outer SVG viewport. If the root
    // uses a viewBox but has an automatic size, rasterizing at a natural size
    // and scaling the bitmap would scale that stroke as well. Resolve the root
    // size against the actual image viewport before constructing its paths.
    let inline_non_scaling_stroke = root.attribute("data-armature-inline-svg") == Some("true") &&
        text.contains("non-scaling-stroke");
    let viewport_dependent = (view.is_some() ||
        (view_box.is_none() || inline_non_scaling_stroke) &&
            !(has_absolute_size(width) && has_absolute_size(height)))
    .then(|| ViewportDependentSvg {
        text: Arc::new(text.into_owned()),
        width,
        height,
        force_viewport_size: view.is_some(),
    });
    Ok(ParsedSvgDocument {
        tree,
        natural_dimensions,
        viewport_dependent,
        background: root_background_color(&root),
    })
}

fn decode_bytes_sync(
    key: LoadKey,
    bytes: &[u8],
    cors: CorsStatus,
    content_type: Option<Mime>,
    url_fragment: Option<&str>,
    svg_parser_options: &svg_parser::Options,
) -> DecoderMsg {
    let is_svg_document = content_type.is_some_and(|content_type| {
        (
            content_type.type_(),
            content_type.subtype(),
            content_type.suffix(),
        ) == (mime::IMAGE, mime::SVG, Some(mime::XML))
    });

    let image = if is_svg_document {
        parse_svg_document_in_memory(bytes, url_fragment, svg_parser_options)
            .ok()
            .map(|document| {
                let size = document.tree.size();
                let spatial_fragment = url_fragment.and_then(|fragment| {
                    SpatialFragment::from_url_fragment(fragment, size.width(), size.height())
                });
                let natural_dimensions =
                    spatial_fragment.map_or(document.natural_dimensions, |clip| {
                        VectorImageNaturalDimensions {
                            width: Some(clip.width),
                            height: Some(clip.height),
                            ratio: Some(clip.width / clip.height),
                        }
                    });
                DecodedImage::Vector(VectorImageData {
                    svg_tree: Arc::new(document.tree),
                    background: document.background,
                    natural_dimensions,
                    viewport_dependent: document.viewport_dependent,
                    spatial_fragment,
                    cors_status: cors,
                })
            })
    } else {
        load_from_memory(bytes, cors).map(DecodedImage::Raster)
    };

    DecoderMsg { key, image }
}

fn set_webrender_image_key(
    paint_api: &CrossProcessPaintApi,
    image: &mut RasterImage,
    image_key: WebRenderImageKey,
) {
    if image.id.is_some() {
        return;
    }

    let (descriptor, ipc_shared_memory, should_be_cached) =
        image.webrender_image_descriptor_and_data_for_frame(0);
    let data = SerializableImageData::Raw(ipc_shared_memory);

    paint_api.add_image(image_key, descriptor, data, should_be_cached);
    image.id = Some(image_key);
}

// ======================================================================
// Aux structs and enums.
// ======================================================================

/// <https://html.spec.whatwg.org/multipage/#list-of-available-images>
type ImageKey = (ServoUrl, ImmutableOrigin, Option<CorsSettings>);

// Represents all the currently pending loads/decodings. For
// performance reasons, loads are indexed by a dedicated load key.
#[derive(Default, MallocSizeOf)]
struct AllPendingLoads {
    // The loads, indexed by a load key. Used during most operations,
    // for performance reasons.
    loads: FxHashMap<LoadKey, PendingLoad>,

    // Get a load key from its url and requesting origin. Used ony when starting and
    // finishing a load or when adding a new listener.
    url_to_load_key: HashMap<ImageKey, LoadKey>,

    // A counter used to generate instances of LoadKey
    keygen: LoadKeyGenerator,
}

impl AllPendingLoads {
    fn new() -> AllPendingLoads {
        AllPendingLoads {
            loads: FxHashMap::default(),
            url_to_load_key: HashMap::default(),
            keygen: LoadKeyGenerator::new(),
        }
    }

    // get a PendingLoad from its LoadKey.
    fn get_by_key_mut(&mut self, key: &LoadKey) -> Option<&mut PendingLoad> {
        self.loads.get_mut(key)
    }

    fn remove(&mut self, key: &LoadKey) -> Option<PendingLoad> {
        self.loads.remove(key).inspect(|pending_load| {
            self.url_to_load_key
                .remove(&(
                    pending_load.url.clone(),
                    pending_load.load_origin.clone(),
                    pending_load.cors_setting,
                ))
                .unwrap();
        })
    }

    fn get_cached(
        &mut self,
        url: ServoUrl,
        origin: &ImmutableOrigin,
        cors_status: Option<CorsSettings>,
    ) -> CacheResult<'_> {
        match self
            .url_to_load_key
            .entry((url.clone(), origin.clone(), cors_status))
        {
            Occupied(url_entry) => {
                let load_key = url_entry.get();
                CacheResult::Hit(*load_key, self.loads.get_mut(load_key).unwrap())
            },
            Vacant(url_entry) => {
                let load_key = self.keygen.next();
                url_entry.insert(load_key);

                let pending_load = PendingLoad::new(url, origin.clone(), cors_status);
                match self.loads.entry(load_key) {
                    Occupied(_) => unreachable!(),
                    Vacant(load_entry) => {
                        let mut_load = load_entry.insert(pending_load);
                        CacheResult::Miss(Some((load_key, mut_load)))
                    },
                }
            },
        }
    }
}

/// Result of accessing a cache.
enum CacheResult<'a> {
    /// The value was in the cache.
    Hit(LoadKey, &'a mut PendingLoad),
    /// The value was not in the cache and needed to be regenerated.
    Miss(Option<(LoadKey, &'a mut PendingLoad)>),
}

/// Represents an image that has completed loading.
/// Images that fail to load (due to network or decode
/// failure) are still stored here, so that they aren't
/// fetched again.
#[derive(MallocSizeOf)]
struct CompletedLoad {
    image_response: ImageResponse,
    id: PendingImageId,
}

impl CompletedLoad {
    fn new(image_response: ImageResponse, id: PendingImageId) -> CompletedLoad {
        CompletedLoad { image_response, id }
    }
}

#[derive(Clone, MallocSizeOf)]
struct VectorImageData {
    #[conditional_malloc_size_of]
    svg_tree: Arc<SvgImage>,
    #[ignore_malloc_size_of = "plain data"]
    background: Option<svgtypes::Color>,
    natural_dimensions: VectorImageNaturalDimensions,
    viewport_dependent: Option<ViewportDependentSvg>,
    spatial_fragment: Option<SpatialFragment>,
    cors_status: CorsStatus,
}

impl std::fmt::Debug for VectorImageData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VectorImageData").finish()
    }
}

enum DecodedImage {
    Raster(RasterImage),
    Vector(VectorImageData),
}

/// Message that the decoder worker threads send to the image cache.
struct DecoderMsg {
    key: LoadKey,
    image: Option<DecodedImage>,
}

#[derive(MallocSizeOf)]
enum ImageBytes {
    InProgress(Vec<u8>),
    Complete(#[conditional_malloc_size_of] Arc<Vec<u8>>),
}

impl ImageBytes {
    fn extend_from_slice(&mut self, data: &[u8]) {
        match *self {
            ImageBytes::InProgress(ref mut bytes) => bytes.extend_from_slice(data),
            ImageBytes::Complete(_) => panic!("attempted modification of complete image bytes"),
        }
    }

    fn mark_complete(&mut self) -> Arc<Vec<u8>> {
        let mut bytes = {
            let own_bytes = match *self {
                ImageBytes::InProgress(ref mut bytes) => bytes,
                ImageBytes::Complete(_) => panic!("attempted modification of complete image bytes"),
            };
            mem::take(own_bytes)
        };
        bytes.shrink_to_fit();
        let bytes = Arc::new(bytes);
        *self = ImageBytes::Complete(bytes.clone());
        bytes
    }

    fn as_slice(&self) -> &[u8] {
        match *self {
            ImageBytes::InProgress(ref bytes) => bytes,
            ImageBytes::Complete(ref bytes) => bytes,
        }
    }

    fn set_capacity(&mut self, size: usize) {
        match self {
            ImageBytes::InProgress(items) => items.reserve(size.saturating_sub(items.len())),
            ImageBytes::Complete(_) => error!("Want to set capacity on already completed image."),
        }
    }
}

// A key used to communicate during loading.
type LoadKey = PendingImageId;

#[derive(Default, MallocSizeOf)]
struct LoadKeyGenerator {
    counter: u64,
}

impl LoadKeyGenerator {
    fn new() -> LoadKeyGenerator {
        LoadKeyGenerator { counter: 0 }
    }
    fn next(&mut self) -> PendingImageId {
        self.counter += 1;
        PendingImageId(self.counter)
    }
}

#[derive(Debug)]
enum LoadResult {
    LoadedRasterImage(RasterImage),
    LoadedVectorImage(VectorImageData),
    FailedToLoadOrDecode,
}

/// Represents an image that is either being loaded
/// by the resource thread, or decoded by a worker thread.
#[derive(MallocSizeOf)]
struct PendingLoad {
    /// The bytes loaded so far. Reset to an empty vector once loading
    /// is complete and the buffer has been transmitted to the decoder.
    bytes: ImageBytes,

    /// Image metadata, if available.
    metadata: Option<ImageMetadata>,

    /// Once loading is complete, the result of the operation.
    result: Option<Result<(), NetworkError>>,

    /// The time when the response finished loading.
    response_end: Option<CrossProcessInstant>,

    /// The listeners that are waiting for this response to complete.
    listeners: Vec<ImageLoadListener>,

    /// The url being loaded. Do not forget that this may be several Mb
    /// if we are loading a data: url.
    url: ServoUrl,

    /// The origin that requested this load.
    load_origin: ImmutableOrigin,

    /// The CORS attribute setting for the requesting
    cors_setting: Option<CorsSettings>,

    /// The CORS status of this image response.
    cors_status: CorsStatus,

    /// The URL of the final response that contains a body.
    final_url: Option<ServoUrl>,

    /// The MIME type from the `Content-type` header of the HTTP response, if any.
    content_type: Option<Mime>,
}

impl PendingLoad {
    fn new(
        url: ServoUrl,
        load_origin: ImmutableOrigin,
        cors_setting: Option<CorsSettings>,
    ) -> PendingLoad {
        PendingLoad {
            bytes: ImageBytes::InProgress(vec![]),
            metadata: None,
            result: None,
            response_end: None,
            listeners: vec![],
            url,
            load_origin,
            final_url: None,
            cors_setting,
            cors_status: CorsStatus::Unsafe,
            content_type: None,
        }
    }

    fn add_listener(&mut self, listener: ImageLoadListener) {
        self.listeners.push(listener);
    }
}

/// Armature: paints a native SVG tree at `width` by `height` pixels, scaled down to fit the
/// tree's raster budget.
fn render_native_svg_tree(
    tree: &SvgTree,
    viewport: ViewportSize,
    width: u32,
    height: u32,
    image_id: PendingImageId,
) -> RasterImage {
    let max_pixels = servo_svg::max_raster_pixels(tree);
    let requested_pixels = f64::from(width) * f64::from(height);
    let downscale = (f64::from(max_pixels) / requested_pixels).sqrt().min(1.0);
    let pixmap_width = ((f64::from(width) * downscale) as u32).clamp(1, max_pixels);
    let pixmap_height =
        ((f64::from(height) * downscale) as u32).clamp(1, max_pixels / pixmap_width);
    let transform = tiny_skia::Transform::from_scale(
        pixmap_width as f32 / viewport.width,
        pixmap_height as f32 / viewport.height,
    );
    let mut bytes = vec![0; pixmap_width as usize * pixmap_height as usize * 4];
    if let Some(mut pixmap) =
        tiny_skia::PixmapMut::from_bytes(&mut bytes, pixmap_width, pixmap_height)
    {
        // Keep a panic while painting from terminating the engine.
        SUPPRESS_ABORT_IN_PANIC_HOOK.set(true);
        let painted = std::panic::catch_unwind(AssertUnwindSafe(|| {
            servo_svg::render_svg_tree(tree, viewport, transform, &mut pixmap);
        }));
        SUPPRESS_ABORT_IN_PANIC_HOOK.set(false);
        if painted.is_err() {
            warn!("Painting native SVG tree {image_id:?} at {width}x{height} panicked");
            pixmap.fill(tiny_skia::Color::TRANSPARENT);
        }
    }
    RasterImage {
        metadata: ImageMetadata {
            width: pixmap_width,
            height: pixmap_height,
        },
        format: PixelFormat::RGBA8,
        frames: vec![ImageFrame {
            delay: None,
            byte_range: 0..bytes.len(),
            width: pixmap_width,
            height: pixmap_height,
        }],
        bytes: Arc::new(bytes),
        id: None,
        cors_status: CorsStatus::Safe,
        load_time: None,
        is_opaque: false,
        loop_count: None,
    }
}

/// Armature: an outer `<svg>` drawn by the native SVG pipeline.
struct NativeSvgTree {
    tree: Arc<SvgTree>,
    viewport: ViewportSize,
    /// The id of the rasters of `tree`.
    image_id: PendingImageId,
    /// The id of an older tree's finished rasters, painted until `image_id` has one.
    previous: Option<PendingImageId>,
}

#[derive(Default, MallocSizeOf)]
struct RasterizationTask {
    #[ignore_malloc_size_of = "Fn is difficult to measure"]
    listeners: Vec<(PipelineId, ImageCacheResponseCallback)>,
    result: Option<RasterImage>,
}

/// Used for storing images that do not have a `WebRenderImageKey` yet.
#[derive(Debug, MallocSizeOf)]
enum PendingKey {
    RasterImage((LoadKey, RasterImage)),
    Svg((LoadKey, RasterImage, DeviceIntSize)),
}

/// The state of the `WebRenderImageKey`` cache
#[derive(Debug, Default, MallocSizeOf)]
enum KeyCacheState {
    /// We already requested a batch of keys.
    PendingBatch,
    /// We have some keys in the cache.
    Ready(Vec<WebRenderImageKey>),
    /// Currently filling images from the KeyCache. No new keys will be requested.
    Processing,
    /// We will not process any images anymore because the pipeline is shut down.
    #[default]
    PipelineClosed,
}

impl KeyCacheState {
    fn size(&self) -> usize {
        match self {
            KeyCacheState::PendingBatch |
            KeyCacheState::Processing |
            KeyCacheState::PipelineClosed => 0,
            KeyCacheState::Ready(items) => items.len(),
        }
    }
}

/// As getting new keys takes a round trip over the constellation, we keep a small cache of them.
/// Additionally, this cache will store image resources that do not have a key yet because those
/// are needed to complete the load.
#[derive(Default, MallocSizeOf)]
struct KeyCache {
    /// A cache of `WebRenderImageKey`.
    cache: KeyCacheState,
    /// These images are loaded but have no key assigned to yet.
    images_pending_keys: VecDeque<PendingKey>,
    /// A set of `LoadKey` and image size pairs which have been evicted
    /// but are either being rasterized or are in images_pending_key
    evicted_images: HashSet<(LoadKey, DeviceIntSize)>,
}

impl KeyCache {
    fn new() -> Self {
        KeyCache {
            cache: KeyCacheState::Ready(Vec::new()),
            images_pending_keys: VecDeque::new(),
            evicted_images: HashSet::new(),
        }
    }
}

#[derive(Debug, Default, MallocSizeOf)]
/// A structure that stores if a current SVG element with a PendingImageId and a DeviceIntSize is already being rasterized.
struct SvgRasterizationTaskStore(FxHashSet<(PendingImageId, DeviceIntSize)>);

impl SvgRasterizationTaskStore {
    /// Returns true if it is already being rasterized, otherwise false and sets it.
    fn is_or_set_being_rasterized(
        &mut self,
        pending_image_id: PendingImageId,
        size: DeviceIntSize,
    ) -> bool {
        !self.0.insert((pending_image_id, size))
    }

    /// Removes the task
    fn remove_being_rasterized(&mut self, pending_image_id: PendingImageId, size: DeviceIntSize) {
        self.0.remove(&(pending_image_id, size));
    }

    fn remove_all_for_id(&mut self, pending_image_id: PendingImageId) {
        self.0.retain(|(id, _size)| *id != pending_image_id);
    }
}

/// ## Image cache implementation.
#[derive(MallocSizeOf)]
struct ImageCacheStore {
    /// Images that are loading over network, or decoding.
    pending_loads: AllPendingLoads,

    /// Images that have finished loading (successful or not)
    completed_loads: HashMap<ImageKey, CompletedLoad>,

    /// Vector (e.g. SVG) images that have been sucessfully loaded and parsed
    /// but are yet to be rasterized. Since the same SVG data can be used for
    /// rasterizing at different sizes, we use this hasmap to share the data.
    vector_images: FxHashMap<PendingImageId, VectorImageData>,

    /// Vector images for which rasterization at a particular size has started
    /// or completed. If completed, the `result` member of `RasterizationTask`
    /// contains the rasterized image.
    rasterized_vector_images: FxHashMap<(PendingImageId, DeviceIntSize), RasterizationTask>,

    /// Maps a pending image id to a set of sizes for which that image was requested
    svg_rasterization_task_store: SvgRasterizationTaskStore,

    /// The [`RasterImage`] used for the broken image icon, initialized lazily, only when necessary.
    #[conditional_malloc_size_of]
    broken_image_icon_image: OnceCell<Option<Arc<RasterImage>>>,

    /// Cross-process `Paint` API instance.
    paint_api: CrossProcessPaintApi,

    /// Keys of the alpha mask copies of images, by the key of the image.
    alpha_mask_keys: FxHashMap<WebRenderImageKey, WebRenderImageKey>,

    /// Keys of images generated by layout, by a hash of their contents.
    generated_image_keys: FxHashMap<u64, WebRenderImageKey>,

    /// The [`WebView`] of the `Webview` associated with this [`ImageCache`].
    webview_id: WebViewId,

    /// The [`PipelineId`] of the `Pipeline` associated with this [`ImageCache`].
    pipeline_id: PipelineId,

    /// Main struct to handle the cache of `WebRenderImageKey` and
    /// images that do not have a key yet.
    key_cache: KeyCache,
}

impl ImageCacheStore {
    /// Armature: whether any raster of `image_id` has finished.
    fn has_vector_raster(&self, image_id: PendingImageId) -> bool {
        self.rasterized_vector_images
            .iter()
            .any(|((id, _), task)| *id == image_id && task.result.is_some())
    }

    #[cfg(feature = "test-util")]
    fn number_of_rasterize_tasks(&self) -> usize {
        self.svg_rasterization_task_store.0.len()
    }

    /// Finishes loading the image by setting the WebRenderImageKey and calling `compete_load` or `complete_load_svg`.
    fn set_key_and_finish_load(&mut self, pending_image: PendingKey, image_key: WebRenderImageKey) {
        match pending_image {
            PendingKey::RasterImage((pending_id, mut raster_image)) => {
                // We can have concurrent sync and async loads for the same image, so if it's
                // not pending anymore we early return since the async result will be ignored in that case.
                if self.pending_loads.get_by_key_mut(&pending_id).is_none() {
                    return;
                }
                set_webrender_image_key(&self.paint_api, &mut raster_image, image_key);
                self.complete_load(pending_id, LoadResult::LoadedRasterImage(raster_image));
            },
            PendingKey::Svg((pending_id, mut raster_image, requested_size)) => {
                // We can have concurrent sync and async loads for the same image, so if it's
                // not pending anymore we early return since the async result will be ignored in that case.
                if !self
                    .rasterized_vector_images
                    .contains_key(&(pending_id, requested_size))
                {
                    return;
                }
                set_webrender_image_key(&self.paint_api, &mut raster_image, image_key);
                self.svg_rasterization_task_store
                    .remove_being_rasterized(pending_id, requested_size);
                self.complete_load_svg(raster_image, pending_id, requested_size);
            },
        }
    }

    /// If a key is available the image will be immediately loaded, otherwise it will load then the next batch of
    /// keys is received. Only call this if the image does not have a `LoadKey` yet.
    fn load_image_with_keycache(&mut self, pending_image: PendingKey) {
        if let PendingKey::Svg((pending_id, ref _raster_image, requested_size)) = pending_image &&
            self.key_cache
                .evicted_images
                .remove(&(pending_id, requested_size))
        {
            self.svg_rasterization_task_store
                .remove_being_rasterized(pending_id, requested_size);
            return;
        }
        match self.key_cache.cache {
            KeyCacheState::PendingBatch | KeyCacheState::Processing => {
                self.key_cache.images_pending_keys.push_back(pending_image);
            },
            KeyCacheState::Ready(ref mut cache) => match cache.pop() {
                Some(image_key) => {
                    self.set_key_and_finish_load(pending_image, image_key);
                },
                None => {
                    self.key_cache.images_pending_keys.push_back(pending_image);
                    self.fetch_more_image_keys();
                },
            },
            KeyCacheState::PipelineClosed => {},
        }
    }

    fn evict_image_from_keycache(
        &mut self,
        image_id: &PendingImageId,
        requested_size: &DeviceIntSize,
    ) {
        self.key_cache
            .evicted_images
            .insert((*image_id, *requested_size));
    }

    fn fetch_more_image_keys(&mut self) {
        self.key_cache.cache = KeyCacheState::PendingBatch;
        self.paint_api
            .generate_image_key_async(self.webview_id, self.pipeline_id);
    }

    /// Insert received keys into the cache and complete the loading of images.
    fn insert_keys_and_load_images(&mut self, image_keys: Vec<WebRenderImageKey>) {
        match &mut self.key_cache.cache {
            KeyCacheState::Processing => {
                // We can set this now to ready as we have the exclusive write access.
                self.key_cache.cache = KeyCacheState::Ready(image_keys);
                let len = min(
                    self.key_cache.cache.size(),
                    self.key_cache.images_pending_keys.len(),
                );
                let images = self
                    .key_cache
                    .images_pending_keys
                    .drain(0..len)
                    .collect::<Vec<PendingKey>>();
                for key in images {
                    self.load_image_with_keycache(key);
                }
                // It is important to fetch new image keys as we might have missed previous returns.
                if !self.key_cache.images_pending_keys.is_empty() {
                    self.paint_api
                        .generate_image_key_async(self.webview_id, self.pipeline_id);
                    self.key_cache.cache = KeyCacheState::PendingBatch
                }
            },
            KeyCacheState::PendingBatch | KeyCacheState::Ready(_) => {
                unreachable!("A batch was received while we didn't request one")
            },
            PipelineClosed => {},
        }
    }

    /// Complete the loading the of the rasterized svg image. This needs the `RasterImage` to
    /// already have a `WebRenderImageKey`.
    fn complete_load_svg(
        &mut self,
        rasterized_image: RasterImage,
        pending_image_id: PendingImageId,
        requested_size: DeviceIntSize,
    ) {
        let listeners = {
            self.rasterized_vector_images
                .get_mut(&(pending_image_id, requested_size))
                .map(|task| {
                    task.result = Some(rasterized_image);
                    std::mem::take(&mut task.listeners)
                })
                .unwrap_or_default()
        };

        for (pipeline_id, callback) in listeners {
            callback(ImageCacheResponseMessage::VectorImageRasterizationComplete(
                RasterizationCompleteResponse {
                    pipeline_id,
                    image_id: pending_image_id,
                    requested_size,
                },
            ));
        }
    }

    /// The rest of complete load. This requires that images have a valid `WebRenderImageKey`.
    fn complete_load(&mut self, key: LoadKey, load_result: LoadResult) {
        debug!("Completed decoding for {:?}", load_result);
        let pending_load = match self.pending_loads.remove(&key) {
            Some(load) => load,
            None => return,
        };
        let url = pending_load.final_url;
        let image_response = match load_result {
            LoadResult::LoadedRasterImage(mut raster_image) => {
                assert!(raster_image.id.is_some());
                raster_image.load_time = pending_load.response_end;
                ImageResponse::Loaded(Image::Raster(Arc::new(raster_image)), url.unwrap())
            },
            LoadResult::LoadedVectorImage(vector_image) => {
                self.vector_images.insert(key, vector_image.clone());
                let natural_dimensions = vector_image.svg_tree.size().to_int_size();
                let metadata = ImageMetadata {
                    width: vector_image
                        .spatial_fragment
                        .map_or(natural_dimensions.width(), |clip| clip.width.ceil() as u32),
                    height: vector_image
                        .spatial_fragment
                        .map_or(natural_dimensions.height(), |clip| {
                            clip.height.ceil() as u32
                        }),
                };

                let vector_image = VectorImage {
                    id: key,
                    svg_id: None,
                    metadata,
                    natural_dimensions: vector_image.natural_dimensions,
                    cors_status: vector_image.cors_status,
                    load_time: pending_load.response_end,
                };
                ImageResponse::Loaded(Image::Vector(vector_image), url.unwrap())
            },
            LoadResult::FailedToLoadOrDecode => ImageResponse::FailedToLoadOrDecode,
        };

        let completed_load = CompletedLoad::new(image_response.clone(), key);
        self.completed_loads.insert(
            (
                pending_load.url,
                pending_load.load_origin,
                pending_load.cors_setting,
            ),
            completed_load,
        );

        for listener in pending_load.listeners {
            listener.respond(image_response.clone());
        }
    }

    fn remove_loaded_image(
        &mut self,
        url: &ServoUrl,
        origin: &ImmutableOrigin,
        cors_setting: &Option<CorsSettings>,
    ) {
        if let Some(loaded_image) =
            self.completed_loads
                .remove(&(url.clone(), origin.clone(), *cors_setting)) &&
            let ImageResponse::Loaded(Image::Raster(image), _) = loaded_image.image_response &&
            let Some(id) = image.id
        {
            self.paint_api.update_images(
                self.webview_id.into(),
                vec![ImageUpdate::DeleteImage(id)].into(),
            );
        }
    }

    fn remove_rasterized_vector_image(
        &mut self,
        image_id: &PendingImageId,
        device_size: &DeviceIntSize,
    ) -> Vec<(PipelineId, ImageCacheResponseCallback)> {
        if let Some(entry) = self
            .rasterized_vector_images
            .remove(&(*image_id, *device_size))
        {
            let RasterizationTask { listeners, result } = entry;
            if let Some(result) = result {
                if let Some(image_id) = result.id {
                    self.paint_api.update_images(
                        self.webview_id.into(),
                        vec![ImageUpdate::DeleteImage(image_id)].into(),
                    );
                }
            } else {
                // If there is no corresponding rasterized_vector_image result,
                // then the vector image is either being rasterized or is in
                // self.store.key_cache.pending_image_keys. Either way, we need to notify the
                // KeyCache that it was evicted.
                self.evict_image_from_keycache(image_id, device_size);
            }
            listeners
        } else {
            // If there is no corresponding rasterized_vector_image result,
            // then the vector image is either being rasterized or is in
            // self.store.key_cache.pending_image_keys. Either way, we need to notify the
            // KeyCache that it was evicted.
            self.evict_image_from_keycache(image_id, device_size);
            Vec::new()
        }
    }

    /// Return a completed image if it exists, or None if there is no complete load
    /// or the complete load is not fully decoded or is unavailable.
    fn get_completed_image_if_available(
        &self,
        url: ServoUrl,
        origin: ImmutableOrigin,
        cors_setting: Option<CorsSettings>,
    ) -> Option<Result<(Image, ServoUrl), ()>> {
        self.completed_loads
            .get(&(url, origin, cors_setting))
            .map(|completed_load| match &completed_load.image_response {
                ImageResponse::Loaded(image, url) => Ok((image.clone(), url.clone())),
                ImageResponse::FailedToLoadOrDecode | ImageResponse::MetadataLoaded(_) => Err(()),
            })
    }

    /// Handle a message from one of the decoder worker threads or from a sync
    /// decoding operation.
    fn handle_decoder(&mut self, msg: DecoderMsg) {
        let image = match msg.image {
            None => LoadResult::FailedToLoadOrDecode,
            Some(DecodedImage::Raster(raster_image)) => {
                self.load_image_with_keycache(PendingKey::RasterImage((msg.key, raster_image)));
                return;
            },
            Some(DecodedImage::Vector(vector_image_data)) => {
                LoadResult::LoadedVectorImage(vector_image_data)
            },
        };
        self.complete_load(msg.key, image);
    }
}

pub struct ImageCacheFactoryImpl {
    /// The data to use for the broken image icon used when images cannot load.
    broken_image_icon_data: Arc<Vec<u8>>,
    /// Thread pool for image decoding
    thread_pool: Arc<ThreadPool>,
}

impl ImageCacheFactoryImpl {
    pub fn new(broken_image_icon_data: Vec<u8>) -> Self {
        debug!("Creating new ImageCacheFactoryImpl");

        Self {
            broken_image_icon_data: Arc::new(broken_image_icon_data),
            thread_pool: ThreadPool::global(),
        }
    }
}

impl ImageCacheFactory for ImageCacheFactoryImpl {
    fn create(
        &self,
        webview_id: WebViewId,
        pipeline_id: PipelineId,
        paint_api: &CrossProcessPaintApi,
        font_resolver: Arc<dyn FontResolver>,
    ) -> Arc<dyn ImageCache> {
        let font_resolver2 = font_resolver.clone();
        let font_resolver3 = font_resolver.clone();
        let svg_font_resolver = svg_parser::FontResolver {
            select_font: Box::new(move |font, database| font_resolver2.resolve(font, database)),
            select_fallback: Box::new(move |char, ids, database| {
                font_resolver3.resolve_fallback(char, ids, database)
            }),
        };

        let opt = svg_parser::Options {
            languages: vec![net_traits::get_current_locale().0.clone()],
            image_href_resolver: svg_parser::ImageHrefResolver::data_only(),
            font_resolver: svg_font_resolver,
            fontdb: Arc::new(fontdb::Database::new()),
            ..svg_parser::Options::default()
        };

        Arc::new(ImageCacheImpl {
            store: Arc::new(Mutex::new(ImageCacheStore {
                pending_loads: AllPendingLoads::new(),
                completed_loads: HashMap::new(),
                vector_images: FxHashMap::default(),
                rasterized_vector_images: FxHashMap::default(),
                broken_image_icon_image: OnceCell::new(),
                paint_api: paint_api.clone(),
                alpha_mask_keys: Default::default(),
                generated_image_keys: Default::default(),
                pipeline_id,
                webview_id,
                key_cache: KeyCache::new(),
                svg_rasterization_task_store: SvgRasterizationTaskStore::default(),
            })),
            svg_id_image_id_map: Arc::new(Mutex::new(FxHashMap::default())),
            native_svg_trees: Default::default(),
            broken_image_icon_data: self.broken_image_icon_data.clone(),
            thread_pool: self.thread_pool.clone(),
            svg_parser_options: Arc::new(SvgParserOptions(opt)),
            svg_font_resolver: font_resolver.clone(),
        })
    }
}

struct SvgParserOptions(svg_parser::Options<'static>);

impl MallocSizeOfTrait for SvgParserOptions {
    fn size_of(&self, ops: &mut MallocSizeOfOps) -> usize {
        let options = &self.0;
        options.font_family.size_of(ops) +
            options.languages.size_of(ops) +
            options.style_sheet.size_of(ops) +
            options.fontdb.conditional_size_of(ops) +
            options.resources_dir.size_of(ops)
    }
}

pub struct ImageCacheImpl {
    /// Per-[`ImageCache`] data.
    store: Arc<Mutex<ImageCacheStore>>,
    /// Maps an SVGElement uuid to a pending image id in the store
    svg_id_image_id_map: Arc<Mutex<FxHashMap<Uuid, PendingImageId>>>,
    /// Armature: for each outer `<svg>` element drawn by the native SVG pipeline, the tree
    /// last rasterized and the ids of its rasters.
    native_svg_trees: Mutex<FxHashMap<Uuid, NativeSvgTree>>,
    /// The data to use for the broken image icon used when images cannot load.
    broken_image_icon_data: Arc<Vec<u8>>,
    /// Thread pool for image decoding. This is shared with other [`ImageCache`]s in the
    /// same process.
    thread_pool: Arc<ThreadPool>,
    /// SVG parsing options and the font database.
    svg_parser_options: Arc<SvgParserOptions>,
    /// A font resolve used for resolving fonts when rasterizing SVGs.
    ///
    /// This is only used inside `svg_parser::Options` but is here so we can measure it.
    svg_font_resolver: Arc<dyn FontResolver>,
}

impl ImageCache for ImageCacheImpl {
    fn memory_reports(&self, prefix: &str, ops: &mut MallocSizeOfOps) -> Vec<Report> {
        let store_size = self.store.lock().size_of(ops);
        let fontdb_size = self.svg_parser_options.conditional_size_of(ops);
        let broken_image_size = self.broken_image_icon_data.conditional_size_of(ops);
        let svg_id_map = self.svg_id_image_id_map.conditional_size_of(ops);
        let svg_font_resolver = self.svg_font_resolver.size_of(ops);
        vec![
            Report {
                path: path![prefix, "image-cache", "cache"],
                kind: ReportKind::ExplicitSystemHeapSize,
                size: store_size,
            },
            Report {
                path: path![prefix, "image-cache", "svg_id_map"],
                kind: ReportKind::ExplicitSystemHeapSize,
                size: svg_id_map,
            },
            Report {
                path: path![prefix, "image-cache", "broken_image_icon"],
                kind: ReportKind::ExplicitSystemHeapSize,
                size: broken_image_size,
            },
            Report {
                path: path![prefix, "image-cache", "svg_font_resolver"],
                kind: ReportKind::ExplicitSystemHeapSize,
                size: svg_font_resolver,
            },
            Report {
                path: path![prefix, "image-cache", "svg_parser_options"],
                kind: ReportKind::ExplicitSystemHeapSize,
                size: fontdb_size,
            },
        ]
    }

    #[cfg(feature = "test-util")]
    fn number_of_rasterize_tasks(&self) -> usize {
        self.store.lock().number_of_rasterize_tasks()
    }

    fn generated_image_key(
        &self,
        content_hash: u64,
        size: DeviceIntSize,
        bgra_pixels: Vec<u8>,
    ) -> Option<WebRenderImageKey> {
        if let Some(key) = self.store.lock().generated_image_keys.get(&content_hash) {
            return Some(*key);
        }
        let key = self.get_image_key()?;
        let descriptor = ImageDescriptor {
            size,
            stride: None,
            format: ImageFormat::BGRA8,
            offset: 0,
            flags: ImageDescriptorFlags::empty(),
        };
        let mut store = self.store.lock();
        store.paint_api.add_image(
            key,
            descriptor,
            SerializableImageData::Raw(GenericSharedMemory::from_vec(bgra_pixels)),
            false,
        );
        store.generated_image_keys.insert(content_hash, key);
        Some(key)
    }

    fn alpha_mask_image_key(&self, image: &RasterImage) -> Option<WebRenderImageKey> {
        let source_key = image.id?;
        if let Some(key) = self.store.lock().alpha_mask_keys.get(&source_key) {
            return Some(*key);
        }
        let mask_key = self.get_image_key()?;
        let (descriptor, data) = image.alpha_mask_descriptor_and_data();
        let mut store = self.store.lock();
        store.paint_api.add_image(
            mask_key,
            descriptor,
            SerializableImageData::Raw(data),
            false,
        );
        store.alpha_mask_keys.insert(source_key, mask_key);
        Some(mask_key)
    }

    fn get_image_key(&self) -> Option<WebRenderImageKey> {
        let mut store = self.store.lock();
        if let KeyCacheState::Ready(ref mut cache) = store.key_cache.cache {
            if let Some(image_key) = cache.pop() {
                return Some(image_key);
            }

            store.fetch_more_image_keys();
        }

        store
            .paint_api
            .generate_image_key_blocking(store.webview_id)
    }

    fn get_image(
        &self,
        url: ServoUrl,
        origin: ImmutableOrigin,
        cors_setting: Option<CorsSettings>,
    ) -> Option<Image> {
        let store = self.store.lock();
        let result = store.get_completed_image_if_available(url, origin, cors_setting);
        match result {
            Some(Ok((img, _))) => Some(img),
            _ => None,
        }
    }

    fn get_cached_image_status(
        &self,
        url: ServoUrl,
        origin: &ImmutableOrigin,
        cors_setting: Option<CorsSettings>,
    ) -> ImageCacheResult {
        let mut store = self.store.lock();
        if let Some(result) =
            store.get_completed_image_if_available(url.clone(), origin.clone(), cors_setting)
        {
            match result {
                Ok((image, image_url)) => {
                    debug!("{} is available", url);
                    return ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable {
                        image,
                        url: image_url,
                    });
                },
                Err(()) => {
                    debug!("{} is not available", url);
                    return ImageCacheResult::FailedToLoadOrDecode;
                },
            }
        }

        let result = store
            .pending_loads
            .get_cached(url.clone(), origin, cors_setting);
        match result {
            CacheResult::Hit(key, pl) => match (&pl.result, &pl.metadata) {
                (&Some(Ok(_)), _) => ImageCacheResult::Pending(key),
                (&None, Some(meta)) => {
                    debug!("Metadata available for {} ({:?})", url, key);
                    ImageCacheResult::Available(ImageOrMetadataAvailable::MetadataAvailable(
                        *meta, key,
                    ))
                },
                (&Some(Err(_)), _) | (&None, &None) => {
                    debug!("{} ({:?}) is still pending", url, key);
                    ImageCacheResult::Pending(key)
                },
            },
            CacheResult::Miss(Some((key, _pl))) => {
                debug!("Should be requesting {} ({:?})", url, key);
                ImageCacheResult::ReadyForRequest(key)
            },
            CacheResult::Miss(None) => {
                debug!("Couldn't find an entry for {}", url);
                ImageCacheResult::FailedToLoadOrDecode
            },
        }
    }

    fn add_rasterization_complete_listener(
        &self,
        pipeline_id: PipelineId,
        image_id: PendingImageId,
        requested_size: DeviceIntSize,
        callback: ImageCacheResponseCallback,
    ) {
        {
            let mut store = self.store.lock();
            let key = (image_id, requested_size);
            if let Some(task) = store.rasterized_vector_images.get_mut(&key) &&
                task.result.is_none()
            {
                task.listeners.push((pipeline_id, callback));
                return;
            }
        }

        // A new SVG tree or a DOM mutation can evict the task before script registers its listener.
        callback(ImageCacheResponseMessage::VectorImageRasterizationComplete(
            RasterizationCompleteResponse {
                pipeline_id,
                image_id,
                requested_size,
            },
        ));
    }

    fn rasterize_vector_image_for_canvas(
        &self,
        image_id: PendingImageId,
        requested_size: DeviceIntSize,
    ) -> Option<RasterImage> {
        let vector_image = {
            let store = self.store.lock();
            if let Some(image) = store
                .rasterized_vector_images
                .get(&(image_id, requested_size))
                .and_then(|task| task.result.as_ref())
            {
                return Some(image.clone());
            }
            store.vector_images.get(&image_id)?.clone()
        };

        let natural_size = vector_image.svg_tree.size().to_int_size();
        let width = u32::try_from(requested_size.width)
            .unwrap_or(0)
            .min(MAX_SVG_PIXMAP_DIMENSION);
        let height = u32::try_from(requested_size.height)
            .unwrap_or(0)
            .min(MAX_SVG_PIXMAP_DIMENSION);
        let size = tiny_skia::IntSize::from_wh(width, height).unwrap_or_else(|| {
            let natural_width = natural_size.width().min(MAX_SVG_PIXMAP_DIMENSION);
            let natural_height = natural_size.height().min(MAX_SVG_PIXMAP_DIMENSION);
            tiny_skia::IntSize::from_wh(natural_width, natural_height).unwrap()
        });
        let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())?;

        // Canvas draws an already loaded image synchronously. Isolate rasterization
        // panics, just as the asynchronous layout rasterization path does.
        let previous = SUPPRESS_ABORT_IN_PANIC_HOOK.replace(true);
        let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let viewport_tree = vector_image.viewport_dependent.as_ref().and_then(|svg| {
                svg.tree_for_viewport(
                    requested_size.width as f32,
                    requested_size.height as f32,
                    &self.svg_parser_options.0,
                )
            });
            let svg_tree = viewport_tree.as_ref().unwrap_or(&vector_image.svg_tree);
            let natural_size = svg_tree.size().to_int_size();
            let transform = tiny_skia::Transform::from_scale(
                size.width() as f32 / natural_size.width() as f32,
                size.height() as f32 / natural_size.height() as f32,
            );
            svg_tree.render(transform, &mut pixmap.as_mut());
        }));
        SUPPRESS_ABORT_IN_PANIC_HOOK.set(previous);
        if result.is_err() {
            warn!("SVG rasterization panicked while drawing image {image_id:?} into canvas");
            return None;
        }

        let bytes = pixmap.take();
        let frame = ImageFrame {
            delay: None,
            byte_range: 0..bytes.len(),
            width: size.width(),
            height: size.height(),
        };
        Some(RasterImage {
            metadata: ImageMetadata {
                width: size.width(),
                height: size.height(),
            },
            format: PixelFormat::RGBA8,
            frames: vec![frame],
            bytes: Arc::new(bytes),
            id: None,
            cors_status: vector_image.cors_status,
            load_time: None,
            is_opaque: false,
            loop_count: None,
        })
    }

    fn rasterize_vector_image(
        &self,
        image_id: PendingImageId,
        requested_size: DeviceIntSize,
        device_pixel_ratio: f32,
        svg_id: Option<Uuid>,
    ) -> Option<RasterImage> {
        let mut store = self.store.lock();
        let Some(vector_image) = store.vector_images.get(&image_id).cloned() else {
            warn!("Unknown image id {image_id:?} requested for rasterization");
            return None;
        };

        // This early return relies on the fact that the result of image rasterization cannot
        // ever be `None`. If that were the case we would need to check whether the entry
        // in the `HashMap` was `Occupied` or not.
        let entry = store
            .rasterized_vector_images
            .entry((image_id, requested_size))
            .or_default();
        if let Some(result) = entry.result.as_ref() {
            return Some(result.clone());
        }

        if let Some(svg_id) = svg_id &&
            let Some(old_mapped_image_id) =
                self.svg_id_image_id_map.lock().insert(svg_id, image_id) &&
            old_mapped_image_id != image_id
        {
            store.vector_images.remove(&old_mapped_image_id);
            store
                .rasterized_vector_images
                .remove(&(old_mapped_image_id, requested_size));
            store
                .svg_rasterization_task_store
                .remove_all_for_id(old_mapped_image_id);
        }

        if store
            .svg_rasterization_task_store
            .is_or_set_being_rasterized(image_id, requested_size)
        {
            return None;
        }

        let natural_size = vector_image.svg_tree.size().to_int_size();
        let tinyskia_requested_size = {
            let width = requested_size
                .width
                .try_into()
                .unwrap_or(0)
                .min(MAX_SVG_PIXMAP_DIMENSION);
            let height = requested_size
                .height
                .try_into()
                .unwrap_or(0)
                .min(MAX_SVG_PIXMAP_DIMENSION);
            tiny_skia::IntSize::from_wh(width, height).unwrap_or(natural_size)
        };

        // Requirements from tiny_skia::Pixmap::new
        if tinyskia_requested_size.width() == 0 ||
            tinyskia_requested_size.width() > (i32::MAX / 4).try_into().unwrap() ||
            tinyskia_requested_size.height() == 0
        {
            debug!(
                "Asked for requested size {:?} which has zero size. Not returning image",
                requested_size
            );
            return None;
        }

        let store = self.store.clone();
        let svg_parser_options = self.svg_parser_options.clone();
        self.thread_pool.spawn(move || {
            let mut pixmap = tiny_skia::Pixmap::new(
                tinyskia_requested_size.width(),
                tinyskia_requested_size.height(),
            )
            .unwrap();

            // Some SVG documents can cause rasterization to fail assertions and panic.
            // Catch panics here to avoid crashing the engine. In case of a panic, the completion listeners
            // added for this request will never get called.
            //
            // We also need to set `SUPPRESS_ABORT_IN_PANIC_HOOK` for the duration of the call
            // because servoshell registers a custom hook that intercepts the panic and crashes
            // the process when run in hard_fail mode.
            //
            // `AssertUnwindSafe` should be safe here since we will remove the `vector_image`
            // from `store.vector_images` and won't use it again. This assumes rasterization
            // doesn't use internal global state that could become invalid after the panic.
            if let Some(color) = vector_image.background {
                pixmap.fill(tiny_skia::Color::from_rgba8(
                    color.red,
                    color.green,
                    color.blue,
                    color.alpha,
                ));
            }
            SUPPRESS_ABORT_IN_PANIC_HOOK.set(true);
            let rasterization_result = std::panic::catch_unwind(AssertUnwindSafe(|| {
                let viewport_tree = vector_image.viewport_dependent.as_ref().and_then(|svg| {
                    svg.tree_for_viewport(
                        requested_size.width as f32 / device_pixel_ratio,
                        requested_size.height as f32 / device_pixel_ratio,
                        &svg_parser_options.0,
                    )
                });
                let svg_tree = viewport_tree.as_ref().unwrap_or(&vector_image.svg_tree);
                let natural_size = svg_tree.size().to_int_size();
                let (x, y, width, height) = vector_image.spatial_fragment.map_or_else(
                    || {
                        (
                            0.,
                            0.,
                            natural_size.width() as f32,
                            natural_size.height() as f32,
                        )
                    },
                    |clip| (clip.x, clip.y, clip.width, clip.height),
                );
                let scale_x = tinyskia_requested_size.width() as f32 / width;
                let scale_y = tinyskia_requested_size.height() as f32 / height;
                let transform = tiny_skia::Transform::from_row(
                    scale_x,
                    0.,
                    0.,
                    scale_y,
                    -x * scale_x,
                    -y * scale_y,
                );
                svg_tree.render(transform, &mut pixmap.as_mut());

                let bytes = pixmap.take();
                let frame = ImageFrame {
                    delay: None,
                    byte_range: 0..bytes.len(),
                    width: tinyskia_requested_size.width(),
                    height: tinyskia_requested_size.height(),
                };

                RasterImage {
                    metadata: ImageMetadata {
                        width: tinyskia_requested_size.width(),
                        height: tinyskia_requested_size.height(),
                    },
                    format: PixelFormat::RGBA8,
                    frames: vec![frame],
                    bytes: Arc::new(bytes),
                    id: None,
                    cors_status: vector_image.cors_status,
                    load_time: None,
                    is_opaque: false,
                    loop_count: None,
                }
            }));
            SUPPRESS_ABORT_IN_PANIC_HOOK.set(false);

            match rasterization_result {
                Ok(rasterized_image) => {
                    let mut store = store.lock();
                    store.load_image_with_keycache(PendingKey::Svg((
                        image_id,
                        rasterized_image,
                        requested_size,
                    )));
                },
                Err(_) => {
                    warn!("Rasterizing SVG image {image_id:?} at {requested_size:?} panicked");
                    let mut store = store.lock();
                    // Clean up data for this rasterization request.
                    store
                        .svg_rasterization_task_store
                        .remove_being_rasterized(image_id, requested_size);
                    store
                        .rasterized_vector_images
                        .remove(&(image_id, requested_size));

                    // Remove the `image_id` from `vector_images` so the check at the top of this
                    // method will fail for subsequent calls and won't trigger rasterization
                    // again. Note, however, this means subsequent rasterization requests for
                    // a different `requested_size` will also fail, but the panics so far
                    // seem indepenent of the size, so this should be good enough.
                    store.vector_images.remove(&image_id);
                },
            }
        });
        None
    }

    fn rasterize_svg_tree(
        &self,
        svg_id: Uuid,
        tree: Arc<SvgTree>,
        requested_size: DeviceIntSize,
        viewport: ViewportSize,
    ) -> (PendingImageId, Option<RasterImage>, bool) {
        let mut store = self.store.lock();

        // A changed tree or viewport gets a new id. The newest finished raster stays, to paint
        // until the new one is ready, so an animating SVG never goes blank.
        let (image_id, previous, mut dropped_ids) = {
            let mut trees = self.native_svg_trees.lock();
            match trees.get_mut(&svg_id) {
                Some(entry) if Arc::ptr_eq(&entry.tree, &tree) && entry.viewport == viewport => {
                    (entry.image_id, entry.previous, Vec::new())
                },
                Some(entry) => {
                    let image_id = store.pending_loads.keygen.next();
                    let (kept, dropped) = if store.has_vector_raster(entry.image_id) {
                        (Some(entry.image_id), entry.previous)
                    } else {
                        (entry.previous, Some(entry.image_id))
                    };
                    entry.tree = tree.clone();
                    entry.viewport = viewport;
                    entry.image_id = image_id;
                    entry.previous = kept;
                    (image_id, kept, dropped.into_iter().collect())
                },
                None => {
                    let image_id = store.pending_loads.keygen.next();
                    trees.insert(
                        svg_id,
                        NativeSvgTree {
                            tree: tree.clone(),
                            viewport,
                            image_id,
                            previous: None,
                        },
                    );
                    (image_id, None, Vec::new())
                },
            }
        };

        let result = 'result: {
            let entry = store
                .rasterized_vector_images
                .entry((image_id, requested_size))
                .or_default();
            if let Some(result) = entry.result.as_ref() {
                break 'result Some(result.clone());
            }
            // Apply the per-axis texture limit used for SVG images before enforcing the
            // total raster budget. A wide image should keep its vertical detail.
            let clamp = |length: i32| {
                u32::try_from(length)
                    .unwrap_or(0)
                    .min(MAX_SVG_PIXMAP_DIMENSION)
            };
            let (width, height) = (clamp(requested_size.width), clamp(requested_size.height));
            if width == 0 || height == 0 {
                break 'result None;
            }
            if store
                .svg_rasterization_task_store
                .is_or_set_being_rasterized(image_id, requested_size)
            {
                break 'result None;
            }

            // Small rasters are cheap enough to draw here, so each animation frame shows at once.
            if u64::from(width) * u64::from(height) <= MAX_SYNC_SVG_RASTER_PIXELS {
                let raster = render_native_svg_tree(&tree, viewport, width, height, image_id);
                store.load_image_with_keycache(PendingKey::Svg((image_id, raster, requested_size)));
                break 'result store
                    .rasterized_vector_images
                    .get(&(image_id, requested_size))
                    .and_then(|entry| entry.result.clone());
            }

            let store_for_task = self.store.clone();
            let tree = tree.clone();
            self.thread_pool.spawn(move || {
                let raster = render_native_svg_tree(&tree, viewport, width, height, image_id);
                store_for_task
                    .lock()
                    .load_image_with_keycache(PendingKey::Svg((image_id, raster, requested_size)));
            });
            None
        };

        // Once the new raster is ready, the one kept for the meantime can go.
        if result.is_some() &&
            let Some(previous) = previous
        {
            dropped_ids.push(previous);
            if let Some(entry) = self.native_svg_trees.lock().get_mut(&svg_id) {
                entry.previous = None;
            }
        }
        let is_current = result.is_some();
        let result = result.or_else(|| {
            // Until then, paint the newest finished raster, preferring one of the same size.
            [image_id]
                .into_iter()
                .chain(previous)
                .flat_map(|id| {
                    store
                        .rasterized_vector_images
                        .iter()
                        .filter(move |((raster_id, _), _)| *raster_id == id)
                })
                .filter_map(|((_, size), entry)| {
                    Some((*size == requested_size, entry.result.clone()?))
                })
                .max_by_key(|(same_size, _)| *same_size)
                .map(|(_, raster)| raster)
        });

        let mut evicted_listeners = Vec::new();
        for dropped_id in dropped_ids {
            let sizes = store
                .rasterized_vector_images
                .keys()
                .filter(|(id, _)| *id == dropped_id)
                .map(|(_, size)| *size)
                .collect::<Vec<_>>();
            for size in sizes {
                evicted_listeners.extend(
                    store
                        .remove_rasterized_vector_image(&dropped_id, &size)
                        .into_iter()
                        .map(|(pipeline_id, callback)| (pipeline_id, callback, dropped_id, size)),
                );
            }
            store
                .svg_rasterization_task_store
                .remove_all_for_id(dropped_id);
        }
        drop(store);

        // Rasters of dropped trees will never finish. Wake script's bookkeeping for them.
        for (pipeline_id, callback, image_id, requested_size) in evicted_listeners {
            callback(ImageCacheResponseMessage::VectorImageRasterizationComplete(
                RasterizationCompleteResponse {
                    pipeline_id,
                    image_id,
                    requested_size,
                },
            ));
        }
        (image_id, result, is_current)
    }

    /// Add a new listener for the given pending image id. If the image is already present,
    /// the responder will still receive the expected response.
    fn add_listener(&self, listener: ImageLoadListener) {
        let mut store = self.store.lock();
        self.add_listener_with_store(&mut store, listener);
    }

    fn evict_completed_image(
        &self,
        url: &ServoUrl,
        origin: &ImmutableOrigin,
        cors_setting: &Option<CorsSettings>,
    ) {
        let mut store = self.store.lock();
        store.remove_loaded_image(url, origin, cors_setting);
    }

    fn evict_rasterized_image(&self, svg_id: &Uuid) {
        let (pending_listeners, rasterization_listeners) = {
            let mut store = self.store.lock();
            let mapped_image_id = self.svg_id_image_id_map.lock().remove(svg_id);
            let native_image_ids =
                self.native_svg_trees
                    .lock()
                    .remove(svg_id)
                    .map_or_else(Vec::new, |entry| {
                        std::iter::once(entry.image_id)
                            .chain(entry.previous)
                            .collect()
                    });
            if mapped_image_id.is_none() && native_image_ids.is_empty() {
                return;
            }
            let pending_listeners = mapped_image_id
                .and_then(|id| store.pending_loads.remove(&id))
                .map_or_else(Vec::new, |load| load.listeners);
            if let Some(id) = mapped_image_id {
                store.vector_images.remove(&id);
            }
            let images_to_remove = store
                .rasterized_vector_images
                .keys()
                .filter(|(id, _size)| Some(*id) == mapped_image_id || native_image_ids.contains(id))
                .cloned()
                .collect::<Vec<_>>();
            let mut rasterization_listeners = Vec::new();
            for (id, requested_size) in images_to_remove {
                rasterization_listeners.extend(
                    store
                        .remove_rasterized_vector_image(&id, &requested_size)
                        .into_iter()
                        .map(|(pipeline_id, callback)| (pipeline_id, callback, id, requested_size)),
                );
            }
            (pending_listeners, rasterization_listeners)
        };
        // Evicted requests will not finish normally. Wake script's pending-image
        // bookkeeping so it can lay out the replacement SVG and take screenshots.
        for listener in pending_listeners {
            listener.respond(ImageResponse::FailedToLoadOrDecode);
        }
        for (pipeline_id, callback, image_id, requested_size) in rasterization_listeners {
            callback(ImageCacheResponseMessage::VectorImageRasterizationComplete(
                RasterizationCompleteResponse {
                    pipeline_id,
                    image_id,
                    requested_size,
                },
            ));
        }
    }

    /// Inform the image cache about a response for a pending request.
    fn notify_pending_response(&self, id: PendingImageId, action: FetchResponseMsg) {
        match (action, id) {
            (FetchResponseMsg::ProcessRequestBody(..), _) |
            (FetchResponseMsg::ProcessCspViolations(..), _) => (),
            (FetchResponseMsg::ProcessResponse(_, response), _) => {
                debug!("Received {:?} for {:?}", response.as_ref().map(|_| ()), id);
                let mut store = self.store.lock();
                if let Some(pending_load) = store.pending_loads.get_by_key_mut(&id) {
                    let (cors_status, metadata): (_, Option<Metadata>) = match response {
                        Ok(fetch_metadata) => {
                            (fetch_metadata.cors_status(), Some(fetch_metadata.into()))
                        },
                        Err(_) => (CorsStatus::Unsafe, None),
                    };
                    let (final_url, content_type) = metadata.map_or((None, None), |metadata| {
                        (
                            Some(metadata.final_url),
                            metadata
                                .content_type
                                .map(|content_type| content_type.into_inner().into()),
                        )
                    });
                    pending_load.final_url = final_url;
                    pending_load.content_type = content_type;
                    pending_load.cors_status = cors_status;
                } else {
                    debug!("Pending load for id {:?} already evicted from cache", id);
                }
            },
            (FetchResponseMsg::ProcessResponseChunk(_, data), _) => {
                debug!("Got some data for {:?}", id);
                let mut store = self.store.lock();
                if let Some(pending_load) = store.pending_loads.get_by_key_mut(&id) {
                    pending_load.bytes.extend_from_slice(&data);

                    // jmr0 TODO: possibly move to another task?
                    if pending_load.metadata.is_none() {
                        let mut reader = std::io::Cursor::new(pending_load.bytes.as_slice());
                        if let Ok(info) = imsz_from_reader(&mut reader) {
                            let img_metadata = ImageMetadata {
                                width: info.width as u32,
                                height: info.height as u32,
                            };
                            for listener in &pending_load.listeners {
                                listener.respond(ImageResponse::MetadataLoaded(img_metadata));
                            }
                            pending_load.metadata = Some(img_metadata);
                        }
                    }
                } else {
                    debug!("Pending load for id {:?} already evicted from cache", id);
                }
            },
            (FetchResponseMsg::ProcessResponseEOF(_, result, timing), key) => {
                debug!("Received EOF for {:?}", key);
                match result {
                    Ok(_) => {
                        let (bytes, cors_status, content_type, url_fragment) = {
                            let mut store = self.store.lock();
                            if let Some(pending_load) = store.pending_loads.get_by_key_mut(&id) {
                                pending_load.result = Some(Ok(()));
                                pending_load.response_end = Some(
                                    timing.response_end.unwrap_or_else(CrossProcessInstant::now),
                                );
                                debug!("Async decoding {} ({:?})", pending_load.url, key);
                                (
                                    pending_load.bytes.mark_complete(),
                                    pending_load.cors_status,
                                    pending_load.content_type.clone(),
                                    pending_load.url.fragment().map(str::to_owned),
                                )
                            } else {
                                debug!("Pending load for id {:?} already evicted from cache", id);
                                return;
                            }
                        };

                        let local_store = self.store.clone();
                        let svg_parser_options = self.svg_parser_options.clone();
                        self.thread_pool.spawn(move || {
                            let msg = decode_bytes_sync(
                                key,
                                &bytes,
                                cors_status,
                                content_type,
                                url_fragment.as_deref(),
                                &svg_parser_options.0,
                            );
                            local_store.lock().handle_decoder(msg);
                        });
                    },
                    Err(error) => {
                        debug!("Processing error for {key:?}: {error:?}");
                        let mut store = self.store.lock();
                        store.complete_load(id, LoadResult::FailedToLoadOrDecode)
                    },
                }
            },
            (FetchResponseMsg::ProcessContentLength(_response_id, size), _key) => {
                let mut store = self.store.lock();
                if let Some(pending_load) = store.pending_loads.get_by_key_mut(&id) {
                    pending_load.bytes.set_capacity(size);
                }
            },
        }
    }

    /// This method does not block
    fn dispatch_fill_key_cache_with_batch_of_keys(&self, image_keys: Vec<WebRenderImageKey>) {
        // This is safe to do because of the following reason.
        // The only way this can be in a unwelcome state is the following chain of events
        // dispatch_fill_key -> get_image_key -> fetch_image_keys -> insert_keys_and_load_images.
        // However, we ignore all calls for this when the state is set to processing. Returning
        // the state to anything else enforces that we have the exclusive write access to the KeyCache.
        self.store.lock().key_cache.cache = KeyCacheState::Processing;

        let store = self.store.clone();
        self.thread_pool.spawn(move || {
            store.lock().insert_keys_and_load_images(image_keys);
        });
    }

    fn clear(&self) {
        self.store.lock().clear();
        *self.svg_id_image_id_map.lock() = Default::default();
        self.native_svg_trees.lock().clear();
    }

    fn get_broken_image_icon(&self) -> Option<Arc<RasterImage>> {
        let store = self.store.lock();
        store
            .broken_image_icon_image
            .get_or_init(|| {
                let mut image = load_from_memory(&self.broken_image_icon_data, CorsStatus::Unsafe)
                    .or_else(|| load_from_memory(FALLBACK_RIPPY, CorsStatus::Unsafe))?;
                let image_key = store
                    .paint_api
                    .generate_image_key_blocking(store.webview_id)
                    .expect("Could not generate image key for broken image icon");
                set_webrender_image_key(&store.paint_api, &mut image, image_key);
                Some(Arc::new(image))
            })
            .clone()
    }
}

impl ImageCacheStore {
    /// Clear the image cache.
    // Webrender currently does not care about keys that are loaded but do not have an image attached to it.
    fn clear(&mut self) {
        let deletions: smallvec::SmallVec<_> = self
            .completed_loads
            .values()
            .filter_map(|load| match &load.image_response {
                ImageResponse::Loaded(Image::Raster(image), _) => {
                    image.id.map(ImageUpdate::DeleteImage)
                },
                _ => None,
            })
            .chain(
                self.rasterized_vector_images
                    .values()
                    .filter_map(|task| task.result.as_ref()?.id.map(ImageUpdate::DeleteImage)),
            )
            .chain(
                self.broken_image_icon_image
                    .get()
                    .and_then(|icon| icon.as_ref())
                    .and_then(|icon| icon.id)
                    .map(ImageUpdate::DeleteImage),
            )
            .collect();
        if !deletions.is_empty() {
            self.paint_api
                .update_images(self.webview_id.into(), deletions);
        }
        // Clear these fields, since `clear()` will be called multiple times,
        // explicitly on pipeline close, and again on Drop (as a safeguard,
        // since we could forget to explicitly clear).
        self.completed_loads = Default::default();
        self.vector_images = Default::default();
        self.rasterized_vector_images = Default::default();
        self.svg_rasterization_task_store = Default::default();
        self.pending_loads = Default::default();
        self.key_cache = Default::default();

        let _ = self.broken_image_icon_image.take();
    }
}

impl Drop for ImageCacheStore {
    fn drop(&mut self) {
        self.clear();
    }
}

impl ImageCacheImpl {
    /// Require self.store.lock() before calling.
    fn add_listener_with_store(&self, store: &mut ImageCacheStore, listener: ImageLoadListener) {
        let id = listener.id;
        if let Some(load) = store.pending_loads.get_by_key_mut(&id) {
            if let Some(ref metadata) = load.metadata {
                listener.respond(ImageResponse::MetadataLoaded(*metadata));
            }
            load.add_listener(listener);
            return;
        }
        if let Some(load) = store.completed_loads.values().find(|l| l.id == id) {
            listener.respond(load.image_response.clone());
            return;
        }
        warn!("Couldn't find cached entry for listener {:?}", id);
    }
}
