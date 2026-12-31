//! Détourage d'une personne, suivi des visages et recadrage automatique. Tout tourne sur le processeur,
//! une seule fois par clip ; le résultat est un petit fichier relu image par image, sans ffmpeg.
use crate::media::{Frame, ff};
use crate::model::*;
use crate::nn::{Net, T};
use crate::ops::{Ctl, Done, Job, fresh, spawn};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

const PERSON: &[u8] = include_bytes!("../assets/ia/personne.onnx");
const FACE: &[u8] = include_bytes!("../assets/ia/visage.onnx");
/// Processus légers utilisés : on laisse toujours de quoi monter pendant le calcul.
fn cores() -> usize { std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6) }

// ---------- lecture des images ----------
/// Donne à `f` les images RVB de la source entre `a` et `a + len`.
fn frames(ctl: &Ctl, m: &Media, a: f64, len: f64, fps: f64, w: usize, h: usize, mut f: impl FnMut(Vec<u8>) -> Result<(), String>) -> Result<usize, String> {
    let mut k = ff();
    k.args(["-hwaccel", "auto"]);
    if m.kind == Kind::Video { k.args(["-ss", &format!("{a:.4}"), "-t", &format!("{len:.4}")]); }
    k.args(["-i", &m.path, "-an", "-sn"]);
    if m.kind == Kind::Video { k.args(["-vf", &format!("fps={fps},scale={w}:{h}:flags=area")]); } else { k.args(["-frames:v", "1", "-vf", &format!("scale={w}:{h}:flags=area")]); }
    k.args(["-pix_fmt", "rgb24", "-f", "rawvideo", "-"]).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut ch = k.spawn().map_err(|_| crate::media::missing())?;
    let mut o = ch.stdout.take().unwrap();
    *ctl.child.lock().unwrap() = Some(ch);
    let mut n = 0;
    let mut r = Ok(());
    loop {
        let mut b = vec![0u8; w * h * 3];
        if o.read_exact(&mut b).is_err() { break; }
        n += 1;
        if ctl.stop.load(Relaxed) { r = Err("annulé".to_string()); break; }
        if let Err(e) = f(b) { r = Err(e); break; }
    }
    if let Some(mut c) = ctl.child.lock().unwrap().take() { let _ = c.kill(); let _ = c.wait(); }
    r?;
    if n == 0 { return Err("impossible de lire l'image de ce clip".into()); }
    Ok(n)
}
fn fit(m: &Media, edge: usize) -> (usize, usize) {
    let (w, h) = (m.w.max(2) as f64, m.h.max(2) as f64);
    let k = (edge as f64 / w.max(h)).min(1.0);
    (((w * k) as usize / 2 * 2).max(2), ((h * k) as usize / 2 * 2).max(2))
}
/// Partie de la source utile au clip, avec une seconde de marge pour les transitions et les retouches.
fn span(c: &Clip, m: &Media) -> (f64, f64) {
    if m.kind != Kind::Video { return (0.0, 1.0); }
    let (x, y) = (c.src_t(0.0), c.src_t(c.dur));
    let (a, b) = ((x.min(y) - 1.0).max(0.0), (x.max(y) + 1.0).min(m.dur.max(0.1)));
    (a, (b - a).max(0.05))
}
/// Applique `f` à chaque élément, sur plusieurs cœurs, en gardant l'ordre.
fn par<A: Sync, B: Send>(v: &[A], f: impl Fn(&A) -> B + Sync) -> Vec<B> {
    let n = cores().min(v.len()).max(1);
    let mut out: Vec<Option<B>> = (0..v.len()).map(|_| None).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(&mut out);
    std::thread::scope(|s| for _ in 0..n { s.spawn(|| loop { let i = next.fetch_add(1, Relaxed); let Some(a) = v.get(i) else { break }; let b = f(a); done.lock().unwrap()[i] = Some(b); }); });
    out.into_iter().flatten().collect()
}

