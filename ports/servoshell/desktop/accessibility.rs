/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The desktop is a window containing two web surfaces. Attach their Servo trees
//! directly so the platform follows the keyboard between the chrome and the page.
//! egui only composites these surfaces and has no interactive widgets to expose.

use std::collections::HashSet;

use accesskit::{Affine, Node, NodeId, Role, Tree, TreeId, TreeUpdate};
use accesskit_winit::Adapter;
use euclid::Vector2D;
use servo::{DeviceIndependentPixel, WebViewId};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Window;

use crate::desktop::event_loop::AppEvent;
use crate::desktop::headed_window::HeadedWindow;
use crate::window::ServoShellWindow;

const WINDOW: NodeId = NodeId(0);

#[derive(PartialEq)]
struct Surface {
    tree: TreeId,
    graft: NodeId,
    origin: (f64, f64),
}

#[derive(PartialEq)]
struct Frame {
    title: String,
    surfaces: Vec<Surface>,
    focus: NodeId,
}

pub(super) struct WindowAccessibility {
    adapter: Adapter,
    active: bool,
    current_page: Option<WebViewId>,
    ready: HashSet<TreeId>,
    frame: Option<Frame>,
    pending: Vec<(TreeId, TreeUpdate)>,
}

impl WindowAccessibility {
    pub(super) fn new(
        event_loop: &ActiveEventLoop,
        window: &Window,
        proxy: EventLoopProxy<AppEvent>,
    ) -> Self {
        Self {
            adapter: Adapter::with_event_loop_proxy(event_loop, window, proxy),
            active: false,
            current_page: None,
            ready: HashSet::new(),
            frame: None,
            pending: Vec::new(),
        }
    }

    pub(super) fn process_event(&mut self, window: &Window, event: &WindowEvent) {
        // accesskit_consumer 0.38 handles a host focus change by feeding the
        // *effective* focus ID back to the root tree. A document's local ID
        // can alias the window or be absent from that tree altogether. Keep
        // the document's own focus intact and park the root on a local node
        // while the adapter changes host focus.
        let graft = self.frame.as_ref().and_then(|frame| {
            (self.active && matches!(event, WindowEvent::Focused(_)) && frame.focus != WINDOW)
                .then_some(frame.focus)
        });
        if graft.is_some() {
            self.update_root_focus(WINDOW);
        }
        self.adapter.process_event(window, event);
        if let Some(graft) = graft {
            self.update_root_focus(graft);
        }
    }

    fn update_root_focus(&mut self, focus: NodeId) {
        self.adapter.update_if_active(|| TreeUpdate {
            nodes: Vec::new(),
            tree: None,
            tree_id: TreeId::ROOT,
            focus,
        });
    }

    pub(super) fn set_active(&mut self, active: bool) {
        self.active = active;
        if !active {
            self.ready.clear();
            self.pending.clear();
        }
    }

    pub(super) fn queue(&mut self, owner: TreeId, update: TreeUpdate) {
        self.pending.push((owner, update));
    }

    pub(super) fn update(
        &mut self,
        window: &ServoShellWindow,
        headed: &HeadedWindow,
        chrome_rect: egui::Rect,
        page_origin: Vector2D<f32, DeviceIndependentPixel>,
    ) {
        if !self.active && self.frame.is_none() {
            return;
        }
        // Only expose visible surfaces. In particular a newly opened background
        // page must not become an accessible sibling of the current document.
        let scale = window.platform_window().hidpi_scale_factor().get();
        let mut surfaces = Vec::new();
        let mut target = None;
        let show_chrome = self.active && chrome_rect.is_positive() && !headed.is_chrome_hidden();
        if let Some(chrome) = headed.chrome().as_ref() &&
            let Some(tree) = chrome.view.set_accessibility_active(show_chrome)
        {
            surfaces.push(Surface {
                tree,
                graft: NodeId(1),
                origin: (
                    f64::from(chrome_rect.left() * scale),
                    f64::from(chrome_rect.top() * scale),
                ),
            });
            if headed.chrome_has_focus() {
                target = Some(tree);
            }
        }
        let page = window.active_webview().filter(|_| self.active);
        let next_page = page.as_ref().map(|view| view.id());
        if next_page != self.current_page &&
            let Some(previous) = self.current_page.and_then(|id| window.webview_by_id(id))
        {
            previous.set_accessibility_active(false);
        }
        self.current_page = next_page;
        if !self.active {
            self.frame = None;
            return;
        }
        if let Some(page) = &page &&
            let Some(tree) = page.set_accessibility_active(true)
        {
            surfaces.push(Surface {
                tree,
                graft: NodeId(2),
                origin: (
                    f64::from(page_origin.x * scale),
                    f64::from(page_origin.y * scale),
                ),
            });
            if target.is_none() {
                target = Some(tree);
            }
        }
        self.ready
            .retain(|tree| surfaces.iter().any(|item| item.tree == *tree));
        let focus = surfaces
            .iter()
            .find(|item| Some(item.tree) == target && self.ready.contains(&item.tree))
            .map_or(WINDOW, |item| item.graft);
        let title = page
            .and_then(|view| view.page_title())
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "Armature".to_string());
        let frame = Frame {
            title,
            surfaces,
            focus,
        };
        if self.frame.as_ref() != Some(&frame) {
            self.adapter.update_if_active(|| frame.tree_update());
        }
        // A graft must exist before its subtree can be attached. AccessKit
        // cannot focus a graft until the subtree's first full update arrives.
        for (owner, update) in self.pending.drain(..) {
            if !frame.surfaces.iter().any(|item| item.tree == owner) {
                continue;
            }
            if update.tree_id == owner && update.tree.is_some() {
                self.ready.insert(owner);
            }
            if self.ready.contains(&owner) {
                self.adapter.update_if_active(|| update);
            }
        }
        let mut frame = frame;
        if focus == WINDOW &&
            let Some(surface) = frame
                .surfaces
                .iter()
                .find(|item| Some(item.tree) == target && self.ready.contains(&item.tree))
        {
            frame.focus = surface.graft;
            self.update_root_focus(frame.focus);
        }
        self.frame = Some(frame);
    }
}

impl Frame {
    fn tree_update(&self) -> TreeUpdate {
        let mut root = Node::new(Role::Window);
        root.set_label(self.title.as_str());
        let mut nodes = Vec::new();
        for surface in &self.surfaces {
            root.push_child(surface.graft);
            let mut graft = Node::new(Role::GenericContainer);
            graft.set_tree_id(surface.tree);
            if surface.origin != (0.0, 0.0) {
                graft.set_transform(Affine::translate(surface.origin));
            }
            nodes.push((surface.graft, graft));
        }
        nodes.push((WINDOW, root));
        let mut tree = Tree::new(WINDOW);
        tree.toolkit_name = Some("Armature".into());
        TreeUpdate {
            nodes,
            tree: Some(tree),
            tree_id: TreeId::ROOT,
            focus: self.focus,
        }
    }
}
