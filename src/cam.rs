//! Multicaméra : plusieurs angles du même moment, calés par le son, et on choisit l'angle en direct.
use crate::{app::*, media, model::*, ops, style::*};
use eframe::egui::{self, *};
use crate::edit::MIN;

impl App {
    /// Aligne les clips sélectionnés sur le premier (celui de la piste principale s'il y en a un) d'après leur son.
    pub fn sync(&mut self) -> bool {
        let mut v: Vec<Clip> = self.ed.sel.iter().filter_map(|i| self.ed.p.clip(*i)).filter(|c| c.has_media()).cloned().collect();
        if v.len() < 2 { self.cam_wait = false; self.say("Sélectionne au moins deux clips du même moment"); return false; }
        let main = self.ed.p.tracks[self.ed.main()].id;
        let on_main = |s: &Self, id: u32| s.ed.p.loc(id).is_some_and(|l| s.ed.p.tracks[l.0].id == main);
        v.sort_by(|a, b| on_main(self, b.id).cmp(&on_main(self, a.id)).then(a.start.total_cmp(&b.start)));
        let ids: Vec<u32> = v.iter().map(|c| c.id).collect();
        let mut todo: Vec<(u32, String)> = v.iter().filter(|c| !self.bank.waves.contains_key(&c.media)).filter_map(|c| self.ed.p.media(c.media)).map(|m| (m.id, m.path.clone())).collect();
        todo.dedup();
        if !todo.is_empty() {
            self.jobs.push(ops::spawn("Analyse du son", move |_| Ok(ops::Done::Sync(ids, todo.into_iter().map(|(i, p)| (i, media::load_wave(&p))).collect()))));
            return false;
        }
        let n0 = self.ed.depth();
        // des clips à la suite sur la piste principale montent d'abord sur leurs propres pistes
        let extra: Vec<u32> = ids[1..].iter().copied().filter(|i| on_main(self, *i)).collect();
        if !extra.is_empty() { self.ed.lift(&extra); }
        let part = |w: &[u8], c: &Clip| { let i = (c.inp * 100.0) as usize; let e = ((c.inp + c.src_len()) * 100.0) as usize; w[i.min(w.len())..e.min(w.len())].to_vec() };
        let Some(a) = self.ed.p.clip(ids[0]).cloned() else { return false };
        let (mut txt, mut bad) = (vec![], 0);
        for b in &v[1..] {
            let d = match (self.bank.waves.get(&a.media), self.bank.waves.get(&b.media)) { (Some(x), Some(y)) => ops::sync_offset(&part(x, &a), &part(y, b)), _ => None };
            let t = match d { Some(d) => { txt.push(format!("{d:+.2} s")); a.start + d } None => { bad += 1; continue } };
            if t < 0.0 { self.ed.trim(b.id, true, -t, ""); self.ed.move_to(b.id, None, 0.0, ""); } else { self.ed.move_to(b.id, None, t, ""); }
        }
        self.ed.squash(n0);
        self.ed.sel = ids.into_iter().collect();
        self.say(if txt.is_empty() { "Sons trop courts pour être alignés".into() } else { format!("Clips alignés ({}){}", txt.join(", "), if bad > 0 { format!(" ; {bad} sans son exploitable") } else { String::new() }) });
        !txt.is_empty()
    }
    /// Transforme la sélection en angles : un seul visible, un seul qu'on entend.
    pub fn multicam(&mut self) {
        let n0 = self.ed.depth();
        self.cam_wait = true;
        let jobs = self.jobs.len();
        let ok = self.sync();
        if self.jobs.len() > jobs || !self.cam_wait { return; }
        self.cam_wait = false;
        let ids: Vec<u32> = self.ed.sel.iter().copied().filter(|i| self.ed.p.clip(*i).is_some_and(|c| c.visual() && c.has_media())).take(9).collect();
        if ids.len() < 2 { self.say("Il faut au moins deux vidéos"); return; }
        self.ed.begin("");
        for (i, id) in ids.iter().enumerate() {
            let Some(c) = self.ed.p.clip_mut(*id) else { continue };
            c.set_str("cam", &(i + 1).to_string());
            c.k.remove("opacity");
            c.p.insert("opacity".into(), if i == 0 { 1.0 } else { 0.0 });
            c.muted = i > 0;
        }
        self.ed.clean_tracks();
        self.ed.squash(n0);
        self.say(format!("{} angles{} : touches 1 à {} pour changer de caméra, même pendant la lecture", ids.len(), if ok { " calés par le son" } else { "" }, ids.len()));
    }
    /// Angles présents à l'instant `t` : (numéro, clip, visible).
    pub fn cams(&self, t: f64) -> Vec<(u32, u32, bool)> {
        let mut v: Vec<_> = self.ed.p.tracks.iter().filter(|t| !t.hide).flat_map(|t| &t.clips).filter(|c| !c.st("cam").is_empty() && t >= c.start - 1e-6 && t < c.end() - 1e-6)
            .filter_map(|c| Some((c.st("cam").parse().ok()?, c.id, c.v("opacity", t - c.start) > 0.5))).collect();
        v.sort(); v
    }
    /// À partir de `t`, montre la caméra `n`.
    pub fn cam(&mut self, n: u32, t: f64) -> bool {
        let v = self.cams(t);
        let Some(x) = v.iter().find(|x| x.0 == n) else { self.say(format!("Pas de caméra {n} à cet endroit")); return false };
        if x.2 { return true; }
        let n0 = self.ed.depth();
        self.ed.begin("");
        for (k, id, on) in v {
            if k != n && !on { continue; }
            let id = self.ed.split_one(id, t).unwrap_or_else(|| {
                // trop près d'un bord : on prend le morceau qui commence là
                self.ed.p.tracks.iter().flat_map(|t| &t.clips).filter(|c| c.st("cam") == k.to_string() && c.start >= t - MIN - 1e-6).min_by(|a, b| a.start.total_cmp(&b.start)).filter(|c| c.start <= t + MIN + 1e-6).map_or(id, |c| c.id)
            });
            if let Some(c) = self.ed.p.clip_mut(id) { c.k.remove("opacity"); c.p.insert("opacity".into(), if k == n { 1.0 } else { 0.0 }); }
        }
        self.ed.settle();
        self.ed.squash(n0);
        true
    }
    /// Bande des angles sous l'image : vignettes déjà en mémoire, aucun décodage en plus.
    pub fn cam_strip(&mut self, ui: &mut Ui, area: Rect) {
        let t = self.ed.head;
        let v = self.cams(t);
        if v.len() < 2 { return; }
        let w = ((area.width() - 16.0) / v.len() as f32 - 6.0).min(108.0);
        let h = w * 0.5625;
        let x0 = area.center().x - (w + 6.0) * v.len() as f32 / 2.0 + 3.0;
        for (i, (n, id, on)) in v.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(x0 + i as f32 * (w + 6.0), area.bottom() - h - 8.0), vec2(w, h));
            let rs = ui.interact(r, Id::new(("cam", n)), Sense::click());
            let pt = ui.painter_at(area);
            pt.rect_filled(r, 5.0, PANEL);
            let Some(c) = self.ed.p.clip(id).cloned() else { continue };
            let dur = self.ed.p.media(c.media).map_or(1.0, |m| m.dur.max(0.01));
            if let Some((tex, k, ar)) = self.strip(ui.ctx(), c.media) {
                let f = ((c.src_t(t - c.start) / dur * k as f64) as u32).min(k - 1) as f32 / k as f32;
                let (iw, ih) = if ar > w / h { (w, w / ar) } else { (h * ar, h) };
                pt.image(tex, Rect::from_center_size(r.center(), vec2(iw, ih)), Rect::from_min_max(pos2(f, 0.0), pos2(f + 1.0 / k as f32, 1.0)), Color32::WHITE);
            }
            pt.rect_stroke(r, 5.0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { ACC } else if rs.hovered() { TEXT } else { HOVER }), StrokeKind::Inside);
            let b = Rect::from_min_size(r.min + vec2(5.0, 5.0), vec2(16.0, 16.0));
            pt.rect_filled(b, 4.0, if on { ACC } else { Color32::from_black_alpha(170) });
            pt.text(b.center(), Align2::CENTER_CENTER, n.to_string(), FontId::proportional(11.0), if on { Color32::BLACK } else { Color32::WHITE });
            if rs.on_hover_text(format!("Caméra {n} (touche {n})")).clicked() { self.cam(n, t); }
        }
    }
}
pub fn digit(k: egui::Key) -> Option<u32> { use egui::Key::*; [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9].iter().position(|x| *x == k).map(|i| i as u32 + 1) }
