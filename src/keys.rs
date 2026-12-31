//! Images clés : sélection, déplacement, copie, courbes de vitesse et éditeur graphique.
use crate::app::*;
use crate::model::*;
use crate::model::Key;
use crate::style::*;
use eframe::egui::*;
use std::collections::BTreeMap;

type Kid = (u32, String, f64);
/// État des clés au début d'un glissement : tout est recalculé depuis lui, rien ne s'efface en passant.
#[derive(Clone, Debug)]
pub struct Orig { k: Vec<(u32, BTreeMap<String, Vec<Key>>)>, sel: Vec<Kid> }
#[derive(Clone)]
enum Gd { Keys { o: Orig, t0: f64, v0: f32, n: usize }, Hand { id: u32, a: f64, out: bool, n: usize }, Box { from: Pos2 } }
#[derive(Default)]
pub struct St { pub sel: Vec<Kid>, pub open: bool, clip: Vec<(String, Key)>, pub cur: String, gd: Option<Gd>, range: (f32, f32) }

/// Mouvements tout faits : (id, nom, « réglage début fin » en écart à la valeur du moment).
pub const MOVES: &[(&str, &str, &[(&str, f32, f32)])] = &[
    ("zoom_in", "Zoom avant lent", &[("scale", 1.0, 1.18)]), ("zoom_out", "Zoom arrière lent", &[("scale", 1.18, 1.0)]),
    ("pan_left", "Glisser vers la gauche", &[("scale", 1.18, 1.18), ("x", 0.15, -0.15)]), ("pan_right", "Glisser vers la droite", &[("scale", 1.18, 1.18), ("x", -0.15, 0.15)]),
    ("pan_up", "Glisser vers le haut", &[("scale", 1.18, 1.18), ("y", -0.15, 0.15)]), ("pan_down", "Glisser vers le bas", &[("scale", 1.18, 1.18), ("y", 0.15, -0.15)]),
    ("drift", "Dérive en diagonale", &[("scale", 1.12, 1.25), ("x", -0.08, 0.08), ("y", -0.06, 0.06)]), ("tilt", "Zoom avec bascule", &[("scale", 1.05, 1.25), ("rot", -2.0, 2.0)]),
];
pub fn movement(c: &mut Clip, id: &str) -> bool {
    let Some(m) = MOVES.iter().find(|m| m.0 == id) else { return false };
    let ease = Ease::Bez([0.42, 0.0, 0.58, 1.0]);
    for (k, a, b) in m.2 {
        let v = c.v(k, 0.0); let q = param(k).unwrap();
        c.k.remove(*k);
        for (t, d) in [(0.0, *a), (c.dur, *b)] { let x = if *k == "scale" { v * d } else { v + d }; c.set_key(k, t, x.clamp(q.min, q.max), Some(ease)); }
    }
    true
}
fn near(a: f64, b: f64) -> bool { (a - b).abs() < 0.011 }
pub fn diamond(p: Pos2, r: f32, fill: Color32, st: Stroke) -> Shape { Shape::convex_polygon(vec![p - vec2(0.0, r), p + vec2(r, 0.0), p + vec2(0.0, r), p - vec2(r, 0.0)], fill, st) }

