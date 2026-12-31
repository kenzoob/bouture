//! Lecture des médias par ffmpeg : sonde, images décodées en avance, vignettes, formes d'onde.
use crate::model::*;
use std::collections::HashMap;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Frame { pub w: u32, pub h: u32, pub px: Vec<u8>, pub key: u64 }

/// Commande sans fenêtre console.
pub fn cmd(exe: &str) -> Command {
    let mut c = Command::new(crate::plat::tool(exe));
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c.stdin(Stdio::null());
    c
}
pub fn ff() -> Command { let mut c = cmd("ffmpeg"); c.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"]); c }

pub const IMG: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "avif", "heic", "jfif"];
pub const AUD: &[&str] = &["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "wma", "aif", "aiff"];
pub const VID: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v", "mts", "m2ts", "ts", "wmv", "flv", "3gp", "mpg", "mpeg", "gif", "mxf"];

pub fn missing() -> String { format!("ffmpeg n'est pas installé. Dans un terminal : {}", crate::plat::ffmpeg_help()) }
pub fn probe(path: &str) -> Result<Media, String> {
    let ext = std::path::Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let o = cmd("ffprobe").args(["-v", "error", "-show_format", "-show_streams", "-of", "json", path]).output().map_err(|_| missing())?;
    let j: serde_json::Value = serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())?;
    let ss = j["streams"].as_array().cloned().unwrap_or_default();
    let vs = ss.iter().find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    let au = ss.iter().any(|s| s["codec_type"] == "audio");
    let num = |v: &serde_json::Value| v.as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    let mut dur = num(&j["format"]["duration"]);
    let kind = if IMG.contains(&ext.as_str()) && vs.is_some() { Kind::Image } else if vs.is_some() && !AUD.contains(&ext.as_str()) { Kind::Video } else if au { Kind::Audio } else {
        return Err(format!("format non lisible : {}", path.rsplit(['/', '\\']).next().unwrap_or(path)));
    };
    let (mut w, mut h, mut fps) = (0, 0, 0.0);
    if let Some(v) = vs && kind != Kind::Audio {
        w = v["width"].as_u64().unwrap_or(0) as u32;
        h = v["height"].as_u64().unwrap_or(0) as u32;
        let r = v["side_data_list"].as_array().and_then(|l| l.iter().find_map(|s| s["rotation"].as_f64())).unwrap_or(0.0);
        if (r.abs() as i32) % 180 == 90 { std::mem::swap(&mut w, &mut h); }
        let q = v["avg_frame_rate"].as_str().unwrap_or("0/1").split_once('/').map(|(a, b)| a.parse::<f64>().unwrap_or(0.0) / b.parse::<f64>().unwrap_or(1.0).max(1.0)).unwrap_or(0.0);
        fps = if q > 1.0 { q.min(240.0) } else { 30.0 };
        if dur <= 0.0 { dur = num(&v["duration"]); }
    }
    if kind == Kind::Image { dur = 5.0; }
    if kind != Kind::Image && dur <= 0.0 { return Err("durée inconnue".into()); }
    let name = std::path::Path::new(path).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    Ok(Media { id: 0, path: path.into(), name, kind, dur, w, h, fps, audio: au && kind != Kind::Image, proxy: String::new() })
}

fn read_full(r: &mut impl Read, b: &mut [u8]) -> bool {
    let mut n = 0;
    while n < b.len() { match r.read(&mut b[n..]) { Ok(0) | Err(_) => return false, Ok(k) => n += k } }
    true
}

