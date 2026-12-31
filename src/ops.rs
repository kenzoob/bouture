//! Traitements longs, en arrière-plan : stabilisation, fluidité, scènes, silences, battements,
//! sous-titres automatiques, voix de synthèse, suivi, enregistrement d'écran.
use crate::audio;
use crate::media::{cmd, ff};
use crate::model::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

pub enum Done {
    /// Nouveau fichier pour ce clip ; la source utile commence à `inp`.
    Replace { clip: u32, path: String, inp: f64 },
    /// Fichier à poser sur la timeline à `at`.
    Add { path: String, at: f64 },
    /// Temps source où couper.
    Scenes(u32, Vec<f64>),
    /// Intervalles source à retirer.
    Silences(u32, Vec<(f64, f64)>, &'static str),
    Beats(u32, Vec<f64>),
    /// Formes d'onde prêtes pour caler ces deux clips.
    Sync(Vec<u32>, Vec<(u32, Vec<u8>)>),
    Captions(Vec<(f64, f64, String, String)>),
    /// (clip cible, temps timeline, x, y) en unités de l'écran (−1..1).
    Track(u32, Vec<(f64, f32, f32)>),
    /// Copie légère pour l'aperçu : (source, copie).
    Proxy(String, String),
    File(String),
    Note(String),
    /// Silhouette de la personne prête pour ce clip.
    Matte(u32, String),
    /// Repères de visage : clip, fichier, nombre max de visages vus.
    Faces(u32, String, usize),
    /// Trajectoire du sujet : (temps source, x, y) en 0..1.
    Reframe(u32, Vec<(f64, f32, f32)>),
}
pub struct Ctl { pub p: AtomicU32, pub stop: AtomicBool, pub(crate) child: Mutex<Option<Child>> }
impl Ctl {
    pub(crate) fn set(&self, f: f64) { self.p.store((f.clamp(0.0, 1.0) * 1000.0) as u32, Relaxed); }
    pub fn cancel(&self) { self.stop.store(true, Relaxed); if let Some(c) = self.child.lock().unwrap().as_mut() { let _ = c.kill(); } }
}
pub struct Job { pub label: String, pub ctl: Arc<Ctl>, pub rx: Receiver<Result<Done, String>> }
impl Job { pub fn progress(&self) -> f32 { self.ctl.p.load(Relaxed) as f32 / 1000.0 } }

pub fn spawn(label: &str, f: impl FnOnce(&Ctl) -> Result<Done, String> + Send + 'static) -> Job {
    let (tx, rx) = channel();
    let ctl = Arc::new(Ctl { p: AtomicU32::new(0), stop: AtomicBool::new(false), child: Mutex::new(None) });
    let c = ctl.clone();
    std::thread::spawn(move || { let r = f(&c); let _ = tx.send(if c.stop.load(Relaxed) { Err("annulé".into()) } else { r }); });
    Job { label: label.into(), ctl, rx }
}
/// Dossier visible par l'utilisateur : Vidéos/Bouture/<sous-dossier>.
pub fn dir(sub: &str) -> PathBuf {
    let d = crate::plat::films().join(sub);
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn fresh(sub: &str, stem: &str, ext: &str) -> String {
    let d = dir(sub);
    let stem: String = stem.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).take(60).collect();
    (0..).map(|i| d.join(if i == 0 { format!("{stem}.{ext}") } else { format!("{stem} {i}.{ext}") })).find(|p| !p.exists()).unwrap().to_string_lossy().into()
}
/// Lance ffmpeg avec suivi de progression ; rend stdout (hors progression : stderr).
fn run(ctl: &Ctl, mut c: std::process::Command, total: f64, a: f64, b: f64) -> Result<(), String> {
    c.args(["-progress", "pipe:1"]).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut ch = c.spawn().map_err(|_| crate::media::missing())?;
    let (o, mut e) = (ch.stdout.take().unwrap(), ch.stderr.take().unwrap());
    *ctl.child.lock().unwrap() = Some(ch);
    let err = std::thread::spawn(move || { let mut s = vec![]; let _ = e.read_to_end(&mut s); String::from_utf8_lossy(&s).into_owned() });
    for l in BufReader::new(o).lines().map_while(Result::ok) {
        if let Some(v) = l.strip_prefix("out_time_us=").and_then(|v| v.parse::<f64>().ok()) { ctl.set(a + (b - a) * (v / 1e6 / total.max(0.01)).clamp(0.0, 1.0)); }
    }
    let st = ctl.child.lock().unwrap().take().unwrap().wait().map_err(|e| e.to_string())?;
    let msg = err.join().unwrap_or_default();
    if st.success() { Ok(()) } else { Err(msg.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("échec de ffmpeg").to_string()) }
}
fn tail_err(b: &[u8]) -> String { String::from_utf8_lossy(b).lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("échec").to_string() }

/// Copie 540p d'une vidéo lourde, pour un aperçu fluide. L'export lit toujours l'original.
pub fn proxy(src: String, out: PathBuf, name: &str, dur: f64) -> Job {
    spawn(&format!("Fichier léger : {name}"), move |ctl| {
        let tmp = out.with_extension("tmp.mp4");
        let mut c = ff();
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0040); }
        c.args(["-hwaccel", "auto", "-i", &src, "-an", "-sn", "-vf", "scale='if(gt(iw,ih),-2,540)':'if(gt(iw,ih),540,-2)',format=yuv420p", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "24", "-g", "15"]).arg(&tmp);
        let r = run(ctl, c, dur, 0.0, 1.0).and_then(|_| std::fs::rename(&tmp, &out).map_err(|e| e.to_string()));
        if r.is_err() { let _ = std::fs::remove_file(&tmp); }
        r.map(|_| Done::Proxy(src, out.to_string_lossy().into()))
    })
}

