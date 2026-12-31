//! Son : un seul graphe ffmpeg pour l'aperçu et l'export, lecture par cpal (horloge maître), micro.
use crate::effects;
use crate::media::ff;
use crate::model::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Seg<'a> { c: &'a Clip, path: &'a str, la: f64, lb: f64, at: f64, k: f64, gain: f32 }

fn flat<'a>(p: &'a Project, ts: &'a [Track], a: f64, b: f64, base: f64, k: f64, gain: f32, out: &mut Vec<Seg<'a>>) {
    for tr in ts {
        if tr.mute { continue; }
        for c in &tr.clips {
            let (s, e) = (c.start.max(a), c.end().min(b));
            if e - s < 0.002 || c.off || c.muted || c.freeze { continue; }
            let (la, lb, at) = (s - c.start, e - c.start, base + (s - a) / k);
            if c.kind == Kind::Compound { flat(p, &c.tracks, c.src_t(la), c.src_t(lb), at, k * c.avg_speed(), gain + c.v("vol", 0.0), out); continue; }
            if !matches!(c.kind, Kind::Video | Kind::Audio) { continue; }
            let Some(m) = p.media(c.media) else { continue };
            if m.audio { out.push(Seg { c, path: &m.path, la, lb, at, k, gain }); }
        }
    }
}
fn tempo(mut s: f64) -> String {
    let mut v = vec![];
    s = s.clamp(0.02, 100.0);
    while s < 0.5 { v.push("atempo=0.5".to_string()); s /= 0.5; }
    if (s - 1.0).abs() > 1e-4 { v.push(format!("atempo={s:.5}")); }
    if v.is_empty() { "anull".into() } else { v.join(",") }
}
fn gain_expr(s: &Seg) -> Option<String> {
    let c = s.c;
    let tt = format!("({:.4}+t*{:.5})", s.la, s.k);
    let mut e = vec![];
    if let Some(ks) = c.k.get("vol").filter(|k| !k.is_empty()) {
        // points linéaires par morceaux (6 par segment pour suivre les accélérations)
        let mut pt = vec![(ks[0].t, ks[0].v)];
        for w in ks.windows(2) { let n = if w[0].e == Ease::Linear { 1 } else { 12 }; for i in 1..=n { let t = w[0].t + (w[1].t - w[0].t) * i as f64 / n as f64; pt.push((t, c.v("vol", t - 1e-6))); } }
        let mut x = format!("{:.2}", pt[pt.len() - 1].1);
        for w in pt.windows(2).rev() { x = format!("if(lt({tt},{:.4}),{:.2}+({:.3})*({tt}-{:.4}),{x})", w[1].0, w[0].1, (w[1].1 - w[0].1) as f64 / (w[1].0 - w[0].0).max(1e-4), w[0].0); }
        x = format!("if(lt({tt},{:.4}),{:.2},{x})", pt[0].0, pt[0].1);
        e.push(format!("pow(10,({x}{:+.2})/20)", s.gain));
    } else {
        let g = c.v("vol", 0.0);
        if g <= -59.9 { e.push("0".into()); } else if (g + s.gain).abs() > 0.01 { e.push(format!("{:.5}", 10f32.powf((g + s.gain) / 20.0))); }
    }
    let (fi, fo) = (c.v("fadein", 0.0), c.v("fadeout", 0.0));
    if fi > 0.0 { e.push(format!("clip({tt}/{fi:.3},0,1)")); }
    if fo > 0.0 { e.push(format!("clip(({:.4}-{tt})/{fo:.3},0,1)", c.dur)); }
    if e.is_empty() { None } else { Some(e.join("*")) }
}

