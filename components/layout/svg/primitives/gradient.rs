/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use layout_api::{LayoutElement, LayoutNode};
use script::layout_dom::ServoLayoutNode;
use servo_svg::document::{GradientDef, GradientKind, GradientSpread, GradientStop};
use servo_svg::transform::TransformOp;
use servo_svg::units::Length;
use style::values::specified::svg::ColorInterpolation;
use web_atoms::{LocalName, local_name, ns};

use crate::context::LayoutContext;
use crate::svg::primitives::attrs::{get_attr, parse_length};
use crate::svg::primitives::style::svg_color;

pub(crate) fn build_gradients<'dom>(
    root: ServoLayoutNode<'dom>,
    context: &LayoutContext<'_>,
) -> HashMap<String, Arc<GradientDef>> {
    let mut ids = HashMap::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if let Some(element) = node.as_element() &&
            let Some(id) = get_attr(&element, &local_name!("id")).filter(|id| !id.is_empty())
        {
            ids.entry(id.to_owned()).or_insert(node);
        }
        let end = pending.len();
        pending.extend(node.dom_children());
        pending[end..].reverse();
    }
    ids.iter()
        .filter_map(|(id, &node)| {
            Some((id.clone(), Arc::new(build_gradient(node, &ids, context)?)))
        })
        .collect()
}

/// Gradients can take their attributes and stops from another gradient in the same document.
/// <https://www.w3.org/TR/SVG2/pservers.html#PaintServerTemplates>
fn build_gradient<'dom>(
    root: ServoLayoutNode<'dom>,
    ids: &HashMap<String, ServoLayoutNode<'dom>>,
    context: &LayoutContext<'_>,
) -> Option<GradientDef> {
    let mut chain = Vec::new();
    let mut visited = HashSet::new();
    let mut node = root;
    loop {
        let element = node.as_element()?;
        if !element.is_svg_element() ||
            !matches!(
                *element.local_name(),
                local_name!("linearGradient") | local_name!("radialGradient")
            ) ||
            !visited.insert(node.opaque())
        {
            return None;
        }
        element.style_data()?;
        let style = node.style(&context.style_context);
        if style.get_inherited_svg().color_interpolation == ColorInterpolation::Linearrgb {
            return None;
        }
        let href = get_attr(&element, &local_name!("href"))
            .or_else(|| element.attribute_as_str(&ns!(xlink), &local_name!("href")));
        let next = match href {
            Some(href) => Some(*ids.get(href.trim_ascii().strip_prefix('#')?)?),
            None => None,
        };
        chain.push((node, element, style));
        let Some(next) = next else { break };
        node = next;
    }

    let root_tag = chain.first()?.1.local_name().clone();
    let attribute = |name: &LocalName| {
        chain
            .iter()
            .find_map(|(_, element, _)| get_attr(element, name))
    };
    let length = |name: &LocalName| {
        chain.iter().find_map(|(_, element, style)| {
            (*element.local_name() == root_tag)
                .then(|| parse_length(element, name, Some(style)))
                .flatten()
        })
    };
    let percent = |value| Length::with_percentage(0.0, value);
    let kind = if root_tag == local_name!("linearGradient") {
        GradientKind::Linear {
            x1: length(&local_name!("x1")).unwrap_or_default(),
            y1: length(&local_name!("y1")).unwrap_or_default(),
            x2: length(&local_name!("x2")).unwrap_or_else(|| percent(100.0)),
            y2: length(&local_name!("y2")).unwrap_or_default(),
        }
    } else {
        let cx = length(&local_name!("cx")).unwrap_or_else(|| percent(50.0));
        let cy = length(&local_name!("cy")).unwrap_or_else(|| percent(50.0));
        GradientKind::Radial {
            cx,
            cy,
            r: length(&local_name!("r")).unwrap_or_else(|| percent(50.0)),
            fx: length(&local_name!("fx")).unwrap_or(cx),
            fy: length(&local_name!("fy")).unwrap_or(cy),
            fr: length(&local_name!("fr")).unwrap_or_default(),
        }
    };

    let mut stops = Vec::new();
    for (node, _, _) in &chain {
        for child in node.dom_children() {
            let Some(element) = child.as_element() else {
                continue;
            };
            if !element.is_svg_element() {
                continue;
            }
            match *element.local_name() {
                local_name!("stop") => stops.push(build_stop(child, context)?),
                local_name!("animate") | local_name!("set") => return None,
                _ => {},
            }
        }
        if !stops.is_empty() {
            break;
        }
    }
    let mut offset: f32 = 0.0;
    for stop in &mut stops {
        offset = offset.max(stop.offset);
        stop.offset = offset;
    }
    let mut transforms = Vec::new();
    for (_, _, style) in &chain {
        let transform = &style.get_box().transform;
        if transform.0.is_empty() {
            continue;
        }
        let (matrix, _) = transform.to_transform_3d_matrix_f64(None).ok()?;
        if !matrix.is_2d() {
            return None;
        }
        transforms.push(TransformOp::Matrix([
            matrix.m11 as f32,
            matrix.m12 as f32,
            matrix.m21 as f32,
            matrix.m22 as f32,
            style.effective_zoom.unzoom(matrix.m41 as f32),
            style.effective_zoom.unzoom(matrix.m42 as f32),
        ]));
        break;
    }

    Some(GradientDef {
        kind,
        object_bounding_box: attribute(&local_name!("gradientUnits")) != Some("userSpaceOnUse"),
        spread: match attribute(&local_name!("spreadMethod")) {
            Some("repeat") => GradientSpread::Repeat,
            Some("reflect") => GradientSpread::Reflect,
            _ => GradientSpread::Pad,
        },
        transforms,
        stops,
    })
}

fn build_stop(node: ServoLayoutNode<'_>, context: &LayoutContext<'_>) -> Option<GradientStop> {
    let element = node.as_element()?;
    element.style_data()?;
    if node.dom_children().any(|child| {
        child.as_element().is_some_and(|element| {
            element.is_svg_element() &&
                matches!(
                    *element.local_name(),
                    local_name!("animate") | local_name!("set")
                )
        })
    }) {
        return None;
    }
    let style = node.style(&context.style_context);
    let mut color = svg_color(style.resolve_color(&style.get_svg().stop_color));
    color.alpha = (f32::from(color.alpha) * style.get_svg().stop_opacity).round() as u8;

    let value = get_attr(&element, &local_name!("offset"))
        .unwrap_or_default()
        .trim_ascii();
    let offset = if let Some(percent) = value.strip_suffix('%') {
        percent.parse::<f32>().ok().map(|number| number / 100.0)
    } else {
        value.parse::<f32>().ok()
    };
    Some(GradientStop {
        offset: offset
            .filter(|value| value.is_finite())
            .unwrap_or_default()
            .clamp(0.0, 1.0),
        color,
    })
}