// ---------- traitements vidéo ----------
/// (id, nom, explication)
pub const VIDEO_OPS: &[(&str, &str, &str)] = &[
    ("stab1", "Stabiliser (léger)", "Garde le cadre, calme les tremblements"),
    ("stab2", "Stabiliser (recommandé)", "Recadre légèrement"),
    ("stab3", "Stabiliser (fort)", "Mouvement très lisse, recadrage plus serré"),
    ("bruit", "Réduire le bruit d'image", "Nettoie le grain des vidéos sombres"),
    ("scintille", "Supprimer le scintillement", "Néons, écrans, time-lapse"),
    ("fluide", "Ralenti fluide", "Crée les images manquantes (lent)"),
    ("flou", "Flou de mouvement", "Fond les images voisines"),
    ("nettete", "Agrandir et rendre net", "Double la définition, jusqu'à 4K"),
    ("karaoke", "Atténuer la voix", "Retire le centre stéréo ; approximatif"),
    ("voix_ia", "Isoler la voix (IA)", "Retire vent, ventilateur, rue, musique de fond"),
    ("voix", "Garder le centre", "Pour une chanson : garde le chant, approximatif"),
];
pub fn video_op(op: &str, c: &Clip, m: &Media, fps: f64) -> Option<Job> {
    if op == "voix_ia" { return crate::son::voix_ia(c, m); }
    let name = VIDEO_OPS.iter().find(|o| o.0 == op)?.1;
    let (id, path, op) = (c.id, m.path.clone(), op.to_string());
    let a = (c.inp - 1.0).max(0.0);
    let b = (c.inp + c.src_len() + 1.0).min(if m.dur > 0.0 { m.dur } else { 1e9 });
    let (len, inp, audio, sp, mw, src_fps) = (b - a, c.inp - a, m.audio, c.avg_speed(), m.w, m.fps);
    let stem = format!("{} {}", PathBuf::from(&m.path).file_stem()?.to_string_lossy(), op);
    let is_audio = matches!(op.as_str(), "karaoke" | "voix");
    if !is_audio && c.kind != Kind::Video { return None; }
    Some(spawn(name, move |ctl| {
        let tmp = std::env::temp_dir();
        let trf = format!("bouture-{}-{}.trf", std::process::id(), id);
        let input = |c: &mut std::process::Command| { c.current_dir(&tmp).args(["-ss", &format!("{a:.4}"), "-t", &format!("{len:.4}"), "-i", &path]); };
        if is_audio {
            let out = fresh("Fichiers", &stem, "m4a");
            let mut c = ff(); input(&mut c);
            c.args(["-vn", "-af", if op == "karaoke" { "aformat=channel_layouts=stereo,asplit[a][b];[a]lowpass=f=140[l];[b]highpass=f=140,pan=stereo|c0=c0-c1|c1=c1-c0[h];[l][h]amix=inputs=2:normalize=0" } else { "aformat=channel_layouts=stereo,dialoguenhance=original=0:enhance=2:voice=8,pan=stereo|c0=FC|c1=FC,highpass=f=90,lowpass=f=9000" }, "-c:a", "aac", "-b:a", "192k", &out]);
            run(ctl, c, len, 0.0, 1.0)?;
            return Ok(Done::Replace { clip: id, path: out, inp });
        }
        let mut from = 0.0;
        let vf = match op.as_str() {
            "stab1" | "stab2" | "stab3" => {
                let (sh, sm, zo) = match op.as_str() { "stab1" => (4, 10, "0:zoom=2"), "stab2" => (6, 20, "1"), _ => (9, 45, "1") };
                let mut c = ff(); input(&mut c);
                c.args(["-an", "-vf", &format!("vidstabdetect=shakiness={sh}:accuracy=12:result={trf}"), "-f", "null", "-"]);
                run(ctl, c, len, 0.0, 0.45)?;
                from = 0.45;
                format!("vidstabtransform=input={trf}:smoothing={sm}:optzoom={zo}:interpol=bilinear,unsharp=5:5:0.4")
            }
            "bruit" => "hqdn3d=4:3:9:8".into(),
            "scintille" => "deflicker=size=9:mode=pm".into(),
            "fluide" => format!("minterpolate=fps={:.3}:mi_mode=mci:mc_mode=aobmc:me_mode=bidir:me=epzs", (fps / sp.min(1.0)).clamp(src_fps.max(24.0) * 1.5, 240.0)),
            "flou" => "tmix=frames=4:weights='1 2 2 1'".into(),
            _ => { let w = (mw * 2).min(3840) / 2 * 2; format!("scale={w}:-2:flags=lanczos,cas=0.5,unsharp=5:5:0.5") }
        };
        let out = fresh("Fichiers", &stem, "mp4");
        let mut c = ff(); input(&mut c);
        c.args(["-vf", &vf, "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-g", "30", "-pix_fmt", "yuv420p"]);
        if audio { c.args(["-c:a", "aac", "-b:a", "192k"]); }
        c.arg(&out);
        let r = run(ctl, c, len, from, 1.0);
        let _ = std::fs::remove_file(tmp.join(&trf));
        r?;
        Ok(Done::Replace { clip: id, path: out, inp })
    }))
}

