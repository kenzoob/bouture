//! Fenêtres : export, raccourcis, projet, confirmation.
use crate::app::*;
use crate::model::*;
use crate::style::*;
use eframe::egui::*;

pub const KEYS: &[(&str, &[(&str, &str)])] = &[
    ("Lecture", &[("Espace", "Lire / pause"), ("J K L", "Reculer, stop, avancer"), ("← →", "Image par image"), ("Maj+← →", "10 images"), ("↑ ↓", "Coupe précédente / suivante"), ("Début / Fin", "Aller au début / à la fin"), ("Ctrl+Maj+F", "Plein écran")]),
    ("Montage", &[("Ctrl+B", "Couper à la tête"), ("Ctrl+Maj+B", "Couper toutes les pistes"), ("Q / W", "Supprimer à gauche / à droite"), ("A / B", "Sélection / lame"), ("Suppr", "Supprimer"), ("Ctrl+C X V D", "Copier, couper, coller, dupliquer"), ("Ctrl+Maj+C / V", "Copier / coller les réglages"), ("F", "Arrêt sur image"), ("V", "Activer / désactiver"), ("Ctrl+Maj+S", "Détacher le son"), ("Ctrl+G", "Grouper"), ("Alt+G", "Clip composé"), ("Ctrl+Z / Maj+Z", "Annuler / rétablir")]),
    ("Timeline", &[("Ctrl+molette", "Zoom"), ("Alt+molette", "Défilement horizontal"), ("Maj+Z", "Tout voir"), ("P", "Piste magnétique"), ("N", "Accrochage"), ("~", "Lier les clips"), ("S", "Axe au survol"), ("M", "Repère"), ("I / O", "Début / fin de zone"), ("Maj+X / Alt+X", "Zone = clip / effacer")]),
    ("Projet", &[("Ctrl+I", "Importer"), ("Ctrl+N O S", "Nouveau, ouvrir, enregistrer"), ("Ctrl+E", "Exporter")]),
];
impl App {
    pub fn dialogs(&mut self, ctx: &Context) {
        if self.dlg == Dlg::None { return; }
        let mut d = self.dlg.clone();
        let r = Modal::new(Id::new("dlg")).frame(Frame::new().fill(PANEL).stroke(Stroke::new(1.0, HOVER)).corner_radius(8.0).inner_margin(18.0)).show(ctx, |ui| match &mut d {
            Dlg::Export => self.dlg_export(ui),
            Dlg::Keys => { ui.set_width(760.0); ui.label(semi("Raccourcis clavier", 15.0)); ui.add_space(8.0); ui.columns(2, |cs| for (i, (t, v)) in KEYS.iter().enumerate() { let ui = &mut cs[usize::from(i >= 2)]; ui.label(semi(*t, 12.5)); for (k, d) in *v { ui.horizontal(|ui| { ui.allocate_ui_with_layout(vec2(125.0, 20.0), Layout::left_to_right(Align::Center), |ui| { ui.set_min_width(125.0); ui.label(RichText::new(*k).color(ACC).size(12.0)); }); ui.label(*d); }); } ui.add_space(8.0); }); false }
            Dlg::Project => self.dlg_project(ui),
            Dlg::Sure(k) => { let k = k.clone(); self.dlg_sure(ui, &k) }
            Dlg::Speed | Dlg::None => true,
        });
        if r.inner || r.should_close() { if self.dlg == d { self.dlg = Dlg::None; } }
    }
    fn dlg_sure(&mut self, ui: &mut Ui, k: &str) -> bool {
        ui.set_width(380.0);
        ui.label(semi("Enregistrer les changements ?", 15.0));
        ui.label(dim(format!("« {} » a été modifié depuis le dernier enregistrement.", self.ed.p.name)));
        ui.add_space(12.0);
        let mut go = false; let mut end = false;
        ui.horizontal(|ui| {
            if itb(ui, ic::CHECK, "Enregistrer", true).clicked() { go = self.save(false); }
            if ui.button("Ne pas enregistrer").clicked() { go = true; }
            if ui.button("Annuler").clicked() { end = true; }
        });
        if go { self.dlg = Dlg::None; match k { "new" => self.reset(Project::default(), ""), "open" => self.pick_open(), _ => { self.allow_close(); ui.ctx().send_viewport_cmd(ViewportCommand::Close); } } }
        end
    }
    fn dlg_project(&mut self, ui: &mut Ui) -> bool {
        ui.set_width(400.0);
        ui.label(semi("Réglages du projet", 15.0)); ui.add_space(8.0);
        let (mut n, mut w, mut h, mut fps) = (self.ed.p.name.clone(), self.ed.p.w, self.ed.p.h, self.ed.p.fps);
        let mut bg = col(if self.ed.p.bg.starts_with('#') { &self.ed.p.bg } else { "#000000" });
        let (mut blur, b0) = (self.ed.p.bg == "blur", self.ed.p.bg.clone());
        Grid::new("pj").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label("Nom"); ui.add(TextEdit::singleline(&mut n).desired_width(230.0)); ui.end_row();
            ui.label("Taille"); ui.horizontal(|ui| { ui.add(DragValue::new(&mut w).range(128..=7680)); ui.label("×"); ui.add(DragValue::new(&mut h).range(128..=7680)); }); ui.end_row();
            ui.label("Images par seconde"); ui.horizontal(|ui| for v in [24.0, 25.0, 30.0, 50.0, 60.0] { if ui.selectable_label((fps - v).abs() < 0.01, format!("{v}")).clicked() { fps = v; } }); ui.end_row();
            ui.label("Fond"); ui.horizontal(|ui| { ui.color_edit_button_srgba(&mut bg); ui.checkbox(&mut blur, "Image floutée"); }); ui.end_row();
        });
        let nb = if blur { "blur".to_string() } else { unhex(bg) };
        if n != self.ed.p.name || w != self.ed.p.w || h != self.ed.p.h || fps != self.ed.p.fps || (nb != b0 && (blur || b0.starts_with('#') || b0 == "blur")) { self.ed.begin("projet"); let p = &mut self.ed.p; p.name = n; p.w = w / 2 * 2; p.h = h / 2 * 2; p.fps = fps; p.bg = nb; }
        ui.add_space(12.0);
        itb(ui, ic::CHECK, "Fermer", true).clicked()
    }
    fn dlg_export(&mut self, ui: &mut Ui) -> bool {
        ui.set_width(470.0);
        ui.label(semi("Exporter", 15.0)); ui.add_space(8.0);
        let mut end = false;
        if let Some(e) = &self.export {
            let p = e.progress();
            ui.add(ProgressBar::new(p as f32).text(format!("{:.0} %", p * 100.0)).desired_width(460.0).fill(ACC.gamma_multiply(0.7)));
            let q = self.queue.len();
            ui.label(dim(format!("Reste environ {}{}", { let s = e.eta() as i64; if s > 60 { format!("{} min {:02} s", s / 60, s % 60) } else { format!("{s} s") } }, if q > 0 { format!(" · {q} en attente") } else { String::new() })));
            ui.add_space(10.0);
            ui.horizontal(|ui| { if ui.button("Continuer à monter").clicked() { end = true; } if ui.button(RichText::new("Annuler l'export").color(RED)).clicked() { if let Some(e) = self.export.take() { e.cancel(); } self.say("Export annulé"); } });
            return end;
        }
        if let Some(p) = self.exported.clone() {
            ui.label("Vidéo terminée :"); ui.label(RichText::new(&p).color(ACC)); ui.add_space(8.0);
            ui.horizontal(|ui| {
                if itb(ui, ic::PLAY, "Ouvrir", true).clicked() { crate::plat::show(&p, false); }
                if ui.button("Montrer dans le dossier").clicked() { crate::plat::show(&p, true); }
                if ui.button("Nouvel export").clicked() { self.exported = None; }
            });
            return false;
        }
        let snd = matches!(self.set.codec.as_str(), "mp3" | "wav" | "aac" | "flac");
        let dur = self.set.range.map_or(self.ed.p.dur(), |r| r.1 - r.0);
        Grid::new("ex").num_columns(2).spacing([16.0, 9.0]).show(ui, |ui| {
            let s = &mut self.set;
            ui.label("Contenu"); ui.horizontal(|ui| { for (k, n) in [("h264", "H.264"), ("hevc", "HEVC"), ("prores", "ProRes"), ("gif", "GIF"), ("mp3", "MP3"), ("wav", "WAV"), ("aac", "AAC"), ("flac", "FLAC")] { if ui.selectable_label(s.codec == k, n).clicked() { s.codec = k.into(); s.ext = match k { "h264" | "hevc" => "mp4", "prores" => "mov", "aac" => "m4a", e => e }.into(); s.path.clear(); } } }); ui.end_row();
            if !snd {
                ui.label("Résolution"); ui.horizontal(|ui| for (v, n) in [(480, "480p"), (720, "720p"), (1080, "1080p"), (1440, "2K"), (2160, "4K"), (4320, "8K")] { if ui.selectable_label(s.short == v, n).clicked() { s.short = v; } }); ui.end_row();
                ui.label("Images / s"); ui.horizontal(|ui| for v in [24.0, 25.0, 30.0, 50.0, 60.0] { if ui.selectable_label((s.fps as f64 - v).abs() < 0.01, format!("{v}")).clicked() { s.fps = v; } }); ui.end_row();
                if matches!(s.codec.as_str(), "h264" | "hevc") {
                    ui.label("Débit"); ui.horizontal(|ui| { let a = s.auto_kbps(&self.ed.p); for (k, n) in [(0u32, "Conseillé"), ((a as f64 * 0.6) as u32, "Léger"), ((a as f64 * 1.8) as u32, "Élevé")] { if ui.selectable_label(s.kbps == k, n).clicked() { s.kbps = k; } } ui.add(DragValue::new(&mut s.kbps).range(0..=200000).speed(50).custom_formatter(|v, _| if v < 1.0 { "Précis…".into() } else { format!("{v:.0} kb/s") })); }); ui.end_row();
                    ui.label("Fichier"); ui.horizontal(|ui| { for e in ["mp4", "mov"] { if ui.selectable_label(s.ext == e, e.to_uppercase()).clicked() { s.ext = e.into(); s.path.clear(); } } ui.checkbox(&mut s.hw, "Accélération matérielle"); }); ui.end_row();
                }
                ui.label("Son"); ui.checkbox(&mut s.audio, "Inclure le son"); ui.end_row();
                ui.label("Sous-titres"); ui.checkbox(&mut s.srt, "Fichier .srt à côté de la vidéo"); ui.end_row();
            }
            if self.ed.p.range.is_some() { ui.label("Partie"); let mut z = s.range.is_some(); if ui.checkbox(&mut z, "Seulement la zone I → O").changed() { s.range = if z { self.ed.p.range } else { None }; } ui.end_row(); }
            ui.label("Emplacement"); ui.horizontal(|ui| { let t = if s.path.is_empty() { "Vidéos / Bouture / Exports".to_string() } else { s.path.clone() }; ui.label(elided(&t, 38)); if ui.button("Changer…").clicked() && let Some(p) = crate::plat::FileDialog::new().set_file_name(format!("{}.{}", self.ed.p.name, s.ext)).save_file() { s.path = p.to_string_lossy().into(); } }); ui.end_row();
        });
        ui.add_space(6.0);
        if !snd { let (w, h) = self.set.size(&self.ed.p); ui.label(dim(format!("{w} × {h} · {} · environ {:.0} Mo", tc(dur, self.ed.p.fps), self.set.estimate_mb(&self.ed.p, dur)))); }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if itb(ui, ic::UPLOAD, "Exporter", true).clicked() { self.start_export(); }
            if ui.button("Image fixe").on_hover_text("Enregistre l'image sous la tête de lecture").clicked() { self.act("still"); end = true; }
            if ui.button("Sous-titres .srt").clicked() { self.export_srt(); end = true; }
            if ui.button("Annuler").clicked() { end = true; }
        });
        end
    }
    pub fn export_srt(&mut self) {
        let c = self.ed.captions();
        if c.is_empty() { self.say("Pas de sous-titres dans ce projet"); return; }
        if let Some(p) = crate::plat::FileDialog::new().set_file_name(format!("{}.srt", self.ed.p.name)).add_filter("SRT", &["srt"]).add_filter("Texte", &["txt"]).save_file() {
            let s = if p.extension().is_some_and(|e| e == "txt") { c.iter().map(|x| crate::text::plain(&x.3)).collect::<Vec<_>>().join("\n") } else { crate::edit::write_srt(&c) };
            match std::fs::write(&p, s) { Ok(()) => self.say("Sous-titres enregistrés"), Err(e) => self.oops(e.to_string()) }
        }
    }
}
fn elided(s: &str, n: usize) -> String { let c: Vec<char> = s.chars().collect(); if c.len() <= n { s.into() } else { format!("…{}", c[c.len() - n..].iter().collect::<String>()) } }
