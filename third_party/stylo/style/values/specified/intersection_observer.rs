/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Specified types for intersection observer that utilizes style parser.
//!
//! <https://w3c.github.io/IntersectionObserver/#intersection-observer-api>

use crate::parser::{Parse, ParserContext};
use crate::values::computed::{self, Length, LengthPercentage};
use crate::values::generics::rect::Rect;
use cssparser::{Parser, Token, match_ignore_ascii_case};
use std::fmt;
use style_traits::values::SequenceWriter;
use style_traits::{CssWriter, ParseError, StyleParseErrorKind, ToCss};

fn parse_pixel_or_percent(
    _context: &ParserContext,
    input: &mut Parser,
) -> Result<LengthPercentage, ParseError> {
    let token = input.next()?;
    let value = match *token {
        Token::Dimension {
            value, ref unit, ..
        } => {
            // Per https://w3c.github.io/IntersectionObserver/#parse-a-margin,
            // an absolute length dimension token is replaced with an equivalent
            // pixel length (1in == 96px), truncated toward zero.
            let pixels = match_ignore_ascii_case! { unit,
                "px" => Some(value),
                "in" => Some(value * 96.0),
                "pc" => Some(value * 16.0),
                "pt" => Some(value * 96.0 / 72.0),
                "cm" => Some(value * 96.0 / 2.54),
                "mm" => Some(value * 9.6 / 2.54),
                "q" => Some(value * 96.0 / 2.54 / 40.0),
                _ => None,
            };
            match pixels {
                Some(px) => Ok(LengthPercentage::new_length(Length::new(px.trunc()))),
                None => Err(()),
            }
        },
        Token::Percentage { unit_value, .. } => Ok(LengthPercentage::new_percent(
            computed::Percentage(unit_value),
        )),
        _ => Err(()),
    };
    value.map_err(|()| ParseError::custom(StyleParseErrorKind::UnspecifiedError))
}

/// The value of an IntersectionObserver's (root or scroll) margin property.
///
/// Pixels, absolute lengths (converted to pixels) and percentages are allowed.
/// calc() values are not allowed.
///
/// <https://w3c.github.io/IntersectionObserver/#parse-a-margin>
#[repr(transparent)]
pub struct IntersectionObserverMargin(pub Rect<LengthPercentage>);

impl Parse for IntersectionObserverMargin {
    fn parse(context: &ParserContext, input: &mut Parser) -> Result<Self, ParseError> {
        use crate::Zero;
        if input.is_exhausted() {
            // If there are zero elements in tokens, set tokens to ["0px"].
            return Ok(IntersectionObserverMargin(Rect::all(
                LengthPercentage::zero(),
            )));
        }
        let rect = Rect::parse_with(context, input, parse_pixel_or_percent)?;
        Ok(IntersectionObserverMargin(rect))
    }
}

// Strictly speaking this is not ToCss. It's serializing for DOM. But
// we can just reuse the infrastructure of this.
//
// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-rootmargin>
impl ToCss for IntersectionObserverMargin {
    fn to_css<W>(&self, dest: &mut CssWriter<W>) -> fmt::Result
    where
        W: fmt::Write,
    {
        // We cannot use the ToCss impl of Rect, because that would
        // merge items when they are equal. We want to list them all.
        let mut writer = SequenceWriter::new(dest, " ");
        let rect = &self.0;
        writer.item(&rect.0)?;
        writer.item(&rect.1)?;
        writer.item(&rect.2)?;
        writer.item(&rect.3)
    }
}
