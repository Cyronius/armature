/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use layout_api::LayoutElement;
use script::layout_dom::ServoLayoutElement;
use servo_svg::units::Length;
use style::properties::ComputedValues;
use style::values::computed::length_percentage::Unpacked;
use style::values::computed::{LengthPercentage, ToComputedValue};
use style::values::specified;
use style::values::specified::calc::{CalcNode, Leaf};
use style_traits::values::specified::AllowedNumericType;
use svgtypes::{Length as SvgLength, LengthUnit};
use web_atoms::{LocalName, ns};

/// Read an attribute in the null namespace.
pub(crate) fn get_attr<'a>(element: &'a ServoLayoutElement, attr: &LocalName) -> Option<&'a str> {
    element.attribute_as_str(&ns!(), attr)
}

/// Parse an SVG length attribute that is not a CSS property, such as `x1` of `<line>`, into
/// user units, keeping a percentage unresolved.
pub(crate) fn parse_length(
    element: &ServoLayoutElement,
    attr: &LocalName,
    style: Option<&ComputedValues>,
) -> Option<Length> {
    let value: SvgLength = get_attr(element, attr)?.trim().parse().ok()?;
    let number = value.number as f32;
    let font_size = style.map_or(16.0, |style| {
        style
            .effective_zoom
            .unzoom(style.get_font().font_size.computed_size().px())
    });
    // <https://www.w3.org/TR/css-values-3/#absolute-lengths>
    Some(match value.unit {
        LengthUnit::None | LengthUnit::Px => Length::new(number),
        LengthUnit::In => Length::new(number * 96.0),
        LengthUnit::Cm => Length::new(number * 96.0 / 2.54),
        LengthUnit::Mm => Length::new(number * 96.0 / 25.4),
        LengthUnit::Pt => Length::new(number * 96.0 / 72.0),
        LengthUnit::Pc => Length::new(number * 96.0 / 6.0),
        LengthUnit::Em => Length::new(number * font_size),
        LengthUnit::Ex => Length::new(number * font_size * 0.5),
        LengthUnit::Percent => Length::with_percentage(0.0, number),
    })
}

/// Convert a computed CSS length-percentage of `style` into user units, keeping its percentage
/// unresolved. Linear calc() sums fit the native length type.
pub(crate) fn from_length_percentage(
    value: &LengthPercentage,
    style: &ComputedValues,
) -> Option<Length> {
    match value.unpack() {
        Unpacked::Length(value) => Some(Length::new(style.effective_zoom.unzoom(value.px()))),
        Unpacked::Percentage(value) => Some(Length::with_percentage(0.0, value.0 * 100.0)),
        Unpacked::Calc(_) => {
            // Stylo has converted every length to pixels and simplified the math tree.
            let specified::LengthPercentage::Calc(calc) =
                specified::LengthPercentage::from_computed_value(value)
            else {
                return None;
            };
            let CalcNode::Sum(terms) = &calc.0.node else {
                return None;
            };
            let mut px = 0.0;
            let mut percent = 0.0;
            for term in terms.iter() {
                match term {
                    CalcNode::Leaf(Leaf::Length(length)) => {
                        px += length.to_computed_pixel_length_without_context().ok()?;
                    },
                    CalcNode::Leaf(Leaf::Percentage(percentage)) => percent += percentage.get(),
                    _ => return None,
                }
            }
            let length = Length::with_percentage(style.effective_zoom.unzoom(px), percent * 100.0);
            match calc.0.clamping_mode {
                AllowedNumericType::All => Some(length),
                AllowedNumericType::NonNegative => Some(length.non_negative()),
                _ => None,
            }
        },
    }
}
