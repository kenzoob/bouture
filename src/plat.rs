//! Tout ce qui change d'un système à l'autre : dossiers, programmes, voix, capture, encodeurs.
use crate::media::cmd;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn user() -> PathBuf { PathBuf::from(std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or(".".into())) }
/// Nouveau dossier, ou l'ancien (du temps où l'appli s'appelait Montaj) déplacé une fois.
fn moved(new: PathBuf, old: PathBuf) -> PathBuf {
    if !new.exists() && old.exists() { let _ = std::fs::rename(&old, &new); }
    let _ = std::fs::create_dir_all(&new);
    new
}
/// Réglages, sauvegarde de secours, lien avec Claude.
pub fn conf() -> PathBuf {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| moved(user().join(".bouture"), user().join(".montaj"))).clone()
}
/// Dossier que l'utilisateur voit : Vidéos/Bouture.
pub fn films() -> PathBuf {
    static P: OnceLock<PathBuf> = OnceLock::new();
    P.get_or_init(|| {
        let v = if cfg!(target_os = "macos") { user().join("Movies") } else if cfg!(windows) { user().join("Videos") } else {
            cmd("xdg-user-dir").arg("VIDEOS").output().ok().map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())).filter(|p| p.is_absolute() && *p != user()).unwrap_or_else(|| user().join("Videos"))
        };
        moved(v.join("Bouture"), v.join("Montaj"))
    }).clone()
}
/// Chemin d'un projet d'avant le changement de nom, corrigé si le fichier a suivi le dossier.
pub fn renamed(p: &str) -> Option<String> {
    if Path::new(p).exists() { return None; }
    let q = p.replacen("\\Montaj\\", "\\Bouture\\", 1).replacen("/Montaj/", "/Bouture/", 1);
    (q != p && Path::new(&q).exists()).then_some(q)
}
/// Programme externe : à côté de l'appli, sinon le PATH, sinon les dossiers Homebrew que macOS cache aux applis.
pub fn tool(n: &str) -> PathBuf {
    let f = if cfg!(windows) { format!("{n}.exe") } else { n.to_string() };
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) { for p in [d.join(&f), d.join("ffmpeg").join(&f)] { if p.is_file() { return p; } } }
    if !cfg!(windows) && !std::env::var("PATH").unwrap_or_default().split(':').any(|d| Path::new(d).join(&f).is_file()) {
        for d in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"] { let p = Path::new(d).join(&f); if p.is_file() { return p; } }
    }
    n.into()
}
/// Version majeure de ffmpeg ; 0 : absent.
pub fn ffmpeg() -> u32 {
    static V: OnceLock<u32> = OnceLock::new();
    *V.get_or_init(|| {
        let Ok(o) = cmd("ffmpeg").arg("-version").output() else { return 0 };
        let s = String::from_utf8_lossy(&o.stdout).into_owned();
        // « ffmpeg version 7.1 », « n7.1 », ou une version de développement (« N-1234 », « 2026-… ») : récente
        let v = s.split_whitespace().nth(2).unwrap_or("").trim_start_matches('n').split(['.', '-']).next().and_then(|x| x.parse::<u32>().ok()).unwrap_or(99);
        v.max(1)
    })
}
/// Option qui lit un graphe de filtres dans un fichier (son nom a changé avec ffmpeg 7).
pub fn graph_opt() -> &'static str { if ffmpeg() >= 7 { "-/filter_complex" } else { "-filter_complex_script" } }
pub fn ffmpeg_help() -> &'static str {
    if cfg!(windows) { "winget install Gyan.FFmpeg" } else if cfg!(target_os = "macos") { "brew install ffmpeg" } else { "sudo apt install ffmpeg" }
}

