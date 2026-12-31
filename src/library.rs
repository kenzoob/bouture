//! Bibliothèque : médias, sons, textes, autocollants, effets, transitions, sous-titres, filtres.
use crate::app::*;
use crate::model::*;
use crate::style::*;
use crate::{edit, effects, ops};
use eframe::egui::*;

/// Bruitages fabriqués sur place par ffmpeg : aucun droit à demander.
pub const SFX: &[(&str, &str, &str, f64, &str)] = &[
    ("Transitions", "Whoosh", "random(0)*2-1", 0.7, "bandpass=f=1400:w=1800,afade=t=in:d=0.3:curve=exp,afade=t=out:st=0.32:d=0.38,volume=2.2"),
    ("Transitions", "Whoosh grave", "random(0)*2-1", 1.0, "lowpass=f=600,afade=t=in:d=0.5:curve=exp,afade=t=out:st=0.5:d=0.5,volume=4"),
    ("Transitions", "Swipe", "random(0)*2-1", 0.3, "highpass=f=2500,afade=t=in:d=0.1,afade=t=out:st=0.1:d=0.2,volume=0.9"),
    ("Transitions", "Montée", "0.35*sin(2*PI*(180*t+260*t*t))+0.12*(random(0)*2-1)*t/2", 2.0, "afade=t=in:d=1.6:curve=exp,afade=t=out:st=1.93:d=0.07"),
    ("Transitions", "Descente", "0.4*sin(2*PI*(900*t-280*t*t))", 1.5, "afade=t=out:st=0.2:d=1.3"),
    ("Impacts", "Boum", "0.9*sin(2*PI*(38*t+22*(1-exp(-9*t))/3))*exp(-3*t)", 1.6, "volume=1.6,alimiter=limit=0.95"),
    ("Impacts", "Coup sourd", "0.9*sin(2*PI*(55*t+4*(1-exp(-30*t))))*exp(-12*t)+0.3*(random(0)*2-1)*exp(-60*t)", 0.6, "volume=1.4,alimiter=limit=0.95"),
    ("Impacts", "Choc cinéma", "0.8*sin(2*PI*31*t)*exp(-1.6*t)+0.5*(random(0)*2-1)*exp(-7*t)", 3.0, "lowpass=f=900,aecho=0.8:0.7:90|160:0.4|0.25,volume=1.8,alimiter=limit=0.95"),
    ("Impacts", "Claquement", "(random(0)*2-1)*(exp(-90*t)+0.6*gte(t,0.012)*exp(-70*(t-0.012)))", 0.35, "bandpass=f=1500:w=1600,volume=3,alimiter=limit=0.95"),
    ("Interface", "Pop", "0.8*sin(2*PI*(420*t+900*t*t*4))*exp(-32*t)", 0.18, "volume=1.2"),
    ("Interface", "Clic", "(random(0)*2-1)*exp(-900*t)+0.4*sin(2*PI*2200*t)*exp(-300*t)", 0.06, "volume=1.2"),
    ("Interface", "Ding", "0.5*sin(2*PI*1318.5*t)*exp(-3.2*t)+0.25*sin(2*PI*2637*t)*exp(-5*t)+0.12*sin(2*PI*3955*t)*exp(-8*t)", 1.6, "anull"),
    ("Interface", "Notification", "0.45*sin(2*PI*880*t)*exp(-7*t)+0.45*gte(t,0.13)*sin(2*PI*1174.7*(t-0.13))*exp(-6*(t-0.13))", 0.9, "anull"),
    ("Interface", "Réussite", "0.35*(sin(2*PI*523.25*t)*exp(-5*t)+gte(t,0.1)*sin(2*PI*659.25*t)*exp(-5*(t-0.1))+gte(t,0.2)*sin(2*PI*783.99*t)*exp(-3*(t-0.2)))", 1.4, "anull"),
    ("Interface", "Erreur", "0.35*(gt(sin(2*PI*150*t),0)*2-1)*lt(mod(t,0.22),0.15)", 0.42, "lowpass=f=1800"),
    ("Interface", "Bip censure", "0.5*sin(2*PI*1000*t)", 1.0, "afade=t=in:d=0.005,afade=t=out:st=0.99:d=0.01"),
    ("Interface", "Machine à écrire", "(random(0)*2-1)*exp(-160*mod(t,0.13))*(0.6+0.4*random(1))", 1.3, "bandpass=f=2600:w=2600,volume=2"),
    ("Interface", "Appareil photo", "(random(0)*2-1)*(exp(-70*t)+gte(t,0.09)*exp(-55*(t-0.09)))", 0.3, "highpass=f=900,volume=1.1"),
    ("Rétro", "Pièce", "0.3*(gt(sin(2*PI*if(lt(t,0.08),987.8,1318.5)*t),0)*2-1)*exp(-4*t)", 0.7, "anull"),
    ("Rétro", "Laser", "0.35*(gt(sin(2*PI*(1500*t-1900*t*t)),0)*2-1)*exp(-7*t)", 0.38, "anull"),
    ("Rétro", "Saut", "0.3*(gt(sin(2*PI*(260*t+900*t*t)),0)*2-1)*exp(-6*t)", 0.32, "anull"),
    ("Rétro", "Glitch", "0.4*(random(0)*2-1)*gt(random(1),0.4)*lt(mod(t,0.07),0.04)+0.3*(gt(sin(2*PI*90*t),0)*2-1)*lt(mod(t,0.11),0.05)", 0.6, "acrusher=bits=5:mix=0.7:mode=lin"),
    ("Ambiances", "Pluie", "0.35*(random(0)*2-1)", 10.0, "highpass=f=500,lowpass=f=6500,afade=t=in:d=0.6,afade=t=out:st=9:d=1"),
    ("Ambiances", "Vent", "(random(0)*2-1)*(0.5+0.35*sin(2*PI*0.17*t)+0.15*sin(2*PI*0.41*t))", 10.0, "lowpass=f=420,volume=3,afade=t=in:d=1,afade=t=out:st=9:d=1"),
    ("Ambiances", "Vagues", "(random(0)*2-1)*pow(0.5+0.5*sin(2*PI*0.14*t-1.5),2)", 14.0, "lowpass=f=1500,volume=1.3,afade=t=out:st=12.5:d=1.5"),
    ("Ambiances", "Vinyle", "0.03*(random(0)*2-1)+0.7*gt(random(1),0.9994)*(random(2)*2-1)", 10.0, "highpass=f=300"),
    ("Ambiances", "Battement de cœur", "0.9*sin(2*PI*48*t)*(exp(-14*mod(t,0.9))+0.7*gte(mod(t,0.9),0.24)*exp(-14*(mod(t,0.9)-0.24)))", 5.4, "volume=1.4,alimiter=limit=0.95"),
    ("Ambiances", "Compte à rebours", "0.45*sin(2*PI*if(lt(t,3),880,1760)*t)*exp(-9*mod(t,1))", 4.0, "anull"),
];

