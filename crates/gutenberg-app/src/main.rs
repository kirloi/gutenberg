#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod checks;
mod draw;
mod edit;
mod forms;
mod inspect;
mod kern;
mod layers;
mod logo;
mod paper;
mod parts;
mod platform;
mod settings;
#[cfg(test)]
mod shots;
mod start;
mod tabs;
mod theme;
mod tools;
mod tracing;
mod window;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Gutenberg").with_inner_size([1180.0, 760.0]).with_min_inner_size([380.0, 560.0]).with_app_id("io.github.kirloi.gutenberg")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../../../packaging/icon.png")).expect("the icon is part of the app")),
        ..Default::default()
    };
    eframe::run_native("Gutenberg", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    let canvas = web_sys::window().unwrap().document().unwrap().get_element_by_id("gutenberg").unwrap().dyn_into::<web_sys::HtmlCanvasElement>().unwrap();
    wasm_bindgen_futures::spawn_local(async {
        eframe::WebRunner::new().start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(app::App::new(cc))))).await.expect("the app starts");
    });
}
