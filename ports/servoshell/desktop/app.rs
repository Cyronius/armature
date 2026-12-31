/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Application entry point, runs the event loop.

use std::path::Path;
use std::rc::Rc;
use std::time::Instant;
use std::{env, fs};

use servo::protocol_handler::ProtocolRegistry;
use servo::{
    EventLoopWaker, Opts, Preferences, Servo, ServoBuilder, ServoUrl, UserContentManager,
    UserScript,
};
use url::Url;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::window::WindowId;

use super::event_loop::AppEvent;
use crate::desktop::event_loop::ServoShellEventLoop;
use crate::desktop::extensions::ExtensionFiles;
use crate::desktop::headed_window::HeadedWindow;
use crate::desktop::headless_window::HeadlessWindow;
use crate::desktop::protocols;
use crate::desktop::tracing::trace_winit_event;
use crate::parser::get_default_url;
use crate::prefs::ServoShellPreferences;
use crate::running_app_state::RunningAppState;
#[cfg(feature = "gamepad")]
use crate::running_app_state::ServoshellGamepadDelegate;
use crate::window::{PlatformWindow, ServoShellWindowId, TopLevelWebViewCreationRequest};

pub(crate) enum AppState {
    Initializing,
    Running(Rc<RunningAppState>),
    ShuttingDown,
}

pub struct App {
    opts: Opts,
    preferences: Preferences,
    servoshell_preferences: ServoShellPreferences,
    waker: Box<dyn EventLoopWaker>,
    event_loop_proxy: Option<EventLoopProxy<AppEvent>>,
    initial_url: ServoUrl,
    t_start: Instant,
    t: Instant,
    state: AppState,
}

impl App {
    pub fn new(
        opts: Opts,
        preferences: Preferences,
        servo_shell_preferences: ServoShellPreferences,
        event_loop: &ServoShellEventLoop,
    ) -> Self {
        let initial_url = get_default_url(
            servo_shell_preferences.url.as_deref(),
            env::current_dir().unwrap(),
            |path| fs::metadata(path).is_ok(),
            &servo_shell_preferences,
        );

        let t = Instant::now();
        App {
            opts,
            preferences,
            servoshell_preferences: servo_shell_preferences,
            waker: event_loop.create_event_loop_waker(),
            event_loop_proxy: event_loop.event_loop_proxy(),
            initial_url,
            t_start: t,
            t,
            state: AppState::Initializing,
        }
    }

    fn create_user_content_manager(&self, servo: &Servo) -> Rc<UserContentManager> {
        let user_content_manager = Rc::new(UserContentManager::new(servo));
        for script in load_userscripts(self.servoshell_preferences.userscripts_directory.as_deref())
            .expect("Loading userscripts failed")
        {
            user_content_manager.add_script(Rc::new(script));
        }
        let directory = self
            .servoshell_preferences
            .content_scripts_directory
            .as_deref();
        for script in load_userscripts(directory).expect("Loading content scripts failed") {
            let name = script
                .source_file()
                .and_then(|file| Some(file.file_name()?.to_string_lossy().into_owned()))
                .unwrap_or_default();
            user_content_manager.add_script(Rc::new(script.in_isolated_world(name)));
        }

        for user_stylesheet in &self.servoshell_preferences.user_stylesheets {
            user_content_manager.add_stylesheet(user_stylesheet.clone());
        }
        user_content_manager
    }