fn cols(ui: &Ui, min: f32) -> (usize, f32) { let w = ui.available_width() - 4.0; let n = ((w + 8.0) / (min + 8.0)).floor().max(1.0); (n as usize, (w - (n - 1.0) * 8.0) / n) }

impl App {
    fn sub_or(&self, k: &'static str, d: &str) -> String { self.sub.get(k).cloned().unwrap_or(d.into()) }
    /// Bande de vignettes d'un média, chargée en texture.
    pub fn strip(&mut self, ctx: &Context, id: u32) -> Option<(TextureId, u32, f32)> {
        if !self.strips.contains_key(&id) && let Some(Some(t)) = self.bank.thumbs.get(&id) {
            let im = ColorImage::from_rgba_unmultiplied([(t.w * t.n) as usize, t.h as usize], &t.px);
            self.strips.insert(id, (ctx.load_texture(format!("bande{id}"), im, TextureOptions::LINEAR), t.n, t.w as f32 / t.h as f32));
        }
        self.strips.get(&id).map(|s| (s.0.id(), s.1, s.2))
    }
    pub fn library(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let full = ui.max_rect();
        let bar = Rect::from_min_size(full.min, vec2(full.width(), 50.0));
        let v = [(Tab::Media, ic::FOLDER, "Média"), (Tab::Audio, ic::MUSIC, "Audio"), (Tab::Text, ic::TYPE, "Texte"), (Tab::Stickers, ic::STICKER, "Stickers"), (Tab::Fx, ic::SPARKLES, "Effets"), (Tab::Trans, ic::BLEND, "Transition"), (Tab::Caps, ic::CAPTIONS, "Légendes"), (Tab::Filters, ic::PALETTE, "Filtres"), (Tab::Adjust, ic::SLIDERS_HORIZONTAL, "Réglages")];
        let w = bar.width() / v.len() as f32;
        // même taille pour tous les noms ; trop étroit : les dessins seuls, le nom au survol
        let wide = v.iter().map(|x| ui.painter().layout_no_wrap(x.2.into(), f(10.0), DIM).size().x).fold(1.0, f32::max);
        let fs = (10.0 * (w - 3.0) / wide).min(10.0);
        for (i, (t, g, n)) in v.into_iter().enumerate() {
            let r = Rect::from_min_size(bar.min + vec2(i as f32 * w, 0.0), vec2(w, 50.0));
            let p = ui.interact(r, Id::new(("tab", i)), Sense::click()).on_hover_text(n);
            p.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, self.tab == t, n));
            if p.clicked() { self.tab = t; self.find.clear(); }
            let c = if self.tab == t { ACC } else if p.hovered() { TEXT } else { DIM };
            ui.painter().text(r.center_top() + vec2(0.0, if fs < 8.4 { 25.0 } else { 18.0 }), Align2::CENTER_CENTER, g, icf(17.0), c);
            if fs >= 8.4 { ui.painter().text(r.center_bottom() - vec2(0.0, 11.0), Align2::CENTER_CENTER, n, f(fs), c); }
        }
        ui.painter().hline(full.x_range(), bar.bottom(), Stroke::new(1.0, LINE));
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max).shrink(10.0);
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.set_clip_rect(body.expand(4.0).intersect(ui.clip_rect()));
            match self.tab { Tab::Media => self.lib_media(ui), Tab::Audio => self.lib_audio(ui), Tab::Text => self.lib_text(ui, frame), Tab::Stickers => self.lib_stickers(ui, frame), Tab::Fx => self.lib_fx(ui, frame), Tab::Trans => self.lib_trans(ui, frame), Tab::Caps => self.lib_caps(ui, frame), Tab::Filters => self.lib_filters(ui, frame), Tab::Adjust => self.lib_adjust(ui) }
        });
    }
    fn search(&mut self, ui: &mut Ui, hint: &str) { ui.add(TextEdit::singleline(&mut self.find).hint_text(hint).desired_width(f32::INFINITY).margin(Margin::symmetric(8, 5))); }
    fn lib_media(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if itb(ui, ic::PLUS, "Importer", true).clicked() { self.act("import"); }
            ui.menu_button("Capturer", |ui| {
                ui.set_min_width(230.0);
                if self.cap.is_some() || self.rec.is_some() { if ui.button("Arrêter l'enregistrement").clicked() { self.act("stop_rec"); ui.close(); } return; }
                if self.mics.is_none() { self.mics = Some((crate::plat::devices("video"), crate::plat::devices("audio"))); }
                let (cams, mics) = self.mics.clone().unwrap();
                let mut go: Option<(Option<String>, Option<String>)> = None;
                if ui.button("Écran").clicked() { go = Some((None, None)); }
                for m in &mics { if ui.button(format!("Écran + {m}")).clicked() { go = Some((None, Some(m.clone()))); } }
                for c in &cams { ui.separator(); if ui.button(format!("Caméra {c}")).clicked() { go = Some((Some(c.clone()), None)); } for m in &mics { if ui.button(format!("{c} + {m}")).clicked() { go = Some((Some(c.clone()), Some(m.clone()))); } } }
                if let Some((c, m)) = go { match ops::Capture::start(c.as_deref(), m.as_deref(), self.ed.head) { Ok(x) => { self.cap = Some(x); self.say("Enregistrement en cours"); } Err(e) => self.oops(e) } ui.close(); }
            }).response.on_hover_text("Écran, caméra, micro");
            if let Some(c) = &self.cap { let s = c.t0.elapsed().as_secs(); if ui.button(RichText::new(format!("■ {:02}:{:02}", s / 60, s % 60)).color(RED)).clicked() { self.act("stop_rec"); } ui.ctx().request_repaint_after(std::time::Duration::from_millis(500)); }
            if self.importing > 0 { ui.spinner(); }
        });
        ui.add_space(4.0);
        if self.ed.p.media.is_empty() {
            let r = ui.available_rect_before_wrap();
            let q = Rect::from_min_size(r.min, vec2(r.width(), r.height().min(230.0)));
            let p = ui.allocate_rect(q, Sense::click());
            ui.painter().rect(q, 6.0, if p.hovered() { RAISED } else { FIELD }, Stroke::new(1.0, HOVER), StrokeKind::Inside);
            ui.painter().text(q.center() - vec2(0.0, 16.0), Align2::CENTER_CENTER, ic::DOWNLOAD, icf(26.0), DIM);
            ui.painter().text(q.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, "Dépose tes vidéos, photos et sons ici", f(13.0), TEXT);
            ui.painter().text(q.center() + vec2(0.0, 33.0), Align2::CENTER_CENTER, "ou clique pour les choisir", f(11.5), DIM);
            if p.clicked() { self.pick_import(); }
            if self.lost { ui.add_space(12.0); if itb(ui, ic::UNDO_2, "Reprendre le montage non enregistré", true).clicked() { self.resume(); return; } }
            if !self.prefs.recent.is_empty() { ui.add_space(12.0); ui.label(semi("Projets récents", 12.5)); for p in self.prefs.recent.clone() { let n = std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(); if ui.add(Button::new(n).fill(Color32::TRANSPARENT)).on_hover_text(&p).clicked() && let Err(e) = self.open(&p) { self.oops(e); } } }
            return;
        }
        let mut s = self.sub_or("media", "Tout");
        pills(ui, &mut s, &["Tout", "Vidéos", "Images", "Sons"]); self.sub.insert("media", s.clone());
        if self.ed.p.media.len() > 8 { self.search(ui, "Chercher un fichier"); }
        let fd = self.find.to_lowercase();
        let un = self.unused();
        let v: Vec<Media> = self.ed.p.media.iter().filter(|m| (match s.as_str() { "Vidéos" => m.kind == Kind::Video, "Images" => m.kind == Kind::Image, "Sons" => m.kind == Kind::Audio, _ => true }) && m.name.to_lowercase().contains(&fd)).cloned().collect();
        self.source(ui);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.media_grid(ui, &v, &un));
    }
    /// Aperçu d'un média avant de le poser : choisir début et fin.
    fn source(&mut self, ui: &mut Ui) {
        let Some((id, a, b, at)) = self.src_view else { return };
        let Some(m) = self.ed.p.media(id).cloned() else { self.src_view = None; return };
        let (mut a, mut b, mut at) = (a, b, at);
        ui.group(|ui| {
            ui.horizontal(|ui| { ui.label(semi(m.name.chars().take(34).collect::<String>(), 12.0)); ui.with_layout(Layout::right_to_left(Align::Center), |ui| if ib(ui, ic::X, "Fermer", false).clicked() { self.src_view = None; }); });
            if let Some((t, n, ar)) = self.strip(ui.ctx(), id) { let w = ui.available_width().min(260.0); let (r, _) = ui.allocate_exact_size(vec2(w, w / ar.max(0.6)), Sense::hover()); let k = ((at / m.dur.max(0.01) * n as f64) as u32).min(n - 1) as f32 / n as f32; ui.painter().image(t, r, Rect::from_min_max(pos2(k, 0.0), pos2(k + 1.0 / n as f32, 1.0)), Color32::WHITE); }
            let (r, p) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click_and_drag());
            let x = |t: f64| r.left() + (t / m.dur.max(0.01)) as f32 * r.width();
            ui.painter().rect_filled(r, 3.0, FIELD); ui.painter().rect_filled(Rect::from_x_y_ranges(x(a)..=x(b), r.y_range()), 3.0, ACC.gamma_multiply(0.35)); ui.painter().vline(x(at), r.y_range(), Stroke::new(2.0, TEXT));
            if let Some(q) = p.interact_pointer_pos() { at = (((q.x - r.left()) / r.width()) as f64 * m.dur).clamp(0.0, m.dur); }
            ui.horizontal(|ui| {
                if ui.button("Début ici").clicked() { a = at.min(b - 0.1).max(0.0); }
                if ui.button("Fin ici").clicked() { b = at.max(a + 0.1); }
                ui.label(dim(format!("{:.1} s", b - a)));
                let (r, p) = { let p = ui.add(Button::new("Ajouter").sense(Sense::click_and_drag())); (p.rect, p) }; let _ = r;
                p.dnd_set_drag_payload(Drag::Media(id, Some((a, b))));
                if p.clicked() { let h = self.ed.head; self.drop(Drag::Media(id, Some((a, b))), h, None, false); }
            });
        });
        if self.src_view.is_some() { self.src_view = Some((id, a, b, at)); }
    }
    fn media_grid(&mut self, ui: &mut Ui, v: &[Media], un: &std::collections::HashSet<u32>) {
        let (n, w) = cols(ui, 104.0);
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        for row in v.chunks(n) {
            ui.horizontal(|ui| for m in row {
                let tex = self.strip(ui.ctx(), m.id);
                let (im, p) = card(ui, w, w * 0.62, &m.name, self.src_view.is_some_and(|s| s.0 == m.id), None, if m.kind == Kind::Audio { ic::MUSIC } else { ic::FILM }, Sense::click_and_drag());
                if let Some((t, k, ar)) = tex {
                    // au survol, la vignette parcourt la vidéo
                    let hv = p.hover_pos().map_or(0.0, |q| ((q.x - im.left()) / im.width()).clamp(0.0, 0.999));
                    let i = (hv * k as f32).floor();
                    let (iw, ih) = if ar > im.aspect_ratio() { (im.width(), im.width() / ar) } else { (im.height() * ar, im.height()) };
                    ui.painter().rect_filled(im.shrink(1.0), R, Color32::from_rgb(14, 14, 16));
                    ui.painter().image(t, Rect::from_center_size(im.center(), vec2(iw, ih)).shrink(1.0), Rect::from_min_max(pos2(i / k as f32, 0.0), pos2((i + 1.0) / k as f32, 1.0)), Color32::WHITE);
                }
                if m.kind != Kind::Image { let s = format!("{:02}:{:02}", m.dur as i64 / 60, m.dur as i64 % 60); let q = Rect::from_min_size(im.right_bottom() - vec2(37.0, 17.0), vec2(35.0, 15.0)); ui.painter().rect_filled(q, 3.0, Color32::from_black_alpha(170)); ui.painter().text(q.center(), Align2::CENTER_CENTER, s, f(10.5), TEXT); }
                if !un.contains(&m.id) { let g = ui.painter().layout_no_wrap("Ajouté".into(), f(10.0), TEXT); let q = Rect::from_min_size(im.left_top() + vec2(4.0, 4.0), g.size() + vec2(8.0, 3.0)); ui.painter().rect_filled(q, 3.0, Color32::from_black_alpha(190)); ui.painter().galley(q.min + vec2(4.0, 1.5), g, TEXT); }
                p.dnd_set_drag_payload(Drag::Media(m.id, None));
                self.plus(ui, im, &p, Drag::Media(m.id, None));
                if p.clicked() { self.src_view = Some((m.id, 0.0, m.dur, 0.0)); }
                p.on_hover_text(format!("{}\n{}", m.name, if m.w > 0 { format!("{} × {}", m.w, m.h) } else { "Son".into() })).context_menu(|ui| {
                    ui.set_min_width(200.0);
                    if ui.button("Ajouter à la tête de lecture").clicked() { let h = self.ed.head; self.drop(Drag::Media(m.id, None), h, None, false); ui.close(); }
                    if m.kind != Kind::Audio && ui.button("Ajouter au-dessus").clicked() { let h = self.ed.head; self.drop(Drag::Media(m.id, None), h, None, true); ui.close(); }
                    if m.kind == Kind::Image && ui.button("Utiliser comme fond").clicked() { self.ed.begin(""); self.ed.p.bg = m.path.clone(); ui.close(); }
                    if ui.button("Montrer dans le dossier").clicked() { crate::plat::show(&m.path, true); ui.close(); }
                    if ui.button("Retirer du projet").clicked() { self.ed.begin(""); let id = m.id; for t in &mut self.ed.p.tracks { t.clips.retain(|c| c.media != id); } self.ed.p.media.retain(|x| x.id != id); self.ed.settle(); self.strips.remove(&id); ui.close(); }
                });
            });
        }
    }
    /// Petit bouton « + » au survol d'une carte.
    fn plus(&mut self, ui: &mut Ui, im: Rect, p: &Response, d: Drag) {
        if p.contains_pointer() { let c = im.right_bottom() - vec2(13.0, 13.0); ui.painter().circle_filled(c, 10.0, ACC); ui.painter().text(c, Align2::CENTER_CENTER, ic::PLUS, icf(13.0), Color32::BLACK); if p.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|q| (q - c).length() < 13.0) { let h = self.ed.head; self.drop(d, h, None, false); return; } }
        if p.double_clicked() { let h = self.ed.head; self.drop(d, h, None, false); }
    }
    fn lib_audio(&mut self, ui: &mut Ui) {
        let mut s = self.sub_or("audio", "Bruitages");
        pills(ui, &mut s, &["Bruitages", "Mes sons", "Voix lue", "Voix off"]); self.sub.insert("audio", s.clone());
        match s.as_str() {
            "Bruitages" => {
                self.search(ui, "Chercher un bruitage");
                let fd = self.find.to_lowercase();
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let mut cat = "";
                    for (i, x) in SFX.iter().enumerate().filter(|x| x.1.1.to_lowercase().contains(&fd)) {
                        if x.0 != cat { cat = x.0; ui.add_space(4.0); ui.label(semi(cat, 12.0)); }
                        let (r, p) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                        ui.painter().rect_filled(r, 4.0, if p.hovered() { HOVER } else { RAISED });
                        ui.painter().text(r.left_center() + vec2(14.0, 0.0), Align2::CENTER_CENTER, ic::AUDIO_LINES, icf(13.0), DIM);
                        ui.painter().text(r.left_center() + vec2(28.0, 0.0), Align2::LEFT_CENTER, x.1, f(12.5), TEXT);
                        ui.painter().text(r.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, format!("{:.1} s", x.3), f(11.0), DIM);
                        if p.on_hover_text("Clique pour le poser à la tête de lecture").clicked() { let h = self.ed.head; self.add_sfx(i, h); }
                    }
                    ui.add_space(8.0);
                    ui.label(dim("Pour la musique, prends un titre libre puis importe-le :"));
                    ui.horizontal_wrapped(|ui| for (n, u) in [("Pixabay Music", "https://pixabay.com/fr/music/"), ("Incompetech", "https://incompetech.com/music/"), ("YouTube Audio Library", "https://studio.youtube.com/channel/UC/music")] { if ui.link(n).clicked() { ui.ctx().open_url(OpenUrl::new_tab(u)); } });
                });
            }
            "Mes sons" => {
                if itb(ui, ic::PLUS, "Importer", true).clicked() { self.act("import"); }
                let un = self.unused();
                let v: Vec<Media> = self.ed.p.media.iter().filter(|m| m.kind == Kind::Audio || m.audio).cloned().collect();
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.media_grid(ui, &v, &un));
            }
            "Voix lue" => {
                if self.voices.is_none() { self.voices = Some(crate::plat::voices()); }
                let v = self.voices.clone().unwrap();
                ui.label(dim("Le texte est lu par une voix installée dans Windows."));
                ui.add(TextEdit::multiline(&mut self.tts.0).hint_text("Écris le texte à lire").desired_rows(6).desired_width(f32::INFINITY));
                if self.tts.1.is_empty() { self.tts.1 = v.iter().find(|n| n.contains("Hortense") || n.contains("Julie") || n.contains("Paul")).or(v.first()).cloned().unwrap_or_default(); }
                ComboBox::from_id_salt("voix").width(ui.available_width() - 8.0).selected_text(&self.tts.1).show_ui(ui, |ui| for n in &v { ui.selectable_value(&mut self.tts.1, n.clone(), n); });
                ui.add(Slider::new(&mut self.tts.2, -8..=8).text("Vitesse"));
                ui.horizontal(|ui| {
                    if itb(ui, ic::PLAY, "Créer la voix", true).clicked() && !self.tts.0.trim().is_empty() { let h = self.ed.head; self.jobs.push(ops::tts(&self.tts.0, &self.tts.1, self.tts.2, h)); }
                    if ui.button("Lire les sous-titres").on_hover_text("Une voix par sous-titre, calée sur son début").clicked() { for (_, a, _, t) in self.ed.captions() { self.jobs.push(ops::tts(&crate::text::plain(&t), &self.tts.1, self.tts.2, a)); } }
                });
            }
            _ => {
                ui.label(dim("Enregistre ta voix pendant que la vidéo défile. Le son se pose à la tête de lecture."));
                let on = self.rec.is_some();
                if itb(ui, ic::MIC, if on { "Arrêter" } else { "Commencer" }, true).clicked() { self.act("record"); }
                if let Some(r) = &self.rec { ui.label(RichText::new(format!("{:.1} s", r.secs())).color(RED).size(20.0)); }
            }
        }
    }
    pub fn add_sfx(&mut self, i: usize, t: f64) -> String {
        let x = SFX[i];
        let p = ops::dir("Bruitages").join(format!("{}.wav", x.1));
        if !p.exists() {
            let o = crate::media::ff().args(["-f", "lavfi", "-i", &format!("aevalsrc='{}':s=48000:d={}", x.2, x.3), "-af", x.4, "-ac", "2"]).arg(&p).output();
            if !o.as_ref().is_ok_and(|o| o.status.success()) { let e = o.map(|o| String::from_utf8_lossy(&o.stderr).to_string()).unwrap_or_default(); self.oops(format!("Bruitage impossible : {e}")); return String::new(); }
        }
        let s = p.to_string_lossy().replace('\\', "/");
        self.import(vec![s.clone()], Some((t, true)));
        s
    }
    fn lib_text(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let mut s = self.sub_or("text", "Styles");
        pills(ui, &mut s, &["Styles", "Modèles", "Mes réglages"]); self.sub.insert("text", s.clone());
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut self.text_new).hint_text("Ton texte").desired_width(ui.available_width() - 104.0));
            let t = if self.text_new.trim().is_empty() { "Ton texte".to_string() } else { self.text_new.clone() };
            if itb(ui, ic::PLUS, "Ajouter", true).clicked() { let h = self.ed.head; self.drop(Drag::Text(t, String::new()), h, None, true); self.text_new.clear(); }
        });
        let t = if self.text_new.trim().is_empty() { "Ton texte".to_string() } else { self.text_new.clone() };
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match s.as_str() {
            "Styles" => { let v: Vec<_> = effects::TEXT_STYLES.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect(); self.grid_of(ui, frame, "text", 92.0, 0.56, &v, |k| Drag::Text(t.clone(), k.into())); }
            "Modèles" => { let v: Vec<_> = effects::TEXT_TEMPLATES.iter().enumerate().map(|(i, x)| (i.to_string(), x.0.to_string())).collect(); self.grid_of(ui, frame, "tpl", 130.0, 0.56, &v, |k| Drag::Template(k.parse().unwrap_or(0))); }
            _ => self.presets(ui),
        });
    }
    fn presets(&mut self, ui: &mut Ui) {
        if self.prefs.presets.is_empty() { ui.label(dim("Clic droit sur un clip puis « Garder comme réglage » pour le retrouver ici.")); }
        let mut del = None;
        for i in 0..self.prefs.presets.len() {
            let (n, c) = self.prefs.presets[i].clone();
            ui.horizontal(|ui| {
                let mut m = n.clone();
                if ui.add(TextEdit::singleline(&mut m).desired_width(ui.available_width() - 150.0)).changed() { self.prefs.presets[i].0 = m; self.save_prefs(); }
                if ui.button("Appliquer").clicked() { if self.ed.sel.is_empty() && c.kind == Kind::Text { let mut k = c.clone(); k.id = 0; k.start = self.ed.head; self.ed.begin(""); k.id = self.ed.p.nid(); self.ed.place(k); } else { self.ed.edit("", |d| { let t = d.st("text").to_string(); let w = d.st("words").to_string(); d.p = c.p.clone(); d.k = c.k.clone(); d.s = c.s.clone(); d.fx = c.fx.clone(); d.curves = c.curves.clone(); d.set_str("text", &t); d.set_str("words", &w); }); } }
                if ib(ui, ic::TRASH_2, "Supprimer ce réglage", false).clicked() { del = Some(i); }
            });
        }
        if let Some(i) = del { self.prefs.presets.remove(i); self.save_prefs(); }
    }
    /// Grille de vignettes rendues par le moteur, animées au survol.
    fn grid_of(&mut self, ui: &mut Ui, frame: &mut eframe::Frame, kind: &str, min: f32, ratio: f32, v: &[(String, String)], mk: impl Fn(&str) -> Drag) {
        let (n, w) = cols(ui, min);
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        let h = w * ratio + 18.0 + 6.0;
        for row in v.chunks(n) {
            let top = ui.cursor().top();
            if top > ui.clip_rect().bottom() || top + h < ui.clip_rect().top() { ui.add_space(h - 6.0); continue; }
            ui.horizontal(|ui| for (k, name) in row {
                let hov = ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| Rect::from_min_size(ui.cursor().min, vec2(w, h - 6.0)).intersect(ui.clip_rect()).contains(p));
                let tex = self.look(frame, kind, k, hov);
                let (im, p) = card(ui, w, w * ratio, name, false, tex.map(|t| (t, UV)), "", Sense::click_and_drag());
                let fk = format!("{kind}:{k}");
                let fav = self.prefs.fav.contains(&fk);
                if fav || hov { let c = im.right_top() + vec2(-11.0, 11.0); ui.painter().text(c, Align2::CENTER_CENTER, if fav { ic::HEART } else { ic::STAR }, icf(13.0), if fav { RED } else { Color32::WHITE }); if p.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|q| (q - c).length() < 11.0) { if fav { self.prefs.fav.retain(|f| *f != fk); } else { self.prefs.fav.push(fk); } self.save_prefs(); continue; } }
                p.dnd_set_drag_payload(mk(k));
                self.plus(ui, im, &p, mk(k));
                if hov { ui.ctx().request_repaint(); }
            });
        }
    }
    fn filtered(&self, kind: &str, cat: &str, v: Vec<(String, String, String)>) -> Vec<(String, String)> {
        let fd = self.find.to_lowercase();
        v.into_iter().filter(|x| if !fd.is_empty() { x.1.to_lowercase().contains(&fd) || x.0.to_lowercase().contains(&fd) } else { match cat { "Tout" => true, "Favoris" => self.prefs.fav.contains(&format!("{kind}:{}", x.0)), c => x.2 == c } }).map(|x| (x.0, x.1)).collect()
    }
    fn lib_stickers(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let cats: Vec<&str> = effects::STICKERS.iter().map(|s| s.0).collect();
        let mut s = self.sub_or("stickers", cats[0]);
        pills(ui, &mut s, &cats); self.sub.insert("stickers", s.clone());
        let v: Vec<_> = effects::STICKERS.iter().filter(|x| x.0 == s).flat_map(|x| x.1.split_whitespace()).map(|e| (e.to_string(), String::new())).collect();
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.grid_of(ui, frame, "sticker", 58.0, 1.0, &v, |k| Drag::Sticker(k.into())));
    }
    fn lib_fx(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let mut cats = vec!["Tout", "Favoris"]; for x in effects::FX { if !cats.contains(&x.cat) { cats.push(x.cat); } }
        self.search(ui, "Chercher un effet");
        let mut s = self.sub_or("fx", "Tout"); pills(ui, &mut s, &cats); self.sub.insert("fx", s.clone());
        ui.label(dim("Dépose sur un clip pour l'appliquer à lui seul, ou sur la timeline pour tout ce qui est dessous."));
        let v = self.filtered("fx", &s, effects::FX.iter().map(|x| (x.id.to_string(), x.label.to_string(), x.cat.to_string())).collect());
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.grid_of(ui, frame, "fx", 92.0, 0.5625, &v, |k| Drag::Fx(k.into())));
    }
    fn lib_trans(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.search(ui, "Chercher une transition");
        let mut cats = vec!["Tout", "Favoris"]; cats.extend(effects::TRANS_CATS);
        let mut s = self.sub_or("trans", "Tout"); pills(ui, &mut s, &cats); self.sub.insert("trans", s.clone());
        ui.horizontal(|ui| {
            let mut d: f64 = self.sub_or("trans_dur", "0.6").parse().unwrap_or(0.6);
            if ui.add(DragValue::new(&mut d).range(0.1..=5.0).speed(0.02).suffix(" s").prefix("Durée ")).changed() { self.sub.insert("trans_dur", format!("{d:.2}")); }
            if ui.button("Au hasard partout").on_hover_text("Une transition différente sur chaque coupe").clicked() { let n0 = self.ed.depth(); let cuts: Vec<u32> = self.ed.p.tracks[self.ed.main()].clips.iter().map(|c| c.id).collect(); let mut r = self.t0.elapsed().as_nanos() as usize; for i in cuts { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); let k = effects::TRANSITIONS[(r >> 20) % effects::TRANSITIONS.len()].0; self.ed.set_trans(i, Some((k, d))); } self.ed.squash(n0); }
        });
        let v = self.filtered("trans", &s, (0..effects::TRANSITIONS.len()).map(|i| { let (n, c) = effects::trans_info(i); (effects::TRANSITIONS[i].0.to_string(), n, c.to_string()) }).collect());
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.grid_of(ui, frame, "trans", 92.0, 0.5625, &v, |k| Drag::Trans(k.into())));
    }
    fn lib_filters(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let mut cats = vec!["Tout", "Favoris"]; for x in effects::FILTERS { if !cats.contains(&x.2) { cats.push(x.2); } }
        self.search(ui, "Chercher un filtre");
        let mut s = self.sub_or("filters", "Tout"); pills(ui, &mut s, &cats); self.sub.insert("filters", s.clone());
        let v = self.filtered("filter", &s, effects::FILTERS.iter().map(|x| (x.0.to_string(), x.1.to_string(), x.2.to_string())).collect());
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.grid_of(ui, frame, "filter", 92.0, 0.5625, &v, |k| Drag::Filter(k.into())));
    }
    fn lib_adjust(&mut self, ui: &mut Ui) {
        ui.label(dim("Un calque de réglage change les couleurs de tout ce qui est dessous."));
        let p = ui.add(Button::new("Ajouter un calque de réglage").sense(Sense::click_and_drag()).min_size(vec2(ui.available_width(), 34.0)));
        p.dnd_set_drag_payload(Drag::Adjust);
        if p.clicked() { let h = self.ed.head; self.drop(Drag::Adjust, h, None, true); }
        if ui.add(Button::new("Ajouter une LUT (.cube, .3dl)").min_size(vec2(ui.available_width(), 34.0))).clicked() && let Some(f) = crate::plat::FileDialog::new().add_filter("LUT", &["cube", "3dl"]).pick_file() {
            let h = self.ed.head; let id = self.ed.add_effect(Kind::Adjust, "", h, 3.0); if let Some(c) = self.ed.p.clip_mut(id) { c.set_str("lut", &f.to_string_lossy()); }
        }
        ui.add_space(8.0); ui.label(semi("Mes réglages", 12.5));
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.presets(ui));
    }
    fn lib_caps(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let mut s = self.sub_or("caps", "Automatiques");
        pills(ui, &mut s, &["Automatiques", "Liste", "Fichier"]); self.sub.insert("caps", s.clone());
        match s.as_str() {
            "Automatiques" => {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.label(dim("La voix de la timeline est transcrite sur ton ordinateur, sans rien envoyer."));
                Grid::new("cap").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                    ui.label("Langue"); ComboBox::from_id_salt("lg").selected_text(match self.cap_opts.0.as_str() { "fr" => "Français", "en" => "Anglais", "es" => "Espagnol", "de" => "Allemand", "pt" => "Portugais", "ar" => "Arabe", _ => "Détecter" }).show_ui(ui, |ui| for (k, n) in [("fr", "Français"), ("en", "Anglais"), ("es", "Espagnol"), ("de", "Allemand"), ("pt", "Portugais"), ("ar", "Arabe"), ("auto", "Détecter")] { ui.selectable_value(&mut self.cap_opts.0, k.into(), n); }); ui.end_row();
                    ui.label("Précision"); ui.horizontal(|ui| for m in ops::MODELS { ui.selectable_value(&mut self.cap_opts.1, m.0.into(), m.1); }); ui.end_row();
                    ui.label("Mots par ligne"); ui.add(Slider::new(&mut self.cap_opts.2, 1..=12)); ui.end_row();
                });
                let ok = ops::model_ok(&self.cap_opts.1);
                if !ok { ui.label(dim("Ce modèle de transcription n'est pas encore sur ton ordinateur.")); if itb(ui, ic::DOWNLOAD, "Télécharger le modèle", true).clicked() && let Some(j) = ops::download_model(&self.cap_opts.1) { self.jobs.push(j); } }
                else if itb(ui, ic::CAPTIONS, "Créer les sous-titres", true).clicked() { self.start_captions(); }
                ui.add_space(8.0); ui.label(semi("Style", 12.5));
                let v: Vec<_> = effects::CAPTION_STYLES.iter().enumerate().map(|(i, x)| (i, i.to_string(), x.0)).collect();
                let (n, w) = cols(ui, 130.0);
                for row in v.chunks(n) { ui.horizontal(|ui| for (i, k, l) in row { let hov = false; let t = self.look(frame, "cap", k, hov); let (_, p) = card(ui, w, w * 0.56, l, self.cap_opts.3 == *i, t.map(|t| (t, UV)), "", Sense::click()); if p.clicked() { self.cap_opts.3 = *i; let i = *i; self.ed.on_captions("", |c| edit::caption_style(c, i)); } }); }
                });
            }
            "Liste" => {
                let v = self.ed.captions();
                if v.is_empty() { ui.label(dim("Aucun sous-titre pour l'instant.")); }
                ui.horizontal(|ui| {
                    if ui.button("Ajouter ici").clicked() { let (h, st) = (self.ed.head, self.cap_opts.3); self.ed.add_captions(vec![(h, h + 2.0, "Nouveau sous-titre".into(), String::new())], st); }
                    if !v.is_empty() && ui.button("Tout sélectionner").clicked() { self.ed.sel = v.iter().map(|c| c.0).collect(); self.insp = Insp::Text; }
                    if !v.is_empty() && ui.button("Exporter").clicked() { self.export_srt(); }
                });
                let wide = (ui.available_width() - 165.0).max(80.0);
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| for (id, a, b, t) in v {
                    ui.horizontal(|ui| {
                        let on = self.ed.head >= a && self.ed.head < b;
                        if ui.add(Button::new(RichText::new(format!("{:02}:{:04.1}", a as i64 / 60, a % 60.0)).size(11.0).color(if on { ACC } else { DIM })).fill(Color32::TRANSPARENT)).clicked() { self.seek(a + 0.01); self.ed.sel = vec![id]; }
                        let mut s = t.clone();
                        if ui.add(TextEdit::singleline(&mut s).desired_width(wide)).changed() { self.ed.begin("sous-titre"); if let Some(c) = self.ed.p.clip_mut(id) { let same = crate::text::plain(&s).split_whitespace().count() == crate::text::plain(&t).split_whitespace().count(); if same && !c.st("words").is_empty() { let w: Vec<(f64, f64, String)> = crate::text::words(c.st("words")).into_iter().zip(crate::text::plain(&s).split_whitespace()).map(|(w, n)| (w.0, w.1, n.to_string())).collect(); c.set_str("words", &edit::fmt_words(&w)); } else { c.set_str("words", ""); } c.set_str("text", &s); } }
                        if ib(ui, ic::SCISSORS, "Couper aussi ce passage de la vidéo", false).clicked() { self.ed.cut_range(a, b, None); }
                        if ib(ui, ic::X, "Supprimer", false).clicked() { self.ed.delete(&[id]); }
                    });
                });
            }
            _ => {
                ui.label(dim("Importe un fichier .srt : chaque ligne devient un sous-titre modifiable."));
                if itb(ui, ic::DOWNLOAD, "Importer un .srt", true).clicked() && let Some(f) = crate::plat::FileDialog::new().add_filter("Sous-titres", &["srt", "vtt"]).pick_file() {
                    match std::fs::read(&f) { Ok(b) => { let v = edit::parse_srt(&String::from_utf8_lossy(&b)); let st = self.cap_opts.3; let n = self.ed.add_captions(v, st); self.sub.insert("caps", "Liste".into()); self.say(format!("{n} sous-titres importés")); } Err(e) => self.oops(e.to_string()) }
                }
            }
        }
    }
}
