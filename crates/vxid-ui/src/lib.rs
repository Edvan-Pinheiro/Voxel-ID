//! # vxid-ui
//!
//! Complete **Voxel-ID** editor application built on `egui` / `eframe` and `vxid-render`:
//!
//! * [`actions`]  — Unidirectional [`Action`] command enum.
//! * [`state`]    — Headless-testable [`EditorState`], [`Workspace`], [`ToolKind`], and [`Settings`].
//! * [`demo`]     — Built-in rigged voxel robot scene (`"Bot-01"`) with `"Walk"` and `"Wave"` animations.
//! * [`keymap`]   — Keyboard shortcuts (`Ctrl+Z`, `Space`, `I`, `Tab`, `1/3/7/5/0`, tool hotkeys).
//! * [`panels`]   — Top bar, Left tool/brush/palette panel, Center 3D viewport, Right outliner/properties, Bottom timeline/dope sheet & library, and Modals.
//! * [`platform`] — Native (`rfd`) file dialogs and Web/Mobile memory export buffers.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod actions;
pub mod demo;
pub mod keymap;
pub mod panels;
pub mod platform;
pub mod state;

pub use actions::Action;
pub use demo::{
    build_default_cube_document, build_demo_document, build_example_document, ExampleModel,
};
pub use state::{
    EditorState, GeneratorKind, MobileDrawer, NavPreset, PoseGizmoMode, Settings, ToolKind,
    Workspace,
};

use egui::{CentralPanel, Context, Frame, Margin, SidePanel, TopBottomPanel};
use vxid_i18n::{set_language, Language};
use vxid_widgets::{palette, theme, LayoutClass, Theme};

/// Stable application identifier (window class on X11/Wayland, persistence key, …).
pub const APP_ID: &str = "voxel-id";

/// Human-readable product name.
pub const APP_NAME: &str = "Voxel-ID";

/// The Voxel-ID editor application.
pub struct VoxelIdApp {
    /// Complete editor state (document session, tools, camera, player, UI state).
    pub state: EditorState,
    /// Last applied `(Theme, Language)` so `ctx.set_style` is only called when settings change.
    applied_theme: Option<(Theme, Language)>,
}

impl Default for VoxelIdApp {
    fn default() -> Self {
        Self::from_state(EditorState::new())
    }
}

impl VoxelIdApp {
    /// Creates the application. Called once by `eframe` before the first frame.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let state = EditorState::new();
        let initial_theme = Theme {
            accent: state.settings.accent,
            ui_scale: state.settings.ui_scale,
            touch_mode: state.settings.touch_mode.unwrap_or(false),
        };
        set_language(state.settings.language);
        theme::apply(&cc.egui_ctx, &initial_theme);

        if let Some(render_state) = cc.wgpu_render_state.as_ref() {
            // The 3D renderer owns its own offscreen reverse-Z depth texture,
            // so the egui swapchain blit pass needs no depth attachment (lighter + cleaner on WebGL2).
            vxid_render::init_renderer_with_depth(render_state, None);
        }

