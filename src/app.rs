//! L'application : état, actions communes (raccourcis, menus, Claude), disposition des panneaux.
use crate::audio::{self, Player, Recorder};
use crate::edit::{self, Ed};
use crate::export::{self, Export, Settings, Step};
use crate::gpu::{Env, Gpu, Rt};
use crate::media::{Bank, Frame as Pix};
use crate::model::*;
use crate::ops::{self, Done, Job};
use crate::style::*;
use crate::{cmd, effects, link, text};
use eframe::egui::{self, *};
use eframe::glow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab { Media, Audio, Text, Stickers, Fx, Trans, Caps, Filters, Adjust }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Insp { Video, Audio, Speed, Anim, Color, Text, Fx }
#[derive(Clone, PartialEq, Debug)]
pub enum Dlg { None, Export, Keys, Project, Sure(String), Speed }
/// Ce qu'on fait glisser depuis la bibliothèque.
#[derive(Clone, Debug)]
pub enum Drag { Media(u32, Option<(f64, f64)>), Fx(String), Filter(String), Trans(String), Text(String, String), Template(usize), Sticker(String), Adjust }

pub struct Look { pub rt: Rt, pub id: TextureId, pub key: u64 }
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Prefs { pub recent: Vec<String>, pub fav: Vec<String>, pub presets: Vec<(String, Clip)>, pub quality: i32, pub proxies: bool, pub vol: f32, pub snap: bool, pub lang: String }
impl Default for Prefs { fn default() -> Self { Prefs { recent: vec![], fav: vec![], presets: vec![], quality: 540, proxies: true, vol: 1.0, snap: true, lang: "fr".into() } } }
fn home() -> std::path::PathBuf { crate::plat::conf() }
pub fn prefs_path() -> std::path::PathBuf { home().join("reglages.json") }

