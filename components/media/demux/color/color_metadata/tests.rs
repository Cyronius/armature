/*
 * Copyright (c) 2026-present, the Ladybird developers.
 * Copyright (c) 2026, Tim Ledbetter <tim.ledbetter@ladybird.org>
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibMedia/Rust/src/color/color_metadata/tests.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

use super::*;
use crate::color::coding_independent_code_points::{
    ColorPrimaries, MatrixCoefficients, TransferCharacteristics, VideoFullRangeFlag,
};
use crate::subsampling::Subsampling;

#[test]
fn adopt_specified_values_ignores_reserved_and_unspecified_values() {
    let mut cicp = CodingIndependentCodePoints::new(
        ColorPrimaries::BT709,
        TransferCharacteristics::BT709,
        MatrixCoefficients::BT709,
        VideoFullRangeFlag::Studio,
    );

    cicp.adopt_specified_values(CodingIndependentCodePoints::new(
        ColorPrimaries::Reserved,
        TransferCharacteristics::Reserved,
        MatrixCoefficients::Unspecified,
        VideoFullRangeFlag::Unspecified,
    ));

    assert_eq!(cicp.color_primaries(), ColorPrimaries::BT709);
    assert_eq!(
        cicp.transfer_characteristics(),
        TransferCharacteristics::BT709
    );
    assert_eq!(cicp.matrix_coefficients(), MatrixCoefficients::BT709);
    assert_eq!(cicp.video_full_range_flag(), VideoFullRangeFlag::Studio);
}

#[test]
fn adopt_specified_values_adopts_valid_values() {
    let mut cicp = CodingIndependentCodePoints::new(
        ColorPrimaries::Unspecified,
        TransferCharacteristics::Unspecified,
        MatrixCoefficients::Unspecified,
        VideoFullRangeFlag::Unspecified,
    );

    cicp.adopt_specified_values(CodingIndependentCodePoints::new(
        ColorPrimaries::BT2020,
        TransferCharacteristics::SRGB,
        MatrixCoefficients::BT601,
        VideoFullRangeFlag::Full,
    ));

    assert_eq!(cicp.color_primaries(), ColorPrimaries::BT2020);
    assert_eq!(
        cicp.transfer_characteristics(),
        TransferCharacteristics::SRGB
    );
    assert_eq!(cicp.matrix_coefficients(), MatrixCoefficients::BT601);
    assert_eq!(cicp.video_full_range_flag(), VideoFullRangeFlag::Full);
}

#[test]
fn adopting_content_light_levels_keeps_known_levels_over_unknown_ones() {
    let mut metadata = ColorMetadata {
        content_light_level_information: Some(ContentLightLevelInformation {
            maximum_content_light_level: 1000,
            maximum_frame_average_light_level: 400,
        }),
        ..Default::default()
    };

    let unknown_peak = ColorMetadata {
        content_light_level_information: Some(ContentLightLevelInformation {
            maximum_content_light_level: 0,
            maximum_frame_average_light_level: 300,
        }),
        ..Default::default()
    };
    metadata.adopt_specified_values(&unknown_peak);
    assert_eq!(
        metadata
            .content_light_level_information
            .unwrap()
            .maximum_content_light_level,
        1000
    );
    assert_eq!(
        metadata
            .content_light_level_information
            .unwrap()
            .maximum_frame_average_light_level,
        300
    );

    let unknown_levels = ColorMetadata {
        content_light_level_information: Some(ContentLightLevelInformation::default()),
        ..Default::default()
    };
    metadata.adopt_specified_values(&unknown_levels);
    assert_eq!(
        metadata
            .content_light_level_information
            .unwrap()
            .maximum_content_light_level,
        1000
    );
    assert_eq!(
        metadata
            .content_light_level_information
            .unwrap()
            .maximum_frame_average_light_level,
        300
    );
}

#[test]
fn subsampling_is_formatted_as_a_ratio() {
    assert_eq!(format!("{}", Subsampling::yuv420()), "4:2:0");
    assert_eq!(format!("{}", Subsampling::yuv422()), "4:2:2");
    assert_eq!(format!("{}", Subsampling::yuv444()), "4:4:4");
    assert_eq!(format!("{}", Subsampling::new(false, true)), "4:4:0");
}

#[test]
fn high_dynamic_range_metadata_is_formatted_in_its_units() {
    let volume = MasteringDisplayColorVolume {
        red: Chromaticity { x: 0.708, y: 0.292 },
        green: Chromaticity { x: 0.17, y: 0.797 },
        blue: Chromaticity { x: 0.131, y: 0.046 },
        white_point: Chromaticity {
            x: 0.3127,
            y: 0.329,
        },
        maximum_luminance: 1000.0,
        minimum_luminance: 0.0001,
    };
    assert_eq!(
        format!("{volume}"),
        "R (0.708, 0.292) G (0.17, 0.797) B (0.131, 0.046) WP (0.3127, 0.329), 0.0001-1000 cd/m²"
    );

    assert_eq!(
        format!(
            "{}",
            ContentLightLevelInformation {
                maximum_content_light_level: 1000,
                maximum_frame_average_light_level: 400
            }
        ),
        "MaxCLL 1000 cd/m², MaxFALL 400 cd/m²"
    );
    assert_eq!(
        format!(
            "{}",
            ContentLightLevelInformation {
                maximum_content_light_level: 0,
                maximum_frame_average_light_level: 400
            }
        ),
        "MaxCLL unknown, MaxFALL 400 cd/m²"
    );
}

#[test]
fn code_points_are_formatted_by_their_common_names() {
    assert_eq!(format!("{}", TransferCharacteristics::SMPTE2084), "PQ");
    assert_eq!(format!("{}", TransferCharacteristics::HLG), "HLG");
    assert_eq!(
        format!("{}", MatrixCoefficients::BT2020NonConstantLuminance),
        "BT.2020 (NCL)"
    );
    assert_eq!(format!("{}", ColorPrimaries::BT470BG), "BT.470 B/G");
    assert_eq!(format!("{}", ColorPrimaries::SMPTE432), "Display P3");
}

#[test]
fn floats_are_formatted_with_general_precision_as_ak_does() {
    assert_eq!(format_f32_with_precision(0.0, 4), "0");
    assert_eq!(format_f32_with_precision(-0.0, 4), "0");
    assert_eq!(format_f32_with_precision(0.5, 1), "0.5");
    assert_eq!(format_f32_with_precision(0.04, 1), "0");
    assert_eq!(format_f32_with_precision(1.25, 4), "1.25");
    assert_eq!(format_f32_with_precision(-2.0, 4), "-2");
    assert_eq!(format_f32_with_precision(10000.5, 1), "10000.5");
    assert_eq!(format_f32_with_precision(1.0e7, 1), "10000000");
    assert_eq!(format_f32_with_precision(1.5e-5, 4), "0");
    assert_eq!(format_f32_with_precision(1.2345e-7, 2), "1.23e-7");
    assert_eq!(format_f32_with_precision(1.0e-7, 2), "1e-7");
    assert_eq!(format_f32_with_precision(1.5e30, 4), "1.5e+30");
    assert_eq!(format_f32_with_precision(f32::NAN, 4), "nan");
    assert_eq!(format_f32_with_precision(f32::NEG_INFINITY, 4), "-inf");
}

#[test]
fn metadata_converts_to_its_ffi_form_and_back_unchanged() {
    let metadata = ColorMetadata {
        cicp: CodingIndependentCodePoints::new(
            ColorPrimaries::BT2020,
            TransferCharacteristics::SMPTE2084,
            MatrixCoefficients::BT2020NonConstantLuminance,
            VideoFullRangeFlag::Studio,
        ),
        mastering_display_color_volume: Some(MasteringDisplayColorVolume {
            red: Chromaticity { x: 0.1, y: 0.2 },
            green: Chromaticity { x: 0.3, y: 0.4 },
            blue: Chromaticity { x: 0.5, y: 0.6 },
            white_point: Chromaticity { x: 0.7, y: 0.8 },
            maximum_luminance: 1000.0,
            minimum_luminance: 0.005,
        }),
        content_light_level_information: Some(ContentLightLevelInformation {
            maximum_content_light_level: 800,
            maximum_frame_average_light_level: 200,
        }),
        maximum_scene_luminance: Some(650.0),
    };
    assert_eq!(
        FfiColorMetadata::from_color_metadata(&metadata).to_color_metadata(),
        metadata
    );

    let unspecified = ColorMetadata::default();
    let ffi_metadata = FfiColorMetadata::from_color_metadata(&unspecified);
    assert!(!ffi_metadata.has_mastering_display_color_volume);
    assert!(!ffi_metadata.has_content_light_level_information);
    assert!(!ffi_metadata.has_maximum_scene_luminance);
    assert_eq!(ffi_metadata.to_color_metadata(), unspecified);
}
