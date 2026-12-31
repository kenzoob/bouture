//! Timeline : barre d'outils, règle, pistes, clips, glisser-déposer.
use crate::app::*;
use crate::edit;
use crate::effects;
use crate::model::*;
use crate::style::*;
use eframe::egui::*;

#[derive(Clone, Debug)]
enum Dr { Move { ids: Vec<u32>, id: u32, off: f64 }, Trim { id: u32, left: bool, x0: f64, dur0: f64, n: usize }, Fade { id: u32, out: bool, n: usize }, TransDur { id: u32, n: usize }, Box { from: Pos2 }, Key { o: crate::keys::Orig, id: u32, t0: f64, n: usize }, Seek, Pan }
pub struct St { pub zoom_req: f64, fit: bool, drag: Option<Dr>, area: Rect, z: f64, sx: f32 }
impl Default for St { fn default() -> Self { St { zoom_req: 1.0, fit: false, drag: None, area: Rect::NOTHING, z: 60.0, sx: 0.0 } } }
impl St {
    pub fn fit_once(&mut self) { self.fit = true; }
    fn t(&self, x: f32) -> f64 { ((x - self.area.left() + self.sx) as f64 / self.z).max(0.0) }
    pub fn drop_time(&self, ctx: &Context) -> Option<f64> { ctx.pointer_latest_pos().filter(|p| self.area.contains(*p)).map(|p| self.t(p.x)) }
}
const HEAD: f32 = 104.0;
const RULER: f32 = 24.0;
pub const MCOL: [Color32; 6] = [Color32::from_rgb(201, 242, 107), Color32::from_rgb(240, 84, 84), Color32::from_rgb(245, 166, 35), Color32::from_rgb(120, 200, 90), Color32::from_rgb(160, 120, 240), Color32::from_rgb(240, 110, 180)];
fn height(k: TrackKind) -> f32 { match k { TrackKind::Main => 62.0, TrackKind::Overlay => 50.0, TrackKind::Audio => 44.0, _ => 26.0 } }
fn color(k: Kind) -> Color32 { match k { Kind::Video | Kind::Image => Color32::from_rgb(48, 80, 46), Kind::Compound => Color32::from_rgb(70, 70, 130), Kind::Audio => Color32::from_rgb(32, 68, 112), Kind::Text => Color32::from_rgb(160, 84, 50), Kind::Fx => Color32::from_rgb(112, 70, 158), Kind::Filter => Color32::from_rgb(70, 86, 160), Kind::Adjust => Color32::from_rgb(52, 112, 88) } }

