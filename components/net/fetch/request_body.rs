/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::VecDeque;
use std::sync::Arc;

use ipc_channel::SerDeError;
use ipc_channel::ipc::{self, IpcSender};
use ipc_channel::router::ROUTER;
use net_traits::request::{BodyChunkRequest, BodyChunkResponse, BodySource, RequestBody};
use parking_lot::Mutex;
use servo_base::generic_channel::GenericSharedMemory;

#[derive(Default)]
struct Branch {
    consumer: Option<IpcSender<BodyChunkResponse>>,
    pending: Option<IpcSender<BodyChunkResponse>>,
    buffered: VecDeque<GenericSharedMemory>,
    closed: bool,
}

impl Branch {
    fn deliver(&mut self, terminal: Option<&BodyChunkResponse>) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let response = self
            .buffered
            .pop_front()
            .map(BodyChunkResponse::Chunk)
            .or_else(|| terminal.cloned());
        if let Some(response) = response {
            if pending.send(response).is_err() {
                self.close();
            }
        } else {
            self.pending = Some(pending);
        }
    }

    fn close(&mut self) {
        if let Some(pending) = self.pending.take() {
            let _ = pending.send(BodyChunkResponse::Error);
        }
        *self = Self {
            closed: true,
            ..Self::default()
        };
    }
}

struct Tee {
    source: Option<IpcSender<BodyChunkRequest>>,
    source_reply: Option<IpcSender<BodyChunkResponse>>,
    branches: [Branch; 2],
    awaiting_chunk: bool,
    terminal: Option<BodyChunkResponse>,
}

impl Tee {
    fn pump(&mut self) {
        if self.branches.iter().all(|branch| branch.closed) {
            if let Some(source) = self.source.take() {
                // A source that was never connected still belongs to the fetch caller.
                if self.source_reply.is_none() {
                    let _ = source.send(BodyChunkRequest::Cancel);
                }
            }
            self.source_reply = None;
            return;
        }
        if self.awaiting_chunk ||
            self.terminal.is_some() ||
            !self.branches.iter().any(|branch| branch.pending.is_some())
        {
            return;
        }
        let Some(source) = &self.source else {
            return;
        };
        if let Some(reply) = self.source_reply.take() &&
            source.send(BodyChunkRequest::Connect(reply)).is_err()
        {
            self.receive(BodyChunkResponse::Error);
            return;
        }
        self.awaiting_chunk = true;
        if source.send(BodyChunkRequest::Chunk).is_err() {
            self.receive(BodyChunkResponse::Error);
        }
    }

    fn receive(&mut self, response: BodyChunkResponse) {
        self.awaiting_chunk = false;
        match response {
            BodyChunkResponse::Chunk(bytes) if !bytes.is_empty() => {
                for branch in self.branches.iter_mut().filter(|branch| !branch.closed) {
                    branch.buffered.push_back(bytes.clone());
                }
            },
            BodyChunkResponse::Chunk(_) => {},
            BodyChunkResponse::Error => {
                for branch in &mut self.branches {
                    branch.buffered.clear();
                }
                self.terminal = Some(BodyChunkResponse::Error);
                self.source = None;
            },
            BodyChunkResponse::Done => {
                self.terminal = Some(BodyChunkResponse::Done);
                self.source = None;
            },
        }
        for branch in &mut self.branches {
            branch.deliver(self.terminal.as_ref());
        }
        self.pump();
    }
}

struct BranchRoute {
    tee: Arc<Mutex<Tee>>,
    index: usize,
}

impl BranchRoute {
    fn receive(&self, message: Result<BodyChunkRequest, SerDeError>) {
        let mut tee = self.tee.lock();
        let tee = &mut *tee;
        let branch = &mut tee.branches[self.index];
        match message {
            Ok(BodyChunkRequest::Connect(consumer)) => branch.consumer = Some(consumer),
            Ok(BodyChunkRequest::Chunk) => branch.pending = branch.consumer.clone(),
            Ok(BodyChunkRequest::Pull(reply)) => branch.pending = Some(reply),
            // A streaming body cannot be replayed, so a request to extract it ends the branch.
            Ok(BodyChunkRequest::Cancel | BodyChunkRequest::Extract(_)) | Err(_) => branch.close(),
        }
        if branch.closed {
            // An aborted branch can still receive a queued pull.
            branch.close();
        } else {
            branch.deliver(tee.terminal.as_ref());
        }
        tee.pump();
    }
}

impl Drop for BranchRoute {
    fn drop(&mut self) {
        let mut tee = self.tee.lock();
        tee.branches[self.index].close();
        tee.pump();
    }
}

struct SourceRoute(Arc<Mutex<Tee>>);

impl SourceRoute {
    fn receive(&self, response: Result<BodyChunkResponse, SerDeError>) {
        self.0
            .lock()
            .receive(response.unwrap_or(BodyChunkResponse::Error));
    }
}

impl Drop for SourceRoute {
    fn drop(&mut self) {
        let mut tee = self.0.lock();
        if tee.terminal.is_none() && tee.source.is_some() {
            tee.receive(BodyChunkResponse::Error);
        }
    }
}

/// Split a streaming upload before dispatching a fetch event. At most one read of
/// the original stream is in flight. Each branch retains unread chunks while
/// the other branch is reading.
pub(crate) fn tee_streaming_body(body: &RequestBody) -> Option<[RequestBody; 2]> {
    let source = body.clone_stream().lock().clone()?;
    let (source_reply, source_responses) = ipc::channel().ok()?;
    let (network, network_requests) = ipc::channel().ok()?;
    let (worker, worker_requests) = ipc::channel().ok()?;
    let tee = Arc::new(Mutex::new(Tee {
        source: Some(source),
        source_reply: Some(source_reply),
        branches: Default::default(),
        awaiting_chunk: false,
        terminal: None,
    }));
    for (index, requests) in [network_requests, worker_requests].into_iter().enumerate() {
        let route = BranchRoute {
            tee: tee.clone(),
            index,
        };
        ROUTER.add_typed_route(requests, Box::new(move |message| route.receive(message)));
    }
    let route = SourceRoute(tee);
    ROUTER.add_typed_route(
        source_responses,
        Box::new(move |message| route.receive(message)),
    );
    Some([network, worker].map(|sender| RequestBody::new(sender, BodySource::Null, body.len())))
}
