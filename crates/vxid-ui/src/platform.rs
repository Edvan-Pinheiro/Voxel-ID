//! Platform file dialog, drag-and-drop, and browser download/upload integration
//! (`rfd` on desktop, real DOM Blob downloads + file input picker on Web/WASM).

use vxid_i18n::t;
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
use vxid_io::save_project;
#[cfg(not(target_os = "android"))]
use vxid_io::{export, palette_from_png};
#[cfg(any(target_arch = "wasm32", target_os = "android"))]
use vxid_io::ExportFile;
use vxid_io::{palette_to_png, FormatId};

use crate::actions::Action;
use crate::state::EditorState;

/// What to do with a file chosen in the browser `<input type="file">` picker.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
enum WebImportKind {
    AutoProject,
    Format(FormatId),
    PalettePng,
}

#[cfg(target_arch = "wasm32")]
struct PendingWebFile {
    name: String,
    bytes: Vec<u8>,
    kind: WebImportKind,
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static PENDING_WEB_FILES: std::cell::RefCell<Vec<PendingWebFile>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Minimal standard Base64 encoder for passing binary files to the Android WebView SAF bridge.
#[cfg(target_arch = "wasm32")]
fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Triggers a real browser file download using a temporary Blob URL, or delegates to the native
/// Android Storage Access Framework bridge (`window.VoxelAndroid.saveFile`) when running inside
/// the Voxel-ID Android Tablet app.
#[cfg(target_arch = "wasm32")]
fn trigger_web_download(filename: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    use wasm_bindgen::{JsCast, JsValue};

    let window = web_sys::window().ok_or_else(|| "no window".to_owned())?;
    if let Ok(bridge) = js_sys::Reflect::get(&window, &JsValue::from_str("VoxelAndroid")) {
        if bridge.is_object() {
            if let Ok(save_fn) = js_sys::Reflect::get(&bridge, &JsValue::from_str("saveFile")) {
                if let Some(func) = save_fn.dyn_ref::<js_sys::Function>() {
                    let b64 = encode_base64(bytes);
                    func.call3(
                        &bridge,
                        &JsValue::from_str(filename),
                        &JsValue::from_str(mime),
                        &JsValue::from_str(&b64),
                    )
                    .map_err(|e| format!("{e:?}"))?;
                    return Ok(());
                }
            }
        }
    }

    let document = window.document().ok_or_else(|| "no document".to_owned())?;
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());

    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag)
        .map_err(|e| format!("{e:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|e| format!("{e:?}"))?;

    let anchor = document
        .create_element("a")
        .map_err(|e| format!("{e:?}"))?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|e| format!("{e:?}"))?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor.set_attribute("style", "display:none").ok();
    if let Some(body) = document.body() {
        let _ = body.append_child(&anchor);
        anchor.click();
        let _ = body.remove_child(&anchor);
    } else {
        anchor.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

/// Opens a native browser `<input type="file">` picker and queues the loaded bytes.
#[cfg(target_arch = "wasm32")]
fn trigger_web_file_picker(accept: &str, kind: WebImportKind) -> Result<(), String> {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let window = web_sys::window().ok_or_else(|| "no window".to_owned())?;
    let document = window.document().ok_or_else(|| "no document".to_owned())?;
    let input = document
        .create_element("input")
        .map_err(|e| format!("{e:?}"))?
        .dyn_into::<web_sys::HtmlInputElement>()
        .map_err(|e| format!("{e:?}"))?;
    input.set_type("file");
    input.set_accept(accept);
    input.set_attribute("style", "display:none").ok();

    let input_for_cb = input.clone();
    let onchange = Closure::<dyn FnMut(web_sys::Event)>::new(move |_ev: web_sys::Event| {
        let Some(files) = input_for_cb.files() else {
            return;
        };
        let Some(file) = files.get(0) else {
            return;
        };
        let name = file.name();
        let Ok(reader) = web_sys::FileReader::new() else {
            return;
        };
        let reader_for_load = reader.clone();
        let onload = Closure::<dyn FnMut(web_sys::Event)>::new(move |_e: web_sys::Event| {
            if let Ok(result) = reader_for_load.result() {
                let u8arr = js_sys::Uint8Array::new(&result);
                let mut bytes = vec![0u8; u8arr.length() as usize];
                u8arr.copy_to(&mut bytes);
                PENDING_WEB_FILES.with(|q| {
                    q.borrow_mut().push(PendingWebFile {
                        name: name.clone(),
                        bytes,
                        kind,
                    });
                });
            }
        });
        reader.set_onload(Some(onload.as_ref().unchecked_ref()));
        onload.forget();
        let _ = reader.read_as_array_buffer(&file);
    });
    input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
    onchange.forget();

    if let Some(body) = document.body() {
        let _ = body.append_child(&input);
        input.click();
        let _ = body.remove_child(&input);
    } else {
        input.click();
    }
    Ok(())
}

/// Processes any files asynchronously loaded from the browser file picker (no-op on desktop).
pub fn drain_pending_web_files(state: &mut EditorState) {
    #[cfg(target_arch = "wasm32")]
    {
        let items: Vec<PendingWebFile> =
            PENDING_WEB_FILES.with(|q| std::mem::take(&mut *q.borrow_mut()));
        for item in items {
            apply_loaded_file(state, &item.name, item.bytes, item.kind);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = state;
    }
}

#[cfg(target_arch = "wasm32")]
fn apply_loaded_file(
    state: &mut EditorState,
    filename: &str,
    bytes: Vec<u8>,
    kind: WebImportKind,
) {
    match kind {
        WebImportKind::PalettePng => match palette_from_png(&bytes) {
            Ok(pal) => {
                state.session.edit_palette("Load Palette", false, |p| {
                    *p = pal;
                });
                state.push_toast(t!("palette.load"), false);
            }
            Err(err) => state.push_toast(t!("msg.error", error = err), true),
        },
        WebImportKind::Format(format) => {
            let stem = std::path::Path::new(filename)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Imported")
                .to_owned();
            state.dispatch(Action::ImportBytes {
                format,
                name: stem,
                bytes,
            });
        }
        WebImportKind::AutoProject => {
            let path = std::path::Path::new(filename);
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("vxid");
            let format = vxid_io::format_for_extension(ext).unwrap_or(FormatId::Vxid);
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Project")
                .to_owned();
            state.dispatch(Action::ImportBytes {
                format,
                name: stem,
                bytes,
            });
        }
    }
}

/// Imports `.vxid`, `.vox`, or `.png` files dropped onto the application window (desktop and web).
pub fn handle_dropped_files(ctx: &egui::Context, state: &mut EditorState) {
    let dropped = ctx.input(|i| i.raw.dropped_files.clone());
    if dropped.is_empty() {
        return;
    }
    for file in dropped {
        let name_str = if !file.name.is_empty() {
            file.name.clone()
        } else if let Some(ref p) = file.path {
            p.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("dropped.vxid")
                .to_owned()
        } else {
            "dropped.vxid".to_owned()
        };

        let bytes_opt: Option<Vec<u8>> = if let Some(bytes) = file.bytes {
            Some(bytes.to_vec())
        } else if let Some(ref path) = file.path {
            #[cfg(not(target_arch = "wasm32"))]
            {
                std::fs::read(path).ok()
            }
            #[cfg(target_arch = "wasm32")]
            {
                let _ = path;
                None
            }
        } else {
            None
        };

        if let Some(bytes) = bytes_opt {
            let path = std::path::Path::new(&name_str);
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("vxid");
            let format = vxid_io::format_for_extension(ext).unwrap_or(FormatId::Vxid);
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Project")
                .to_owned();
            state.dispatch(Action::ImportBytes {
                format,
                name: stem,
                bytes,
            });
        }
    }
}

/// Opens a file dialog to load a `.vxid` (or `.vox` / `.png`) project.
pub fn open_project_dialog(state: &mut EditorState) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Voxel-ID Project", &["vxid", "vox", "png"])
            .pick_file()
        {
            match std::fs::read(&path) {
                Ok(bytes) => {
                    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("vxid");
                    let format = vxid_io::format_for_extension(ext).unwrap_or(FormatId::Vxid);
                    let name = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Project")
                        .to_owned();
                    if format == FormatId::Vxid {
                        state.project_path = Some(path);
                    }
                    state.dispatch(Action::ImportBytes {
                        format,
                        name,
                        bytes,
                    });
                }
                Err(err) => {
                    state.push_toast(t!("msg.error", error = err), true);
                }
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Err(err) = trigger_web_file_picker(".vxid,.vox,.png", WebImportKind::AutoProject) {
            state.push_toast(t!("msg.error", error = err), true);
        }
    }
    #[cfg(target_os = "android")]
    {
        state.push_toast(t!("io.import"), false);
    }
}

/// Saves the project to `state.project_path` if set, otherwise opens Save As.
pub fn save_project_current_or_dialog(state: &mut EditorState) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        if let Some(path) = state.project_path.clone() {
            save_project_to_path(state, &path);
        } else {
            save_project_as_dialog(state);
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        export_dialog(state, FormatId::Vxid);
    }
    #[cfg(target_os = "android")]
    {
        state.dispatch(Action::ExportToMemory(FormatId::Vxid));
    }
}

/// Opens a Save As dialog for `.vxid`.
pub fn save_project_as_dialog(state: &mut EditorState) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        let default_name = format!("{}.vxid", state.session.doc().meta.name);
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("Voxel-ID Project (.vxid)", &["vxid"])
            .save_file()
        {
            save_project_to_path(state, &path);
            state.project_path = Some(path);
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        export_dialog(state, FormatId::Vxid);
    }
    #[cfg(target_os = "android")]
    {
        state.dispatch(Action::ExportToMemory(FormatId::Vxid));
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn save_project_to_path(state: &mut EditorState, path: &std::path::Path) {
    match save_project(state.session.doc()) {
        Ok(bytes) => match std::fs::write(path, bytes) {
            Ok(()) => {
                state.session.mark_saved();
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("project.vxid");
                state.push_toast(t!("msg.saved", name = name), false);
            }
            Err(err) => state.push_toast(t!("msg.error", error = err), true),
        },
        Err(err) => state.push_toast(t!("msg.error", error = err), true),
    }
}

/// Opens an import file dialog for `format`.
pub fn import_dialog(state: &mut EditorState, format: FormatId) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        let info = format.info();
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(info.name, info.extensions)
            .pick_file()
        {
            match std::fs::read(&path) {
                Ok(bytes) => {
                    let name = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Imported")
                        .to_owned();
                    state.dispatch(Action::ImportBytes {
                        format,
                        name,
                        bytes,
                    });
                }
                Err(err) => state.push_toast(t!("msg.error", error = err), true),
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let info = format.info();
        let accept = info
            .extensions
            .iter()
            .map(|e| format!(".{e}"))
            .collect::<Vec<_>>()
            .join(",");
        if let Err(err) = trigger_web_file_picker(&accept, WebImportKind::Format(format)) {
            state.push_toast(t!("msg.error", error = err), true);
        }
    }
    #[cfg(target_os = "android")]
    {
        let _ = format;
        state.push_toast(t!("io.import"), false);
    }
}

/// Opens an export file dialog for `format` (or downloads directly in the browser on Web).
pub fn export_dialog(state: &mut EditorState, format: FormatId) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        if format == FormatId::Vxid {
            save_project_as_dialog(state);
            return;
        }
        let info = format.info();
        let ext = info.extensions.first().copied().unwrap_or("bin");
        let default_name = format!("{}.{ext}", state.session.doc().meta.name);
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter(info.name, info.extensions)
            .save_file()
        {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("model")
                .to_owned();
            let opts = state.export_options.clone().with_base_name(stem);
            match export(format, state.session.doc(), &opts) {
                Ok(files) => {
                    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
                    for (idx, file) in files.iter().enumerate() {
                        let out_path = if idx == 0 {
                            path.clone()
                        } else {
                            parent.join(&file.name)
                        };
                        if let Err(err) = std::fs::write(&out_path, &file.bytes) {
                            state.push_toast(t!("msg.error", error = err), true);
                            return;
                        }
                    }
                    state.last_exported_files = files;
                    let display = path.display().to_string();
                    state.push_toast(t!("msg.exported", path = display), false);
                }
                Err(err) => state.push_toast(t!("msg.error", error = err), true),
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let base = state.session.doc().meta.name.clone();
        let opts = state.export_options.clone().with_base_name(base);
        let res = if format == FormatId::Vxid {
            vxid_io::save_project(state.session.doc()).map(|bytes| {
                vec![ExportFile {
                    name: format!("{}.vxid", opts.base_name),
                    bytes,
                    mime: "application/octet-stream",
                }]
            })
        } else {
            export(format, state.session.doc(), &opts)
        };
        match res {
            Ok(files) => {
                let mut first_name = String::new();
                for file in &files {
                    if first_name.is_empty() {
                        first_name = file.name.clone();
                    }
                    if let Err(err) = trigger_web_download(&file.name, file.mime, &file.bytes) {
                        state.push_toast(t!("msg.error", error = err), true);
                        return;
                    }
                }
                if format == FormatId::Vxid {
                    state.session.mark_saved();
                }
                state.last_exported_files = files;
                state.push_toast(t!("msg.exported", path = first_name), false);
            }
            Err(err) => state.push_toast(t!("msg.error", error = err), true),
        }
    }
    #[cfg(target_os = "android")]
    {
        state.dispatch(Action::ExportToMemory(format));
    }
}

/// Loads a 256-color palette from a `.png` file.
pub fn load_palette_dialog(state: &mut EditorState) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG Palette (.png)", &["png"])
            .pick_file()
        {
            match std::fs::read(&path) {
                Ok(bytes) => match palette_from_png(&bytes) {
                    Ok(pal) => {
                        state.session.edit_palette("Load Palette", false, |p| {
                            *p = pal;
                        });
                        state.push_toast(t!("palette.load"), false);
                    }
                    Err(err) => state.push_toast(t!("msg.error", error = err), true),
                },
                Err(err) => state.push_toast(t!("msg.error", error = err), true),
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Err(err) = trigger_web_file_picker(".png", WebImportKind::PalettePng) {
            state.push_toast(t!("msg.error", error = err), true);
        }
    }
    #[cfg(target_os = "android")]
    {
        state.push_toast(t!("palette.load"), false);
    }
}

/// Exports the 256-color palette as a `.png` image.
pub fn save_palette_dialog(state: &mut EditorState) {
    match palette_to_png(&state.session.doc().palette) {
        Ok(bytes) => {
            #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
            {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("palette.png")
                    .add_filter("PNG Image (.png)", &["png"])
                    .save_file()
                {
                    match std::fs::write(&path, &bytes) {
                        Ok(()) => {
                            let display = path.display().to_string();
                            state.push_toast(t!("msg.exported", path = display), false);
                        }
                        Err(err) => state.push_toast(t!("msg.error", error = err), true),
                    }
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                if let Err(err) = trigger_web_download("palette.png", "image/png", &bytes) {
                    state.push_toast(t!("msg.error", error = err), true);
                    return;
                }
                state.last_exported_files = vec![ExportFile {
                    name: "palette.png".into(),
                    bytes,
                    mime: "image/png",
                }];
                state.push_toast(t!("msg.exported", path = "palette.png"), false);
            }
            #[cfg(target_os = "android")]
            {
                state.last_exported_files = vec![ExportFile {
                    name: "palette.png".into(),
                    bytes,
                    mime: "image/png",
                }];
                state.push_toast(t!("msg.exported", path = "palette.png"), false);
            }
        }
        Err(err) => state.push_toast(t!("msg.error", error = err), true),
    }
}

/// Saves a studio-rendered PNG image or sprite-sheet via native Save dialog (or browser download on Web).
pub fn save_rendered_png_dialog(state: &mut EditorState, default_name: &str, bytes: &[u8]) {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("PNG Image (.png)", &["png"])
            .save_file()
        {
            match std::fs::write(&path, bytes) {
                Ok(()) => {
                    let display = path.display().to_string();
                    state.push_toast(t!("msg.exported", path = display), false);
                }
                Err(err) => state.push_toast(t!("msg.error", error = err), true),
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        if let Err(err) = trigger_web_download(default_name, "image/png", bytes) {
            state.push_toast(t!("msg.error", error = err), true);
            return;
        }
        state.push_toast(t!("msg.exported", path = default_name), false);
    }
    #[cfg(target_os = "android")]
    {
        let _ = bytes;
        state.push_toast(t!("msg.exported", path = default_name), false);
    }
}