// ---------- analyses ----------
pub fn scenes(c: &Clip, m: &Media, th: f32) -> Job {
    let (id, path, a, len) = (c.id, m.path.clone(), c.inp, c.src_len());
    spawn("Détection des scènes", move |ctl| {
        let f = format!("bouture-sc-{}.txt", std::process::id());
        let tmp = std::env::temp_dir();
        let mut c = ff();
        c.current_dir(&tmp).args(["-ss", &format!("{a:.4}"), "-t", &format!("{len:.4}"), "-i", &path, "-an", "-vf", &format!("scale=320:-2,select='gt(scene,{th})',metadata=print:file={f}"), "-f", "null", "-"]);
        run(ctl, c, len, 0.0, 1.0)?;
        let s = std::fs::read_to_string(tmp.join(&f)).unwrap_or_default();
        let _ = std::fs::remove_file(tmp.join(&f));
        let v: Vec<f64> = s.lines().filter_map(|l| l.split("pts_time:").nth(1)?.trim().parse::<f64>().ok()).map(|t| a + t).collect();
        Ok(Done::Scenes(id, v))
    })
}
pub fn silences(c: &Clip, m: &Media, db: f32, min: f32) -> Job {
    let (id, path, a, len) = (c.id, m.path.clone(), c.inp, c.src_len());
    spawn("Recherche des silences", move |ctl| {
        ctl.set(0.3);
        let o = cmd("ffmpeg").args(["-hide_banner", "-nostats", "-nostdin", "-ss", &format!("{a:.4}"), "-t", &format!("{len:.4}"), "-i", &path, "-vn", "-af", &format!("silencedetect=noise={db}dB:d={min}"), "-f", "null", "-"]).output().map_err(|e| e.to_string())?;
        if !o.status.success() { return Err(tail_err(&o.stderr)); }
        let s = String::from_utf8_lossy(&o.stderr).into_owned();
        let num = |l: &str, k: &str| l.split(k).nth(1).and_then(|x| x.split_whitespace().next()?.parse::<f64>().ok());
        let (mut v, mut st) = (vec![], None);
        for l in s.lines() {
            if let Some(x) = num(l, "silence_start: ") { st = Some(x.max(0.0)); }
            if let Some(e) = num(l, "silence_end: ") && let Some(s) = st.take() { v.push((s, e)); }
        }
        if let Some(s) = st { v.push((s, len)); }
        // on garde une petite respiration autour de la voix
        Ok(Done::Silences(id, v.into_iter().map(|(s, e)| (a + if s < 0.01 { s } else { s + 0.08 }, a + if e > len - 0.01 { e } else { e - 0.08 })).filter(|x| x.1 - x.0 > 0.1).collect(), "silence"))
    })
}
pub fn beats(c: &Clip, m: &Media) -> Job {
    let (id, path, a, len) = (c.id, m.path.clone(), c.inp, c.src_len());
    spawn("Détection des battements", move |ctl| {
        let o = ff().args(["-ss", &format!("{a:.4}"), "-t", &format!("{len:.4}"), "-i", &path, "-vn", "-ac", "1", "-ar", "11025", "-f", "s16le", "-"]).output().map_err(|e| e.to_string())?;
        if o.stdout.is_empty() { return Err("pas de son".into()); }
        ctl.set(0.6);
        let s: Vec<f32> = o.stdout.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        Ok(Done::Beats(id, beat_track(&s, 11025.0).into_iter().map(|t| a + t).collect()))
    })
}
/// Attaques d'énergie (grave + large bande), tempo par autocorrélation, puis suivi par programmation dynamique.
pub fn beat_track(s: &[f32], sr: f32) -> Vec<f64> {
    let hop = 128usize;
    let fr = sr / hop as f32;
    let (mut lp, mut env) = (0.0f32, vec![]);
    let k = 1.0 - (-2.0 * std::f32::consts::PI * 160.0 / sr).exp();
    for h in s.chunks(hop) {
        let (mut lo, mut all) = (0.0, 0.0);
        for x in h { lp += k * (x - lp); lo += lp * lp; all += x * x; }
        env.push(((1.0 + 1e4 * lo / hop as f32).ln(), (1.0 + 1e4 * all / hop as f32).ln()));
    }
    let n = env.len();
    if n < 64 { return vec![]; }
    let mut on: Vec<f32> = (0..n).map(|i| { let j = i.saturating_sub(3); (env[i].0 - env[j].0).max(0.0) + 0.5 * (env[i].1 - env[j].1).max(0.0) }).collect();
    let w = (fr * 0.5) as usize;
    let mean: Vec<f32> = (0..n).map(|i| { let r = i.saturating_sub(w)..(i + w).min(n); let l = r.len() as f32; on[r].iter().sum::<f32>() / l }).collect();
    for i in 0..n { on[i] = (on[i] - mean[i]).max(0.0); }
    let (lo, hi) = ((fr * 60.0 / 180.0) as usize, (fr * 60.0 / 60.0) as usize);
    let best = (lo..=hi.min(n / 2)).map(|l| { let c: f32 = (l..n).map(|i| on[i] * on[i - l]).sum::<f32>() / (n - l) as f32; let bpm = fr * 60.0 / l as f32; (l, c * (-0.5 * ((bpm / 115.0).log2() / 0.8).powi(2)).exp()) }).max_by(|a, b| a.1.total_cmp(&b.1));
    let Some((per, sc)) = best else { return vec![] };
    if sc <= 0.0 { return vec![]; }
    let (mut score, mut prev) = (on.clone(), vec![usize::MAX; n]);
    let mx = on.iter().cloned().fold(0.0, f32::max);
    for i in per / 2..n {
        let r = i.saturating_sub(per * 2)..=i - per / 2;
        if let Some((j, v)) = r.map(|j| (j, score[j] - mx * 3.0 * (((i - j) as f32 / per as f32).ln()).powi(2))).max_by(|a, b| a.1.total_cmp(&b.1)) && v > 0.0 { score[i] = on[i] + v; prev[i] = j; }
    }
    let mut i = (n.saturating_sub(per * 3 / 2)..n).max_by(|a, b| score[*a].total_cmp(&score[*b])).unwrap();
    let mut out = vec![];
    loop { out.push(i as f64 * hop as f64 / sr as f64); if prev[i] == usize::MAX { break; } i = prev[i]; }
    out.reverse();
    out
}
/// Décalage (s) à ajouter à `b` pour l'aligner sur `a` (enveloppes à 100 points/s).
pub fn sync_offset(a: &[u8], b: &[u8]) -> Option<f64> {
    let f = |v: &[u8]| -> Vec<f32> { v.windows(2).map(|w| (w[1] as f32 - w[0] as f32).max(0.0)).collect() };
    let (x, y) = (f(a), f(b));
    if x.len() < 100 || y.len() < 100 { return None; }
    let (n, m) = (x.len() as i64, y.len() as i64);
    let mut best = (0i64, 0.0f32);
    for d in -(m - 100)..(n - 100) {
        let (s, e) = (d.max(0), (d + m).min(n));
        let mut c = 0.0;
        let st = if n * m > 400_000_000 { 3 } else { 1 };
        let mut i = s;
        while i < e { c += x[i as usize] * y[(i - d) as usize]; i += st; }
        c /= ((e - s) as f32).sqrt();
        if c > best.1 { best = (d, c); }
    }
    Some(best.0 as f64 / 100.0)
}

