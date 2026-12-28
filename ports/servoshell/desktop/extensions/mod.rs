/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Runs browser extensions. This side decides what an extension may do.
//!
//! See `docs/armature/webextensions.md`. Without an extension, this does no work.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};
use servo::protocol_handler::ProtocolRegistry;
use servo::user_contents::{DocumentFilter, UserScriptDocument, UserScriptSource, UserStyleSheet};
use servo::{
    ConsoleLogLevel, EventLoopWaker, UserContentManager, UserScript, WebView, WebViewBuilder,
    WebViewDelegate, WebViewId,
};
use url::Url;
use uuid::Uuid;
use webextensions::{Extension, LoadError};

use self::protocol::{ExtensionProtocol, Files, Installed, SCHEME};
use self::storage::Storage;
use crate::running_app_state::RunningAppState;
use crate::window::ServoShellWindow;

mod protocol;
mod storage;

const BRIDGE: &str = include_str!("bridge.js");
/// How long a background page stays open without work.
const BACKGROUND_IDLE: Duration = Duration::from_secs(30);
const SAVE_DELAY: Duration = Duration::from_secs(1);
const SHORTEST_PERIOD_IN_MINUTES: f64 = 0.5;

/// What a call of an extension gives: nothing yet, a result, or an error for its script.
type Answer = Option<Result<Value, String>>;

/// What the engine reports. It waits for the next turn of the event loop.
pub(crate) enum Incoming {
    Message(WebViewId, UserScriptSource, String),
    DocumentClosed(UserScriptDocument),
    WebViewClosed(WebViewId),
}

pub(crate) struct ExtensionHost {
    this: Weak<ExtensionHost>,
    incoming: RefCell<VecDeque<Incoming>>,
    /// For the windows that extensions work in. Privacy windows have another one.
    manager: Rc<UserContentManager>,
    files: Arc<Files>,
    running: RefCell<BTreeMap<Key, Rc<Running>>>,
    last_key: Cell<Key>,
    /// Scripts talk to the host from more than one extension in one document.
    documents: RefCell<HashMap<End, Document>>,
    requests: RefCell<HashMap<u64, Request>>,
    ports: RefCell<HashMap<String, Port>>,
    last_request: Cell<u64>,
    profile: Option<PathBuf>,
    /// The results of `browser.test`, which exists only while WebDriver controls the browser.
    tests: Option<RefCell<Tests>>,
    save_at: Cell<Option<Instant>>,
    clock: Clock,
}

/// Tells the loaded extensions apart, also when one is loaded again.
type Key = u64;

/// The scripts of one extension in one document.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct End {
    document: UserScriptDocument,
    extension: Key,
    /// A page of the extension itself, and not a script in a page of the web.
    is_trusted: bool,
}

/// An extension that is loaded.
struct Running {
    key: Key,
    installed: Arc<Installed>,
    scripts: Vec<Rc<UserScript>>,
    stylesheets: Vec<Rc<UserStyleSheet>>,
    storage: RefCell<Storage>,
    alarms: RefCell<BTreeMap<String, Alarm>>,
    background: RefCell<Background>,
}

struct Document {
    webview: WebViewId,
    sender: Value,
    listens: HashSet<String>,
}

/// A message that waits for an answer.
struct Request {
    from: End,
    id: Value,
    waits_for: HashSet<End>,
    waits_for_background: bool,
}

struct Port {
    opener: End,
    /// Nothing while the background page starts.
    other: Option<End>,
}

#[derive(Default)]
struct Background {
    /// The window lends its rendering context, so the page cannot live longer than the window.
    view: Option<(WebView, Weak<ServoShellWindow>)>,
    document: Option<End>,
    /// The events that the page listened to when it last ran, or nothing before its first run.
    listens: Option<HashSet<String>>,
    waiting: Vec<Value>,
    last_used: Option<Instant>,
}

struct Alarm {
    /// In milliseconds since 1970
    time: f64,
    period_in_minutes: Option<f64>,
}

impl Alarm {
    fn to_json(&self, name: &str) -> Value {
        let mut alarm = json!({ "name": name, "scheduledTime": self.time });
        if let Some(period) = self.period_in_minutes {
            alarm["periodInMinutes"] = json!(period);
        }
        alarm
    }
}

fn now_in_milliseconds() -> f64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0.0, |time| time.as_secs_f64() * 1000.0)
}

/// Wakes the event loop at a time. Its thread starts at the first use.
struct Clock {
    waker: Box<dyn EventLoopWaker>,
    sender: RefCell<Option<Sender<Instant>>>,
}

