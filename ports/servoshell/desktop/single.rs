/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! One running copy for each profile folder. A second start hands its address to the first one.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use winit::event_loop::EventLoopProxy;

use super::event_loop::AppEvent;

const LOCK: &str = "armature.lock";
const ADDRESS: &str = "armature-running.json";
/// How long a second start waits for the first copy, which can still be starting or closing.
const PATIENCE: Duration = Duration::from_secs(10);

/// Another copy uses the profile and did not answer, so this one must not write to it.
pub(crate) static PROFILE_IN_USE: AtomicBool = AtomicBool::new(false);

/// What a second start asked for.
#[derive(Debug)]
pub(crate) struct OpenRequest {
    pub(crate) url: Option<String>,
    pub(crate) privacy: bool,
    /// Told once the request is taken, so that the second copy can end.
    pub(crate) taken: mpsc::Sender<()>,
}

/// Holds the profile for this copy until it is dropped.
pub(crate) struct Owner {
    _lock: File,
    listener: Option<(TcpListener, String)>,
}

pub(crate) enum Claim {
    Own(Option<Owner>),
    HandedOver,
}

pub(crate) fn claim(folder: &Path, url: Option<&str>, privacy: bool) -> Claim {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(folder.join(LOCK));
    let Ok(lock) = lock else {
        return Claim::Own(None);
    };
    let started = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Claim::Own(Some(Owner::new(folder, lock))),
            Err(TryLockError::WouldBlock) => {},
            Err(TryLockError::Error(error)) => {
                log::warn!("Could not lock the profile: {error}");
                return Claim::Own(None);
            },
        }
        if hand_over(folder, url, privacy).is_some() {
            return Claim::HandedOver;
        }
        if started.elapsed() > PATIENCE {
            PROFILE_IN_USE.store(true, Ordering::Relaxed);
            return Claim::Own(None);
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn program() -> Option<String> {
    Some(std::env::current_exe().ok()?.display().to_string())
}

fn hand_over(folder: &Path, url: Option<&str>, privacy: bool) -> Option<()> {
    let running: Value = serde_json::from_slice(&std::fs::read(folder.join(ADDRESS)).ok()?).ok()?;
    // Another program built on this shell can share the folder, and must not get our pages.
    if running["program"].as_str() != program().as_deref() {
        return None;
    }
    let port = u16::try_from(running["port"].as_u64()?).ok()?;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(500)).ok()?;
    stream.set_read_timeout(Some(PATIENCE)).ok()?;
    let request = json!({"token": running["token"], "url": url, "privacy": privacy});
    writeln!(stream, "{request}").ok()?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer).ok()?;
    (answer.trim() == "ok").then_some(())
}

impl Owner {
    fn new(folder: &Path, lock: File) -> Self {
        let listen = || -> std::io::Result<(TcpListener, String)> {
            // Only this computer can reach the port, and only who can read the profile has the token.
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let token = format!("{:032x}", rand::random::<u128>());
            let mut file = tempfile::NamedTempFile::new_in(folder)?;
            let port = listener.local_addr()?.port();
            serde_json::to_writer(
                &mut file,
                &json!({"port": port, "token": token, "program": program()}),
            )?;
            file.persist(folder.join(ADDRESS))?;
            Ok((listener, token))
        };
        let listener = listen()
            .inspect_err(|error| log::warn!("A second start cannot reach this copy: {error}"))
            .ok();
        Self {
            _lock: lock,
            listener,
        }
    }

    /// Pass what a second start asks for to the event loop.
    pub(crate) fn listen(&mut self, proxy: EventLoopProxy<AppEvent>) {
        let Some((listener, token)) = self.listener.take() else {
            return;
        };
        let thread = std::thread::Builder::new().name("Armature single copy".into());
        let _ = thread.spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = serve(stream, &token, &proxy);
            }
        });
    }
}

fn serve(mut stream: TcpStream, token: &str, proxy: &EventLoopProxy<AppEvent>) -> Option<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut line = String::new();
    BufReader::new((&stream).take(64 * 1024))
        .read_line(&mut line)
        .ok()?;
    let (url, privacy) = read_request(&line, token)?;
    let (taken, answer) = mpsc::channel();
    let request = OpenRequest {
        url,
        privacy,
        taken,
    };
    proxy.send_event(AppEvent::Open(request)).ok()?;
    answer.recv_timeout(PATIENCE).ok()?;
    writeln!(stream, "ok").ok()
}

/// A web page can reach the port too, so only a request with the token counts.
fn read_request(line: &str, token: &str) -> Option<(Option<String>, bool)> {
    let request: Value = serde_json::from_str(line).ok()?;
    if request["token"].as_str() != Some(token) {
        return None;
    }
    Some((
        request["url"].as_str().map(str::to_owned),
        request["privacy"] == true,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_requests_with_the_token() {
        let line = r#"{"token":"abc","url":"https://example.org/","privacy":false}"#;
        assert_eq!(
            read_request(line, "abc"),
            Some((Some("https://example.org/".to_owned()), false))
        );
        assert_eq!(read_request(line, "abd"), None);
        assert_eq!(read_request("GET / HTTP/1.1", "abc"), None);
        assert_eq!(
            read_request(r#"{"token":"abc","url":null,"privacy":true}"#, "abc"),
            Some((None, true))
        );
    }

    #[test]
    fn a_held_profile_is_not_claimed_twice() {
        let folder = tempfile::tempdir().unwrap();
        let Claim::Own(Some(owner)) = claim(folder.path(), None, false) else {
            panic!("a free profile is claimed");
        };
        let lock = File::open(folder.path().join(LOCK)).unwrap();
        assert!(matches!(lock.try_lock(), Err(TryLockError::WouldBlock)));
        drop(owner);
        assert!(lock.try_lock().is_ok());
    }
}