pub struct App {
    pub ed: Ed, pub gpu: Gpu, pub bank: Bank, pub tx: text::Engine, pub player: Player, pub prefs: Prefs,
    pub jobs: Vec<Job>, pub light: std::collections::HashMap<String, String>, pub rescue: bool, pub lost: bool, pub import: std::sync::mpsc::Receiver<(Result<Media, String>, Option<(f64, bool)>)>, pub import_tx: std::sync::mpsc::Sender<(Result<Media, String>, Option<(f64, bool)>)>, pub importing: usize,
    pub export: Option<Export>, pub queue: VecDeque<(Project, Settings)>, pub set: Settings, pub exported: Option<String>, pub waiters: Vec<(usize, link::Reply, String)>,
    pub looks: HashMap<String, Look>, sizes: HashMap<(i32, i32), (Rt, TextureId)>, pub view: Option<(TextureId, i32, i32)>, view_key: u64,
    pub demo: Option<[Rt; 2]>, pub cam_wait: bool, titled: String, pub compiled: u32, pub strips: HashMap<u32, (TextureHandle, u32, f32)>,
    pub tab: Tab, pub insp: Insp, pub sub: HashMap<&'static str, String>, pub find: String, pub dlg: Dlg, pub anim_side: u8, pub color_tab: u8, pub hsl: usize, pub curve_ch: usize,
    pub zoom: f64, pub scroll: Vec2, pub fit: bool, pub blade: bool, pub axis: bool, pub hover_t: Option<f64>, pub trans_sel: Option<u32>, pub tl: crate::timeline::St, pub ks: crate::keys::St, pub khit: Vec<(u32, f64, Pos2)>, pub kmenu: bool, pub fed: bool, pub fake: std::collections::VecDeque<(Modifiers, Event)>,
    pub full: bool, pub vzoom: f32, pub guides: bool, pub grid: bool, pub looping: bool, pub crop_mode: bool, pub track_pick: Option<(u32, u32)>, pub pick_key: bool, pub shuttle: f64,
    pub toast: Option<(String, Instant, bool)>, pub rec: Option<Recorder>, pub cap: Option<ops::Capture>, pub voices: Option<Vec<String>>, pub tts: (String, String, i32), pub mics: Option<(Vec<String>, Vec<String>)>, pub cap_opts: (String, String, usize, usize),
    pub link: link::Host, pub ctx: Context, pub batch: Option<cmd::Batch>, pub sig: u64, sig_at: Instant, saved: Instant, pub text_new: String, pub mark_col: u8, close_ok: bool, pub rename: Option<(u32, String)>, pub fams: Vec<String>, pub mdrag: bool, pub t0: Instant, pub src_view: Option<(u32, f64, f64, f64)>,
    pub shot: Option<String>, pub track_base: (f32, f32),
}
fn hash(v: &[u64]) -> u64 { v.iter().fold(0xcbf29ce484222325, |h, x| (h ^ x).wrapping_mul(0x100000001b3).rotate_left(17)) }

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Result<Self, String> {
        install(&cc.egui_ctx);
        let gl = cc.gl.clone().ok_or("OpenGL indisponible")?;
        let gpu = Gpu::new(gl)?;
        let (import_tx, import) = std::sync::mpsc::channel();
        let prefs: Prefs = std::fs::read(prefs_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let ed = Ed::new();
        let tx = text::Engine::new();
        let fams = tx.families();
        Ok(App {
            set: Settings::new(&ed.p), ed, gpu, bank: Bank::new(), tx, player: Player::new(), prefs, jobs: vec![], light: Default::default(), rescue: false, lost: { for n in ["recuperation", "a_reprendre"] { let o = home().join(format!("{n}.montaj")); if o.exists() { let _ = std::fs::rename(&o, home().join(format!("{n}.bouture"))); } } let (a, b) = (home().join("recuperation.bouture"), home().join("a_reprendre.bouture")); if a.exists() { let _ = std::fs::rename(&a, &b); } b.exists() }, import, import_tx, importing: 0,
            export: None, queue: Default::default(), exported: None, waiters: vec![], looks: Default::default(), sizes: Default::default(), view: None, view_key: 0, demo: None, cam_wait: false, titled: String::new(), compiled: 0, strips: Default::default(),
            tab: Tab::Media, insp: Insp::Video, sub: Default::default(), find: String::new(), dlg: Dlg::None, anim_side: 0, color_tab: 0, hsl: 0, curve_ch: 0,
            zoom: 60.0, scroll: Vec2::ZERO, fit: false, blade: false, axis: false, hover_t: None, trans_sel: None, tl: Default::default(), ks: Default::default(), khit: vec![], kmenu: false, fed: true, fake: Default::default(),
            full: false, vzoom: 1.0, guides: false, grid: false, looping: false, crop_mode: false, track_pick: None, pick_key: false, shuttle: 0.0,
            toast: None, rec: None, cap: None, voices: None, tts: (String::new(), String::new(), 0), mics: None, cap_opts: ("fr".into(), if !ops::model_ok("base") && ops::model_ok("small") { "small" } else { "base" }.into(), 5, 1),
            link: link::Host::start(cc.egui_ctx.clone()), ctx: cc.egui_ctx.clone(), batch: None, sig: 0, sig_at: Instant::now(), saved: Instant::now(), text_new: String::new(), mark_col: 0, close_ok: false, rename: None, fams, mdrag: false, t0: Instant::now(), src_view: None, shot: None, track_base: (1.0, 1.0),
        })
    }
    pub fn say(&mut self, s: impl Into<String>) { self.toast = Some((s.into(), Instant::now(), false)); }
    pub fn oops(&mut self, s: impl Into<String>) { self.toast = Some((s.into(), Instant::now(), true)); }
    pub fn save_prefs(&self) { if let Ok(s) = serde_json::to_vec(&self.prefs) { let _ = std::fs::write(prefs_path(), s); } }

    // ---------- fichiers ----------
    /// `place` : poser directement à ce temps (au-dessus ou non).
    pub fn import(&mut self, paths: Vec<String>, place: Option<(f64, bool)>) {
        self.importing += paths.len();
        let tx = self.import_tx.clone();
        std::thread::spawn(move || for p in paths { if tx.send((crate::media::probe(&p), place)).is_err() { break; } });
    }
    pub fn pick_import(&mut self) {
        use crate::media::{AUD, IMG, VID};
        let all: Vec<&str> = VID.iter().chain(IMG).chain(AUD).copied().collect();
        if let Some(v) = crate::plat::FileDialog::new().add_filter("Vidéos, images, sons", &all).pick_files() { self.import(v.into_iter().map(|p| p.to_string_lossy().into()).collect(), None); }
    }
    pub fn save(&mut self, as_new: bool) -> bool {
        let mut path = self.ed.path.clone();
        if path.is_empty() || as_new {
            let d = ops::dir("Projets");
            let Some(p) = crate::plat::FileDialog::new().set_directory(d).set_file_name(format!("{}.bouture", self.ed.p.name)).add_filter("Projet Bouture", &["bouture"]).save_file() else { return false };
            path = p.to_string_lossy().into();
        }
        self.save_to(&path)
    }
    pub fn save_to(&mut self, path: &str) -> bool {
        if let Some(s) = std::path::Path::new(path).file_stem() { self.ed.p.name = s.to_string_lossy().into(); }
        let r = serde_json::to_vec(&self.ed.p).map_err(|e| e.to_string()).and_then(|b| { let t = format!("{path}.tmp"); std::fs::write(&t, b).and_then(|_| std::fs::rename(&t, path)).map_err(|e| e.to_string()) });
        match r {
            Ok(()) => { self.ed.path = path.into(); self.ed.dirty = false; self.recent(path); self.say("Projet enregistré"); true }
            Err(e) => { self.oops(format!("Enregistrement impossible : {e}")); false }
        }
    }
    fn recent(&mut self, path: &str) { self.prefs.recent.retain(|p| p != path); self.prefs.recent.insert(0, path.into()); self.prefs.recent.truncate(8); self.save_prefs(); }
    pub fn open(&mut self, path: &str) -> Result<(), String> {
        let b = std::fs::read(path).map_err(|e| e.to_string())?;
        let p: Project = serde_json::from_slice(&b).map_err(|e| format!("projet illisible : {e}"))?;
        let mut p = p;
        for m in &mut p.media { if let Some(q) = crate::plat::renamed(&m.path) { m.path = q; } }
        self.reset(p, path);
        self.recent(path);
        let lost = self.ed.p.media.iter().filter(|m| !std::path::Path::new(&m.path).exists()).count();
        if lost > 0 { self.oops(format!("{lost} fichier(s) source introuvable(s) : clic droit > Relier le fichier")); }
        Ok(())
    }
    pub fn reset(&mut self, p: Project, path: &str) {
        self.unrescue();
        self.player.stop(); self.bank.clear(); self.bank.thumbs.clear(); self.bank.waves.clear(); self.strips.clear();
        for m in &self.ed.p.media { self.bank.forget(m.id); }
        for m in &p.media { self.bank.forget(m.id); }
        self.ed.load(p, path);
        self.set = Settings::new(&self.ed.p); self.fit = true; self.trans_sel = None; self.exported = None;
    }
    /// Rouvre le montage jamais enregistré, laissé par un arrêt brutal.
    pub fn resume(&mut self) {
        let p = home().join("a_reprendre.bouture");
        let r = std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<Project>(&b).map_err(|e| e.to_string()));
        match r { Ok(q) => { self.reset(q, ""); self.ed.dirty = true; self.saved = Instant::now() - Duration::from_secs(60); self.autosave(); self.lost = !self.rescue; if self.rescue { let _ = std::fs::remove_file(&p); } } Err(e) => { self.lost = false; self.oops(format!("reprise impossible : {e}")); } }
    }
    pub fn unrescue(&mut self) { if self.rescue { let _ = std::fs::remove_file(home().join("recuperation.bouture")); self.rescue = false; } }
    pub fn autosave(&mut self) {
        if self.rescue && !self.ed.path.is_empty() && !self.ed.dirty { self.unrescue(); }
        if !self.ed.dirty || self.saved.elapsed() < Duration::from_secs(20) { return; }
        self.saved = Instant::now();
        let p = if self.ed.path.is_empty() { home().join("recuperation.bouture") } else { self.ed.path.clone().into() };
        let tmp = p.with_extension("tmp");
        if let Ok(b) = serde_json::to_vec(&self.ed.p) && std::fs::write(&tmp, b).is_ok() && std::fs::rename(&tmp, &p).is_ok() { if self.ed.path.is_empty() { self.rescue = true; } else { self.ed.dirty = false; } }
    }

    // ---------- lecture ----------
    pub fn seek(&mut self, t: f64) {
        self.ed.head = t.clamp(0.0, self.ed.p.dur().max(0.0));
        if self.player.playing() { self.player.play(&self.ed.p, self.ed.head, 1.0); }
    }
    pub fn toggle_play(&mut self) {
        if self.player.playing() { self.player.stop(); self.shuttle = 0.0; return; }
        if self.ed.p.dur() <= 0.0 { return; }
        if self.ed.head >= self.ed.p.dur() - 0.03 { self.ed.head = self.ed.p.range.map_or(0.0, |r| r.0); }
        self.sig = audio::signature(&self.ed.p);
        self.shuttle = 1.0;
        self.player.play(&self.ed.p, self.ed.head, 1.0);
    }

    // ---------- actions nommées ----------
    pub fn act(&mut self, a: &str) {
        let (h, fr) = (self.ed.head, 1.0 / self.ed.p.fps);
        let sel = self.ed.sel.clone();
        match a {
            "undo" => { if !self.ed.undo() { self.say("Rien à annuler"); } }
            "redo" => { self.ed.redo(); }
            "split" => { let t = if sel.is_empty() { self.ed.target() } else { sel }; if self.ed.split(&t, h).is_empty() { self.say("Place la tête de lecture sur un clip"); } }
            "split_all" => { let t = self.ed.at_head(); self.ed.split(&t, h); }
            "delete" => { if self.keys_delete() {} else if let Some(t) = self.trans_sel.take() { self.ed.set_trans(t, None); } else if !sel.is_empty() { self.ed.delete(&sel); } }
            "cut_left" => self.ed.trim_to_head(true),
            "cut_right" => self.ed.trim_to_head(false),
            "copy" => if !self.keys_copy() { self.ed.copy() },
            "cut" => if self.keys_copy() { self.keys_delete(); } else { self.ed.copy(); self.ed.delete(&sel); },
            "paste" => if !self.keys_paste() { self.ed.paste(h) },
            "graph" => self.ks.open = !self.ks.open, "key_next" => self.keys_go(true), "key_prev" => self.keys_go(false), "keys_off" => self.ed.edit("", |c| { let t = h - c.start; for k in c.k.keys().cloned().collect::<Vec<_>>() { let v = c.v(&k, t); c.k.remove(&k); c.set(&k, v, 0.0); } }),
            "path_smooth" | "path_line" => { let e = if a == "path_smooth" { Ease::Smooth } else { Ease::InOut }; self.ed.edit("", |c| for k in ["x", "y"] { if let Some(k) = c.k.get_mut(k) { for k in k { k.e = e; } } }) },
            "dup" => self.ed.duplicate(&sel),
            "copy_attrs" => { self.ed.copy_attrs(); self.say("Réglages copiés"); }
            "paste_attrs" => self.ed.paste_attrs(),
            "freeze" => { if let Some(i) = self.ed.target().first() { self.ed.freeze(*i, h, 3.0); } }
            "reverse" => { self.ed.edit("", |c| if matches!(c.kind, Kind::Video | Kind::Audio | Kind::Compound) { c.reverse = !c.reverse; }); }
            "mirror" => { self.ed.edit("", |c| { let v = 1.0 - c.v("flipx", 0.0); c.p.insert("flipx".into(), v); }); }
            "flip" => { self.ed.edit("", |c| { let v = 1.0 - c.v("flipy", 0.0); c.p.insert("flipy".into(), v); }); }
            "rotate" => { let h = h; self.ed.edit("", |c| { let t = h - c.start; let v = c.v("rot", t) + 90.0; c.set("rot", if v > 180.0 { v - 360.0 } else { v }, t); }); }
            "detach" => { for i in self.ed.target() { self.ed.detach(i); } }
            "group" => self.ed.group(true),
            "ungroup" => self.ed.group(false),
            "compound" => { self.ed.compound(); }
            "uncompound" => for i in sel { self.ed.uncompound(i); },
            "toggle_off" => { self.ed.edit("", |c| c.off = !c.off); }
            "mute" => { self.ed.edit("", |c| c.muted = !c.muted); }
            "magnet" => { self.ed.begin(""); self.ed.p.magnet = !self.ed.p.magnet; self.ed.settle(); if self.ed.p.magnet { self.ed.repack(); } }
            "link" => { self.ed.begin(""); self.ed.p.link = !self.ed.p.link; }
            "snap" => { self.prefs.snap = !self.prefs.snap; self.save_prefs(); }
            "axis" => self.axis = !self.axis,
            "select_tool" => self.blade = false,
            "blade" => self.blade = !self.blade,
            "sel_left" | "sel_right" => { let l = a == "sel_left"; self.ed.sel = self.ed.p.tracks.iter().filter(|t| !t.lock).flat_map(|t| &t.clips).filter(|c| if l { c.start < h } else { c.end() > h }).map(|c| c.id).collect(); }
            "all" => self.ed.sel = self.ed.p.tracks.iter().filter(|t| !t.lock).flat_map(|t| &t.clips).map(|c| c.id).collect(),
            "none" => { self.ed.sel.clear(); self.trans_sel = None; self.blade = false; self.crop_mode = false; self.track_pick = None; self.pick_key = false; }
            "mark" => { let c = self.mark_col; self.ed.begin(""); let n = self.ed.p.markers.len(); self.ed.p.markers.retain(|m| (m.t - h).abs() > fr / 2.0); if self.ed.p.markers.len() == n { self.ed.p.markers.push(Marker { t: h, name: String::new(), color: c }); self.ed.p.markers.sort_by(|a, b| a.t.total_cmp(&b.t)); } }
            "mark_color" => { self.mark_col = (self.mark_col + 1) % 6; self.act("mark"); }
            "mark_next" => { if let Some(t) = self.ed.p.markers.iter().map(|m| m.t).find(|t| *t > h + 0.01) { self.seek(t); } }
            "mark_prev" => { if let Some(t) = self.ed.p.markers.iter().rev().map(|m| m.t).find(|t| *t < h - 0.01) { self.seek(t); } }
            "frame+" => self.seek(self.ed.p.snap(h) + fr), "frame-" => self.seek(self.ed.p.snap(h) - fr),
            "frames+" => self.seek(self.ed.p.snap(h) + 10.0 * fr), "frames-" => self.seek(self.ed.p.snap(h) - 10.0 * fr),
            "home" => self.seek(0.0), "end" => self.seek(self.ed.p.dur()),
            "cut_next" => { if let Some(t) = self.ed.cuts().into_iter().find(|t| *t > h + 0.01) { self.seek(t); } }
            "cut_prev" => { if let Some(t) = self.ed.cuts().into_iter().rev().find(|t| *t < h - 0.01) { self.seek(t); } }
            "play" => self.toggle_play(),
            "shuttle+" | "shuttle-" => { let s = if a == "shuttle+" { 1.0 } else { -1.0 }; self.shuttle = if self.player.playing() && self.shuttle * s > 0.0 { (self.shuttle * 2.0).clamp(-8.0, 8.0) } else { s }; self.player.play(&self.ed.p, h, self.shuttle); }
            "stop" => { self.player.stop(); self.shuttle = 0.0; }
            "in" => { self.ed.begin(""); let e = self.ed.p.range.map_or(self.ed.p.dur(), |r| r.1); self.ed.p.range = Some((h, if e > h + 0.05 { e } else { self.ed.p.dur().max(h + 0.1) })); }
            "out" => { self.ed.begin(""); let s = self.ed.p.range.map_or(0.0, |r| r.0); self.ed.p.range = Some((if s < h - 0.05 { s } else { 0.0 }, h.max(0.1))); }
            "range_clip" => { let v: Vec<_> = self.ed.target().iter().filter_map(|i| self.ed.p.clip(*i)).map(|c| (c.start, c.end())).collect(); if !v.is_empty() { self.ed.begin(""); self.ed.p.range = Some((v.iter().map(|x| x.0).fold(f64::MAX, f64::min), v.iter().map(|x| x.1).fold(0.0, f64::max))); } }
            "range_none" => { self.ed.begin(""); self.ed.p.range = None; }
            "zoom+" => self.zoom_by(1.25), "zoom-" => self.zoom_by(0.8), "fit" => self.fit = true,
            "vol+" | "vol-" => { let d = if a == "vol+" { 0.1 } else { -0.1 }; self.ed.edit("vol", |c| { let v = c.v("vol", h - c.start) + d; c.set("vol", v.clamp(-60.0, 20.0), h - c.start); }); }
            "key" => { let ids = ["x", "y", "scale", "rot", "opacity"]; self.ed.edit("", |c| { let t = h - c.start; for i in ids { let v = c.v(i, t); c.set_key(i, t, v, None); } }); self.say("Image clé ajoutée"); }
            "fx_remove" => { self.ed.edit("", |c| c.fx.clear()); }
            "full" => self.full = !self.full,
            "vzoom+" => self.vzoom = (self.vzoom * 1.2).min(8.0), "vzoom-" => self.vzoom = (self.vzoom / 1.2).max(0.25), "vzoom0" => self.vzoom = 1.0,
            "guides" => self.guides = !self.guides, "grid" => self.grid = !self.grid,
            "loop" => self.looping = !self.looping,
            "speed" => self.insp = Insp::Speed,
            "import" => self.pick_import(),
            "export" => { if self.ed.p.dur() > 0.0 { self.set.range = self.ed.p.range; self.dlg = Dlg::Export; } else { self.say("Ajoute d'abord un clip à la timeline"); } }
            "save" => { self.save(false); } "save_as" => { self.save(true); }
            "resume" => self.resume(),
            "new" => { if self.ed.dirty && self.ed.p.dur() > 0.0 { self.dlg = Dlg::Sure("new".into()); } else { self.reset(Project::default(), ""); } }
            "open" => { if self.ed.dirty && self.ed.p.dur() > 0.0 { self.dlg = Dlg::Sure("open".into()); } else { self.pick_open(); } }
            "keys" => self.dlg = Dlg::Keys,
            "tab" => { let v = [Tab::Media, Tab::Audio, Tab::Text, Tab::Stickers, Tab::Fx, Tab::Trans, Tab::Caps, Tab::Filters, Tab::Adjust]; let i = v.iter().position(|t| *t == self.tab).unwrap(); self.tab = v[(i + 1) % v.len()]; }
            "still" => self.still(None),
            "record" => self.voice_over(),
            "scenes" => { self.analyse("scenes"); }, "silences" => { self.analyse("silences"); }, "beats" => { self.analyse("beats"); }, "euh" => { self.analyse("euh"); },
            "detourer" | "visage" | "recadrer" => self.portrait(a),
            "auto_color" => self.auto_color(false), "match_color" => self.auto_color(true),
            "sync" => { self.cam_wait = false; self.sync(); } "multicam" => self.multicam(),
            "track" => { let v = self.ed.target(); let vid = v.iter().find(|i| self.ed.p.clip(**i).is_some_and(|c| c.kind != Kind::Video)).copied(); match vid { Some(t) => { let under = self.ed.video_under(); match under { Some(s) => { self.track_pick = Some((s, t)); self.say("Clique dans le lecteur sur le détail à suivre"); } None => self.say("Il faut une vidéo sous la tête de lecture") } } None => self.say("Sélectionne d'abord le texte, l'autocollant ou l'image qui doit suivre") } }
            "save_preset" => { if let Some(c) = self.ed.target().first().and_then(|i| self.ed.p.clip(*i)).cloned() { let n = format!("Réglage {}", self.prefs.presets.len() + 1); self.prefs.presets.push((n, c)); self.save_prefs(); self.say("Réglage gardé dans Ajustement > Mes réglages"); } }
            "stop_rec" => self.stop_rec(),
            "quit" => {}
            op if ops::VIDEO_OPS.iter().any(|o| o.0 == op) => {
                for i in self.ed.target() { if let Some(c) = self.ed.p.clip(i).cloned() && let Some(m) = self.ed.p.media(c.media).cloned() { match ops::video_op(op, &c, &m, self.ed.p.fps) { Some(j) => self.jobs.push(j), None => self.say("Ce traitement demande une vidéo") } } }
            }
            _ => {}
        }
    }
    pub fn pick_open(&mut self) {
        if let Some(p) = crate::plat::FileDialog::new().set_directory(ops::dir("Projets")).add_filter("Projet Bouture", &["bouture", "montaj"]).pick_file() && let Err(e) = self.open(&p.to_string_lossy()) { self.oops(e); }
    }
    fn zoom_by(&mut self, k: f64) { self.tl.zoom_req *= k; }
    pub fn analyse(&mut self, what: &str) -> bool {
        let Some((c, m)) = self.ed.target().iter().filter_map(|i| self.ed.p.clip(*i)).find_map(|c| Some((c.clone(), self.ed.p.media(c.media)?.clone()))) else { self.say("Sélectionne un clip vidéo ou audio"); return false };
        if what != "scenes" && !m.audio { self.say("Ce clip n'a pas de son"); return false; }
        self.jobs.push(match what { "scenes" => ops::scenes(&c, &m, 0.3), "silences" => ops::silences(&c, &m, -35.0, 0.5), "euh" => crate::son::hesitations(&c, &m), _ => ops::beats(&c, &m) });
        true
    }
    fn auto_color(&mut self, matching: bool) {
        let h = self.ed.head;
        let ids = self.ed.target();
        let src = |s: &Self, id: u32, t: f64| { let c = s.ed.p.clip(id)?; let m = s.ed.p.media(c.media)?; Some((m.path.clone(), c.src_t(t))) };
        let rf = if matching { let mi = self.ed.main(); let v = &self.ed.p.tracks[mi].clips; let i = v.iter().position(|c| ids.contains(&c.id)); match i.and_then(|i| i.checked_sub(1).or(Some(i + 1))).and_then(|i| v.get(i)).and_then(|c| src(self, c.id, c.dur / 2.0)) { Some(r) => Some(r), None => { self.say("Il faut un clip voisin sur la piste principale"); return; } } } else { None };
        for id in ids {
            let Some(c) = self.ed.p.clip(id) else { continue };
            let lt = (h - c.start).clamp(0.0, c.dur - 0.05);
            let lt = if h < c.start || h > c.end() { c.dur / 2.0 } else { lt };
            if let Some((p, t)) = src(self, id, lt) && let Some(v) = ops::auto_color(&p, t, rf.as_ref().map(|r| (r.0.as_str(), r.1))) {
                self.ed.begin("");
                if let Some(c) = self.ed.p.clip_mut(id) { for (k, v) in v { c.k.remove(k); c.p.insert(k.into(), v); } }
            }
        }
    }
    pub fn still(&mut self, path: Option<String>) {
        let p = path.unwrap_or_else(|| ops::fresh("Images", &format!("{} {}", self.ed.p.name, tc(self.ed.head, self.ed.p.fps).replace(':', "-")), "png"));
        let (w, h) = (self.ed.p.w as i32, self.ed.p.h as i32);
        let px = self.grab(self.ed.head, w, h);
        match export::save_image(&px, w, h, &p) { Ok(()) => self.say(format!("Image enregistrée : {p}")), Err(e) => self.oops(e) }
    }
    /// Image exacte à l'instant `t`.
    pub fn grab(&mut self, t: f64, w: i32, h: i32) -> Vec<u8> {
        let bx = std::mem::take(&mut self.gpu.boxes);
        let t = t.min((self.ed.p.dur() - 0.5 / self.ed.p.fps).max(0.0));
        self.gpu.enter();
        let mut env = Env { proj: &self.ed.p, bank: &mut self.bank, text: &mut self.tx, wait: true, tag: 1 };
        let r = self.gpu.render(&mut env, &self.ed.p.tracks, t, w, h, false);
        let px = self.gpu.read(&r);
        self.gpu.put(r); self.gpu.leave();
        self.gpu.boxes = bx;
        px
    }
    pub fn voice_over(&mut self) {
        if self.rec.is_some() { self.stop_rec(); return; }
        match Recorder::start(self.ed.head) { Ok(r) => { self.rec = Some(r); if self.ed.p.dur() > self.ed.head { self.player.play(&self.ed.p, self.ed.head, 1.0); } } Err(e) => self.oops(format!("Micro indisponible : {e}")) }
    }
    pub fn stop_rec(&mut self) {
        if let Some(r) = self.rec.take() { self.player.stop(); let at = r.t0; let p = ops::fresh("Enregistrements", "Voix off", "wav"); match r.finish(&p) { Ok(()) => self.import(vec![p], Some((at, true))), Err(e) => self.oops(e.to_string()) } }
        if let Some(c) = self.cap.take() { match c.finish() { Ok((p, at)) => self.import(vec![p], Some((at, false))), Err(e) => self.oops(e) } }
    }

    /// Travaux d'image faits sur place : silhouette, visages, recadrage.
    fn portrait(&mut self, what: &str) {
        let v: Vec<_> = self.ed.target().iter().filter_map(|i| self.ed.p.clip(*i)).filter(|c| matches!(c.kind, Kind::Video | Kind::Image)).filter_map(|c| Some((c.clone(), self.ed.p.media(c.media)?.clone()))).collect();
        if v.is_empty() { self.say("Sélectionne une vidéo ou une image"); return; }
        for (c, m) in v {
            if what == "recadrer" && m.kind != Kind::Video { self.say("Le recadrage automatique suit une vidéo"); continue; }
            self.jobs.push(match what { "detourer" => crate::ia::cutout(&c, &m), "visage" => crate::ia::faces(&c, &m), _ => crate::ia::reframe(&c, &m) });
        }
    }
    /// Pose les images clés qui gardent le sujet dans le cadre.
    fn reframe(&mut self, id: u32, v: &[(f64, f32, f32)]) {
        let (pw, ph) = (self.ed.p.w as f32, self.ed.p.h as f32);
        let Some(c) = self.ed.p.clip(id).cloned() else { return };
        let Some((w, h)) = self.ed.p.media(c.media).map(|m| (m.w.max(1) as f32, m.h.max(1) as f32)) else { return };
        if v.is_empty() { self.say("Aucun sujet trouvé à suivre"); return; }
        let k = (pw / w).min(ph / h);
        let fill = (pw / (w * k)).max(ph / (h * k));
        let sc = if fill < 1.02 { 1.25 } else { fill };
        let (iw, ih) = (w * k * sc / pw, h * k * sc / ph);
        let at = |s: f64| { let i = v.partition_point(|p| p.0 < s); if i == 0 { (v[0].1, v[0].2) } else if i == v.len() { (v[i - 1].1, v[i - 1].2) } else { let (a, b) = (v[i - 1], v[i]); let r = ((s - a.0) / (b.0 - a.0).max(1e-6)) as f32; (a.1 + (b.1 - a.1) * r, a.2 + (b.2 - a.2) * r) } };
        let (mut xs, mut ys) = (vec![], vec![]);
        let n = (c.dur / 0.2).ceil() as usize;
        for i in 0..=n {
            let t = (i as f64 * 0.2).min(c.dur);
            let (cx, cy) = at(c.src_t(t));
            xs.push((t, (-(cx - 0.5) * 2.0 * iw).clamp(-(iw - 1.0).max(0.0), (iw - 1.0).max(0.0))));
            ys.push((t, ((cy - 0.42) * 2.0 * ih).clamp(-(ih - 1.0).max(0.0), (ih - 1.0).max(0.0))));
        }
        self.ed.begin("");
        if let Some(c) = self.ed.p.clip_mut(id) {
            c.k.remove("scale"); c.p.insert("scale".into(), sc);
            for (id, v) in [("x", xs), ("y", ys)] {
                let v = simplify(&v, 0.012);
                c.k.remove(id);
                if v.iter().all(|p| (p.1 - v[0].1).abs() < 0.012) { c.p.insert(id.into(), v[0].1); }
                else { c.k.insert(id.into(), v.iter().map(|p| crate::model::Key { t: p.0, v: p.1, e: Ease::Linear }).collect()); }
            }
        }
        self.say("Sujet gardé dans le cadre");
    }
    // ---------- fin des tâches ----------
    fn finish(&mut self, d: Done) {
        match d {
            Done::Replace { clip, path, inp } => match crate::media::probe(&path) {
                Ok(m) => {
                    self.ed.begin("");
                    let id = self.ed.add_media_item(m);
                    let au = self.ed.p.media(id).is_some_and(|m| m.kind == Kind::Audio);
                    if let Some(c) = self.ed.p.clip(clip).cloned() {
                        if au && c.kind == Kind::Video {
                            // on garde l'image, le nouveau son passe sur une piste audio
                            let nid = self.ed.p.nid();
                            let mut n = Clip::new(nid, Kind::Audio, c.start, c.dur);
                            n.media = id; n.inp = inp; n.speed = c.speed; n.curve = c.curve.clone(); n.name = c.name.clone();
                            for k in ["vol", "fadein", "fadeout"] { if let Some(v) = c.p.get(k) { n.p.insert(k.into(), *v); } if let Some(v) = c.k.get(k) { n.k.insert(k.into(), v.clone()); } }
                            if let Some(c) = self.ed.p.clip_mut(clip) { c.muted = true; }
                            self.ed.place(n);
                        } else if let Some(c) = self.ed.p.clip_mut(clip) { c.media = id; c.inp = inp; }
                    }
                    self.say("Traitement terminé");
                }
                Err(e) => self.oops(e),
            },
            Done::Add { path, at } => self.import(vec![path], Some((at, true))),
            Done::Proxy(s, p) => { self.light.insert(s, p); }
            Done::Scenes(id, v) => {
                let n = self.ed.depth();
                let ts: Vec<f64> = self.ed.p.clip(id).map(|c| v.iter().map(|s| c.start + (s - c.inp) / c.avg_speed()).collect()).unwrap_or_default();
                let (mut cur, mut k) = (id, 0);
                for t in ts { self.ed.begin(""); if let Some(r) = self.ed.split_one(cur, t) { cur = r; k += 1; } }
                if k > 0 { self.ed.squash(n); }
                self.say(if k == 0 { "Aucun changement de plan trouvé".into() } else { format!("{k} coupe(s) aux changements de plan") });
            }
            Done::Silences(id, v, mot) => {
                let n = self.ed.depth();
                let Some(c) = self.ed.p.clip(id).cloned() else { return };
                let mut tot = 0.0;
                for (a, b) in v.iter().rev() {
                    let (x, y) = (c.start + (a - c.inp) / c.avg_speed(), c.start + (b - c.inp) / c.avg_speed());
                    self.ed.cut_range(x.max(c.start), y.min(c.end()), None); tot += y - x;
                }
                self.ed.squash(n);
                self.say(if v.is_empty() { format!("Aucun{} {mot} à retirer", if mot == "silence" { "" } else { "e" }) } else { format!("{} {mot}{} en moins, {tot:.1} s gagnées", v.len(), if v.len() > 1 { "s" } else { "" }) });
            }
            Done::Sync(ids, w) => { for (i, v) in w { self.bank.waves.insert(i, v); } let old = std::mem::replace(&mut self.ed.sel, ids.into_iter().collect()); if self.cam_wait { self.multicam(); } else { self.sync(); } if !old.is_empty() { self.ed.sel = old; } }
            Done::Beats(id, v) => { let n = v.len(); self.ed.begin(""); if let Some(c) = self.ed.p.clip_mut(id) { c.beats = v; } self.say(format!("{n} battements repérés")); }
            Done::Captions(v) => { let s = self.cap_opts.3; let n = self.ed.add_captions(v, s); self.tab = Tab::Caps; self.say(format!("{n} sous-titres créés")); }
            Done::Track(id, v) => {
                self.ed.begin("");
                let bx = self.track_base;
                if let Some(c) = self.ed.p.clip_mut(id) {
                    let (sx, sy) = bx;
                    let st = c.start;
                    let (x0, y0) = (c.v("x", v[0].0 - st), c.v("y", v[0].0 - st));
                    let (kx, ky): (Vec<_>, Vec<_>) = v.iter().step_by(2).filter(|p| p.0 >= c.start && p.0 <= c.end()).map(|p| (crate::model::Key { t: p.0 - st, v: x0 + (p.1 - v[0].1) * 2.0 * sx, e: Ease::Linear }, crate::model::Key { t: p.0 - st, v: y0 - (p.2 - v[0].2) * 2.0 * sy, e: Ease::Linear })).unzip();
                    c.k.insert("x".into(), kx); c.k.insert("y".into(), ky);
                }
                self.say(format!("Suivi posé ({} positions)", v.len() / 2));
            }
            Done::Matte(id, s) => {
                self.ed.begin("");
                if let Some(c) = self.ed.p.clip_mut(id) {
                    c.set_str("matte", &s);
                    if !["cut", "bokeh", "bgdim", "bggray", "rl"].iter().any(|k| c.v(k, 0.0) > 0.0 || c.k.contains_key(*k)) { c.p.insert("cut".into(), 1.0); }
                }
                self.say("Personne détourée");
            }
            Done::Faces(id, s, n) => {
                if n > 0 { self.ed.begin(""); if let Some(c) = self.ed.p.clip_mut(id) { c.set_str("faces", &s); } }
                self.say(match n { 0 => "Aucun visage trouvé dans ce clip".into(), 1 => "Visage repéré : règle-le dans Visage".into(), n => format!("{n} visages repérés : règle-les dans Visage") });
            }
            Done::Reframe(id, v) => self.reframe(id, &v),
            Done::File(p) => { self.exported = Some(p.clone()); self.say(format!("Fichier prêt : {p}")); }
            Done::Note(s) => { self.say(s); if self.tab == Tab::Caps { self.start_captions(); } }
        }
    }
    pub fn start_captions(&mut self) {
        let (l, m, per, _) = self.cap_opts.clone();
        if !ops::model_ok(&m) { return; }
        if !self.ed.p.media.iter().any(|m| m.audio) { self.say("Aucun son à transcrire"); return; }
        let (a, b) = self.ed.p.range.unwrap_or((0.0, self.ed.p.dur()));
        self.jobs.push(ops::captions(&self.ed.p, a, b, &l, &m, per));
    }
    pub fn start_export(&mut self) {
        let mut s = self.set.clone();
        if s.path.is_empty() { s.path = ops::fresh("Exports", &self.ed.p.name, &s.ext); }
        if matches!(s.codec.as_str(), "mp3" | "wav" | "aac" | "flac") { let (a, b) = s.range.unwrap_or((0.0, self.ed.p.dur())); self.jobs.push(ops::audio_file(&self.ed.p, a, b, s.path, &s.codec, s.akbps)); self.dlg = Dlg::None; return; }
        if s.srt { let _ = std::fs::write(std::path::Path::new(&s.path).with_extension("srt"), edit::write_srt(&self.ed.captions())); }
        self.exported = None;
        self.player.stop();
        self.queue.push_back((self.ed.p.clone(), s));
    }

    // ---------- par image ----------
    /// Prépare les copies légères des vidéos au-dessus du 1080p.
    fn lighten(&mut self) {
        if !self.prefs.proxies { return; }
        for m in &mut self.ed.p.media {
            if m.kind != Kind::Video || m.w.min(m.h) <= 1080 { continue; }
            if !self.light.contains_key(&m.path) {
                self.light.insert(m.path.clone(), String::new());
                let Ok(f) = std::fs::metadata(&m.path) else { continue };
                let at = f.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                let k = m.path.bytes().fold(f.len() ^ at.rotate_left(32), |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
                let d = home().join("apercu"); let _ = std::fs::create_dir_all(&d);
                let out = d.join(format!("{k:016x}.mp4"));
                if out.exists() { self.light.insert(m.path.clone(), out.to_string_lossy().into()); } else { self.jobs.push(ops::proxy(m.path.clone(), out, &m.name, m.dur)); }
            }
            let v = &self.light[&m.path];
            if m.proxy != *v { m.proxy = v.clone(); self.view_key = 0; }
        }
    }
    pub fn tick(&mut self, ctx: &Context) {
        // bibliothèque
        while let Ok((r, place)) = self.import.try_recv() {
            self.importing = self.importing.saturating_sub(1);
            match r {
                Ok(m) => { self.ed.begin("import"); let id = self.ed.add_media_item(m); if let Some((t, over)) = place { self.ed.add_clip(id, t, over, None); self.tl.fit_once(); } }
                Err(e) => self.oops(e),
            }
        }
        if self.bank.poll() { ctx.request_repaint(); self.view_key = 0; }
        for m in self.ed.p.media.clone().iter() { self.bank.want_thumbs(m); self.bank.want_wave(m); }
        // tâches
        let mut i = 0;
        while i < self.jobs.len() {
            match self.jobs[i].rx.try_recv() {
                Ok(r) => { let j = self.jobs.remove(i); match r { Ok(d) => self.finish(d), Err(e) => self.oops(format!("{} : {e}", j.label)) } }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => { let j = self.jobs.remove(i); self.oops(format!("{} : arrêt inattendu", j.label)); }
                _ => i += 1,
            }
        }
        if self.cap.as_mut().is_some_and(|c| c.dead()) { self.act("stop_rec"); }
        if !self.jobs.is_empty() || self.importing > 0 || self.rec.is_some() || self.cap.is_some() { ctx.request_repaint_after(Duration::from_millis(120)); }
        if self.bank.busy() { ctx.request_repaint_after(Duration::from_millis(800)); }
        self.lighten();
        // Claude
        while let Some(rq) = self.link.next() { cmd::handle(self, rq); ctx.request_repaint(); }
        // export
        if self.export.is_none() && let Some((p, s)) = self.queue.pop_front() { match Export::start(&p, &s) { Ok(e) => { self.bank.clear(); self.export = Some(e); } Err(e) => { self.end_export(Err(e)); } } }
        if let Some(e) = &mut self.export {
            let r = e.step(&mut self.gpu, &mut self.tx, 60);
            match r { Step::Working => {} Step::Done(p) => { self.export = None; self.bank.clear(); self.end_export(Ok(p)); } Step::Failed(m) => { self.export = None; self.bank.clear(); self.end_export(Err(m)); } }
            ctx.request_repaint();
            if self.export.is_some() { return; }
        }
        // lecture
        if self.player.playing() {
            let t = self.player.time();
            let end = if self.looping { self.ed.p.range.map_or(self.ed.p.dur(), |r| r.1) } else { self.ed.p.dur() };
            if self.rec.is_none() && (t >= end || (t <= 0.0 && self.shuttle < 0.0)) {
                if self.looping && self.shuttle > 0.0 { let s = self.ed.p.range.map_or(0.0, |r| r.0); self.ed.head = s; self.player.play(&self.ed.p, s, 1.0); } else { self.player.stop(); self.ed.head = t.clamp(0.0, end); self.shuttle = 0.0; }
            } else { self.ed.head = t.max(0.0); }
            let s = audio::signature(&self.ed.p);
            if s != self.sig { if self.sig_at.elapsed() > Duration::from_millis(250) { self.sig = s; if self.rec.is_none() { self.player.play(&self.ed.p, self.ed.head, self.shuttle.max(1.0)); } } } else { self.sig_at = Instant::now(); }
            ctx.request_repaint();
        }
        self.ed.head = self.ed.head.clamp(0.0, self.ed.p.dur().max(0.0));
        self.autosave();
    }
    fn end_export(&mut self, r: Result<String, String>) {
        for (left, w, s) in std::mem::take(&mut self.waiters) { if left > 1 { self.waiters.push((left - 1, w, s)); continue; } w.send(match &r { Ok(p) => format!("{s}export terminé : {p}"), Err(e) => format!("{s}export échoué : {e}") }); }
        match r { Ok(p) => { self.say("Export terminé"); self.exported = Some(p); } Err(e) => { self.oops(format!("Export : {e}")); } }
    }
    /// Rend l'aperçu si quelque chose a changé.
    pub fn preview(&mut self, frame: &mut eframe::Frame, avail: Vec2) {
        let (pw, ph) = (self.ed.p.w as f32, self.ed.p.h as f32);
        let k = (self.prefs.quality as f32 / pw.min(ph)).min((avail.x.max(avail.y) * 1.3 / pw.max(ph)).max(0.15)).min(1.0);
        let q = |v: f32| ((v * k / 8.0).round() as i32 * 8).max(16);
        let (w, h) = (q(pw), q(ph));
        let t = self.hover_t.filter(|_| self.axis && !self.player.playing()).unwrap_or(self.ed.head).min((self.ed.p.dur() - 0.001).max(0.0));
        let key = hash(&[self.ed.rev, t.to_bits(), w as u64, h as u64, self.prefs.proxies as u64]);
        if key == self.view_key && self.view.is_some() { return; }
        self.bank.waiting = false;
        self.bank.proxies = self.prefs.proxies;
        self.gpu.enter();
        let mut env = Env { proj: &self.ed.p, bank: &mut self.bank, text: &mut self.tx, wait: false, tag: 0 };
        let r = self.gpu.render(&mut env, &self.ed.p.tracks, t, w, h, false);
        if !self.sizes.contains_key(&(w, h)) { let rt = self.gpu.rt(w, h); let id = frame.register_native_glow_texture(rt.tex); self.sizes.insert((w, h), (rt, id)); }
        let (rt, id) = &self.sizes[&(w, h)];
        self.gpu.blit(r.tex, rt, [1.0, 1.0, 0.0, 0.0], 1.0, false);
        self.view = Some((*id, w, h));
        self.gpu.put(r);
        self.gpu.leave();
        self.view_key = if self.bank.waiting { 0 } else { key };
    }
    pub fn waiting(&self) -> bool { self.view_key == 0 }

    // ---------- vignettes d'effets ----------
    fn demo_px(i: usize) -> Pix {
        let (w, h) = (192u32, 108u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        let mix = |a: [f32; 3], b: [f32; 3], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
        for y in 0..h { for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let mut c = if i == 0 { mix([0.22, 0.42, 0.68], [0.98, 0.72, 0.5], (v / 0.62).min(1.0).powf(1.3)) } else { mix([0.06, 0.09, 0.2], [0.5, 0.2, 0.42], (v / 0.7).min(1.0)) };
            let sun = if i == 0 { (0.68, 0.36, 0.09) } else { (0.3, 0.26, 0.07) };
            let d = (((u - sun.0) * 1.78).powi(2) + (v - sun.1).powi(2)).sqrt();
            let sc = if i == 0 { [1.0, 0.93, 0.74] } else { [0.93, 0.93, 1.0] };
            c = mix(c, sc, ((sun.2 - d) * 60.0).clamp(0.0, 1.0)); c = mix(c, sc, (0.35 * (1.0 - d / 0.4)).max(0.0));
            let hill = |f: f32, a: f32, b: f32, o: f32| b - a * ((u * f + o).sin() * 0.6 + (u * f * 2.3 + o * 1.7).sin() * 0.4);
            for (f, a, b, o, cc) in if i == 0 { [(5.0, 0.07, 0.6, 0.4, [0.36, 0.42, 0.55]), (7.0, 0.05, 0.72, 2.0, [0.2, 0.36, 0.36]), (4.0, 0.04, 0.86, 4.0, [0.1, 0.2, 0.18])] } else { [(9.0, 0.09, 0.62, 1.0, [0.2, 0.13, 0.3]), (6.0, 0.05, 0.76, 3.0, [0.11, 0.09, 0.2]), (3.0, 0.03, 0.88, 0.0, [0.04, 0.04, 0.1])] } { if v > hill(f, a, b, o) { c = cc; } }
            let p = ((y * w + x) * 4) as usize;
            for k in 0..3 { px[p + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8; }
            px[p + 3] = 255;
        } }
        Pix { w, h, px, key: 9_000_000 + i as u64 }
    }
    fn demos(&mut self) {
        if self.demo.is_some() { return; }
        let mk = |g: &mut Gpu, i: usize| { let t = g.upload((250, i as u64), &Self::demo_px(i)); let r = g.rt(192, 108); g.blit(t, &r, [1.0, 1.0, 0.0, 0.0], 1.0, false); r };
        self.demo = Some([mk(&mut self.gpu, 0), mk(&mut self.gpu, 1)]);
    }
    /// Vignette d'un élément de la bibliothèque. `kind` : fx, filter, trans, text (style), anim, sticker, tpl, cap.
    pub fn look(&mut self, frame: &mut eframe::Frame, kind: &str, id: &str, hover: bool) -> Option<TextureId> {
        let k = format!("{kind}:{id}");
        let anim = hover && !matches!(kind, "filter" | "sticker" | "text");
        let ph = if anim { (self.t0.elapsed().as_secs_f64() / 1.4).fract() } else { match kind { "trans" => 0.45, "anim" => 0.35, _ => 0.5 } };
        let key = (ph * 1e6) as u64;
        if let Some(l) = self.looks.get(&k) && l.key == key { return Some(l.id); }
        if !self.looks.contains_key(&k) && self.compiled >= 3 { return None; }
        let (w, h) = if kind == "sticker" { (64, 64) } else if kind == "text" || kind == "tpl" || kind == "cap" { (192, 108) } else { (160, 90) };
        self.gpu.enter();
        self.demos();
        let d = self.demo.as_ref().unwrap();
        let (a, b) = (d[0].tex, d[1].tex);
        let fresh = !self.looks.contains_key(&k);
        let r = match kind {
            "fx" => { self.gpu.compile_fx(id); self.gpu.fx_pass(id, a, w, h, (ph * 1.4 + if anim { 0.0 } else { 0.35 }) as f32, 1.0, 1.0, 0.5) }
            "filter" => Some(self.gpu.filter_thumb(id, a, w, h)),
            "trans" => effects::trans(id).filter(|i| self.gpu.compile_trans(*i)).map(|i| self.gpu.trans_pass(i, a, b, w, h, ph as f32)),
            _ => {
                let mut c = Clip::new(1, Kind::Text, 0.0, 2.0);
                let mut t = 1.0;
                match kind {
                    "sticker" => { c.set_str("text", id); c.p.insert("size".into(), 40.0); }
                    "text" => { c.set_str("text", "Aa"); edit::apply_style(&mut c, id); c.p.insert("size".into(), 28.0); }
                    "tpl" => { let i: usize = id.parse().unwrap_or(0); self.template(&mut c, i); let s = c.v("size", 0.0); c.p.insert("size".into(), (s * 1.6).min(22.0)); c.p.insert("x".into(), 0.0); c.p.insert("y".into(), 0.0); if anim { t = ph * 2.0; } }
                    "cap" => { let i: usize = id.parse().unwrap_or(0); c.set_str("text", "Un exemple ici"); c.set_str("words", "0.0-0.6 Un|0.6-1.4 exemple|1.4-2.0 ici"); edit::caption_style(&mut c, i); c.p.insert("size".into(), 14.0); c.p.insert("y".into(), 0.0); if anim { t = ph * 2.0; } }
                    _ => {
                        c.set_str("text", "Aa"); c.p.insert("size".into(), 30.0); c.p.insert("in_dur".into(), 1.0); c.p.insert("combo_dur".into(), 1.4);
                        let (side, i) = id.split_once('/').unwrap_or(("in", id));
                        c.set_str(side, i); if side == "out" { c.p.insert("out_dur".into(), 1.0); }
                        t = match side { "in" => ph * 1.3, "out" => 1.0 + ph, _ => ph * 1.4 };
                        if !anim { t = match side { "in" => 0.45, "out" => 1.5, _ => 0.35 }; }
                    }
                }
                let bx = std::mem::take(&mut self.gpu.boxes);
                let pr = Project { w: w as u32 * 6, h: h as u32 * 6, bg: "#29292f".into(), ..Project::default() };
                let tr = vec![Track { id: 1, kind: TrackKind::Text, clips: vec![c], mute: false, lock: false, hide: false }];
                let mut env = Env { proj: &pr, bank: &mut self.bank, text: &mut self.tx, wait: false, tag: 240 };
                let r = self.gpu.render(&mut env, &tr, t.min(1.99), w, h, false);
                self.gpu.boxes = bx;
                Some(r)
            }
        };
        if fresh { self.compiled += if matches!(kind, "fx" | "trans") { 2 } else { 1 }; }
        if let Some(r) = r {
            if fresh { let rt = self.gpu.rt(w, h); let id = frame.register_native_glow_texture(rt.tex); self.looks.insert(k.clone(), Look { rt, id, key }); }
            let l = self.looks.get_mut(&k).unwrap();
            self.gpu.blit(r.tex, &l.rt, [1.0, 1.0, 0.0, 0.0], 1.0, false);
            l.key = key;
            self.gpu.put(r);
        }
        self.gpu.leave();
        self.looks.get(&k).map(|l| l.id)
    }
    pub fn template(&self, c: &mut Clip, i: usize) {
        let t = &effects::TEXT_TEMPLATES[i.min(effects::TEXT_TEMPLATES.len() - 1)];
        c.set_str("text", t.1); edit::apply_style(c, t.2);
        for (k, v) in [("in", t.3), ("out", t.4), ("combo", t.5)] { c.set_str(k, v); }
        edit::apply_kv(c, t.6);
    }
    /// Pose un élément de bibliothèque à `t`.
    pub fn drop(&mut self, d: Drag, t: f64, track: Option<usize>, over: bool) {
        match d {
            Drag::Media(m, part) => { let first = self.ed.p.dur() == 0.0; if let Some(id) = self.ed.add_clip(m, t, over, part) && over && let Some(i) = track { let _ = i; self.ed.move_to(id, track, t, ""); } if first { self.fit = true; } }
            Drag::Fx(k) => { self.ed.add_effect(Kind::Fx, &k, t, 3.0); }
            Drag::Filter(k) => { self.ed.add_effect(Kind::Filter, &k, t, 3.0); }
            Drag::Adjust => { self.ed.add_effect(Kind::Adjust, "", t, 3.0); self.insp = Insp::Color; }
            Drag::Trans(k) => self.put_trans(&k, t),
            Drag::Text(s, st) => { self.ed.add_text(&s, t, 3.0, &st); self.insp = Insp::Text; }
            Drag::Template(i) => { let id = self.ed.add_text("", t, 3.0, ""); let mut c = self.ed.p.clip(id).unwrap().clone(); self.template(&mut c, i); *self.ed.p.clip_mut(id).unwrap() = c; self.insp = Insp::Text; }
            Drag::Sticker(s) => { let id = self.ed.add_text(&s, t, 3.0, ""); if let Some(c) = self.ed.p.clip_mut(id) { c.p.insert("size".into(), 18.0); c.set_str("sticker", "1"); } self.insp = Insp::Video; }
        }
    }
    /// Transition sur la coupe la plus proche de `t`.
    pub fn put_trans(&mut self, k: &str, t: f64) {
        let id = self.ed.p.tracks.iter().filter(|t| t.kind != TrackKind::Audio).flat_map(|tr| tr.clips.windows(2)).filter(|w| (w[1].start - w[0].end()).abs() < 0.05 && w[0].visual() && w[1].visual()).min_by(|a, b| (a[0].end() - t).abs().total_cmp(&(b[0].end() - t).abs())).map(|w| w[0].id);
        let d = self.sub.get("trans_dur").and_then(|s| s.parse().ok()).unwrap_or(0.6);
        match id { Some(i) if self.ed.set_trans(i, Some((k, d))) => { self.trans_sel = Some(i); self.ed.sel.clear(); } _ => self.say("Une transition se pose entre deux clips collés") }
    }

    // ---------- raccourcis ----------
    fn keys(&mut self, ctx: &Context) {
        if self.dlg != Dlg::None { return; }
        let typing = ctx.egui_wants_keyboard_input();
        let ev: Vec<Event> = ctx.input(|i| i.events.clone());
        for e in ev {
            match e {
                Event::Copy if !typing => self.act("copy"), Event::Cut if !typing => self.act("cut"), Event::Paste(_) if !typing => { let sh = ctx.input(|i| i.modifiers.shift); self.act(if sh { "paste_attrs" } else { "paste" }); }
                Event::Key { key, pressed: true, modifiers: m, physical_key, .. } => {
                    let (c, s, a) = (m.command, m.shift, m.alt);
                    use egui::Key as K;
                    let always = match (key, c, s, a) { (K::S, true, false, _) => "save", (K::E, true, false, _) => "export", (K::I, true, false, _) => "import", (K::N, true, false, _) => "new", (K::O, true, false, _) => "open", _ => "" };
                    if !always.is_empty() { self.act(always); continue; }
                    if typing { continue; }
                    if !c && !s && !a && let Some(n) = crate::cam::digit(key) && !self.cams(self.ed.head).is_empty() { let t = self.ed.head; self.cam(n, t); continue; }
                    let act = match (key, c, s, a) {
                        (K::Space, ..) => "play", (K::Delete | K::Backspace, ..) => "delete", (K::Escape, ..) if Popup::is_any_open(ctx) => continue, (K::Escape, ..) if self.full => { self.full = false; continue; } (K::Escape, ..) if !self.ks.sel.is_empty() => { self.ks.sel.clear(); continue; } (K::Escape, ..) => "none",
                        (K::Z, true, false, _) => "undo", (K::Z, true, true, _) | (K::Y, true, ..) => "redo",
                        (K::B, true, false, _) => "split", (K::B, true, true, _) => "split_all", (K::B, false, false, false) => "blade", (K::B, false, true, _) => "speed",
                        (K::A, true, ..) => "all", (K::A, false, ..) => "select_tool", (K::V, false, ..) => "toggle_off",
                        (K::OpenBracket, ..) => "sel_left", (K::CloseBracket, ..) => "sel_right",
                        (K::P, false, ..) => "magnet", (K::N, false, ..) => "snap", (K::Backtick, ..) => "link", (K::S, false, ..) => "axis", (K::S, true, true, _) => "detach",
                        (K::Plus | K::Equals, true, ..) => "zoom+", (K::Minus, true, ..) => "zoom-", (K::Z, false, true, false) => "fit",
                        (K::Plus | K::Equals, false, true, true) => "vzoom+", (K::Minus, false, true, true) => "vzoom-", (K::Z, false, true, true) => "vzoom0",
                        (K::M, false, false, false) => "mark", (K::M, false, false, true) => "mark_color", (K::M, false, true, false) => "mark_next", (K::M, false, true, true) => "mark_prev",
                        (K::ArrowLeft, _, false, _) => "frame-", (K::ArrowRight, _, false, _) => "frame+", (K::ArrowLeft, ..) => "frames-", (K::ArrowRight, ..) => "frames+", (K::ArrowUp, ..) => "cut_prev", (K::ArrowDown, ..) => "cut_next",
                        (K::J, false, ..) => "shuttle-", (K::K, false, false, false) => "stop", (K::L, false, ..) => "shuttle+", (K::K, false, true, true) => "key",
                        (K::Q, false, ..) => "cut_left", (K::W, false, ..) => "cut_right", (K::Home, ..) => "home", (K::End, ..) => "end",
                        (K::I, false, ..) => "in", (K::O, false, ..) => "out", (K::X, false, true, false) => "range_clip", (K::X, false, false, true) => "range_none",
                        (K::G, true, false, _) => "group", (K::G, true, true, _) => "ungroup", (K::G, false, false, false) => "graph", (K::Comma, false, ..) => "key_prev", (K::Period, false, ..) => "key_next", (K::G, false, false, true) => "compound", (K::G, false, true, true) => "uncompound",
                        (K::R, true, false, false) => "speed", (K::R, true, false, true) => "guides", (K::Period, true, ..) => "vol+", (K::Comma, true, ..) => "vol-", (K::Semicolon, true, ..) => "grid",
                        (K::C, true, true, _) => "copy_attrs", (K::V, true, true, _) => "paste_attrs", (K::D, true, ..) => "dup", (K::F, true, true, _) => "full", (K::Tab, ..) => "tab", (K::F, false, false, false) => "freeze",
                        (K::Q, true, ..) => { ctx.send_viewport_cmd(ViewportCommand::Close); "" }
                        _ => "",
                    };
                    let _ = physical_key;
                    if !act.is_empty() { self.act(act); }
                }
                _ => {}
            }
        }
        let drops: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| Some(f.path().to_string_lossy().into_owned())).collect());
        if !drops.is_empty() {
            if let Some(p) = drops.iter().find(|p| p.ends_with(".bouture") || p.ends_with(".montaj")) { let p = p.clone(); if let Err(e) = self.open(&p) { self.oops(e); } } else { let t = self.tl.drop_time(ctx); self.import(drops, t.map(|t| (t, false))); }
        }
    }

    fn topbar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.add_space(6.0);
            sign(ui, 20.0, ACC); ui.add_space(-2.0);
            ui.label(semi("Bouture", 14.0));
            ui.menu_button("Menu", |ui| {
                ui.set_min_width(230.0);
                for (a, t, k) in [("new", "Nouveau projet", "Ctrl+N"), ("open", "Ouvrir…", "Ctrl+O"), ("save", "Enregistrer", "Ctrl+S"), ("save_as", "Enregistrer sous…", ""), ("", "", ""), ("import", "Importer des médias…", "Ctrl+I"), ("export", "Exporter…", "Ctrl+E"), ("still", "Enregistrer l'image affichée", ""), ("", "", ""), ("undo", "Annuler", "Ctrl+Z"), ("redo", "Rétablir", "Ctrl+Maj+Z"), ("keys", "Raccourcis clavier", "")] {
                    if a.is_empty() { ui.separator(); continue; }
                    if ui.add(Button::new(t).shortcut_text(k).fill(Color32::TRANSPARENT).min_size(vec2(220.0, 24.0))).clicked() { self.act(a); ui.close(); }
                }
                let rec = self.prefs.recent.clone();
                if !rec.is_empty() { ui.separator(); ui.label(dim("Récents")); }
                for p in rec { let n = std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(); if ui.add(Button::new(n).fill(Color32::TRANSPARENT).min_size(vec2(220.0, 24.0))).on_hover_text(&p).clicked() { if let Err(e) = self.open(&p) { self.oops(e); } ui.close(); } }
            });
            let st = if self.ed.path.is_empty() { "non enregistré".into() } else if self.ed.dirty { "modifié".to_string() } else { "enregistré".into() };
            ui.label(dim(st));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                if itb(ui, ic::UPLOAD, "Exporter", true).clicked() { self.act("export"); }
                if ib(ui, ic::KEYBOARD, "Raccourcis clavier", false).clicked() { self.act("keys"); }
                self.link.badge(ui, &mut self.toast);
                let mid = ui.max_rect().center();
                ui.painter().text(mid, Align2::CENTER_CENTER, &self.ed.p.name, FontId::new(13.0, FontFamily::Name("semi".into())), TEXT);
            });
        });
    }
    fn toasts(&mut self, ctx: &Context) {
        if let Some((s, t, bad)) = &self.toast {
            let life = if *bad { 7.0 } else { 3.2 };
            if t.elapsed().as_secs_f32() > life { self.toast = None; } else {
                Area::new(Id::new("toast")).anchor(Align2::CENTER_TOP, vec2(0.0, 48.0)).order(Order::Tooltip).interactable(false).show(ctx, |ui| {
                    Frame::new().fill(Color32::from_rgb(56, 60, 56)).corner_radius(6.0).inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| { ui.horizontal(|ui| { if *bad { ui.label(RichText::new(ic::TRIANGLE_ALERT).font(icf(14.0)).color(RED)); } ui.add(Label::new(s).wrap_mode(TextWrapMode::Extend)); }); });
                });
                ctx.request_repaint_after(Duration::from_millis(300));
            }
        }
        if !self.jobs.is_empty() || self.importing > 0 {
            egui::Window::new("jobs").title_bar(false).resizable(false).anchor(Align2::RIGHT_BOTTOM, vec2(-14.0, -14.0)).show(ctx, |ui| {
                ui.set_width(260.0);
                if self.importing > 0 { ui.label(format!("Lecture de {} fichier(s)…", self.importing)); }
                for j in &self.jobs { ui.horizontal(|ui| { ui.vertical(|ui| { ui.set_width(220.0); ui.label(&j.label); ui.add(ProgressBar::new(j.progress()).desired_height(5.0).fill(ACC)); }); if ib(ui, ic::X, "Annuler", false).clicked() { j.ctl.cancel(); } }); }
            });
        }
    }
}
impl App {
    /// Gestes demandés par commande (`clic`, `tire`, `touche`, `tape`) : un événement par image, comme une vraie souris.
    pub fn gesture(&mut self, k: &str, v: &[String]) -> Result<(), String> {
        let ppp = self.ctx.pixels_per_point(); // coordonnées en pixels de l'image de « voir ecran »
        let xy = |s: &str| -> Option<Pos2> { let (x, y) = s.split_once(',')?; Some(pos2(x.parse::<f32>().ok()? / ppp, y.parse::<f32>().ok()? / ppp)) };
        let md = |s: &str| Modifiers { alt: s.contains("alt"), ctrl: s.contains("ctrl"), shift: s.contains("maj") || s.contains("shift"), mac_cmd: false, command: s.contains("ctrl") };
        let o = v.iter().filter(|x| xy(x).is_none()).cloned().collect::<Vec<_>>().join(" ");
        let m = md(&o); let q = &mut self.fake;
        match k {
            "clic" | "tire" => {
                let p: Vec<Pos2> = v.iter().filter_map(|x| xy(x)).collect(); let Some(&a) = p.first() else { return Err("coordonnées attendues : x,y".into()) };
                let b = if o.contains("droit") { PointerButton::Secondary } else { PointerButton::Primary };
                let btn = |p, on| Event::PointerButton { pos: p, button: b, pressed: on, modifiers: m };
                q.push_back((m, Event::PointerMoved(a))); q.push_back((m, Event::PointerMoved(a)));
                for _ in 0..if o.contains("double") { 2 } else { 1 } {
                    q.push_back((m, btn(a, true)));
                    for w in p.windows(2) { for i in 1..=8 { q.push_back((m, Event::PointerMoved(w[0].lerp(w[1], i as f32 / 8.0)))); } }
                    if p.len() > 1 { q.push_back((m, Event::PointerMoved(p[p.len() - 1]))); }
                    q.push_back((m, btn(p[p.len() - 1], false)));
                }
            }
            "survol" => { for p in v.iter().filter_map(|x| xy(x)) { q.push_back((m, Event::PointerMoved(p))); q.push_back((m, Event::PointerMoved(p))); } }
            "molette" => { let Some(p) = v.first().and_then(|x| xy(x)) else { return Err("molette x,y pas [ctrl]".into()) }; let n: f32 = v.get(1).and_then(|x| x.parse().ok()).unwrap_or(1.0); q.push_back((m, Event::PointerMoved(p))); q.push_back((m, Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, n), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: m })); }
            "touche" => { for s in v { let m = md(&s.to_lowercase()); let n = s.rsplit('+').next().unwrap_or(""); let Some(key) = egui::Key::from_name(n).or_else(|| egui::Key::from_name(&n.to_uppercase())) else { return Err(format!("touche « {n} » inconnue")) };
                match (m.ctrl, key) { (true, egui::Key::C) => q.push_back((m, Event::Copy)), (true, egui::Key::X) => q.push_back((m, Event::Cut)), (true, egui::Key::V) if !m.shift && !m.alt => q.push_back((m, Event::Paste(String::new()))), _ => for on in [true, false] { q.push_back((m, Event::Key { key, physical_key: None, pressed: on, repeat: false, modifiers: m })); } } } }
            _ => q.push_back((m, Event::Text(v.join(" ")))),
        }
        q.push_back((Modifiers::NONE, Event::ModifiersChanged(Modifiers::NONE)));
        self.ctx.request_repaint(); Ok(())
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, r: &mut RawInput) {
        // un geste par image dessinée : fenêtre cachée, egui empile les entrées sans les lire
        if self.fed && let Some((m, e)) = self.fake.pop_front() { self.fed = false; r.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerGone)); r.events.push(Event::ModifiersChanged(m)); r.focused = true; r.events.push(e); ctx.request_repaint(); }
    }
    fn logic(&mut self, ctx: &Context, _f: &mut eframe::Frame) {
        self.compiled = 0;
        self.tick(ctx);
        self.link.live(ctx);
        if !self.fed || !self.fake.is_empty() { let v = ctx.input(|i| i.viewport().visible()); if v == Some(false) { ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(|_| {}))); } ctx.request_repaint(); }
        if ctx.input(|i| i.viewport().close_requested()) && !self.close_ok && self.ed.dirty && self.ed.p.dur() > 0.0 { ctx.send_viewport_cmd(ViewportCommand::CancelClose); self.dlg = Dlg::Sure("quit".into()); }
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.fed = true;
        let ctx = ui.ctx().clone();
        self.keys(&ctx);
        if self.titled != self.ed.p.name { self.titled = self.ed.p.name.clone(); ctx.send_viewport_cmd(ViewportCommand::Title(format!("{} – Bouture", self.titled))); }
        let pf = Frame::new().fill(PANEL).inner_margin(Margin::same(8));
        let gap = |f: Frame| f.stroke(Stroke::new(1.5, GAP)).corner_radius(6.0);
        if self.full {
            CentralPanel::default().frame(Frame::new().fill(Color32::BLACK)).show(ui, |ui| self.viewer(ui, frame));
        } else {
            Panel::top("top").exact_size(40.0).frame(Frame::new().fill(GAP)).show_separator_line(false).show(ui, |ui| self.topbar(ui));
            let hh = ui.available_height();
            Panel::bottom("tl").resizable(true).default_size((hh * 0.38).max(250.0)).size_range(170.0..=hh - 220.0).frame(gap(Frame::new().fill(PANEL))).show_separator_line(false).show(ui, |ui| { let r = ui.max_rect(); ui.expand_to_include_rect(r); self.timeline(&mut ui.new_child(egui::UiBuilder::new().max_rect(r)), frame) });
            let ww = ui.available_width();
            // le lecteur garde toujours au moins 420 points
            let lib = Panel::left("lib").resizable(true).default_size((ww * 0.29).clamp(330.0, 560.0)).size_range(290.0..=(ww * 0.45).min(ww - 710.0).max(290.0)).frame(gap(pf.inner_margin(Margin::ZERO))).show_separator_line(false).show(ui, |ui| { let r = ui.max_rect(); ui.expand_to_include_rect(r); self.library(&mut ui.new_child(egui::UiBuilder::new().max_rect(r)), frame) }).response.rect.width();
            Panel::right("insp").resizable(true).default_size((ww * 0.24).clamp(290.0, 380.0)).size_range(270.0..=(ww * 0.36).min(ww - lib - 420.0).max(270.0)).frame(gap(pf)).show_separator_line(false).show(ui, |ui| { let r = ui.max_rect(); ui.expand_to_include_rect(r); self.inspector(&mut ui.new_child(egui::UiBuilder::new().max_rect(r)), frame) });
            CentralPanel::default().frame(gap(Frame::new().fill(PANEL))).show(ui, |ui| self.viewer(ui, frame));
        }
        self.dialogs(&ctx);
        self.toasts(&ctx);
        if self.waiting() || self.bank.waiting { ctx.request_repaint_after(Duration::from_millis(16)); }
        if self.compiled > 0 { ctx.request_repaint(); }
    }
    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        self.stop_rec();
        for j in &self.jobs { j.ctl.cancel(); }
        if let Some(e) = self.export.take() { e.cancel(); }
        self.save_prefs();
        self.link.bye();
    }
}
impl App { pub fn allow_close(&mut self) { self.unrescue(); self.close_ok = true; } pub fn unused(&self) -> HashSet<u32> { let mut s: HashSet<u32> = self.ed.p.media.iter().map(|m| m.id).collect(); fn go(t: &[Track], s: &mut HashSet<u32>) { for c in t.iter().flat_map(|t| &t.clips) { s.remove(&c.media); go(&c.tracks, s); } } go(&self.ed.p.tracks, &mut s); s } }
/// Garde les points qui comptent (écart à la corde supérieur à `e`).
pub fn simplify(v: &[(f64, f32)], e: f32) -> Vec<(f64, f32)> {
    if v.len() < 3 { return v.to_vec(); }
    let (a, b) = (v[0], v[v.len() - 1]);
    let (i, d) = v.iter().enumerate().map(|(i, p)| (i, (a.1 + (b.1 - a.1) * ((p.0 - a.0) / (b.0 - a.0).max(1e-9)) as f32 - p.1).abs())).fold((0, 0.0), |m, x| if x.1 > m.1 { x } else { m });
    if d <= e { return vec![a, b]; }
    let mut l = simplify(&v[..=i], e); l.pop(); l.extend(simplify(&v[i..], e)); l
}