impl Clock {
    fn wake_at(&self, time: Instant) {
        let mut sender = self.sender.borrow_mut();
        let sender = sender.get_or_insert_with(|| {
            let (sender, receiver) = mpsc::channel::<Instant>();
            let waker = self.waker.clone_box();
            let run = move || {
                let mut next: Option<Instant> = None;
                loop {
                    let received = match next {
                        Some(next) => {
                            receiver.recv_timeout(next.saturating_duration_since(Instant::now()))
                        },
                        None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    };
                    match received {
                        Ok(time) => next = Some(next.map_or(time, |next| next.min(time))),
                        Err(RecvTimeoutError::Timeout) => {
                            next = None;
                            waker.wake();
                        },
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            };
            thread::Builder::new()
                .name("ExtensionClock".into())
                .spawn(run)
                .expect("Thread spawning failed");
            sender
        });
        let _ = sender.send(time);
    }
}

/// The part that must exist before the engine starts, as the engine then takes the protocols.
#[derive(Default)]
pub(crate) struct ExtensionFiles(Arc<Files>);

impl ExtensionFiles {
    pub(crate) fn register(&self, registry: &mut ProtocolRegistry) {
        let _ = registry.register(SCHEME, ExtensionProtocol(self.0.clone()));
    }

    /// `profile` is the folder that keeps the data of the extensions, if anything is kept.
    pub(crate) fn host(
        self,
        manager: Rc<UserContentManager>,
        waker: Box<dyn EventLoopWaker>,
        profile: Option<PathBuf>,
        is_testing: bool,
    ) -> Rc<ExtensionHost> {
        let host = Rc::new_cyclic(|this| ExtensionHost {
            this: this.clone(),
            running: Default::default(),
            last_key: Default::default(),
            manager,
            files: self.0,
            incoming: Default::default(),
            documents: Default::default(),
            requests: Default::default(),
            ports: Default::default(),
            last_request: Default::default(),
            save_at: Default::default(),
            profile,
            tests: is_testing.then(Default::default),
            clock: Clock {
                waker,
                sender: Default::default(),
            },
        });
        if is_testing {
            host.add_test_page_script();
        }
        host
    }
}

fn locale() -> String {
    let preference = servo::pref!(intl_locale_override);
    if preference.is_empty() {
        sys_locale::get_locale().unwrap_or_else(|| "en-US".into())
    } else {
        preference
    }
}

/// Give the scripts and style sheets of an extension to the engine.
fn read_contents(
    installed: &Installed,
    is_testing: bool,
) -> (Vec<Rc<UserScript>>, Vec<Rc<UserStyleSheet>>) {
    let (mut all_scripts, mut stylesheets) = (Vec::new(), Vec::new());
    let extension = &installed.extension;
    let manifest = &extension.manifest;
    let bridge = |is_trusted: bool| {
        let config = json!({
            "id": extension.id,
            "base": installed.base(),
            "manifest": manifest.json,
            "messages": extension.messages.texts(),
            "locale": locale(),
            "permissions": manifest.permissions,
            "platform": platform(),
            "trusted": is_trusted,
            "testing": is_testing,
        });
        UserScript::from(format!("({BRIDGE})({config}, armaturePort);")).with_port()
    };

    let own_pages = DocumentFilter {
        matches: vec![
            format!("{}*", installed.base())
                .parse()
                .expect("The place is a valid host"),
        ],
        all_frames: true,
        ..Default::default()
    };
    all_scripts.push(Rc::new(bridge(true).for_documents(own_pages)));

    for entry in &manifest.content_scripts {
        for file in &entry.css {
            match (
                extension.read_text(file),
                Url::parse(&installed.base()).and_then(|base| base.join(file)),
            ) {
                (Ok(rules), Ok(url)) => {
                    let rules = extension.messages.localize_text(&rules);
                    let sheet = UserStyleSheet::new(rules, url)
                        .as_author()
                        .for_documents(entry.filter.clone());
                    stylesheets.push(Rc::new(sheet));
                },
                _ => log::error!("{}: {file} does not open", manifest.name),
            }
        }
        if entry.js.is_empty() {
            continue;
        }
        // The bridge does nothing when an earlier entry brought it to the same document.
        let bridge = bridge(false);
        let bridge = UserScript::from(format!(
            "if (!globalThis.browser) {{ {} }}",
            bridge.script()
        ));
        let mut scripts = vec![bridge.with_port()];
        for file in &entry.js {
            match extension.read_text(file) {
                Ok(script) => {
                    let name = format!("{}{file}", installed.base());
                    scripts.push(UserScript::new(script, Some(PathBuf::from(name))));
                },
                Err(error) => {
                    log::error!("{}: {file} does not open: {error}", manifest.name)
                },
            }
        }
        for script in scripts {
            let script = script
                .in_isolated_world(extension.id.clone())
                .for_documents(entry.filter.clone())
                .at(entry.run_at);
            all_scripts.push(Rc::new(script));
        }
    }
    (all_scripts, stylesheets)
}

fn platform() -> Value {
    let os = match std::env::consts::OS {
        "windows" => "win",
        "macos" => "mac",
        os => os,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x86-64",
        "x86" => "x86-32",
        "aarch64" => "arm64",
        arch => arch,
    };
    json!({ "os": os, "arch": arch })
}

impl ExtensionHost {
    pub(crate) fn user_content_manager(&self) -> Rc<UserContentManager> {
        self.manager.clone()
    }

    fn all(&self) -> Vec<Rc<Running>> {
        self.running.borrow().values().cloned().collect()
    }

    fn running(&self, key: Key) -> Option<Rc<Running>> {
        self.running.borrow().get(&key).cloned()
    }

    /// Load the extension in a folder and return its id.
    pub(crate) fn install(
        &self,
        state: &Rc<RunningAppState>,
        folder: &Path,
    ) -> Result<String, LoadError> {
        // A page of an earlier test does not get the results of this extension.
        if let Some(tests) = &self.tests {
            *tests.borrow_mut() = Tests::default();
        }
        let locale = locale();
        let mut extension = Extension::load_folder(folder, &locale)?;
        let id = extension.id.clone();
        if self
            .all()
            .iter()
            .any(|other| other.installed.extension.id == id)
        {
            return Err(LoadError(format!("The extension {id} is loaded already")));
        }
        for warning in &extension.warnings {
            log::warn!("{}: {warning}", extension.manifest.name);
        }
        let place = Uuid::new_v4().to_string();
        for (name, text) in [
            ("@@extension_id", place.as_str()),
            ("@@ui_locale", &locale.replace('-', "_")),
            ("@@bidi_dir", "ltr"),
            ("@@bidi_reversed_dir", "rtl"),
            ("@@bidi_start_edge", "left"),
            ("@@bidi_end_edge", "right"),
        ] {
            extension.messages.add_predefined(name, text);
        }

        // The id can contain characters that a folder name cannot.
        let name = Uuid::new_v5(&Uuid::NAMESPACE_URL, id.as_bytes()).to_string();
        let data = self
            .profile
            .as_ref()
            .map(|profile| profile.join("extensions").join(name));
        let is_unlimited = extension.manifest.permissions.contains("unlimitedStorage");
        let installed = Arc::new(Installed { place, extension });
        let (scripts, stylesheets) = read_contents(&installed, self.tests.is_some());
        for script in &scripts {
            self.manager.add_script(script.clone());
        }
        for stylesheet in &stylesheets {
            self.manager.add_stylesheet(stylesheet.clone());
        }
        self.files.add(installed.clone());

        self.last_key.set(self.last_key.get() + 1);
        let running = Rc::new(Running {
            key: self.last_key.get(),
            installed,
            scripts,
            stylesheets,
            storage: RefCell::new(Storage::open(data, is_unlimited)),
            alarms: Default::default(),
            background: Default::default(),
        });
        self.running
            .borrow_mut()
            .insert(running.key, running.clone());
        self.start_extension(state, &running);
        Ok(id)
    }

    /// Remove an extension and its data. Returns whether it was there.
    pub(crate) fn uninstall(&self, id: &str) -> bool {
        let known = self
            .all()
            .into_iter()
            .find(|running| running.installed.extension.id == id);
        let Some(running) = known else {
            return false;
        };
        self.close_background(&running);
        self.running.borrow_mut().remove(&running.key);
        self.files.remove(&running.installed);
        for script in &running.scripts {
            self.manager.remove_script(script.clone());
        }
        for stylesheet in &running.stylesheets {
            self.manager.remove_stylesheet(stylesheet.clone());
        }
        self.forget_where(|end| end.extension == running.key);
        running.storage.borrow_mut().delete();
        true
    }

    /// The scripts that a message comes from, from what the engine says about it.
    fn sending_end(&self, source: &UserScriptSource) -> Option<End> {
        self.running
            .borrow()
            .values()
            .find(|running| match &source.world {
                Some(world) => *world == running.installed.extension.id,
                None => format!("{}/", source.origin) == running.installed.base(),
            })
            .map(|running| End {
                document: source.document,
                extension: running.key,
                is_trusted: source.world.is_none(),
            })
    }

    fn send(&self, to: End, message: &Value) {
        let world = match self.running(to.extension) {
            Some(running) if !to.is_trusted => Some(running.installed.extension.id.clone()),
            Some(_) => None,
            None => return,
        };
        self.manager
            .post_message(to.document, world, message.to_string());
    }

    pub(crate) fn queue(&self, incoming: Incoming) {
        self.incoming.borrow_mut().push_back(incoming);
    }

    fn receive_all(&self, state: &Rc<RunningAppState>) {
        loop {
            let Some(incoming) = self.incoming.borrow_mut().pop_front() else {
                return;
            };
            match incoming {
                Incoming::Message(webview, source, message) => {
                    self.receive(state, webview, source, &message)
                },
                Incoming::DocumentClosed(document) => {
                    self.forget_where(|end| end.document == document);
                },
                Incoming::WebViewClosed(webview) => {
                    let documents = self.documents.borrow();
                    let ends: HashSet<End> = documents
                        .iter()
                        .filter(|(_, document)| document.webview == webview)
                        .map(|(end, _)| *end)
                        .collect();
                    drop(documents);
                    self.forget_where(|end| ends.contains(&end));
                },
            }
        }
    }

    /// Handle a message from the port of a script.
    fn receive(
        &self,
        state: &Rc<RunningAppState>,
        webview: WebViewId,
        source: UserScriptSource,
        message: &str,
    ) {
        let Ok(mut message) = serde_json::from_str::<Value>(message) else {
            return;
        };
        let Some(from) = self.sending_end(&source) else {
            if message["listen"] == "test.onTestFinished" {
                self.send_tests_to(source.document);
            }
            return;
        };
        let Some(extension) = self.running(from.extension) else {
            return;
        };
        let extension = &*extension;
        self.documents.borrow_mut().entry(from).or_insert_with(|| {
            let mut sender = json!({
                "id": extension.installed.extension.id,
                "url": source.url.as_str(),
                "origin": source.origin,
            });
            if source.is_top_level {
                sender["frameId"] = json!(0);
            }
            Document {
                webview,
                sender,
                listens: HashSet::new(),
            }
        });
        self.note_use_of_background(extension, webview);

        if let Some(event) = message["listen"].as_str() {
            self.listen(extension, from, event);
        } else if message["ready"] == true {
            self.background_is_ready(extension, from);
        } else if let Some(name) = message["call"].as_str().map(str::to_owned) {
            let id = message["id"].take();
            let args = match message["args"].take() {
                Value::Array(args) => args,
                _ => Vec::new(),
            };
            if let Some(result) = self.call(state, from, &id, &name, args) {
                // Without a result, a function of an extension gives `undefined`.
                if result == Ok(Value::Null) {
                    self.send(from, &json!({ "id": id }));
                } else {
                    self.finish_call(from, &id, result);
                }
            }
        } else if let Some(request) = message["answer"].as_u64() {
            self.receive_answer(from, request, message);
        } else if let Some(port) = message["connect"].as_str() {
            self.connect(state, from, port.to_owned(), message["name"].clone());
        } else if let Some(port) = message["port"].as_str() {
            if let Some(other) = self.other_end(port, from) {
                self.send(other, &json!({ "port": port, "data": message["data"] }));
            }
        } else if let Some(port) = message["disconnect"].as_str() {
            let other = self.other_end(port, from);
            if self
                .ports
                .borrow()
                .get(port)
                .is_some_and(|known| known.opener == from || known.other == Some(from))
            {
                self.ports.borrow_mut().remove(port);
            }
            if let Some(other) = other {
                self.send(other, &json!({ "disconnected": port }));
            }
        }
    }

    fn finish_call(&self, to: End, id: &Value, result: Result<Value, String>) {
        let mut reply = json!({ "id": id });
        match result {
            Ok(value) => reply["result"] = value,
            Err(error) => reply["error"] = json!(error),
        }
        self.send(to, &reply);
    }

    fn call(
        &self,
        state: &Rc<RunningAppState>,
        from: End,
        id: &Value,
        name: &str,
        mut args: Vec<Value>,
    ) -> Answer {
        let extension = &*self.running(from.extension)?;
        let is_trusted = from.is_trusted;
        let permissions = &extension.installed.extension.manifest.permissions;
        let (group, function) = name.split_once('.').unwrap_or_default();
        let mut next = || {
            if args.is_empty() {
                Value::Null
            } else {
                args.remove(0)
            }
        };
        match group {
            "runtime" if function == "sendMessage" => {
                let sent = self.send_message(state, extension, from, id, next());
                (!sent).then(|| {
                    Err("Could not establish connection. Receiving end does not exist.".into())
                })
            },
            "storage" if permissions.contains("storage") => {
                let area = next();
                let area = area.as_str().unwrap_or_default();
                Some(self.call_storage(state, extension, is_trusted, function, area, next()))
            },
            "alarms" if permissions.contains("alarms") && is_trusted => {
                let name = next();
                let name = name.as_str().unwrap_or_default();
                Some(self.call_alarms(extension, function, name, &next()))
            },
            "test" if is_trusted => {
                self.add_test(function, next());
                Some(Ok(Value::Null))
            },
            _ => Some(Err(format!("This extension has no permission for {name}"))),
        }
    }

    fn call_storage(
        &self,
        state: &Rc<RunningAppState>,
        extension: &Running,
        is_trusted: bool,
        function: &str,
        area: &str,
        argument: Value,
    ) -> Result<Value, String> {
        let mut storage = extension.storage.borrow_mut();
        if area == "session" && !is_trusted && !storage.is_session_open {
            return Err("Access to storage is not allowed from this context.".into());
        }
        let changes = match function {
            "get" => return storage.get(area, &argument),
            "getKeys" => return storage.keys(area),
            "getBytesInUse" => return storage.bytes(area, &argument),
            "setAccessLevel" if is_trusted => {
                if area == "session" {
                    storage.is_session_open = argument == "TRUSTED_AND_UNTRUSTED_CONTEXTS";
                }
                return Ok(Value::Null);
            },
            "set" => {
                let Value::Object(items) = argument else {
                    return Err("The items must be an object".into());
                };
                storage.set(area, items)?
            },
            "remove" if !argument.is_null() => storage.remove(area, &argument)?,
            "clear" => storage.remove(area, &Value::Null)?,
            _ => return Err("This function does not exist".into()),
        };
        if storage.is_dirty() && self.save_at.get().is_none() {
            let time = Instant::now() + SAVE_DELAY;
            self.save_at.set(Some(time));
            self.clock.wake_at(time);
        }
        let is_for_all = area != "session" || storage.is_session_open;
        drop(storage);
        if changes
            .as_object()
            .is_some_and(|changes| !changes.is_empty())
        {
            let args = json!([changes, area]);
            self.fire(state, extension, "storage.onChanged", args, is_for_all);
        }
        Ok(Value::Null)
    }

    fn call_alarms(
        &self,
        extension: &Running,
        function: &str,
        name: &str,
        info: &Value,
    ) -> Result<Value, String> {
        let mut alarms = extension.alarms.borrow_mut();
        let has_name = alarms.contains_key(name);
        match function {
            "create" => {
                // The bridge keeps this name only when another one came in front.
                if !info["name"].is_null() {
                    return Err("Give the name of the alarm only once".into());
                }
                let number = |key: &str| info[key].as_f64();
                let period =
                    number("periodInMinutes").map(|period| period.max(SHORTEST_PERIOD_IN_MINUTES));
                let delay = number("delayInMinutes").or(period).unwrap_or(0.0);
                let time =
                    number("when").unwrap_or_else(|| now_in_milliseconds() + delay * 60_000.0);
                let alarm = Alarm {
                    time,
                    period_in_minutes: period,
                };
                self.wait_for_alarm(&alarm);
                alarms.insert(name.to_owned(), alarm);
                Ok(Value::Null)
            },
            "get" => Ok(alarms
                .get(name)
                .map_or(Value::Null, |alarm| alarm.to_json(name))),
            "getAll" => Ok(alarms
                .iter()
                .map(|(name, alarm)| alarm.to_json(name))
                .collect()),
            "clear" => {
                alarms.remove(name);
                Ok(json!(has_name))
            },
            "clearAll" => {
                alarms.clear();
                Ok(Value::Null)
            },
            _ => Err("This function does not exist".into()),
        }
    }

    fn wait_for_alarm(&self, alarm: &Alarm) {
        // A longer wait is only checked again, so that the sum cannot overflow.
        let wait = (alarm.time - now_in_milliseconds()).clamp(0.0, 86_400_000.0);
        self.clock
            .wake_at(Instant::now() + Duration::from_secs_f64(wait / 1000.0));
    }

    // Events

    fn listen(&self, extension: &Running, from: End, event: &str) {
        if let Some(document) = self.documents.borrow_mut().get_mut(&from) {
            document.listens.insert(event.to_owned());
        }
        let mut background = extension.background.borrow_mut();
        if background.document == Some(from) {
            background
                .listens
                .get_or_insert_default()
                .insert(event.to_owned());
        }
    }

    /// The documents of an extension that listen to an event.
    fn listeners(&self, extension: &Running, event: &str, is_for_all: bool) -> HashSet<End> {
        self.documents
            .borrow()
            .iter()
            .filter(|(end, document)| {
                end.extension == extension.key &&
                    (is_for_all || end.is_trusted) &&
                    document.listens.contains(event)
            })
            .map(|(id, _)| *id)
            .collect()
    }

    fn fire(
        &self,
        state: &Rc<RunningAppState>,
        extension: &Running,
        event: &str,
        args: Value,
        is_for_all: bool,
    ) {
        let message = json!({ "event": event, "args": args });
        for document in self.listeners(extension, event, is_for_all) {
            self.send(document, &message);
        }
        self.give_to_sleeping_background(state, extension, event, message);
    }

    // Messages between the documents of an extension

    /// Returns whether anything can receive the message.
    fn send_message(
        &self,
        state: &Rc<RunningAppState>,
        extension: &Running,
        from: End,
        id: &Value,
        data: Value,
    ) -> bool {
        const EVENT: &str = "runtime.onMessage";
        self.last_request.set(self.last_request.get() + 1);
        let request = self.last_request.get();
        let sender = self.documents.borrow()[&from].sender.clone();
        let message = json!({ "request": request, "data": data, "sender": sender });

        let mut receivers = self.listeners(extension, EVENT, false);
        receivers.remove(&from);
        for receiver in &receivers {
            self.send(*receiver, &message);
        }
        let waits_for_background =
            self.give_to_sleeping_background(state, extension, EVENT, message);
        if receivers.is_empty() && !waits_for_background {
            return false;
        }
        self.requests.borrow_mut().insert(
            request,
            Request {
                from,
                id: id.clone(),
                waits_for: receivers,
                waits_for_background,
            },
        );
        true
    }

    fn receive_answer(&self, from: End, request: u64, mut message: Value) {
        let mut requests = self.requests.borrow_mut();
        let Some(waiting) = requests.get_mut(&request) else {
            return;
        };
        if !waiting.waits_for.remove(&from) {
            return;
        }
        let is_last = waiting.waits_for.is_empty() && !waiting.waits_for_background;
        let has_answer = message["none"] != true;
        if !has_answer && !is_last {
            return;
        }
        let Some(waiting) = requests.remove(&request) else {
            return;
        };
        drop(requests);
        if let Some(error) = message["error"].as_str() {
            self.finish_call(waiting.from, &waiting.id, Err(error.to_owned()));
        } else if has_answer && let Some(value) = message.get_mut("value") {
            self.finish_call(waiting.from, &waiting.id, Ok(value.take()));
        } else {
            self.send(waiting.from, &json!({ "id": waiting.id }));
        }
    }

    // Ports between the documents of an extension

    fn connect(&self, state: &Rc<RunningAppState>, from: End, port: String, name: Value) {
        const EVENT: &str = "runtime.onConnect";
        let Some(extension) = self.running(from.extension) else {
            return;
        };
        let extension = &*extension;
        let sender = self.documents.borrow()[&from].sender.clone();
        if self.ports.borrow().contains_key(&port) {
            return;
        }
        let message = json!({ "connected": port, "name": name, "sender": sender });
        let mut receivers = self.listeners(extension, EVENT, false);
        receivers.remove(&from);
        // One page gets the port, and the background page comes first.
        let background = extension.background.borrow().document;
        let other = background
            .filter(|background| receivers.contains(background))
            .or_else(|| receivers.into_iter().next());
        let has_other = other.is_some() ||
            self.give_to_sleeping_background(state, extension, EVENT, message.clone());
        if !has_other {
            let error = "Could not establish connection. Receiving end does not exist.";
            self.send(from, &json!({ "disconnected": port, "error": error }));
            return;
        }
        self.ports.borrow_mut().insert(
            port,
            Port {
                opener: from,
                other,
            },
        );
        if let Some(other) = other {
            self.send(other, &message);
        }
    }

    fn other_end(&self, port: &str, from: End) -> Option<End> {
        let ports = self.ports.borrow();
        let port = ports.get(port)?;
        if port.opener == from {
            port.other
        } else {
            (port.other == Some(from)).then_some(port.opener)
        }
    }

    // The background page

    /// Keep an event for a background page that does not run, and start the page.
    fn give_to_sleeping_background(
        &self,
        state: &Rc<RunningAppState>,
        extension: &Running,
        event: &str,
        message: Value,
    ) -> bool {
        if extension.installed.background_url().is_none() {
            return false;
        }
        let mut background = extension.background.borrow_mut();
        let is_wanted = background
            .listens
            .as_ref()
            .is_none_or(|listens| listens.contains(event));
        if background.document.is_some() || !is_wanted {
            return false;
        }
        background.waiting.push(message);
        let must_start = background.view.is_none();
        drop(background);
        if must_start {
            self.start_background(state, extension);
        }
        true
    }

    fn start_background(&self, state: &Rc<RunningAppState>, extension: &Running) {
        let Some(url) = extension.installed.background_url() else {
            return;
        };
        let window = state
            .windows()
            .iter()
            .find(|window| !window.is_privacy())
            .cloned();
        // Without a window, the events wait for the next one.
        let Some(window) = window else {
            return;
        };
        let _ = self
            .files
            .opening
            .lock()
            .map(|mut opening| opening.insert(url.to_string()));
        let delegate = BackgroundDelegate {
            extensions: self.this.clone(),
        };
        let view = WebViewBuilder::new(state.servo(), window.platform_window().rendering_context())
            .url(url)
            .hidden_from_devtools(true)
            .user_content_manager(self.manager.clone())
            .delegate(Rc::new(delegate))
            .build();
        let mut background = extension.background.borrow_mut();
        background.view = Some((view, Rc::downgrade(&window)));
        background.last_used = Some(Instant::now());
        self.clock.wake_at(Instant::now() + BACKGROUND_IDLE);
    }

    fn note_use_of_background(&self, extension: &Running, webview: WebViewId) {
        let mut background = extension.background.borrow_mut();
        let is_background = |(view, _): &(WebView, _)| view.id() == webview;
        if background.view.as_ref().is_some_and(is_background) {
            background.last_used = Some(Instant::now());
        }
    }

    /// The page has loaded, so its listeners are known. Give it what waited for it.
    fn background_is_ready(&self, extension: &Running, from: End) {
        let webview = self.documents.borrow()[&from].webview;
        let waiting = {
            let mut background = extension.background.borrow_mut();
            let is_background = |(view, _): &(WebView, _)| view.id() == webview;
            if background.document.is_some() || !background.view.as_ref().is_some_and(is_background)
            {
                return;
            }
            background.document = Some(from);
            background.listens = Some(self.documents.borrow()[&from].listens.clone());
            std::mem::take(&mut background.waiting)
        };
        for message in waiting {
            if let Some(request) = message["request"].as_u64() &&
                let Some(request) = self.requests.borrow_mut().get_mut(&request)
            {
                request.waits_for_background = false;
                request.waits_for.insert(from);
            } else if let Some(port) = message["connected"].as_str() &&
                let Some(port) = self.ports.borrow_mut().get_mut(port)
            {
                port.other = Some(from);
            }
            self.send(from, &message);
        }
    }

    /// Whether something still needs the background page.
    fn is_background_busy(&self, extension: &Running) -> bool {
        let Some(document) = extension.background.borrow().document else {
            return false;
        };
        let ports = self.ports.borrow();
        let requests = self.requests.borrow();
        ports
            .values()
            .any(|port| port.opener == document || port.other == Some(document)) ||
            requests
                .values()
                .any(|request| request.from == document || request.waits_for.contains(&document))
    }

    fn close_background(&self, extension: &Running) {
        let (view, document) = {
            let mut background = extension.background.borrow_mut();
            (background.view.take(), background.document.take())
        };
        if let Some(document) = document {
            self.forget_where(|end| end == document);
        }
        drop(view);
    }

    // The course of time

    /// The documents are gone, so end everything that they take part in.
    fn forget_where(&self, is_gone: impl Fn(End) -> bool) {
        self.documents.borrow_mut().retain(|end, _| !is_gone(*end));
        for extension in self.all() {
            let mut background = extension.background.borrow_mut();
            if background.document.is_some_and(&is_gone) {
                background.document = None;
            }
        }

        let ends: Vec<_> = self
            .ports
            .borrow_mut()
            .extract_if(|_, port| is_gone(port.opener) || port.other.is_some_and(&is_gone))
            .collect();
        for (id, port) in ends {
            for end in [Some(port.opener), port.other].into_iter().flatten() {
                if !is_gone(end) {
                    self.send(end, &json!({ "disconnected": id }));
                }
            }
        }

        self.requests
            .borrow_mut()
            .retain(|_, request| !is_gone(request.from));
        let missing: Vec<(u64, End)> = self
            .requests
            .borrow()
            .iter()
            .flat_map(|(id, request)| request.waits_for.iter().map(|end| (*id, *end)))
            .filter(|(_, end)| is_gone(*end))
            .collect();
        for (request, end) in missing {
            self.receive_answer(end, request, json!({ "none": true }));
        }
    }

    /// Close the background pages that use a window that is about to close.
    pub(crate) fn release_window(&self, window: &Rc<ServoShellWindow>) {
        for extension in self.all() {
            let extension = &*extension;
            let uses_window = extension
                .background
                .borrow()
                .view
                .as_ref()
                .is_some_and(|(_, lender)| lender.ptr_eq(&Rc::downgrade(window)));
            if uses_window {
                self.close_background(extension);
            }
        }
    }

    /// Do what is due. The event loop calls this at each turn.
    pub(crate) fn tick(&self, state: &Rc<RunningAppState>) {
        self.receive_all(state);
        if self.running.borrow().is_empty() {
            return;
        }
        let now = Instant::now();
        if self.save_at.get().is_some_and(|time| time <= now) {
            self.save_at.set(None);
            for extension in self.all() {
                extension.storage.borrow_mut().save();
            }
        }
        for extension in self.all() {
            let extension = &*extension;
            self.ring_alarms(state, extension);
            self.check_background(state, extension, now);
        }
    }

    fn start_extension(&self, state: &Rc<RunningAppState>, extension: &Running) {
        let manifest = &extension.installed.extension.manifest;
        let version = &manifest.extension_version;
        let mut storage = extension.storage.borrow_mut();
        let previous = storage.version.clone();
        let is_new = previous.as_ref() != Some(version);
        if is_new {
            storage.set_version(version);
            storage.save();
        }
        drop(storage);

        let reason = if previous.is_some() {
            "update"
        } else {
            "install"
        };
        let mut installed = Map::new();
        installed.insert("reason".into(), json!(reason));
        installed.insert("temporary".into(), json!(true));
        if let Some(previous) = previous {
            installed.insert("previousVersion".into(), json!(previous));
        }
        if is_new {
            self.fire(
                state,
                extension,
                "runtime.onInstalled",
                json!([installed]),
                false,
            );
        }
        self.fire(state, extension, "runtime.onStartup", json!([]), false);
    }

    fn ring_alarms(&self, state: &Rc<RunningAppState>, extension: &Running) {
        let now = now_in_milliseconds();
        let mut due = Vec::new();
        extension.alarms.borrow_mut().retain(|name, alarm| {
            if alarm.time > now {
                return true;
            }
            due.push(alarm.to_json(name));
            let Some(period) = alarm.period_in_minutes else {
                return false;
            };
            // After a long sleep of the computer, an alarm rings only once.
            let period = period * 60_000.0;
            alarm.time += ((now - alarm.time) / period).floor() * period + period;
            self.wait_for_alarm(alarm);
            true
        });
        for alarm in due {
            self.fire(state, extension, "alarms.onAlarm", json!([alarm]), false);
        }
    }

    fn check_background(&self, state: &Rc<RunningAppState>, extension: &Running, now: Instant) {
        let background = extension.background.borrow();
        if background.view.is_none() {
            let must_start = !background.waiting.is_empty() ||
                (extension.installed.extension.manifest.is_persistent &&
                    background.listens.is_some());
            drop(background);
            if must_start {
                self.start_background(state, extension);
            }
            return;
        }
        let end = background.last_used.map(|used| used + BACKGROUND_IDLE);
        drop(background);
        if extension.installed.extension.manifest.is_persistent {
            return;
        }
        if let Some(end) = end &&
            end > now
        {
            return;
        }
        if self.is_background_busy(extension) {
            extension.background.borrow_mut().last_used = Some(now);
            self.clock.wake_at(now + BACKGROUND_IDLE);
        } else {
            self.close_background(extension);
        }
    }
}

/// Reports of `browser.test`, which wait until the page of the test listens.
#[derive(Default)]
struct Tests {
    page: Option<UserScriptDocument>,
    waiting: Vec<Value>,
}

impl ExtensionHost {
    /// A page of the web platform tests gets the events of `browser.test`.
    fn add_test_page_script(&self) {
        let filter = DocumentFilter {
            matches: vec!["*://*/*.extension*".parse().expect("The pattern is valid")],
            ..Default::default()
        };
        let script = format!("({BRIDGE})({{ testPage: true }}, armaturePort);");
        let script = UserScript::from(script).with_port().for_documents(filter);
        self.manager.add_script(Rc::new(script));
    }

    fn add_test(&self, event: &str, data: Value) {
        let Some(tests) = &self.tests else {
            return;
        };
        tests
            .borrow_mut()
            .waiting
            .push(json!({ "event": format!("test.{event}"), "args": [data] }));
        self.send_waiting_tests();
    }

    fn send_tests_to(&self, page: UserScriptDocument) {
        if let Some(tests) = &self.tests {
            tests.borrow_mut().page = Some(page);
            self.send_waiting_tests();
        }
    }

    fn send_waiting_tests(&self) {
        let Some(tests) = &self.tests else {
            return;
        };
        let mut tests = tests.borrow_mut();
        if let Some(page) = tests.page {
            for message in tests.waiting.drain(..) {
                self.manager.post_message(page, None, message.to_string());
            }
        }
    }
}

/// The delegate of a page that nobody sees.
struct BackgroundDelegate {
    extensions: Weak<ExtensionHost>,
}

impl WebViewDelegate for BackgroundDelegate {
    fn user_script_message(&self, webview: WebView, source: UserScriptSource, message: String) {
        if let Some(extensions) = self.extensions.upgrade() {
            extensions.queue(Incoming::Message(webview.id(), source, message));
        }
    }

    fn user_script_document_closed(&self, _webview: WebView, document: UserScriptDocument) {
        if let Some(extensions) = self.extensions.upgrade() {
            extensions.queue(Incoming::DocumentClosed(document));
        }
    }

    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        println!("{message}");
        log::log!(level.into(), "{message}");
    }
}