    /// Initialize Application once event loop start running.
    pub fn init(&mut self, active_event_loop: Option<&ActiveEventLoop>) {
        let mut protocol_registry = ProtocolRegistry::default();
        let _ = protocol_registry.register(
            "urlinfo",
            protocols::urlinfo::UrlInfoProtocolHander::default(),
        );
        let _ =
            protocol_registry.register("servo", protocols::servo::ServoProtocolHandler::default());
        let _ = protocol_registry.register(
            "resource",
            protocols::resource::ResourceProtocolHandler::default(),
        );

        let extensions = ExtensionFiles::default();
        extensions.register(&mut protocol_registry);

        let servo_builder = ServoBuilder::default()
            .opts(self.opts.clone())
            .preferences(self.preferences.clone())
            .protocol_registry(protocol_registry)
            .event_loop_waker(self.waker.clone());

        let url = self.initial_url.as_url().clone();

        let servo = servo_builder.build();
        let platform_window = self.create_platform_window(url, active_event_loop);

        #[cfg(feature = "webxr")]
        servo.register_webxr_registry(super::webxr::XrDiscoveryWebXrRegistry::new_boxed(
            platform_window.clone(),
            active_event_loop,
            &self.preferences,
        ));

        servo.setup_logging();

        let user_content_manager = self.create_user_content_manager(&servo);
        let config_dir = (!self.servoshell_preferences.privacy_mode)
            .then(|| servo::opts::get().config_dir.clone())
            .flatten();
        let extensions = extensions.host(
            self.create_user_content_manager(&servo),
            self.waker.clone(),
            config_dir,
            self.servoshell_preferences.webdriver_port.get().is_some(),
        );

        let running_state = Rc::new(RunningAppState::new(
            servo,
            self.servoshell_preferences.clone(),
            self.waker.clone(),
            user_content_manager,
            extensions,
            self.preferences.clone(),
            #[cfg(feature = "gamepad")]
            self.event_loop_proxy
                .clone()
                .map(ServoshellGamepadDelegate::new)
                .map(Rc::new),
        ));
        for folder in &self.servoshell_preferences.extension_directories {
            if let Err(error) = running_state.extensions.install(&running_state, folder) {
                let folder = folder.display();
                log::error!("The extension in {folder} is not loaded: {error}");
            }
        }
        let initial_url = self.initial_url.as_url().clone();
        let previous = if self.servoshell_preferences.web_chrome &&
            self.servoshell_preferences.url.is_none() &&
            active_event_loop.is_some()
        {
            running_state.browser_data.borrow_mut().take_previous(true)
        } else {
            Vec::new()
        };
        let mut previous = previous.into_iter();
        if let Some(first) = previous.next() {
            first.open(&running_state, platform_window);
            for saved in previous {
                let platform = self.create_platform_window(
                    saved.tabs[saved.selected].url.clone(),
                    active_event_loop,
                );
                saved.open(&running_state, platform);
            }
        } else {
            let focus_address =
                self.servoshell_preferences.web_chrome && initial_url.as_str() == "servo:newtab";
            let window = running_state.open_window(
                platform_window,
                TopLevelWebViewCreationRequest::WithUrl(initial_url),
                self.servoshell_preferences.privacy_mode,
            );
            if focus_address && let Some(headed) = window.platform_window().as_headed_window() {
                headed.focus_new_tab_address(&window);
            }
        }

        self.state = AppState::Running(running_state);
    }

    #[servo::servo_tracing::instrument(level = "debug", skip_all)]
    fn create_platform_window(
        &self,
        _url: Url,
        active_event_loop: Option<&ActiveEventLoop>,
    ) -> Rc<dyn PlatformWindow> {
        assert_eq!(
            self.servoshell_preferences.headless,
            active_event_loop.is_none()
        );

        let Some(active_event_loop) = active_event_loop else {
            return HeadlessWindow::new(&self.servoshell_preferences);
        };

        HeadedWindow::new(
            &self.servoshell_preferences,
            active_event_loop,
            self.event_loop_proxy
                .clone()
                .expect("Should always have event loop proxy in headed mode."),
        )
    }

    /// Open an address in a tab of the last used window, and anything else in a window of its own.
    fn open_for_second_start(
        &self,
        state: &Rc<RunningAppState>,
        event_loop: &ActiveEventLoop,
        request: &super::single::OpenRequest,
    ) {
        let newtab = || Url::parse("servo:newtab").expect("valid new tab URL");
        let url = request.url.as_deref().and_then(|url| Url::parse(url).ok());
        let window = state
            .focused_window()
            .filter(|window| !window.is_privacy())
            .or_else(|| {
                let windows = state.windows();
                windows
                    .iter()
                    .rev()
                    .find(|window| !window.is_privacy())
                    .cloned()
            });
        let window = match (url, window) {
            (Some(url), Some(window)) if !request.privacy => {
                window.create_and_activate_toplevel_webview(
                    state.clone(),
                    TopLevelWebViewCreationRequest::WithUrl(url),
                );
                window
            },
            (url, _) => {
                let blank = url.is_none();
                let url = url.unwrap_or_else(newtab);
                let platform = self.create_platform_window(url.clone(), Some(event_loop));
                let window = state.open_window(
                    platform,
                    TopLevelWebViewCreationRequest::WithUrl(url),
                    request.privacy,
                );
                if blank && let Some(headed) = window.platform_window().as_headed_window() {
                    headed.focus_new_tab_address(&window);
                }
                window
            },
        };
        if let Some(headed) = window.platform_window().as_headed_window() {
            headed.bring_forward();
        }
    }

