//! Voix : nettoyage par réseau de neurones (RNNoise) et repérage des hésitations (« euh », « mmm »).
use crate::{media::{cmd, ff}, model::*, ops::{fresh, spawn, Ctl, Done, Job}};
use std::io::{Read, Write};
use std::process::Stdio;

/// Garde la voix et retire tout le reste. Lecture et écriture au fil de l'eau : quelques Mo de mémoire, quelle que soit la durée.
pub fn voix_ia(c: &Clip, m: &Media) -> Option<Job> {
    if !m.audio { return None; }
    let (id, path, a) = (c.id, m.path.clone(), (c.inp - 1.0).max(0.0));
    let len = (c.inp + c.src_len() + 1.0).min(if m.dur > 0.0 { m.dur } else { 1e9 }) - a;
    let inp = c.inp - a;
    let stem = format!("{} voix seule", std::path::Path::new(&m.path).file_stem()?.to_string_lossy());
    Some(spawn("Isoler la voix", move |ctl| {
        let out = fresh("Fichiers", &stem, "m4a");
        clean(ctl, &path, a, len, &out)?;
        Ok(Done::Replace { clip: id, path: out, inp })
    }))
}
fn clean(ctl: &Ctl, path: &str, a: f64, len: f64, out: &str) -> Result<(), String> {
    use nnnoiseless::DenoiseState;
    const N: usize = DenoiseState::FRAME_SIZE;
    let mut dec = ff().args(["-ss", &format!("{a:.4}"), "-t", &format!("{len:.4}"), "-i", path, "-vn", "-ac", "2", "-ar", "48000", "-f", "s16le", "-"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("ffmpeg introuvable : {e}"))?;
    let mut enc = cmd("ffmpeg").args(["-v", "error", "-nostdin", "-y", "-f", "s16le", "-ar", "48000", "-ac", "2", "-i", "pipe:0", "-c:a", "aac", "-b:a", "192k", out]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let (mut r, mut w) = (dec.stdout.take().unwrap(), enc.stdin.take().unwrap());
    let mut st = [DenoiseState::new(), DenoiseState::new()];
    let (mut buf, mut ib, mut ob) = (vec![0u8; N * 4], vec![0.0f32; N], [vec![0.0f32; N], vec![0.0f32; N]]);
    let (mut k, mut end) = (0usize, false);
    while !end {
        if ctl.stop.load(std::sync::atomic::Ordering::Relaxed) { let _ = dec.kill(); break; }
        let mut got = 0;
        while got < buf.len() { match r.read(&mut buf[got..]) { Ok(0) | Err(_) => break, Ok(n) => got += n } }
        if got < buf.len() { buf[got..].fill(0); end = true; }
        for ch in 0..2 {
            for i in 0..N { let o = i * 4 + ch * 2; ib[i] = i16::from_le_bytes([buf[o], buf[o + 1]]) as f32; }
            st[ch].process_frame(&mut ob[ch], &ib);
        }
        // la sortie du réseau a une trame de retard
        if k > 0 {
            for i in 0..N { for ch in 0..2 { let v = (ob[ch][i].clamp(-32768.0, 32767.0) as i16).to_le_bytes(); let o = i * 4 + ch * 2; buf[o] = v[0]; buf[o + 1] = v[1]; } }
            if w.write_all(&buf).is_err() { break; }
        }
        k += 1;
        if k % 50 == 0 { ctl.set(k as f64 * 0.01 / len.max(0.01)); }
    }
    drop(w); drop(r);
    let _ = dec.wait();
    match enc.wait() { Ok(s) if s.success() && k > 1 => Ok(()), _ => Err("le son n'a pas pu être traité".into()) }
}

pub fn hesitations(c: &Clip, m: &Media) -> Job {
    let (id, path, a, len) = (c.id, m.path.clone(), c.inp, c.src_len());
    spawn("Recherche des « euh »", move |ctl| {
        let o = ff().args(["-ss", &format!("{a:.4}"), "-t", &format!("{len:.4}"), "-i", &path, "-vn", "-ac", "1", "-ar", "8000", "-f", "s16le", "-"]).output().map_err(|e| e.to_string())?;
        if o.stdout.is_empty() { return Err("pas de son".into()); }
        ctl.set(0.5);
        let s: Vec<f32> = o.stdout.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        Ok(Done::Silences(id, trouve(&s).into_iter().map(|(x, y)| (a + x, a + y)).collect(), "hésitation"))
    })
}
struct Tr { db: f32, voix: f32, f0: f32, env: [f32; 36], f1: f32, f2: f32, haut: f32 }
/// Une trame de 40 ms : énergie, hauteur, enveloppe (prédiction linéaire) et deux premières résonances.
fn trame(x: &[f32]) -> Tr {
    let n = x.len();
    let e: f32 = x.iter().map(|v| v * v).sum::<f32>() / n as f32;
    let db = 10.0 * (e + 1e-10).log10();
    let mut t = Tr { db, voix: 0.0, f0: 0.0, env: [0.0; 36], f1: 0.0, f2: 0.0, haut: 0.0 };
    if db < -55.0 { return t; }
    let mut best = (0.0f32, 0usize);
    for l in 20..=100 {
        let (mut c, mut p, mut q) = (0.0, 1e-9, 1e-9);
        for i in 0..n - l { c += x[i] * x[i + l]; p += x[i] * x[i]; q += x[i + l] * x[i + l]; }
        let r = c / (p * q as f32).sqrt();
        // le plus court retard l'emporte à égalité : évite de confondre une note et son octave
        if r > best.0 + 0.03 { best = (r, l); }
    }
    t.voix = best.0; t.f0 = if best.1 > 0 { 8000.0 / best.1 as f32 } else { 0.0 };
    const P: usize = 10;
    let y: Vec<f32> = (0..n).map(|i| (x[i] - 0.95 * if i > 0 { x[i - 1] } else { 0.0 }) * (0.54 - 0.46 * (2.0 * std::f32::consts::PI * i as f32 / (n - 1) as f32).cos())).collect();
    let mut r = [0.0f64; P + 1];
    for (l, r) in r.iter_mut().enumerate() { *r = (0..n - l).map(|i| y[i] as f64 * y[i + l] as f64).sum(); }
    r[0] = r[0] * 1.0001 + 1e-9;
    let (mut a, mut er) = ([0.0f64; P + 1], r[0]);
    a[0] = 1.0;
    for i in 1..=P {
        let k = -(0..i).map(|j| a[j] * r[i - j]).sum::<f64>() / er;
        let b = a;
        for j in 1..=i { a[j] = b[j] + k * b[i - j]; }
        er *= 1.0 - k * k;
    }
    let (mut lo, mut hi) = (0.0, 0.0);
    let fr = |i: usize| 150.0 + i as f64 * 100.0;
    for i in 0..36 {
        let w = 2.0 * std::f64::consts::PI * fr(i) / 8000.0;
        let (mut re, mut im) = (0.0, 0.0);
        for (j, a) in a.iter().enumerate() { re += a * (w * j as f64).cos(); im -= a * (w * j as f64).sin(); }
        let p = 1.0 / (re * re + im * im).max(1e-12);
        t.env[i] = 10.0 * p.log10() as f32;
        if fr(i) < 800.0 { lo += p } else { hi += p }
    }
    t.haut = (hi / (lo + hi)) as f32;
    let m = t.env.iter().sum::<f32>() / 36.0;
    for v in &mut t.env { *v -= m; }
    let mut pk = (1..35).filter(|&i| t.env[i] >= t.env[i - 1] && t.env[i] > t.env[i + 1]).map(|i| { let (a, b, c) = (t.env[i - 1], t.env[i], t.env[i + 1]); fr(i) as f32 + 50.0 * (a - c) / (a - 2.0 * b + c).min(-1e-3) });
    t.f1 = pk.next().unwrap_or(0.0); t.f2 = pk.find(|f| *f > t.f1 + 300.0).unwrap_or(0.0);
    t
}
/// Son tenu, de hauteur stable, au timbre neutre (« euh ») ou bouche fermée (« mmm »).
fn trouve(s: &[f32]) -> Vec<(f64, f64)> {
    const W: usize = 320;
    const H: usize = 80;
    if s.len() < W * 4 { return vec![]; }
    let v: Vec<Tr> = (0..(s.len() - W) / H).map(|i| trame(&s[i * H..i * H + W])).collect();
    let mut d: Vec<f32> = v.iter().map(|t| t.db).collect(); d.sort_by(f32::total_cmp);
    let (fond, fort) = (d[d.len() / 20], d[d.len() * 95 / 100]);
    let seuil = (fort - 24.0).max(fond + 6.0);
    let ecart = |a: &Tr, b: &Tr| (a.env.iter().zip(&b.env).map(|(x, y)| (x - y) * (x - y)).sum::<f32>() / 36.0).sqrt();
    let ok = |t: &Tr| t.db > seuil && t.voix > 0.6;
    let mut out: Vec<(f64, f64)> = vec![];
    let mut i = 0;
    while i < v.len() {
        if !ok(&v[i]) { i += 1; continue; }
        let mut j = i + 1;
        while j < v.len() && ok(&v[j]) && (v[j].f0 / v[j - 1].f0 - 1.0).abs() < 0.07 && ecart(&v[j], &v[j - 1]) < 4.5 && ecart(&v[j], &v[(i + j) / 2]) < 6.5 { j += 1; }
        let n = j - i;
        if n >= 24 {
            let med = |f: &dyn Fn(&Tr) -> f32| { let mut q: Vec<f32> = v[i..j].iter().map(f).collect(); q.sort_by(f32::total_cmp); q[n / 2] };
            let (f1, f2, haut) = (med(&|t| t.f1), med(&|t| t.f2), med(&|t| t.haut));
            let calme = |r: std::ops::Range<usize>| r.clone().filter(|&k| v.get(k).is_none_or(|t| t.db < seuil)).count() >= 6;
            let seul = i < 20 || calme(i.saturating_sub(20)..i) || calme(j..j + 20);
            let euh = (300.0..=680.0).contains(&f1) && (1050.0..=1950.0).contains(&f2);
            let mmm = f1 < 420.0 && haut < 0.12;
            if std::env::var("BOUTURE_EUH").is_ok() { eprintln!("{:.2}-{:.2} f0={:.0} f1={f1:.0} f2={f2:.0} haut={haut:.2} seul={seul}", i as f32 * 0.01, j as f32 * 0.01 + 0.04, v[i + n / 2].f0); }
            if (euh || mmm) && (n >= 42 || seul) {
                // étend jusqu'aux bords du son
                let (mut a, mut b) = (i, j - 1);
                while a > 0 && i - a < 12 && v[a - 1].db > seuil && ecart(&v[a - 1], &v[i + 2]) < 9.0 { a -= 1; }
                while b + 1 < v.len() && b + 1 - j < 12 && v[b + 1].db > seuil && ecart(&v[b + 1], &v[j - 3]) < 9.0 { b += 1; }
                let r = ((a * H) as f64 / 8000.0 + 0.01, (b * H + W) as f64 / 8000.0 - 0.01);
                match out.last_mut() { Some(l) if r.0 < l.1 + 0.06 => l.1 = r.1, _ => out.push(r) }
            }
        }
        i = j;
    }
    out
}
#[cfg(test)]
mod tests {
    #[test]
    fn euh() {
        let Ok(p) = std::env::var("BOUTURE_WAV") else { return };
        for p in p.split(';') {
            let o = crate::media::ff().args(["-i", p, "-ac", "1", "-ar", "8000", "-f", "s16le", "-"]).output().unwrap();
            let s: Vec<f32> = o.stdout.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
            println!("{p} → {:.2?}", super::trouve(&s));
        }
    }
}
