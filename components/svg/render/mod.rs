/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub(crate) mod path;
pub(crate) mod raster;

mod filter;

pub(super) fn intersect_rects(
    a: tiny_skia::IntRect,
    b: tiny_skia::IntRect,
) -> Option<tiny_skia::IntRect> {
    tiny_skia::IntRect::from_ltrb(
        a.left().max(b.left()),
        a.top().max(b.top()),
        a.right().min(b.right()),
        a.bottom().min(b.bottom()),
    )
}

fn pixel_bounds(rect: tiny_skia::NonZeroRect) -> Option<tiny_skia::IntRect> {
    tiny_skia::IntRect::from_xywh(
        rect.x().floor() as i32,
        rect.y().floor() as i32,
        rect.width().ceil().max(1.0) as u32,
        rect.height().ceil().max(1.0) as u32,
    )
}