// ---------- sous-titres automatiques ----------
pub const MODELS: &[(&str, &str, &str)] = &[
    ("base", "Rapide (148 Mo)", "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin"),
    ("small", "Précis (488 Mo)", "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin"),
];
pub fn model_path(id: &str) -> PathBuf { dir("Modèles").join(format!("ggml-{id}.bin")) }
pub fn model_ok(id: &str) -> bool { std::fs::metadata(model_path(id)).is_ok_and(|m| m.len() > 50_000_000) }
pub fn download_model(id: &str) -> Option<Job> {
    let m = MODELS.iter().find(|m| m.0 == id)?;
    let (url, size) = (m.2, if id == "base" { 148e6 } else { 488e6 });
    let id = id.to_string();
    Some(spawn("Téléchargement du modèle vocal", move |ctl| {
        let (p, t) = (model_path(&id), model_path(&id).with_extension("part"));
        let c = cmd("curl").args(["-fsSL", "-o"]).arg(&t).arg(url).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        *ctl.child.lock().unwrap() = Some(c);
        loop {
            std::thread::sleep(std::time::Duration::from_millis(250));
            ctl.set(std::fs::metadata(&t).map_or(0.0, |m| m.len() as f64) / size);
            let mut g = ctl.child.lock().unwrap();
            if let Some(st) = g.as_mut().unwrap().try_wait().map_err(|e| e.to_string())? {
                g.take();
                if !st.success() { let _ = std::fs::remove_file(&t); return Err("téléchargement impossible, vérifie la connexion".into()); }
                break;
            }
        }
        std::fs::rename(&t, &p).map_err(|e| e.to_string())?;
        Ok(Done::Note("Modèle vocal installé".into()))
    }))
}
/// Transcrit [a, b) du projet. `per` = mots par sous-titre.
pub fn captions(p: &Project, a: f64, b: f64, lang: &str, model: &str, per: usize) -> Job {
    let (inp, f) = audio::graph(p, a, b, 0);
    let (lang, model) = (lang.to_string(), model.to_string());
    spawn("Sous-titres automatiques", move |ctl| {
        if cmd("ffmpeg").args(["-hide_banner", "-h", "filter=whisper"]).output().is_ok_and(|o| String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).contains("Unknown filter")) { return Err("les sous-titres automatiques demandent ffmpeg 8 avec whisper ; le tien ne l'a pas".into()); }
        if !model_ok(&model) { return Err("modèle vocal absent : télécharge-le d'abord".into()); }
        let d = dir("Modèles");
        let out = format!("bouture-{}.srt", std::process::id());
        let _ = std::fs::remove_file(d.join(&out));
        let mut c = ff();
        c.current_dir(&d).args(&inp).args([crate::plat::graph_opt(), &audio::script(&format!("{f};[aout]aresample=16000,aformat=channel_layouts=mono,whisper=model=ggml-{model}.bin:language={lang}:queue=20:use_gpu=false:destination={out}:format=srt[w]")), "-map", "[w]", "-f", "null", "-"]);
        run(ctl, c, b - a, 0.0, 1.0)?;
        let s = std::fs::read(d.join(&out)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let _ = std::fs::remove_file(d.join(&out));
        let v = {
            let noise = |t: &str| { let t = t.trim(); !t.chars().any(char::is_alphanumeric) || [('*', '*'), ('[', ']'), ('(', ')'), ('♪', '♪')].iter().any(|(a, b)| t.starts_with(*a) && t.ends_with(*b)) };
            let mut l = crate::edit::parse_srt(&s); l.retain(|x| !noise(&x.2)); chunk(l, per).into_iter()
        }.map(|(x, y, t, w)| (x + a, y + a, t, w)).collect::<Vec<_>>();
        if v.is_empty() { Err("aucune parole reconnue".into()) } else { Ok(Done::Captions(v)) }
    })
}
/// Découpe en lignes courtes ; le temps de chaque mot est réparti selon sa longueur.
pub fn chunk(v: Vec<(f64, f64, String, String)>, per: usize) -> Vec<(f64, f64, String, String)> {
    let mut out = vec![];
    for (a, b, t, _) in v {
        let ws: Vec<&str> = t.split_whitespace().filter(|w| !(w.starts_with('[') || w.ends_with(']'))).collect();
        let tot: f64 = ws.iter().map(|w| w.chars().count() as f64 + 1.5).sum();
        if ws.is_empty() { continue; }
        let mut x = a;
        let tm: Vec<(f64, f64, String)> = ws.iter().map(|w| { let d = (b - a) * (w.chars().count() as f64 + 1.5) / tot; let r = (x, x + d, w.to_string()); x += d; r }).collect();
        let n = tm.len().div_ceil(per.max(1));
        for g in tm.chunks(tm.len().div_ceil(n)) {
            let s = g[0].0;
            let rel: Vec<_> = g.iter().map(|w| (w.0 - s, w.1 - s, w.2.clone())).collect();
            out.push((s, g[g.len() - 1].1, g.iter().map(|w| w.2.as_str()).collect::<Vec<_>>().join(" "), crate::edit::fmt_words(&rel)));
        }
    }
    out
}

