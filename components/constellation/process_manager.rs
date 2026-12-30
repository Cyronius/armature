/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::process::Child;

use crossbeam_channel::{Receiver, Select};
use log::{debug, warn};
use net_traits::pub_domains::StoragePartition;
use profile_traits::mem::{ProfilerChan, ProfilerMsg};
use servo_base::generic_channel::SendError;
use servo_base::id::ScriptEventLoopId;

pub enum Process {
    Unsandboxed(Child),
    Sandboxed(u32),
}

impl Process {
    fn pid(&self) -> u32 {
        match self {
            Self::Unsandboxed(child) => child.id(),
            Self::Sandboxed(pid) => *pid,
        }
    }

    fn end(&mut self) {
        match self {
            Self::Unsandboxed(child) => {
                if let Err(error) = child.kill() {
                    warn!("Could not end a page process: {error}");
                }
            },
            Self::Sandboxed(_pid) => warn!("Cannot end a sandboxed process yet."),
        }
    }

    /// Wait for the end of the process, and say how it ended if the system tells.
    fn wait(&mut self) -> Option<String> {
        match self {
            Self::Unsandboxed(child) => child.wait().ok().map(|status| status.to_string()),
            Self::Sandboxed(_pid) => {
                // TODO: use nix::waitpid() on supported platforms.
                warn!("wait() is not yet implemented for sandboxed processes.");
                None
            },
        }
    }
}

/// What stops working when a process ends.
pub(crate) enum ProcessOwner {
    /// The event loop, and whether it is of a privacy window.
    EventLoop(ScriptEventLoopId, bool),
    ServiceWorkers(StoragePartition, bool),
}

type ProcessReceiver = Receiver<Result<(), SendError>>;

pub(crate) struct ProcessManager {
    processes: Vec<(Process, ProcessReceiver, ProcessOwner)>,
    mem_profiler_chan: ProfilerChan,
}

impl ProcessManager {
    pub fn new(mem_profiler_chan: ProfilerChan) -> Self {
        Self {
            processes: vec![],
            mem_profiler_chan,
        }
    }

    pub fn add(&mut self, receiver: ProcessReceiver, process: Process, owner: ProcessOwner) {
        debug!("Adding process pid={}", process.pid());
        self.processes.push((process, receiver, owner));
    }

    /// End the process of an event loop. It is removed when its lifeline closes.
    pub fn end(&mut self, id: ScriptEventLoopId) {
        for (process, _, owner) in &mut self.processes {
            if matches!(owner, ProcessOwner::EventLoop(owner, _) if *owner == id) {
                process.end();
            }
        }
    }

    pub fn register<'a>(&'a self, select: &mut Select<'a>) {
        for (_, receiver, _) in &self.processes {
            select.recv(receiver);
        }
    }

    pub fn receiver_at(&self, index: usize) -> &ProcessReceiver {
        let (_, receiver, _) = &self.processes[index];
        receiver
    }

    #[servo_tracing::instrument(skip_all)]
    pub fn remove(&mut self, index: usize) -> (ProcessOwner, Option<String>) {
        let (mut process, _, owner) = self.processes.swap_remove(index);
        debug!("Removing process pid={}", process.pid());
        // Unregister this process system memory profiler
        self.mem_profiler_chan
            .send(ProfilerMsg::UnregisterReporter(format!(
                "system-content-{}",
                process.pid()
            )));
        (owner, process.wait())
    }
}
