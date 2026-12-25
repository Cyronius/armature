/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::{HashMap, HashSet};
#[cfg(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos"
))]
use std::fs;
#[cfg(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos"
))]
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use accesskit::Affine;
use dpi::PhysicalSize;
#[cfg(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos"
))]
use egui::{FontData, FontFamily};
use egui::{FontDefinitions, Id, LayerId, PaintCallback, Panel, pos2};
use egui_glow::{CallbackFn, EguiGlow};
use egui_winit::EventResponse;
use euclid::{Point2D, Rect, Scale, Size2D, Vector2D};
#[cfg(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos"
))]
use log::info;
use servo::{
    DeviceIndependentPixel, DevicePixel, OffscreenRenderingContext, RenderingContext, WebViewId,
};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Window;

use crate::desktop::event_loop::AppEvent;
use crate::desktop::headed_window;
use crate::window::ServoShellWindow;

/// The user interface of a headed servoshell. Currently this is implemented via
/// egui.
pub struct Gui {
    rendering_context: Rc<OffscreenRenderingContext>,
    context: EguiGlow,
    /// Where the page's top-left corner is in the window, past what the web chrome reserves.
    page_origin: Vector2D<f32, DeviceIndependentPixel>,
    /// The rectangle the web chrome is drawn in, or `Rect::NOTHING` while it shows nothing.
    chrome_rect: egui::Rect,
    /// The parts of `chrome_rect` that are drawn over the window and take the pointer.
    chrome_regions: Vec<egui::Rect>,

    /// AccessKit tree updates pending the next egui tick.
    /// This allows us to ensure that graft nodes are sent before the subtrees they graft.
    pending_accesskit_updates: Vec<(WebViewId, accesskit::TreeUpdate)>,
    /// The trees that the system has, by the view that sent them.
    accesskit_trees: HashMap<accesskit::TreeId, WebViewId>,
    /// The node that has the focus in egui's own tree: the interface or the page in front.
    accesskit_focus: Arc<Mutex<Option<accesskit::NodeId>>>,
}

/// egui knows only its own widgets, so this puts its focus on the view that has the keyboard.
struct AccessibilityFocus(Arc<Mutex<Option<accesskit::NodeId>>>);

impl egui::Plugin for AccessibilityFocus {
    fn debug_name(&self) -> &'static str {
        "AccessibilityFocus"
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        if let Some(update) = &mut output.platform_output.accesskit_update &&
            let Some(focus) = *self.0.lock().expect("never poisoned") &&
            update.nodes.iter().any(|(id, _)| *id == focus)
        {
            update.focus = focus;
        }
    }
}

#[cfg(any(
    target_os = "windows",
    target_os = "linux",
    target_os = "freebsd",
    target_os = "macos"
))]
fn load_cjk_fonts(font_candidates: &[(&str, &str)]) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let mut loaded_font_names = Vec::new();

    for (path_str, font_name) in font_candidates.iter() {
        let font_path = Path::new(path_str);
        if font_path.exists() {
            match fs::read(font_path) {
                Ok(bytes) => {
                    if !fonts.font_data.contains_key(*font_name) {
                        fonts
                            .font_data
                            .insert(font_name.to_string(), Arc::new(FontData::from_owned(bytes)));
                        loaded_font_names.push(font_name.to_string());
                        info!("Loaded font: {}", font_name);
                    }
                },
                Err(error) => {
                    info!("Failed to read font {}: {}", font_name, error);
                },
            }
        }
    }

    if !loaded_font_names.is_empty() &&
        let Some(proportional) = fonts.families.get_mut(&FontFamily::Proportional)
    {
        proportional.append(&mut loaded_font_names);
    }

    fonts
}

