//! Opérations de montage, partagées par l'écran et par Claude. Une seule source de vérité.
use crate::effects;
use crate::model::*;
use std::collections::BTreeMap;
use std::time::Instant;

pub struct Ed {
    pub p: Project,
    undo: Vec<Project>,
    redo: Vec<Project>,
    last: (String, Instant),
    pub sel: Vec<u32>,
    pub head: f64,
    pub clip: Vec<(TrackKind, Clip)>,
    pub attrs: Option<Clip>,
    pub path: String,
    pub dirty: bool,
    pub rev: u64,
}

pub fn track_kind(k: Kind) -> TrackKind {
    match k { Kind::Audio => TrackKind::Audio, Kind::Text => TrackKind::Text, Kind::Fx | Kind::Filter | Kind::Adjust => TrackKind::Effect, _ => TrackKind::Overlay }
}
fn rank(k: TrackKind) -> u8 { match k { TrackKind::Main => 0, TrackKind::Overlay => 1, TrackKind::Effect => 2, TrackKind::Text => 3, TrackKind::Audio => 4 } }
pub const MIN: f64 = 0.04;

impl Ed {
    pub fn new() -> Self { Ed { p: Project::default(), undo: vec![], redo: vec![], last: (String::new(), Instant::now()), sel: vec![], head: 0.0, clip: vec![], attrs: None, path: String::new(), dirty: false, rev: 1 } }

