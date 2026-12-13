/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub struct ConstrainRange<T> {
    pub min: Option<T>,
    pub max: Option<T>,
    pub ideal: Option<T>,
}

pub enum ConstrainBool {
    Ideal(bool),
    Exact(bool),
}

#[derive(Default)]
pub struct MediaTrackConstraintSet {
    pub width: Option<Constrain<u32>>,
    pub height: Option<Constrain<u32>>,
    pub aspect: Option<Constrain<f64>>,
    pub frame_rate: Option<Constrain<f64>>,
    pub sample_rate: Option<Constrain<u32>>,
    pub device_id: Option<Constrain<String>>,
    pub group_id: Option<Constrain<String>>,
}

/// Settings of a live capture stream, exposed to script via
/// `MediaStreamTrack.getSettings()`.
#[derive(Clone, Debug, Default)]
pub struct CaptureSettings {
    pub device_id: String,
    pub group_id: String,
    pub width: u32,
    pub height: u32,
    pub frame_rate: f64,
    pub sample_rate: u32,
    pub channel_count: u32,
}

pub enum Constrain<T> {
    Value(T),
    Range(ConstrainRange<T>),
}
