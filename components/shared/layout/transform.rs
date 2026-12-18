/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use euclid::default::{Rect, Transform3D};
use style::properties::ComputedValues;
use style::values::computed::Length;
use style::values::generics::transform::{
    GenericRotate, GenericScale, GenericTranslate, get_normalized_vector_and_angle,
};

/// Compose the individual CSS transforms and transform list in CSS order.
/// Callers apply the transform origin in their own coordinate space.
///
/// <https://drafts.csswg.org/css-transforms-2/#ctm>
pub fn computed_transform_matrix(
    style: &ComputedValues,
    reference_box: &Rect<Length>,
) -> Option<Transform3D<f64>> {
    let (mut matrix, _) = style
        .get_box()
        .transform
        .to_transform_3d_matrix_f64(Some(reference_box))
        .ok()?;
    if let GenericScale::Scale(x, y, z) = style.get_scale() {
        matrix = matrix.then_scale(*x as f64, *y as f64, *z as f64);
    }
    let rotation = match style.get_rotate() {
        GenericRotate::Rotate(angle) => Some((0.0, 0.0, 1.0, *angle)),
        GenericRotate::Rotate3D(x, y, z, angle) => {
            Some(get_normalized_vector_and_angle(*x, *y, *z, *angle))
        },
        GenericRotate::None => None,
    };
    if let Some((x, y, z, angle)) = rotation {
        matrix = matrix.then_rotate(
            x as f64,
            y as f64,
            z as f64,
            euclid::Angle::radians(angle.radians() as f64),
        );
    }
    if let GenericTranslate::Translate(x, y, z) = style.get_translate() {
        matrix = matrix.then_translate(euclid::vec3(
            x.resolve(reference_box.size.width).px() as f64,
            y.resolve(reference_box.size.height).px() as f64,
            z.px() as f64,
        ));
    }
    Some(matrix)
}
