/*
 * Copyright (c) 2026-present, the Ladybird developers.
 * Copyright (c) 2025, Gregory Bertilson <gregory@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibAudio/Rust/src/sample_specification.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

use std::fmt;
use std::fmt::Write;
use std::mem::offset_of;

use crate::channel_map::ChannelMap;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SampleSpecification {
    sample_rate: u32,
    channel_map: ChannelMap,
}

const _: () = assert!(size_of::<SampleSpecification>() == 28);
const _: () = assert!(align_of::<SampleSpecification>() == 4);
const _: () = assert!(offset_of!(SampleSpecification, sample_rate) == 0);
const _: () = assert!(offset_of!(SampleSpecification, channel_map) == 4);

impl SampleSpecification {
    pub const fn new(sample_rate: u32, channel_map: ChannelMap) -> Self {
        Self {
            sample_rate,
            channel_map,
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.sample_rate > 0 && self.channel_map.channel_count() > 0
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub const fn channel_map(&self) -> &ChannelMap {
        &self.channel_map
    }

    pub const fn channel_count(&self) -> u8 {
        self.channel_map().channel_count()
    }
}

impl fmt::Display for SampleSpecification {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A whole number of hertz is exact in kilohertz to three decimal places, so the trailing zeros are all that is
        // left out.
        let sample_rate = self.sample_rate();
        write!(formatter, "{}", sample_rate / 1000)?;
        let thousandths = sample_rate % 1000;
        if thousandths != 0 {
            let digits = [
                u32::from(b'0').wrapping_add(thousandths / 100) as u8,
                u32::from(b'0').wrapping_add(thousandths / 10 % 10) as u8,
                u32::from(b'0').wrapping_add(thousandths % 10) as u8,
            ];
            let mut digit_count = digits.len();
            while digits[digit_count.wrapping_sub(1)] == b'0' {
                digit_count = digit_count.wrapping_sub(1);
            }
            formatter.write_char('.')?;
            for &digit in &digits[..digit_count] {
                formatter.write_char(char::from(digit))?;
            }
        }
        write!(formatter, " kHz, {}", self.channel_map())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::channel_map::Channel;

    #[test]
    fn standard_channel_layouts_are_named() {
        assert_eq!(format!("{}", ChannelMap::mono()), "mono");
        assert_eq!(format!("{}", ChannelMap::stereo()), "stereo");
        assert_eq!(format!("{}", ChannelMap::surround_5_1()), "5.1");
        assert_eq!(format!("{}", ChannelMap::surround_7_1()), "7.1");
    }

    #[test]
    fn other_channel_layouts_list_their_channels_in_order() {
        let swapped_stereo = ChannelMap::new([Channel::FrontRight, Channel::FrontLeft]);
        assert_eq!(format!("{swapped_stereo}"), "[ FrontRight, FrontLeft ]");
    }

    #[test]
    fn sample_rates_are_exact_in_kilohertz() {
        let format_rate = |sample_rate: u32| {
            format!(
                "{}",
                SampleSpecification::new(sample_rate, ChannelMap::stereo())
            )
        };
        assert_eq!(format_rate(48_000), "48 kHz, stereo");
        assert_eq!(format_rate(44_100), "44.1 kHz, stereo");
        assert_eq!(format_rate(22_050), "22.05 kHz, stereo");
        assert_eq!(format_rate(11_025), "11.025 kHz, stereo");
        assert_eq!(format_rate(47_999), "47.999 kHz, stereo");
        assert_eq!(format_rate(8_001), "8.001 kHz, stereo");
        assert_eq!(format_rate(500), "0.5 kHz, stereo");
    }

    #[test]
    fn specifications_are_valid_with_a_rate_and_channels() {
        let specification = SampleSpecification::new(48_000, ChannelMap::surround_5_1());
        assert!(specification.is_valid());
        assert_eq!(specification.sample_rate(), 48_000);
        assert_eq!(*specification.channel_map(), ChannelMap::surround_5_1());
        assert_eq!(specification.channel_count(), 6);
        assert!(!SampleSpecification::default().is_valid());
        assert!(!SampleSpecification::new(0, ChannelMap::stereo()).is_valid());
        assert!(!SampleSpecification::new(48_000, ChannelMap::invalid()).is_valid());
        assert_ne!(
            specification,
            SampleSpecification::new(44_100, ChannelMap::surround_5_1())
        );
    }
}