struct Dec {
    rx: Receiver<(i64, Vec<u8>)>,
    child: Arc<Mutex<Option<Child>>>,
    stop: Arc<AtomicBool>,
    t0: f64, rate: f64, rev: bool,
    w: u32, h: u32,
    path: String,
    cur: Option<(i64, Arc<Frame>)>,
    pend: Option<(i64, Vec<u8>)>,
    eof: bool,
    /// secondes de recul prises faute d'image à cet endroit
    back: f64,
    nap: bool,
    born: Instant,
    used: Instant,
}
impl Drop for Dec {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Ok(mut c) = self.child.lock() && let Some(c) = c.as_mut() { let _ = c.kill(); }
    }
}
fn spawn_dec(path: String, t0: f64, rate: f64, rev: bool, w: u32, h: u32, src_h: u32, lead: f64) -> Dec {
    let (tx, rx) = sync_channel(3);
    let child = Arc::new(Mutex::new(None));
    let stop = Arc::new(AtomicBool::new(false));
    let (c2, s2, p2) = (child.clone(), stop.clone(), path.clone());
    std::thread::spawn(move || {
        let run = |from: f64, len: Option<f64>, base: i64, tx: &SyncSender<(i64, Vec<u8>)>| -> i64 {
            let mut c = ff();
            if src_h >= 1440 { c.args(["-hwaccel", "auto"]); }
            c.args(["-ss", &format!("{:.4}", from.max(0.0))]);
            if let Some(l) = len { c.args(["-t", &format!("{l:.4}")]); }
            let vf = format!("fps={rate:.4}:start_time=0,scale={w}:{h}:flags=bilinear{},format=rgba", if len.is_some() { ",reverse" } else { "" });
            // peu de fils : chacun garde plusieurs images décodées en mémoire
            c.args(["-threads", if src_h >= 1440 { "3" } else { "2" }, "-filter_threads", "1", "-i", &p2, "-an", "-sn", "-vf", &vf, "-f", "rawvideo", "pipe:1"]).stdout(Stdio::piped()).stderr(Stdio::null());
            let Ok(mut ch) = c.spawn() else { return -1 };
            let Some(mut out) = ch.stdout.take() else { return -1 };
            { let mut g = c2.lock().unwrap(); if s2.load(Relaxed) { let _ = ch.kill(); } *g = Some(ch); }
            let mut i = 0;
            loop {
                let mut b = vec![0u8; (w * h * 4) as usize];
                if s2.load(Relaxed) || !read_full(&mut out, &mut b) { break; }
                if tx.send((base + i, b)).is_err() { break; }
                i += 1;
            }
            if let Some(mut ch) = c2.lock().unwrap().take() { let _ = ch.kill(); let _ = ch.wait(); }
            i
        };
        if rev {
            // morceaux d'une seconde, chacun lu à l'envers
            let mut end = t0;
            let mut n = 0;
            while end > 0.001 && !s2.load(Relaxed) {
                let a = (end - 1.0).max(0.0);
                let k = run(a, Some(end - a), n, &tx);
                if k < 0 { break; }
                n = ((t0 - a) * rate).round() as i64;
                end = a;
            }
        } else { run(t0 - lead, None, 0, &tx); }
    });
    Dec { rx, child, stop, t0, rate, rev, w, h, path, cur: None, pend: None, eof: false, nap: false, back: 0.0, born: Instant::now(), used: Instant::now() }
}

pub struct Thumbs { pub w: u32, pub h: u32, pub n: u32, pub px: Vec<u8> }
enum Job { Img(String), Thumbs(u32, String, f64, u32, u32), Wave(u32, String) }
pub enum Done { Img(String, Option<Arc<Frame>>), Thumbs(u32, Thumbs), Wave(u32, Vec<u8>) }

static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
fn serial() -> u64 { SERIAL.fetch_add(1, Relaxed) }

fn load_image(path: &str) -> Option<Arc<Frame>> {
    // taille réelle plafonnée à 4096
    let m = probe(path).ok()?;
    let k = (4096.0 / m.w.max(m.h).max(1) as f64).min(1.0);
    let (w, h) = (((m.w as f64 * k) as u32).max(1), ((m.h as f64 * k) as u32).max(1));
    let o = ff().args(["-i", path, "-frames:v", "1", "-vf", &format!("scale={w}:{h},format=rgba"), "-f", "rawvideo", "pipe:1"]).output().ok()?;
    let mut px = o.stdout;
    if px.len() < (w * h * 4) as usize { return None; }
    px.truncate((w * h * 4) as usize);
    for p in px.chunks_exact_mut(4) { if p[3] < 255 { let a = p[3] as u32; for k in 0..3 { p[k] = (p[k] as u32 * a / 255) as u8; } } }
    Some(Arc::new(Frame { w, h, px, key: serial() }))
}
fn load_thumbs(path: &str, dur: f64, w: u32, h: u32, video: bool) -> Option<Thumbs> {
    let th = 60u32;
    let tw = ((w as f32 / h.max(1) as f32 * th as f32).round() as u32).clamp(8, 160) / 2 * 2;
    let n = if video { (dur.ceil() as u32).clamp(1, 60) } else { 1 };
    let vf = format!("fps={:.6}:start_time=0,scale={tw}:{th}:flags=fast_bilinear,format=rgba", n as f64 / dur.max(0.05));
    let mut c = ff();
    if video && dur > 20.0 { c.args(["-skip_frame", "nokey"]); }
    c.args(["-i", path, "-an", "-sn", "-frames:v", &n.to_string()]);
    c.args(["-vf", if video { vf.clone() } else { format!("scale={tw}:{th},format=rgba") }.as_str(), "-f", "rawvideo", "pipe:1"]);
    let raw = c.output().ok()?.stdout;
    let one = (tw * th * 4) as usize;
    let got = (raw.len() / one) as u32;
    if got == 0 { return None; }
    // atlas horizontal
    let mut px = vec![0u8; one * n as usize];
    for i in 0..n { let s = i.min(got - 1); for y in 0..th { let a = (s * tw * th * 4 + y * tw * 4) as usize; let b = ((y * n * tw + i * tw) * 4) as usize; px[b..b + (tw * 4) as usize].copy_from_slice(&raw[a..a + (tw * 4) as usize]); } }
    Some(Thumbs { w: tw, h: th, n, px })
}
/// Crêtes 0..255, 100 par seconde.
pub fn load_wave(path: &str) -> Vec<u8> {
    let Ok(mut c) = ff().args(["-i", path, "-vn", "-sn", "-map", "0:a:0", "-ac", "1", "-ar", "8000", "-f", "s16le", "pipe:1"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return vec![] };
    let mut out = c.stdout.take().unwrap();
    let mut v = vec![];
    let mut b = [0u8; 160];
    while read_full(&mut out, &mut b) { v.push(b.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs()).max().unwrap_or(0).min(32767).div_euclid(129) as u8); }
    let _ = c.wait();
    v
}

