//! The few things a computer and a browser do differently: choosing files and saving them.

pub struct Picked {
    pub name: String,
    pub bytes: Vec<u8>,
    /// Where it is, so that it can be read again when it changes. Not in a browser.
    pub path: Option<std::path::PathBuf>,
}

type Dropped = std::sync::Arc<dyn egui::DroppedFile + Send + Sync>;
pub type Inbox = std::sync::mpsc::Sender<Result<Picked, String>>;

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use super::*;

    pub fn open(inbox: Inbox, ctx: egui::Context) {
        std::thread::spawn(move || {
            let Some(paths) = rfd::FileDialog::new().add_filter("Drawings, photos and Gutenberg files", &["sketch", "svg", "pdf", "jpg", "jpeg", "png", "gutenberg", "burin"]).pick_files() else { return };
            for path in paths { let _ = inbox.send(read(&path)); }
            ctx.request_repaint();
        });
    }

    pub fn read(path: &std::path::Path) -> Result<Picked, String> {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = std::fs::read(path).map_err(|e| format!("{name} couldn’t be opened: {e}."))?;
        Ok(Picked { name, bytes, path: Some(path.into()) })
    }

    pub fn dropped(d: Dropped, inbox: Inbox, ctx: egui::Context) {
        let _ = inbox.send(read(d.path()));
        ctx.request_repaint();
    }

    /// Asks for a folder and puts the files there. `None` when nothing was chosen.
    pub fn save(files: Vec<(String, Vec<u8>)>, done: std::sync::mpsc::Sender<Result<String, String>>, ctx: egui::Context) {
        std::thread::spawn(move || {
            if let [(name, bytes)] = &files[..] {
                if let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() {
                    let _ = done.send(std::fs::write(&path, bytes).map(|_| format!("Saved {}.", path.display())).map_err(|e| e.to_string()));
                }
            } else if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                let all: Result<(), std::io::Error> = files.iter().try_for_each(|(n, b)| std::fs::write(folder.join(n), b));
                let _ = done.send(all.map(|_| format!("{} files in {}.", files.len(), folder.display())).map_err(|e| e.to_string()));
            }
            ctx.request_repaint();
        });
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    use super::*;
    use wasm_bindgen::{prelude::*, JsCast};

    // The page around the app supplies these two; see web/index.html.
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = gutenbergOpen, catch)]
        async fn js_open() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_name = gutenbergSave, catch)]
        async fn js_save(name: String, bytes: js_sys::Uint8Array) -> Result<JsValue, JsValue>;
    }

    pub fn open(inbox: Inbox, ctx: egui::Context) {
        wasm_bindgen_futures::spawn_local(async move {
            if let Ok(list) = js_open().await {
                for f in js_sys::Array::from(&list).iter() {
                    let get = |k: &str| js_sys::Reflect::get(&f, &k.into()).unwrap_or(JsValue::NULL);
                    if let (Some(name), Ok(bytes)) = (get("name").as_string(), get("bytes").dyn_into::<js_sys::Uint8Array>()) {
                        let _ = inbox.send(Ok(Picked { name, bytes: bytes.to_vec(), path: None }));
                    }
                }
            }
            ctx.request_repaint();
        });
    }

    pub fn dropped(d: Dropped, inbox: Inbox, ctx: egui::Context) {
        wasm_bindgen_futures::spawn_local(async move {
            let name = d.path().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let _ = inbox.send(d.bytes_async().await.map(|bytes| Picked { name, bytes, path: None }));
            ctx.request_repaint();
        });
    }

    pub fn save(files: Vec<(String, Vec<u8>)>, done: std::sync::mpsc::Sender<Result<String, String>>, ctx: egui::Context) {
        wasm_bindgen_futures::spawn_local(async move {
            let count = files.len();
            for (name, bytes) in files {
                if let Err(e) = js_save(name, js_sys::Uint8Array::from(&bytes[..])).await {
                    let _ = done.send(Err(e.as_string().unwrap_or("The browser didn’t save it.".into())));
                    ctx.request_repaint();
                    return;
                }
            }
            let _ = done.send(Ok(if count == 1 { "Saved.".into() } else { format!("{count} files saved.") }));
            ctx.request_repaint();
        });
    }
}

pub use here::*;
