//! Android entry point (NativeActivity through winit / eframe).
//!
//! Built with `cargo apk build -p voxel-id --features android` (see `docs/BUILD.md`); the
//! `cdylib` is loaded by `android.app.NativeActivity`, which calls [`android_main`].

use winit::platform::android::activity::AndroidApp;

/// Called by `android-activity` on the native main thread.
#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("voxel-id"),
    );
    crate::crash::install_panic_hook();
    log::info!(
        "{} {} (android)",
        crate::APP_TITLE,
        env!("CARGO_PKG_VERSION")
    );

    let mut options = vxid_ui::native_options();
    options.android_app = Some(app);
    if let Err(err) = eframe::run_native(
        crate::APP_TITLE,
        options,
        Box::new(|cc| Ok(Box::new(vxid_ui::VoxelIdApp::new(cc)))),
    ) {
        log::error!("Voxel-ID terminated with an error: {err}");
    }
}
