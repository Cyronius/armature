/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub trait AudioRenderer: Send + 'static {
    fn sample_rate(&self) -> u32;

    /// Render interleaved frames at the rate advertised by the receiver.
    fn render(&mut self, samples: &[f32], channel_count: u8);

    fn reset(&mut self);
}