// ---------- masque d'une personne ----------
#[derive(Clone, Copy, PartialEq, Debug)]
struct Rc { x: f32, y: f32, w: f32, h: f32 }
const ALL: Rc = Rc { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
/// Masque 256×256 de la zone `r` (0..1) de l'image.
fn person(net: &Net, px: &[u8], w: usize, h: usize, r: Rc) -> Vec<f32> {
    const N: usize = 256;
    let mut v = vec![0f32; 3 * N * N];
    // moyenne de 2×2 points : évite l'escalier quand la zone est plus grande que 256
    for j in 0..N { for i in 0..N {
        let mut s = [0f32; 3];
        for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
            let x = ((r.x + (i as f32 + dx) / N as f32 * r.w) * w as f32 - 0.5).clamp(0.0, w as f32 - 1.001);
            let y = ((r.y + (j as f32 + dy) / N as f32 * r.h) * h as f32 - 0.5).clamp(0.0, h as f32 - 1.001);
            let (x0, y0) = (x as usize, y as usize);
            let (fx, fy) = (x - x0 as f32, y - y0 as f32);
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            for (c, s) in s.iter_mut().enumerate() {
                let g = |x: usize, y: usize| px[(y * w + x) * 3 + c] as f32;
                *s += (g(x0, y0) * (1.0 - fx) + g(x1, y0) * fx) * (1.0 - fy) + (g(x0, y1) * (1.0 - fx) + g(x1, y1) * fx) * fy;
            }
        }
        for c in 0..3 { v[c * N * N + j * N + i] = s[c] / 1020.0; }
    } }
    net.run(T { d: vec![1, 3, N, N], v }).and_then(|mut o| o.pop()).map_or_else(|| vec![0.0; N * N], |t| t.v)
}
/// Boîte (0..1) de la personne dans un masque 256×256 de toute l'image.
fn bbox(m: &[f32]) -> Option<Rc> {
    let (mut x0, mut y0, mut x1, mut y1, mut n) = (256usize, 256usize, 0usize, 0usize, 0);
    for j in 0..256 { for i in 0..256 { if m[j * 256 + i] > 0.4 { n += 1; x0 = x0.min(i); x1 = x1.max(i + 1); y0 = y0.min(j); y1 = y1.max(j + 1); } } }
    (n > 90).then(|| Rc { x: x0 as f32 / 256.0, y: y0 as f32 / 256.0, w: (x1 - x0) as f32 / 256.0, h: (y1 - y0) as f32 / 256.0 })
}
fn union(a: Rc, b: Rc) -> Rc { let (x, y) = (a.x.min(b.x), a.y.min(b.y)); Rc { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y } }
/// Marge autour de la personne, et zone proche du carré pour ne pas la déformer.
fn grow(r: Rc, w: f32, h: f32) -> Rc {
    let (mut pw, mut ph) = (r.w * w * 1.3, r.h * h * 1.2);
    let s = pw.max(ph);
    pw = pw.max(s * 0.8).min(w); ph = ph.max(s * 0.8).min(h);
    let (cx, cy) = ((r.x + r.w / 2.0) * w, (r.y + r.h / 2.0) * h);
    let (x, y) = ((cx - pw / 2.0).clamp(0.0, w - pw), (cy - ph / 2.0).clamp(0.0, h - ph));
    Rc { x: x / w, y: y / h, w: pw / w, h: ph / h }
}
/// Remet le masque d'une zone à sa place dans une image `ow`×`oh`.
fn place(m: &[f32], r: Rc, ow: usize, oh: usize) -> Vec<f32> {
    let mut o = vec![0f32; ow * oh];
    for j in 0..oh { for i in 0..ow {
        let (x, y) = ((((i as f32 + 0.5) / ow as f32) - r.x) / r.w * 256.0 - 0.5, (((j as f32 + 0.5) / oh as f32) - r.y) / r.h * 256.0 - 0.5);
        if x < -0.5 || y < -0.5 || x > 255.5 || y > 255.5 { continue; }
        let (x, y) = (x.clamp(0.0, 254.999), y.clamp(0.0, 254.999));
        let (x0, y0) = (x as usize, y as usize);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let g = |x: usize, y: usize| m[y * 256 + x];
        o[j * ow + i] = (g(x0, y0) * (1.0 - fx) + g(x0 + 1, y0) * fx) * (1.0 - fy) + (g(x0, y0 + 1) * (1.0 - fx) + g(x0 + 1, y0 + 1) * fx) * fy;
    } }
    o
}

