// egui 0.38 renomme Id::new, WidgetType… : les anciens noms marchent encore.
#![allow(deprecated)]
#![allow(dead_code)]
#![windows_subsystem = "windows"]
mod app;
mod audio;
mod cam;
mod cmd;
mod dialogs;
mod drapeaux;
mod edit;
mod effects;
mod export;
mod gpu;
mod ia;
mod inspector;
mod keys;
mod library;
mod link;
mod media;
mod model;
mod nn;
mod ops;
mod plat;
mod son;
mod style;
mod text;
mod timeline;
mod viewer;
use eframe::egui;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().is_some_and(|x| x == "mcp") { link::bridge(); return; }
    if a.first().is_some_and(|x| x == "lance") { let _ = plat::detached(""); return; }
    let test = a.first().is_some_and(|x| x == "--selftest");
    let file = a.first().filter(|x| x.ends_with(".bouture") || x.ends_with(".montaj")).cloned();
    let mut vp = egui::ViewportBuilder::default().with_title("Bouture").with_inner_size([1440.0, 860.0]).with_min_inner_size([1080.0, 640.0]).with_maximized(!test).with_icon(icon());
    if test { vp = vp.with_visible(false); }
    let o = eframe::NativeOptions { viewport: vp, renderer: eframe::Renderer::Glow, persist_window: false, ..Default::default() };
    let r = eframe::run_native("Bouture", o, Box::new(move |cc| {
        let mut m = app::App::new(cc)?;
        if test { let s = m.selftest(); let _ = std::fs::write("selftest.txt", s); std::process::exit(0); }
        if plat::ffmpeg() == 0 { m.oops(media::missing()); }
        if let Some(f) = &file && let Err(e) = m.open(f) { m.oops(e); }
        Ok(Box::new(m))
    }));
    if let Err(e) = r { rfd::MessageDialog::new().set_title("Bouture").set_description(format!("Bouture ne peut pas démarrer : {e}")).show(); }
}
fn icon() -> egui::IconData { egui::IconData { rgba: include_bytes!("../assets/icone.rgba").to_vec(), width: 128, height: 128 } }
