//! Panneau de droite : tous les réglages de la sélection.
use crate::app::*;
use crate::model::{Clip, Ease, Kind, Media, PARAMS, Project, param};
use crate::style::*;
use crate::{edit, effects, ops};
use eframe::egui::*;

/// unité affichée : (facteur, suffixe, décimales)
pub fn unit(id: &str) -> (f32, &'static str, usize) {
    match id {
        "vol" => (1.0, " dB", 1), "fadein" | "fadeout" | "in_dur" | "out_dur" | "combo_dur" => (1.0, " s", 2), "spd" => (1.0, "×", 2), "rot" | "mrot" => (1.0, "°", 1), "pitch" => (1.0, " ½t", 1),
        "size" => (1.0, "", 1), "lh" | "fspd" => (1.0, "×", 2),
        _ => (100.0, "", 0),
    }
}
/// Largeur des noms de réglages.
const LAB: f32 = 114.0;
impl App {
    fn cur(&self) -> Option<Clip> { self.ed.sel.first().and_then(|i| self.ed.p.clip(*i)).cloned() }
    fn sl(&mut self, ui: &mut Ui, c: &Clip, id: &'static str) { self.slr(ui, c, id, None); }
    /// Curseur + valeur + losange d'image-clé.
    fn slr(&mut self, ui: &mut Ui, c: &Clip, id: &str, range: Option<(f32, f32)>) {
        let Some(p) = param(id) else { return };
        let (lo, hi) = range.unwrap_or((p.min, p.max));
        let t = (self.ed.head - c.start).clamp(0.0, c.dur);
        let mut v = c.v(id, t);
        let (k, suf, dec) = unit(if p.group == "fxk" { p.id } else { id });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0; ui.spacing_mut().interact_size.y = 22.0; ui.spacing_mut().button_padding.y = 1.0; ui.set_min_height(22.0);
            let (r, lp) = ui.allocate_exact_size(vec2(LAB, 22.0), Sense::click());
            ui.painter().galley(r.left_center() - vec2(0.0, 8.0), elide(ui, p.label, 12.0, LAB, TEXT), TEXT);
            let w = (ui.available_width() - 58.0 - 26.0).max(40.0);
            ui.spacing_mut().slider_width = w;
            let old = v;
            let a = ui.add(Slider::new(&mut v, lo..=hi).show_value(false).clamping(SliderClamping::Never));
            a.widget_info(|| WidgetInfo::slider(true, v as f64, p.label));
            let mut d = v * k;
            let b = ui.add_sized(vec2(54.0, 22.0), DragValue::new(&mut d).range(p.min * k..=p.max * k).speed((hi - lo) * k / 300.0).max_decimals(dec).suffix(suf));
            if b.changed() { v = d / k; }
            if lp.on_hover_text("Double-clic : valeur d'origine").double_clicked() || a.double_clicked() { v = p.def; }
            if (v - old).abs() > 1e-7 { self.put(id, v); }
            if p.group == "anim" || p.group == "flag" || matches!(id, "fadein" | "fadeout" | "pitch" | "denoise" | "enhance" | "duck" | "vfx_amt") { ui.add_space(20.0); return; }
            let on = c.k.get(id).is_some_and(|k| !k.is_empty());
            let here = c.k.get(id).and_then(|k| k.iter().find(|k| (k.t - t).abs() < 0.02)).copied();
            let (r, kp) = ui.allocate_exact_size(vec2(18.0, 22.0), Sense::click());
            ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::DIAMOND, icf(12.0), if here.is_some() { ACC } else if on { TEXT } else if kp.hovered() { TEXT } else { HOVER });
            if here.is_some() { ui.painter().circle_filled(r.center(), 2.0, ACC); }
            kp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Image clé {}", p.label)));
            let kp = kp.on_hover_text(if here.is_some() { "Retirer l'image clé (clic droit : accélération)" } else { "Ajouter une image clé ici" });
            if kp.clicked() { let h = self.ed.head; self.ed.edit("", |c| { let t = (h - c.start).clamp(0.0, c.dur); if here.is_some() { if let Some(k) = c.k.get_mut(id) { let v = c.p.get(id).copied(); let _ = v; k.retain(|k| (k.t - t).abs() >= 0.02); } if c.k.get(id).is_some_and(|k| k.is_empty()) { c.k.remove(id); c.set(id, v, 0.0); } } else { let v = c.v(id, t); c.set_key(id, t, v, None); } }); }
            kp.context_menu(|ui| {
                if let Some(q) = here { for (e, l) in Ease::every() { if ui.selectable_label(q.e == e, l).clicked() { let h = self.ed.head; self.ed.edit("", |c| { let t = h - c.start; let v = c.v(id, t); c.set_key(id, t, v, Some(e)); }); ui.close(); } } ui.separator(); }
                if on && ui.button("Courbe à la main…").clicked() { self.ks.open = true; self.ks.cur = id.to_string(); ui.close(); }
                if on && ui.button("Image clé précédente").clicked() { if let Some(q) = c.k[id].iter().rev().find(|k| k.t < t - 0.02) { self.seek(c.start + q.t); } ui.close(); }
                if on && ui.button("Image clé suivante").clicked() { if let Some(q) = c.k[id].iter().find(|k| k.t > t + 0.02) { self.seek(c.start + q.t); } ui.close(); }
                if on && ui.button("Tout effacer").clicked() { self.ed.edit("", |c| { c.k.remove(id); c.set(id, v, 0.0); }); ui.close(); }
            });
        });
    }
    fn put(&mut self, id: &str, v: f32) { let h = self.ed.head; self.ed.edit(id, |c| { let t = (h - c.start).clamp(0.0, c.dur); c.set(id, v, t); }); }
    fn puts(&mut self, id: &str, v: &str) { self.ed.edit(id, |c| c.set_str(id, v)); }
    fn reset_ids(&mut self, ids: &[&str]) { self.ed.edit("", |c| for i in ids { c.p.remove(*i); c.k.remove(*i); c.s.remove(*i); }); }
    fn reset_groups(&mut self, g: &[&str]) { let v: Vec<&str> = PARAMS.iter().filter(|p| g.contains(&p.group)).map(|p| p.id).collect(); self.reset_ids(&v); }
    fn color(&mut self, ui: &mut Ui, c: &Clip, id: &'static str, label: &str) {
        let mut v = col(c.st(id));
        ui.horizontal(|ui| { ui.add_sized(vec2(LAB, 20.0), Label::new(RichText::new(label).size(12.0)).halign(Align::LEFT)); if ui.color_edit_button_srgba(&mut v).changed() { self.puts(id, &unhex(v)); } });
    }
    fn combo(&mut self, ui: &mut Ui, c: &Clip, id: &'static str, label: &str, v: &[(&str, &str)]) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(LAB, 22.0), Sense::hover()); ui.painter().galley(r.left_center() - vec2(0.0, 8.0), elide(ui, label, 12.0, LAB, TEXT), TEXT);
            let cur = c.st(id).to_string();
            ComboBox::from_id_salt(id).width(ui.available_width() - 12.0).height(320.0).selected_text(v.iter().find(|x| x.0 == cur).map_or("Aucun", |x| x.1)).show_ui(ui, |ui| for (k, n) in v { if ui.selectable_label(*k == cur, *n).clicked() { self.puts(id, k); } });
        });
    }
    fn flag(&mut self, ui: &mut Ui, c: &Clip, id: &'static str, label: &str) { let mut b = c.v(id, 0.0) > 0.5; if ui.checkbox(&mut b, label).changed() { self.ed.edit("", |c| { c.p.insert(id.into(), if b { 1.0 } else { 0.0 }); }); } }

    pub fn inspector(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if let Some(id) = self.trans_sel { if self.ed.p.clip(id).is_some_and(|c| c.trans.is_some()) { return self.ins_trans(ui, frame, id); } self.trans_sel = None; }
        let Some(c) = self.cur() else { return self.ins_project(ui) };
        let mut tabsv: Vec<(Insp, &str)> = vec![];
        let vis = matches!(c.kind, Kind::Video | Kind::Image | Kind::Compound);
        let snd = matches!(c.kind, Kind::Audio | Kind::Video | Kind::Compound);
        if c.kind == Kind::Text { tabsv.push((Insp::Text, "Texte")); }
        if vis || c.kind == Kind::Text { tabsv.push((Insp::Video, "Image")); }
        if snd { tabsv.push((Insp::Audio, "Son")); }
        if snd { tabsv.push((Insp::Speed, "Vitesse")); }
        if vis || c.kind == Kind::Text { tabsv.push((Insp::Anim, "Animation")); }
        if vis || matches!(c.kind, Kind::Filter | Kind::Adjust) { tabsv.push((Insp::Color, "Couleur")); }
        if vis || matches!(c.kind, Kind::Fx | Kind::Text) { tabsv.push((Insp::Fx, "Effets")); }
        if !tabsv.iter().any(|t| t.0 == self.insp) { self.insp = tabsv[0].0; }
        tabs(ui, &mut self.insp, &tabsv);
        ui.add_space(4.0);
        if self.ed.sel.len() > 1 { ui.label(dim(format!("{} clips sélectionnés : le réglage s'applique à tous", self.ed.sel.len()))); }
        ScrollArea::vertical().id_salt(("insp", tabsv.iter().position(|t| t.0 == self.insp))).auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 6.0);
            match self.insp { Insp::Video => self.ins_video(ui, &c), Insp::Audio => self.ins_audio(ui, &c), Insp::Speed => self.ins_speed(ui, &c), Insp::Anim => self.ins_anim(ui, frame, &c), Insp::Color => self.ins_color(ui, &c), Insp::Text => self.ins_text(ui, frame, &c), Insp::Fx => self.ins_fx(ui, &c) }
        });
    }
    fn ins_project(&mut self, ui: &mut Ui) {
        ui.label(semi("Projet", 13.0)); ui.add_space(6.0);
        let p = &self.ed.p;
        let v = [("Nom", p.name.clone()), ("Format", format!("{} × {}", p.w, p.h)), ("Images / s", format!("{}", p.fps)), ("Durée", crate::model::tc(p.dur(), p.fps)), ("Clips", p.tracks.iter().map(|t| t.clips.len()).sum::<usize>().to_string()), ("Fichier", if self.ed.path.is_empty() { "Pas encore enregistré".into() } else { self.ed.path.clone() })];
        Grid::new("pr").num_columns(2).spacing([14.0, 7.0]).show(ui, |ui| for (a, b) in v { ui.label(dim(a)); ui.add(Label::new(b).truncate()); ui.end_row(); });
        ui.add_space(8.0);
        if itb(ui, ic::SETTINGS, "Modifier", false).clicked() { self.dlg = Dlg::Project; }
        ui.add_space(10.0); ui.label(dim("Clique un clip pour voir ses réglages."));
    }
    fn ins_trans(&mut self, ui: &mut Ui, frame: &mut eframe::Frame, id: u32) {
        let t = self.ed.p.clip(id).and_then(|c| c.trans.clone()).unwrap();
        ui.label(semi("Transition", 13.0)); ui.add_space(6.0);
        if let Some(x) = self.look(frame, "trans", &t.id, true) { let w = ui.available_width(); ui.image((x, vec2(w, w * 0.5625))); }
        let n = effects::trans(&t.id).map(|i| effects::trans_info(i).0).unwrap_or_default();
        ui.label(semi(n, 13.0));
        let mut d = t.dur;
        ui.horizontal(|ui| { ui.label("Durée"); if ui.add(Slider::new(&mut d, 0.1..=5.0).suffix(" s").logarithmic(true)).changed() { self.ed.set_trans(id, Some((&t.id, d))); self.sub.insert("trans_dur", format!("{d:.2}")); } });
        ui.add_space(6.0);
        if ui.button("Appliquer à toutes les coupes").clicked() { let n = self.ed.trans_all(&t.id, d); self.say(format!("Transition posée sur {n} coupes")); }
        if ui.button(RichText::new("Supprimer").color(RED)).clicked() { self.ed.set_trans(id, None); self.trans_sel = None; }
    }
    fn ins_video(&mut self, ui: &mut Ui, c: &Clip) {
        let mut s = self.sub.get("video").cloned().unwrap_or("Base".into());
        let txt = c.kind == Kind::Text;
        if !txt { pills(ui, &mut s, &["Base", "Détourage", "Visage", "Masque", "Fond", "Améliorer"]); self.sub.insert("video", s.clone()); } else if s != "Masque" { s = "Base".into(); }
        match s.as_str() {
            "Base" => {
                if section(ui, "Position et taille", true, |ui| {
                    self.slr(ui, c, "scale", Some((0.0, 4.0)));
                    let mut un = c.v("sx", 0.0) != 1.0 || c.v("sy", 0.0) != 1.0 || self.sub.contains_key("etire");
                    if ui.checkbox(&mut un, "Largeur et hauteur séparées").changed() { if un { self.sub.insert("etire", String::new()); } else { self.sub.remove("etire"); self.reset_ids(&["sx", "sy"]); } }
                    if un { self.slr(ui, c, "sx", Some((0.01, 3.0))); self.slr(ui, c, "sy", Some((0.01, 3.0))); }
                    self.sl(ui, c, "x"); self.sl(ui, c, "y"); self.slr(ui, c, "rot", Some((-180.0, 180.0)));
                    ui.horizontal_wrapped(|ui| {
                        for (g, tip, x, y) in [("Gauche", "Coller à gauche", Some(-1.0f32), None), ("Milieu", "Centrer en largeur", Some(0.0), None), ("Droite", "Coller à droite", Some(1.0), None), ("Haut", "Coller en haut", None, Some(1.0f32)), ("Centre", "Centrer en hauteur", None, Some(0.0)), ("Bas", "Coller en bas", None, Some(-1.0))] {
                            if ui.small_button(g).on_hover_text(tip).clicked() { let b = self.gpu.boxes.get(&c.id).map(|b| (b.hw * 2.0, b.hh * 2.0)).unwrap_or((1.0, 1.0)); if let Some(x) = x { self.put("x", x * (1.0 - b.0)); } if let Some(y) = y { self.put("y", y * (1.0 - b.1)); } }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ib(ui, ic::ROTATE_CW, "Tourner de 90°", false).clicked() { self.act("rotate"); }
                        if ib(ui, ic::FLIP_HORIZONTAL_2, "Miroir", c.v("flipx", 0.0) > 0.5).clicked() { self.act("mirror"); }
                        if ui.small_button("Retourner").clicked() { self.act("flip"); }
                        if !txt { for (n, fill) in [("Remplir", true), ("Ajuster", false)] { if ui.small_button(n).clicked() { let (pw, ph) = (self.ed.p.w as f32, self.ed.p.h as f32); let r = self.ed.p.media(c.media).map(|m| { let (a, b) = (m.w.max(1) as f32 / pw, m.h.max(1) as f32 / ph); a.max(b) / a.min(b) }).unwrap_or(1.0); self.reset_ids(&["x", "y", "rot"]); self.put("scale", if fill { r } else { 1.0 }); } } }
                    });
                }) { self.reset_groups(&["transform"]); }
                if !txt {
                    let oc = ui.data_mut(|d| d.remove_temp::<bool>(Id::new("open_crop")).unwrap_or(false));
                    if oc { let id = ui.make_persistent_id(("sec", "Recadrer")); ui.data_mut(|d| d.insert_persisted(id, true)); }
                    if section(ui, "Recadrer", false, |ui| {
                        ui.horizontal_wrapped(|ui| for (n, r) in [("Libre", 0.0f32), ("16:9", 16.0 / 9.0), ("9:16", 9.0 / 16.0), ("1:1", 1.0), ("4:3", 4.0 / 3.0), ("4:5", 0.8), ("21:9", 21.0 / 9.0)] { if ui.small_button(n).clicked() { let a = self.ed.p.media(c.media).map_or(16.0 / 9.0, |m| m.w.max(1) as f32 / m.h.max(1) as f32); let (mut x, mut y) = (0.0, 0.0); if r > 0.0 { if a > r { x = (1.0 - r / a) / 2.0; } else { y = (1.0 - a / r) / 2.0; } } for (k, v) in [("cl", x), ("cr", x), ("ct", y), ("cb", y)] { self.put(k, v); } } });
                        for k in ["cl", "cr", "ct", "cb"] { self.sl(ui, c, k); }
                        if c.kind == Kind::Video && ui.button("Garder le sujet dans le cadre").on_hover_text("Remplit l'image et suit la personne : idéal pour passer de 16:9 à 9:16").clicked() { self.act("recadrer"); }
                    }) { self.reset_groups(&["crop"]); }
                }
                if section(ui, "Mélange", true, |ui| { self.combo(ui, c, "blend", "Mode", effects::BLENDS); self.sl(ui, c, "opacity"); }) { self.reset_ids(&["blend", "opacity"]); }
                if section(ui, "Cadre et ombre", false, |ui| { for k in ["radius", "border"] { self.sl(ui, c, k); } self.color(ui, c, "border_color", "Couleur"); for k in ["shadow", "tiltx", "tilty"] { self.sl(ui, c, k); } }) { self.reset_groups(&["style"]); self.reset_ids(&["border_color"]); }
                if section(ui, "Suivre un objet", false, |ui| { ui.label(dim(if txt { "Clique « Suivre » puis l'objet dans l'image : ce texte l'accompagnera." } else { "Mets un texte ou un autocollant au-dessus, sélectionne-le, puis « Suivre »." })); if itb(ui, ic::CROSSHAIR, "Suivre", false).clicked() { self.act("track"); } }) { self.reset_ids(&["x", "y"]); }
            }
            "Détourage" => {
                if section(ui, "Fond vert", true, |ui| {
                    self.flag(ui, c, "key", "Enlever une couleur");
                    if c.v("key", 0.0) > 0.5 {
                        ui.horizontal(|ui| { self.color(ui, c, "key_color", "Couleur"); if ib(ui, ic::PIPETTE, "Prendre la couleur dans l'image", self.pick_key).clicked() { self.pick_key = !self.pick_key; } });
                        for k in ["key_sim", "key_soft", "key_spill"] { self.sl(ui, c, k); }
                    }
                }) { self.reset_groups(&["chroma"]); self.reset_ids(&["key", "key_color"]); }
 let ok = crate::ia::has(c, "matte");
                if section(ui, "Personne", true, |ui| {
                    if !ok { ui.label(dim("Sépare la personne du décor, sans fond vert. Tout se fait sur ton ordinateur.")); if ui.button("Détourer la personne").clicked() { self.act("detourer"); } return; }
                    self.flag(ui, c, "cut", "Enlever le fond");
                    self.flag(ui, c, "cut_inv", "Garder le fond, enlever la personne");
                    for k in ["cut_soft", "cut_edge", "cut_line"] { self.sl(ui, c, k); }
                    if c.v("cut_line", 0.0) > 0.0 || c.k.contains_key("cut_line") { self.color(ui, c, "cut_color", "Couleur du contour"); }
                    if ui.small_button("Refaire le détourage").clicked() { self.act("detourer"); }
                }) { self.reset_ids(&["cut", "cut_inv", "cut_soft", "cut_edge", "cut_line", "cut_color"]); }
                if ok && section(ui, "Décor derrière la personne", true, |ui| for k in ["bokeh", "bgdim", "bggray"] { self.sl(ui, c, k); }) { self.reset_ids(&["bokeh", "bgdim", "bggray"]); }
                if section(ui, "Lumière", false, |ui| {
                    for k in ["rl", "rlx", "rly"] { self.sl(ui, c, k); }
                    self.color(ui, c, "rl_color", "Couleur");
                    if !ok { ui.label(dim("Détoure la personne pour que la lumière la sépare du décor.")); }
                }) { self.reset_groups(&["relight"]); self.reset_ids(&["rl_color"]); }
            }
            "Visage" => {
                if !crate::ia::has(c, "faces") {
                    ui.label(dim("Repère les visages du clip, puis affine, maquille ou cache. Tout se fait sur ton ordinateur."));
                    if ui.button("Analyser le visage").clicked() { self.act("visage"); }
                } else {
                    if section(ui, "Forme", true, |ui| for k in ["f_slim", "f_eye", "f_nose", "f_chin", "f_fore", "f_mouth", "f_smile"] { self.sl(ui, c, k); }) { self.reset_groups(&["face"]); }
                    if section(ui, "Peau et regard", true, |ui| for k in ["f_skin", "f_dark", "f_bright", "f_teeth"] { self.sl(ui, c, k); }) { self.reset_ids(&["f_skin", "f_dark", "f_bright", "f_teeth"]); }
                    if section(ui, "Maquillage", true, |ui| for (k, n) in [("f_lips", "lips_color"), ("f_blush", "blush_color"), ("f_shadow", "shade_color")] { self.sl(ui, c, k); if c.v(k, 0.0) > 0.0 || c.k.contains_key(k) { self.color(ui, c, n, "Teinte"); } }) { self.reset_ids(&["f_lips", "f_blush", "f_shadow", "lips_color", "blush_color", "shade_color"]); }
                    if section(ui, "Cacher le visage", false, |ui| self.combo(ui, c, "hide", "Style", &[("", "Non"), ("pixels", "Pixels"), ("flou", "Flou"), ("barre", "Barre sur les yeux")])) { self.reset_ids(&["hide"]); }
                    if ui.small_button("Refaire l'analyse").clicked() { self.act("visage"); }
                }
            }
            "Masque" => {
                ui.horizontal_wrapped(|ui| for (k, n) in effects::MASKS { if ui.selectable_label(c.st("mask") == *k, *n).clicked() { self.puts("mask", k); } });
                if !c.st("mask").is_empty() { for k in ["mx", "my", "mw", "mh", "mrot", "mfeather", "mround"] { self.sl(ui, c, k); } self.flag(ui, c, "minv", "Inverser"); if ui.button("Réinitialiser").clicked() { self.reset_groups(&["mask"]); } }
            }
            "Fond" => {
                ui.label(dim("Remplit les bords quand l'image ne couvre pas tout l'écran."));
                let bg = c.st("canvas_bg").to_string();
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(bg.is_empty(), "Aucun").clicked() { self.puts("canvas_bg", ""); }
                    for (n, v) in [("Flou léger", "blur:1"), ("Flou moyen", "blur:2"), ("Flou fort", "blur:4")] { if ui.selectable_label(bg == v, n).clicked() { self.puts("canvas_bg", v); } }
                    if ui.selectable_label(!bg.is_empty() && !bg.starts_with('#') && !bg.starts_with("blur"), "Image…").clicked() && let Some(f) = crate::plat::FileDialog::new().add_filter("Images", crate::media::IMG).pick_file() { self.puts("canvas_bg", &f.to_string_lossy()); }
                });
                let mut k = col(if bg.starts_with('#') { &bg } else { "#ffffff" });
                ui.horizontal(|ui| { ui.label("Couleur"); if ui.color_edit_button_srgba(&mut k).changed() { self.puts("canvas_bg", &unhex(k)); } for q in ["#000000", "#ffffff", "#f2c94c", "#eb5757", "#2f80ed", "#27ae60"] { let (r, p) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click()); ui.painter().rect(r, 3.0, col(q), Stroke::new(1.0, HOVER), StrokeKind::Inside); if p.clicked() { self.puts("canvas_bg", q); } } });
                ui.add_space(6.0);
                if ui.button("Appliquer à tous les clips").clicked() { self.ed.begin(""); let m = self.ed.main(); for c in &mut self.ed.p.tracks[m].clips { c.set_str("canvas_bg", &bg); } }
            }
            _ => {
                ui.label(dim("Le clip est retravaillé une fois par ton ordinateur, puis remplacé. Annulable."));
                for (id, n, d) in ops::VIDEO_OPS { ui.horizontal(|ui| { if ui.add_sized(vec2(150.0, 24.0), Button::new(*n)).clicked() { self.act(id); } ui.add(Label::new(dim(*d)).wrap()); }); }
            }
        }
    }
    fn ins_audio(&mut self, ui: &mut Ui, c: &Clip) {
        if section(ui, "Base", true, |ui| { self.slr(ui, c, "vol", Some((-40.0, 20.0))); for k in ["fadein", "fadeout", "pan"] { self.sl(ui, c, k); } self.combo(ui, c, "channel", "Canaux", &effects::CHANNELS.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>()); let mut m = c.muted; if ui.checkbox(&mut m, "Couper le son").changed() { self.act("mute"); } }) { self.reset_ids(&["vol", "fadein", "fadeout", "pan", "channel"]); }
        if section(ui, "Nettoyer la voix", true, |ui| { self.sl(ui, c, "denoise"); self.sl(ui, c, "enhance"); self.flag(ui, c, "norm", "Mettre au bon volume (−14 LUFS)"); self.sl(ui, c, "duck"); ui.label(dim("« Baisser sous la voix » réduit cette piste quand un autre clip parle.")); }) { self.reset_ids(&["denoise", "enhance", "norm", "duck"]); }
        if section(ui, "Changer la voix", false, |ui| { let v: Vec<_> = effects::VOICES.iter().map(|x| (x.0, x.1)).collect(); ui.horizontal_wrapped(|ui| for (k, n) in v { if ui.selectable_label(c.st("voice") == k, n).clicked() { self.puts("voice", k); } }); self.sl(ui, c, "vfx_amt"); self.sl(ui, c, "pitch"); }) { self.reset_ids(&["voice", "vfx_amt", "pitch"]); }
        if section(ui, "Rythme et silences", true, |ui| ui.horizontal_wrapped(|ui| {
            if ui.button("Repérer les temps").on_hover_text("Points jaunes sur le clip, sur lesquels les coupes s'accrochent").clicked() { self.act("beats"); }
            if !c.beats.is_empty() && ui.button("Effacer les temps").clicked() { self.ed.edit("", |c| c.beats.clear()); }
            if ui.button("Couper les silences").clicked() { self.act("silences"); }
            if ui.button("Couper les « euh »").on_hover_text("Repère les « euh » et « mmm » tenus et les retire. Annulable.").clicked() { self.act("euh"); }
            if ui.button("Caler les clips").on_hover_text("Sélectionne des clips du même moment : leurs sons s'alignent").clicked() { self.act("sync"); }
            if c.kind != Kind::Audio && ui.button("Détacher le son").clicked() { self.act("detach"); }
        }).inner) { self.ed.edit("", |c| c.beats.clear()); }
    }
    fn ins_speed(&mut self, ui: &mut Ui, c: &Clip) {
        let ids = self.ed.sel.clone();
        let mut m = if c.curve.len() > 1 { "Courbe".to_string() } else { self.sub.get("speed").cloned().unwrap_or("Normale".into()) };
        let m0 = m.clone(); pills(ui, &mut m, &["Normale", "Courbe"]);
        if m != m0 { self.sub.insert("speed", m.clone()); if m == "Normale" && c.curve.len() > 1 { self.ed.set_curve(&ids, &[], ""); } }
        if m == "Normale" {
            let mut s = c.speed;
            ui.spacing_mut().slider_width = (ui.available_width() - 80.0).max(80.0);
            if ui.add(Slider::new(&mut s, 0.1..=100.0).logarithmic(true).suffix("×").max_decimals(2)).changed() { self.ed.set_speed(&ids, s, "vitesse"); }
            ui.horizontal_wrapped(|ui| for v in [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 4.0, 8.0] { if ui.selectable_label((c.speed - v).abs() < 0.001, format!("{v}×")).clicked() { self.ed.set_speed(&ids, v, ""); } });
            let mut d = c.dur;
            ui.horizontal(|ui| { ui.label("Durée"); if ui.add(DragValue::new(&mut d).range(0.04..=36000.0).speed(0.02).suffix(" s")).changed() && d > 0.03 { self.ed.set_speed(&ids, (c.speed * c.dur / d).clamp(0.1, 100.0), "vitesse"); } });
        } else {
            ui.horizontal_wrapped(|ui| for (_, n, v) in effects::CURVES { if ui.selectable_label(c.curve.len() == v.len() && c.curve.iter().zip(v.iter()).all(|(a, b)| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01), *n).clicked() { self.ed.set_curve(&ids, v, ""); } });
            let mut cv = if c.curve.len() > 1 { c.curve.clone() } else { vec![[0.0, 1.0], [0.5, 1.0], [1.0, 1.0]] };
            // échelle logarithmique 0,1× → 10×
            let (r, p) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::click_and_drag());
            let pt = ui.painter_at(r.expand(5.0));
            pt.rect_filled(r, R, FIELD);
            let to = |q: [f32; 2]| pos2(r.left() + q[0] * r.width(), r.center().y - q[1].max(0.1).log10() * r.height() / 2.0);
            for (v, l) in [(10.0, "10×"), (1.0, "1×"), (0.1, "0,1×")] { let y = to([0.0, v]).y; pt.hline(r.x_range(), y, Stroke::new(1.0, LINE)); pt.text(pos2(r.left() + 4.0, y.clamp(r.top() + 7.0, r.bottom() - 7.0)), Align2::LEFT_CENTER, l, f(10.0), DIM); }
            let h = ((self.ed.head - c.start) / c.dur) as f32; if (0.0..=1.0).contains(&h) { pt.vline(r.left() + h * r.width(), r.y_range(), Stroke::new(1.0, TEXT)); }
            for w in cv.windows(2) { let n = 16; let v: Vec<Pos2> = (0..=n).map(|i| { let u = i as f32 / n as f32; let s = u * u * (3.0 - 2.0 * u); to([w[0][0] + (w[1][0] - w[0][0]) * u, w[0][1] + (w[1][1] - w[0][1]) * s]) }).collect(); pt.line(v, Stroke::new(2.0, ACC)); }
            for q in &cv { pt.circle(to(*q), 5.0, PANEL, Stroke::new(2.0, TEXT)); }
            if self.pts(ui, &p, "vit", &mut cv, r, &to, &|q| [((q.x - r.left()) / r.width()).clamp(0.0, 1.0), 10f32.powf(((r.center().y - q.y) / (r.height() / 2.0)).clamp(-1.0, 1.0))]) { self.ed.set_curve(&ids, &cv, "courbe"); }
            ui.label(dim("Glisse les points. Double-clic : ajouter ou retirer."));
        }
        ui.label(dim(format!("{:.2} s d'origine → {:.2} s", c.src_len(), c.dur)));
        ui.separator();
        let mut b = c.shift_pitch; if ui.checkbox(&mut b, "Changer la hauteur du son avec la vitesse").changed() { self.ed.edit("", |c| c.shift_pitch = b); }
        let mut r = c.reverse; if ui.checkbox(&mut r, "Lire à l'envers").changed() { self.act("reverse"); }
        if c.kind != Kind::Audio { if ui.button("Ralenti fluide").on_hover_text("Fabrique les images manquantes").clicked() { self.act("fluide"); } if ui.button("Arrêt sur image ici").clicked() { self.act("freeze"); } }
    }
    /// Points déplaçables d'une courbe. Vrai si elle a changé.
    fn pts(&mut self, ui: &Ui, p: &Response, key: &str, cv: &mut Vec<[f32; 2]>, _r: Rect, to: &dyn Fn([f32; 2]) -> Pos2, inv: &dyn Fn(Pos2) -> [f32; 2]) -> bool {
        let id = Id::new(("pts", key));
        let Some(q) = p.interact_pointer_pos() else { return false };
        let near = cv.iter().position(|k| (to(*k) - q).length() < 12.0);
        if p.double_clicked() { match near { Some(i) if i > 0 && i + 1 < cv.len() => { cv.remove(i); } None => { let n = inv(q); let i = cv.iter().position(|k| k[0] > n[0]).unwrap_or(cv.len()); cv.insert(i, n); } _ => return false } return true; }
        if p.drag_started() { let o = ui.input(|i| i.pointer.press_origin()).unwrap_or(q); let n = cv.iter().position(|k| (to(*k) - o).length() < 14.0); ui.data_mut(|d| match n { Some(n) => { d.insert_temp(id, n); } None => { d.remove_temp::<usize>(id); } }); }
        if p.dragged() && let Some(i) = ui.data(|d| d.get_temp::<usize>(id)) && i < cv.len() {
            let mut n = inv(q);
            if i == 0 { n[0] = cv[0][0]; } else if i + 1 == cv.len() { n[0] = cv[i][0]; } else { n[0] = n[0].clamp(cv[i - 1][0] + 0.01, cv[i + 1][0] - 0.01); }
            if n != cv[i] { cv[i] = n; return true; }
        }
        false
    }
    fn ins_anim(&mut self, ui: &mut Ui, frame: &mut eframe::Frame, c: &Clip) {
        let mut s = ["Entrée", "Sortie", "En boucle"][self.anim_side.min(2) as usize].to_string();
        pills(ui, &mut s, &["Entrée", "Sortie", "En boucle"]);
        self.anim_side = match s.as_str() { "Entrée" => 0, "Sortie" => 1, _ => 2 };
        let (k, d, list) = match self.anim_side { 0 => ("in", "in_dur", effects::ANIM_IN), 1 => ("out", "out_dur", effects::ANIM_IN), _ => ("combo", "combo_dur", effects::ANIM_LOOP) };
        let cur = c.st(k).to_string();
        if !cur.is_empty() { self.slr(ui, c, d, Some((0.1, c.dur.clamp(0.2, 10.0) as f32))); }
        let v: Vec<(&str, &str)> = std::iter::once(("", "Aucune")).chain(list.iter().filter(|x| !x.0.is_empty()).copied()).collect();
        let w0 = ui.available_width() - 4.0; let n = (w0 / 86.0).floor().max(2.0) as usize; let w = (w0 - 6.0 * (n - 1) as f32) / n as f32;
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for row in v.chunks(n) { ui.horizontal(|ui| for (id, l) in row {
            let hov = ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| Rect::from_min_size(ui.cursor().min, vec2(w, w * 0.56)).contains(p));
            let t = if id.is_empty() { None } else { self.look(frame, "anim", &format!("{k}/{id}"), hov) };
            if hov { ui.ctx().request_repaint(); }
            let (_, p) = card(ui, w, w * 0.56, l, cur == *id, t.map(|t| (t, UV)), if id.is_empty() { ic::X } else { "" }, Sense::click());
            if p.clicked() { self.puts(k, id); let (a, b) = (if k == "out" { c.end() - c.v("out_dur", 0.0) as f64 - 0.1 } else { c.start }, c.end()); if !id.is_empty() { self.seek(a.max(c.start)); let _ = b; self.toggle_play(); } }
        }); }
        ui.add_space(6.0);
        if ui.button("Appliquer à tous les clips").clicked() { let (id, dv) = (cur.clone(), c.v(d, 0.0)); let kind = c.kind; self.ed.begin(""); for t in &mut self.ed.p.tracks { for c in t.clips.iter_mut().filter(|c| c.kind == kind || (kind != Kind::Text && c.kind != Kind::Text && c.visual())) { c.set_str(k, &id); c.p.insert(d.into(), dv); } } }
    }
    fn ins_color(&mut self, ui: &mut Ui, c: &Clip) {
        let names = ["Base", "HSL", "Courbes", "Roues"];
        let mut s = names[self.color_tab.min(3) as usize].to_string(); pills(ui, &mut s, &names); self.color_tab = names.iter().position(|n| *n == s).unwrap() as u8;
        if c.kind == Kind::Filter || !c.st("filter").is_empty() {
            ui.horizontal(|ui| { ui.label(semi(format!("Filtre : {}", effects::filter_label(c.st("filter"))), 12.5)); if c.kind != Kind::Filter && ib(ui, ic::X, "Retirer le filtre", false).clicked() { self.ed.edit("", |c| { c.set_str("filter", ""); c.p.remove("lut_amt"); }); } });
            self.sl(ui, c, "lut_amt");
        }
        match self.color_tab {
            0 => {
                ui.horizontal(|ui| { if itb(ui, ic::WAND_SPARKLES, "Auto", false).on_hover_text("Règle lumière et couleurs d'après l'image").clicked() { self.act("auto_color"); } if ui.button("Comme le clip d'avant").clicked() { self.act("match_color"); } });
                for (t, g, open) in [("Couleur", "color", true), ("Lumière", "light", true), ("Détails", "detail", true)] { if section(ui, t, open, |ui| for p in PARAMS.iter().filter(|p| p.group == g) { self.sl(ui, c, p.id); }) { self.reset_groups(&[g]); } }
                if section(ui, "LUT", false, |ui| {
                    let l = c.st("lut").to_string();
                    if !l.is_empty() { ui.label(dim(std::path::Path::new(&l).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default())); self.sl(ui, c, "lut_amt"); }
                    if ui.button("Choisir un fichier .cube ou .3dl").clicked() && let Some(f) = crate::plat::FileDialog::new().add_filter("LUT", &["cube", "3dl"]).pick_file() { self.puts("lut", &f.to_string_lossy()); }
                }) { self.reset_ids(&["lut", "lut_amt"]); }
            }
            1 => {
                const N: [(&str, &str); 8] = [("#e5484d", "Rouge"), ("#f0883e", "Orange"), ("#f2d14c", "Jaune"), ("#46c25a", "Vert"), ("#3cc8d8", "Cyan"), ("#3f78f0", "Bleu"), ("#9a5cf0", "Violet"), ("#e04fc4", "Magenta")];
                const K: [[&str; 3]; 8] = [["h0", "s0", "l0"], ["h1", "s1", "l1"], ["h2", "s2", "l2"], ["h3", "s3", "l3"], ["h4", "s4", "l4"], ["h5", "s5", "l5"], ["h6", "s6", "l6"], ["h7", "s7", "l7"]];
                ui.horizontal(|ui| for (i, (k, n)) in N.iter().enumerate() { let (r, p) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click()); ui.painter().circle_filled(r.center(), 8.0, col(k)); if self.hsl == i { ui.painter().circle_stroke(r.center(), 11.0, Stroke::new(1.5, TEXT)); } if p.on_hover_text(*n).clicked() { self.hsl = i; } });
                for (k, n) in K[self.hsl.min(7)].iter().zip(["Teinte", "Saturation", "Luminosité"]) { ui.label(dim(n)); self.sl(ui, c, k); }
                if ui.button("Réinitialiser").clicked() { self.reset_groups(&["hsl"]); }
            }
            2 => {
                let cols = [("Tout", TEXT), ("Rouge", Color32::from_rgb(235, 90, 90)), ("Vert", Color32::from_rgb(90, 210, 120)), ("Bleu", Color32::from_rgb(90, 140, 250))];
                ui.horizontal(|ui| for (i, (n, k)) in cols.iter().enumerate() { if ui.selectable_label(self.curve_ch == i, RichText::new(*n).color(*k)).clicked() { self.curve_ch = i; } });
                let ch = self.curve_ch.min(3);
                let mut cv = c.curves.get(ch).filter(|v| v.len() > 1).cloned().unwrap_or(vec![[0.0, 0.0], [1.0, 1.0]]);
                let w = ui.available_width().min(300.0);
                let (r, p) = ui.allocate_exact_size(vec2(w, w * 0.8), Sense::click_and_drag());
                let pt = ui.painter_at(r.expand(6.0)); pt.rect_filled(r, R, FIELD);
                for i in 1..4 { let u = i as f32 / 4.0; pt.vline(r.left() + u * r.width(), r.y_range(), Stroke::new(1.0, LINE)); pt.hline(r.x_range(), r.top() + u * r.height(), Stroke::new(1.0, LINE)); }
                let tb = crate::gpu::curve_table(&cv);
                let n = tb.len().max(2);
                pt.line(tb.iter().enumerate().map(|(i, v)| pos2(r.left() + i as f32 / (n - 1) as f32 * r.width(), r.bottom() - (*v as f32).clamp(0.0, 1.0) * r.height())).collect(), Stroke::new(2.0, cols[ch].1));
                let to = |q: [f32; 2]| pos2(r.left() + q[0] * r.width(), r.bottom() - q[1] * r.height());
                for q in &cv { pt.circle(to(*q), 5.0, PANEL, Stroke::new(2.0, TEXT)); }
                if self.pts(ui, &p, "cou", &mut cv, r, &to, &|q| [((q.x - r.left()) / r.width()).clamp(0.0, 1.0), ((r.bottom() - q.y) / r.height()).clamp(0.0, 1.0)]) { self.ed.edit("courbes", |c| { while c.curves.len() < 4 { c.curves.push(vec![]); } c.curves[ch] = cv.clone(); }); }
                ui.label(dim("Double-clic : ajouter ou retirer un point."));
                if ui.button("Réinitialiser").clicked() { self.ed.edit("", |c| c.curves.clear()); }
            }
            _ => {
                const K: [(&str, [&str; 3]); 3] = [("Ombres", ["lift_r", "lift_g", "lift_b"]), ("Tons moyens", ["gam_r", "gam_g", "gam_b"]), ("Lumières", ["gain_r", "gain_g", "gain_b"])];
                for (n, k) in K {
                    ui.label(semi(n, 12.5));
                    ui.horizontal(|ui| {
                        let v = [c.v(k[0], 0.0), c.v(k[1], 0.0), c.v(k[2], 0.0)];
                        let m = (v[0] + v[1] + v[2]) / 3.0;
                        let (r, p) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::click_and_drag());
                        let (o, rad) = (r.center(), 44.0);
                        let mut mesh = Mesh::default(); mesh.colored_vertex(o, Color32::from_gray(90));
                        for i in 0..=48 { let a = i as f32 / 48.0 * std::f32::consts::TAU; mesh.colored_vertex(o + vec2(a.cos(), -a.sin()) * rad, ecolor::Hsva::new(i as f32 / 48.0, 0.75, 0.75, 1.0).into()); if i > 0 { mesh.add_triangle(0, i, i + 1); } }
                        ui.painter().add(mesh);
                        // axes à 0°, 120°, 240° pour R, V, B
                        let ax = [vec2(1.0, 0.0), vec2(-0.5, -0.866), vec2(-0.5, 0.866)];
                        let q = (ax[0] * (v[0] - m) + ax[1] * (v[1] - m) + ax[2] * (v[2] - m)) * (2.0 / 3.0) / 0.3 * rad;
                        ui.painter().circle(o + q, 5.0, Color32::TRANSPARENT, Stroke::new(2.0, Color32::WHITE));
                        if (p.dragged() || p.clicked()) && let Some(z) = p.interact_pointer_pos() { let mut d = (z - o) / rad * 0.3; if d.length() > 0.3 { d = d.normalized() * 0.3; } let h = self.ed.head; self.ed.edit(n, |c| for i in 0..3 { let t = (h - c.start).clamp(0.0, c.dur); c.set(k[i], (m + d.dot(ax[i])).clamp(-0.5, 0.5), t); }); }
                        if p.double_clicked() { self.reset_ids(&k); }
                        ui.vertical(|ui| { ui.add_space(20.0); ui.label(dim("Intensité")); let mut l = m; ui.spacing_mut().slider_width = ui.available_width() - 60.0; if ui.add(Slider::new(&mut l, -0.5..=0.5).max_decimals(2)).changed() { let h = self.ed.head; self.ed.edit(n, |c| for i in 0..3 { let t = (h - c.start).clamp(0.0, c.dur); c.set(k[i], (v[i] + l - m).clamp(-0.5, 0.5), t); }); } });
                    });
                }
                if ui.button("Réinitialiser").clicked() { self.reset_groups(&["wheel"]); }
            }
        }
        ui.separator();
        if ui.button("Appliquer à tous les clips").clicked() {
            let ids: Vec<&str> = PARAMS.iter().filter(|p| ["color", "light", "detail", "hsl", "wheel", "lut"].contains(&p.group)).map(|p| p.id).collect();
            self.ed.begin("");
            for t in &mut self.ed.p.tracks { for d in t.clips.iter_mut().filter(|d| matches!(d.kind, Kind::Video | Kind::Image | Kind::Compound)) { for i in &ids { match c.p.get(*i) { Some(v) => { d.p.insert((*i).into(), *v); } None => { d.p.remove(*i); } } } d.set_str("lut", c.st("lut")); d.set_str("filter", c.st("filter")); d.curves = c.curves.clone(); } }
        }
    }
    fn ins_text(&mut self, ui: &mut Ui, frame: &mut eframe::Frame, c: &Clip) {
        let mut s = c.st("text").to_string();
        let r = ui.add(TextEdit::multiline(&mut s).id(Id::new("texte")).desired_rows(3).desired_width(f32::INFINITY).font(f(14.0)));
        if r.changed() { let id = c.id; self.ed.begin("texte"); if let Some(c) = self.ed.p.clip_mut(id) { c.set_str("text", &s); c.set_str("words", ""); } }
        let cap = c.st("cap") == "1";
        if cap && self.ed.sel.len() == 1 && ui.button("Régler tous les sous-titres ensemble").clicked() { self.ed.sel = self.ed.captions().iter().map(|x| x.0).collect(); }
        if section(ui, "Police", true, |ui| {
            let cur = c.st("font").to_string();
            ComboBox::from_id_salt("font").width(ui.available_width() - 12.0).height(360.0).selected_text(&cur).show_ui(ui, |ui| {
                let id = Id::new("fontq"); let mut q = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
                ui.add(TextEdit::singleline(&mut q).hint_text("Chercher")); ui.data_mut(|d| d.insert_temp(id, q.clone()));
                if ui.button("Ajouter une police…").clicked() && let Some(f) = crate::plat::FileDialog::new().add_filter("Polices", &["ttf", "otf", "ttc"]).pick_file() { if self.tx.add_font(&f.to_string_lossy()) { self.fams = self.tx.families(); self.say("Police ajoutée"); } else { self.oops("Police illisible"); } }
                let q = q.to_lowercase();
                for n in self.fams.clone().iter().filter(|n| n.to_lowercase().contains(&q)) { if ui.selectable_label(*n == cur, n).clicked() { self.puts("font", n); } }
            });
            self.sl(ui, c, "size");
            ui.horizontal(|ui| {
                for (k, g, t) in [("bold", ic::BOLD, "Gras"), ("italic", ic::ITALIC, "Italique"), ("under", ic::UNDERLINE, "Souligné"), ("caps", ic::CASE_UPPER, "Majuscules")] { let on = c.v(k, 0.0) > 0.5; if ib(ui, g, t, on).clicked() { self.ed.edit("", |c| { c.p.insert(k.into(), if on { 0.0 } else { 1.0 }); }); } }
                ui.separator();
                for (k, g, t) in [("left", ic::ALIGN_LEFT, "À gauche"), ("center", ic::ALIGN_CENTER, "Au centre"), ("right", ic::ALIGN_RIGHT, "À droite")] { if ib(ui, g, t, c.st("align") == k).clicked() { self.puts("align", k); } }
            });
            self.color(ui, c, "color", "Couleur");
            for k in ["ls", "lh", "wrap", "bend"] { self.sl(ui, c, k); }
            ui.label(dim("Un mot d'une autre couleur : [#ff5544]mot[/]"));
        }) { self.reset_ids(&["font", "size", "bold", "italic", "under", "caps", "align", "color", "ls", "lh", "wrap", "bend"]); }
        if section(ui, "Style", true, |ui| {
            let w = (ui.available_width() - 18.0) / 4.0; ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            let v: Vec<_> = effects::TEXT_STYLES.iter().collect();
            for row in v.chunks(4) { ui.horizontal(|ui| for x in row { let t = self.look(frame, "text", x.0, false); let (_, p) = card(ui, w, w * 0.56, x.1, false, t.map(|t| (t, UV)), "", Sense::click()); if p.clicked() { let id = x.0; self.ed.edit("", |c| { let s = c.v("size", 0.0); edit::apply_style(c, id); c.p.insert("size".into(), s); }); } }); }
        }) { self.reset_groups(&["tstroke", "tshadow", "tbg"]); }
        if section(ui, "Contour", false, |ui| { self.sl(ui, c, "stroke"); self.color(ui, c, "stroke_color", "Couleur"); }) { self.reset_ids(&["stroke", "stroke_color"]); }
        if section(ui, "Ombre et lueur", false, |ui| { for k in ["tshadow", "tsh_dist", "tsh_blur"] { self.sl(ui, c, k); } self.color(ui, c, "shadow_color", "Ombre"); self.sl(ui, c, "glow"); self.color(ui, c, "glow_color", "Lueur"); }) { self.reset_groups(&["tshadow"]); self.reset_ids(&["shadow_color", "glow_color"]); }
        if section(ui, "Fond", false, |ui| { for k in ["bg", "bg_round", "bg_pad"] { self.sl(ui, c, k); } self.color(ui, c, "bg_color", "Couleur"); }) { self.reset_groups(&["tbg"]); self.reset_ids(&["bg_color"]); }
        if !c.st("words").is_empty() || cap { if section(ui, "Mot prononcé", false, |ui| { let mut on = !c.st("hl_color").is_empty(); if ui.checkbox(&mut on, "Mettre en couleur le mot dit").changed() { self.puts("hl_color", if on { "#ffd400" } else { "" }); } if on { self.color(ui, c, "hl_color", "Couleur"); } }) { self.reset_ids(&["hl_color"]); } }
        if ui.button("Lire ce texte à voix haute").clicked() { self.tts.0 = crate::text::plain(&s); self.tab = Tab::Audio; self.sub.insert("audio", "Voix lue".into()); }
        if ui.button("Garder ce style").clicked() { self.act("save_preset"); }
    }
    fn ins_fx(&mut self, ui: &mut Ui, c: &Clip) {
        if c.fx.is_empty() { ui.label(dim("Dépose un effet de la bibliothèque sur ce clip.")); if ui.button("Voir les effets").clicked() { self.tab = Tab::Fx; } return; }
        let mut op: Option<(usize, i32)> = None;
        for (i, x) in c.fx.iter().enumerate() {
            ui.horizontal(|ui| { ui.label(semi(effects::fx_label(&x.id), 12.5)); ui.with_layout(Layout::right_to_left(Align::Center), |ui| { if ib(ui, ic::X, "Retirer", false).clicked() { op = Some((i, 0)); } if c.fx.len() > 1 { if i + 1 < c.fx.len() && ui.small_button("▼").on_hover_text("Appliquer après").clicked() { op = Some((i, 1)); } if i > 0 && ui.small_button("▲").on_hover_text("Appliquer avant").clicked() { op = Some((i, -1)); } } }); });
            for k in ["amt", "spd", "size"] { self.slr(ui, c, &format!("fx:{}:{k}", x.id), None); }
            ui.separator();
        }
        if let Some((i, d)) = op { self.ed.edit("", |c| if d == 0 { if let Some(x) = c.fx.get(i).map(|x| x.id.clone()) { c.fx_drop(&x); } } else { let j = (i as i32 + d) as usize; if j < c.fx.len() { c.fx.swap(i, j); } }); }
    }
    pub fn probe_now(&mut self, path: &str) -> Result<Media, String> { let m = crate::media::probe(path)?; self.ed.begin("import"); let id = self.ed.add_media_item(m); Ok(self.ed.p.media(id).unwrap().clone()) }
    pub fn canvas(&mut self, w: u32, h: u32) { self.ed.begin(""); let p: &mut Project = &mut self.ed.p; p.w = w / 2 * 2; p.h = h / 2 * 2; }
}