// ---------- fichier de masques : 32 niveaux, plages compressées ----------
const MAG: &[u8; 6] = b"BMAT1\n";
struct Out { f: std::io::BufWriter<File> }
impl Out {
    fn new(p: &str, w: usize, h: usize, fps: f64, a: f64) -> std::io::Result<Out> {
        let mut f = std::io::BufWriter::new(File::create(p)?);
        f.write_all(MAG)?; f.write_all(&(w as u16).to_le_bytes())?; f.write_all(&(h as u16).to_le_bytes())?; f.write_all(&fps.to_le_bytes())?; f.write_all(&a.to_le_bytes())?;
        Ok(Out { f })
    }
    fn put(&mut self, m: &[f32]) -> std::io::Result<()> {
        let mut b: Vec<u8> = vec![];
        let q = |x: f32| (x.clamp(0.0, 1.0) * 31.0 + 0.5) as u8;
        let mut i = 0;
        while i < m.len() {
            let v = q(m[i]);
            let mut n = 1;
            while i + n < m.len() && q(m[i + n]) == v { n += 1; }
            i += n;
            // 5 bits de valeur ; les plages longues ajoutent des octets
            if n <= 6 { b.push(v << 3 | n as u8); } else { b.push(v << 3); let mut k = n; loop { let x = (k & 127) as u8; k >>= 7; b.push(if k > 0 { x | 128 } else { x }); if k == 0 { break; } } }
        }
        self.f.write_all(&(b.len() as u32).to_le_bytes())?;
        self.f.write_all(&b)
    }
}
fn unpack(b: &[u8], n: usize) -> Vec<u8> {
    let mut o = Vec::with_capacity(n * 4);
    let mut i = 0;
    while i < b.len() && o.len() < n * 4 {
        let (v, mut k) = ((b[i] >> 3) as u32 * 255 / 31, (b[i] & 7) as usize);
        i += 1;
        if k == 0 { let mut s = 0; while i < b.len() { let x = b[i]; i += 1; k |= ((x & 127) as usize) << s; s += 7; if x < 128 || s > 28 { break; } } }
        for _ in 0..k.min(n - o.len() / 4) { o.extend_from_slice(&[v as u8, v as u8, v as u8, 255]); }
    }
    o.resize(n * 4, 0);
    o
}
struct Mat { f: File, w: u32, h: u32, fps: f64, a: f64, at: Vec<(u64, u32)>, cur: Option<(usize, Arc<Frame>)>, used: Instant }
impl Mat {
    fn open(p: &str) -> Option<Mat> {
        let mut f = File::open(p).ok()?;
        let len = f.metadata().ok()?.len();
        let mut h = [0u8; 26];
        f.read_exact(&mut h).ok()?;
        if &h[..6] != MAG { return None; }
        let mut at = vec![];
        let mut o = 26u64;
        let mut r = std::io::BufReader::new(&f);
        while o + 4 <= len {
            let mut l = [0u8; 4];
            r.read_exact(&mut l).ok()?;
            let l = u32::from_le_bytes(l);
            if o + 4 + l as u64 > len { break; }
            at.push((o + 4, l));
            r.seek_relative(l as i64).ok()?;
            o += 4 + l as u64;
        }
        drop(r);
        (!at.is_empty()).then(|| Mat { f, w: u16::from_le_bytes([h[6], h[7]]) as u32, h: u16::from_le_bytes([h[8], h[9]]) as u32, fps: f64::from_le_bytes(h[10..18].try_into().unwrap()), a: f64::from_le_bytes(h[18..26].try_into().unwrap()), at, cur: None, used: Instant::now() })
    }
    fn get(&mut self, st: f64) -> Option<Arc<Frame>> {
        static KEY: AtomicU64 = AtomicU64::new(1 << 40);
        self.used = Instant::now();
        let i = (((st - self.a) * self.fps + 0.01).max(0.0) as usize).min(self.at.len() - 1);
        if let Some((k, f)) = &self.cur && *k == i { return Some(f.clone()); }
        let (o, l) = self.at[i];
        let mut b = vec![0u8; l as usize];
        self.f.seek(SeekFrom::Start(o)).ok()?;
        self.f.read_exact(&mut b).ok()?;
        let f = Arc::new(Frame { w: self.w, h: self.h, px: unpack(&b, (self.w * self.h) as usize), key: KEY.fetch_add(1, Relaxed) });
        self.cur = Some((i, f.clone()));
        Some(f)
    }
}
/// Visage à un instant : boîte (cx, cy, l, h) puis œil, œil, nez, coins de la bouche — tout en 0..1 de l'image.
pub type Face = [f32; 14];
#[derive(serde::Serialize, serde::Deserialize)]
struct Faces { a: f64, fps: f64, v: Vec<(u32, Vec<Vec<f32>>)> }
impl Faces {
    fn get(&self, st: f64) -> Vec<Face> {
        let x = ((st - self.a) * self.fps).max(0.0);
        let mut o: Vec<Face> = self.v.iter().filter_map(|(i0, v)| {
            let y = x - *i0 as f64;
            if y < -0.6 || y > v.len() as f64 - 0.4 || v.is_empty() { return None; }
            let y = y.clamp(0.0, v.len() as f64 - 1.0);
            let (i, k) = (y as usize, y.fract() as f32);
            let (p, q) = (&v[i], &v[(i + 1).min(v.len() - 1)]);
            Some(std::array::from_fn(|j| p.get(j).copied().unwrap_or(0.0) * (1.0 - k) + q.get(j).copied().unwrap_or(0.0) * k))
        }).collect();
        o.sort_by(|a, b| (b[2] * b[3]).total_cmp(&(a[2] * a[3])));
        o.truncate(4);
        o
    }
}
/// Fichiers d'analyse ouverts ; refermés dès qu'on ne s'en sert plus.
#[derive(Default)]
pub struct Store { m: HashMap<String, Option<Mat>>, f: HashMap<String, (Option<Faces>, Instant)> }
/// « chemin|média » : ignoré si le clip a changé de source depuis l'analyse.
fn of<'a>(c: &'a Clip, k: &str) -> Option<&'a str> { let (p, m) = c.st(k).rsplit_once('|')?; (m.parse() == Ok(c.media)).then_some(p) }
pub fn has(c: &Clip, k: &str) -> bool { of(c, k).is_some_and(|p| std::path::Path::new(p).exists()) }
impl Store {
    pub fn matte(&mut self, c: &Clip, t: f64) -> Option<Arc<Frame>> {
        let p = of(c, "matte")?;
        if !self.m.contains_key(p) { self.m.insert(p.into(), Mat::open(p)); }
        self.m.get_mut(p)?.as_mut()?.get(c.src_t(t))
    }
    pub fn faces(&mut self, c: &Clip, t: f64) -> Vec<Face> {
        let Some(p) = of(c, "faces") else { return vec![] };
        let e = self.f.entry(p.into()).or_insert_with(|| (std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()), Instant::now()));
        e.1 = Instant::now();
        e.0.as_ref().map_or(vec![], |f| f.get(c.src_t(t)))
    }
    pub fn sweep(&mut self) {
        self.m.retain(|_, m| m.as_ref().is_some_and(|m| m.used.elapsed().as_secs() < 20));
        self.f.retain(|_, f| f.1.elapsed().as_secs() < 20);
    }
}