/// Encodeur de la carte graphique qui marche vraiment ici (essai réel, une fois).
pub fn encoder(hevc: bool) -> Option<&'static str> {
    static H: [OnceLock<Option<&'static str>>; 2] = [OnceLock::new(), OnceLock::new()];
    *H[hevc as usize].get_or_init(|| {
        let l: &[[&'static str; 2]] = if cfg!(target_os = "macos") { &[["h264_videotoolbox", "hevc_videotoolbox"]] } else if cfg!(windows) { &[["h264_nvenc", "hevc_nvenc"], ["h264_qsv", "hevc_qsv"], ["h264_amf", "hevc_amf"]] } else { &[["h264_nvenc", "hevc_nvenc"], ["h264_vaapi", "hevc_vaapi"]] };
        l.iter().map(|x| x[hevc as usize]).find(|e| {
            let mut c = cmd("ffmpeg");
            c.args(["-loglevel", "quiet", "-nostdin"]).args(encoder_in(e)).args(["-f", "lavfi", "-i", "color=s=640x360:d=0.1", "-vf", encoder_fmt(e), "-c:v", e, "-f", "null", "-"]);
            c.status().is_ok_and(|s| s.success())
        })
    })
}
pub fn encoder_in(e: &str) -> &'static [&'static str] { if e.ends_with("vaapi") { &["-vaapi_device", "/dev/dri/renderD128"] } else { &[] } }
pub fn encoder_fmt(e: &str) -> &'static str { if e.ends_with("vaapi") { "format=nv12,hwupload" } else { "format=nv12" } }
pub fn encoder_opt(e: &str) -> &'static [&'static str] { if e.ends_with("qsv") { &["-preset", "medium"] } else if e.ends_with("nvenc") { &["-preset", "p5"] } else if e.ends_with("videotoolbox") { &["-allow_sw", "1"] } else { &[] } }

/// Ouvre un fichier, ou son dossier.
pub fn show(path: &str, folder: bool) {
    let p = Path::new(path);
    let d = if folder { p.parent().unwrap_or(p) } else { p };
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; let mut c = cmd("explorer"); if folder && p.is_file() { c.raw_arg(format!("/select,\"{}\"", path.replace('/', "\\"))); } else { c.arg(d.to_string_lossy().replace('/', "\\")); } let _ = c.spawn(); }
    #[cfg(target_os = "macos")]
    { let mut c = cmd("open"); if folder && p.is_file() { c.arg("-R").arg(p); } else { c.arg(d); } let _ = c.spawn(); }
    #[cfg(all(unix, not(target_os = "macos")))]
    { let _ = cmd("xdg-open").arg(d).spawn(); }
}
/// La commande `claude`, qui est un script .cmd sous Windows.
pub fn claude() -> std::process::Command { if cfg!(windows) { let mut c = cmd("cmd"); c.args(["/c", "claude"]); c } else { let p = user().join(".local/bin/claude"); if p.is_file() { cmd(&p.to_string_lossy()) } else { cmd("claude") } } }

/// Relance l'exécutable hors du groupe (et du job Windows) du processus appelant.
pub fn detached(arg: &str) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let mk = || { use std::process::Stdio; let mut c = std::process::Command::new(&exe); if !arg.is_empty() { c.arg(arg); } c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()); c };
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; mk().creation_flags(0x0900_0200).spawn().or_else(|_| mk().creation_flags(0x0800_0200).spawn()).map(|_| ()) }
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; mk().process_group(0).spawn().map(|_| ()) }
}