#[cfg(target_os = "windows")]
fn configure_fonts() -> FontDefinitions {
    load_cjk_fonts(&[
        (r"C:\Windows\Fonts\malgun.ttf", "Malgun Gothic"), // Korean
        (r"C:\Windows\Fonts\msyh.ttc", "Microsoft YaHei"), // Chinese + Japanese
    ])
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn configure_fonts() -> FontDefinitions {
    load_cjk_fonts(&[
        (
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "Noto Sans CJK",
        ), // Ubuntu/Debian
        (
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "Noto Sans CJK",
        ), // Fedora/Arch
        // FreeBSD splits the Noto CJK fonts into regional subsets
        (
            "/usr/local/share/fonts/noto/NotoSansCJKhk-Regular.otf",
            "Noto Sans CJK HK",
        ),
        (
            "/usr/local/share/fonts/noto/NotoSansCJKjp-Regular.otf",
            "Noto Sans CJK JP",
        ),
        (
            "/usr/local/share/fonts/noto/NotoSansCJKkr-Regular.otf",
            "Noto Sans CJK KR",
        ),
        (
            "/usr/local/share/fonts/noto/NotoSansCJKsc-Regular.otf",
            "Noto Sans CJK SC",
        ),
        (
            "/usr/local/share/fonts/noto/NotoSansCJKtc-Regular.otf",
            "Noto Sans CJK TC",
        ),
        (
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            "WenQuanYi Micro Hei",
        ), // common fallback
        (
            "/usr/local/share/fonts/wqy/wqy-microhei.ttc",
            "WenQuanYi Micro Hei",
        ), // FreeBSD
    ])
}

#[cfg(target_os = "macos")]
fn configure_fonts() -> FontDefinitions {
    load_cjk_fonts(&[
        (
            "/System/Library/Fonts/AppleSDGothicNeo.ttc",
            "Apple SD Gothic Neo",
        ), // Korean
        ("/System/Library/Fonts/STHeiti Medium.ttc", "STHeiti Medium"), // Chinese + Japanese
    ])
}

impl Drop for Gui {
    fn drop(&mut self) {
        self.rendering_context
            .make_current()
            .expect("Could not make window RenderingContext current");
        self.context.destroy();
    }
}

impl Gui {
    pub(crate) fn new(
        winit_window: &Window,
        event_loop: &ActiveEventLoop,
        event_loop_proxy: EventLoopProxy<AppEvent>,
        rendering_context: Rc<OffscreenRenderingContext>,
    ) -> Self {
        rendering_context
            .make_current()
            .expect("Could not make window RenderingContext current");
        let mut context = EguiGlow::new(
            event_loop,
            rendering_context.glow_gl_api(),
            None,
            None,
            false,
        );

        let font_definitions = configure_fonts();
        context.egui_ctx.set_fonts(font_definitions);

        context
            .egui_winit
            .init_accesskit(event_loop, winit_window, event_loop_proxy);
        winit_window.set_visible(true);
        let accesskit_focus = Arc::new(Mutex::new(None));
        context
            .egui_ctx
            .add_plugin(AccessibilityFocus(accesskit_focus.clone()));

        context.egui_ctx.options_mut(|options| {
            // Disable the builtin egui handlers for the Ctrl+Plus, Ctrl+Minus and Ctrl+0
            // shortcuts as they don't work well with servoshell's `device-pixel-ratio` CLI argument.
            options.zoom_with_keyboard = false;

            // On platforms where winit fails to obtain a system theme, fall back to a light theme
            // since it is the more common default.
            options.fallback_theme = egui::Theme::Light;
        });

        Self {
            rendering_context,
            context,
            page_origin: Vector2D::zero(),
            chrome_rect: egui::Rect::NOTHING,
            chrome_regions: Vec::new(),
            pending_accesskit_updates: vec![],
            accesskit_trees: HashMap::new(),
            accesskit_focus,
        }
    }

    pub(crate) fn has_keyboard_focus(&self) -> bool {
        self.context
            .egui_ctx
            .memory(|memory| memory.focused().is_some())
    }

    pub(crate) fn surrender_focus(&self) {
        self.context.egui_ctx.memory_mut(|memory| {
            if let Some(focused) = memory.focused() {
                memory.surrender_focus(focused);
            }
        });
    }

    pub(crate) fn on_window_event(
        &mut self,
        winit_window: &Window,
        event: &WindowEvent,
    ) -> EventResponse {
        self.context.on_window_event(winit_window, event)
    }

    /// The position of the page `WebView` in the window, past what the web chrome reserves.
    pub(crate) fn page_origin(&self) -> Vector2D<f32, DeviceIndependentPixel> {
        self.page_origin
    }

    /// Whether the given position is over something the web chrome is currently drawing.
    pub(crate) fn chrome_contains(&self, position: Point2D<f32, DeviceIndependentPixel>) -> bool {
        let position = pos2(position.x, position.y);
        self.chrome_regions
            .iter()
            .any(|region| region.contains(position))
    }

    /// The top-left corner of the surface the web chrome is currently drawing.
    pub(crate) fn chrome_origin(&self) -> Vector2D<f32, DeviceIndependentPixel> {
        if self.chrome_rect.is_positive() {
            Vector2D::new(self.chrome_rect.min.x, self.chrome_rect.min.y)
        } else {
            Vector2D::zero()
        }
    }

    /// Update the user interface, but do not paint the updated state.
    pub(crate) fn update(
        &mut self,
        window: &ServoShellWindow,
        headed_window: &headed_window::HeadedWindow,
    ) {
        self.rendering_context
            .make_current()
            .expect("Could not make RenderingContext current");
        let Self {
            rendering_context,
            context,
            page_origin,
            chrome_rect: chrome_surface_rect,
            chrome_regions,
            accesskit_trees,
            accesskit_focus,
            ..
        } = self;
        let mut grafted_views = HashSet::new();

        let winit_window = headed_window.winit_window();
        context.run(winit_window, |ctx| {
            *chrome_surface_rect = egui::Rect::NOTHING;
            chrome_regions.clear();
            let window_rect = ctx.available_rect_before_wrap();

            let hidden = headed_window.is_chrome_hidden();
            if let Some(chrome) = headed_window.chrome().as_ref() &&
                (!hidden || chrome.surface_to_lay_out().over_fullscreen)
            {
                // The interface draws nothing at rest. When it has something to show it asks for
                // a rectangle, which is drawn over the page unless it reserves its space.
                let available = ctx.available_rect_before_wrap();
                chrome
                    .window_size
                    .set((available.width(), available.height()));
                let surface = chrome.current_surface();
                let next = chrome.surface_to_lay_out();
                let (x, y, width, height) = next.rect_in(available.width(), available.height());
                let chrome_rect = egui::Rect::from_min_size(
                    pos2(available.min.x + x, available.min.y + y),
                    egui::vec2(width, height),
                );
                let (left, top) = if hidden {
                    (0.0, 0.0)
                } else {
                    surface.page_origin_in(available.width(), available.height())
                };
                if top > 0.0 {
                    Panel::top("web-chrome-strip")
                        .exact_size(top)
                        .frame(egui::Frame::NONE)
                        .show_separator_line(false)
                        .show_inside(ctx, |_| {});
                }
                if left > 0.0 {
                    Panel::left("web-chrome-shelf")
                        .exact_size(left)
                        .frame(egui::Frame::NONE)
                        .show_inside(ctx, |_| {});
                }
                let scale = ctx.pixels_per_point();
                if chrome_rect.is_positive() {
                    let size = PhysicalSize::new(
                        (chrome_rect.width() * scale).round().max(1.0) as u32,
                        (chrome_rect.height() * scale).round().max(1.0) as u32,
                    );
                    chrome
                        .view
                        .set_hidpi_scale_factor(window.platform_window().hidpi_scale_factor());
                    let resized =
                        chrome.view.size().to_u32() != Size2D::new(size.width, size.height);
                    if resized {
                        chrome.view.resize(size);
                    }
                    chrome.wait_for_size(width, height, resized);
                    // Repaint the interface only when it has a new frame, not on every page frame.
                    if chrome.frame_ready.take() || (resized && next == surface) {
                        chrome
                            .context
                            .make_current()
                            .expect("Could not make chrome context current");
                        chrome.view.paint();
                        chrome.context.present();
                    }
                    let drawn = surface.rect_in(available.width(), available.height());
                    let has_picture = drawn == (x, y, width, height);
                    *chrome_surface_rect = if has_picture {
                        chrome_rect
                    } else {
                        egui::Rect::NOTHING
                    };
                    chrome_regions.extend(
                        surface
                            .regions_in(available.width(), available.height())
                            .into_iter()
                            .map(|(x, y, width, height)| {
                                egui::Rect::from_min_size(
                                    pos2(available.min.x + x, available.min.y + y),
                                    egui::vec2(width, height),
                                )
                            }),
                    );
                } else {
                    *chrome_surface_rect = egui::Rect::NOTHING;
                    // The engine announces a frame again and again until it is painted.
                    if chrome.frame_ready.take() && chrome.context.make_current().is_ok() {
                        chrome.view.paint();
                    }
                }
            }

            // The nodes stay while their views exist, because AccessKit drops a tree with its node.
            let chrome_has_focus = headed_window.chrome_has_focus();
            let mut focus = None;
            if let Some(chrome) = headed_window.chrome().as_ref() &&
                let Some(tree_id) = chrome.view.accesskit_tree_id()
            {
                let id = Id::new(chrome.view.id());
                grafted_views.insert(chrome.view.id());
                if chrome_has_focus && accesskit_trees.contains_key(&tree_id) {
                    focus = Some(id.accesskit_id());
                }
                let scale = f64::from(1.0 / ctx.pixels_per_point());
                ctx.accesskit_node_builder(id, |node| {
                    node.set_tree_id(tree_id);
                    if !chrome_surface_rect.is_positive() {
                        node.set_hidden();
                        return;
                    }
                    node.set_transform(Affine::new([
                        scale,
                        0.0,
                        0.0,
                        scale,
                        f64::from(chrome_surface_rect.min.x),
                        f64::from(chrome_surface_rect.min.y),
                    ]));
                });
            }

            let scale =
                Scale::<_, DeviceIndependentPixel, DevicePixel>::new(ctx.pixels_per_point());

            headed_window.poll_file_choosers();

            // If the top parts of the GUI changed size, then update the size of the WebView and also
            // the size of its RenderingContext.
            let available_rect = ctx.available_rect_before_wrap();
            *page_origin = Vector2D::new(available_rect.min.x, available_rect.min.y);

            // Build a graft node for each WebView.
            let affine = {
                // The grafted WebView tree reports bounds in device pixels relative to the
                // WebView's own origin, so this node supplies the offset of the WebView within
                // the window, and scales it to the same scale as the rest of the nodes in egui's
                // AccessKit tree.
                let scale = (1.0 / window.platform_window().hidpi_scale_factor().get()) as f64;
                let x = available_rect.min.x as f64;
                let y = available_rect.min.y as f64;
                Affine::new([scale, 0.0, 0.0, scale, x, y])
            };
            let active_id = window.active_webview().map(|webview| webview.id());
            let covered = chrome_regions.iter().any(|region| {
                region.width() >= window_rect.width() && region.height() >= window_rect.height()
            });
            for (webview_id, webview) in window.webviews() {
                if let Some(tree_id) = webview.accesskit_tree_id() {
                    let id = egui::Id::new(webview_id);
                    let is_active = active_id == Some(webview_id);
                    grafted_views.insert(webview_id);
                    if is_active && !chrome_has_focus && accesskit_trees.contains_key(&tree_id) {
                        focus = Some(id.accesskit_id());
                    }
                    ctx.accesskit_node_builder(id, |node| {
                        node.set_tree_id(tree_id);
                        if !is_active || covered {
                            node.set_hidden();
                        }
                        // Only the transform is set: AccessKit consumers exclude graft nodes from
                        // the presented tree, so bounds on this node would never be read.
                        node.set_transform(affine);
                    });
                }
            }
            *accesskit_focus.lock().expect("never poisoned") = focus;
            // Each edge is rounded as egui rounds it, so the page is as large as the space it is drawn into.
            let edge = |points: f32| (points * scale.get()).round();
            let size = Size2D::<f32, DevicePixel>::new(
                edge(available_rect.max.x) - edge(available_rect.min.x),
                edge(available_rect.max.y) - edge(available_rect.min.y),
            );
            if let Some(webview) = window.active_webview() &&
                size != webview.size()
            {
                // `rect` is sized to just the WebView viewport, which is required by
                // `OffscreenRenderingContext` See:
                // <https://github.com/servo/servo/issues/38369#issuecomment-3138378527>
                webview.resize(PhysicalSize::new(
                    (size.width as u32).max(1),
                    (size.height as u32).max(1),
                ))
            }

            let only = window.webviews().len() == 1;
            let keeps_last_page = window.active_webview().is_some_and(|view| {
                let chrome = headed_window.chrome();
                chrome
                    .as_ref()
                    .is_some_and(|chrome| chrome.keeps_last_page(&view, only, covered))
            });
            if !keeps_last_page {
                window.repaint_webviews();
            }

            paint_webview(ctx, available_rect, rendering_context);

            // The web chrome is painted after the page so that its surface lies over it.
            if chrome_surface_rect.is_positive() &&
                let Some(chrome) = headed_window.chrome().as_ref()
            {
                for region in chrome_regions.iter() {
                    if *region == *chrome_surface_rect {
                        paint_webview(ctx, *region, &chrome.context);
                    } else {
                        paint_webview_region(ctx, *chrome_surface_rect, *region, &chrome.context);
                    }
                }
            }
        });

        // If any egui widget requested a repaint, also request a repaint for our
        // containing window. This allows egui widget to animate on their own.
        if self.context.egui_ctx.has_requested_repaint() {
            window.set_needs_repaint();
        }

        let adapter = self
            .context
            .egui_winit
            .accesskit
            .as_mut()
            .expect("guaranteed by Gui::new()");
        self.accesskit_trees
            .retain(|_, view_id| grafted_views.contains(view_id));
        let had_trees = self.accesskit_trees.len();
        for (view_id, mut tree_update) in self.pending_accesskit_updates.drain(..) {
            // AccessKit cannot press a node that can expand, and tells Windows nothing about it.
            if cfg!(windows) {
                for (_, node) in &mut tree_update.nodes {
                    node.clear_expanded();
                }
            }
            // AccessKit panics on a tree without a place, such as one from a tab that closed.
            if !grafted_views.contains(&view_id) ||
                (tree_update.tree.is_none() &&
                    !self.accesskit_trees.contains_key(&tree_update.tree_id))
            {
                continue;
            }
            self.accesskit_trees.insert(tree_update.tree_id, view_id);
            adapter.update_if_active(|| tree_update);
        }
        // A view can take the focus only after its tree arrived.
        if self.accesskit_trees.len() != had_trees {
            window.set_needs_repaint();
        }
    }

    /// Paint the GUI, as of the last update.
    pub(crate) fn paint(&mut self, window: &Window) {
        self.rendering_context
            .make_current()
            .expect("Could not make RenderingContext current");
        self.rendering_context
            .parent_context()
            .prepare_for_rendering();
        self.context.paint(window);
        // Asks winit to hold the next redraw until the compositor wants a frame, so a hidden window stops drawing.
        window.pre_present_notify();
        self.rendering_context.parent_context().present();
    }

    /// Returns true if a redraw is required after handling the provided event.
    pub(crate) fn handle_accesskit_event(
        &mut self,
        event: &egui_winit::accesskit_winit::WindowEvent,
    ) -> bool {
        match event {
            egui_winit::accesskit_winit::WindowEvent::InitialTreeRequested => {
                self.context.egui_ctx.enable_accesskit();
                true
            },
            egui_winit::accesskit_winit::WindowEvent::ActionRequested(req) => {
                self.context
                    .egui_winit
                    .on_accesskit_action_request(req.clone());
                true
            },
            egui_winit::accesskit_winit::WindowEvent::AccessibilityDeactivated => {
                self.context.egui_ctx.disable_accesskit();
                false
            },
        }
    }

    pub(crate) fn set_zoom_factor(&self, factor: f32) {
        self.context.egui_ctx.set_zoom_factor(factor);
    }

    pub(crate) fn notify_accessibility_tree_update(
        &mut self,
        view_id: WebViewId,
        tree_update: accesskit::TreeUpdate,
    ) {
        self.pending_accesskit_updates.push((view_id, tree_update));
    }

    /// The view that sent an accessibility tree.
    pub(crate) fn view_of_accessibility_tree(
        &self,
        tree_id: accesskit::TreeId,
    ) -> Option<WebViewId> {
        self.accesskit_trees.get(&tree_id).copied()
    }
}

fn paint_webview(ctx: &egui::Ui, rect: egui::Rect, rendering_context: &OffscreenRenderingContext) {
    if let Some(render_to_parent) = rendering_context.render_to_parent_callback() {
        ctx.layer_painter(LayerId::background()).add(PaintCallback {
            rect,
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                let clip = info.viewport_in_pixels();
                let rect_in_parent = Rect::new(
                    Point2D::new(clip.left_px, clip.from_bottom_px),
                    Size2D::new(clip.width_px, clip.height_px),
                );
                render_to_parent(painter.gl(), rect_in_parent);
            })),
        });
    }
}

/// Paint only `region` of an offscreen context drawn at `rect`, leaving the rest of `rect` alone.
fn paint_webview_region(
    ctx: &egui::Ui,
    rect: egui::Rect,
    region: egui::Rect,
    rendering_context: &OffscreenRenderingContext,
) {
    let Some(render_to_parent) = rendering_context.render_region_to_parent_callback() else {
        return;
    };
    let source_height = rendering_context.size().height as i32;
    ctx.layer_painter(LayerId::background()).add(PaintCallback {
        rect: region,
        callback: Arc::new(CallbackFn::new(move |info, painter| {
            let clip = info.viewport_in_pixels();
            let whole = egui::epaint::ViewportInPixels::from_points(
                &rect,
                info.pixels_per_point,
                info.screen_size_px,
            );
            let size = Size2D::new(clip.width_px, clip.height_px);
            // The framebuffer's rows count from the bottom, and the region's from the top.
            let source = Rect::new(
                Point2D::new(
                    clip.left_px - whole.left_px,
                    source_height - (clip.top_px - whole.top_px) - clip.height_px,
                ),
                size,
            );
            let target = Rect::new(Point2D::new(clip.left_px, clip.from_bottom_px), size);
            render_to_parent(painter.gl(), source, target);
        })),
    });
}