/// Détoure la personne du clip, une fois pour toutes.
pub fn cutout(c: &Clip, m: &Media) -> Job {
    let (c, m) = (c.clone(), m.clone());
    spawn("Détourage", move |ctl| {
        let net = Net::load(PERSON).ok_or("modèle illisible")?;
        let (a, len) = span(&c, &m);
        let fps = if m.kind == Kind::Video { m.fps.clamp(1.0, 30.0) } else { 1.0 };
        let (w, h) = fit(&m, 640);
        let (ow, oh) = fit(&m, 400);
        let total = (len * fps).max(1.0);
        let out = fresh("Fichiers", &format!("{} détourage", c.name), "masque");
        let mut o = Out::new(&out, ow, oh, fps, a).map_err(|e| e.to_string())?;
        let (mut buf, mut last, mut seen, mut n) = (vec![], None::<Rc>, 0u32, 0usize);
        let mut tail: Vec<Vec<f32>> = vec![]; // deux derniers masques, pour lisser sans traîner
        let mut batch = |b: &mut Vec<Vec<u8>>, end: bool| -> Result<(), String> {
            if !b.is_empty() {
                // où est la personne ? un coup d'œil d'ensemble toutes les 6 images
                let ks: Vec<usize> = (0..b.len()).step_by(6).chain([b.len() - 1]).collect();
                let bx = par(&ks, |k| bbox(&person(&net, &b[*k], w, h, ALL)));
                let zone = |i: usize| -> Option<Rc> {
                    let mut r: Option<Rc> = None;
                    for (k, x) in ks.iter().zip(&bx) { if k.abs_diff(i) <= 6 && let Some(x) = x { r = Some(r.map_or(*x, |r| union(r, *x))); } }
                    if i < 6 && let Some(l) = last && r.is_some() { r = r.map(|r| union(r, l)); }
                    r
                };
                let ix: Vec<usize> = (0..b.len()).collect();
                let ms = par(&ix, |i| zone(*i).map_or_else(|| vec![0.0; ow * oh], |r| { let r = grow(r, w as f32, h as f32); place(&person(&net, &b[*i], w, h, r), r, ow, oh) }));
                seen += bx.iter().flatten().count() as u32;
                last = bx.last().copied().flatten();
                n += b.len();
                ctl.set(n as f64 / total);
                b.clear();
                tail.extend(ms);
            }
            let stop = if end { tail.len() } else { tail.len().saturating_sub(1) };
            // la première image de `tail` a déjà été écrite, sauf au tout début
            let start = if o_first(&mut o)? { 0 } else { 1 };
            for i in start..stop {
                let (p, q) = (&tail[i.saturating_sub(1)], &tail[(i + 1).min(tail.len() - 1)]);
                let v: Vec<f32> = tail[i].iter().zip(p.iter().zip(q)).map(|(x, (p, q))| if (p - q).abs() < 0.25 { (x + p + q) / 3.0 } else { *x }).collect();
                o.put(&v).map_err(|e| e.to_string())?;
            }
            if stop > 0 { tail.drain(..stop - 1); }
            Ok(())
        };
        let r = frames(ctl, &m, a, len, fps, w, h, |f| { buf.push(f); if buf.len() == 24 { batch(&mut buf, false) } else { Ok(()) } }).and_then(|_| batch(&mut buf, true));
        let r = r.and_then(|_| o.f.flush().map_err(|e| e.to_string())).and_then(|_| if seen == 0 { Err("aucune personne trouvée dans ce clip".into()) } else { Ok(()) });
        drop(o);
        if let Err(e) = r { let _ = std::fs::remove_file(&out); return Err(e); }
        Ok(Done::Matte(c.id, format!("{out}|{}", c.media)))
    })
}
fn o_first(o: &mut Out) -> Result<bool, String> { o.f.stream_position().map(|p| p <= 26).map_err(|e| e.to_string()) }