// ---------- voix de synthèse ----------
pub fn tts(text: &str, voice: &str, rate: i32, at: f64) -> Job {
    let (text, voice) = (text.to_string(), voice.replace('\'', ""));
    spawn("Lecture du texte", move |ctl| {
        ctl.set(0.3);
        let t = std::env::temp_dir().join(format!("bouture-tts-{}.txt", std::process::id()));
        std::fs::write(&t, &text).map_err(|e| e.to_string())?;
        let out = fresh("Fichiers", &format!("Voix {}", text.chars().take(24).collect::<String>()), "wav");
        let r = crate::plat::speak(&t, &voice, rate, &out);
        let _ = std::fs::remove_file(&t);
        r?;
        Ok(Done::Add { path: out, at })
    })
}

// ---------- suivi de mouvement ----------
/// Suit la zone centrée en (x, y) (0..1 dans l'image source) et rend sa trajectoire.
pub fn track(c: &Clip, m: &Media, target: u32, x: f32, y: f32, from: f64, to: f64) -> Job {
    let (c, path, w0, h0) = (c.clone(), m.path.clone(), m.w.max(2), m.h.max(2));
    spawn("Suivi de mouvement", move |ctl| {
        let (w, fps) = (320usize, 15.0);
        let h = (w * h0 as usize / w0 as usize) / 2 * 2;
        let (s, e) = (c.src_t(from - c.start), c.src_t(to - c.start));
        let (a, len) = (s.min(e), (e - s).abs());
        let mut k = ff();
        k.args(["-ss", &format!("{a:.4}"), "-t", &format!("{len:.4}"), "-i", &path, "-an", "-vf", &format!("fps={fps},scale={w}:{h}"), "-pix_fmt", "gray", "-f", "rawvideo", "-"]).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut ch = k.spawn().map_err(|e| e.to_string())?;
        let mut o = ch.stdout.take().unwrap();
        *ctl.child.lock().unwrap() = Some(ch);
        let r = 14i32;
        let patch = |f: &[u8], px: i32, py: i32| -> Option<Vec<f32>> {
            if px - r < 0 || py - r < 0 || px + r >= w as i32 || py + r >= h as i32 { return None; }
            let mut v: Vec<f32> = (-r..=r).flat_map(|j| (-r..=r).map(move |i| (i, j))).map(|(i, j)| f[((py + j) as usize) * w + (px + i) as usize] as f32).collect();
            let m = v.iter().sum::<f32>() / v.len() as f32;
            let n = v.iter().map(|x| (x - m) * (x - m)).sum::<f32>().sqrt().max(1.0);
            for x in &mut v { *x = (*x - m) / n; }
            Some(v)
        };
        let mut f = vec![0u8; w * h];
        let (mut px, mut py) = (((x * w as f32) as i32).clamp(r, w as i32 - r - 1), ((y * h as f32) as i32).clamp(r, h as i32 - r - 1));
        let (mut tpl, mut vx, mut vy) = (None::<Vec<f32>>, 0i32, 0i32);
        let mut out = vec![];
        let mut i = 0;
        while o.read_exact(&mut f).is_ok() {
            if let Some(t) = &tpl {
                let mut best = (-1.0f32, px, py);
                let mut look = |cx: i32, cy: i32, rad: i32, st: i32| for dy in (-rad..=rad).step_by(st as usize) { for dx in (-rad..=rad).step_by(st as usize) {
                    if let Some(p) = patch(&f, cx + dx, cy + dy) { let s: f32 = p.iter().zip(t).map(|(a, b)| a * b).sum(); if s > best.0 { best = (s, cx + dx, cy + dy); } }
                } };
                look(px + vx, py + vy, 20, 3);
                let (bx, by) = (best.1, best.2);
                let mut b2 = best;
                for dy in -2..=2 { for dx in -2..=2 { if let Some(p) = patch(&f, bx + dx, by + dy) { let s: f32 = p.iter().zip(t).map(|(a, b)| a * b).sum(); if s > b2.0 { b2 = (s, bx + dx, by + dy); } } } }
                if b2.0 < 0.35 { break; }
                (vx, vy) = (b2.1 - px, b2.2 - py);
                (px, py) = (b2.1, b2.2);
                if b2.0 > 0.8 && let Some(p) = patch(&f, px, py) { let t = tpl.as_mut().unwrap(); for (a, b) in t.iter_mut().zip(p) { *a = *a * 0.9 + b * 0.1; } }
            } else { tpl = patch(&f, px, py); }
            let st = a + i as f64 / fps;
            let u = if len > 0.0 { (st - s).abs() / len } else { 0.0 };
            out.push((from + u * (to - from), px as f32 / w as f32, py as f32 / h as f32));
            i += 1;
            ctl.set(i as f64 / (len * fps));
        }
        if let Some(mut c) = ctl.child.lock().unwrap().take() { let _ = c.kill(); let _ = c.wait(); }
        if s > e { out.reverse(); }
        // lissage léger
        let sm: Vec<_> = (0..out.len()).map(|i| { let r = i.saturating_sub(2)..(i + 3).min(out.len()); let n = r.len() as f32; let q = &out[r]; (out[i].0, q.iter().map(|p| p.1).sum::<f32>() / n, q.iter().map(|p| p.2).sum::<f32>() / n) }).collect();
        if sm.len() < 2 { return Err("zone perdue dès le départ : choisis un détail plus contrasté".into()); }
        Ok(Done::Track(target, sm))
    })
}

