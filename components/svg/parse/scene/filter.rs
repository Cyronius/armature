/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{SceneBuilder, import_children};
use crate::document::filter::{FilterImage, FilterPass, Primitive};
use crate::parse::filter::Filter;

pub(super) fn import(filter: &Filter, resources: &mut SceneBuilder) -> FilterPass {
    FilterPass {
        rect: filter.rect,
        primitives: filter
            .primitives
            .iter()
            .map(|primitive| Primitive {
                rect: primitive.rect,
                color_interpolation: primitive.color_interpolation,
                result: primitive.result.clone(),
                kind: primitive.kind.map_image(|image| FilterImage {
                    children: import_children(&image.root, resources),
                }),
            })
            .collect(),
    }
}
