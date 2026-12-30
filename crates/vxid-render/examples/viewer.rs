//! Minimal interactive `eframe` + `vxid-render` viewport viewer example.

use glam::{IVec3, UVec3, Vec2, Vec3};
use vxid_core::palette::Palette;
use vxid_core::voxel::{Voxel, VoxelModel};
use vxid_render::{
    init_renderer, last_render_stats, viewport_callback, FrameParams, ModelChange, OrbitCamera,
    ViewPreset,
};

fn build_demo_model() -> VoxelModel {
    let mut model = VoxelModel::new(UVec3::splat(32)).expect("valid bounds");
    // Ground island base
    for y in 6..26 {
        for x in 6..26 {
            let dx = (x - 16) as f32;
            let dy = (y - 16) as f32;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 10.0 {
                let h = ((10.5 - dist) * 0.6).ceil() as i32;
                for z in 0..h.max(1) {
                    let color = if z == h - 1 { 85 } else { 220 };
                    model.set(IVec3::new(x, y, z), Voxel::new(color));
                }
            }
        }
    }
    // Central tower
    for z in 4..18 {
        for y in 13..19 {
            for x in 13..19 {
                let edge = x == 13 || x == 18 || y == 13 || y == 18;
                let color = if edge { 4 } else { 2 };
                model.set(IVec3::new(x, y, z), Voxel::new(color));
            }
        }
    }
    // Floating crystal (part 1)
    for z in 20i32..26 {
        let r: i32 = (2 - (z - 23).abs()).max(0);
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() + dy.abs() <= r {
                    model.set(IVec3::new(16 + dx, 16 + dy, z), Voxel::with_part(248, 1));
                }
            }
        }
    }
    model
}

struct ViewerApp {
    model: VoxelModel,
    palette: Palette,
    camera: OrbitCamera,
    first_frame: bool,
    wireframe: bool,
    show_grid: bool,
    show_bounds: bool,
    ambient_occlusion: bool,
    time: f32,
}

impl ViewerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        if let Some(rs) = cc.wgpu_render_state.as_ref() {
            init_renderer(rs);
        }
        let model = build_demo_model();
        let mut camera = OrbitCamera::new(Vec3::new(16.0, 16.0, 10.0), 48.0);
        camera.frame_bounds_instant(Vec3::ZERO, model.size().as_vec3());
        Self {
            model,
            palette: Palette::default(),
            camera,
            first_frame: true,
            wireframe: false,
            show_grid: true,
            show_bounds: true,
            ambient_occlusion: true,
            time: 0.0,
        }
    }
}

impl eframe::App for ViewerApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        self.time += dt;
        if self.camera.update(dt) {
            ctx.request_repaint();
        }

        egui::TopBottomPanel::top("viewer_toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Voxel-ID Viewer");
                ui.separator();
                for (label, preset) in [
                    ("Front", ViewPreset::Front),
                    ("Right", ViewPreset::Right),
                    ("Top", ViewPreset::Top),
                    ("Iso", ViewPreset::Iso),
                ] {
                    if ui.button(label).clicked() {
                        self.camera.set_view(preset);
                    }
                }
                if ui
                    .button(if self.camera.ortho { "Ortho" } else { "Persp" })
                    .clicked()
                {
                    self.camera.toggle_ortho();
                }
                ui.separator();
                ui.checkbox(&mut self.show_grid, "Grid");
                ui.checkbox(&mut self.show_bounds, "Bounds");
                ui.checkbox(&mut self.wireframe, "Wireframe");
                ui.checkbox(&mut self.ambient_occlusion, "AO");

                if let Some(rs) = frame.wgpu_render_state() {
                    if let Some(stats) = last_render_stats(rs) {
                        ui.separator();
                        ui.label(format!(
                            "Chunks: {} | Quads: {} | Tris: {}",
                            stats.cached_chunks, stats.quads, stats.triangles
                        ));
                    }
                }
            });
        });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());

                let vp_px = Vec2::new(rect.width().max(1.0), rect.height().max(1.0));
                if response.dragged_by(egui::PointerButton::Primary) {
                    let d = response.drag_delta();
                    self.camera.orbit(d.x, d.y);
                } else if response.dragged_by(egui::PointerButton::Middle)
                    || response.dragged_by(egui::PointerButton::Secondary)
                {
                    let d = response.drag_delta();
                    self.camera.pan(Vec2::new(d.x, d.y), vp_px);
                }

                if response.hovered() {
                    let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
                    if scroll.abs() > 0.0 {
                        self.camera.zoom(scroll * 0.02);
                    }
                }

                let change = if self.first_frame {
                    self.first_frame = false;
                    ModelChange::All
                } else {
                    ModelChange::None
                };

                let params = FrameParams::new(&self.model, &self.palette, self.camera.clone())
                    .with_change(change)
                    .with_grid(self.show_grid)
                    .with_bounds(self.show_bounds)
                    .with_wireframe(self.wireframe)
                    .with_ambient_occlusion(self.ambient_occlusion)
                    .with_time(self.time);

                ui.painter().add(viewport_callback(rect, params));
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Voxel-ID Render Viewer")
            .with_inner_size([1100.0, 720.0]),
        renderer: eframe::Renderer::Wgpu,
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::run_native(
        "vxid-render-viewer",
        options,
        Box::new(|cc| Ok(Box::new(ViewerApp::new(cc)))),
    )
}