// ---------- couleurs automatiques ----------
fn stats(path: &str, t: f64) -> Option<[[f32; 3]; 3]> {
    let o = ff().args(["-ss", &format!("{:.3}", t.max(0.0)), "-i", path, "-frames:v", "1", "-vf", "scale=96:54", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"]).output().ok()?;
    if o.stdout.len() < 96 * 54 * 3 { return None; }
    let mut r = [[0.0; 3]; 3];
    for c in 0..3 {
        let mut v: Vec<u8> = o.stdout.iter().skip(c).step_by(3).copied().collect();
        v.sort_unstable();
        r[0][c] = v[v.len() / 100] as f32 / 255.0;
        r[1][c] = v.iter().map(|x| *x as f32).sum::<f32>() / v.len() as f32 / 255.0;
        r[2][c] = v[v.len() * 99 / 100] as f32 / 255.0;
    }
    Some(r)
}
/// Réglages (gains RVB et relèvement) : balance automatique, ou rapprochement d'une image de référence.
pub fn auto_color(path: &str, t: f64, target: Option<(&str, f64)>) -> Option<Vec<(&'static str, f32)>> {
    let s = stats(path, t)?;
    let want = target.and_then(|(p, t)| stats(p, t));
    let g = (s[1][0] + s[1][1] + s[1][2]) / 3.0;
    let mut out = vec![];
    for c in 0..3 {
        // cible : noirs, moyenne, blancs. En automatique on ne corrige qu'une partie du décalage.
        let (lo, mid, hi) = match &want { Some(w) => (w[0][c], w[1][c], w[2][c]), None => (0.02f32.min(s[0][c]), s[1][c] + (g - s[1][c]) * 0.6 + (0.46 - g) * 0.4, (s[2][c] * 0.35 + 0.97 * 0.65).max(s[2][c].min(1.0))) };
        let gain = ((hi - lo) / (s[2][c] - s[0][c]).max(0.1)).clamp(0.6, 1.8);
        let lift = lo - s[0][c] * gain;
        let m2 = (s[1][c] * gain + lift).clamp(0.02, 0.98);
        let gam = (mid.clamp(0.02, 0.98).ln() / m2.ln()).clamp(0.5, 2.0);
        out.push((["gain_r", "gain_g", "gain_b"][c], (gain - 1.0).clamp(-0.5, 0.5)));
        out.push((["lift_r", "lift_g", "lift_b"][c], lift.clamp(-0.25, 0.25)));
        out.push((["gam_r", "gam_g", "gam_b"][c], (1.0 / gam - 1.0).clamp(-0.4, 0.4)));
    }
    Some(out)
}

// ---------- enregistrement écran / caméra ----------
pub struct Capture { ch: Child, pub path: String, pub t0: std::time::Instant, pub at: f64 }
impl Capture {
    pub fn start(cam: Option<&str>, mic: Option<&str>, at: f64) -> Result<Self, String> {
        let path = fresh("Enregistrements", if cam.is_some() { "Caméra" } else { "Écran" }, "mp4");
        let mut c = cmd("ffmpeg");
        c.args(["-hide_banner", "-loglevel", "error", "-y"]);
        c.args(crate::plat::capture_in(cam, mic));
        if mic.is_some() { c.args(["-c:a", "aac", "-b:a", "160k"]); }
        c.args(["-vf", "crop=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "20", "-g", "30", &path]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
        Ok(Capture { ch: c.spawn().map_err(|e| e.to_string())?, path, t0: std::time::Instant::now(), at })
    }
    /// ffmpeg s'est arrêté tout seul : la source est refusée ou débranchée.
    pub fn dead(&mut self) -> bool { matches!(self.ch.try_wait(), Ok(Some(_))) }
    pub fn finish(mut self) -> Result<(String, f64), String> {
        if let Some(mut i) = self.ch.stdin.take() { let _ = i.write_all(b"q"); }
        let mut e = String::new();
        if let Some(mut x) = self.ch.stderr.take() { let _ = std::io::Read::read_to_string(&mut x, &mut e); }
        let _ = self.ch.wait();
        if std::fs::metadata(&self.path).is_ok_and(|m| m.len() > 1000) { return Ok((self.path.clone(), self.at)); }
        let _ = std::fs::remove_file(&self.path);
        let e: String = e.lines().next().unwrap_or("").chars().take(120).collect();
        Err(format!("Enregistrement impossible, source occupée ou refusée. {e}"))
    }
}
impl Drop for Capture { fn drop(&mut self) { if let Some(mut i) = self.ch.stdin.take() { let _ = i.write_all(b"q"); } } }
/// Exporte le son seul, ou le son d'un clip.
pub fn audio_file(p: &Project, a: f64, b: f64, out: String, codec: &str, kbps: u32) -> Job {
    let (inp, f) = audio::graph(p, a, b, 0);
    let codec = codec.to_string();
    spawn("Export du son", move |ctl| {
        let mut c = ff();
        c.args(&inp).args([crate::plat::graph_opt(), &audio::script(&f), "-map", "[aout]"]);
        match codec.as_str() { "mp3" => c.args(["-c:a", "libmp3lame", "-b:a", &format!("{kbps}k")]), "wav" => c.args(["-c:a", "pcm_s16le"]), "flac" => c.args(["-c:a", "flac"]), _ => c.args(["-c:a", "aac", "-b:a", &format!("{kbps}k")]) };
        c.arg(&out);
        run(ctl, c, b - a, 0.0, 1.0)?;
        Ok(Done::File(out))
    })
}