impl App {
    pub fn timeline(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let full = ui.max_rect();
        let tb = Rect::from_min_size(full.min, vec2(full.width(), 36.0));
        ui.scope_builder(UiBuilder::new().max_rect(tb.shrink2(vec2(8.0, 3.0))), |ui| self.toolbar(ui));
        ui.painter().hline(full.x_range(), tb.bottom(), Stroke::new(1.0, LINE));
        let mut body = Rect::from_min_max(pos2(full.left(), tb.bottom()), full.max);
        let mut gr = None;
        if self.ks.open { let h = (body.height() - 104.0).clamp(120.0, 340.0); gr = Some(body.with_min_y(body.bottom() - h)); body.max.y -= h; }
        let area = Rect::from_min_max(pos2(body.left() + HEAD, body.top() + RULER), body.max);
        let ruler = Rect::from_min_max(pos2(area.left(), body.top()), pos2(area.right(), area.top()));
        let dur = self.ed.p.dur();
        // zoom
        let mouse = ui.input(|i| i.pointer.latest_pos()).filter(|p| body.contains(*p) || gr.is_some_and(|g| g.contains(*p)));
        let (sc, m) = ui.input(|i| (i.smooth_scroll_delta(), i.modifiers));
        let mut k = std::mem::replace(&mut self.tl.zoom_req, 1.0);
        let mut pivot = area.left() + (self.ed.head * self.zoom) as f32 - self.scroll.x;
        if !area.x_range().contains(pivot) { pivot = area.center().x; }
        if let Some(p) = mouse {
            let zd = ui.input(|i| i.zoom_delta());
            if zd != 1.0 { k *= zd as f64; pivot = p.x.max(area.left()); }
            else if m.alt || m.shift { self.scroll.x -= sc.y + sc.x; } else { self.scroll.y -= sc.y; self.scroll.x -= sc.x; }
        }
        if (self.fit || std::mem::take(&mut self.tl.fit)) && dur > 0.0 { self.fit = false; self.zoom = ((area.width() - 60.0) as f64 / dur).clamp(0.5, 400.0); self.scroll.x = 0.0; }
        if k != 1.0 { let t = (pivot - area.left() + self.scroll.x) as f64 / self.zoom; self.zoom = (self.zoom * k).clamp(0.5, 3000.0); self.scroll.x = (t * self.zoom) as f32 - (pivot - area.left()); }
        // suit la tête pendant la lecture
        let hx = (self.ed.head * self.zoom) as f32;
        if self.player.playing() && (hx - self.scroll.x > area.width() * 0.92 || hx < self.scroll.x) { self.scroll.x = hx - area.width() * 0.1; }
        let maxx = ((dur * self.zoom) as f32 + area.width() * 0.6 - area.width()).max(0.0);
        self.scroll.x = self.scroll.x.clamp(0.0, maxx);
        // disposition des pistes : devant en haut, sons en bas
        let n = self.ed.p.tracks.len();
        let order: Vec<usize> = (0..n).rev().filter(|i| self.ed.p.tracks[*i].kind != TrackKind::Audio).chain((0..n).filter(|i| self.ed.p.tracks[*i].kind == TrackKind::Audio)).collect();
        let total: f32 = order.iter().map(|i| height(self.ed.p.tracks[*i].kind) + 4.0).sum();
        let pad = ((area.height() - total) * 0.5).clamp(8.0, 60.0);
        self.scroll.y = self.scroll.y.clamp(0.0, (total + pad * 2.0 - area.height()).max(0.0));
        self.tl.area = area; self.tl.z = self.zoom; self.tl.sx = self.scroll.x;
        let (z, sx) = (self.zoom, self.scroll.x);
        let tx = move |t: f64| area.left() + (t * z) as f32 - sx;
        let mut y = area.top() + pad - self.scroll.y;
        let mut rows: Vec<(usize, Rect)> = vec![];
        for i in &order { let h = height(self.ed.p.tracks[*i].kind); rows.push((*i, Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), h)))); y += h + 4.0; }

        let bg = ui.interact(area, Id::new("tl_bg"), Sense::click_and_drag());
        let rr = ui.interact(ruler, Id::new("tl_ruler"), Sense::click_and_drag());
        let pt = ui.painter_at(Rect::from_min_max(pos2(area.left(), ruler.top()), body.max));
        let ct = ui.painter_at(area);
        for (i, r) in &rows { let t = &self.ed.p.tracks[*i]; ct.rect_filled(*r, 3.0, if t.kind == TrackKind::Main { Color32::from_rgb(33, 36, 33) } else { Color32::from_rgb(29, 31, 29) }); }
        self.ruler(&pt, ruler, area, &tx);

        // ---- clips ----
        let mut hot: Option<(u32, u8, Rect)> = None; // clip survolé, zone (0 corps, 1 gauche, 2 droite, 3 fondu entrée, 4 fondu sortie)
        let mp = ui.input(|i| i.pointer.latest_pos()).filter(|p| area.contains(*p) && ui.ctx().layer_id_at(*p).is_none_or(|l| l == ui.layer_id()));
        let press = ui.input(|i| i.pointer.press_origin());
        let mut trs: Vec<(u32, Rect, f64)> = vec![];
        self.khit.clear();
        for (ti, r) in &rows {
            let tr = self.ed.p.tracks[*ti].clone();
            for (ci, c) in tr.clips.iter().enumerate() {
                let q = Rect::from_min_max(pos2(tx(c.start) + 0.5, r.top()), pos2((tx(c.end()) - 0.5).max(tx(c.start) + 2.0), r.bottom()));
                if q.right() < area.left() || q.left() > area.right() { continue; }
                let sel = self.ed.sel.contains(&c.id);
                self.clip_paint(ui, &ct, c, q, area, sel, &tr);
                let audible = c.kind == Kind::Audio;
                let zone = |p: Pos2| -> Option<u8> {
                    if !q.expand2(vec2(0.0, 0.0)).contains(p) { return None; }
                    if audible && q.width() > 40.0 && (sel || q.contains(p)) { let (a, b) = (q.left() + (c.v("fadein", 0.0) as f64 * z) as f32, q.right() - (c.v("fadeout", 0.0) as f64 * z) as f32); if (p.x - a.max(q.left() + 8.0)).abs() < 6.0 && p.y < q.top() + 12.0 { return Some(3); } if (p.x - b.min(q.right() - 8.0)).abs() < 6.0 && p.y < q.top() + 12.0 { return Some(4); } }
                    let e = (q.width() * 0.25).min(7.0);
                    Some(if p.x < q.left() + e { 1 } else if p.x > q.right() - e { 2 } else { 0 })
                };
                if !tr.lock && let Some(p) = mp && let Some(k) = zone(p) { hot = Some((c.id, k, q)); }
                if let Some(nx) = tr.clips.get(ci + 1) && tr.kind != TrackKind::Audio && (nx.start - c.end()).abs() < 0.05 && c.visual() && nx.visual() {
                    let w = c.trans.as_ref().map_or(0.0, |t| (t.dur * z) as f32).max(16.0);
                    trs.push((c.id, Rect::from_center_size(pos2(tx(c.end()), r.center().y), vec2(w, if c.trans.is_some() { r.height() * 0.62 } else { 16.0 })), c.end()));
                }
            }
        }
        // transitions
        let mut over_tr: Option<u32> = None;
        for (id, r, _) in &trs {
            let c = self.ed.p.clip(*id).unwrap();
            let hov = mp.is_some_and(|p| r.contains(p));
            if let Some(t) = &c.trans {
                let on = self.trans_sel == Some(*id);
                ct.rect(*r, 3.0, Color32::from_white_alpha(if on { 235 } else if hov { 215 } else { 180 }), Stroke::new(if on { 2.0 } else { 0.0 }, ACC), StrokeKind::Outside);
                ct.text(r.center(), Align2::CENTER_CENTER, ic::BLEND, icf(12.0), Color32::from_rgb(20, 20, 24));
                if hov { over_tr = Some(*id); let _ = t; }
            }
        }
        let khit = std::mem::take(&mut self.khit);
        let kat = |p: Pos2| khit.iter().filter(|k| (k.2 - p).abs().max_elem() < 7.0).min_by(|a, b| (a.2.x - p.x).abs().total_cmp(&(b.2.x - p.x).abs())).copied();
        // ---- curseurs et début des gestes ----
        let lib = DragAndDrop::has_payload_of_type::<Drag>(ui.ctx());
        if let Some((_, k, _)) = hot && self.tl.drag.is_none() && !lib { ui.ctx().set_cursor_icon(if self.blade { CursorIcon::Crosshair } else { match k { 1 | 2 => CursorIcon::ResizeHorizontal, 3 | 4 => CursorIcon::PointingHand, _ => CursorIcon::Default } }); }
        if self.blade && let Some((_, _, q)) = hot && let Some(p) = mp { ct.vline(p.x, q.y_range(), Stroke::new(1.5, Color32::WHITE)); }
        self.hover_t = if self.axis { mp.map(|p| self.tl.t(p.x)) } else { None };
        if self.axis && let Some(p) = mp && self.tl.drag.is_none() { ct.vline(p.x, area.y_range(), Stroke::new(1.0, Color32::from_white_alpha(110))); }
        let (cmd, shift) = (m.command, m.shift);
        if bg.drag_started() && let Some(p) = press {
            let mid = ui.input(|i| i.pointer.middle_down());
            self.tl.drag = if mid { Some(Dr::Pan) } else if let Some((id, t, _)) = kat(p).filter(|_| !self.blade) { if !self.keys_has(id, t) { self.keys_pick(id, t, shift || cmd); } Some(Dr::Key { o: self.keys_orig(), id, t0: t, n: self.ed.depth() }) } else if let Some(id) = trs.iter().find(|t| t.1.contains(p) && self.ed.p.clip(t.0).is_some_and(|c| c.trans.is_some())).map(|t| t.0) { self.trans_sel = Some(id); self.ed.sel.clear(); Some(Dr::TransDur { id, n: self.ed.depth() }) }
            else {
                let at = rows.iter().find(|r| r.1.contains(p)).and_then(|(ti, r)| { let t = &self.ed.p.tracks[*ti]; if t.lock { return None; } t.clips.iter().find(|c| p.x >= tx(c.start) && p.x <= tx(c.end())).map(|c| (c.clone(), *r)) });
                match at {
                    Some((c, r)) if !self.blade => {
                        let (a, b) = (tx(c.start), tx(c.end()));
                        let e = ((b - a) * 0.25).min(7.0);
                        let au = c.kind == Kind::Audio && b - a > 40.0 && p.y < r.top() + 12.0;
                        let (fa, fb) = ((a + (c.v("fadein", 0.0) as f64 * z) as f32).max(a + 8.0), (b - (c.v("fadeout", 0.0) as f64 * z) as f32).min(b - 8.0));
                        let n = self.ed.depth();
                        if !self.ed.sel.contains(&c.id) { if !cmd && !shift { self.ed.sel.clear(); } self.ed.sel.push(c.id); self.trans_sel = None; self.pick_insp(c.kind); }
                        if au && (p.x - fa).abs() < 6.0 { Some(Dr::Fade { id: c.id, out: false, n }) } else if au && (p.x - fb).abs() < 6.0 { Some(Dr::Fade { id: c.id, out: true, n }) }
                        else if p.x < a + e { Some(Dr::Trim { id: c.id, left: true, x0: self.tl.t(p.x), dur0: c.dur, n }) } else if p.x > b - e { Some(Dr::Trim { id: c.id, left: false, x0: self.tl.t(p.x), dur0: c.dur, n }) }
                        else { let ids = if self.ed.p.link { self.ed.grouped(&self.ed.sel.clone()) } else { self.ed.sel.clone() }; Some(Dr::Move { ids, id: c.id, off: self.tl.t(p.x) - c.start }) }
                    }
                    _ => Some(Dr::Box { from: p }),
                }
            };
        }
        if rr.drag_started() || rr.clicked() { if let Some(p) = rr.interact_pointer_pos() { let t = self.tl.t(p.x); self.seek(t); } }
        if rr.drag_started() { self.tl.drag = Some(Dr::Seek); }
        // clics simples
        if bg.clicked() && let Some(p) = bg.interact_pointer_pos() {
            let kp = kat(p).filter(|_| !self.blade); if kp.is_none() { self.ks.sel.clear(); }
            if let Some((id, t, _)) = kp { self.keys_pick(id, t, cmd || shift); }
            else if let Some(id) = over_tr { self.trans_sel = Some(id); self.ed.sel.clear(); }
            else if let Some((id, _, _)) = hot {
                if self.blade { let t = self.snap(self.tl.t(p.x), &[]); let ids = if shift { self.ed.at_head() } else { vec![id] }; self.ed.split(&ids, t); }
                else {
                    let g = if self.ed.p.link { self.ed.grouped(&[id]) } else { vec![id] };
                    if cmd || shift { if self.ed.sel.contains(&id) { self.ed.sel.retain(|i| !g.contains(i)); } else { self.ed.sel.extend(g); } } else { self.ed.sel = g; if let Some(i) = self.ed.sel.iter().position(|i| *i == id) { self.ed.sel.swap(0, i); } }
                    self.trans_sel = None;
                    if let Some(k) = self.ed.p.clip(id).map(|c| c.kind) { self.pick_insp(k); }
                }
            } else { self.ed.sel.clear(); self.trans_sel = None; let t = self.tl.t(p.x); self.seek(t); }
        }
        if bg.secondary_clicked() { self.kmenu = bg.interact_pointer_pos().and_then(|p| kat(p)).is_some_and(|(id, t, _)| { if !self.keys_has(id, t) { self.keys_pick(id, t, false); } true }); }
        if bg.secondary_clicked() && let Some((id, _, _)) = hot && !self.ed.sel.contains(&id) { self.ed.sel = self.ed.grouped(&[id]); }
        bg.context_menu(|ui| if self.kmenu { self.keys_menu(ui) } else { self.clip_menu(ui) });
        if bg.double_clicked() && let Some(p) = bg.interact_pointer_pos() && let Some((id, t, _)) = kat(p) && let Some(c) = self.ed.p.clip(id) { let h = c.start + t; self.seek(h); }
        if bg.double_clicked() && let Some((id, ..)) = hot && self.ed.p.clip(id).is_some_and(|c| c.kind == Kind::Text) { self.insp = Insp::Text; ui.ctx().memory_mut(|m| m.request_focus(Id::new("texte"))); }
        // ---- gestes en cours ----
        let ptr = ui.input(|i| i.pointer.latest_pos());
        let done = ui.input(|i| i.pointer.any_released() || !i.pointer.any_down());
        if let (Some(d), Some(p)) = (self.tl.drag.clone(), ptr) {
            if !matches!(d, Dr::Pan) && p.x > area.right() - 24.0 { self.scroll.x += 9.0; ui.ctx().request_repaint(); } else if !matches!(d, Dr::Pan) && p.x < area.left() + 10.0 && self.scroll.x > 0.0 { self.scroll.x -= 9.0; ui.ctx().request_repaint(); }
            let t = self.tl.t(p.x);
            match d {
                Dr::Seek => { let t = if m.shift { self.snap(t, &[]) } else { self.ed.p.snap(t) }; self.seek(t); }
                Dr::Pan => { let d = ui.input(|i| i.pointer.delta()); self.scroll -= d; }
                Dr::Trim { id, left, x0, dur0, n } => {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    if let Some(c) = self.ed.p.clip(id).cloned() {
                        let main_mag = self.ed.p.magnet && self.ed.p.loc(id).is_some_and(|l| self.ed.p.tracks[l.0].kind == TrackKind::Main);
                        let applied = if left { dur0 - c.dur } else { c.dur - dur0 };
                        let mut want = t - x0;
                        if !(left && main_mag) { let edge = if left { c.start - applied } else { c.start + dur0 }; let s = self.snap(edge + want, &[id]); want = s - edge; }
                        let dd = want - applied;
                        if dd.abs() > 1e-4 { self.ed.trim(id, left, dd, "bord"); }
                        if let Some(c) = self.ed.p.clip(id) { let e = if left { c.start } else { c.end() }; ct.text(pos2(tx(e), p.y - 16.0), Align2::CENTER_BOTTOM, format!("{:.2} s", c.dur), f(11.5), TEXT); }
                        if !left && !self.player.playing() && let Some(c) = self.ed.p.clip(id) { self.ed.head = (c.end() - 0.02).max(0.0); } else if left && let Some(c) = self.ed.p.clip(id) { self.ed.head = c.start + 0.001; }
                    }
                    if done { self.ed.squash(n); }
                }
                Dr::Fade { id, out, n } => {
                    if let Some(c) = self.ed.p.clip(id) { let v = (if out { c.end() - t } else { t - c.start }).clamp(0.0, c.dur.min(10.0)) as f32; self.ed.begin("fondu"); if let Some(c) = self.ed.p.clip_mut(id) { c.p.insert(if out { "fadeout" } else { "fadein" }.into(), v); } ct.text(p - vec2(0.0, 12.0), Align2::CENTER_BOTTOM, format!("{v:.1} s"), f(11.5), TEXT); }
                    if done { self.ed.squash(n); }
                }
                Dr::TransDur { id, n } => {
                    if let Some(c) = self.ed.p.clip(id) && let Some(tr) = c.trans.clone() { let d = ((t - c.end()).abs() * 2.0).clamp(0.1, 5.0); if (p - press.unwrap_or(p)).length() > 4.0 { self.ed.set_trans(id, Some((&tr.id, d))); ct.text(p - vec2(0.0, 12.0), Align2::CENTER_BOTTOM, format!("{d:.1} s"), f(11.5), TEXT); } }
                    if done { self.ed.squash(n); }
                }
                Dr::Key { o, id, t0, n } => {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    if let Some(s) = self.ed.p.clip(id).map(|c| c.start) && (p - press.unwrap_or(p)).length() > 2.0 && !done {
                        let at = self.snap(t, &[id]) - s;
                        self.keys_move(&o, at - t0, 0.0);
                        ct.text(p - vec2(0.0, 14.0), Align2::CENTER_BOTTOM, format!("{:.2} s", at.max(0.0)), f(11.5), TEXT);
                    }
                    if done { self.ed.squash(n); }
                }
                Dr::Box { from } => {
                    let r = Rect::from_two_pos(from, p);
                    ct.rect(r, 0.0, Color32::from_rgba_unmultiplied(201, 242, 107, 30), Stroke::new(1.0, ACC), StrokeKind::Inside);
                    if (from - p).length() > 3.0 { let mut s = vec![]; for (ti, q) in &rows { let t = &self.ed.p.tracks[*ti]; if t.lock || q.bottom() < r.top() || q.top() > r.bottom() { continue; } s.extend(t.clips.iter().filter(|c| tx(c.end()) > r.left() && tx(c.start) < r.right()).map(|c| c.id)); } self.ed.sel = s; self.trans_sel = None; }
                }
                Dr::Move { ids, id, off } => {
                    if let Some(c) = self.ed.p.clip(id).cloned() {
                        let raw = (t - off).max(0.0);
                        let (a, b) = (self.snap(raw, &ids), self.snap(raw + c.dur, &ids) - c.dur);
                        let st = if (a - raw).abs() <= (b - raw).abs() && a != raw { a } else if b != raw { b } else { raw }.max(0.0);
                        let row = rows.iter().find(|r| p.y >= r.1.top() - 2.0 && p.y <= r.1.bottom() + 2.0).copied();
                        let src = self.ed.p.loc(id).map(|l| l.0);
                        let vis = c.visual() && matches!(c.kind, Kind::Video | Kind::Image | Kind::Compound);
                        let to_main = row.is_some_and(|r| self.ed.p.tracks[r.0].kind == TrackKind::Main) && vis;
                        if to_main && self.ed.p.magnet {
                            let v: Vec<_> = self.ed.p.tracks[self.ed.main()].clips.iter().filter(|o| !ids.contains(&o.id)).map(|o| (o.start, o.dur, o.end())).collect();
                            let at = v.iter().find(|o| t < o.0 + o.1 / 2.0).map(|o| o.0).or(v.last().map(|o| o.2)).unwrap_or(0.0);
                            let r = row.unwrap().1;
                            ct.vline(tx(at), r.expand(4.0).y_range(), Stroke::new(3.0, ACC));
                            ct.rect(Rect::from_min_size(pos2(p.x - (off * z) as f32, r.top()), vec2((c.dur * z) as f32, r.height())), 4.0, color(c.kind).gamma_multiply(0.6), Stroke::new(1.0, TEXT), StrokeKind::Inside);
                        } else {
                            let r = match row { Some((i, r)) if self.ed.p.tracks[i].kind == edit::track_kind(c.kind) || to_main => r, _ => { let h = height(edit::track_kind(c.kind)); Rect::from_min_size(pos2(area.left(), p.y - h / 2.0), vec2(area.width(), h)) } };
                            for o in self.ed.p.tracks.iter().flat_map(|t| &t.clips).filter(|o| ids.contains(&o.id) && o.id != id) { let x = tx(o.start + st - c.start); if let Some((_, rr)) = rows.iter().find(|r| self.ed.p.tracks[r.0].clips.iter().any(|k| k.id == o.id)) { ct.rect_stroke(Rect::from_min_size(pos2(x, rr.top()), vec2((o.dur * z) as f32, rr.height())), 4.0, Stroke::new(1.0, ACC), StrokeKind::Inside); } }
                            ct.rect(Rect::from_min_size(pos2(tx(st), r.top()), vec2((c.dur * z) as f32, r.height())), 4.0, color(c.kind).gamma_multiply(0.7), Stroke::new(1.5, ACC), StrokeKind::Inside);
                            if st != raw { let e = if a == st { st } else { st + c.dur }; ct.vline(tx(e), area.y_range(), Stroke::new(1.0, ACC)); }
                            ct.text(pos2(tx(st), r.top() - 3.0), Align2::LEFT_BOTTOM, tc(st, self.ed.p.fps), f(11.0), TEXT);
                        }
                        if done {
                            let n = self.ed.depth();
                            let d = st - c.start;
                            let track = row.map(|r| r.0);
                            if ids.len() > 1 && !(to_main && self.ed.p.magnet && src == Some(self.ed.main())) && src == track { self.ed.shift(&ids, d, ""); }
                            else if ids.len() > 1 { for i in &ids { if let Some(o) = self.ed.p.clip(*i).map(|o| o.start) { let same = *i == id; self.ed.move_to(*i, if same { track } else { None }, if same && to_main { t } else { o + d }, ""); } } }
                            else if d.abs() > 1e-4 || src != track || to_main { self.ed.move_to(id, track, if to_main && self.ed.p.magnet { t } else { st }, ""); }
                            self.ed.clean_tracks(); self.ed.squash(n);
                        }
                    }
                }
            }
            if done { self.tl.drag = None; }
        } else if done { self.tl.drag = None; }
        // ---- dépôt depuis la bibliothèque ----
        if let (Some(p), Some(d)) = (ptr.filter(|p| area.contains(*p)), DragAndDrop::payload::<Drag>(ui.ctx())) {
            let t = self.snap(self.tl.t(p.x), &[]);
            let row = rows.iter().find(|r| p.y >= r.1.top() - 2.0 && p.y <= r.1.bottom() + 2.0).copied();
            let on_clip = hot.filter(|h| self.ed.p.clip(h.0).is_some_and(|c| c.visual()));
            let mut target = None;
            match &*d {
                Drag::Trans(_) => { if let Some((_, r, _)) = trs.iter().min_by(|a, b| (a.2 - t).abs().total_cmp(&(b.2 - t).abs())) { ct.rect_filled(Rect::from_center_size(r.center(), vec2(26.0, 46.0)), 4.0, ACC.gamma_multiply(0.7)); } }
                Drag::Fx(_) | Drag::Filter(_) if on_clip.is_some() => { let (i, _, q) = on_clip.unwrap(); target = Some(i); ct.rect_stroke(q, 4.0, Stroke::new(3.0, ACC), StrokeKind::Inside); }
                _ => {
                    let (len, h) = match &*d { Drag::Media(m, part) => (part.map_or(self.ed.p.media(*m).map_or(3.0, |m| m.dur), |p| p.1 - p.0), 48.0), _ => (3.0, 26.0) };
                    let y = row.map_or(p.y - h / 2.0, |r| r.1.top());
                    ct.rect(Rect::from_min_size(pos2(tx(t), y), vec2((len * z) as f32, row.map_or(h, |r| r.1.height()))), 4.0, ACC.gamma_multiply(0.25), Stroke::new(1.5, ACC), StrokeKind::Inside);
                }
            }
            if ui.input(|i| i.pointer.any_released()) {
                let d = (*d).clone();
                DragAndDrop::clear_payload(ui.ctx());
                let main_empty = self.ed.p.tracks[self.ed.main()].clips.is_empty();
                let over = !(main_empty || row.is_some_and(|r| self.ed.p.tracks[r.0].kind == TrackKind::Main));
                match (target, d) {
                    (Some(i), Drag::Fx(k)) => { self.ed.begin(""); if let Some(c) = self.ed.p.clip_mut(i) { c.fx.push(Fx { id: k, amt: 1.0, spd: 1.0, size: 0.5 }); } self.ed.sel = vec![i]; self.insp = Insp::Fx; }
                    (Some(i), Drag::Filter(k)) => { self.ed.begin(""); if let Some(c) = self.ed.p.clip_mut(i) { c.set_str("filter", &k); } self.ed.sel = vec![i]; self.insp = Insp::Color; }
                    (_, d) => self.drop(d, if main_empty && matches!(row, None) { 0.0 } else { t }, row.map(|r| r.0), over),
                }
            }
            ui.ctx().request_repaint();
        }
        // ---- tête de lecture ----
        let x = tx(self.ed.head);
        if x >= area.left() - 1.0 && x <= area.right() {
            pt.vline(x, Rangef::new(ruler.top() + 8.0, body.bottom()), Stroke::new(1.5, Color32::WHITE));
            pt.add(Shape::convex_polygon(vec![pos2(x - 5.5, ruler.top() + 4.0), pos2(x + 5.5, ruler.top() + 4.0), pos2(x + 5.5, ruler.top() + 12.0), pos2(x, ruler.top() + 18.0), pos2(x - 5.5, ruler.top() + 12.0)], Color32::WHITE, Stroke::NONE));
        }
        if dur <= 0.0 { ct.text(area.center(), Align2::CENTER_CENTER, "Glisse un média ici pour commencer", f(13.0), DIM); }
        self.heads(ui, Rect::from_min_max(pos2(body.left(), area.top()), pos2(area.left(), body.bottom())), &rows);
        if let Some(g) = gr { self.graph(ui, g, area.left()); }
        // barre horizontale
        if maxx > 0.0 { let w = area.width() * area.width() / (area.width() + maxx); let q = Rect::from_min_size(pos2(area.left() + (area.width() - w) * self.scroll.x / maxx, area.bottom() - 6.0), vec2(w, 5.0)); let b = ui.interact(q.expand(3.0), Id::new("tl_sb"), Sense::drag()); if b.dragged() { self.scroll.x += b.drag_delta().x * maxx / (area.width() - w).max(1.0); } ct.rect_filled(q, 3.0, if b.hovered() || b.dragged() { DIM } else { HOVER }); }
    }
    fn pick_insp(&mut self, k: Kind) {
        self.insp = match (k, self.insp) { (Kind::Audio, Insp::Speed) => Insp::Speed, (Kind::Audio, _) => Insp::Audio, (Kind::Text, Insp::Anim | Insp::Video) => self.insp, (Kind::Text, _) => Insp::Text, (Kind::Fx, _) => Insp::Fx, (Kind::Filter | Kind::Adjust, _) => Insp::Color, (_, Insp::Text) => Insp::Video, (_, i) => i };
    }
    /// Aimante un temps aux bords, repères, battements et tête.
    pub fn snap(&self, t: f64, except: &[u32]) -> f64 {
        if self.prefs.snap { let d = 8.0 / self.zoom; if let Some(s) = self.ed.snaps(except).into_iter().filter(|s| (s - t).abs() < d).min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs())) { return s; } }
        self.ed.p.snap(t)
    }
    fn ruler(&mut self, pt: &Painter, r: Rect, area: Rect, tx: &dyn Fn(f64) -> f32) {
        pt.rect_filled(r, 0.0, PANEL);
        let fps = self.ed.p.fps;
        let steps = [1.0 / fps, 5.0 / fps, 10.0 / fps, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 1800.0, 3600.0];
        let st = steps.into_iter().find(|s| s * self.zoom > 74.0).unwrap_or(3600.0);
        if let Some((a, b)) = self.ed.p.range { let q = Rect::from_min_max(pos2(tx(a), r.top()), pos2(tx(b), area.bottom())); pt.rect_filled(q, 0.0, Color32::from_rgba_unmultiplied(201, 242, 107, 22)); for x in [q.left(), q.right()] { pt.vline(x, q.y_range(), Stroke::new(1.0, ACC)); } }
        let mut i = (self.scroll.x as f64 / self.zoom / st).floor().max(0.0) as i64;
        loop {
            let t = i as f64 * st; let x = tx(t);
            if x > r.right() { break; }
            pt.vline(x, Rangef::new(r.bottom() - 7.0, r.bottom()), Stroke::new(1.0, HOVER));
            let s = if st < 0.5 { format!("{}:{:02}:{:02}", (t / 60.0) as i64, (t % 60.0 + 1e-6) as i64, ((t + 1e-6).fract() * fps) as i64) } else if t >= 3600.0 { format!("{}:{:02}:{:02}", (t / 3600.0) as i64, (t / 60.0) as i64 % 60, t as i64 % 60) } else { format!("{:02}:{:02}{}", (t / 60.0) as i64, t as i64 % 60, if st < 1.0 && t.fract() > 0.1 { ".5" } else { "" }) };
            pt.text(pos2(x + 4.0, r.top() + 10.0), Align2::LEFT_CENTER, s, f(10.5), DIM);
            for k in 1..5 { let x = tx(t + st * k as f64 / 5.0); pt.vline(x, Rangef::new(r.bottom() - 3.0, r.bottom()), Stroke::new(1.0, LINE)); }
            i += 1;
        }
        for m in &self.ed.p.markers { let x = tx(m.t); if x < r.left() - 6.0 || x > r.right() { continue; } let c = MCOL[m.color as usize % 6]; pt.vline(x, Rangef::new(r.bottom(), area.bottom()), Stroke::new(1.0, c.gamma_multiply(0.45))); pt.add(Shape::convex_polygon(vec![pos2(x - 4.0, r.bottom() - 11.0), pos2(x + 4.0, r.bottom() - 11.0), pos2(x + 4.0, r.bottom() - 4.0), pos2(x, r.bottom()), pos2(x - 4.0, r.bottom() - 4.0)], c, Stroke::NONE)); if !m.name.is_empty() { pt.text(pos2(x + 7.0, r.bottom() - 6.0), Align2::LEFT_CENTER, &m.name, f(10.0), c); } }
    }
    fn clip_paint(&mut self, ui: &Ui, pt: &Painter, c: &Clip, q: Rect, area: Rect, sel: bool, tr: &Track) {
        let base = color(c.kind);
        pt.rect_filled(q, 4.0, base);
        let vis = q.intersect(area);
        let cp = pt.with_clip_rect(vis);
        let z = self.zoom;
        let lab = if q.height() > 40.0 { 15.0 } else { 0.0 };
        if matches!(c.kind, Kind::Video | Kind::Image) {
            let body = Rect::from_min_max(pos2(q.left(), q.top() + lab), pos2(q.right(), q.bottom() - if c.kind == Kind::Video && q.height() > 40.0 && !c.muted { 11.0 } else { 0.0 }));
            if let Some((tex, n, ar)) = self.strip(ui.ctx(), c.media) {
                let md = self.ed.p.media(c.media).map_or(1.0, |m| m.dur).max(0.01);
                let w = (body.height() * ar).max(6.0);
                let mut i = ((vis.left() - q.left()) / w).floor().max(0.0) as i32;
                while q.left() + i as f32 * w < vis.right() {
                    let x = q.left() + i as f32 * w;
                    let s = if c.kind == Kind::Image { 0.0 } else { c.src_t(((x + w * 0.5 - q.left()) as f64 / z).min(c.dur)) / md };
                    let k = ((s * n as f64) as u32).min(n - 1) as f32 / n as f32;
                    cp.image(tex, Rect::from_min_size(pos2(x, body.top()), vec2(w, body.height())), Rect::from_min_max(pos2(k, 0.0), pos2(k + 1.0 / n as f32, 1.0)), Color32::from_gray(225));
                    i += 1;
                }
            }
        }
        // onde sonore
        let has_wave = c.kind == Kind::Audio || (c.kind == Kind::Video && q.height() > 40.0 && !c.muted);
        if has_wave && let Some(w) = self.bank.waves.get(&c.media) && !w.is_empty() {
            let (bot, h) = if c.kind == Kind::Audio { (q.bottom() - 1.0, q.height() - lab - 2.0) } else { (q.bottom() - 1.0, 10.0) };
            let g = 10f32.powf(c.v("vol", 0.0).min(12.0) / 20.0);
            let mut mesh = Mesh::default();
            let wc = if c.kind == Kind::Audio { Color32::from_rgb(120, 180, 245) } else { Color32::from_rgb(172, 214, 128) };
            let mut x = vis.left();
            while x < vis.right() {
                let (a, b) = (c.src_t(((x - q.left()) as f64 / z).clamp(0.0, c.dur)), c.src_t(((x + 2.0 - q.left()) as f64 / z).clamp(0.0, c.dur)));
                let (a, b) = ((a.min(b) * 100.0) as usize, (a.max(b) * 100.0) as usize + 1);
                let pk = w.get(a.min(w.len())..b.min(w.len())).map_or(0, |s| s.iter().step_by((s.len() / 24).max(1)).copied().max().unwrap_or(0)) as f32 / 255.0;
                let hh = (pk * g).min(1.0) * h;
                if hh > 0.4 { mesh.add_colored_rect(Rect::from_min_max(pos2(x, bot - hh), pos2(x + 1.4, bot)), wc); }
                x += 2.0;
            }
            cp.add(Shape::mesh(mesh));
        }
        if c.kind == Kind::Audio {
            let (fi, fo) = ((c.v("fadein", 0.0) as f64 * z) as f32, (c.v("fadeout", 0.0) as f64 * z) as f32);
            let sh = Color32::from_black_alpha(120);
            if fi > 1.0 { cp.add(Shape::convex_polygon(vec![q.left_top(), pos2(q.left() + fi, q.top()), q.left_bottom()], sh, Stroke::new(1.0, TEXT))); }
            if fo > 1.0 { cp.add(Shape::convex_polygon(vec![pos2(q.right() - fo, q.top()), q.right_top(), q.right_bottom()], sh, Stroke::new(1.0, TEXT))); }
            if sel && q.width() > 40.0 { for x in [(q.left() + fi).max(q.left() + 8.0), (q.right() - fo).min(q.right() - 8.0)] { cp.circle(pos2(x, q.top() + 6.0), 4.0, Color32::WHITE, Stroke::new(1.0, base)); } }
            for b in edit::beat_times(c) { cp.circle_filled(pos2(q.left() + ((b - c.start) * z) as f32, q.bottom() - 4.0), 2.0, Color32::from_rgb(250, 210, 70)); }
        }
        // libellé
        if q.width() > 22.0 {
            let mut s = self.ed.p.clip_label(c);
            if c.freeze { s = format!("Arrêt sur image · {s}"); }
            if !c.curve.is_empty() { s = format!("Courbe {:.1}x · {s}", c.avg_speed()); } else if (c.speed - 1.0).abs() > 0.005 { s = format!("{:.2}x · {s}", c.speed); }
            if c.reverse { s = format!("Inversé · {s}"); }
            let g = match c.kind { Kind::Text if !c.st("sticker").is_empty() => ic::STICKER, Kind::Text => ic::TYPE, Kind::Fx => ic::SPARKLES, Kind::Filter => ic::PALETTE, Kind::Adjust => ic::SLIDERS_HORIZONTAL, Kind::Audio => ic::MUSIC, Kind::Compound => ic::LAYERS, _ => "" };
            let x0 = vis.left().max(q.left()) + 5.0;
            let yy = if lab > 0.0 { q.top() + 7.5 } else { q.center().y };
            let yy = if c.kind == Kind::Audio { q.top() + 7.5 } else { yy };
            let dx = if g.is_empty() { 0.0 } else { cp.text(pos2(x0, yy), Align2::LEFT_CENTER, g, icf(11.0), TEXT); 15.0 };
            let mut r = q.right() - 5.0;
            for (on, i) in [(!c.fx.is_empty(), ic::SPARKLES), (!c.k.is_empty(), ic::DIAMOND), (c.muted && c.kind == Kind::Video, ic::VOLUME_X), (c.group > 0, ic::LINK)] { if on && r - x0 > 60.0 { r -= 13.0; cp.text(pos2(r, yy), Align2::LEFT_CENTER, i, icf(10.5), TEXT); } }
            let ga = elide(ui, &s, 11.0, (r - x0 - dx - 4.0).max(6.0), TEXT);
            cp.galley(pos2(x0 + dx, yy - ga.size().y / 2.0), ga, TEXT);
        }
        // images clés
        if sel { let mut ts: Vec<f64> = c.k.values().flatten().map(|k| k.t).filter(|t| *t > -0.01 && *t < c.dur + 0.01).collect(); ts.sort_by(f64::total_cmp); ts.dedup_by(|a, b| (*a - *b).abs() < 0.011); for t in ts { let p = pos2(q.left() + (t * z) as f32, q.bottom() - 7.0); let on = self.keys_has(c.id, t); let hd = (self.ed.head - c.start - t).abs() < 0.5 / self.ed.p.fps; cp.add(crate::keys::diamond(p, if on { 6.5 } else { 5.0 }, if on || hd { ACC } else { TEXT }, Stroke::new(1.0, INK))); if !tr.lock { self.khit.push((c.id, t, p)); } } }
        if c.off || tr.hide || (tr.mute && c.kind == Kind::Audio) { pt.rect_filled(q, 4.0, Color32::from_black_alpha(150)); }
        if tr.lock { pt.rect_filled(q, 4.0, Color32::from_black_alpha(90)); }
        if sel { pt.rect_stroke(q, 4.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside); }
    }
    fn heads(&mut self, ui: &mut Ui, r: Rect, rows: &[(usize, Rect)]) {
        let hp = ui.painter_at(r);
        hp.rect_filled(r, 0.0, PANEL);
        hp.vline(r.right() - 1.0, r.y_range(), Stroke::new(1.0, LINE));
        for (i, q) in rows {
            if q.bottom() < r.top() || q.top() > r.bottom() { continue; }
            let k = self.ed.p.tracks[*i].kind;
            let row = Rect::from_min_max(pos2(r.left() + 6.0, q.top()), pos2(r.right() - 4.0, q.bottom()));
            hp.text(pos2(row.left() + 9.0, row.center().y), Align2::CENTER_CENTER, match k { TrackKind::Main | TrackKind::Overlay => ic::FILM, TrackKind::Text => ic::TYPE, TrackKind::Effect => ic::SPARKLES, TrackKind::Audio => ic::MUSIC }, icf(13.0), DIM);
            let mut act = None;
            let mut ui2 = ui.new_child(UiBuilder::new().max_rect(row.with_min_x(row.left() + 20.0)).layout(Layout::left_to_right(Align::Center)));
            ui2.set_clip_rect(r.intersect(ui.clip_rect()));
            ui2.spacing_mut().item_spacing.x = 0.0;
            let t = &self.ed.p.tracks[*i];
            let s = vec2(23.0, 22.0);
            if ibs(&mut ui2, if t.lock { ic::LOCK } else { ic::LOCK_OPEN }, "Verrouiller la piste", t.lock, 12.5, s).clicked() { act = Some(0); }
            if k != TrackKind::Audio && ibs(&mut ui2, if t.hide { ic::EYE_OFF } else { ic::EYE }, "Masquer la piste", t.hide, 12.5, s).clicked() { act = Some(1); }
            if matches!(k, TrackKind::Audio | TrackKind::Main | TrackKind::Overlay) && ibs(&mut ui2, if t.mute { ic::VOLUME_X } else { ic::VOLUME_2 }, "Couper le son de la piste", t.mute, 12.5, s).clicked() { act = Some(2); }
            if let Some(a) = act { self.ed.begin(""); let t = &mut self.ed.p.tracks[*i]; match a { 0 => t.lock = !t.lock, 1 => t.hide = !t.hide, _ => t.mute = !t.mute } }
        }
    }
    fn toolbar(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 1.0;
            let sep = |ui: &mut Ui| { let (r, _) = ui.allocate_exact_size(vec2(9.0, 20.0), Sense::hover()); ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, LINE)); };
            if ib(ui, ic::MOUSE_POINTER_2, "Sélection (A)", !self.blade).clicked() { self.act("select_tool"); }
            if ib(ui, ic::SLICE, "Lame (B)", self.blade).clicked() { self.act("blade"); }
            sep(ui);
            let (u, r) = self.ed.can_undo();
            ui.add_enabled_ui(u, |ui| if ib(ui, ic::UNDO_2, "Annuler (Ctrl+Z)", false).clicked() { self.act("undo"); });
            ui.add_enabled_ui(r, |ui| if ib(ui, ic::REDO_2, "Rétablir (Ctrl+Maj+Z)", false).clicked() { self.act("redo"); });
            if ib(ui, ic::SPLINE, "Courbes d'animation (G)", self.ks.open).clicked() { self.act("graph"); }
            sep(ui);
            let any = self.ed.p.dur() > 0.0;
            let has = !self.ed.sel.is_empty() || self.trans_sel.is_some();
            let many = w > 900.0;
            ui.add_enabled_ui(any, |ui| {
                for (g, a, t) in [(ic::SQUARE_SPLIT_HORIZONTAL, "split", "Couper à la tête (Ctrl+B)"), (ic::ARROW_LEFT_TO_LINE, "cut_left", "Supprimer à gauche de la tête (Q)"), (ic::ARROW_RIGHT_TO_LINE, "cut_right", "Supprimer à droite de la tête (W)")] { if ib(ui, g, t, false).clicked() { self.act(a); } }
            });
            ui.add_enabled_ui(has, |ui| if ib(ui, ic::TRASH_2, "Supprimer (Suppr)", false).clicked() { self.act("delete"); });
            ui.add_enabled_ui(any, |ui| {
                if ib(ui, ic::FLAG, "Repère (M)", false).clicked() { self.act("mark"); }
                if many {
                    sep(ui);
                    for (g, a, t) in [(ic::SNOWFLAKE, "freeze", "Arrêt sur image (F)"), (ic::REWIND, "reverse", "Inverser le sens de lecture"), (ic::FLIP_HORIZONTAL_2, "mirror", "Miroir"), (ic::ROTATE_CW, "rotate", "Tourner de 90°"), (ic::AUDIO_LINES, "detach", "Détacher le son (Ctrl+Maj+S)")] { if ib(ui, g, t, false).clicked() { self.act(a); } }
                    if ib(ui, ic::CROP, "Recadrer", false).clicked() { self.insp = Insp::Video; self.sub.insert("video", "Base".into()); ui.data_mut(|d| d.insert_temp(Id::new("open_crop"), true)); }
                }
            });
            ui.menu_button(RichText::new(ic::WAND_SPARKLES).font(icf(15.0)), |ui| {
                ui.set_min_width(260.0);
                for (a, t) in [("detourer", "Détourer la personne"), ("visage", "Analyser le visage"), ("recadrer", "Garder le sujet dans le cadre"), ("scenes", "Couper aux changements de plan"), ("silences", "Retirer les silences"), ("beats", "Repérer les battements"), ("euh", "Retirer les « euh »"), ("multicam", "Monter plusieurs caméras"), ("sync", "Synchroniser deux clips par le son"), ("track", "Suivi de mouvement"), ("auto_color", "Couleurs automatiques"), ("match_color", "Copier les couleurs du clip voisin")] { if ui.add(Button::new(t).fill(Color32::TRANSPARENT).min_size(vec2(250.0, 24.0))).clicked() { self.act(a); ui.close(); } }
                ui.separator();
                for (a, t, d) in crate::ops::VIDEO_OPS { if ui.add(Button::new(*t).fill(Color32::TRANSPARENT).min_size(vec2(250.0, 24.0))).on_hover_text(*d).clicked() { self.act(a); ui.close(); } }
            }).response.on_hover_text("Outils intelligents");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ib(ui, ic::MAXIMIZE_2, "Voir toute la timeline (Maj+Z)", false).clicked() { self.fit = true; }
                if ib(ui, ic::ZOOM_IN, "Agrandir (Ctrl++)", false).clicked() { self.tl.zoom_req = 1.3; }
                let mut l = (self.zoom.max(0.5) / 0.5).ln() as f32; let mx = (3000.0f32 / 0.5).ln();
                ui.spacing_mut().slider_width = 90.0;
                if ui.add(Slider::new(&mut l, 0.0..=mx).show_value(false)).changed() { self.tl.zoom_req = 0.5 * (l as f64).exp() / self.zoom; }
                if ib(ui, ic::ZOOM_OUT, "Réduire (Ctrl+-)", false).clicked() { self.tl.zoom_req = 0.77; }
                sep(ui);
                if ib(ui, ic::SCAN_LINE, "Axe d'aperçu au survol (S)", self.axis).clicked() { self.act("axis"); }
                if ib(ui, ic::LINK, "Lier les clips groupés (~)", self.ed.p.link).clicked() { self.act("link"); }
                if ib(ui, ic::ALIGN_HORIZONTAL_JUSTIFY_CENTER, "Accrochage automatique (N)", self.prefs.snap).clicked() { self.act("snap"); }
                if ib(ui, ic::MAGNET, "Piste principale magnétique (P)", self.ed.p.magnet).clicked() { self.act("magnet"); }
                let on = self.rec.is_some();
                if ib(ui, ic::MIC, "Enregistrer une voix off", on).clicked() { self.act("record"); }
                if let Some(r) = &self.rec { ui.label(RichText::new(format!("{:.1} s", r.secs())).color(RED)); }
            });
        });
    }
    pub fn clip_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(250.0);
        let ks: Vec<Kind> = self.ed.sel.iter().filter_map(|i| self.ed.p.clip(*i)).map(|c| c.kind).collect();
        let mut it: Vec<(&str, &str, &str)> = vec![];
        if ks.is_empty() { it.extend([("paste", "Coller", "Ctrl+V"), ("all", "Tout sélectionner", "Ctrl+A"), ("mark", "Repère ici", "M"), ("in", "Début de zone", "I"), ("out", "Fin de zone", "O"), ("range_none", "Effacer la zone", "Alt+X")]); } else {
            it.extend([("copy", "Copier", "Ctrl+C"), ("cut", "Couper", "Ctrl+X"), ("dup", "Dupliquer", "Ctrl+D"), ("copy_attrs", "Copier les réglages", "Ctrl+Maj+C"), ("paste_attrs", "Coller les réglages", "Ctrl+Maj+V"), ("save_preset", "Garder comme réglage", ""), ("delete", "Supprimer", "Suppr"), ("", "", ""), ("split", "Couper à la tête", "Ctrl+B"), ("toggle_off", "Activer / désactiver", "V")]);
            if ks.iter().any(|k| matches!(k, Kind::Video)) { it.extend([("detach", "Détacher le son", "Ctrl+Maj+S"), ("mute", "Couper / remettre le son", ""), ("freeze", "Arrêt sur image", "F"), ("reverse", "Inverser", ""), ("scenes", "Couper aux changements de plan", "")]); }
            if ks.iter().any(|k| matches!(k, Kind::Audio | Kind::Video)) { it.extend([("beats", "Repérer les battements", ""), ("silences", "Retirer les silences", ""), ("euh", "Retirer les « euh »", "")]); }
            if ks.len() > 1 && ks.iter().filter(|k| matches!(k, Kind::Video)).count() > 1 { it.extend([("sync", "Caler par le son", ""), ("multicam", "Créer un multicaméra", "")]); }
            it.extend([("", "", ""), ("group", "Grouper", "Ctrl+G"), ("ungroup", "Dégrouper", "Ctrl+Maj+G"), ("compound", "Créer un clip composé", "Alt+G"), ("range_clip", "Zone = ce clip", "Maj+X")]);
            if ks.contains(&Kind::Compound) { it.push(("uncompound", "Défaire le clip composé", "Alt+Maj+G")); }
            if ks.iter().any(|k| matches!(k, Kind::Text | Kind::Image)) { it.push(("track", "Suivre un mouvement", "")); }
        }
        for (a, t, k) in it { if a.is_empty() { ui.separator(); continue; } if ui.add(Button::new(t).shortcut_text(k).fill(Color32::TRANSPARENT).min_size(vec2(242.0, 23.0))).clicked() { self.act(a); ui.close(); } }
        if ks.len() == 1 && ks[0] == Kind::Video || ks.len() == 1 && ks[0] == Kind::Image {
            ui.menu_button("Remplacer par…", |ui| { let v: Vec<_> = self.ed.p.media.iter().filter(|m| m.kind != Kind::Audio).map(|m| (m.id, m.name.clone(), m.kind, m.dur)).collect(); for (id, n, k, d) in v { if ui.button(n).clicked() { self.ed.edit("", |c| { c.media = id; c.kind = k; c.inp = if k == Kind::Video { c.inp.min((d - c.src_len()).max(0.0)) } else { 0.0 }; }); if k == Kind::Video { let i = self.ed.sel[0]; if let Some(c) = self.ed.p.clip(i) { let l = c.src_len(); if l > d { let nd = c.dur * d / l; self.ed.set_dur(i, nd); } } } ui.close(); } } });
        }
        if ks.iter().any(|k| *k == Kind::Fx) { ui.label(dim(effects::fx_label(self.ed.sel.first().and_then(|i| self.ed.p.clip(*i)).map_or("", |c| c.st("fx"))))); }
    }
}
