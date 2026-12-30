//! Web (WASM) entry point.
//!
//! `index.html` contains `<canvas id="voxel_id_canvas">` and a `#loading` overlay. wasm-bindgen
//! calls [`start`] automatically once the module is instantiated (Trunk generates the loader).

use wasm_bindgen::prelude::*;

/// Id of the canvas the editor is mounted on.
const CANVAS_ID: &str = "voxel_id_canvas";
/// Id of the HTML loading overlay that is removed once the app runs.
const LOADING_ID: &str = "loading";

/// WASM start function: installs panic/log hooks and mounts the editor on the canvas.
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    // Ignore the error: a logger may already be installed (e.g. hot reload).
    eframe::WebLogger::init(log::LevelFilter::Info).ok();
    log::info!("{} {} (web)", crate::APP_TITLE, env!("CARGO_PKG_VERSION"));

    wasm_bindgen_futures::spawn_local(async {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            log::error!("no browser document available");
            return;
        };
        let Some(canvas) = document
            .get_element_by_id(CANVAS_ID)
            .and_then(|el| el.dyn_into::<web_sys::HtmlCanvasElement>().ok())
        else {
            log::error!("missing <canvas id=\"{CANVAS_ID}\"> in index.html");
            return;
        };

        let result = eframe::WebRunner::new()
            .start(
                canvas,
                vxid_ui::web_options(),
                Box::new(|cc| Ok(Box::new(vxid_ui::VoxelIdApp::new(cc)))),
            )
            .await;

        if let Some(loading) = document.get_element_by_id(LOADING_ID) {
            match result {
                Ok(()) => loading.remove(),
                Err(err) => {
                    log::error!("failed to start Voxel-ID: {err:?}");
                    loading.set_inner_html(
                        "<p class=\"error\">Nao foi possivel iniciar o Voxel-ID.<br>\
                         Seu navegador precisa de suporte a WebGL2 ou WebGPU (verifique aceleracao de hardware).</p>",
                    );
                }
            }
        }
    });
}