/// Entrées et filtre pour le son de [a, b). `idx` = numéro de la première entrée. Sortie : [aout].
pub fn graph(p: &Project, a: f64, b: f64, idx: usize) -> (Vec<String>, String) {
    let mut segs = vec![];
    flat(p, &p.tracks, a, b, 0.0, 1.0, 0.0, &mut segs);
    let (mut inp, mut f) = (vec![], String::new());
    let (mut voice, mut duck) = (vec![], vec![]);
    for (i, s) in segs.iter().enumerate() {
        let c = s.c;
        let curve = c.curve.len() >= 2;
        let (x0, x1) = if curve { (c.inp, c.inp + c.src_len()) } else { (c.src_t(s.la), c.src_t(s.lb)) };
        let (ss, len) = (x0.min(x1).max(0.0), (x1 - x0).abs());
        inp.extend(["-ss".into(), format!("{ss:.4}"), "-t".into(), format!("{len:.4}"), "-i".into(), s.path.to_string()]);
        f += &format!("[{}:a:0]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,asetpts=PTS-STARTPTS", idx + i);
        if c.reverse { f += ",areverse"; }
        if curve {
            let n = c.curve.len() - 1;
            f += &format!(",asplit={n}");
            for j in 0..n { f += &format!("[c{i}_{j}]"); }
            f += ";";
            for (j, w) in c.curve.windows(2).enumerate() {
                let sp = ((w[0][1] + w[1][1]) * 0.5).max(0.05) as f64 * s.k;
                f += &format!("[c{i}_{j}]atrim=start={:.4}:end={:.4},asetpts=PTS-STARTPTS,{}[d{i}_{j}];", w[0][0] as f64 * len, w[1][0] as f64 * len, tempo(sp));
            }
            for j in 0..n { f += &format!("[d{i}_{j}]"); }
            f += &format!("concat=n={n}:v=0:a=1,atrim=start={:.4}:end={:.4},asetpts=PTS-STARTPTS", s.la / s.k, s.lb / s.k);
        } else {
            let sp = c.speed * s.k;
            if (sp - 1.0).abs() > 1e-4 { if c.shift_pitch { f += &format!(",asetrate={},aresample=48000", (48000.0 * sp).round()); } else { f += &format!(",{}", tempo(sp)); } }
        }
        let v = |id: &str| c.v(id, 0.0);
        if v("pitch") != 0.0 { f += &format!(",rubberband=pitch={:.5}", 2f32.powf(v("pitch") / 12.0)); }
        if v("denoise") > 0.0 { f += &format!(",afftdn=nr={:.1}:nf=-35:tn=1", 6.0 + v("denoise") * 30.0); }
        if v("enhance") > 0.0 { let e = v("enhance"); f += &format!(",highpass=f=85,equalizer=f=250:t=q:w=1:g={:.1},equalizer=f=3500:t=q:w=1:g={:.1},acompressor=threshold=-20dB:ratio={:.1}:attack=8:release=120:makeup={:.2}", -2.5 * e, 4.0 * e, 1.0 + 2.5 * e, 1.0 + e * 0.8); }
        if let Some(x) = effects::VOICES.iter().find(|x| x.0 == c.st("voice")) && !x.2.is_empty() { f += &format!(",{}", x.2.replace("{a}", &format!("{:.2}", v("vfx_amt")))); }
        if let Some(x) = effects::CHANNELS.iter().find(|x| x.0 == c.st("channel")) && !x.2.is_empty() { f += &format!(",{}", x.2); }
        if v("norm") > 0.5 { f += ",loudnorm=I=-14:TP=-1.5:LRA=11,aresample=48000"; }
        if let Some(e) = gain_expr(s) { f += &format!(",asetnsamples=n=512:p=0,volume='{e}':eval=frame"); }
        let pan = v("pan");
        if pan != 0.0 { f += &format!(",pan=stereo|c0={:.3}*c0|c1={:.3}*c1", 1.0 - pan.max(0.0), 1.0 + pan.min(0.0)); }
        f += &format!(",aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo,atrim=0:{:.4}", (s.lb - s.la) / s.k);
        if s.at > 0.0005 { f += &format!(",adelay={}:all=1", (s.at * 1000.0).round()); }
        f += &format!("[a{i}];");
        if v("duck") > 0.0 { duck.push((i, v("duck"))); } else { voice.push(i); }
    }
    let total = b - a;
    let base = format!("anullsrc=r=48000:cl=stereo,atrim=0:{total:.4}[z];");
    if duck.is_empty() || voice.is_empty() {
        let all: String = (0..segs.len()).map(|i| format!("[a{i}]")).collect();
        f += &format!("{base}[z]{all}amix=inputs={}:normalize=0:duration=first,alimiter=limit=0.98:level=0[aout]", segs.len() + 1);
    } else {
        let vs: String = voice.iter().map(|i| format!("[a{i}]")).collect();
        f += &format!("{base}[z]{vs}amix=inputs={}:normalize=0:duration=first,asplit={}[vm]", voice.len() + 1, duck.len() + 1);
        for (i, _) in &duck { f += &format!("[k{i}]"); }
        f += ";";
        let mut outs = String::new();
        for (i, d) in &duck {
            f += &format!("[a{i}]apad,atrim=0:{total:.4}[p{i}];[p{i}][k{i}]sidechaincompress=threshold=0.02:ratio={:.1}:attack=30:release=500[q{i}];", 1.0 + d * 15.0);
            outs += &format!("[q{i}]");
        }
        f += &format!("[vm]{outs}amix=inputs={}:normalize=0:duration=first,alimiter=limit=0.98:level=0[aout]", duck.len() + 1);
    }
    (inp, f)
}
/// Le filtre passe par un fichier : la ligne de commande Windows est limitée à 32 Ko.
pub fn script(f: &str) -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    let p = std::env::temp_dir().join(format!("bouture-{}-{}.txt", std::process::id(), N.fetch_add(1, Relaxed) % 16));
    let _ = std::fs::write(&p, f);
    p.to_string_lossy().into()
}
pub fn signature(p: &Project) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    graph(p, 0.0, p.dur().max(0.1), 0).hash(&mut h);
    h.finish()
}

