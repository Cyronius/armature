/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird AK/Rust/src/math.rs and string_conversions.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

// Values outside of the range of I saturate to its limits. Floats round to the nearest integer, with ties going to
// even, and NaN becomes zero.
pub trait ClampTo<I> {
    fn clamp_to(self) -> I;
}

macro_rules! impl_clamp_to_from_float {
    ($($float:ty),*) => {
        $(
            impl_clamp_to_from_float!(@targets $float, i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
        )*
    };
    (@targets $float:ty, $($integer:ty),*) => {
        $(
            impl ClampTo<$integer> for $float {
                #[inline]
                fn clamp_to(self) -> $integer {
                    self.round_ties_even() as $integer
                }
            }
        )*
    };
}

macro_rules! impl_clamp_to_from_integer {
    ($($source:ty),*) => {
        $(
            impl_clamp_to_from_integer!(@targets $source, i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);
        )*
    };
    (@targets $source:ty, $($integer:ty),*) => {
        $(
            impl ClampTo<$integer> for $source {
                #[inline]
                fn clamp_to(self) -> $integer {
                    <$integer>::try_from(self).unwrap_or(if self > 0 { <$integer>::MAX } else { <$integer>::MIN })
                }
            }
        )*
    };
}

impl_clamp_to_from_float!(f32, f64);
impl_clamp_to_from_integer!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

#[inline]
pub fn clamp_to<I, T: ClampTo<I>>(value: T) -> I {
    value.clamp_to()
}

pub fn pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}

pub trait UnsignedInteger: Copy {
    const ZERO: Self;

    fn checked_mul_add(self, radix: u32, digit: u32) -> Option<Self>;
}

macro_rules! impl_unsigned_integer {
    ($($type:ty),*) => {
        $(
            impl UnsignedInteger for $type {
                const ZERO: Self = 0;

                fn checked_mul_add(self, radix: u32, digit: u32) -> Option<Self> {
                    self.checked_mul(<$type>::try_from(radix).ok()?)?
                        .checked_add(<$type>::try_from(digit).ok()?)
                }
            }
        )*
    };
}

impl_unsigned_integer!(u8, u16, u32, u64, usize);

/// Parses `input` as an unsigned integer made only of radix-`radix` digits, with no sign, whitespace or prefix.
/// Returns `None` if `input` is empty, holds anything else, or does not fit in `T`.
pub fn parse_ascii_digits<T: UnsignedInteger>(input: &[u8], radix: u32) -> Option<T> {
    if input.is_empty() {
        return None;
    }

    input.iter().try_fold(T::ZERO, |value, &byte| {
        value.checked_mul_add(radix, char::from(byte).to_digit(radix)?)
    })
}
