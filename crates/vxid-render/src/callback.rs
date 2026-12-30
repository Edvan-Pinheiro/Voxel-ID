//! Integration between [`ViewportRenderer`] and [`egui_wgpu`].
//!
//! * Call [`init_renderer`] once when creating the application (with `cc.wgpu_render_state`)
//!   to register [`ViewportRenderer`] inside [`egui_wgpu::Renderer::callback_resources`].
//! * Every frame, pass the result of [`viewport_callback`] to `ui.painter().add(...)`.

use crate::renderer::{FrameParams, OwnedFrameData, RenderStats, ViewportRenderer};

/// Registers a newly created [`ViewportRenderer`] inside `render_state`'s
/// `callback_resources` map.
pub fn init_renderer(render_state: &egui_wgpu::RenderState) {
    let renderer = ViewportRenderer::from_render_state(render_state);
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(renderer);
}

/// Registers a [`ViewportRenderer`] with an explicit blit depth attachment format.
pub fn init_renderer_with_depth(
    render_state: &egui_wgpu::RenderState,
    blit_depth_format: Option<wgpu::TextureFormat>,
) {
    let renderer = ViewportRenderer::with_blit_depth(
        &render_state.device,
        render_state.target_format,
        blit_depth_format,
    );
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(renderer);
}

/// Reads the [`RenderStats`] of the most recent frame from `render_state`, if a
/// [`ViewportRenderer`] is registered.
pub fn last_render_stats(render_state: &egui_wgpu::RenderState) -> Option<RenderStats> {
    render_state
        .renderer
        .read()
        .callback_resources
        .get::<ViewportRenderer>()
        .map(ViewportRenderer::stats)
}

struct ViewportPaintCallback {
    rect: egui::Rect,
    data: OwnedFrameData,
}

impl egui_wgpu::CallbackTrait for ViewportPaintCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &egui_wgpu::ScreenDescriptor,
        egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let ppp = screen_descriptor.pixels_per_point.max(0.1);
        let left = (self.rect.min.x * ppp).round() as i32;
        let right = (self.rect.max.x * ppp).round() as i32;
        let top = (self.rect.min.y * ppp).round() as i32;
        let bottom = (self.rect.max.y * ppp).round() as i32;
        let width = (right - left).max(1) as u32;
        let height = (bottom - top).max(1) as u32;

        if callback_resources.get::<ViewportRenderer>().is_none() {
            #[cfg(target_arch = "wasm32")]
            let fallback_format = wgpu::TextureFormat::Rgba8Unorm;
            #[cfg(not(target_arch = "wasm32"))]
            let fallback_format = wgpu::TextureFormat::Bgra8Unorm;
            callback_resources.insert(ViewportRenderer::with_blit_depth(
                device,
                fallback_format,
                None,
            ));
        }

        if let Some(renderer) = callback_resources.get_mut::<ViewportRenderer>() {
            renderer.prepare_owned(device, queue, egui_encoder, width, height, &self.data);
        }

        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(renderer) = callback_resources.get::<ViewportRenderer>() {
            renderer.blit(render_pass);
        }
    }
}

/// Builds an [`egui::PaintCallback`] that renders the 3D voxel viewport into `rect`.
///
/// In `prepare`, the scene is rendered into an offscreen color + reverse-Z depth target.
/// In `paint`, the resolved offscreen texture is blitted into `egui`'s render pass.
pub fn viewport_callback(rect: egui::Rect, params: FrameParams<'_>) -> egui::PaintCallback {
    let data = OwnedFrameData::from_params(&params);
    egui_wgpu::Callback::new_paint_callback(rect, ViewportPaintCallback { rect, data })
}