impl App {
    fn times(c: &Clip) -> Vec<f64> { let mut v: Vec<f64> = c.k.values().flatten().map(|k| k.t).filter(|t| *t > -0.01 && *t < c.dur + 0.01).collect(); v.sort_by(f64::total_cmp); v.dedup_by(|a, b| near(*a, *b)); v }
    /// Oublie les clés sélectionnées qui n'existent plus (annulation, coupe…).
    pub fn keys_check(&mut self) { let p = &self.ed.p; let es = &self.ed.sel; self.ks.sel.retain(|s| es.contains(&s.0) && p.clip(s.0).and_then(|c| c.k.get(&s.1)).is_some_and(|k| k.iter().any(|k| near(k.t, s.2)))); }
    /// Sélectionne toutes les clés du clip à cet instant.
    pub fn keys_pick(&mut self, id: u32, t: f64, add: bool) {
        let Some(c) = self.ed.p.clip(id) else { return };
        let v: Vec<Kid> = c.k.iter().flat_map(|(n, k)| k.iter().filter(|k| near(k.t, t)).map(|k| (id, n.clone(), k.t))).collect();
        let had = v.iter().all(|x| self.ks.sel.contains(x));
        if !add { self.ks.sel.clear(); } else if had { self.ks.sel.retain(|x| !v.contains(x)); return; }
        for x in v { if !self.ks.sel.contains(&x) { self.ks.sel.push(x); } }
    }
    pub fn keys_has(&self, id: u32, t: f64) -> bool { self.ks.sel.iter().any(|s| s.0 == id && near(s.2, t)) }
    pub fn keys_orig(&self) -> Orig { let mut ids: Vec<u32> = self.ks.sel.iter().map(|s| s.0).collect(); ids.dedup(); Orig { k: ids.iter().filter_map(|i| self.ed.p.clip(*i)).map(|c| (c.id, c.k.clone())).collect(), sel: self.ks.sel.clone() } }
    /// Déplace la sélection de `dt` secondes et de `dv` depuis l'état `o`.
    pub fn keys_move(&mut self, o: &Orig, dt: f64, dv: f32) {
        let (mut a, mut b) = (f64::MIN, f64::MAX);
        for (id, _, t) in &o.sel { if let Some(c) = self.ed.p.clip(*id) { a = a.max(-t); b = b.min(c.dur - t); } }
        let dt = if a <= b { dt.clamp(a, b) } else { 0.0 };
        self.ed.begin("clés");
        self.ks.sel.clear();
        for (id, k0) in &o.k {
            let Some(c) = self.ed.p.clip_mut(*id) else { continue };
            c.k = k0.clone();
            for (name, ks) in c.k.iter_mut() {
                let mine: Vec<f64> = o.sel.iter().filter(|s| s.0 == *id && s.1 == *name).map(|s| s.2).collect();
                if mine.is_empty() { continue; }
                let q = param(name);
                let (mut mv, mut rest): (Vec<Key>, Vec<Key>) = ks.iter().partition(|k| mine.iter().any(|t| near(*t, k.t)));
                for k in &mut mv { k.t += dt; k.v = q.map_or(k.v + dv, |q| (k.v + dv).clamp(q.min, q.max)); self.ks.sel.push((*id, name.clone(), k.t)); }
                rest.retain(|r| !mv.iter().any(|m| (m.t - r.t).abs() < 0.02));
                rest.extend(mv); rest.sort_by(|a, b| a.t.total_cmp(&b.t));
                *ks = rest;
            }
        }
    }
    pub fn keys_delete(&mut self) -> bool {
        self.keys_check();
        if self.ks.sel.is_empty() { return false; }
        self.ed.begin("");
        for (id, n, t) in std::mem::take(&mut self.ks.sel) {
            let Some(c) = self.ed.p.clip_mut(id) else { continue };
            let last = c.v(&n, t);
            if let Some(k) = c.k.get_mut(&n) { k.retain(|k| !near(k.t, t)); if k.is_empty() { c.k.remove(&n); c.set(&n, last, 0.0); } }
        }
        true
    }
    pub fn keys_copy(&mut self) -> bool {
        self.keys_check();
        if self.ks.sel.is_empty() { self.ks.clip.clear(); return false; }
        let t0 = self.ks.sel.iter().map(|s| s.2).fold(f64::MAX, f64::min);
        self.ks.clip = self.ks.sel.iter().filter_map(|(id, n, t)| { let k = self.ed.p.clip(*id)?.k.get(n)?.iter().find(|k| near(k.t, *t))?; Some((n.clone(), Key { t: k.t - t0, ..*k })) }).collect();
        let n = self.ks.clip.len(); self.say(format!("{n} image{} clé{} copiée{}", if n > 1 { "s" } else { "" }, if n > 1 { "s" } else { "" }, if n > 1 { "s" } else { "" }));
        true
    }
    pub fn keys_paste(&mut self) -> bool {
        if self.ks.clip.is_empty() { return false; }
        let (v, h) = (self.ks.clip.clone(), self.ed.head);
        let mut s = vec![];
        self.ed.edit("", |c| { let t = h - c.start; for (n, k) in &v { let at = t + k.t; if at < -0.001 || at > c.dur + 0.001 { continue; } if let Some((f, _)) = n.strip_prefix("fx:").and_then(|r| r.rsplit_once(':')) && !c.fx.iter().any(|x| x.id == f) { continue; } c.set_key(n, at, k.v, Some(k.e)); let tt = c.k[n].iter().find(|k| (k.t - at).abs() < 0.02).map_or(at, |k| k.t); s.push((c.id, n.clone(), tt)); } });
        if s.is_empty() { self.say("Place la tête de lecture sur le clip qui reçoit les clés"); } else { self.ks.sel = s; }
        true
    }
    /// Courbe des clés choisies, sinon du segment sous la tête de lecture.
    pub fn keys_ease(&mut self, e: Ease) {
        self.keys_check();
        let (s, h, cur) = (self.ks.sel.clone(), self.ed.head, self.ks.cur.clone());
        self.ed.edit("", |c| {
            let t = h - c.start;
            for (n, ks) in c.k.iter_mut() {
                if s.is_empty() { if (cur.is_empty() || *n == cur) && let Some(k) = ks.iter_mut().rfind(|k| k.t <= t + 0.02) { k.e = e; } }
                else { for k in ks.iter_mut() { if s.iter().any(|s| s.0 == c.id && s.1 == *n && near(s.2, k.t)) { k.e = e; } } }
            }
        });
    }
    pub fn keys_go(&mut self, next: bool) {
        let h = self.ed.head;
        let v: Vec<f64> = self.ed.target().iter().filter_map(|i| self.ed.p.clip(*i)).flat_map(|c| Self::times(c).into_iter().map(|t| c.start + t)).collect();
        let g = if next { v.into_iter().filter(|t| *t > h + 0.005).reduce(f64::min) } else { v.into_iter().filter(|t| *t < h - 0.005).reduce(f64::max) };
        if let Some(t) = g { self.seek(t); }
    }
    pub fn keys_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(210.0);
        ui.label(dim("Courbe jusqu'à la clé suivante"));
        if let Some(e) = self.eases(ui, None, 6) { self.keys_ease(e); ui.close(); }
        ui.separator();
        for (a, t, k) in [("copy", "Copier les clés", "Ctrl+C"), ("delete", "Supprimer les clés", "Suppr"), ("graph", "Ouvrir les courbes", "G")] { if ui.add(Button::new(t).shortcut_text(k).fill(Color32::TRANSPARENT).min_size(vec2(200.0, 24.0))).clicked() { if a != "graph" || !self.ks.open { self.act(a); } ui.close(); } }
    }
    /// Vignettes de toutes les courbes. Rend celle qu'on clique.
    fn eases(&mut self, ui: &mut Ui, on: Option<Ease>, per: usize) -> Option<Ease> {
        let mut r = None;
        let all: Vec<_> = Ease::every().collect();
        for row in all.chunks(per) { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 3.0; for (e, l) in row { if ease_btn(ui, *e, l, on == Some(*e)) { r = Some(*e); } } }); }
        r
    }

    /// Éditeur graphique, aligné sur le temps de la timeline. `x0` : bord gauche du temps.
    pub fn graph(&mut self, ui: &mut Ui, full: Rect, x0: f32) {
        self.keys_check();
        ui.painter().rect_filled(full, 0.0, PANEL);
        ui.painter().hline(full.x_range(), full.top(), Stroke::new(1.0, LINE));
        let Some(c) = self.ed.sel.first().and_then(|i| self.ed.p.clip(*i)).cloned() else {
            ui.painter().text(full.center(), Align2::CENTER_CENTER, "Sélectionne un clip pour voir ses courbes", f(12.5), DIM);
            self.graph_close(ui, full); return;
        };
        let names: Vec<String> = c.k.iter().filter(|k| !k.1.is_empty()).map(|k| k.0.clone()).collect();
        if !names.contains(&self.ks.cur) { self.ks.cur = names.first().cloned().unwrap_or_default(); }
        // ---- barre : courbes prêtes, mouvements ----
        let bar = Rect::from_min_size(full.min + vec2(8.0, 4.0), vec2(full.width() - 44.0, 26.0));
        let cur = self.ks.cur.clone();
        let t = self.ed.head - c.start;
        let on = self.ks.sel.iter().find(|s| s.1 == cur).and_then(|s| c.k.get(&cur)?.iter().find(|k| near(k.t, s.2))).or_else(|| c.k.get(&cur)?.iter().rfind(|k| k.t <= t + 0.02)).map(|k| k.e);
        ui.scope_builder(UiBuilder::new().max_rect(bar), |ui| { ui.set_clip_rect(bar.expand(3.0)); ScrollArea::horizontal().scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if ib(ui, ic::CHEVRON_LEFT, "Image clé précédente (,)", false).clicked() { self.keys_go(false); }
            if ib(ui, ic::CHEVRON_RIGHT, "Image clé suivante (.)", false).clicked() { self.keys_go(true); }
            ui.menu_button("Mouvements", |ui| { ui.set_min_width(190.0); for m in MOVES { if ui.add(Button::new(m.1).fill(Color32::TRANSPARENT).min_size(vec2(180.0, 24.0))).clicked() { self.ed.edit("", |c| { movement(c, m.0); }); ui.close(); } }
                ui.separator();
                for (a, l) in [("path_smooth", "Trajectoire arrondie"), ("path_line", "Trajectoire droite"), ("keys_off", "Retirer toutes les images clés")] { if ui.add(Button::new(l).fill(Color32::TRANSPARENT).min_size(vec2(180.0, 24.0))).clicked() { self.act(a); ui.close(); } } });
            ui.add_space(6.0);
            ui.add_enabled_ui(!cur.is_empty(), |ui| if let Some(e) = self.eases(ui, on, 99) { self.keys_ease(e); });
        })) });
        self.graph_close(ui, full);
        // ---- liste des réglages animés ----
        let list = Rect::from_min_max(full.min + vec2(4.0, 34.0), pos2(x0 - 2.0, full.bottom() - 4.0));
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| { ui.set_clip_rect(list); ScrollArea::vertical().id_salt("gl").show(ui, |ui| { ui.spacing_mut().item_spacing.y = 1.0; for n in &names {
            let (r, p) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::click());
            let s = *n == cur; let l = c.key_label(n);
            if s || p.hovered() { ui.painter().rect_filled(r, 3.0, if s { FIELD } else { RAISED }); }
            ui.painter().galley(r.left_center() + vec2(6.0, -7.5), elide(ui, &l, 11.5, r.width() - 10.0, if s { TEXT } else { DIM }), TEXT);
            p.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, s, &l));
            if p.on_hover_text(&l).clicked() { self.ks.cur = n.clone(); self.ks.sel = c.k[n].iter().map(|k| (c.id, n.clone(), k.t)).collect(); }
        } }); });
        // ---- tracé ----
        let r = Rect::from_min_max(pos2(x0, full.top() + 34.0), full.max - vec2(0.0, 4.0));
        let pt = ui.painter_at(r);
        pt.rect_filled(r, 0.0, GAP);
        let (z, sx) = (self.zoom, self.scroll.x);
        let tx = move |t: f64| x0 + ((t + c.start) * z) as f32 - sx;
        let ti = move |x: f32| (x - x0 + sx) as f64 / z - c.start;
        pt.rect_filled(Rect::from_x_y_ranges(tx(0.0)..=tx(c.dur), r.y_range()), 0.0, Color32::from_rgb(29, 31, 29));
        let rs = ui.interact(r, Id::new("graph"), Sense::click_and_drag());
        let Some(ks) = c.k.get(&cur).cloned() else {
            pt.text(r.center(), Align2::CENTER_CENTER, "Clique le losange d'un réglage, à droite, pour poser une image clé — ou choisis un mouvement", f(12.0), DIM);
            if rs.clicked() && let Some(p) = rs.interact_pointer_pos() { self.seek((ti(p.x) + c.start).max(0.0)); }
            return;
        };
        let q = param(&cur);
        let (a, b) = (ti(r.left()).max(0.0), ti(r.right()).min(c.dur));
        let n = (((b - a) * z) as usize / 2).clamp(2, 900);
        let mut line: Vec<(f64, f32)> = (0..=n).map(|i| { let t = a + (b - a) * i as f64 / n as f64; (t, c.v(&cur, t)) }).collect();
        line.extend(ks.iter().flat_map(|k| [(k.t - 1e-4, c.v(&cur, k.t - 1e-4)), (k.t, k.v)]).filter(|x| x.0 >= a && x.0 <= b));
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
        if self.ks.gd.is_none() {
            let all = (0..=200).map(|i| c.v(&cur, c.dur * i as f64 / 200.0)).chain(ks.iter().map(|k| k.v));
            let (mut lo, mut hi) = all.fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
            let m = q.map_or(1.0, |q| q.max - q.min) * 0.03;
            if hi - lo < m { lo -= m; hi += m; }
            let pad = (hi - lo) * 0.18; self.ks.range = (lo - pad, hi + pad);
        }
        let (lo, hi) = self.ks.range;
        let vy = move |v: f32| r.bottom() - (v - lo) / (hi - lo) * r.height();
        let yv = move |y: f32| lo + (r.bottom() - y) / r.height() * (hi - lo);
        // graduations rondes
        let (kf, suf, _) = crate::inspector::unit(cur.rsplit_once(':').map_or(cur.as_str(), |x| x.1));
        let raw = (hi - lo) * kf / 4.0; let pw = 10f32.powf(raw.log10().floor()); let st = [1.0, 2.0, 5.0, 10.0].map(|m| m * pw).into_iter().find(|s| *s >= raw).unwrap_or(raw);
        let mut g = (lo * kf / st).ceil() * st;
        while g < hi * kf { let y = vy(g / kf); pt.hline(r.x_range(), y, Stroke::new(1.0, LINE)); if y > r.top() + 8.0 && y < r.bottom() - 4.0 { pt.text(pos2(r.left() + 5.0, y - 1.0), Align2::LEFT_BOTTOM, format!("{}{suf}", (g * 100.0).round() / 100.0 + 0.0), f(10.0), DIM); } g += st; }
        pt.line(line.iter().map(|x| pos2(tx(x.0), vy(x.1))).collect(), Stroke::new(2.0, ACC));
        pt.vline(tx(t), r.y_range(), Stroke::new(1.0, TEXT));
        // poignées des clés choisies
        let picked = |t: f64| self.ks.sel.iter().any(|s| s.0 == c.id && s.1 == cur && near(s.2, t));
        let mut hands: Vec<(f64, bool, Pos2)> = vec![];
        for w in ks.windows(2) {
            if matches!(w[0].e, Ease::Hold | Ease::Bounce | Ease::Elastic | Ease::Smooth) { continue; }
            let (h, dv, e) = (w[1].t - w[0].t, w[1].v - w[0].v, w[0].e.handles());
            for (s, k, x, y) in [(true, w[0], e[0], e[1]), (false, w[1], e[2], e[3])] { if picked(k.t) { let p = pos2(tx(w[0].t + h * x as f64), vy(w[0].v + dv * y)); pt.line_segment([pos2(tx(k.t), vy(k.v)), p], Stroke::new(1.0, DIM)); pt.circle(p, 4.0, PANEL, Stroke::new(1.5, TEXT)); hands.push((w[0].t, s, p)); } }
        }
        let mp = ui.input(|i| i.pointer.latest_pos());
        for k in &ks { let p = pos2(tx(k.t), vy(k.v)); let on = picked(k.t); let hv = mp.is_some_and(|m| (m - p).length() < 9.0); pt.add(diamond(p, if hv { 7.0 } else { 6.0 }, if on { ACC } else { TEXT }, Stroke::new(1.5, INK))); }
        // ---- gestes ----
        let hit = |p: Pos2| ks.iter().find(|k| (pos2(tx(k.t), vy(k.v)) - p).length() < 9.0).copied();
        let md = ui.input(|i| i.modifiers);
        let add = md.shift || md.command;
        let hk = mp.filter(|m| r.contains(*m)).and_then(|m| hit(m));
        if hk.is_some() || mp.is_some_and(|m| hands.iter().any(|h| (h.2 - m).length() < 8.0)) { ui.ctx().set_cursor_icon(CursorIcon::Grab); }
        if rs.drag_started() && let Some(p) = ui.input(|i| i.pointer.press_origin()) {
            let n = self.ed.depth();
            self.ks.gd = Some(if let Some(h) = hands.iter().find(|h| (h.2 - p).length() < 8.0) { Gd::Hand { id: c.id, a: h.0, out: h.1, n } }
            else if let Some(k) = hit(p) { let kid = (c.id, cur.clone(), k.t); if !self.ks.sel.contains(&kid) { if !add { self.ks.sel.clear(); } self.ks.sel.push(kid); } Gd::Keys { o: self.keys_orig(), t0: k.t, v0: k.v, n } }
            else { Gd::Box { from: p } });
        }
        if let (Some(g), Some(p)) = (self.ks.gd.clone(), mp) {
            let done = ui.input(|i| !i.pointer.any_down());
            match g {
                Gd::Keys { o, t0, v0, n } => {
                    let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(p); let d = p - from;
                    let (mut dt, mut dv) = (d.x as f64 / z, -d.y / r.height() * (hi - lo));
                    if md.shift { if d.x.abs() > d.y.abs() { dv = 0.0; } else { dt = 0.0; } }
                    if !md.command { let s = self.snap(c.start + t0 + dt, &[]); dt = s - c.start - t0; }
                    if !done { self.keys_move(&o, dt, dv); }
                    let now = (v0 + dv).clamp(q.map_or(f32::MIN, |q| q.min), q.map_or(f32::MAX, |q| q.max));
                    pt.text(p - vec2(0.0, 14.0), Align2::CENTER_BOTTOM, format!("{:.2} s · {:.1}{suf}", (t0 + dt).clamp(0.0, c.dur), now * kf), f(11.5), TEXT);
                    if done { self.ed.squash(n); }
                }
                Gd::Hand { id, a, out, n } => {
                    if let Some(i) = ks.iter().position(|k| near(k.t, a)).filter(|i| i + 1 < ks.len()) && !done {
                        let (k, m) = (ks[i], ks[i + 1]); let mut e = k.e.handles();
                        let x = ((ti(p.x) - k.t) / (m.t - k.t)).clamp(0.0, 1.0) as f32; let dv = m.v - k.v;
                        let y = if dv.abs() > 1e-5 { ((yv(p.y) - k.v) / dv).clamp(-3.0, 4.0) } else { e[if out { 1 } else { 3 }] };
                        if out { e[0] = x; e[1] = y; } else { e[2] = x; e[3] = y; }
                        self.ed.begin("poignées");
                        if let Some(k) = self.ed.p.clip_mut(id).and_then(|c| c.k.get_mut(&cur)).and_then(|k| k.get_mut(i)) { k.e = Ease::Bez(e); }
                        pt.text(p - vec2(0.0, 14.0), Align2::CENTER_BOTTOM, format!("{:.2} ; {:.2}", x, y), f(11.0), TEXT);
                    }
                    if done { self.ed.squash(n); }
                }
                Gd::Box { from } => { let b = Rect::from_two_pos(from, p); pt.rect(b, 0.0, ACC.gamma_multiply(0.12), Stroke::new(1.0, ACC), StrokeKind::Inside); let v = ks.iter().filter(|k| b.contains(pos2(tx(k.t), vy(k.v)))).map(|k| (c.id, cur.clone(), k.t)); if !add { self.ks.sel.clear(); } for x in v { if !self.ks.sel.contains(&x) { self.ks.sel.push(x); } } }
            }
            if done { self.ks.gd = None; }
        }
        if rs.double_clicked() && let Some(p) = rs.interact_pointer_pos() && hit(p).is_none() {
            let (t, v) = (ti(p.x).clamp(0.0, c.dur), yv(p.y)); let v = q.map_or(v, |q| v.clamp(q.min, q.max));
            self.ed.begin(""); if let Some(k) = self.ed.p.clip_mut(c.id) { k.set_key(&cur, t, v, None); } self.ks.sel = vec![(c.id, cur.clone(), t)];
        } else if rs.clicked() && let Some(p) = rs.interact_pointer_pos() {
            if let Some(k) = hit(p) { let kid = (c.id, cur.clone(), k.t); if add { if let Some(i) = self.ks.sel.iter().position(|x| *x == kid) { self.ks.sel.remove(i); } else { self.ks.sel.push(kid); } } else { self.ks.sel = vec![kid]; self.seek(c.start + k.t); } }
            else { self.ks.sel.clear(); self.seek((ti(p.x) + c.start).max(0.0)); }
        }
        if rs.secondary_clicked() && let Some(p) = rs.interact_pointer_pos() && let Some(k) = hit(p) { let kid = (c.id, cur.clone(), k.t); if !self.ks.sel.contains(&kid) { self.ks.sel = vec![kid]; } }
        rs.context_menu(|ui| self.keys_menu(ui));
    }
    fn graph_close(&mut self, ui: &mut Ui, full: Rect) { let r = Rect::from_min_size(pos2(full.right() - 34.0, full.top() + 4.0), vec2(28.0, 26.0)); ui.scope_builder(UiBuilder::new().max_rect(r), |ui| if ib(ui, ic::X, "Fermer les courbes (G)", false).clicked() { self.ks.open = false; }); }
}
/// Vignette d'une courbe de vitesse.
fn ease_btn(ui: &mut Ui, e: Ease, l: &str, on: bool) -> bool {
    let (r, p) = ui.allocate_exact_size(vec2(28.0, 24.0), Sense::click());
    ui.painter().rect_filled(r, 3.0, if on { ACC } else if p.hovered() { HOVER } else { FIELD });
    let q = r.shrink2(vec2(6.0, 6.5));
    let v: Vec<Pos2> = (0..=20).map(|i| { let x = i as f32 / 20.0; let y = if e == Ease::Smooth { x * x * (3.0 - 2.0 * x) } else { e.f(x) }; pos2(q.left() + x * q.width(), (q.bottom() - y * q.height()).clamp(r.top() + 1.0, r.bottom() - 1.0)) }).collect();
    ui.painter().line(v, Stroke::new(1.5, if on { INK } else { TEXT }));
    p.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, l));
    p.on_hover_text(l).clicked()
}
