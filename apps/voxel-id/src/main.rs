//! Native desktop / iOS entry point for Voxel-ID.
//!
//! Sets up crash reporting and structured logging, then launches `vxid_ui::VoxelIdApp`
//! through `eframe::run_native`.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    voxel_id_app::crash::install_panic_hook();

    #[cfg(not(target_os = "android"))]
    {
        let env = env_logger::Env::default().default_filter_or("info,wgpu_core=warn,wgpu_hal=warn");
        let _ = env_logger::Builder::from_env(env).try_init();
    }

    log::info!(
        "Starting {} v{} ({}/{})",
        voxel_id_app::APP_TITLE,
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );

    eframe::run_native(
        voxel_id_app::APP_TITLE,
        vxid_ui::native_options(),
        Box::new(|cc| Ok(Box::new(vxid_ui::VoxelIdApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
