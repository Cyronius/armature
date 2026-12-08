/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use itertools::Either;
use rfd::AsyncFileDialog;
use servo::FilePicker;
use winit::window::Window as WinitWindow;

use crate::desktop::event_loop::RepaintEventLoopWaker;

/// The system's file chooser, open for a page's `<input type=file>`.
pub(crate) struct FileChooser {
    future: Pin<Box<dyn Future<Output = Option<Vec<PathBuf>>>>>,
    waker: Waker,
    picker: Option<FilePicker>,
}

impl FileChooser {
    pub(crate) fn open(
        picker: FilePicker,
        window: &WinitWindow,
        waker: RepaintEventLoopWaker,
    ) -> Self {
        let mut dialog = AsyncFileDialog::new().set_parent(&window);
        if !picker.filter_patterns().is_empty() {
            let filters: Vec<_> = picker
                .filter_patterns()
                .iter()
                .map(|pattern| pattern.0.clone())
                .collect();
            dialog = dialog.add_filter("All Supported Types", &filters);
        }

        // The chooser opens when `pick_file(s)` is called, not when the future is first polled.
        let future = if picker.allow_select_multiple() {
            Either::Left(dialog.pick_files())
        } else {
            Either::Right(dialog.pick_file())
        };
        let future = Box::pin(async move {
            let handles = match future {
                Either::Left(future) => future.await,
                Either::Right(future) => future.await.map(|handle| vec![handle]),
            };
            handles.map(|handles| {
                handles
                    .iter()
                    .map(|handle| handle.path().to_owned())
                    .collect()
            })
        });

        Self {
            future,
            waker: Waker::from(Arc::new(waker)),
            picker: Some(picker),
        }
    }

    /// Answers the page once the user has chosen or cancelled. Returns whether it is still open.
    pub(crate) fn poll(&mut self) -> bool {
        let Some(picker) = self.picker.as_mut() else {
            return false;
        };
        match self
            .future
            .as_mut()
            .poll(&mut Context::from_waker(&self.waker))
        {
            Poll::Pending => return true,
            Poll::Ready(Some(paths)) => {
                picker.select(&paths);
                if let Some(picker) = self.picker.take() {
                    picker.submit();
                }
            },
            Poll::Ready(None) => {
                if let Some(picker) = self.picker.take() {
                    picker.dismiss();
                }
            },
        }
        false
    }
}
