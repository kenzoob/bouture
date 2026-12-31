//! Langage court pour Claude : une commande par ligne, réponses minimales.
use crate::app::*;
use crate::link::Request;
use crate::model::{Clip, Ease, Kind, PARAMS, Track, TrackKind, param};
use crate::{edit, effects, library, ops};
use std::collections::BTreeMap;

const HELP: &str = r#"Temps en s. id = numéro de clip, "sel", "all", "main", "text", "caps" ou liste 4,5,8. Options clé=valeur.
media CHEMIN…            importe (guillemets si espaces) → m1…
add m2|nom.mp4 [at=] [in= out=] [over]   sans at : à la suite ; over = piste du dessus
text "…" [at= dur= style= in= out= loop= x= y= size=7 (1 à 40) color=#hex font=]
template N "texte" [at=] | sticker 😀|bj (drapeau) [at= size=] | sfx Whoosh [at=]
set ID clé=val…          réglages et textes (aide reglages) ; vitesse : speed=2
key ID clé t=v[:ease] t=v…   images clés, t depuis le début du clip ; key ID clé + t=v ajoute ; key ID clé off
ease ID clé|* courbe [t=]   courbe des clés | keymove ID clé|* t0 t1 | motion ID zoom_in|pan_left|…
fx ID nom [amt= spd= size=] | fx ID off | effect nom at= dur=   (calque)
filter ID nom [amt=] | adjust at= dur= clé=val…
trans nom ID|all|random [dur=]   entre ID et le suivant | trans off ID|all
split ID|t=3.2 | cut A B     retire A→B partout et referme | passage ID   retire le sous-titre et sa vidéo | del ID
move ID at= [track=] | trim ID [start= end=] | dur ID 4 | dup ID | piste N verrou=1 masque=1 muet=1 | replace ID mN
suivre ID x,y   le texte ou sticker ID suit le détail situé à x,y (0 à 1) de la vidéo sous la tête
curve ID montage|hero|bullet|…|off | anim ID in=nom out=nom loop=nom
canvas 1080x1920 | bg #111|blur|CHEMIN | fps 30 | mark T [nom] | range A B|off
captions [lang=fr words=5 style=1]   transcrit la voix (attend) | capstyle N
srt CHEMIN | tts "texte" [at= voice= rate=] | wait   attend les travaux en cours | info   carte graphique, encodeur, vitesse
do ACTION [ID]           toute action de l'éditeur (aide actions) : detourer, visage, recadrer (suit le sujet), silences, euh, voix_ia, stab2, sync…
do multicam ID,ID… puis cam N [t=]   caméras calées par le son ; N visible à partir de t
head T | play | stop | undo [n] | redo | save [CHEMIN] | open CHEMIN | resume (montage non enregistré perdu) | new
export [path= res=1080 fps= codec=h264|hevc|prores|gif|mp3|wav range=A-B srt wait]   srt : sous-titres à côté
still CHEMIN
clic x,y [droit|double|ctrl|maj] | tire x,y x,y… | molette x,y n | touche ctrl+K | tape "…"   l'écran, en pixels de voir ecran"#;
const ACTS: &str = "split split_all delete cut_left cut_right dup copy_attrs paste_attrs freeze reverse mirror flip rotate detach group ungroup compound uncompound toggle_off mute magnet link snap scenes silences beats auto_color match_color sync save_preset mark fit all copy paste graph key key_next key_prev keys_off path_smooth path_line detourer visage recadrer euh multicam";

fn n(v: f64) -> String { let s = format!("{v:.2}"); if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s } }
fn kc(k: Kind) -> &'static str { match k { Kind::Video => "vid", Kind::Image => "img", Kind::Audio => "son", Kind::Text => "txt", Kind::Fx => "fx", Kind::Filter => "filtre", Kind::Adjust => "réglage", Kind::Compound => "composé" } }
fn line(c: &Clip) -> String { line_of(c, false) }
/// `full` montre aussi les réglages d'un sous-titre, tus dans la vue d'ensemble.
fn line_of(c: &Clip, full: bool) -> String {
    let mut s = format!("{} {} {}-{}", c.id, kc(c.kind), n(c.start), n(c.end()));
    if c.has_media() && c.media > 0 { s += &format!(" m{}", c.media); if c.inp > 0.005 { s += &format!(" in={}", n(c.inp)); } }
    if c.curve.len() > 1 { s += &format!(" courbe(×{})", n(c.avg_speed())); } else if (c.speed - 1.0).abs() > 0.001 { s += &format!(" speed={}", n(c.speed)); }
    for (b, t) in [(c.reverse, " reverse"), (c.off, " off"), (c.muted, " muet"), (c.freeze, " figé")] { if b { s += t; } }
    if c.group > 0 { s += &format!(" g{}", c.group); }
    if c.kind == Kind::Text { let t: String = crate::text::plain(c.st("text")).replace('\n', "⏎"); let u: String = t.chars().take(48).collect(); s += &format!(" \"{u}{}\"", if t.chars().count() > 48 { "…" } else { "" }); }
    let cap = c.st("cap") == "1";
    if full || !cap { for (k, v) in &c.p { if param(k).is_none_or(|p| (p.def - v).abs() > 1e-4) && !c.k.contains_key(k) { s += &format!(" {k}={}", n(*v as f64)); } } for (k, v) in &c.s { if !matches!(k.as_str(), "text" | "words" | "cap") { let v: String = v.chars().take(40).collect(); s += &format!(" {k}={v}"); } } }
    for (k, v) in &c.k { if !v.is_empty() { s += &format!(" {k}[{}]", if v.len() < 7 { v.iter().map(|k| format!("{}={}{}", n(k.t), n(k.v as f64), if k.e == Ease::InOut { String::new() } else { format!(":{}", k.e.id()) })).collect::<Vec<_>>().join(" ") } else { format!("{} clés", v.len()) }); } }
    for x in &c.fx { s += &format!(" fx:{}*{}", x.id, n(x.amt as f64)); }
    if let Some(t) = &c.trans { s += &format!(" →{}({})", t.id, n(t.dur)); }
    if !c.beats.is_empty() { s += &format!(" {} temps", c.beats.len()); }
    if !c.tracks.is_empty() { s += &format!(" [{} clips dedans]", c.tracks.iter().map(|t| t.clips.len()).sum::<usize>()); }
    s
}
fn tname(i: usize, t: &Track) -> String { format!("T{i} {}{}{}{}", match t.kind { TrackKind::Main => "principale", TrackKind::Overlay => "dessus", TrackKind::Text => "texte", TrackKind::Effect => "effets", TrackKind::Audio => "son" }, if t.lock { " verrou" } else { "" }, if t.hide { " cachée" } else { "" }, if t.mute { " muette" } else { "" }) }
fn state(a: &App) -> String {
    let p = &a.ed.p;
    let mut s = format!("« {} » {}x{}@{} durée {} tête {}{}{}\n", p.name, p.w, p.h, n(p.fps), n(p.dur()), n(a.ed.head), if p.magnet { "" } else { " sans-aimant" }, if p.bg != "#000000" { format!(" fond {}", p.bg) } else { String::new() });
    if let Some(r) = p.range { s += &format!("zone {}-{}\n", n(r.0), n(r.1)); }
    for m in &p.media { s += &format!("m{} {} {}{}\n", m.id, m.name, if m.kind == Kind::Image { "image".into() } else { n(m.dur) + "s" }, if m.w > 0 { format!(" {}x{}{}", m.w, m.h, if m.kind == Kind::Video && !m.audio { " sans son" } else { "" }) } else { String::new() }); }
    for (i, t) in p.tracks.iter().enumerate().filter(|t| !t.1.clips.is_empty()) {
        s += &tname(i, t); s.push('\n');
        let caps = t.clips.iter().filter(|c| c.st("cap") == "1").count();
        let mut seen = 0;
        for c in &t.clips { if c.st("cap") == "1" { seen += 1; if caps > 12 && seen > 6 { if seen == 7 { s += &format!(" … {} sous-titres de plus (etat clip=ID)\n", caps - 6); } continue; } } s += &format!(" {}\n", line(c)); }
    }
    if !p.markers.is_empty() { s += &format!("repères {}\n", p.markers.iter().map(|m| if m.name.is_empty() { n(m.t) } else { format!("{}:{}", n(m.t), m.name) }).collect::<Vec<_>>().join(" ")); }
    s
}
fn snap(a: &App) -> BTreeMap<u32, String> { a.ed.p.tracks.iter().flat_map(|t| &t.clips).map(|c| (c.id, line(c))).collect() }
fn split(l: &str) -> Vec<String> {
    let (mut v, mut cur, mut q, mut any) = (vec![], String::new(), false, false);
    let cs: Vec<char> = l.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '\\' && q && i + 1 < cs.len() && matches!(cs[i + 1], 'n' | '"') { cur.push(if cs[i + 1] == 'n' { '\n' } else { '"' }); i += 2; continue; }
        if c == '"' { q = !q; any = true; } else if c.is_whitespace() && !q { if !cur.is_empty() || any { v.push(std::mem::take(&mut cur)); any = false; } } else { cur.push(c); }
        i += 1;
    }
    if !cur.is_empty() || any { v.push(cur); }
    v
}
struct Args { v: Vec<String>, o: Vec<(String, String)> }
impl Args {
    fn new(t: &[String]) -> Args { let (mut v, mut o) = (vec![], vec![]); for x in t { match x.split_once('=') { Some((k, w)) if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => o.push((k.to_string(), w.to_string())), _ => v.push(x.clone()) } } Args { v, o } }
    fn s(&self, k: &str) -> Option<&str> { self.o.iter().find(|x| x.0 == k).map(|x| x.1.as_str()) }
    fn f(&self, k: &str) -> Result<Option<f64>, String> { self.s(k).map(|s| s.parse::<f64>().map_err(|_| format!("{k} : nombre attendu"))).transpose() }
    fn a(&self, i: usize) -> Result<&str, String> { self.v.get(i).map(|s| s.as_str()).ok_or("il manque un argument (voir aide)".into()) }
}
fn num(s: &str) -> Result<f64, String> { s.parse().map_err(|_| format!("« {s} » : nombre attendu")) }
fn ids(a: &App, s: &str) -> Result<Vec<u32>, String> {
    let all = || a.ed.p.tracks.iter().flat_map(|t| t.clips.iter().map(move |c| (t.kind, c)));
    let v: Vec<u32> = match s { "sel" => a.ed.sel.clone(), "all" => all().map(|x| x.1.id).collect(), "main" => all().filter(|x| x.0 == TrackKind::Main).map(|x| x.1.id).collect(), "text" => all().filter(|x| x.1.kind == Kind::Text).map(|x| x.1.id).collect(), "caps" => all().filter(|x| x.1.st("cap") == "1").map(|x| x.1.id).collect(), _ => s.split(',').map(|x| x.parse::<u32>().map_err(|_| format!("« {s} » n'est pas un id"))).collect::<Result<_, _>>()? };
    for i in &v { if a.ed.p.clip(*i).is_none() { return Err(format!("clip {i} introuvable")); } }
    let shut = |i: &u32| a.ed.p.tracks.iter().any(|t| t.lock && t.clips.iter().any(|c| c.id == *i));
    if v.iter().any(shut) && v.iter().all(shut) { return Err("piste verrouillée (piste N verrou=0 pour l'ouvrir)".into()); }
    let v: Vec<u32> = v.into_iter().filter(|i| !shut(i)).collect();
    if v.is_empty() { Err("aucun clip".into()) } else { Ok(v) }
}
/// Nom le plus proche : id exact, puis libellé, puis contenu.
fn near(s: &str, v: &[(String, String)]) -> Result<String, String> {
    let q = s.to_lowercase();
    v.iter().find(|x| x.0 == s).or(v.iter().find(|x| x.0.to_lowercase() == q || x.1.to_lowercase() == q)).or(v.iter().find(|x| x.0.to_lowercase().contains(&q) || x.1.to_lowercase().contains(&q))).map(|x| x.0.clone()).ok_or(format!("« {s} » inconnu (voir aide)"))
}
fn pairs(k: &str) -> Vec<(String, String)> {
    let f = |v: &[(&str, &str)]| v.iter().filter(|x| !x.0.is_empty()).map(|x| (x.0.to_string(), x.1.to_string())).collect::<Vec<_>>();
    match k {
        "effets" => effects::FX.iter().map(|x| (x.id.into(), x.label.into())).collect(),
        "transitions" => (0..effects::TRANSITIONS.len()).map(|i| (effects::TRANSITIONS[i].0.to_string(), effects::trans_info(i).0)).collect(),
        "filtres" => effects::FILTERS.iter().map(|x| (x.0.into(), x.1.into())).collect(),
        "animations" => f(effects::ANIM_IN), "boucles" => f(effects::ANIM_LOOP), "melanges" => f(effects::BLENDS), "masques" => f(effects::MASKS),
        "textes" => effects::TEXT_STYLES.iter().map(|x| (x.0.into(), x.1.into())).collect(),
        "voix" => effects::VOICES.iter().filter(|x| !x.0.is_empty()).map(|x| (x.0.into(), x.1.into())).collect(),
        "courbes" => effects::CURVES.iter().map(|x| (x.0.into(), x.1.into())).collect(),
        "sfx" => library::SFX.iter().map(|x| (x.1.to_string(), x.0.to_string())).collect(),
        _ => vec![],
    }
}
fn help(a: &App, k: &str, q: &str) -> String {
    let q = q.to_lowercase();
    if k.is_empty() && !q.is_empty() {
        let mut o = vec![];
        for s in ["effets", "transitions", "filtres", "animations", "boucles", "melanges", "masques", "textes", "voix", "courbes", "sfx"] { let v = pairs(s).into_iter().filter(|x| x.0.to_lowercase().contains(&q) || x.1.to_lowercase().contains(&q)).take(12).map(|x| if x.0.eq_ignore_ascii_case(&x.1) { x.0 } else { format!("{}={}", x.0, x.1) }).collect::<Vec<_>>(); if !v.is_empty() { o.push(format!("{s} : {}", v.join(", "))); } }
        let v = PARAMS.iter().filter(|p| p.id.contains(&q) || p.label.to_lowercase().contains(&q)).take(12).map(|p| format!("{}={}", p.id, p.label)).collect::<Vec<_>>(); if !v.is_empty() { o.push(format!("reglages : {}", v.join(", "))); }
        o.extend(HELP.lines().filter(|l| l.to_lowercase().contains(&q)).map(String::from));
        return if o.is_empty() { format!("rien pour « {q} »") } else { o.join("\n") };
    }
    match k {
        "" | "commandes" => HELP.into(),
        "actions" => format!("{ACTS} {}", ops::VIDEO_OPS.iter().map(|o| o.0).collect::<Vec<_>>().join(" ")),
        "reglages" | "réglages" => { let mut g: Vec<(&str, Vec<String>)> = vec![]; for p in PARAMS { let s = if p.id.len() == 2 && p.id.ends_with(|c: char| c.is_ascii_digit()) { if p.id.ends_with('0') { format!("{}0-7", &p.id[..1]) } else { continue } } else { format!("{}({}..{}={})", p.id, n(p.min as f64), n(p.max as f64), n(p.def as f64)) }; match g.last_mut() { Some(x) if x.0 == p.group => x.1.push(s), _ => g.push((p.group, vec![s])) } } let mut s: String = g.iter().map(|x| format!("{} : {}\n", x.0, x.1.join(" "))).collect(); s += "textes : blend mask key_color lut filter text font color stroke_color shadow_color glow_color bg_color border_color align hl_color voice channel canvas_bg cut_color rl_color lips_color blush_color shade_color hide(pixels|flou|barre, après do visage)\n"; for k in ["melanges", "masques"] { s += &format!("{k} : {}\n", pairs(k).iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(" ")); } s }
        "textes" => format!("styles : {}\nmodèles : {}\nsous-titres : {}", pairs("textes").iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(" "), effects::TEXT_TEMPLATES.iter().enumerate().map(|(i, x)| format!("{i} {}", x.0)).collect::<Vec<_>>().join(", "), effects::CAPTION_STYLES.iter().enumerate().map(|(i, x)| format!("{i} {}", x.0)).collect::<Vec<_>>().join(", ")),
        "cles" | "clés" | "ease" => format!("courbes : {} bez(x1,y1,x2,y2)\nmotion : {}\neffets : fx:NOM:amt|spd|size", crate::model::Ease::every().map(|e| e.0.id()).collect::<Vec<_>>().join(" "), crate::keys::MOVES.iter().map(|m| m.0).collect::<Vec<_>>().join(" ")),
        "polices" => a.fams.iter().filter(|f| f.to_lowercase().contains(&q)).cloned().collect::<Vec<_>>().join(", "),
        "transitions" if q.is_empty() => { let mut m: BTreeMap<&str, Vec<&str>> = BTreeMap::new(); for i in 0..effects::TRANSITIONS.len() { m.entry(effects::trans_info(i).1).or_default().push(effects::TRANSITIONS[i].0); } m.iter().map(|(k, v)| format!("{k} ({}) : {}\n", v.len(), v.iter().take(12).copied().collect::<Vec<_>>().join(" "))).collect::<String>() + "cherche=mot pour filtrer les autres" }
        "animations" => format!("in/out : {}\nloop : {}\ncourbes de vitesse : {}", pairs("animations").iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(" "), pairs("boucles").iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(" "), pairs("courbes").iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(" ")),
        k => { let v = pairs(k); if v.is_empty() { return "sujets : commandes reglages cles effets transitions filtres animations textes voix sfx polices actions".into(); } v.iter().filter(|x| q.is_empty() || x.0.to_lowercase().contains(&q) || x.1.to_lowercase().contains(&q)).map(|x| if x.0.eq_ignore_ascii_case(&x.1) { x.0.clone() } else { format!("{}={}", x.0, x.1) }).collect::<Vec<_>>().join(", ") }
    }
}
fn apply(c: &mut Clip, o: &[(String, String)], t: f64) -> Result<(), String> {
    for (k, v) in o {
        if let Some(p) = param(k) { let x = match v.as_str() { "on" | "true" | "oui" => 1.0, "off" | "false" | "non" => 0.0, _ => num(v)? as f32 }; c.set(k, x.clamp(p.min, p.max), t); }
        else if k == "lut" || k == "canvas_bg" { c.set_str(k, v); }
        else if let Some((_, l)) = [("filter", "filtres"), ("blend", "melanges"), ("mask", "masques"), ("in", "animations"), ("out", "animations"), ("combo", "boucles"), ("loop", "boucles"), ("voice", "voix")].iter().find(|x| x.0 == k) { let v = if v.is_empty() || v == "off" || (k == "blend" && v == "normal") { if k == "blend" { "normal".into() } else { String::new() } } else { near(v, &pairs(l))? }; c.set_str(if k == "loop" { "combo" } else { k }, &v); }
        else if crate::model::STRS.iter().any(|s| s.0 == k) { c.set_str(k, v); if k == "text" { c.set_str("words", ""); } }
        else if k == "style" { let s = near(v, &pairs("textes"))?; edit::apply_style(c, &s); }
        else if k == "name" { c.name = v.clone(); }
        else if k == "reverse" { c.reverse = matches!(v.as_str(), "1" | "on" | "true"); } else if k == "mute" { c.muted = matches!(v.as_str(), "1" | "on" | "true"); } else if k == "off" { c.off = matches!(v.as_str(), "1" | "on" | "true"); }
        else { return Err(format!("réglage « {k} » inconnu (aide reglages)")); }
    }
    Ok(())
}
enum Out { Ok(String), Wait, Hold }
fn run(a: &mut App, l: &str) -> Result<Out, String> {
    let t = split(l);
    let Some(w) = t.first().cloned() else { return Ok(Out::Ok(String::new())) };
    let g = Args::new(&t[1..]);
    let at = g.f("at")?;
    let head = a.ed.head;
    let ok = |s: String| Ok(Out::Ok(s));
    match w.as_str() {
        "media" => { let mut s = vec![]; for p in &t[1..] { let m = a.probe_now(p)?; s.push(format!("m{} {} {}s {}x{}", m.id, m.name, n(m.dur), m.w, m.h)); } ok(s.join("\n")) }
        "add" => {
            let over = g.v.iter().any(|x| x == "over");
            let q = g.a(0)?;
            let m: u32 = match q.trim_start_matches('m').parse() { Ok(m) => m, Err(_) => a.ed.p.media.iter().rev().find(|m| m.name.eq_ignore_ascii_case(q)).map(|m| m.id).ok_or(format!("média « {q} » inconnu : m2, m3… ou le nom du fichier"))? };
            let md = a.ed.p.media(m).cloned().ok_or(format!("média m{m} inconnu"))?;
            let part = match (g.f("in")?, g.f("out")?) { (None, None) => None, (i, o) => { let (i, o) = (i.unwrap_or(0.0).max(0.0), o.unwrap_or(md.dur)); let o = if md.kind == Kind::Image { o } else { o.min(md.dur) }; if o <= i { return Err("out doit être après in".into()); } Some((i, o)) } };
            let end = a.ed.p.tracks[a.ed.main()].clips.last().map_or(0.0, |c| c.end());
            let id = a.ed.add_clip(m, at.unwrap_or(if over || md.kind == Kind::Audio { 0.0 } else { end }), over, part).ok_or("ajout impossible")?;
            let rest: Vec<_> = g.o.iter().filter(|x| !matches!(x.0.as_str(), "at" | "in" | "out")).cloned().collect();
            if let Some(c) = a.ed.p.clip_mut(id) { apply(c, &rest, 0.0)?; }
            ok(String::new())
        }
        "text" | "template" | "sticker" => {
            let dur = g.f("dur")?.unwrap_or(3.0);
            let i = if w == "template" { Some(g.a(0)?.parse::<usize>().map_err(|_| "numéro de modèle attendu")?) } else { None };
            let tx = if i.is_some() { g.v.get(1).cloned() } else { Some(if w == "sticker" { crate::drapeaux::emoji(g.a(0)?).unwrap_or_else(|| g.v[0].clone()) } else { g.a(0)?.to_string() }) };
            let id = a.ed.add_text(tx.as_deref().unwrap_or(""), at.unwrap_or(head), dur, "");
            let mut c = a.ed.p.clip(id).unwrap().clone();
            if let Some(i) = i { a.template(&mut c, i); if let Some(x) = &tx { c.set_str("text", x); } }
            if w == "sticker" { c.p.insert("size".into(), 18.0); c.set_str("sticker", "1"); }
            let mut o: Vec<_> = g.o.iter().filter(|x| !matches!(x.0.as_str(), "at" | "dur")).cloned().collect(); o.sort_by_key(|x| x.0 != "style");
            let r = apply(&mut c, &o, 0.0);
            *a.ed.p.clip_mut(id).unwrap() = c;
            r?; ok(String::new())
        }
        "sfx" => { let k = near(g.a(0)?, &pairs("sfx"))?; let i = library::SFX.iter().position(|x| x.1 == k).unwrap(); a.add_sfx(i, at.unwrap_or(head)); Ok(Out::Wait) }
        "set" => {
            let v = ids(a, g.a(0)?)?;
            a.ed.begin("");
            if let Some(s) = g.f("speed")? { a.ed.set_speed(&v, s.clamp(0.1, 100.0), ""); }
            if let Some(d) = g.f("dur")? { for i in &v { a.ed.set_dur(*i, d); } }
            let o: Vec<_> = g.o.iter().filter(|x| x.0 != "speed" && x.0 != "dur").cloned().collect();
            for i in v { if let Some(c) = a.ed.p.clip_mut(i) { let lt = (head - c.start).clamp(0.0, c.dur); apply(c, &o, lt)?; } }
            ok(String::new())
        }
        "key" => {
            let v = ids(a, g.a(0)?)?; let mut k = g.a(1)?.to_string(); if let Some((f, z)) = k.strip_prefix("fx:").and_then(|r| r.rsplit_once(':')) { k = format!("fx:{}:{z}", near(f, &pairs("effets"))?); } let p = param(&k).ok_or(format!("réglage « {k} » inconnu"))?;
            let plus = g.v.get(2).is_some_and(|x| x == "+");
            let mut ks = vec![];
            if g.v.get(2).is_none_or(|x| x != "off") { for x in t[3..].iter().filter(|x| *x != "+") { let (s, r) = x.split_once('=').ok_or("forme attendue : t=v")?; let (v, e) = r.split_once(':').map_or((r, None), |x| (x.0, Some(x.1))); let e = match e { Some(e) => Some(Ease::parse(e).ok_or(format!("courbe « {e} » inconnue (aide cles)"))?), None => None }; ks.push((num(s)?, (num(v)? as f32).clamp(p.min, p.max), e)); } if ks.is_empty() { return Err("aucune clé donnée".into()); } }
            if let Some((f, _)) = k.strip_prefix("fx:").and_then(|r| r.rsplit_once(':')) && let Some(i) = v.iter().find(|i| a.ed.p.clip(**i).is_some_and(|c| !c.fx.iter().any(|x| x.id == f))) { return Err(format!("{i} n'a pas l'effet « {f} »")); }
            a.ed.begin("");
            for i in v { if let Some(c) = a.ed.p.clip_mut(i) { if !plus { c.k.remove(&k); } for (s, x, e) in &ks { c.set_key(&k, *s, *x, *e); } } }
            ok(String::new())
        }
        "ease" => {
            let v = ids(a, g.a(0)?)?; let k = g.a(1)?.to_string(); let e = g.a(2)?; let e = Ease::parse(e).ok_or(format!("courbe « {e} » inconnue (aide cles)"))?; let at = g.f("t")?;
            a.ed.begin(""); let mut n = 0;
            for i in v { if let Some(c) = a.ed.p.clip_mut(i) { for (id, ks) in c.k.iter_mut() { if k == "*" || *id == k { for x in ks.iter_mut().filter(|x| at.is_none_or(|t| (x.t - t).abs() < 0.02)) { x.e = e; n += 1; } } } } }
            if n == 0 { return Err("aucune image clé à cet endroit".into()); }
            ok(format!("{n} clés"))
        }
        "keymove" => {
            let v = ids(a, g.a(0)?)?; let k = g.a(1)?.to_string(); let (t0, t1) = (num(g.a(2)?)?, num(g.a(3)?)?);
            a.ed.sel = v.clone(); a.ks.sel = v.iter().filter_map(|i| a.ed.p.clip(*i)).flat_map(|c| c.k.iter().filter(|x| k == "*" || *x.0 == k).flat_map(|(n, ks)| ks.iter().filter(|x| (x.t - t0).abs() < 0.02).map(|x| (c.id, n.clone(), x.t)).collect::<Vec<_>>())).collect();
            if a.ks.sel.is_empty() { return Err("aucune image clé à cet endroit".into()); }
            let o = a.keys_orig(); a.keys_move(&o, t1 - t0, 0.0); a.ks.sel.clear();
            ok(String::new())
        }
        "clic" | "tire" | "survol" | "molette" | "touche" | "tape" => { a.gesture(&t[0], &t[1..])?; ok(String::new()) }
        "motion" => {
            let v = ids(a, g.a(0)?)?; let k = g.a(1)?;
            if !crate::keys::MOVES.iter().any(|m| m.0 == k) { return Err(format!("mouvements : {}", crate::keys::MOVES.iter().map(|m| m.0).collect::<Vec<_>>().join(" "))); }
            a.ed.begin(""); for i in v { if let Some(c) = a.ed.p.clip_mut(i) { crate::keys::movement(c, k); } }
            ok(String::new())
        }
        "fx" => {
            let v = ids(a, g.a(0)?)?; let k = g.a(1)?;
            a.ed.begin("");
            if k == "off" { for i in v { if let Some(c) = a.ed.p.clip_mut(i) { for f in c.fx.clone() { c.fx_drop(&f.id); } } } return ok(String::new()); }
            let k = near(k, &pairs("effets"))?;
            let x = crate::model::Fx { id: k.clone(), amt: g.f("amt")?.unwrap_or(1.0) as f32, spd: g.f("spd")?.unwrap_or(1.0) as f32, size: g.f("size")?.unwrap_or(0.5) as f32 };
            for i in v { if let Some(c) = a.ed.p.clip_mut(i) { c.fx.retain(|f| f.id != k); c.fx.push(x.clone()); } }
            ok(String::new())
        }
        "effect" => { let k = near(g.a(0)?, &pairs("effets"))?; let id = a.ed.add_effect(Kind::Fx, &k, at.unwrap_or(head), g.f("dur")?.unwrap_or(3.0)); let (m, s, z) = (g.f("amt")?, g.f("spd")?, g.f("size")?); if let Some(x) = a.ed.p.clip_mut(id).and_then(|c| c.fx.first_mut()) { if let Some(v) = m { x.amt = v as f32; } if let Some(v) = s { x.spd = v as f32; } if let Some(v) = z { x.size = v as f32; } } ok(String::new()) }
        "filter" => { let v = ids(a, g.a(0)?)?; let k = if g.a(1)? == "off" { String::new() } else { near(g.a(1)?, &pairs("filtres"))? }; let m = g.f("amt")?.unwrap_or(1.0) as f32; a.ed.begin(""); for i in v { if let Some(c) = a.ed.p.clip_mut(i) { c.set_str("filter", &k); c.set("lut_amt", m, 0.0); } } ok(String::new()) }
        "adjust" => { let id = a.ed.add_effect(Kind::Adjust, "", at.unwrap_or(0.0), g.f("dur")?.unwrap_or(a.ed.p.dur().max(1.0))); let o: Vec<_> = g.o.iter().filter(|x| x.0 != "at" && x.0 != "dur").cloned().collect(); if let Some(c) = a.ed.p.clip_mut(id) { apply(c, &o, 0.0)?; } ok(String::new()) }
        "trans" => {
            let d = g.f("dur")?.unwrap_or(0.6); let k = g.a(0)?;
            let off = k == "off"; let rnd = k == "random" || g.v.get(1).is_some_and(|x| x == "random");
            let v = match g.v.get(1).map(|s| s.as_str()) { None | Some("all") | Some("random") => ids(a, "main")?, Some(s) => ids(a, s)? };
            let one = v.len() == 1;
            let k = if off || rnd { String::new() } else { near(k, &pairs("transitions"))? };
            let mut c = 0; let mut r = v.len() * 7919 + (head * 100.0) as usize;
            for i in v { r = r.wrapping_mul(1103515245).wrapping_add(12345); let q = if rnd { effects::TRANSITIONS[(r >> 8) % effects::TRANSITIONS.len()].0 } else { &k }; if a.ed.set_trans(i, if off { None } else { Some((q, d)) }) { c += 1; } }
            if one && c == 0 && !off { return Err("pas de clip collé juste après".into()); }
            ok(format!("{c} coupes"))
        }
        "split" => { if let Some(s) = g.f("t")? { let v: Vec<u32> = a.ed.p.tracks.iter().flat_map(|t| &t.clips).filter(|c| c.start < s && c.end() > s).map(|c| c.id).collect(); a.ed.split(&v, s); } else { let v = ids(a, g.a(0)?)?; let s = match g.v.get(1) { Some(s) => num(s)?, None => at.unwrap_or(head) }; if a.ed.split(&v, s).is_empty() { return Err("ce temps n'est pas dans le clip".into()); } } ok(String::new()) }
        "cut" => { let (x, y) = (num(g.a(0)?)?, num(g.a(1)?)?); if y <= x { return Err("B doit être après A".into()); } a.ed.cut_range(x, y, None); ok(String::new()) }
        "del" => { let v = ids(a, g.a(0)?)?; a.ed.delete(&v); ok(String::new()) }
        "move" => { let v = ids(a, g.a(0)?)?; let tr = g.f("track")?.map(|x| x as usize); let s = match at { Some(x) => x, None => a.ed.p.clip(v[0]).unwrap().start }; if v.len() == 1 { a.ed.move_to(v[0], tr, s, ""); } else { let d = s - v.iter().filter_map(|i| a.ed.p.clip(*i)).map(|c| c.start).fold(f64::MAX, f64::min); a.ed.shift(&v, d, ""); } ok(String::new()) }
        "trim" => { let i = ids(a, g.a(0)?)?[0]; if let Some(e) = g.f("end")? { let d = e - a.ed.p.clip(i).unwrap().end(); a.ed.trim(i, false, d, ""); } if let Some(s) = g.f("start")? { let d = s - a.ed.p.clip(i).unwrap().start; a.ed.trim(i, true, d, ""); } ok(String::new()) }
        "dur" => { let d = num(g.a(1)?)?; for i in ids(a, g.a(0)?)? { a.ed.set_dur(i, d); } ok(String::new()) }
        "dup" => { let v = ids(a, g.a(0)?)?; a.ed.duplicate(&v); ok(String::new()) }
        "curve" => { let v = ids(a, g.a(0)?)?; let k = g.a(1)?; if k == "off" { a.ed.set_curve(&v, &[], ""); } else { let k = near(k, &pairs("courbes"))?; let c = effects::CURVES.iter().find(|x| x.0 == k).unwrap().2; a.ed.set_curve(&v, c, ""); } ok(String::new()) }
        "anim" => { let v = ids(a, g.a(0)?)?; a.ed.begin(""); for i in v { if let Some(c) = a.ed.p.clip_mut(i) { apply(c, &g.o, 0.0)?; } } ok(String::new()) }
        "canvas" => { let (x, y) = g.a(0)?.split_once('x').ok_or("forme : 1080x1920")?; let (x, y) = (num(x)? as u32, num(y)? as u32); if !(64..=8192).contains(&x) || !(64..=8192).contains(&y) { return Err("taille hors limites".into()); } a.canvas(x, y); ok(String::new()) }
        "bg" => { let v = g.a(0)?.to_string(); a.ed.begin(""); a.ed.p.bg = v; ok(String::new()) }
        "fps" => { let v = num(g.a(0)?)?; if !(1.0..=120.0).contains(&v) { return Err("1 à 120".into()); } a.ed.begin(""); a.ed.p.fps = v; ok(String::new()) }
        "mark" => { let x = num(g.a(0)?)?; let name = g.v.get(1).cloned().unwrap_or_default(); let color = a.mark_col; a.ed.begin(""); a.ed.p.markers.push(crate::model::Marker { t: x, name, color }); a.ed.p.markers.sort_by(|a, b| a.t.total_cmp(&b.t)); ok(String::new()) }
        "range" => { a.ed.begin(""); a.ed.p.range = if g.a(0)? == "off" { None } else { Some((num(g.a(0)?)?, num(g.a(1)?)?)) }; ok(String::new()) }
        "captions" => {
            if let Some(x) = g.s("lang") { a.cap_opts.0 = x.into(); } if let Some(x) = g.f("words")? { a.cap_opts.2 = (x as i32).clamp(1, 20) as _; } if let Some(x) = g.f("style")? { a.cap_opts.3 = x as usize; }
            if !ops::model_ok(&a.cap_opts.1) { return Err("le modèle de transcription n'est pas installé : l'utilisateur doit cliquer Sous-titres › Télécharger le modèle".into()); }
            a.start_captions(); Ok(Out::Wait)
        }
        "capstyle" => { let i = num(g.a(0)?)? as usize; a.ed.on_captions("", |c| edit::caption_style(c, i)); ok(String::new()) }
        "srt" => { let b = std::fs::read(g.a(0)?).map_err(|e| e.to_string())?; let v = edit::parse_srt(&String::from_utf8_lossy(&b)); let s = a.cap_opts.3; let k = a.ed.add_captions(v, s); ok(format!("{k} sous-titres")) }
        "tts" => { let v = a.voices.get_or_insert_with(crate::plat::voices).clone(); let q = g.s("voice").unwrap_or("").to_lowercase(); let voice = v.iter().find(|x| !q.is_empty() && x.to_lowercase().contains(&q)).or(v.iter().find(|x| x.contains("Hortense") || x.contains("Julie") || x.contains("Paul"))).or(v.first()).cloned().unwrap_or_default(); a.jobs.push(ops::tts(g.a(0)?, &voice, g.f("rate")?.unwrap_or(0.0) as i32, at.unwrap_or(head))); Ok(Out::Wait) }
        "wait" => Ok(Out::Wait),
        "info" => {
            let hd = a.ed.head; a.grab(hd, 1280, 720);
            let t = std::time::Instant::now();
            for _ in 0..4 { a.grab(hd, 1280, 720); }
            let ms = t.elapsed().as_secs_f64() * 250.0;
            Ok(Out::Ok(format!("Bouture {} {} · {} · encodeur {} · image 720p {:.0} ms · {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, a.gpu.name(), crate::plat::encoder(false).unwrap_or("processeur"), ms, if crate::media::cmd("ffmpeg").arg("-version").stdout(std::process::Stdio::null()).status().is_ok() { "ffmpeg présent" } else { "ffmpeg absent" })))
        }
        "do" => {
            let k = g.a(0)?.to_string();
            if !ACTS.split(' ').any(|x| x == k) && !ops::VIDEO_OPS.iter().any(|o| o.0 == k) { return Err(format!("action « {k} » inconnue (aide actions)")); }
            if g.v.len() > 1 { a.ed.sel = ids(a, &g.v[1..].join(","))?; }
            let (j, t0) = (a.jobs.len(), std::time::Instant::now()); a.act(&k);
            if a.jobs.len() > j { Ok(Out::Wait) } else { ok(a.toast.as_ref().filter(|t| t.1 >= t0).map(|t| t.0.clone()).unwrap_or_default()) }
        }
        "cam" => { let n = num(g.a(0)?)? as u32; let t = g.f("t")?.or(at).unwrap_or(head); if a.cam(n, t) { ok(String::new()) } else { Err(format!("pas de caméra {n} à cet instant (do multicam d'abord)")) } }
        "suivre" => {
            let i = ids(a, g.a(0)?)?[0]; let (x, y) = g.a(1)?.split_once(',').ok_or("suivre ID x,y (0 à 1 dans l'image)")?;
            if a.ed.p.clip(i).is_some_and(|c| c.kind == Kind::Video) { return Err("ID est le texte, l'autocollant ou l'image qui suit".into()); }
            let src = a.ed.video_under().ok_or("pas de vidéo sous la tête de lecture")?;
            a.track_at(src, i, eframe::egui::pos2(num(x)? as f32, num(y)? as f32)); Ok(Out::Wait)
        }
        "replace" => { let i = ids(a, g.a(0)?)?[0]; let k = num(g.a(1)?.trim_start_matches('m'))? as u32; if a.ed.replace(i, k) { ok(String::new()) } else { Err("replace ID mN (N : vidéo ou image importée)".into()) } }
        "piste" => {
            let i = num(g.a(0)?.trim_start_matches(['T', 't']))? as usize; if i >= a.ed.p.tracks.len() { return Err(format!("piste {i} introuvable")); }
            let v = [g.f("verrou")?, g.f("masque")?, g.f("muet")?]; if v.iter().all(|x| x.is_none()) { return Err("piste N verrou=1|0 masque=1|0 muet=1|0".into()); }
            a.ed.begin(""); let t = &mut a.ed.p.tracks[i];
            if let Some(x) = v[0] { t.lock = x > 0.5; } if let Some(x) = v[1] { t.hide = x > 0.5; } if let Some(x) = v[2] { t.mute = x > 0.5; }
            ok(String::new())
        }
        "passage" => { let i = ids(a, g.a(0)?)?; let v: Vec<_> = i.iter().filter_map(|i| a.ed.p.clip(*i)).map(|c| (c.start, c.end())).collect(); for (x, y) in v.into_iter().rev() { a.ed.cut_range(x, y, None); } ok(String::new()) }
        "head" => { let x = num(g.a(0)?)?; a.seek(x); ok(String::new()) }
        "play" => { if !a.player.playing() { a.toggle_play(); } ok(String::new()) }
        "stop" | "pause" => { a.act("stop"); ok(String::new()) }
        "undo" => { for _ in 0..g.v.first().and_then(|s| s.parse().ok()).unwrap_or(1) { a.ed.undo(); } ok(String::new()) }
        "redo" => { a.ed.redo(); ok(String::new()) }
        "save" => { let p = match g.v.first() { Some(p) => if p.ends_with(".bouture") || p.ends_with(".montaj") { p.clone() } else { format!("{p}.bouture") }, None if !a.ed.path.is_empty() => a.ed.path.clone(), _ => ops::fresh("Projets", &a.ed.p.name, "bouture") }; if a.save_to(&p) { ok(p) } else { Err("enregistrement impossible".into()) } }
        "resume" => { a.resume(); ok(String::new()) }
        "open" => { if a.ed.dirty && a.ed.p.dur() > 0.0 { return Err("projet en cours non enregistré : save d'abord, ou « new force »".into()); } a.open(g.a(0)?)?; ok(String::new()) }
        "new" => { if !l.contains("force") && a.ed.dirty && a.ed.p.dur() > 0.0 { return Err("projet en cours non enregistré : save d'abord".into()); } a.reset(Default::default(), ""); ok(String::new()) }
        "still" => { let p = g.a(0)?.to_string(); if let Some(x) = at { a.ed.head = x; } a.still(Some(p.clone())); ok(p) }
        "export" => {
            if a.ed.p.dur() <= 0.0 { return Err("timeline vide".into()); }
            let mut s = crate::export::Settings::new(&a.ed.p);
            if let Some(c) = g.s("codec") { s.codec = c.into(); s.ext = match c { "h264" | "hevc" => "mp4", "prores" => "mov", "aac" => "m4a", "gif" | "mp3" | "wav" | "flac" => c, _ => return Err("codec inconnu".into()) }.into(); }
            if let Some(r) = g.f("res")? { s.short = r as _; } if let Some(r) = g.f("fps")? { s.fps = r as _; } if let Some(r) = g.f("kbps")? { s.kbps = r as _; }
            if let Some((x, y)) = g.s("range").and_then(|r| r.split_once('-')) { s.range = Some((num(x)?, num(y)?)); }
            s.srt = g.v.iter().any(|x| x == "srt");
            s.path = match g.s("path") { Some(p) => p.into(), None => ops::fresh("Exports", &a.ed.p.name, &s.ext) };
            let (p, snd) = (s.path.clone(), matches!(s.codec.as_str(), "mp3" | "wav" | "aac" | "flac"));
            let old = std::mem::replace(&mut a.set, s); a.start_export(); a.set = old;
            if g.v.iter().any(|x| x == "wait") && !snd { return Ok(Out::Hold); }
            if snd { return Ok(Out::Wait); }
            ok(format!("export lancé → {p}"))
        }
        _ => Err(format!("commande « {w} » inconnue (voir aide)")),
    }
}
fn busy(a: &App) -> bool { !a.jobs.is_empty() || a.importing > 0 }

pub struct Batch { lines: Vec<String>, i: usize, out: Vec<String>, before: BTreeMap<u32, String>, depth: usize, dur: f64, wait: bool }
pub fn handle(a: &mut App, mut rq: Request) {
    match rq.tool.as_str() {
        "etat" => { let s = match rq.args["clip"].as_u64() { Some(i) => a.ed.p.clip(i as u32).map(|c| format!("{}{}", line_of(c, true), if c.kind == Kind::Text { format!("\ntexte : {}\n{}", c.st("text"), c.s.iter().filter(|x| x.0 != "text" && x.0 != "words").map(|x| format!("{}={} ", x.0, x.1)).collect::<String>()) } else { String::new() })).unwrap_or("clip introuvable".into()), None => state(a) }; rq.reply.send(s) }
        "aide" => { let s = help(a, rq.args["sujet"].as_str().unwrap_or(""), rq.args["cherche"].as_str().unwrap_or("")); rq.reply.send(s) }
        "voir" => {
            if rq.args["ecran"] == true {
                let p = std::env::temp_dir().join("bouture-ecran.png");
                if rq.step == 0 { let _ = std::fs::remove_file(&p); let q = p.clone();
                    a.ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Screenshot(eframe::egui::ScreenshotCallback::new(move |im| {
                        let px: Vec<u8> = im.pixels().iter().flat_map(|c| c.to_array()).collect();
                        let tmp = q.with_extension("tmp.png");
                        let _ = crate::export::save_image(&px, im.size()[0] as i32, im.size()[1] as i32, &tmp.to_string_lossy()).map(|_| std::fs::rename(&tmp, &q));
                    }))); a.ctx.request_repaint(); rq.step = 1; }
                match std::fs::read(&p) { Ok(b) if !b.is_empty() => rq.reply.image("écran".into(), b64(&b), "image/png"), _ if rq.since.elapsed().as_secs() > 8 => rq.reply.send("fenêtre réduite ou cachée : capture impossible".into()), _ => a.link.back(rq) }
                return;
            }
            let t = rq.args["t"].as_f64().unwrap_or(a.ed.head);
            let l = rq.args["l"].as_u64().unwrap_or(360).clamp(80, 1280) as f32;
            let k = l / a.ed.p.w.max(a.ed.p.h) as f32;
            let (w, h) = ((a.ed.p.w as f32 * k) as i32 / 2 * 2, (a.ed.p.h as f32 * k) as i32 / 2 * 2);
            let px = a.grab(t, w, h);
            let p = std::env::temp_dir().join("bouture-voir.jpg"); let ps = p.to_string_lossy().to_string();
            match crate::export::save_image(&px, w, h, &ps).and_then(|_| std::fs::read(&p).map_err(|e| e.to_string())) { Ok(b) => rq.reply.image(format!("{} s", n(t)), b64(&b), "image/jpeg"), Err(e) => rq.reply.send(e) }
        }
        "faire" => {
            let mut b = if rq.step == 0 { rq.step = 1; let c = rq.args["c"].as_str().unwrap_or("").to_string(); Batch { lines: c.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with("//")).collect(), i: 0, out: vec![], before: snap(a), depth: a.ed.depth(), dur: a.ed.p.dur(), wait: false } } else { a.batch.take().unwrap() };
            if b.wait { if busy(a) { a.batch = Some(b); a.link.back(rq); return; } b.wait = false; if let Some((m, _, true)) = &a.toast && !b.out.iter().any(|o| o.contains(m.as_str())) { b.out.push(format!("✗ {m}")); a.toast = None; } }
            while b.i < b.lines.len() {
                let l = b.lines[b.i].clone(); b.i += 1;
                a.link.note(l.clone());
                if l.starts_with("export") && b.out.iter().any(|o| o.starts_with("✗ ligne")) { b.out.push("✗ export pas lancé : une ligne a échoué avant".into()); continue; }
                // une étape d'annulation par lot, quelle que soit la commande
                match run(a, &l) {
                    Ok(Out::Ok(s)) => { if !s.is_empty() { b.out.push(s); } }
                    Ok(Out::Wait) => { b.wait = true; a.batch = Some(b); a.link.back(rq); a.ctx.request_repaint(); return; }
                    Ok(Out::Hold) => { let s = fin(a, &b); a.waiters.push((a.queue.len() + a.export.is_some() as usize, rq.reply, if s == "ok" { String::new() } else { s + "\n" })); return; }
                    Err(e) => b.out.push(format!("✗ ligne {} « {} » : {e}", b.i, l.chars().take(50).collect::<String>())),
                }
            }
            let s = fin(a, &b);
            rq.reply.send(s);
        }
        t => { let s = format!("outil « {t} » inconnu"); rq.reply.send(s) }
    }
}
fn fin(a: &mut App, b: &Batch) -> String {
    if a.ed.depth() > b.depth { a.ed.squash(b.depth); }
    a.ed.settle();
    let now = snap(a);
    let mut o = b.out.clone();
    let mut ch: Vec<&String> = now.iter().filter(|(k, v)| b.before.get(k) != Some(v)).map(|x| x.1).collect();
    let tot = ch.len(); if tot > 25 { ch.truncate(25); }
    for l in ch { o.push(format!("~ {l}")); }
    if tot > 25 { o.push(format!("… {} autres clips changés", tot - 25)); }
    let del: Vec<String> = b.before.keys().filter(|k| !now.contains_key(k)).map(|k| k.to_string()).collect();
    if !del.is_empty() { o.push(format!("supprimés {}", del.join(","))); }
    if (a.ed.p.dur() - b.dur).abs() > 0.005 { o.push(format!("durée {}", n(a.ed.p.dur()))); }
    if o.is_empty() { "ok".into() } else { o.join("\n") }
}
pub fn b64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) { let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; for i in 0..4 { if i <= c.len() { s.push(T[(v >> (18 - 6 * i) & 63) as usize] as char); } else { s.push('='); } } }
    s
}
impl App {
    /// Compile tous les effets et transitions, vérifie que chacun produit une image.
    pub fn selftest(&mut self) -> String {
        let mut o = String::new();
        self.gpu.enter();
        let (mut ok, mut ko) = (0, 0);
        for x in effects::FX { if self.gpu.compile_fx(x.id) { ok += 1; } else { ko += 1; o += &format!("effet KO {}\n", x.id); } }
        o += &format!("effets : {ok} ok, {ko} ko\n"); (ok, ko) = (0, 0);
        let mut bad = vec![];
        for i in 0..effects::TRANSITIONS.len() { if self.gpu.compile_trans(i) { ok += 1; } else { ko += 1; bad.push(effects::TRANSITIONS[i].0); } }
        o += &format!("transitions : {ok} ok, {ko} ko {}\n", bad.join(" "));
        self.gpu.leave();
        for e in &self.gpu.errors { o += &format!("--- {}\n", e.chars().take(400).collect::<String>()); }
        o
    }
}
