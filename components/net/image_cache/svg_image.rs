/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use malloc_size_of_derive::MallocSizeOf;
use servo_svg::document::SvgTree;
use servo_svg::tiny_skia::{FilterQuality, Pixmap, PixmapMut, PixmapPaint, Size, Transform};
use servo_svg::{ViewportSize, max_raster_pixels, parse as svg_parser, render_svg_tree};

/// An SVG image parsed in image mode. The existing parser resolves CSS, resources, and
/// viewport-dependent geometry. Images use the same rasterizer as inline SVG.
#[derive(MallocSizeOf)]
pub(super) struct SvgImage {
    #[ignore_malloc_size_of = "The size has no heap data"]
    size: Size,
    tree: SvgTree,
    max_pixels: u32,
}

impl SvgImage {
    pub(super) fn parse(
        document: &svg_parser::roxmltree::Document<'_>,
        options: &svg_parser::Options,
    ) -> Result<Self, svg_parser::Error> {
        let (size, tree) = svg_parser::parse_image_scene(document, options)?;
        Ok(Self::new(size, tree))
    }

    pub(super) fn empty() -> Self {
        let size = Size::from_wh(1.0, 1.0).unwrap();
        Self::new(size, svg_parser::empty_scene(size))
    }

    fn new(size: Size, tree: SvgTree) -> Self {
        Self {
            size,
            max_pixels: max_raster_pixels(&tree),
            tree,
        }
    }

    pub(super) fn size(&self) -> Size {
        self.size
    }

    pub(super) fn render(&self, transform: Transform, pixmap: &mut PixmapMut<'_>) {
        let size = self.size();
        let viewport = ViewportSize::new(size.width(), size.height());
        let (width, height) = (f64::from(pixmap.width()), f64::from(pixmap.height()));
        let pixels = width * height;
        if pixels <= f64::from(self.max_pixels) {
            render_svg_tree(&self.tree, viewport, transform, pixmap);
            return;
        }

        // The caller owns the output dimensions. Reduce the effect surfaces and then
        // composite the result into that output, preserving any existing background.
        let scale = (f64::from(self.max_pixels) / pixels).sqrt();
        let reduced_width = ((width * scale) as u32).clamp(1, self.max_pixels);
        let reduced_height = ((height * scale) as u32).clamp(1, self.max_pixels / reduced_width);
        let Some(mut reduced) = Pixmap::new(reduced_width, reduced_height) else {
            return;
        };
        let (sx, sy) = (
            reduced_width as f32 / width as f32,
            reduced_height as f32 / height as f32,
        );
        render_svg_tree(
            &self.tree,
            viewport,
            Transform::from_scale(sx, sy).pre_concat(transform),
            &mut reduced.as_mut(),
        );
        pixmap.draw_pixmap(
            0,
            0,
            reduced.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            Transform::from_scale(sx.recip(), sy.recip()),
            None,
        );
    }
}