// ---------- voix de synthèse déjà installées ----------
#[cfg(windows)]
fn ps(script: &str) -> Result<String, String> {
    let o = cmd("powershell").args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script]).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&o.stderr).lines().find(|l| !l.trim().is_empty()).unwrap_or("échec").to_string()) }
}
pub fn voices() -> Vec<String> {
    #[cfg(windows)]
    { ps("Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).GetInstalledVoices() | % { $_.VoiceInfo.Name }").unwrap_or_default().lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect() }
    #[cfg(target_os = "macos")]
    { let o = cmd("say").args(["-v", "?"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(); let mut v: Vec<String> = o.lines().filter_map(|l| { let a = l.split('#').next()?.trim_end(); let (n, lang) = a.rsplit_once(char::is_whitespace)?; Some(format!("{} ({lang})", n.trim())) }).collect(); v.sort_by_key(|s| !s.contains("(fr")); v }
    #[cfg(all(unix, not(target_os = "macos")))]
    { if cmd("espeak-ng").arg("--version").output().is_err() { return vec![]; } ["fr", "fr-be", "fr-ch", "en-us", "en-gb", "es", "pt", "de", "it", "ar", "sw"].map(String::from).to_vec() }
}
/// `rate` : -10 à 10.
pub fn speak(text: &Path, voice: &str, rate: i32, out: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let q = |s: &str| s.replace('\'', "''");
        let pick = if voice.is_empty() { String::new() } else { format!("$s.SelectVoice('{}');", q(voice)) };
        ps(&format!("Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; {pick} $s.Rate = {rate}; $s.SetOutputToWaveFile('{}'); $s.Speak([IO.File]::ReadAllText('{}', [Text.Encoding]::UTF8)); $s.Dispose()", q(out), q(&text.to_string_lossy()))).map(|_| ())
    }
    #[cfg(unix)]
    {
        let wpm = (175.0 * 1.1f32.powi(rate)).round().to_string();
        let mut c;
        if cfg!(target_os = "macos") {
            c = cmd("say"); c.args(["-r", &wpm, "--file-format=WAVE", "--data-format=LEI16@44100", "-o", out, "-f"]).arg(text);
            if !voice.is_empty() { c.args(["-v", voice.rsplit_once(" (").map_or(voice, |v| v.0)]); }
        } else { c = cmd("espeak-ng"); c.args(["-v", if voice.is_empty() { "fr" } else { voice }, "-s", &wpm, "-w", out, "-f"]).arg(text); }
        let o = c.output().map_err(|_| if cfg!(target_os = "macos") { "voix du système indisponibles".to_string() } else { "installe espeak-ng pour la lecture du texte".to_string() })?;
        if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
    }
}

// ---------- écran, caméra, micro ----------
/// `kind` : « video » ou « audio ».
pub fn devices(kind: &str) -> Vec<String> {
    #[cfg(windows)]
    {
        let Ok(o) = cmd("ffmpeg").args(["-hide_banner", "-f", "dshow", "-list_devices", "true", "-i", "dummy"]).output() else { return vec![] };
        String::from_utf8_lossy(&o.stderr).lines().filter(|l| l.contains(&format!("({kind})"))).filter_map(|l| l.split('"').nth(1).map(String::from)).collect()
    }
    #[cfg(target_os = "macos")]
    {
        let Ok(o) = cmd("ffmpeg").args(["-hide_banner", "-f", "avfoundation", "-list_devices", "true", "-i", ""]).output() else { return vec![] };
        let (mut a, mut out) = (false, vec![]);
        for l in String::from_utf8_lossy(&o.stderr).lines() {
            if l.contains("audio devices") { a = true; continue; }
            if l.contains("video devices") { a = false; continue; }
            if a == (kind == "audio") && !l.contains("Capture screen") && let Some((_, r)) = l.rsplit_once("] ") { out.push(r.to_string()); }
        }
        out
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if kind == "audio" { return vec!["default".into()]; }
        let mut v: Vec<String> = std::fs::read_dir("/dev").map(|d| d.flatten().map(|e| e.path().to_string_lossy().into_owned()).filter(|p| p.starts_with("/dev/video")).collect()).unwrap_or_default();
        v.sort(); v
    }
}
/// Entrées ffmpeg pour filmer l'écran (`cam` absent) ou la caméra, avec le micro si demandé.
pub fn capture_in(cam: Option<&str>, mic: Option<&str>) -> Vec<String> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut o;
    #[cfg(windows)]
    {
        o = match cam { Some(d) => s(&["-f", "dshow", "-rtbufsize", "200M", "-i", &format!("video={d}")]), None => s(&["-f", "gdigrab", "-framerate", "30", "-i", "desktop"]) };
        if let Some(m) = mic { o.extend(s(&["-f", "dshow", "-rtbufsize", "50M", "-i", &format!("audio={m}")])); }
    }
    #[cfg(target_os = "macos")]
    { o = s(&["-f", "avfoundation", "-framerate", "30", "-capture_cursor", "1", "-i", &format!("{}:{}", cam.unwrap_or("Capture screen 0"), mic.unwrap_or("none"))]); }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let d = std::env::var("DISPLAY").unwrap_or(":0".into());
        o = match cam { Some(d) => s(&["-f", "v4l2", "-i", d]), None => s(&["-f", "x11grab", "-framerate", "30", "-i", &d]) };
        if let Some(m) = mic { o.extend(s(&["-f", "pulse", "-i", m])); }
    }
    o
}

