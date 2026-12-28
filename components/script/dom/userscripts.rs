/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::ffi::CStr;
use std::rc::Rc;

use embedder_traits::user_contents::{RunAt, UserScript};
use js::context::JSContext;
use js::conversions::ToJSValConvertible;
use js::jsval::UndefinedValue;
use js::realm::{AutoRealm, CurrentRealm};
use js::rust::wrappers2::{CurrentGlobalOrNull, JS_DefineProperty, JS_DeleteProperty1};
use script_bindings::root::DomRoot;

use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::document::Document;
use crate::dom::globalscope::GlobalScope;
use crate::dom::html::htmlheadelement::HTMLHeadElement;
use crate::dom::node::NodeTraits;
use crate::dom::userscriptport::UserScriptPort;
use crate::dom::window::Window;
use crate::realms::enter_auto_realm;

/// The user scripts that are due and did not run in this document yet.
fn take_scripts(document: &Document, run_at: RunAt) -> Vec<Rc<UserScript>> {
    let scripts = document.window().userscripts();
    // A document from `DOMParser` has the window of the page, but it is not a page.
    if scripts.is_empty() || !document.has_browsing_context() {
        return Vec::new();
    }
    let last = document.replace_user_scripts_run(run_at);
    scripts
        .iter()
        .filter(|script| Some(script.run_at()) > last && script.run_at() <= run_at)
        .cloned()
        .collect()
}

fn run_scripts(cx: &mut JSContext, window: &Window, scripts: Vec<Rc<UserScript>>) {
    let global_scope = window.upcast::<GlobalScope>();
    for user_script in scripts {
        let mut realm = match user_script.world() {
            Some(world) => {
                let world = window.isolated_world(cx, world);
                AutoRealm::new(cx, world)
            },
            None => enter_auto_realm(cx, global_scope),
        };
        let cx = &mut realm.current_realm();
        if user_script.has_port() {
            set_port(cx, window, user_script.world());
        }
        _ = global_scope.evaluate_js_on_global(
            cx,
            user_script.script().into(),
            &user_script
                .source_file()
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default(),
            None,
            None,
        );
        if user_script.has_port() {
            remove_port(cx);
        }
    }
}

const PORT_NAME: &CStr = c"armaturePort";

/// Let the next script find its port. The name is gone before any other script runs.
#[expect(unsafe_code)]
fn set_port(cx: &mut CurrentRealm, window: &Window, world: Option<&str>) {
    let port = window.user_script_port(world).unwrap_or_else(|| {
        let port = UserScriptPort::new(cx, window, world);
        window.add_user_script_port(&port);
        port
    });
    rooted!(&in(cx) let mut value = UndefinedValue());
    port.to_jsval(cx, value.handle_mut());
    unsafe {
        rooted!(&in(cx) let global = CurrentGlobalOrNull(cx));
        JS_DefineProperty(cx, global.handle(), PORT_NAME.as_ptr(), value.handle(), 0);
    }
}

#[expect(unsafe_code)]
fn remove_port(cx: &mut CurrentRealm) {
    unsafe {
        rooted!(&in(cx) let global = CurrentGlobalOrNull(cx));
        JS_DeleteProperty1(cx, global.handle(), PORT_NAME.as_ptr());
    }
}

pub(crate) fn run_scripts_at_start(head: &HTMLHeadElement) {
    let document = head.owner_document();
    let scripts = take_scripts(&document, RunAt::DocumentStart);
    if scripts.is_empty() {
        return;
    }
    let window = DomRoot::from_ref(document.window());
    document.add_delayed_task(task!(UserScriptExecute: |cx, window: DomRoot<Window>| {
        run_scripts(cx, &window, scripts);
    }));
}

/// Called when the document is parsed.
pub(crate) fn run_scripts_after_parsing(cx: &mut JSContext, document: &Document) {
    let scripts = take_scripts(document, RunAt::DocumentEnd);
    run_scripts(cx, document.window(), scripts);

    let mut scripts = document.window().userscripts().iter();
    if !scripts.any(|script| script.run_at() == RunAt::DocumentIdle) {
        return;
    }
    let document = Trusted::new(document);
    document
        .root()
        .owner_global()
        .task_manager()
        .dom_manipulation_task_source()
        .queue(task!(run_idle_user_scripts: move |cx| {
            let document = document.root();
            if document.window().is_alive() {
                let scripts = take_scripts(&document, RunAt::DocumentIdle);
                run_scripts(cx, document.window(), scripts);
            }
        }));
}
