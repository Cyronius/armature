/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Contains files specific to the servoshell app for Desktop systems.

mod accelerated_gl_media;
pub(crate) mod app;
mod certificate;
pub(crate) mod chrome;
pub(crate) mod cli;
pub(crate) mod event_loop;
pub(crate) mod extensions;
mod file_chooser;
#[cfg(feature = "gamepad")]
pub(crate) mod gamepad;
pub mod geometry;
mod gui;
pub(crate) mod headed_window;
mod headless_window;
mod history;
mod keyutils;
mod passkey_flow;
mod passkeys;
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
mod profile;
mod protocols;
pub(crate) mod session;
pub(crate) mod single;
#[cfg(target_os = "windows")]
mod title_bar;
mod tracing;
pub(crate) mod viewers;
#[cfg(feature = "webxr")]
mod webxr;
