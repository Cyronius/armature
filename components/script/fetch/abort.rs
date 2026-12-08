/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::sync::Arc;

use ipc_channel::ipc::{self, IpcSender, OpaqueIpcSender};
use ipc_channel::router::ROUTER;
use js::context::JSContext;
use js::jsval::UndefinedValue;
use js::rust::HandleValue;
use js::rust::wrappers2::JS_ClearPendingException;
use parking_lot::Mutex;
use servo_constellation_traits::StructuredSerializedData;

use crate::dom::abortsignal::AbortSignal;
use crate::dom::bindings::error::Error;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::structuredclone;
use crate::realms::enter_auto_realm;
use crate::tasks::task_source::SendableTaskSource;

type AbortReason = Option<StructuredSerializedData>;
type Observer = IpcSender<AbortReason>;

enum AbortState {
    Pending(Vec<Observer>),
    Aborted(AbortReason),
}

#[expect(unsafe_code)]
fn discard_clone_exception(cx: &mut JSContext, error: Error) {
    if matches!(error, Error::JSFailed) {
        // The failed structured clone left an exception on this JS context.
        unsafe { JS_ClearPendingException(cx) };
    }
}

/// Publishes the original fetch's abort reason to any worker handling the request.
/// The fetch transport carries only the opaque subscription channel.
#[derive(Clone)]
pub(crate) struct FetchAbortObservers(Arc<Mutex<AbortState>>);

impl FetchAbortObservers {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(AbortState::Pending(Vec::new()))))
    }

    pub(crate) fn subscription_channel(&self) -> Option<OpaqueIpcSender> {
        let (sender, receiver) = ipc::channel::<Observer>().ok()?;
        let state = self.0.clone();
        ROUTER.add_typed_route(
            receiver,
            Box::new(move |observer| {
                let Ok(observer) = observer else { return };
                let reason = {
                    let mut state = state.lock();
                    match &mut *state {
                        AbortState::Pending(observers) => {
                            observers.push(observer);
                            return;
                        },
                        AbortState::Aborted(reason) => reason
                            .as_ref()
                            .map(StructuredSerializedData::clone_for_broadcast),
                    }
                };
                let _ = observer.send(reason);
            }),
        );
        Some(sender.to_opaque())
    }

    /// <https://fetch.spec.whatwg.org/#fetch-controller-abort>
    pub(crate) fn abort(&self, cx: &mut JSContext, reason: HandleValue) {
        let reason = match structuredclone::write(cx, reason, None) {
            Ok(reason) => Some(reason),
            Err(error) => {
                discard_clone_exception(cx, error);
                None
            },
        };
        let observers = {
            let mut state = self.0.lock();
            let AbortState::Pending(observers) = &mut *state else {
                return;
            };
            let observers = std::mem::take(observers);
            *state = AbortState::Aborted(
                reason
                    .as_ref()
                    .map(StructuredSerializedData::clone_for_broadcast),
            );
            observers
        };
        for observer in observers {
            let reason = reason
                .as_ref()
                .map(StructuredSerializedData::clone_for_broadcast);
            let _ = observer.send(reason);
        }
    }
}

pub(crate) fn observe_fetch_abort(subscription: OpaqueIpcSender, signal: &AbortSignal) {
    let Ok((observer, reasons)) = ipc::channel::<AbortReason>() else {
        return;
    };
    if subscription.to::<Observer>().send(observer).is_err() {
        return;
    }
    let tasks: SendableTaskSource = signal
        .global()
        .task_manager()
        .networking_task_source()
        .into();
    let signal = Trusted::new(signal);
    ROUTER.add_typed_one_shot_route(
        reasons,
        Box::new(move |reason| {
            let Ok(reason) = reason else { return };
            tasks.queue(task!(abort_service_worker_fetch_request: move |cx| {
                let signal = signal.root();
                let global = signal.global();
                let mut realm = enter_auto_realm(cx, &*global);
                let cx = &mut realm.current_realm();
                rooted!(&in(cx) let mut value = UndefinedValue());
                if let Some(reason) = reason &&
                    let Err(error) = structuredclone::read(cx, &global, reason, value.handle_mut())
                {
                    discard_clone_exception(cx, error);
                    value.set(UndefinedValue());
                }
                signal.signal_abort(cx, value.handle());
            }));
        }),
    );
}