    // ---- historique ----
    /// À appeler AVANT de modifier. Les gestes continus (même `tag`, < 0,7 s) forment une seule étape.
    pub fn begin(&mut self, tag: &str) {
        self.rev += 1;
        self.dirty = true;
        let same = !tag.is_empty() && self.last.0 == tag && self.last.1.elapsed().as_millis() < 700;
        self.last = (tag.into(), Instant::now());
        if same { return; }
        self.undo.push(self.p.clone());
        if self.undo.len() > 200 { self.undo.remove(0); }
        self.redo.clear();
    }
    /// Regroupe tout ce qui suit `n` (profondeur d'historique) en une étape.
    pub fn depth(&self) -> usize { self.undo.len() }
    pub fn squash(&mut self, n: usize) { if self.undo.len() > n + 1 { self.undo.truncate(n + 1); } self.last.0.clear(); }
    pub fn undo(&mut self) -> bool { self.swap(false) }
    pub fn redo(&mut self) -> bool { self.swap(true) }
    fn swap(&mut self, fwd: bool) -> bool {
        let Some(p) = (if fwd { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let old = std::mem::replace(&mut self.p, p);
        if fwd { self.undo.push(old) } else { self.redo.push(old) }
        self.last.0.clear();
        self.rev += 1;
        self.dirty = true;
        self.sel.retain(|id| self.p.clip(*id).is_some());
        true
    }
    pub fn can_undo(&self) -> (bool, bool) { (!self.undo.is_empty(), !self.redo.is_empty()) }
    pub fn load(&mut self, p: Project, path: &str) { *self = Ed { clip: std::mem::take(&mut self.clip), rev: self.rev + 1, p, path: path.into(), ..Ed::new() }; }

    // ---- pistes ----
    pub fn main(&self) -> usize { self.p.tracks.iter().position(|t| t.kind == TrackKind::Main).unwrap_or(0) }
    pub fn add_track(&mut self, kind: TrackKind) -> usize {
        let id = self.p.nid();
        let at = self.p.tracks.iter().rposition(|t| rank(t.kind) <= rank(kind)).map_or(0, |i| i + 1);
        self.p.tracks.insert(at, Track { id, kind, clips: vec![], mute: false, lock: false, hide: false });
        at
    }
    fn free_track(&mut self, kind: TrackKind, a: f64, b: f64, except: u32) -> usize {
        self.p.tracks.iter().position(|t| t.kind == kind && !t.lock && t.free(a, b, except)).unwrap_or_else(|| self.add_track(kind))
    }
    pub fn clean_tracks(&mut self) { self.p.tracks.retain(|t| t.kind == TrackKind::Main || !t.clips.is_empty() || t.lock); }
    /// Pose un clip sur une piste libre de son genre.
    pub fn place(&mut self, c: Clip) -> u32 {
        let id = c.id;
        let i = self.free_track(track_kind(c.kind), c.start, c.end(), id);
        self.p.tracks[i].clips.push(c);
        self.p.tracks[i].sort();
        id
    }
    fn anchors(&self) -> Vec<(u32, u32, f64)> {
        let m = &self.p.tracks[self.main()];
        if !self.p.link || !self.p.magnet { return vec![]; }
        self.p.tracks.iter().filter(|t| t.kind != TrackKind::Main && !t.lock).flat_map(|t| &t.clips)
            .filter_map(|c| m.clips.iter().find(|a| c.start >= a.start - 1e-6 && c.start < a.end() - 1e-6).map(|a| (c.id, a.id, a.start))).collect()
    }
    /// Modifie la piste principale puis recolle tout ; les clips liés suivent leur plan.
    fn on_main(&mut self, f: impl FnOnce(&mut Ed)) {
        let an = self.anchors();
        f(self);
        let mi = self.main();
        self.p.tracks[mi].sort();
        if self.p.magnet { let mut t = 0.0; for c in &mut self.p.tracks[mi].clips { c.start = t; t += c.dur; } }
        for (id, a, old) in an {
            let Some(d) = self.p.tracks[mi].clips.iter().find(|c| c.id == a).map(|c| c.start - old) else { continue };
            if d.abs() > 1e-6 && let Some(c) = self.p.clip_mut(id) { c.start = (c.start + d).max(0.0); }
        }
        self.settle();
    }
    /// Sort ces clips de la piste principale et les pose au-dessus, à la même heure.
    pub fn lift(&mut self, ids: &[u32]) {
        self.begin("");
        self.on_main(|e| {
            let mi = e.main();
            let (a, b): (Vec<Clip>, Vec<Clip>) = std::mem::take(&mut e.p.tracks[mi].clips).into_iter().partition(|c| ids.contains(&c.id));
            e.p.tracks[mi].clips = b;
            for c in &mut e.p.tracks[mi].clips { if c.trans.is_some() && !a.is_empty() { c.trans = None; } }
            for c in a { e.place(c); }
        });
    }
    /// Résout les chevauchements en déplaçant le clip en trop sur une autre piste.
    pub fn settle(&mut self) {
        for i in 0..self.p.tracks.len() {
            self.p.tracks[i].sort();
            let kind = self.p.tracks[i].kind;
            if kind == TrackKind::Main && self.p.magnet { continue; }
            let mut j = 1;
            while i < self.p.tracks.len() && j < self.p.tracks[i].clips.len() {
                let (e, s) = (self.p.tracks[i].clips[j - 1].end(), self.p.tracks[i].clips[j].start);
                if s < e - 1e-4 {
                    if kind == TrackKind::Main { self.p.tracks[i].clips[j].start = e; j += 1; continue; }
                    let c = self.p.tracks[i].clips.remove(j);
                    let k = self.p.tracks.iter().enumerate().position(|(x, t)| x > i && t.kind == kind && !t.lock && t.free(c.start, c.end(), c.id));
                    let k = k.unwrap_or_else(|| { let id = self.p.nid(); self.p.tracks.insert(i + 1, Track { id, kind, clips: vec![], mute: false, lock: false, hide: false }); i + 1 });
                    self.p.tracks[k].clips.push(c);
                    self.p.tracks[k].sort();
                } else { j += 1; }
            }
        }
    }
    pub fn repack(&mut self) { self.on_main(|_| {}); }

    // ---- ajout ----
    pub fn add_media_item(&mut self, mut m: Media) -> u32 {
        if let Some(o) = self.p.media.iter().find(|o| o.path == m.path) { return o.id; }
        m.id = self.p.nid();
        let id = m.id;
        self.p.media.push(m);
        id
    }
    /// Première vidéo d'un projet vide : le format du projet suit la source.
    fn adopt(&mut self, m: &Media) {
        if m.kind == Kind::Video && m.w > 0 && self.p.dur() == 0.0 && self.p.media.len() <= 1 {
            let r = m.w as f64 / m.h as f64;
            let (w, h) = if r > 1.2 { (1920, 1080) } else if r < 0.85 { (1080, 1920) } else { (1080, 1080) };
            self.p.w = w; self.p.h = h;
        }
    }
    /// Pose un média : `over` = au-dessus, sinon piste principale (insertion au plus près de `t`) ; le son va sur une piste son.
    pub fn add_clip(&mut self, media: u32, t: f64, over: bool, part: Option<(f64, f64)>) -> Option<u32> {
        let m = self.p.media(media)?.clone();
        self.begin("");
        self.adopt(&m);
        let id = self.p.nid();
        let (a, b) = part.unwrap_or((0.0, m.dur));
        let mut c = Clip::new(id, m.kind, t.max(0.0), (b - a).max(MIN));
        c.media = media;
        c.inp = a;
        if m.kind == Kind::Audio || over { self.place(c); } else { self.insert_main(c, t); }
        self.sel = vec![id];
        Some(id)
    }
    pub fn insert_main(&mut self, mut c: Clip, t: f64) {
        self.on_main(|e| {
            let mi = e.main();
            let mag = e.p.magnet;
            let v = &mut e.p.tracks[mi].clips;
            if mag {
                let at = v.iter().position(|o| t < o.start + o.dur / 2.0).unwrap_or(v.len());
                c.start = at.checked_sub(1).map_or(-1.0, |i| v[i].start + v[i].dur * 0.5001);
                if at < v.len() { c.start = c.start.max(-1.0).min(v[at].start - 1e-5); }
                v.insert(at, c);
                for (i, c) in v.iter_mut().enumerate() { if c.start < 0.0 { c.start = i as f64 * 1e-9; } }
                // l'ordre est déjà le bon : on numérote pour que le tri ne le change pas
                let mut last = -1.0;
                for c in v.iter_mut() { if c.start <= last { c.start = last + 1e-9; } last = c.start; }
            } else {
                c.start = t.max(0.0);
                let hit = v.iter().filter(|o| o.start < c.end() && o.end() > c.start).map(|o| o.end()).fold(c.start, f64::max);
                if hit > c.start { c.start = v.last().map_or(0.0, |o| o.end()); }
                v.push(c);
            }
        });
    }
    pub fn add_text(&mut self, text: &str, t: f64, dur: f64, style: &str) -> u32 {
        self.begin("");
        let id = self.p.nid();
        let mut c = Clip::new(id, Kind::Text, t, dur);
        c.set_str("text", text);
        apply_style(&mut c, style);
        self.place(c);
        self.sel = vec![id];
        id
    }
    pub fn add_effect(&mut self, kind: Kind, key: &str, t: f64, dur: f64) -> u32 {
        self.begin("");
        let id = self.p.nid();
        let mut c = Clip::new(id, kind, t, dur);
        match kind { Kind::Fx => c.set_str("fx", key), Kind::Filter => c.set_str("filter", key), _ => {} }
        self.place(c);
        self.sel = vec![id];
        id
    }

    // ---- sélection ----
    /// Étend une liste de clips à leurs groupes, sans les pistes verrouillées.
    pub fn grouped(&self, ids: &[u32]) -> Vec<u32> {
        let gs: Vec<u32> = ids.iter().filter_map(|i| self.p.clip(*i)).map(|c| c.group).filter(|g| *g > 0).collect();
        self.p.tracks.iter().filter(|t| !t.lock).flat_map(|t| &t.clips).filter(|c| ids.contains(&c.id) || (c.group > 0 && gs.contains(&c.group))).map(|c| c.id).collect()
    }
    pub fn at_head(&self) -> Vec<u32> {
        let h = self.head;
        self.p.tracks.iter().filter(|t| !t.lock).flat_map(|t| &t.clips).filter(|c| h > c.start + 0.01 && h < c.end() - 0.01).map(|c| c.id).collect()
    }
    /// Vidéo visible sous la tête de lecture, bords compris.
    pub fn video_under(&self) -> Option<u32> {
        let h = self.head;
        self.p.tracks.iter().filter(|t| !t.hide).flat_map(|t| &t.clips).find(|c| c.kind == Kind::Video && !c.off && h >= c.start - 1e-6 && h < c.end()).map(|c| c.id)
    }
    /// Cible d'une commande : la sélection, sinon le plan principal sous la tête.
    pub fn target(&self) -> Vec<u32> {
        if !self.sel.is_empty() { return self.sel.clone(); }
        let h = self.head;
        self.p.tracks[self.main()].clips.iter().filter(|c| h >= c.start && h < c.end()).map(|c| c.id).collect()
    }

    // ---- coupe ----
    pub fn split_one(&mut self, id: u32, t: f64) -> Option<u32> {
        let (ti, ci) = self.p.loc(id)?;
        let l = t - self.p.tracks[ti].clips[ci].start;
        if l < MIN || l > self.p.tracks[ti].clips[ci].dur - MIN { return None; }
        let nid = self.p.nid();
        let c = &mut self.p.tracks[ti].clips[ci];
        let mut r = cut(c, l);
        r.id = nid;
        self.p.tracks[ti].clips.insert(ci + 1, r);
        Some(nid)
    }
    pub fn split(&mut self, ids: &[u32], t: f64) -> Vec<u32> {
        let ids: Vec<u32> = ids.iter().copied().filter(|i| self.p.clip(*i).is_some_and(|c| t > c.start + MIN && t < c.end() - MIN)).collect();
        if ids.is_empty() { return vec![]; }
        self.begin("");
        let v: Vec<u32> = ids.iter().filter_map(|i| self.split_one(*i, t)).collect();
        self.sel = v.clone();
        v
    }
    pub fn delete(&mut self, ids: &[u32]) {
        let ids = self.grouped(ids);
        if ids.is_empty() { return; }
        self.begin("");
        self.on_main(|e| for t in &mut e.p.tracks {
            for i in 0..t.clips.len() { if ids.contains(&t.clips[i].id) && i > 0 { t.clips[i - 1].trans = None; } }
            t.clips.retain(|c| !ids.contains(&c.id));
        });
        self.clean_tracks();
        self.sel.retain(|i| !ids.contains(i));
    }
    /// Coupe et retire l'intervalle [a, b) sur toutes les pistes (suppression avec recollage).
    pub fn cut_range(&mut self, a: f64, b: f64, only: Option<u32>) {
        self.begin("");
        let ids: Vec<u32> = self.p.tracks.iter().filter(|t| !t.lock).flat_map(|t| &t.clips).filter(|c| only.is_none_or(|o| o == c.id) && c.start < b && c.end() > a).map(|c| c.id).collect();
        let mut kill = vec![];
        for id in ids {
            let mid = self.split_one(id, a).unwrap_or(id);
            self.split_one(mid, b);
            if self.p.clip(mid).is_some_and(|c| c.start >= a - 0.05 && c.end() <= b + 0.05) { kill.push(mid); }
        }
        let mi = self.main();
        let had = self.p.tracks[mi].clips.iter().any(|c| kill.contains(&c.id));
        for t in &mut self.p.tracks { t.clips.retain(|c| !kill.contains(&c.id)); }
        if only.is_none() { for t in self.p.tracks.iter_mut().filter(|t| !t.lock) { let mag = self.p.magnet && t.kind == TrackKind::Main; if !mag { for c in &mut t.clips { if c.start >= b - 0.05 { c.start -= b - a; } } } } }
        if had && self.p.magnet { let mut t = 0.0; let link = only.is_some(); if link { self.repack(); } else { for c in &mut self.p.tracks[mi].clips { c.start = t; t += c.dur; } } }
        self.settle();
        self.clean_tracks();
        self.sel.retain(|i| self.p.clip(*i).is_some());
    }
    /// Bornes de rognage : combien la source permet encore à gauche et à droite (secondes de timeline).
    pub fn room(&self, id: u32) -> (f64, f64) {
        let Some(c) = self.p.clip(id) else { return (0.0, 0.0) };
        let lim = match c.kind { Kind::Video | Kind::Audio if !c.freeze => self.p.media(c.media).map_or(c.dur, |m| m.dur), Kind::Compound => tracks_dur(&c.tracks), _ => return (1e9, 1e9) };
        let sp = c.avg_speed();
        let (l, r) = (c.inp / sp, (lim - c.inp - c.src_len()).max(0.0) / sp);
        if c.reverse { (r, l) } else { (l, r) }
    }
    /// Rogne un bord : `d` secondes vers la droite (positif) ou la gauche.
    pub fn trim(&mut self, id: u32, left: bool, d: f64, tag: &str) {
        let Some((ti, ci)) = self.p.loc(id) else { return };
        if self.p.tracks[ti].lock { return; }
        let (rl, rr) = self.room(id);
        let is_main = self.p.tracks[ti].kind == TrackKind::Main;
        let c = &self.p.tracks[ti].clips[ci];
        let mut d = if left { d.clamp(-rl, c.dur - MIN) } else { d.clamp(MIN - c.dur, rr) };
        if !(is_main && self.p.magnet) {
            if left { let lo = if ci > 0 { self.p.tracks[ti].clips[ci - 1].end() } else { 0.0 }; d = d.max(lo - c.start); }
            else if let Some(n) = self.p.tracks[ti].clips.get(ci + 1) { d = d.min(n.start - c.end()); }
        }
        if d.abs() < 1e-6 { return; }
        self.begin(tag);
        let mag = is_main && self.p.magnet;
        self.on_main(|e| {
            let c = &mut e.p.tracks[ti].clips[ci];
            let sp = c.avg_speed();
            if left {
                if !c.reverse && !c.freeze { c.inp = (c.inp + d * sp).max(0.0); }
                c.dur -= d;
                if !mag { c.start += d; }
                shift_keys(c, -d);
            } else {
                if c.reverse { c.inp = (c.inp - d * sp).max(0.0); }
                c.dur += d;
            }
        });
    }
    pub fn trim_to_head(&mut self, left: bool) {
        let h = self.head;
        let ids = if self.sel.is_empty() { self.target() } else { self.sel.clone() };
        let n = self.depth();
        for id in ids {
            let Some(c) = self.p.clip(id) else { continue };
            if h <= c.start + 0.01 || h >= c.end() - 0.01 { continue; }
            let (d, s) = (if left { h - c.start } else { h - c.end() }, c.start);
            self.trim(id, left, d, "");
            if left && self.p.magnet && self.p.loc(id).is_some_and(|l| l.0 == self.main()) { self.head = s; }
        }
        self.squash(n);
    }

    // ---- déplacement ----
    /// Déplace un clip vers une piste (None = nouvelle, au genre du clip) et un instant.
    pub fn move_to(&mut self, id: u32, track: Option<usize>, t: f64, tag: &str) {
        let Some((ti, ci)) = self.p.loc(id) else { return };
        if self.p.tracks[ti].lock { return; }
        self.begin(tag);
        let tid = track.and_then(|i| self.p.tracks.get(i)).map(|t| t.id);
        let from_main = self.p.tracks[ti].kind == TrackKind::Main;
        let mut c = self.p.tracks[ti].clips[ci].clone();
        let t = t.max(0.0);
        let to = tid.and_then(|x| self.p.tracks.iter().position(|t| t.id == x)).map(|i| (i, self.p.tracks[i].kind));
        let to_main = matches!(to, Some((_, TrackKind::Main))) && c.visual() && c.kind != Kind::Text;
        if from_main || to_main { if ci > 0 { self.p.tracks[ti].clips[ci - 1].trans = None; } c.trans = None; }
        if to_main {
            let mag = self.p.magnet;
            // position d'insertion calculée sans le clip déplacé
            self.on_main(|e| { e.p.tracks[ti].clips.remove(ci); if from_main && mag { let mut s = 0.0; for c in &mut e.p.tracks[ti].clips { c.start = s; s += c.dur; } } });
            self.insert_main(c, t + if mag { 0.0 } else { 0.0 });
            return;
        }
        if from_main { self.on_main(|e| { e.p.tracks[ti].clips.remove(ci); }); } else { self.p.tracks[ti].clips.remove(ci); }
        c.start = t;
        let want = track_kind(c.kind);
        let ok = tid.and_then(|x| self.p.tracks.iter().position(|t| t.id == x)).filter(|i| { let q = &self.p.tracks[*i]; q.kind == want && !q.lock && q.free(c.start, c.end(), id) });
        let i = match ok { Some(i) => i, None => match to { Some((_, k)) if k == want => self.free_track(want, c.start, c.end(), id), _ => self.add_track(want) } };
        self.p.tracks[i].clips.push(c);
        self.p.tracks[i].sort();
    }
    /// Décale plusieurs clips ensemble (hors piste principale magnétique).
    pub fn shift(&mut self, ids: &[u32], d: f64, tag: &str) {
        let ids = self.grouped(ids);
        let lo = ids.iter().filter_map(|i| self.p.clip(*i)).map(|c| c.start).fold(f64::MAX, f64::min);
        let d = d.max(-lo);
        if d == 0.0 || ids.is_empty() { return; }
        self.begin(tag);
        let mag = self.p.magnet;
        for t in &mut self.p.tracks { if t.kind == TrackKind::Main && mag { continue; } for c in &mut t.clips { if ids.contains(&c.id) { c.start += d; } } }
        self.settle();
    }

    // ---- presse-papiers ----
    pub fn copy(&mut self) {
        let ids = self.grouped(&self.target());
        self.clip = self.p.tracks.iter().flat_map(|t| t.clips.iter().filter(|c| ids.contains(&c.id)).map(move |c| (t.kind, c.clone()))).collect();
    }
    pub fn paste(&mut self, t: f64) {
        if self.clip.is_empty() { return; }
        self.begin("");
        let v = self.clip.clone();
        let t0 = v.iter().map(|c| c.1.start).fold(f64::MAX, f64::min);
        self.sel.clear();
        let mut gm: BTreeMap<u32, u32> = Default::default();
        let mut at = t;
        for (k, mut c) in v {
            c.id = self.p.nid();
            if c.group > 0 { c.group = *gm.entry(c.group).or_insert_with(|| self.p.next); self.p.next += 1; }
            renumber(&mut self.p, &mut c.tracks);
            self.sel.push(c.id);
            if k == TrackKind::Main { let id = c.id; self.insert_main(c, at); at = self.p.clip(id).map_or(at, |c| c.end()); } else { c.start = t + c.start - t0; self.place(c); }
        }
    }
    pub fn duplicate(&mut self, ids: &[u32]) {
        let (keep, sel) = (std::mem::take(&mut self.clip), std::mem::replace(&mut self.sel, ids.to_vec()));
        self.copy();
        let end = self.clip.iter().map(|c| c.1.end()).fold(0.0, f64::max);
        if self.clip.is_empty() { self.sel = sel; } else { self.paste(end); }
        self.clip = keep;
    }
    pub fn copy_attrs(&mut self) { self.attrs = self.target().first().and_then(|i| self.p.clip(*i)).cloned(); }
    pub fn paste_attrs(&mut self) {
        let Some(a) = self.attrs.clone() else { return };
        self.edit("", |c| {
            let (text, words) = (c.s.get("text").cloned(), c.s.get("words").cloned());
            c.p = a.p.clone(); c.k = a.k.clone(); c.s = a.s.clone(); c.fx = a.fx.clone(); c.curves = a.curves.clone();
            for (k, v) in [("text", text), ("words", words)] { match v { Some(v) => { c.s.insert(k.into(), v); } None => { c.s.remove(k); } } }
        });
    }
    /// Applique une modification à tous les clips visés.
    pub fn edit(&mut self, tag: &str, mut f: impl FnMut(&mut Clip)) {
        let ids = self.target();
        if ids.is_empty() { return; }
        self.begin(tag);
        for id in ids { if let Some(c) = self.p.clip_mut(id) { f(c); } }
    }

    // ---- vitesse, sens, arrêt sur image ----
    pub fn set_speed(&mut self, ids: &[u32], sp: f64, tag: &str) {
        self.begin(tag);
        let ids = ids.to_vec();
        self.on_main(|e| for id in ids { if let Some(c) = e.p.clip_mut(id) && !matches!(c.kind, Kind::Image | Kind::Text) {
            let len = c.src_len(); let old = c.dur;
            c.curve.clear();
            c.speed = sp.clamp(0.1, 100.0);
            if !c.freeze { c.dur = (len / c.speed).max(MIN); }
            let k = c.dur / old; scale_keys(c, k);
        } });
    }
    pub fn set_curve(&mut self, ids: &[u32], cv: &[[f32; 2]], tag: &str) {
        self.begin(tag);
        let ids = ids.to_vec();
        self.on_main(|e| for id in ids { if let Some(c) = e.p.clip_mut(id) && matches!(c.kind, Kind::Video | Kind::Audio | Kind::Compound) {
            let len = c.src_len(); let old = c.dur;
            c.curve = cv.to_vec();
            if cv.is_empty() { c.speed = 1.0; }
            c.dur = (len / c.avg_speed()).max(MIN);
            let k = c.dur / old; scale_keys(c, k);
        } });
    }
    pub fn set_dur(&mut self, id: u32, d: f64) { if let Some(c) = self.p.clip(id) { let x = d - c.dur; self.trim(id, false, x, ""); } }
    /// Insère une image fixe de `d` secondes à la tête de lecture.
    pub fn freeze(&mut self, id: u32, t: f64, d: f64) -> Option<u32> {
        let c = self.p.clip(id)?.clone();
        if c.kind != Kind::Video { return None; }
        let n = self.depth();
        self.begin("");
        let l = (t - c.start).clamp(0.0, c.dur);
        let mut f = c.clone();
        f.id = self.p.nid();
        f.inp = c.src_t(l); f.freeze = true; f.reverse = false; f.curve.clear(); f.speed = 1.0; f.dur = d; f.trans = None; f.muted = true; f.start = t;
        for (k, _) in std::mem::take(&mut f.k) { let v = c.v(&k, l); f.p.insert(k, v); }
        for k in ["in", "out", "combo"] { f.s.remove(k); }
        let nid = f.id;
        self.split_one(id, t);
        if self.p.loc(id)?.0 == self.main() {
            self.on_main(|e| { let mi = e.main(); let v = &mut e.p.tracks[mi].clips; let at = v.iter().position(|o| o.id == id).unwrap() + (l > MIN) as usize; f.start = if at < v.len() { v[at].start - 1e-6 } else { t }; if !e.p.magnet { for o in &mut v[at..] { o.start += d; } } v.insert(at, f); });
        } else { self.place(f); }
        self.sel = vec![nid];
        self.squash(n);
        Some(nid)
    }
    /// Sépare le son d'une vidéo sur une piste son.
    pub fn detach(&mut self, id: u32) -> Option<u32> {
        let c = self.p.clip(id)?.clone();
        if c.kind != Kind::Video || !self.p.media(c.media)?.audio { return None; }
        self.begin("");
        let mut a = c.clone();
        a.id = self.p.nid(); a.kind = Kind::Audio; a.trans = None; a.muted = false; a.fx.clear(); a.curves.clear();
        let keep = |k: &str| param(k).is_some_and(|p| matches!(p.group, "audio" | "voice")) || k == "norm";
        a.p.retain(|k, _| keep(k)); a.k.retain(|k, _| keep(k)); a.s.retain(|k, _| k == "voice" || k == "channel");
        let nid = a.id;
        self.p.clip_mut(id)?.muted = true;
        self.place(a);
        Some(nid)
    }

    // ---- groupes et clips composés ----
    pub fn group(&mut self, on: bool) {
        let ids = self.sel.clone();
        self.begin("");
        let g = if on { self.p.nid() } else { 0 };
        for i in self.grouped(&ids) { if let Some(c) = self.p.clip_mut(i) { c.group = g; } }
    }
    pub fn compound(&mut self) -> Option<u32> {
        let ids = self.grouped(&self.sel.clone());
        if ids.is_empty() { return None; }
        let cs: Vec<&Clip> = ids.iter().filter_map(|i| self.p.clip(*i)).collect();
        let (a, b) = (cs.iter().map(|c| c.start).fold(f64::MAX, f64::min), cs.iter().map(|c| c.end()).fold(0.0, f64::max));
        self.begin("");
        let id = self.p.nid();
        let mi = self.main();
        let on_main = self.p.tracks[mi].clips.iter().any(|c| ids.contains(&c.id));
        let mut n = Clip::new(id, Kind::Compound, a, b - a);
        for t in &mut self.p.tracks {
            let (mut x, y): (Vec<Clip>, Vec<Clip>) = std::mem::take(&mut t.clips).into_iter().partition(|c| ids.contains(&c.id));
            t.clips = y;
            if x.is_empty() { continue; }
            for c in &mut x { c.start -= a; }
            n.tracks.push(Track { id: t.id, kind: t.kind, clips: x, mute: t.mute, lock: false, hide: t.hide });
        }
        if on_main { let at = a; self.insert_main(n, at); } else { self.place(n); }
        self.clean_tracks();
        self.sel = vec![id];
        Some(id)
    }
    pub fn uncompound(&mut self, id: u32) {
        let Some(c) = self.p.clip(id).cloned() else { return };
        if c.kind != Kind::Compound { return; }
        self.begin("");
        let on_main = self.p.loc(id).unwrap().0 == self.main();
        for t in &mut self.p.tracks { t.clips.retain(|x| x.id != id); }
        self.sel.clear();
        let mut at = c.start;
        for t in c.tracks {
            for mut x in t.clips {
                x.id = self.p.nid();
                self.sel.push(x.id);
                if t.kind == TrackKind::Main && on_main { let d = x.dur; self.insert_main(x, at); at += d; } else { x.start += c.start; self.place(x); }
            }
        }
        self.repack();
        self.clean_tracks();
    }

    // ---- transitions ----
    /// Transition à la fin du clip `id` (vers le clip collé juste après).
    pub fn set_trans(&mut self, id: u32, tr: Option<(&str, f64)>) -> bool {
        let Some((ti, ci)) = self.p.loc(id) else { return false };
        let v = &self.p.tracks[ti].clips;
        let Some(n) = v.get(ci + 1).filter(|n| (n.start - v[ci].end()).abs() < 0.05 && n.visual() && v[ci].visual()) else { return false };
        let mx = v[ci].dur.min(n.dur);
        self.begin("trans");
        self.p.tracks[ti].clips[ci].trans = tr.map(|(k, d)| Trans { id: k.into(), dur: d.clamp(0.1, mx.max(0.1)) });
        true
    }
    pub fn trans_all(&mut self, key: &str, d: f64) -> usize {
        self.begin("");
        let mi = self.main();
        let v = &mut self.p.tracks[mi].clips;
        let mut n = 0;
        for i in 1..v.len() { let mx = v[i].dur.min(v[i - 1].dur); if (v[i].start - v[i - 1].end()).abs() < 0.05 { v[i - 1].trans = if key.is_empty() { None } else { Some(Trans { id: key.into(), dur: d.min(mx) }) }; n += 1; } }
        n
    }

    // ---- repères et points de coupe ----
    pub fn cuts(&self) -> Vec<f64> {
        let mut v: Vec<f64> = self.p.tracks.iter().flat_map(|t| &t.clips).flat_map(|c| [c.start, c.end()]).chain([0.0]).collect();
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.005);
        v
    }
    /// Points d'accroche : bords, repères, battements, tête.
    pub fn snaps(&self, except: &[u32]) -> Vec<f64> {
        let mut v = vec![0.0, self.head];
        for c in self.p.tracks.iter().flat_map(|t| &t.clips) {
            if except.contains(&c.id) { continue; }
            v.push(c.start); v.push(c.end());
            v.extend(beat_times(c));
        }
        v.extend(self.p.markers.iter().map(|m| m.t));
        v
    }

    // ---- sous-titres ----
    /// Change la vidéo ou l'image d'un clip en gardant ses réglages. Une source trop courte raccourcit le clip.
    pub fn replace(&mut self, i: u32, media: u32) -> bool {
        let Some((k, d)) = self.p.media.iter().find(|m| m.id == media && m.kind != Kind::Audio).map(|m| (m.kind, m.dur)) else { return false };
        self.begin("");
        let Some(c) = self.p.clip_mut(i).filter(|c| matches!(c.kind, Kind::Video | Kind::Image)) else { return false };
        c.media = media; c.kind = k; c.inp = if k == Kind::Video { c.inp.min((d - c.src_len()).max(0.0)) } else { 0.0 };
        let (l, dur) = (c.src_len(), c.dur);
        if k == Kind::Video && l > d + 1e-3 { self.set_dur(i, dur * d / l); }
        true
    }
    pub fn captions(&self) -> Vec<(u32, f64, f64, String)> {
        let mut v: Vec<_> = self.p.tracks.iter().flat_map(|t| &t.clips).filter(|c| c.kind == Kind::Text && !c.st("cap").is_empty()).map(|c| (c.id, c.start, c.end(), crate::text::plain(c.st("text")))).collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v
    }
    pub fn add_captions(&mut self, subs: Vec<(f64, f64, String, String)>, style: usize) -> usize {
        self.begin("");
        let n = subs.len();
        let i = self.add_track(TrackKind::Text);
        let mut end = 0.0f64;
        for (a, b, t, w) in subs {
            let a = a.max(end);
            if b - a < 0.1 { continue; }
            let id = self.p.nid();
            let mut c = Clip::new(id, Kind::Text, a, b - a);
            c.set_str("text", &t); c.set_str("words", &w); c.set_str("cap", "1");
            c.p.insert("y".into(), -0.72); c.p.insert("size".into(), 5.0);
            caption_style(&mut c, style);
            self.p.tracks[i].clips.push(c);
            end = b;
        }
        n
    }
    /// Applique une position ou un style à tous les sous-titres.
    pub fn on_captions(&mut self, tag: &str, mut f: impl FnMut(&mut Clip)) {
        self.begin(tag);
        for c in self.p.tracks.iter_mut().flat_map(|t| &mut t.clips) { if c.kind == Kind::Text && !c.st("cap").is_empty() { f(c); } }
    }
}

pub fn renumber(p: &mut Project, ts: &mut [Track]) { for c in ts.iter_mut().flat_map(|t| &mut t.clips) { c.id = p.nid(); renumber(p, &mut c.tracks); } }
pub fn beat_times(c: &Clip) -> Vec<f64> {
    let sp = c.avg_speed();
    c.beats.iter().map(|b| (b - c.inp) / sp).filter(|b| *b >= 0.0 && *b <= c.dur).map(|b| c.start + b).collect()
}
fn shift_keys(c: &mut Clip, d: f64) {
    // les clés hors du clip restent : la courbe ne change pas et rallonger le clip les rend
    for k in c.k.values_mut().flatten() { k.t += d; }
    let w = crate::text::words(c.st("words"));
    if !w.is_empty() { c.set_str("words", &fmt_words(&w.into_iter().map(|w| (w.0 + d, w.1 + d, w.2)).collect::<Vec<_>>())); }
}
fn scale_keys(c: &mut Clip, k: f64) { for ks in c.k.values_mut() { for x in ks { x.t *= k; } } }
pub fn fmt_words(w: &[(f64, f64, String)]) -> String { w.iter().map(|w| format!("{:.2}-{:.2} {}", w.0.max(0.0), w.1.max(0.0), w.2)).collect::<Vec<_>>().join("|") }

/// Coupe `c` à `l` (temps local) ; `c` garde la gauche, rend la droite.
pub fn cut(c: &mut Clip, l: f64) -> Clip {
    let mut r = c.clone();
    let len = c.src_len();
    let u = (c.src_t(l) - c.inp).abs();
    let u = if c.reverse { len - u } else { u };
    if !c.freeze { if c.reverse { c.inp += len - u; } else { r.inp += u; } }
    if c.curve.len() >= 2 {
        let x = (u / len.max(1e-6)) as f32;
        let y = c.curve.windows(2).find(|w| x <= w[1][0]).map_or(1.0, |w| w[0][1] + (w[1][1] - w[0][1]) * (x - w[0][0]) / (w[1][0] - w[0][0]).max(1e-5));
        let mut a: Vec<[f32; 2]> = c.curve.iter().filter(|p| p[0] < x - 1e-4).map(|p| [p[0] / x, p[1]]).collect();
        let mut b: Vec<[f32; 2]> = c.curve.iter().filter(|p| p[0] > x + 1e-4).map(|p| [(p[0] - x) / (1.0 - x), p[1]]).collect();
        a.push([1.0, y]); b.insert(0, [0.0, y]);
        c.curve = a; r.curve = b;
    }
    r.dur = c.dur - l; r.start = c.start + l; c.dur = l;
    c.trans = None;
    shift_keys(&mut r, -l);
    for id in ["out"] { c.s.remove(id); }
    for id in ["in"] { r.s.remove(id); }
    c.p.remove("fadeout"); r.p.remove("fadein");
    r
}
/// « k=v k=v » : paramètres numériques.
pub fn apply_kv(c: &mut Clip, s: &str) { for kv in s.split_whitespace() { if let Some((k, v)) = kv.split_once('=') && let Ok(v) = v.parse::<f32>() { c.p.insert(k.into(), v); } } }
pub fn apply_style(c: &mut Clip, id: &str) {
    let Some(s) = effects::TEXT_STYLES.iter().find(|s| s.0 == id) else { return };
    for k in PARAMS.iter().filter(|q| matches!(q.group, "tstroke" | "tshadow" | "tbg")).map(|q| q.id).chain(["bold", "italic", "caps", "ls"]) { c.p.remove(k); }
    for k in ["font", "color", "stroke_color", "shadow_color", "glow_color", "bg_color"] { c.s.remove(k); }
    apply_kv(c, s.2);
    for kv in s.3.split_whitespace() { if let Some((k, v)) = kv.split_once('=') { c.set_str(k, &v.replace('_', " ")); } }
}
pub fn caption_style(c: &mut Clip, i: usize) {
    let Some(s) = effects::CAPTION_STYLES.get(i) else { return };
    apply_style(c, s.1);
    c.set_str("hl_color", s.2);
    apply_kv(c, s.3);
}

pub fn parse_srt(s: &str) -> Vec<(f64, f64, String, String)> {
    let ts = |s: &str| -> Option<f64> { let mut t = 0.0; for p in s.trim().split_whitespace().next()?.replace(',', ".").split(':') { t = t * 60.0 + p.parse::<f64>().ok()?; } Some(t) };
    let s = s.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut out = vec![];
    for b in s.split("\n\n") {
        let ls: Vec<&str> = b.lines().collect();
        let Some(i) = ls.iter().position(|l| l.contains("-->")) else { continue };
        let Some((a, e)) = ls[i].split_once("-->") else { continue };
        let (Some(a), Some(e)) = (ts(a), ts(e)) else { continue };
        let mut t = ls[i + 1..].join("\n");
        while let (Some(x), Some(y)) = (t.find('<'), t.find('>')) { if x < y { t.replace_range(x..=y, ""); } else { break; } }
        if !t.trim().is_empty() { out.push((a, e, t.trim().to_string(), String::new())); }
    }
    out
}
pub fn write_srt(v: &[(u32, f64, f64, String)]) -> String {
    let f = |t: f64| { let m = (t * 1000.0).round() as u64; format!("{:02}:{:02}:{:02},{:03}", m / 3_600_000, m / 60_000 % 60, m / 1000 % 60, m % 1000) };
    v.iter().enumerate().map(|(i, c)| format!("{}\n{} --> {}\n{}\n\n", i + 1, f(c.1), f(c.2), c.3)).collect()
}