pub struct Bank {
    dec: HashMap<u32, Dec>,
    pub images: HashMap<String, Option<Arc<Frame>>>,
    jobs: Sender<Job>,
    done: Receiver<Done>,
    pub thumbs: HashMap<u32, Option<Thumbs>>,
    pub waves: HashMap<u32, Vec<u8>>,
    asked: std::collections::HashSet<(u8, u32)>,
    pub proxies: bool,
    pub waiting: bool,
    pub ia: crate::ia::Store,
}
impl Bank {
    pub fn new() -> Self {
        let (tx, rx) = channel::<Job>();
        let (dtx, done) = channel();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..2 {
            let (rx, dtx) = (rx.clone(), dtx.clone());
            std::thread::spawn(move || loop {
                let j = { rx.lock().unwrap().recv() };
                let Ok(j) = j else { return };
                let r = match j {
                    Job::Img(p) => { let f = load_image(&p); Done::Img(p, f) }
                    Job::Thumbs(id, p, d, w, h) => match load_thumbs(&p, d.abs(), w, h, d > 0.0) { Some(t) => Done::Thumbs(id, t), None => continue },
                    Job::Wave(id, p) => Done::Wave(id, load_wave(&p)),
                };
                if dtx.send(r).is_err() { return; }
            });
        }
        Bank { ia: Default::default(), dec: Default::default(), images: Default::default(), jobs: tx, done, thumbs: Default::default(), waves: Default::default(), asked: Default::default(), proxies: true, waiting: false }
    }
    /// Récupère les travaux finis ; true si quelque chose a changé.
    pub fn poll(&mut self) -> bool {
        let mut ch = false;
        while let Ok(d) = self.done.try_recv() {
            ch = true;
            match d { Done::Img(p, f) => { self.images.insert(p, f); } Done::Thumbs(id, t) => { self.thumbs.insert(id, Some(t)); } Done::Wave(id, w) => { self.waves.insert(id, w); } }
        }
        self.ia.sweep();
        // à l'arrêt, le décodeur s'éteint et seule l'image affichée reste en mémoire
        self.dec.retain(|_, d| {
            let s = d.used.elapsed();
            if s > Duration::from_secs(3) && !d.nap {
                if d.cur.is_none() { return false; }
                d.nap = true; d.eof = true; d.pend = None;
                d.rx = sync_channel(0).1;
                d.stop.store(true, Relaxed);
                if let Ok(mut c) = d.child.lock() && let Some(c) = c.as_mut() { let _ = c.kill(); }
            }
            s < Duration::from_secs(20)
        });
        ch
    }
    pub fn forget(&mut self, id: u32) { self.asked.remove(&(0, id)); self.asked.remove(&(1, id)); }
    pub fn want_thumbs(&mut self, m: &Media) {
        if m.kind != Kind::Audio && self.asked.insert((0, m.id)) { let _ = self.jobs.send(Job::Thumbs(m.id, m.path.clone(), if m.kind == Kind::Video { m.dur } else { -1.0 }, m.w, m.h)); }
    }
    pub fn want_wave(&mut self, m: &Media) { if m.audio && self.asked.insert((1, m.id)) { let _ = self.jobs.send(Job::Wave(m.id, m.path.clone())); } }
    pub fn image(&mut self, path: &str, wait: bool) -> Option<Arc<Frame>> {
        if let Some(f) = self.images.get(path) { if f.is_some() || !wait { return f.clone(); } }
        if wait { let f = load_image(path); self.images.insert(path.into(), f.clone()); return f; }
        self.waiting = true;
        self.images.insert(path.into(), None);
        let _ = self.jobs.send(Job::Img(path.into()));
        None
    }
    pub fn clear(&mut self) { self.dec.clear(); }
    pub fn busy(&self) -> bool { self.dec.values().any(|d| !d.nap) }
    /// Image du média pour ce clip au temps local `t`, tenant dans (mw, mh).
    pub fn frame(&mut self, c: &Clip, m: &Media, t: f64, mw: u32, mh: u32, wait: bool) -> Option<Arc<Frame>> {
        if m.kind == Kind::Image { return self.image(&m.path, wait); }
        let k = (mw as f64 / m.w.max(1) as f64).min(mh as f64 / m.h.max(1) as f64).min(1.0);
        let (w, h) = ((((m.w as f64 * k) as u32) / 2 * 2).max(2), (((m.h as f64 * k) as u32) / 2 * 2).max(2));
        let sp = c.avg_speed();
        let rate = (m.fps / sp.max(1.0).floor()).clamp(1.0, 60.0);
        let st = c.src_t(t).clamp(0.0, (m.dur - 1.0 / m.fps.max(1.0)).max(0.0));
        let path = if self.proxies && !m.proxy.is_empty() { &m.proxy } else { &m.path };
        let need = |d: &Dec| if d.rev { ((d.t0 - st) * d.rate - 0.5).floor().max(if st <= d.t0 { 0.0 } else { -9.0 }) as i64 } else { ((st - d.t0) * d.rate + 0.01).floor() as i64 };
        let ok = self.dec.get(&c.id).is_some_and(|d| {
            let n = need(d);
            let at = d.cur.as_ref().map_or(0, |c| c.0);
            // laisser arriver la première image même si la tête a déjà bougé
            let fresh = !wait && d.cur.is_none() && d.born.elapsed() < Duration::from_millis(1200);
            d.w == w && d.h == h && d.rev == c.reverse && d.path == *path && (d.rate - rate).abs() < 0.01 && (!d.nap || n == at) && (fresh || (n >= at && (n < at + (d.rate * (2.0 + d.back)) as i64 + 8 || (d.eof && d.cur.as_ref().is_some_and(|c| c.0 >= 0)))))
        });
        let src_h = if *path == m.path { m.h.min(m.w) } else { 540 };
        // un quart d'image d'avance : sinon l'arrondi peut sauter l'image visée
        let lead = 0.25 / m.fps.max(1.0);
        if !ok {
            let old = self.dec.remove(&c.id).and_then(|mut d| d.cur.take());
            let t0 = if c.reverse { (st + 1.0 / rate).min(m.dur) } else { ((st * rate + 0.01).floor() / rate).max(0.0) };
            let mut d = spawn_dec(path.clone(), t0, rate, c.reverse, w, h, src_h, lead);
            // garde l'ancienne image à l'écran en attendant (indice -1 : périmée)
            if let Some((_, f)) = old { d.pend = None; d.cur = Some((-1, f)); }
            self.dec.insert(c.id, d);
        }
        let d = self.dec.get_mut(&c.id).unwrap();
        d.used = Instant::now();
        let n = need(d).max(0);
        loop {
            let got = if let Some(p) = d.pend.take() { Some(p) } else if d.eof { None } else if wait {
                match d.rx.recv_timeout(Duration::from_secs(20)) { Ok(f) => Some(f), Err(_) => { d.eof = true; None } }
            } else { match d.rx.try_recv() { Ok(f) => Some(f), Err(std::sync::mpsc::TryRecvError::Empty) => None, Err(_) => { d.eof = true; None } } };
            let Some((i, px)) = got else { break };
            let have = d.cur.as_ref().map_or(-1, |c| c.0);
            if i > n && have >= 0 { d.pend = Some((i, px)); break; }
            d.cur = Some((i, Arc::new(Frame { w: d.w, h: d.h, px, key: serial() })));
            if i >= n { break; }
        }
        // rien à cet endroit (le son dépasse l'image) : repartir plus tôt pour garder la dernière image
        if d.eof && !d.rev && d.t0 > 0.0 && d.cur.as_ref().is_none_or(|c| c.0 < 0) {
            let back = (d.back * 4.0).max(1.0);
            let mut e = spawn_dec(path.clone(), ((d.t0 - back) * rate).floor().max(0.0) / rate, rate, false, w, h, src_h, lead);
            e.back = d.back + back;
            e.cur = d.cur.take();
            self.dec.insert(c.id, e);
            if wait { return self.frame(c, m, t, mw, mh, true); }
            self.waiting = true;
            return self.dec[&c.id].cur.as_ref().map(|c| c.1.clone());
        }
        if !d.eof && d.cur.as_ref().is_none_or(|c| c.0 < n) { self.waiting = true; }
        d.cur.as_ref().map(|c| c.1.clone())
    }
}