struct Session { ring: Mutex<VecDeque<f32>>, stop: AtomicBool, eof: AtomicBool, played: AtomicU64, child: Mutex<Option<Child>> }
impl Session { fn kill(&self) { self.stop.store(true, Relaxed); if let Some(c) = self.child.lock().unwrap().as_mut() { let _ = c.kill(); } } }

pub struct Player {
    _stream: Option<cpal::Stream>,
    rate: u32,
    cur: Arc<Mutex<Option<Arc<Session>>>>,
    pub level: Arc<[AtomicU32; 2]>,
    t0: f64,
    clock: Option<(Instant, f64)>,
}
impl Player {
    pub fn new() -> Self {
        let cur: Arc<Mutex<Option<Arc<Session>>>> = Default::default();
        let level: Arc<[AtomicU32; 2]> = Default::default();
        let mut rate = 48000;
        let stream = (|| {
            let d = cpal::default_host().default_output_device()?;
            let sc = d.default_output_config().ok()?;
            if sc.sample_format() != cpal::SampleFormat::F32 { return None; }
            let cfg: cpal::StreamConfig = sc.into();
            rate = cfg.sample_rate;
            let ch = cfg.channels as usize;
            let (c2, l2) = (cur.clone(), level.clone());
            let s = d.build_output_stream(cfg, move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                out.fill(0.0);
                let mut pk = [0.0f32; 2];
                if let Ok(g) = c2.try_lock() && let Some(s) = g.as_ref() && let Ok(mut r) = s.ring.try_lock() {
                    let n = (r.len() / 2).min(out.len() / ch);
                    for i in 0..n {
                        let (a, b) = (r.pop_front().unwrap(), r.pop_front().unwrap());
                        pk = [pk[0].max(a.abs()), pk[1].max(b.abs())];
                        if ch == 1 { out[i] = (a + b) * 0.5; } else { out[i * ch] = a; out[i * ch + 1] = b; }
                    }
                    s.played.fetch_add(if n == 0 && s.eof.load(Relaxed) { out.len() / ch } else { n } as u64, Relaxed);
                }
                for k in 0..2 { let o = f32::from_bits(l2[k].load(Relaxed)); l2[k].store(pk[k].max(o * 0.9).to_bits(), Relaxed); }
            }, |_| {}, None).ok()?;
            s.play().ok()?;
            Some(s)
        })();
        Player { _stream: stream, rate, cur, level, t0: 0.0, clock: None }
    }
    pub fn stop(&mut self) {
        if let Some(s) = self.cur.lock().unwrap().take() { s.kill(); }
        self.clock = None;
        for l in self.level.iter() { l.store(0, Relaxed); }
    }
    pub fn playing(&self) -> bool { self.clock.is_some() || self.cur.lock().unwrap().is_some() }
    /// Lance la lecture à `t`. `speed` ≠ 1 : navette sans son.
    pub fn play(&mut self, p: &Project, t: f64, speed: f64) {
        self.stop();
        self.t0 = t;
        if speed != 1.0 || self._stream.is_none() { self.clock = Some((Instant::now(), speed)); return; }
        let s = Arc::new(Session { ring: Default::default(), stop: AtomicBool::new(false), eof: AtomicBool::new(false), played: AtomicU64::new(0), child: Mutex::new(None) });
        let end = p.dur();
        let mut parts = vec![];
        let mut a = t;
        while a < end - 0.01 { let b = (a + 60.0).min(end); parts.push(graph(p, a, b, 0)); a = b; }
        let (s2, rate) = (s.clone(), self.rate);
        std::thread::spawn(move || {
            for (inp, f) in parts {
                if s2.stop.load(Relaxed) { return; }
                let mut c = ff();
                c.args(&inp).args([crate::plat::graph_opt(), &script(&f), "-map", "[aout]", "-ar", &rate.to_string(), "-ac", "2", "-f", "f32le", "pipe:1"]).stdout(Stdio::piped()).stderr(Stdio::null());
                let Ok(mut ch) = c.spawn() else { break };
                let mut o = ch.stdout.take().unwrap();
                *s2.child.lock().unwrap() = Some(ch);
                let mut b = [0u8; 8192];
                let mut left: Vec<u8> = vec![];
                loop {
                    if s2.stop.load(Relaxed) { s2.kill(); break; }
                    if s2.ring.lock().unwrap().len() > rate as usize * 3 { std::thread::sleep(Duration::from_millis(15)); continue; }
                    let Ok(n) = o.read(&mut b) else { break };
                    if n == 0 { break; }
                    left.extend_from_slice(&b[..n]);
                    let k = left.len() / 8 * 8;
                    s2.ring.lock().unwrap().extend(left[..k].chunks_exact(4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]])));
                    left.drain(..k);
                }
                if let Some(mut c) = s2.child.lock().unwrap().take() { let _ = c.kill(); let _ = c.wait(); }
            }
            s2.eof.store(true, Relaxed);
        });
        *self.cur.lock().unwrap() = Some(s);
    }
    pub fn time(&self) -> f64 {
        if let Some((i, sp)) = self.clock { return self.t0 + i.elapsed().as_secs_f64() * sp; }
        self.t0 + self.cur.lock().unwrap().as_ref().map_or(0.0, |s| s.played.load(Relaxed) as f64 / self.rate as f64)
    }
    pub fn levels(&self) -> [f32; 2] { [f32::from_bits(self.level[0].load(Relaxed)), f32::from_bits(self.level[1].load(Relaxed))] }
}