        log::info!("{APP_NAME} v{} started", env!("CARGO_PKG_VERSION"));
        Self {
            applied_theme: Some((initial_theme, state.settings.language)),
            state,
        }
    }

    /// Creates a [`VoxelIdApp`] from an existing [`EditorState`] (useful for headless tests).
    pub fn from_state(state: EditorState) -> Self {
        set_language(state.settings.language);
        Self {
            state,
            applied_theme: None,
        }
    }

    /// Immutable access to the editor state.
    #[inline]
    pub fn state(&self) -> &EditorState {
        &self.state
    }

    /// Mutable access to the editor state.
    #[inline]
    pub fn state_mut(&mut self) -> &mut EditorState {
        &mut self.state
    }

    /// Dispatches a single [`Action`] immediately on the editor state.
    pub fn dispatch(&mut self, action: Action) {
        self.state.dispatch(action);
        self.state.drain_doc_events();
    }

    /// Runs one complete UI frame on `ctx` without requiring an `eframe::Frame`.
    ///
    /// This method can be called directly in headless `egui::Context::run` tests!
    pub fn draw_ui(&mut self, ctx: &Context) {
        let layout_class = LayoutClass::of(ctx);
        let touch_mode = self
            .state
            .settings
            .touch_mode
            .unwrap_or_else(|| layout_class == LayoutClass::Phone);

        // 1. Apply theme & language only when changed (prevents per-frame font/style cache invalidation)
        let desired_theme = Theme {
            accent: self.state.settings.accent,
            ui_scale: self.state.settings.ui_scale,
            touch_mode,
        };
        if self.applied_theme != Some((desired_theme, self.state.settings.language)) {
            set_language(self.state.settings.language);
            theme::apply(ctx, &desired_theme);
            self.applied_theme = Some((desired_theme, self.state.settings.language));
        }

        // 1b. Drain async Web file picker uploads and OS/Browser drag-and-drop files
        platform::drain_pending_web_files(&mut self.state);
        platform::handle_dropped_files(ctx, &mut self.state);

        // 2. Frame timing, toast countdown, and animation playback tick
        let dt = ctx.input(|i| i.stable_dt.clamp(0.001, 0.1));
        let inst_fps = (1.0 / dt).clamp(1.0, 240.0);
        self.state.fps_estimate = self.state.fps_estimate * 0.9 + inst_fps * 0.1;

        for toast in &mut self.state.toasts {
            toast.ttl -= dt;
        }
        self.state.toasts.retain(|t| t.ttl > 0.0);
        if !self.state.toasts.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }

        if self.state.render_turntable && self.state.workspace == Workspace::Render {
            self.state.camera.orbit(dt * 42.0, 0.0);
            ctx.request_repaint();
        }

        if self
            .state
            .player
            .tick(&self.state.session.doc().library, dt)
        {
            if let Some(cur_clip) = self.state.player.current_clip() {
                if self.state.session.doc().library.active != Some(cur_clip) {
                    self.state.session.doc_mut_untracked().library.active = Some(cur_clip);
                }
            }
            ctx.request_repaint();
        }

        // 3. Keyboard shortcuts
        keymap::handle_shortcuts(ctx, &mut self.state);

        // 4. Panels layout (Desktop / Tablet vs Phone drawers)
        let panel_frame = Frame::new()
            .fill(palette::PANEL)
            .inner_margin(Margin::symmetric(6, 4));

        TopBottomPanel::top("vxid_top_bar")
            .frame(
                Frame::new()
                    .fill(palette::HEADER)
                    .inner_margin(Margin::symmetric(8, 4)),
            )
            .show(ctx, |ui| {
                panels::top_bar::show(ui, &mut self.state);
            });

        TopBottomPanel::bottom("vxid_status_bar")
            .frame(
                Frame::new()
                    .fill(palette::HEADER)
                    .inner_margin(Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
                panels::bottom_panel::show_status_bar(ui, &self.state);
            });

        if layout_class == LayoutClass::Phone {
            TopBottomPanel::bottom("vxid_mobile_tabs")
                .frame(panel_frame)
                .show(ctx, |ui| {
                    panels::bottom_panel::show_mobile_tab_bar(ui, &mut self.state);
                });

            if self.state.mobile_drawer != MobileDrawer::None {
                TopBottomPanel::bottom("vxid_mobile_drawer")
                    .resizable(true)
                    .default_height(240.0)
                    .frame(panel_frame)
                    .show(ctx, |ui| match self.state.mobile_drawer {
                        MobileDrawer::Tools => {
                            panels::left_panel::show_tools_and_brush_only(ui, &mut self.state);
                        }
                        MobileDrawer::Palette => {
                            panels::left_panel::show_palette_only(ui, &mut self.state);
                        }
                        MobileDrawer::Properties => {
                            panels::right_panel::show(ui, &mut self.state);
                        }
                        MobileDrawer::Timeline => {
                            panels::bottom_panel::show_timeline_and_library(ui, &mut self.state);
                        }
                        MobileDrawer::None => {}
                    });
            }
        } else {
            let show_timeline = self.state.workspace == Workspace::Animate
                || (self.state.workspace == Workspace::Render
                    && !self.state.session.doc().library.clips().is_empty());
            if show_timeline {
                TopBottomPanel::bottom("vxid_bottom_timeline")
                    .resizable(true)
                    .default_height(205.0)
                    .min_height(135.0)
                    .max_height(390.0)
                    .frame(panel_frame)
                    .show(ctx, |ui| {
                        panels::bottom_panel::show_timeline_and_library(ui, &mut self.state);
                    });
            }

            SidePanel::left("vxid_left_panel")
                .resizable(true)
                .default_width(262.0)
                .min_width(210.0)
                .max_width(420.0)
                .frame(panel_frame)
                .show(ctx, |ui| {
                    panels::left_panel::show(ui, &mut self.state);
                });

            SidePanel::right("vxid_right_panel")
                .resizable(true)
                .default_width(290.0)
                .min_width(225.0)
                .max_width(460.0)
                .frame(panel_frame)
                .show(ctx, |ui| {
                    panels::right_panel::show(ui, &mut self.state);
                });
        }

        CentralPanel::default()
            .frame(Frame::new().fill(palette::BG))
            .show(ctx, |ui| {
                panels::viewport::show(ui, &mut self.state);
            });

        // 5. Floating modal windows
        panels::modals::show_all(ctx, &mut self.state);

        // 6. Dispatch queued actions & drain DocEvents
        self.state.dispatch_queued();
    }
}

impl eframe::App for VoxelIdApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.draw_ui(ctx);
        if let Some(rs) = frame.wgpu_render_state() {
            if let Some(stats) = vxid_render::last_render_stats(rs) {
                self.state.last_stats = stats;
            }
        }
    }
}

/// Decodes the embedded application icon for the native window.
#[cfg(not(target_arch = "wasm32"))]
fn window_icon() -> Option<egui::IconData> {
    const ICON_PNG: &[u8] = include_bytes!("../../../assets/icons/icon-voxel-id-128.png");
    match image::load_from_memory_with_format(ICON_PNG, image::ImageFormat::Png) {
        Ok(image) => {
            let rgba = image.into_rgba8();
            let (width, height) = rgba.dimensions();
            Some(egui::IconData {
                rgba: rgba.into_raw(),
                width,
                height,
            })
        }
        Err(err) => {
            log::warn!("failed to decode the window icon: {err}");
            None
        }
    }
}

/// Native (Windows / Linux / macOS / Android / iOS) window and renderer options.
///
/// The 3D voxel viewport uses its own offscreen reverse-Z depth target, so the
/// swap-chain needs no extra depth buffer (`depth_buffer: 0`).
#[cfg(not(target_arch = "wasm32"))]
pub fn native_options() -> eframe::NativeOptions {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_app_id(APP_ID)
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([800.0, 520.0]);
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        depth_buffer: 0,
        multisampling: 0,
        centered: true,
        ..Default::default()
    }
}

/// Web (WASM) options: WebGPU when available, automatic WebGL2 fallback on HTTP/mobile.
#[cfg(target_arch = "wasm32")]
pub fn web_options() -> eframe::WebOptions {
    eframe::WebOptions {
        depth_buffer: 0,
        ..Default::default()
    }
}
