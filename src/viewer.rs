//! Lecteur : image, poignées, transport.
use crate::app::*;
use crate::model::*;
use crate::style::*;
use eframe::egui::*;

#[derive(Clone, Copy)]
struct Grab { id: u32, mode: u8, at: Pos2, x: f32, y: f32, scale: f32, rot: f32, n: usize, kt: f64 }

pub const RATIOS: &[(&str, u32, u32, &str)] = &[("16:9", 1920, 1080, "YouTube, écran"), ("9:16", 1080, 1920, "TikTok, Reels, Shorts"), ("1:1", 1080, 1080, "Carré"), ("4:5", 1080, 1350, "Post Instagram"), ("3:4", 1080, 1440, "Portrait"), ("4:3", 1440, 1080, "Classique"), ("2:1", 2160, 1080, "Large"), ("21:9", 2520, 1080, "Cinéma"), ("1.85:1", 1998, 1080, "Cinéma")];

impl App {
    pub fn viewer(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let full = ui.max_rect();
        let bar = Rect::from_min_max(pos2(full.left(), full.bottom() - 38.0), full.max);
        let head = if self.full { 0.0 } else { 30.0 };
        let area = Rect::from_min_max(pos2(full.left() + 8.0, full.top() + head), pos2(full.right() - 8.0, bar.top() - 4.0));
        if !self.full { ui.painter().text(pos2(full.left() + 12.0, full.top() + 15.0), Align2::LEFT_CENTER, "Lecteur", FontId::new(12.5, FontFamily::Name("semi".into())), TEXT); }
        self.preview(frame, area.size());
        let ar = self.ed.p.w as f32 / self.ed.p.h as f32;
        let (mut w, mut h) = (area.width(), area.width() / ar);
        if h > area.height() { h = area.height(); w = h * ar; }
        let img = Rect::from_center_size(area.center(), vec2(w, h) * self.vzoom);
        let pt = ui.painter_at(area.expand(2.0));
        pt.rect_filled(img, 0.0, Color32::BLACK);
        let empty = self.ed.p.dur() <= 0.0;
        if let Some((t, ..)) = self.view && !empty { pt.image(t, img, UV, Color32::WHITE); }
        if empty { pt.text(img.center(), Align2::CENTER_CENTER, "Importe un média puis glisse-le dans la timeline", f(13.0), DIM); }
        let rs = ui.interact(area, Id::new("viewer"), Sense::click_and_drag());
        if self.guides || self.grid {
            let s = Stroke::new(1.0, Color32::from_white_alpha(90));
            for k in [1.0f32 / 3.0, 2.0 / 3.0] { if self.grid { pt.vline(img.left() + img.width() * k, img.y_range(), s); pt.hline(img.x_range(), img.top() + img.height() * k, s); } }
            if self.guides { for k in [0.9f32, 0.8] { pt.rect_stroke(Rect::from_center_size(img.center(), img.size() * k), 0.0, s, StrokeKind::Middle); } pt.vline(img.center().x, img.y_range(), s); pt.hline(img.x_range(), img.center().y, s); }
        }
        if !empty && !self.player.playing() { self.handles(ui, &pt, img, &rs); }
        if ui.rect_contains_pointer(area) && ui.input(|i| i.modifiers.command) { let d = ui.input(|i| i.smooth_scroll_delta().y); if d != 0.0 { self.vzoom = (self.vzoom * (d * 0.004).exp()).clamp(0.25, 8.0); } }
        self.cam_strip(ui, area);
        self.transport(ui, bar);
    }
    fn handles(&mut self, ui: &mut Ui, pt: &Painter, img: Rect, rs: &Response) {
        let hd = self.ed.head;
        let at = |p: Pos2| pos2((p.x - img.left()) / img.width(), (p.y - img.top()) / img.height());
        let geo = |b: &crate::gpu::Bx| (pos2(img.left() + b.cx * img.width(), img.top() + b.cy * img.height()), vec2(b.hw * img.width(), b.hh * img.height()), b.rot);
        // suivi de mouvement : on attend un clic
        if let Some((src, target)) = self.track_pick {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            if rs.clicked() && let Some(p) = rs.interact_pointer_pos() {
                self.track_pick = None;
                self.track_at(src, target, at(p));
            }
            return;
        }
        if self.pick_key {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            if rs.clicked() && let Some(p) = rs.interact_pointer_pos() {
                self.pick_key = false;
                let q = at(p);
                let on = self.ed.target().first().and_then(|i| self.ed.p.clip(*i)).map(|c| c.v("key", 0.0)).unwrap_or(0.0);
                if on > 0.5 { self.ed.edit("", |c| { c.p.insert("key".into(), 0.0); }); }
                let (w, h) = (240, (240.0 / img.aspect_ratio()) as i32 / 2 * 2);
                let px = self.grab(hd, w, h);
                let i = (((q.y * h as f32) as i32).clamp(0, h - 1) * w + ((q.x * w as f32) as i32).clamp(0, w - 1)) as usize * 4;
                let c = unhex(Color32::from_rgb(px[i], px[i + 1], px[i + 2]));
                self.ed.edit("", |k| { k.set_str("key_color", &c); k.p.insert("key".into(), 1.0); });
            }
            return;
        }
        let vis: Vec<u32> = self.ed.p.tracks.iter().filter(|t| !t.hide && !t.lock && t.kind != TrackKind::Audio && t.kind != TrackKind::Effect).flat_map(|t| &t.clips).filter(|c| !c.off && hd >= c.start && hd < c.end()).map(|c| c.id).collect();
        let hit = |b: &crate::gpu::Bx, p: Pos2| { let (c, s, r) = geo(b); let d = p - c; let (sn, cs) = r.sin_cos(); let q = vec2(d.x * cs + d.y * sn, -d.x * sn + d.y * cs); q.x.abs() <= s.x.max(8.0) && q.y.abs() <= s.y.max(8.0) };
        let gid = Id::new("vgrab");
        let sel = self.ed.sel.first().copied().filter(|i| vis.contains(i));
        let corners = |b: &crate::gpu::Bx| { let (c, s, r) = geo(b); let (sn, cs) = r.sin_cos(); [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| { let v = vec2(x * s.x, y * s.y); c + vec2(v.x * cs - v.y * sn, v.x * sn + v.y * cs) }) };
        let mut knob = Pos2::ZERO;
        // trajectoire du clip : un point par dixième de seconde (serrés = lent), un carré par image clé
        let mut path: Vec<(f64, Pos2)> = vec![];
        if let Some(c) = sel.and_then(|i| self.ed.p.clip(i)).filter(|c| ["x", "y"].iter().any(|k| c.k.get(*k).is_some_and(|k| k.len() > 1))) {
            let to = |t: f64| img.center() + vec2(c.v("x", t) * img.width() / 2.0, -c.v("y", t) * img.height() / 2.0);
            let mut ts: Vec<f64> = ["x", "y"].iter().filter_map(|k| c.k.get(*k)).flatten().map(|k| k.t).filter(|t| *t > -0.01 && *t < c.dur + 0.01).collect();
            ts.sort_by(f64::total_cmp); ts.dedup_by(|a, b| (*a - *b).abs() < 0.011);
            if let (Some(a), Some(b)) = (ts.first(), ts.last()) {
                pt.line((0..=160).map(|i| to(a + (b - a) * i as f64 / 160.0)).collect(), Stroke::new(1.5, ACC));
                let st = ((b - a) / 80.0).max(0.1); let mut t = *a; while t < *b { pt.circle_filled(to(t), 2.0, Color32::WHITE); t += st; }
            }
            path = ts.into_iter().map(|t| (t, to(t))).collect();
            for (_, p) in &path { pt.rect(Rect::from_center_size(*p, vec2(9.0, 9.0)), 1.0, ACC, Stroke::new(1.5, INK), StrokeKind::Middle); }
        }
        if rs.hover_pos().is_some_and(|p| path.iter().any(|k| (k.1 - p).length() < 8.0)) { ui.ctx().set_cursor_icon(CursorIcon::Grab); }
        if let Some(id) = sel && let Some(b) = self.gpu.boxes.get(&id) {
            let q = corners(b);
            let (_, _, r) = geo(b);
            for i in 0..4 { pt.line_segment([q[i], q[(i + 1) % 4]], Stroke::new(1.5, ACC)); }
            for p in q { pt.circle(p, 5.0, Color32::WHITE, Stroke::new(1.5, ACC)); }
            let mid = q[2] + (q[3] - q[2]) / 2.0;
            knob = mid + vec2(-r.sin(), r.cos()) * 22.0;
            if knob.y > pt.clip_rect().bottom() - 10.0 { knob = mid - vec2(-r.sin(), r.cos()) * 20.0; }
            pt.circle(knob, 9.0, RAISED, Stroke::new(1.0, TEXT));
            pt.text(knob, Align2::CENTER_CENTER, ic::ROTATE_CW, icf(11.0), TEXT);
        }
        if rs.drag_started() && let Some(p) = ui.input(|i| i.pointer.press_origin()) {
            let mut g = None;
            let onk = path.iter().find(|k| (k.1 - p).length() < 8.0).map(|k| k.0);
            if onk.is_some() { g = sel.map(|i| (i, 3)); }
            if g.is_none() && let Some(id) = sel && let Some(b) = self.gpu.boxes.get(&id) {
                if (p - knob).length() < 12.0 { g = Some((id, 2)); } else if corners(b).iter().any(|c| (*c - p).length() < 11.0) { g = Some((id, 1)); } else if hit(b, p) { g = Some((id, 0)); }
            }
            if g.is_none() { g = vis.iter().rev().find(|i| self.gpu.boxes.get(i).is_some_and(|b| hit(b, p))).map(|i| (*i, 0)); if let Some((i, _)) = g { self.ed.sel = vec![i]; self.trans_sel = None; } }
            if let Some((id, mode)) = g && let Some(c) = self.ed.p.clip(id) {
                let t = onk.filter(|_| mode == 3).unwrap_or(hd - c.start);
                let gr = Grab { id, mode, at: p, x: c.v("x", t), y: c.v("y", t), scale: c.v("scale", t), rot: c.v("rot", t), n: self.ed.depth(), kt: t };
                ui.data_mut(|d| d.insert_temp(gid, gr));
            }
        }
        if let Some(g) = ui.data(|d| d.get_temp::<Grab>(gid)) {
            if rs.dragged() && let Some(p) = rs.interact_pointer_pos() && let Some(ctr) = self.gpu.boxes.get(&g.id).map(|b| geo(b).0) {
                let free = ui.input(|i| i.modifiers.command);
                let set: Vec<(&str, f32)> = match g.mode {
                    0 | 3 => {
                        let d = p - g.at;
                        let (mut x, mut y) = (g.x + 2.0 * d.x / img.width(), g.y - 2.0 * d.y / img.height());
                        if !free { if x.abs() < 0.015 { x = 0.0; pt.vline(img.center().x, img.y_range(), Stroke::new(1.0, ACC)); } if y.abs() < 0.015 { y = 0.0; pt.hline(img.x_range(), img.center().y, Stroke::new(1.0, ACC)); } }
                        vec![("x", x.clamp(-2.0, 2.0)), ("y", y.clamp(-2.0, 2.0))]
                    }
                    1 => { let k = (p - ctr).length() / (g.at - ctr).length().max(4.0); vec![("scale", (g.scale * k).clamp(0.01, 8.0))] }
                    _ => { let a = |q: Pos2| (q - ctr).angle(); let mut r = g.rot + (a(p) - a(g.at)).to_degrees(); r = (r + 540.0).rem_euclid(360.0) - 180.0; if !free { let n = (r / 45.0).round() * 45.0; if (r - n).abs() < 3.0 { r = n; } } pt.text(ctr, Align2::CENTER_CENTER, format!("{r:.0}°"), f(14.0), Color32::WHITE); vec![("rot", r)] }
                };
                self.ed.begin("poignée");
                if let Some(c) = self.ed.p.clip_mut(g.id) { let t = if g.mode == 3 { g.kt } else { hd - c.start }; for (k, v) in set { c.set(k, v, t); } }
            }
            if rs.drag_stopped() { self.ed.squash(g.n); ui.data_mut(|d| d.remove::<Grab>(gid)); }
        }
        if rs.clicked() && let Some(p) = rs.interact_pointer_pos() {
            let i = vis.iter().rev().find(|i| self.gpu.boxes.get(i).is_some_and(|b| hit(b, p))).copied();
            self.ed.sel = i.into_iter().collect(); self.trans_sel = None;
        }
        if rs.double_clicked() && self.ed.sel.first().and_then(|i| self.ed.p.clip(*i)).is_some_and(|c| c.kind == Kind::Text) { self.insp = Insp::Text; ui.ctx().memory_mut(|m| m.request_focus(Id::new("texte"))); }
        rs.context_menu(|ui| self.clip_menu(ui));
    }
    pub fn track_at(&mut self, src: u32, target: u32, q: Pos2) {
        let hd = self.ed.head;
        let (Some(b), Some(s)) = (self.gpu.boxes.get(&src).copied(), self.ed.p.clip(src).cloned()) else { self.say("Cette vidéo n'est pas à l'écran"); return };
        let Some(m) = self.ed.p.media(s.media).cloned() else { return };
        let ar = self.ed.p.w as f32 / self.ed.p.h as f32;
        let d = vec2((q.x - b.cx) * ar, q.y - b.cy);
        let (sn, cs) = b.rot.sin_cos();
        let (u, v) = ((d.x * cs + d.y * sn) / (b.hw * ar), (-d.x * sn + d.y * cs) / b.hh);
        if u.abs() > 1.0 || v.abs() > 1.0 { self.say("Clique à l'intérieur de la vidéo"); return; }
        self.track_base = (b.hw * 2.0, b.hh * 2.0);
        let end = self.ed.p.clip(target).map_or(s.end(), |c| c.end()).min(s.end());
        self.jobs.push(crate::ops::track(&s, &m, target, u / 2.0 + 0.5, v / 2.0 + 0.5, hd, end));
    }
    fn transport(&mut self, ui: &mut Ui, bar: Rect) {
        let (hd, du, fps) = (self.ed.head, self.ed.p.dur(), self.ed.p.fps);
        let mut left = bar.left();
        ui.scope_builder(UiBuilder::new().max_rect(bar.shrink2(vec2(10.0, 4.0))), |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new(tc(hd, fps)).color(ACC).monospace().size(12.0));
                if bar.width() > 500.0 { ui.label(RichText::new(format!("/ {}", tc(du, fps))).color(DIM).monospace().size(12.0)); }
                left = ui.cursor().left();
                if ui.cursor().left() + 50.0 > bar.center().x - 78.0 { return; }
                let l = self.player.levels();
                let (r, _) = ui.allocate_exact_size(vec2(44.0, 12.0), Sense::hover());
                for i in 0..2 { let y = r.top() + 1.0 + i as f32 * 6.0; let b = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 4.0)); ui.painter().rect_filled(b, 2.0, FIELD); let k = l[i].clamp(0.0, 1.0).sqrt(); if k > 0.01 { ui.painter().rect_filled(Rect::from_min_size(b.min, vec2(b.width() * k, 4.0)), 2.0, if k > 0.97 { RED } else { ACC }); } }
            });
        });
        let c = pos2(bar.center().x.max(left + 78.0), bar.center().y);
        for (dx, g, a, tip) in [(-62.0, ic::SKIP_BACK, "cut_prev", "Coupe précédente (↑)"), (-32.0, ic::STEP_BACK, "frame-", "Image précédente (←)"), (0.0, if self.player.playing() { ic::PAUSE } else { ic::PLAY }, "play", "Lire / pause (Espace)"), (32.0, ic::STEP_FORWARD, "frame+", "Image suivante (→)"), (62.0, ic::SKIP_FORWARD, "cut_next", "Coupe suivante (↓)")] {
            let r = Rect::from_center_size(c + vec2(dx, 0.0), vec2(28.0, 28.0));
            ui.scope_builder(UiBuilder::new().max_rect(r), |ui| if ibs(ui, g, tip, false, if dx == 0.0 { 20.0 } else { 14.0 }, r.size()).clicked() { self.act(a); });
        }
        ui.scope_builder(UiBuilder::new().max_rect(bar.shrink2(vec2(8.0, 4.0))).layout(Layout::right_to_left(Align::Center)), |ui| {
            if ib(ui, if self.full { ic::MINIMIZE } else { ic::MAXIMIZE }, "Plein écran (Ctrl+Maj+F)", false).clicked() { self.act("full"); }
            let cur = RATIOS.iter().find(|r| r.1 * self.ed.p.h == r.2 * self.ed.p.w).map_or("Perso", |r| r.0);
            ui.menu_button(cur, |ui| {
                ui.set_min_width(230.0);
                for (n, w, h, d) in RATIOS { if ui.add(Button::new(*n).shortcut_text(*d).fill(Color32::TRANSPARENT).min_size(vec2(220.0, 24.0))).clicked() { self.ed.begin(""); self.ed.p.w = *w; self.ed.p.h = *h; ui.close(); } }
                ui.separator();
                if ui.button("Autre taille, images par seconde…").clicked() { self.dlg = Dlg::Project; ui.close(); }
            }).response.on_hover_text("Format de la vidéo");
            ui.menu_button(RichText::new(ic::SETTINGS).font(icf(14.0)), |ui| {
                ui.set_min_width(200.0);
                ui.label(dim("Qualité de l'aperçu"));
                for (q, n) in [(270, "Rapide"), (540, "Normale"), (1080, "Haute")] { if ui.radio(self.prefs.quality == q, n).clicked() { self.prefs.quality = q; } }
                ui.separator();
                ui.checkbox(&mut self.prefs.proxies, "Fichiers légers pour l'aperçu");
                ui.checkbox(&mut self.looping, "Lire en boucle");
                ui.checkbox(&mut self.grid, "Grille des tiers");
                ui.checkbox(&mut self.guides, "Zones de sécurité et axes");
                ui.separator();
                if ui.button("Enregistrer cette image").clicked() { self.act("still"); ui.close(); }
            });
            if self.vzoom != 1.0 && ui.button(format!("{:.0} %", self.vzoom * 100.0)).on_hover_text("Revenir à 100 %").clicked() { self.vzoom = 1.0; }
        });
    }
}
