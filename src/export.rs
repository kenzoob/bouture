//! Export vidéo : images rendues par la carte graphique, envoyées à ffmpeg avec le même son que l'aperçu.
use crate::audio;
use crate::gpu::{Env, Gpu};
use crate::media::{Bank, cmd};
use crate::model::*;
use crate::text;
use std::io::{Read, Write};
use std::process::{Child, Stdio};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Settings { pub short: u32, pub fps: f64, pub codec: String, pub ext: String, pub kbps: u32, pub audio: bool, pub akbps: u32, pub hw: bool, pub path: String, pub range: Option<(f64, f64)>, pub srt: bool }
impl Settings {
    pub fn new(p: &Project) -> Self { Settings { short: p.w.min(p.h), fps: p.fps, codec: "h264".into(), ext: "mp4".into(), kbps: 0, audio: true, akbps: 192, hw: true, path: String::new(), range: p.range, srt: false } }
    pub fn size(&self, p: &Project) -> (i32, i32) {
        let k = self.short as f64 / p.w.min(p.h) as f64;
        let e = |v: u32| ((v as f64 * k / 2.0).round() as i32 * 2).max(2);
        (e(p.w), e(p.h))
    }
    /// Débit conseillé (kb/s) selon la définition et la cadence.
    pub fn auto_kbps(&self, p: &Project) -> u32 { let (w, h) = self.size(p); let b = w as f64 * h as f64 * self.fps.max(24.0).powf(0.75) * 0.33 / 1000.0; (if self.codec == "hevc" { b * 0.6 } else { b }).max(800.0) as u32 }
    pub fn estimate_mb(&self, p: &Project, dur: f64) -> f64 { let v = if self.codec == "prores" { 60_000.0 } else if self.kbps > 0 { self.kbps as f64 } else { self.auto_kbps(p) as f64 }; (v + self.akbps as f64) * dur / 8000.0 }
}
pub enum Step { Working, Done(String), Failed(String) }
pub struct Export { bank: Bank,
    pub set: Settings, pub proj: Project,
    pub n: u64, pub total: u64, pub t0: Instant,
    tx: Option<SyncSender<Vec<u8>>>, pend: Option<Vec<u8>>, ch: Child, err: Option<std::thread::JoinHandle<String>>,
    w: i32, h: i32, a: f64,
}
impl Export {
    pub fn start(p: &Project, s: &Settings) -> Result<Self, String> {
        let (a, b) = s.range.unwrap_or((0.0, p.dur()));
        let total = ((b - a) * s.fps).round() as u64;
        if total == 0 { return Err("la timeline est vide".into()); }
        let (w, h) = s.size(p);
        let mut c = cmd("ffmpeg");
        if s.hw && w <= 4096 && matches!(s.codec.as_str(), "h264" | "hevc") && let Some(q) = crate::plat::encoder(s.codec == "hevc") { c.args(crate::plat::encoder_in(q)); }
        c.args(["-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-r", &format!("{}", s.fps), "-i", "pipe:0"]);
        let gif = s.codec == "gif";
        if gif { c.args(["-vf", "split[a][b];[a]palettegen=stats_mode=single[p];[b][p]paletteuse=new=1:dither=bayer:bayer_scale=3"]); }
        else {
            if s.audio { let (inp, f) = audio::graph(p, a, a + total as f64 / s.fps, 1); c.args(&inp).args([crate::plat::graph_opt(), &audio::script(&f), "-map", "0:v", "-map", "[aout]"]); if s.codec == "prores" { c.args(["-c:a", "pcm_s16le"]); } else { c.args(["-c:a", "aac", "-b:a", &format!("{}k", s.akbps)]); } }
            let k = if s.kbps > 0 { s.kbps } else { s.auto_kbps(p) };
            let rate = [format!("{k}k"), format!("{}k", k * 3 / 2), format!("{}k", k * 3)];
            let mat = "scale=out_color_matrix=bt709:out_range=tv,format=";
            let tag = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"];
            match s.codec.as_str() {
                "prores" => { c.args(["-vf", &format!("{mat}yuv422p10le"), "-c:v", "prores_ks", "-profile:v", "2", "-vendor", "apl0"]).args(tag); }
                cd => {
                    let hevc = cd == "hevc";
                    use crate::plat;
                    if s.hw && w <= 4096 && let Some(q) = plat::encoder(hevc) { c.args(["-vf", &format!("{mat}{}", plat::encoder_fmt(q).trim_start_matches("format=")), "-c:v", q]).args(plat::encoder_opt(q)); }
                    else { c.args(["-vf", &format!("{mat}yuv420p"), "-c:v", if hevc { "libx265" } else { "libx264" }, "-preset", if hevc { "fast" } else { "veryfast" }]); if hevc { c.args(["-x265-params", "log-level=error"]); } }
                    c.args(["-b:v", &rate[0], "-maxrate", &rate[1], "-bufsize", &rate[2], "-g", &format!("{}", (s.fps * 2.0) as u32)]).args(tag);
                    if hevc { c.args(["-tag:v", "hvc1"]); }
                    c.args(["-movflags", "+faststart"]);
                }
            }
        }
        c.arg(&s.path).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut ch = c.spawn().map_err(|_| crate::media::missing())?;
        let (mut i, mut e) = (ch.stdin.take().unwrap(), ch.stderr.take().unwrap());
        let (tx, rx) = sync_channel::<Vec<u8>>(2);
        std::thread::spawn(move || for f in rx { if i.write_all(&f).is_err() { break; } });
        let err = std::thread::spawn(move || { let mut s = vec![]; let _ = e.read_to_end(&mut s); String::from_utf8_lossy(&s).into_owned() });
        Ok(Export { bank: { let mut b = Bank::new(); b.proxies = false; b }, set: s.clone(), proj: p.clone(), n: 0, total, t0: Instant::now(), tx: Some(tx), pend: None, ch, err: Some(err), w, h, a })
    }
    /// Avance pendant ~`ms` millisecondes.
    pub fn step(&mut self, gpu: &mut Gpu, tx: &mut text::Engine, ms: u64) -> Step {
        let st = Instant::now();
        gpu.enter();
        while st.elapsed() < Duration::from_millis(ms) {
            if let Some(f) = self.pend.take() {
                match self.tx.as_ref().unwrap().try_send(f) {
                    Ok(()) => {}
                    Err(TrySendError::Full(f)) => { self.pend = Some(f); std::thread::sleep(Duration::from_millis(3)); continue; }
                    Err(_) => break,
                }
            }
            if self.n >= self.total { self.tx = None; break; }
            let t = self.a + (self.n as f64 + 0.001) / self.set.fps;
            let mut env = Env { proj: &self.proj, bank: &mut self.bank, text: tx, wait: true, tag: 200 };
            let r = gpu.render(&mut env, &self.proj.tracks, t, self.w, self.h, false);
            self.pend = Some(gpu.read(&r));
            gpu.put(r);
            self.n += 1;
        }
        gpu.leave();
        if self.tx.is_none() || matches!(self.ch.try_wait(), Ok(Some(_))) {
            return match self.ch.try_wait() {
                Ok(None) => { std::thread::sleep(Duration::from_millis(5)); Step::Working }
                Ok(Some(s)) if s.success() && self.n >= self.total => Step::Done(self.set.path.clone()),
                _ => { let m = self.err.take().and_then(|e| e.join().ok()).unwrap_or_default(); Step::Failed(m.lines().next().unwrap_or("ffmpeg s'est arrêté").to_string()) }
            };
        }
        Step::Working
    }
    pub fn progress(&self) -> f32 { self.n as f32 / self.total.max(1) as f32 }
    pub fn eta(&self) -> f64 { let e = self.t0.elapsed().as_secs_f64(); if self.n < 3 { 0.0 } else { e / self.n as f64 * (self.total - self.n) as f64 } }
    pub fn cancel(mut self) { self.tx = None; let _ = self.ch.kill(); let _ = self.ch.wait(); let _ = std::fs::remove_file(&self.set.path); }
}
/// Enregistre une image RGBA (PNG ou JPG selon l'extension).
pub fn save_image(px: &[u8], w: i32, h: i32, path: &str) -> Result<(), String> {
    let mut c = cmd("ffmpeg").args(["-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-i", "pipe:0", "-frames:v", "1", "-q:v", "3", path]).stdin(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    c.stdin.take().unwrap().write_all(px).map_err(|e| e.to_string())?;
    if c.wait().is_ok_and(|s| s.success()) { Ok(()) } else { Err("image non enregistrée".into()) }
}