/// Voix off au micro -> fichier WAV mono 16 bits.
pub struct Recorder { _s: cpal::Stream, buf: Arc<Mutex<Vec<f32>>>, rate: u32, pub t0: f64 }
impl Recorder {
    pub fn start(t0: f64) -> Result<Self, String> {
        let d = cpal::default_host().default_input_device().ok_or("aucun micro trouvé")?;
        let sc = d.default_input_config().map_err(|e| e.to_string())?;
        if sc.sample_format() != cpal::SampleFormat::F32 { return Err("format du micro non géré".into()); }
        let cfg: cpal::StreamConfig = sc.into();
        let (rate, ch) = (cfg.sample_rate, cfg.channels as usize);
        let buf: Arc<Mutex<Vec<f32>>> = Default::default();
        let b2 = buf.clone();
        let s = d.build_input_stream(cfg, move |i: &[f32], _: &cpal::InputCallbackInfo| b2.lock().unwrap().extend(i.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32)), |_| {}, None).map_err(|e| e.to_string())?;
        s.play().map_err(|e| e.to_string())?;
        Ok(Recorder { _s: s, buf, rate, t0 })
    }
    pub fn secs(&self) -> f64 { self.buf.lock().unwrap().len() as f64 / self.rate as f64 }
    pub fn finish(self, path: &str) -> std::io::Result<()> {
        let b = self.buf.lock().unwrap();
        let n = b.len() as u32 * 2;
        let mut o = Vec::with_capacity(n as usize + 44);
        o.extend(b"RIFF"); o.extend((36 + n).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(1u16.to_le_bytes());
        o.extend(self.rate.to_le_bytes()); o.extend((self.rate * 2).to_le_bytes()); o.extend(2u16.to_le_bytes()); o.extend(16u16.to_le_bytes()); o.extend(b"data"); o.extend(n.to_le_bytes());
        for s in b.iter() { o.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
        std::fs::File::create(path)?.write_all(&o)
    }
}