    pub fn pump_servo_event_loop(&mut self, active_event_loop: Option<&ActiveEventLoop>) -> bool {
        let AppState::Running(state) = &self.state else {
            return false;
        };

        let create_platform_window = |url: Url| self.create_platform_window(url, active_event_loop);
        let started = std::time::Instant::now();
        let running = state.spin_event_loop(Some(&create_platform_window));
        let elapsed = started.elapsed();
        if elapsed >= std::time::Duration::from_secs(1) {
            log::warn!("Armature event loop took {elapsed:?} to process pending browser work");
        }
        if !running {
            self.state = AppState::ShuttingDown;
            return false;
        }
        true
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.init(Some(event_loop));
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        window_event: WindowEvent,
    ) {
        let now = Instant::now();
        trace_winit_event!(
            window_event,
            "@{:?} (+{:?}) {window_event:?}",
            now - self.t_start,
            now - self.t
        );
        self.t = now;

        let AppState::Running(state) = &self.state else {
            return;
        };

        if let Some(window) = state.window(ServoShellWindowId::from(u64::from(window_id))) &&
            let Some(headed_window) = window.platform_window().as_headed_window()
        {
            let started = std::time::Instant::now();
            headed_window.handle_winit_window_event(state.clone(), window, window_event);
            let elapsed = started.elapsed();
            if elapsed >= std::time::Duration::from_secs(1) {
                log::warn!("Armature window event took {elapsed:?} to process");
            }
        }

        if !self.pump_servo_event_loop(event_loop.into()) {
            event_loop.exit();
        }
        // Block until the window gets an event
        event_loop.set_control_flow(ControlFlow::Wait);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, app_event: AppEvent) {
        let AppState::Running(state) = &self.state else {
            return;
        };

        match app_event {
            AppEvent::Waker(pending) => {
                if let Some(pending) = pending {
                    pending.store(false, std::sync::atomic::Ordering::Release);
                }
            },
            AppEvent::Accessibility(ref event) => {
                if let Some(window) =
                    state.window(ServoShellWindowId::from(u64::from(event.window_id))) &&
                    let Some(headed_window) = window.platform_window().as_headed_window()
                {
                    headed_window.handle_winit_app_event(state.clone(), &window, app_event);
                }
            },
            AppEvent::Open(request) => {
                self.open_for_second_start(state, event_loop, &request);
                let _ = request.taken.send(());
            },
            #[cfg(target_os = "windows")]
            AppEvent::TitleBar(window_id, event) => {
                if let Some(window) = state.window(window_id) &&
                    let Some(headed_window) = window.platform_window().as_headed_window()
                {
                    headed_window.handle_title_bar_event(event);
                }
            },
            AppEvent::RequestRepaint(window_id) => {
                if let Some(window) = state.window(window_id) {
                    window.set_needs_repaint();
                }
            },
            #[cfg(feature = "gamepad")]
            AppEvent::Gamepad(event, gamepad_name, gamepad_index) => {
                state.handle_gamepad_events(event, gamepad_name, gamepad_index);
            },
        }

        if !self.pump_servo_event_loop(event_loop.into()) {
            event_loop.exit();
        }

        // Block until the window gets an event
        event_loop.set_control_flow(ControlFlow::Wait);
    }
}

fn load_userscripts(userscripts_directory: Option<&Path>) -> std::io::Result<Vec<UserScript>> {
    let mut userscripts = Vec::new();
    if let Some(userscripts_directory) = &userscripts_directory {
        let mut files = std::fs::read_dir(userscripts_directory)?
            .map(|e| e.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()?;
        files.sort_unstable();
        for file in files {
            let script = std::fs::read_to_string(&file)?;
            userscripts.push(UserScript::new(script, Some(file)));
        }
    }
    Ok(userscripts)
}