/// Polices de l'interface (normal, demi-gras) : celle du système.
pub fn ui_fonts() -> [Vec<String>; 2] {
    if cfg!(windows) { let w = std::env::var("WINDIR").unwrap_or("C:/Windows".into()); [vec![format!("{w}/Fonts/segoeui.ttf")], vec![format!("{w}/Fonts/seguisb.ttf")]] }
    else if cfg!(target_os = "macos") { [vec!["/System/Library/Fonts/SFNS.ttf".into(), "/System/Library/Fonts/Helvetica.ttc".into()], vec!["/System/Library/Fonts/SFNS.ttf".into()]] }
    else {
        let f = |n: &[&str]| n.iter().flat_map(|n| ["/usr/share/fonts/truetype", "/usr/share/fonts/TTF", "/usr/share/fonts"].map(|d| format!("{d}/{n}"))).collect::<Vec<_>>();
        [f(&["inter/Inter-Regular.ttf", "noto/NotoSans-Regular.ttf", "dejavu/DejaVuSans.ttf", "DejaVuSans.ttf", "liberation/LiberationSans-Regular.ttf"]), f(&["inter/Inter-SemiBold.ttf", "noto/NotoSans-SemiBold.ttf", "noto/NotoSans-Bold.ttf", "dejavu/DejaVuSans-Bold.ttf", "DejaVuSans-Bold.ttf", "liberation/LiberationSans-Bold.ttf"])]
    }
}

/// Vrai pendant qu'une fenêtre de fichiers du système est ouverte : l'éditeur attend, Claude doit le savoir.
pub static DIALOG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Fenêtre de fichiers du système.
pub struct FileDialog(rfd::FileDialog);
impl FileDialog {
    pub fn new() -> Self { Self(rfd::FileDialog::new()) }
    pub fn add_filter(self, n: &str, e: &[impl ToString]) -> Self { Self(self.0.add_filter(n, e)) }
    pub fn set_directory(self, d: impl AsRef<std::path::Path>) -> Self { Self(self.0.set_directory(d)) }
    pub fn set_file_name(self, n: impl Into<String>) -> Self { Self(self.0.set_file_name(n)) }
    fn run<T>(self, f: impl FnOnce(rfd::FileDialog) -> T) -> T {
        DIALOG.store(true, std::sync::atomic::Ordering::Relaxed);
        let r = f(self.0);
        DIALOG.store(false, std::sync::atomic::Ordering::Relaxed);
        r
    }
    pub fn pick_file(self) -> Option<std::path::PathBuf> { self.run(|d| d.pick_file()) }
    pub fn pick_files(self) -> Option<Vec<std::path::PathBuf>> { self.run(|d| d.pick_files()) }
    pub fn save_file(self) -> Option<std::path::PathBuf> { self.run(|d| d.save_file()) }
}