// ---------- visages ----------
/// Visages trouvés dans une image RVB (0..1), le score en dernier.
fn detect(net: &Net, px: &[u8], w: usize, h: usize) -> Vec<(Face, f32)> {
    let n = w.max(h).div_ceil(32) * 32;
    let mut v = vec![0f32; 3 * n * n];
    for j in 0..h { for i in 0..w { for c in 0..3 { v[c * n * n + j * n + i] = px[(j * w + i) * 3 + 2 - c] as f32; } } }
    let Some(o) = net.run(T { d: vec![1, 3, n, n], v }) else { return vec![] };
    let mut r: Vec<(Face, f32)> = vec![];
    for (k, s) in [8usize, 16, 32].into_iter().enumerate() {
        let g = n / s;
        let (cl, ob, bb, kp) = (&o[k].v, &o[k + 3].v, &o[k + 6].v, &o[k + 9].v);
        for i in 0..g * g {
            let sc = (cl[i].clamp(0.0, 1.0) * ob[i].clamp(0.0, 1.0)).sqrt();
            if sc < 0.6 { continue; }
            let (x, y, s) = ((i % g) as f32, (i / g) as f32, s as f32);
            let mut f: Face = [0.0; 14];
            f[0] = (x + bb[i * 4]) * s; f[1] = (y + bb[i * 4 + 1]) * s; f[2] = bb[i * 4 + 2].exp() * s; f[3] = bb[i * 4 + 3].exp() * s;
            for p in 0..5 { f[4 + p * 2] = (kp[i * 10 + p * 2] + x) * s; f[5 + p * 2] = (kp[i * 10 + p * 2 + 1] + y) * s; }
            for (q, x) in f.iter_mut().enumerate() { *x /= if q % 2 == 0 { w as f32 } else { h as f32 }; }
            r.push((f, sc));
        }
    }
    r.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut keep: Vec<(Face, f32)> = vec![];
    for f in r { if keep.len() < 12 && keep.iter().all(|k| iou(&k.0, &f.0) < 0.3) { keep.push(f); } }
    keep
}
fn iou(a: &Face, b: &Face) -> f32 {
    let o = |i: usize| ((a[i] + a[i + 2] / 2.0).min(b[i] + b[i + 2] / 2.0) - (a[i] - a[i + 2] / 2.0).max(b[i] - b[i + 2] / 2.0)).max(0.0);
    let n = o(0) * o(1);
    n / (a[2] * a[3] + b[2] * b[3] - n).max(1e-9)
}
/// Suit les visages de `a` à `a + len` ; chaque piste est lissée et sans trou de moins d'une demi-seconde.
fn follow(ctl: &Ctl, m: &Media, a: f64, len: f64, fps: f64) -> Result<Faces, String> {
    let net = Net::load(FACE).ok_or("modèle illisible")?;
    let (w, h) = fit(m, 320);
    let mut all: Vec<Vec<(Face, f32)>> = vec![];
    let mut buf = vec![];
    let mut go = |b: &mut Vec<Vec<u8>>| { all.extend(par(b, |f| detect(&net, f, w, h))); b.clear(); ctl.set(all.len() as f64 / (len * fps).max(1.0)); };
    frames(ctl, m, a, len, fps, w, h, |f| { buf.push(f); if buf.len() == 16 { go(&mut buf); } Ok(()) })?;
    go(&mut buf);
    // liaison d'image en image
    let mut tr: Vec<(usize, Vec<Option<Face>>)> = vec![];
    for (i, fs) in all.iter().enumerate() {
        let mut free: Vec<&(Face, f32)> = fs.iter().filter(|f| f.1 > 0.6).collect();
        for t in tr.iter_mut() {
            let gap = t.1.iter().rev().take_while(|x| x.is_none()).count();
            if gap as f64 > fps * 0.7 { continue; }
            let l = t.1.iter().rev().flatten().next().copied().unwrap();
            let best = free.iter().enumerate().map(|(k, f)| (k, (f.0[0] - l[0]).hypot(f.0[1] - l[1]) / l[2].max(l[3]).max(0.01) + (f.0[2] / l[2].max(1e-3)).ln().abs() * 0.4)).min_by(|x, y| x.1.total_cmp(&y.1));
            match best { Some((k, d)) if d < 0.7 + gap as f32 * 0.1 => t.1.push(Some(free.swap_remove(k).0)), _ => t.1.push(None) }
        }
        for f in free { if f.1 > 0.7 { tr.push((i, vec![Some(f.0)])); } }
    }
    let one = all.len() == 1;
    let v = tr.into_iter().filter_map(|(i0, v)| {
        let last = v.iter().rposition(|x| x.is_some())?;
        let v = &v[..=last];
        if !one && v.iter().flatten().count() < 3 { return None; }
        // trous comblés en ligne droite
        let mut q: Vec<Face> = vec![];
        for i in 0..v.len() { q.push(match v[i] { Some(f) => f, None => { let p = (0..i).rev().find(|k| v[*k].is_some()).unwrap(); let n = (i..v.len()).find(|k| v[*k].is_some()).unwrap(); let k = (i - p) as f32 / (n - p) as f32; let (x, y) = (v[p].unwrap(), v[n].unwrap()); std::array::from_fn(|j| x[j] * (1.0 - k) + y[j] * k) } }); }
        let sm = (0..q.len()).map(|i| (0..14).map(|j| {
            let (mut s, mut n) = (0.0, 0.0);
            for (d, w) in [(-2i32, 0.4f32), (-1, 0.8), (0, 1.0), (1, 0.8), (2, 0.4)] { let k = i as i32 + d; if k >= 0 && (k as usize) < q.len() { s += q[k as usize][j] * w; n += w; } }
            (s / n * 1e5).round() / 1e5
        }).collect()).collect();
        Some((i0 as u32, sm))
    }).collect();
    Ok(Faces { a, fps, v })
}
pub fn faces(c: &Clip, m: &Media) -> Job {
    let (c, m) = (c.clone(), m.clone());
    spawn("Analyse du visage", move |ctl| {
        let (a, len) = span(&c, &m);
        let f = follow(ctl, &m, a, len, if m.kind == Kind::Video { m.fps.clamp(1.0, 15.0) } else { 1.0 })?;
        if f.v.is_empty() { return Err("aucun visage trouvé dans ce clip".into()); }
        let out = fresh("Fichiers", &format!("{} visages", c.name), "json");
        std::fs::write(&out, serde_json::to_vec(&f).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        Ok(Done::Faces(c.id, format!("{out}|{}", c.media), f.v.len()))
    })
}
/// Trajectoire du sujet principal, en temps source : visage s'il y en a un, sinon la personne.
pub fn reframe(c: &Clip, m: &Media) -> Job {
    let (c, m) = (c.clone(), m.clone());
    spawn("Recadrage automatique", move |ctl| {
        let (x, y) = (c.src_t(0.0), c.src_t(c.dur));
        let (a, len) = (x.min(y), (x - y).abs().max(0.05));
        let fps = if m.kind == Kind::Video { 5.0 } else { 1.0 };
        let f = follow(ctl, &m, a, len, fps)?;
        let n = ((len * fps).ceil() as usize).max(1);
        let mut v: Vec<Option<(f32, f32)>> = vec![None; n];
        let mut was: Option<(f32, f32)> = None;
        for (i, o) in v.iter_mut().enumerate() {
            let fs = f.get(a + i as f64 / fps);
            // le plus grand visage, mais on ne saute pas d'une personne à l'autre pour rien
            let best = fs.iter().max_by(|p, q| { let k = |f: &Face| f[2] * f[3] * if was.is_some_and(|w| (w.0 - f[0]).abs() < f[2]) { 1.8 } else { 1.0 }; k(p).total_cmp(&k(q)) });
            if let Some(b) = best { *o = Some((b[0], b[1] + b[3] * 0.35)); was = *o; }
        }
        if v.iter().flatten().count() * 3 < n {
            let net = Net::load(PERSON).ok_or("modèle illisible")?;
            let (w, h) = fit(&m, 256);
            let mut i = 0;
            frames(ctl, &m, a, len, fps, w, h, |p| {
                if i < n && v[i].is_none() && let Some(b) = bbox(&person(&net, &p, w, h, ALL)) { v[i] = Some((b.x + b.w / 2.0, b.y + b.h * 0.3)); }
                i += 1; ctl.set(i as f64 / n as f64); Ok(())
            })?;
        }
        let Some(first) = v.iter().flatten().next().copied() else { return Err("aucune personne trouvée à suivre".into()) };
        let mut l = first;
        let q: Vec<(f32, f32)> = v.into_iter().map(|p| { if let Some(p) = p { l = p; } l }).collect();
        // la caméra ne bouge que si le sujet s'éloigne vraiment, puis glisse
        let mut cam = q[0];
        let cut: Vec<(f32, f32)> = q.iter().map(|p| { for (c, p, d) in [(&mut cam.0, p.0, 0.05), (&mut cam.1, p.1, 0.08)] { let e = p - *c; if e.abs() > d { *c += e - d * e.signum(); } } cam }).collect();
        let sm = (0..n).map(|i| { let r = &cut[i.saturating_sub(4)..(i + 5).min(n)]; let k = r.len() as f32; (a + i as f64 / fps, r.iter().map(|p| p.0).sum::<f32>() / k, r.iter().map(|p| p.1).sum::<f32>() / k) }).collect();
        Ok(Done::Reframe(c.id, sm))
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plages() {
        let m: Vec<f32> = (0..5000).map(|i| if i < 3000 { 0.0 } else if i < 3010 { (i - 3000) as f32 / 9.0 } else { 1.0 }).collect();
        let p = std::env::temp_dir().join("bouture-test.masque");
        let p = p.to_str().unwrap();
        let mut o = Out::new(p, 100, 50, 25.0, 2.0).unwrap();
        o.put(&m).unwrap(); o.put(&vec![1.0; 5000]).unwrap();
        o.f.flush().unwrap();
        let mut r = Mat::open(p).unwrap();
        let f = r.get(2.0).unwrap();
        for (i, x) in m.iter().enumerate() { assert!((f.px[i * 4] as f32 / 255.0 - x).abs() < 0.02, "{i}"); }
        assert!(r.get(2.05).unwrap().px.iter().all(|x| *x == 255));
        assert_eq!(r.get(99.0).unwrap().w, 100);
    }
}
