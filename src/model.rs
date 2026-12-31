//! Le projet : médias, pistes, clips. Chaque réglage numérique est un paramètre nommé (table PARAMS),
//! donc l'inspecteur, les images-clés et les commandes de Claude partagent la même source.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub struct Param {
    pub id: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    pub group: &'static str,
}
const fn p(id: &'static str, label: &'static str, min: f32, max: f32, def: f32, group: &'static str) -> Param {
    Param { id, label, min, max, def, group }
}
pub const PARAMS: &[Param] = &[
    p("x", "Position X", -2.0, 2.0, 0.0, "transform"),
    p("y", "Position Y", -2.0, 2.0, 0.0, "transform"),
    p("scale", "Échelle", 0.0, 8.0, 1.0, "transform"),
    p("sx", "Largeur", 0.01, 5.0, 1.0, "transform"),
    p("sy", "Hauteur", 0.01, 5.0, 1.0, "transform"),
    p("rot", "Rotation", -360.0, 360.0, 0.0, "transform"),
    p("opacity", "Opacité", 0.0, 1.0, 1.0, "blend"),
    p("flipx", "Miroir horizontal", 0.0, 1.0, 0.0, "flag"),
    p("flipy", "Miroir vertical", 0.0, 1.0, 0.0, "flag"),
    p("cl", "Rogner à gauche", 0.0, 0.95, 0.0, "crop"),
    p("cr", "Rogner à droite", 0.0, 0.95, 0.0, "crop"),
    p("ct", "Rogner en haut", 0.0, 0.95, 0.0, "crop"),
    p("cb", "Rogner en bas", 0.0, 0.95, 0.0, "crop"),
    p("radius", "Coins arrondis", 0.0, 1.0, 0.0, "style"),
    p("border", "Contour", 0.0, 0.1, 0.0, "style"),
    p("shadow", "Ombre", 0.0, 1.0, 0.0, "style"),
    p("tiltx", "Perspective horizontale", -1.0, 1.0, 0.0, "style"),
    p("tilty", "Perspective verticale", -1.0, 1.0, 0.0, "style"),
    // réglages d'image
    p("temp", "Température", -1.0, 1.0, 0.0, "color"),
    p("tint", "Teinte", -1.0, 1.0, 0.0, "color"),
    p("sat", "Saturation", -1.0, 1.0, 0.0, "color"),
    p("vib", "Vibrance", -1.0, 1.0, 0.0, "color"),
    p("hue", "Rotation des couleurs", -1.0, 1.0, 0.0, "color"),
    p("expo", "Exposition", -1.0, 1.0, 0.0, "light"),
    p("bright", "Luminosité", -1.0, 1.0, 0.0, "light"),
    p("contrast", "Contraste", -1.0, 1.0, 0.0, "light"),
    p("high", "Hautes lumières", -1.0, 1.0, 0.0, "light"),
    p("shad", "Ombres", -1.0, 1.0, 0.0, "light"),
    p("white", "Blancs", -1.0, 1.0, 0.0, "light"),
    p("black", "Noirs", -1.0, 1.0, 0.0, "light"),
    p("sharp", "Netteté", 0.0, 1.0, 0.0, "detail"),
    p("clarity", "Clarté", -1.0, 1.0, 0.0, "detail"),
    p("fade", "Estompage", 0.0, 1.0, 0.0, "detail"),
    p("grain", "Grain", 0.0, 1.0, 0.0, "detail"),
    p("vign", "Vignette", -1.0, 1.0, 0.0, "detail"),
    p("skin", "Lissage de la peau", 0.0, 1.0, 0.0, "detail"),
    p("lut_amt", "Intensité du LUT", 0.0, 1.0, 1.0, "lut"),
    // roues de couleur
    p("lift_r", "Ombres R", -0.5, 0.5, 0.0, "wheel"), p("lift_g", "Ombres V", -0.5, 0.5, 0.0, "wheel"), p("lift_b", "Ombres B", -0.5, 0.5, 0.0, "wheel"),
    p("gam_r", "Tons moyens R", -0.5, 0.5, 0.0, "wheel"), p("gam_g", "Tons moyens V", -0.5, 0.5, 0.0, "wheel"), p("gam_b", "Tons moyens B", -0.5, 0.5, 0.0, "wheel"),
    p("gain_r", "Hautes lum. R", -0.5, 0.5, 0.0, "wheel"), p("gain_g", "Hautes lum. V", -0.5, 0.5, 0.0, "wheel"), p("gain_b", "Hautes lum. B", -0.5, 0.5, 0.0, "wheel"),
    // TSL par couleur : 0 rouge,1 orange,2 jaune,3 vert,4 cyan,5 bleu,6 violet,7 magenta
    p("h0", "Teinte", -1.0, 1.0, 0.0, "hsl"), p("s0", "Saturation", -1.0, 1.0, 0.0, "hsl"), p("l0", "Luminance", -1.0, 1.0, 0.0, "hsl"),
    p("h1", "Teinte", -1.0, 1.0, 0.0, "hsl"), p("s1", "Saturation", -1.0, 1.0, 0.0, "hsl"), p("l1", "Luminance", -1.0, 1.0, 0.0, "hsl"),
    p("h2", "Teinte", -1.0, 1.0, 0.0, "hsl"), p("s2", "Saturation", -1.0, 1.0, 0.0, "hsl"), p("l2", "Luminance", -1.0, 1.0, 0.0, "hsl"),
    p("h3", "Teinte", -1.0, 1.0, 0.0, "hsl"), p("s3", "Saturation", -1.0, 1.0, 0.0, "hsl"), p("l3", "Luminance", -1.0, 1.0, 0.0, "hsl"),
    p("h4", "Teinte", -1.0, 1.0, 0.0, "hsl"), p("s4", "Saturation", -1.0, 1.0, 0.0, "hsl"), p("l4", "Luminance", -1.0, 1.0, 0.0, "hsl"),
    p("h5", "Teinte", -1.0, 1.0, 0.0, "hsl"), p("s5", "Saturation", -1.0, 1.0, 0.0, "hsl"), p("l5", "Luminance", -1.0, 1.0, 0.0, "hsl"),
    p("h6", "Teinte", -1.0, 1.0, 0.0, "hsl"), p("s6", "Saturation", -1.0, 1.0, 0.0, "hsl"), p("l6", "Luminance", -1.0, 1.0, 0.0, "hsl"),
    p("h7", "Teinte", -1.0, 1.0, 0.0, "hsl"), p("s7", "Saturation", -1.0, 1.0, 0.0, "hsl"), p("l7", "Luminance", -1.0, 1.0, 0.0, "hsl"),
    // incrustation
    p("key", "Incrustation couleur", 0.0, 1.0, 0.0, "flag"),
    p("key_sim", "Intensité", 0.0, 1.0, 0.3, "chroma"),
    p("key_soft", "Douceur du bord", 0.0, 1.0, 0.15, "chroma"),
    p("key_spill", "Retrait du reflet", 0.0, 1.0, 0.5, "chroma"),
    // personne détourée
    p("cut", "Enlever le fond", 0.0, 1.0, 0.0, "flag"),
    p("cut_inv", "Garder le fond", 0.0, 1.0, 0.0, "flag"),
    p("cut_soft", "Douceur du bord", 0.0, 1.0, 0.3, "cut"),
    p("cut_edge", "Élargir", -1.0, 1.0, 0.0, "cut"),
    p("cut_line", "Contour", 0.0, 1.0, 0.0, "cut"),
    p("bokeh", "Flou du fond", 0.0, 1.0, 0.0, "cut"),
    p("bgdim", "Assombrir le fond", 0.0, 1.0, 0.0, "cut"),
    p("bggray", "Fond noir et blanc", 0.0, 1.0, 0.0, "cut"),
    p("rl", "Lumière", 0.0, 1.0, 0.0, "relight"),
    p("rlx", "Position X", -1.0, 1.0, -0.4, "relight"),
    p("rly", "Position Y", -1.0, 1.0, 0.4, "relight"),
    // visage
    p("f_slim", "Affiner le visage", -1.0, 1.0, 0.0, "face"),
    p("f_eye", "Yeux", -1.0, 1.0, 0.0, "face"),
    p("f_nose", "Affiner le nez", -1.0, 1.0, 0.0, "face"),
    p("f_chin", "Menton", -1.0, 1.0, 0.0, "face"),
    p("f_fore", "Front", -1.0, 1.0, 0.0, "face"),
    p("f_mouth", "Bouche", -1.0, 1.0, 0.0, "face"),
    p("f_smile", "Sourire", -1.0, 1.0, 0.0, "face"),
    p("f_skin", "Lisser la peau", 0.0, 1.0, 0.0, "makeup"),
    p("f_dark", "Cernes", 0.0, 1.0, 0.0, "makeup"),
    p("f_teeth", "Dents blanches", 0.0, 1.0, 0.0, "makeup"),
    p("f_bright", "Éclat des yeux", 0.0, 1.0, 0.0, "makeup"),
    p("f_lips", "Rouge à lèvres", 0.0, 1.0, 0.0, "makeup"),
    p("f_blush", "Blush", 0.0, 1.0, 0.0, "makeup"),
    p("f_shadow", "Fard à paupières", 0.0, 1.0, 0.0, "makeup"),
    // masque
    p("mx", "Centre X", -1.0, 1.0, 0.0, "mask"),
    p("my", "Centre Y", -1.0, 1.0, 0.0, "mask"),
    p("mw", "Largeur", 0.01, 2.0, 0.5, "mask"),
    p("mh", "Hauteur", 0.01, 2.0, 0.5, "mask"),
    p("mrot", "Rotation", -180.0, 180.0, 0.0, "mask"),
    p("mfeather", "Contour progressif", 0.0, 1.0, 0.0, "mask"),
    p("mround", "Arrondi", 0.0, 1.0, 0.0, "mask"),
    p("minv", "Inverser", 0.0, 1.0, 0.0, "flag"),
    // audio
    p("vol", "Volume (dB)", -60.0, 20.0, 0.0, "audio"),
    p("fadein", "Fondu d'entrée (s)", 0.0, 10.0, 0.0, "audio"),
    p("fadeout", "Fondu de sortie (s)", 0.0, 10.0, 0.0, "audio"),
    p("pan", "Balance", -1.0, 1.0, 0.0, "audio"),
    p("pitch", "Hauteur (demi-tons)", -12.0, 12.0, 0.0, "audio"),
    p("denoise", "Réduction du bruit", 0.0, 1.0, 0.0, "audio"),
    p("enhance", "Clarté de la voix", 0.0, 1.0, 0.0, "audio"),
    p("duck", "Baisser sous la voix", 0.0, 1.0, 0.0, "audio"),
    p("norm", "Normaliser le volume", 0.0, 1.0, 0.0, "flag"),
    p("vfx_amt", "Intensité de l'effet", 0.0, 1.0, 0.7, "voice"),
    // texte
    p("size", "Taille", 1.0, 40.0, 7.0, "text"),
    p("ls", "Espacement des lettres", -0.2, 1.0, 0.0, "text"),
    p("lh", "Interligne", 0.6, 3.0, 1.2, "text"),
    p("wrap", "Largeur du bloc", 0.1, 1.5, 0.85, "text"),
    p("bend", "Courbure", -1.0, 1.0, 0.0, "text"),
    p("bold", "Gras", 0.0, 1.0, 1.0, "flag"),
    p("italic", "Italique", 0.0, 1.0, 0.0, "flag"),
    p("under", "Souligné", 0.0, 1.0, 0.0, "flag"),
    p("caps", "Majuscules", 0.0, 1.0, 0.0, "flag"),
    p("stroke", "Épaisseur du contour", 0.0, 1.0, 0.0, "tstroke"),
    p("tshadow", "Opacité de l'ombre", 0.0, 1.0, 0.0, "tshadow"),
    p("tsh_dist", "Distance de l'ombre", 0.0, 1.0, 0.25, "tshadow"),
    p("tsh_blur", "Flou de l'ombre", 0.0, 1.0, 0.3, "tshadow"),
    p("glow", "Lueur", 0.0, 1.0, 0.0, "tshadow"),
    p("bg", "Opacité du fond", 0.0, 1.0, 0.0, "tbg"),
    p("bg_round", "Arrondi du fond", 0.0, 1.0, 0.3, "tbg"),
    p("bg_pad", "Marge du fond", 0.0, 2.0, 0.4, "tbg"),
    // animations
    p("in_dur", "Durée d'entrée (s)", 0.1, 5.0, 0.5, "anim"),
    p("out_dur", "Durée de sortie (s)", 0.1, 5.0, 0.5, "anim"),
    p("combo_dur", "Durée d'un cycle (s)", 0.2, 10.0, 1.5, "anim"),
    // effets
    p("amt", "Intensité", 0.0, 1.0, 1.0, "fx"),
    p("fspd", "Vitesse", 0.0, 3.0, 1.0, "fx"),
    p("fsize", "Taille", 0.0, 1.0, 0.5, "fx"),
];
pub fn param(id: &str) -> Option<&'static Param> {
    if let Some((_, k)) = id.strip_prefix("fx:").and_then(|r| r.rsplit_once(':')) { return FXP.iter().find(|p| p.id == k); }
    PARAMS.iter().find(|p| p.id == id)
}
/// Réglages d'un effet posé sur un clip : `fx:<effet>:amt`.
const FXP: [Param; 3] = [p("amt", "Force", 0.0, 1.0, 1.0, "fxk"), p("spd", "Vitesse", 0.0, 3.0, 1.0, "fxk"), p("size", "Taille", 0.0, 1.0, 0.5, "fxk")];
/// Réglages texte (chaînes) acceptés, avec leur valeur par défaut.
pub const STRS: &[(&str, &str)] = &[
    ("blend", "normal"), ("mask", ""), ("key_color", "#00ff00"), ("border_color", "#ffffff"), ("lut", ""), ("filter", ""),
    ("text", ""), ("font", "Segoe UI"), ("color", "#ffffff"), ("stroke_color", "#000000"), ("shadow_color", "#000000"),
    ("glow_color", "#ffffff"), ("bg_color", "#000000"), ("align", "center"), ("hl_color", ""), ("words", ""),
    ("in", ""), ("out", ""), ("combo", ""), ("voice", ""), ("channel", ""), ("canvas_bg", ""), ("fx", ""),
    ("matte", ""), ("faces", ""), ("cut_color", "#ffffff"), ("rl_color", "#ffe2b8"), ("lips_color", "#b3122e"), ("blush_color", "#e0567a"), ("shade_color", "#7a4fb0"), ("hide", ""), ("cam", ""),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind { Video, Image, Audio, Text, Fx, Filter, Adjust, Compound }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackKind { Main, Overlay, Text, Effect, Audio }

/// `Bez` : courbe libre (deux poignées, comme en CSS). `Smooth` : passe par les clés voisines sans à-coup.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ease { Linear, In, Out, InOut, Hold, Back, Bounce, Smooth, Elastic, Bez([f32; 4]) }
/// Courbes prêtes à l'emploi.
pub const BEZ: &[(&str, &str, [f32; 4])] = &[
    ("doux_in", "Départ doux", [0.42, 0.0, 1.0, 1.0]), ("doux_out", "Arrivée douce", [0.0, 0.0, 0.58, 1.0]), ("doux_inout", "Doux léger", [0.42, 0.0, 0.58, 1.0]),
    ("fort_in", "Départ fort", [0.7, 0.0, 0.84, 0.0]), ("fort_out", "Arrivée forte", [0.16, 1.0, 0.3, 1.0]), ("fort_inout", "Coup de fouet", [0.87, 0.0, 0.13, 1.0]),
    ("rapide", "Lent, vite, lent", [0.9, 0.1, 0.1, 0.9]), ("frein", "Vite, lent, vite", [0.1, 0.7, 0.9, 0.3]),
    ("elan", "Prise d'élan", [0.36, 0.0, 0.66, -0.56]), ("elan2", "Élan et dépassement", [0.68, -0.6, 0.32, 1.6]), ("depasse", "Grand dépassement", [0.2, 1.9, 0.4, 1.0]),
];
fn bez(b: [f32; 4], x: f32) -> f32 {
    if x <= 0.0 { return 0.0; } if x >= 1.0 { return 1.0; }
    let g = |a: f32, b: f32, u: f32| { let v = 1.0 - u; 3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..18 { let m = (lo + hi) * 0.5; if g(b[0].clamp(0.0, 1.0), b[2].clamp(0.0, 1.0), m) < x { lo = m } else { hi = m } }
    g(b[1], b[3], (lo + hi) * 0.5)
}
impl Ease {
    pub const ALL: [(Ease, &'static str, &'static str); 9] = [
        (Ease::Linear, "linear", "Linéaire"), (Ease::In, "in", "Accélérer"), (Ease::Out, "out", "Ralentir"),
        (Ease::InOut, "inout", "Doux"), (Ease::Hold, "hold", "Maintenir"), (Ease::Back, "back", "Dépassement"), (Ease::Bounce, "bounce", "Rebond"),
        (Ease::Smooth, "smooth", "Fluide"), (Ease::Elastic, "elastic", "Élastique"),
    ];
    pub fn parse(s: &str) -> Option<Ease> {
        let s = match s { "lineaire" | "linéaire" => "linear", "lisse" => "smooth", "rebond" => "bounce", "elastique" | "élastique" => "elastic", "palier" | "pause" => "hold", "doux" => "inout", s => s };
        if let Some(e) = Self::ALL.iter().find(|e| e.1 == s) { return Some(e.0); }
        if let Some(b) = BEZ.iter().find(|b| b.0 == s) { return Some(Ease::Bez(b.2)); }
        let v: Vec<f32> = s.trim_start_matches("bez").trim_matches(['(', ')']).split(',').filter_map(|x| x.trim().parse().ok()).filter(|x: &f32| x.is_finite()).collect();
        (v.len() == 4).then(|| Ease::Bez([v[0].clamp(0.0, 1.0), v[1].clamp(-3.0, 4.0), v[2].clamp(0.0, 1.0), v[3].clamp(-3.0, 4.0)]))
    }
    pub fn id(self) -> String {
        if let Some(e) = Self::ALL.iter().find(|e| e.0 == self) { return e.1.into(); }
        let Ease::Bez(b) = self else { return String::new() };
        BEZ.iter().find(|x| x.2 == b).map_or_else(|| format!("bez({:.2},{:.2},{:.2},{:.2})", b[0], b[1], b[2], b[3]), |x| x.0.into())
    }
    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|e| e.0 == self).map(|e| e.2).or_else(|| if let Ease::Bez(b) = self { BEZ.iter().find(|x| x.2 == b).map(|x| x.1) } else { None }).unwrap_or("Courbe libre")
    }
    /// Toutes les courbes proposées.
    pub fn every() -> impl Iterator<Item = (Ease, &'static str)> { Self::ALL.iter().map(|e| (e.0, e.2)).chain(BEZ.iter().map(|b| (Ease::Bez(b.2), b.1))) }
    /// Poignées équivalentes, pour reprendre une courbe toute faite à la main.
    pub fn handles(self) -> [f32; 4] {
        match self {
            Ease::Bez(b) => b, Ease::Linear | Ease::Smooth => [0.33, 0.33, 0.67, 0.67], Ease::In => [0.32, 0.0, 0.67, 0.0], Ease::Out => [0.33, 1.0, 0.68, 1.0],
            Ease::Back => [0.34, 1.56, 0.64, 1.0], _ => [0.65, 0.0, 0.35, 1.0],
        }
    }
    pub fn f(self, x: f32) -> f32 {
        match self {
            Ease::Linear | Ease::Smooth => x,
            Ease::Bez(b) => bez(b, x),
            Ease::Elastic => if x <= 0.0 { 0.0 } else if x >= 1.0 { 1.0 } else { 2f32.powf(-10.0 * x) * ((x * 10.0 - 0.75) * std::f32::consts::TAU / 3.0).sin() + 1.0 },
            Ease::In => x * x * x,
            Ease::Out => 1.0 - (1.0 - x).powi(3),
            Ease::InOut => if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 },
            Ease::Hold => if x >= 1.0 { 1.0 } else { 0.0 },
            Ease::Back => { let c = 1.70158; 1.0 + (c + 1.0) * (x - 1.0).powi(3) + c * (x - 1.0).powi(2) }
            Ease::Bounce => {
                let (n, d) = (7.5625, 2.75);
                if x < 1.0 / d { n * x * x }
                else if x < 2.0 / d { let x = x - 1.5 / d; n * x * x + 0.75 }
                else if x < 2.5 / d { let x = x - 2.25 / d; n * x * x + 0.9375 }
                else { let x = x - 2.625 / d; n * x * x + 0.984375 }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key { pub t: f64, pub v: f32, pub e: Ease }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fx { pub id: String, pub amt: f32, pub spd: f32, pub size: f32 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trans { pub id: String, pub dur: f64 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: u32,
    pub kind: Kind,
    pub start: f64,
    pub dur: f64,
    #[serde(default)] pub name: String,
    #[serde(default)] pub media: u32,
    /// Point d'entrée dans la source (secondes source).
    #[serde(default)] pub inp: f64,
    #[serde(default = "one")] pub speed: f64,
    /// Courbe de vitesse : (position 0..1 dans la source utilisée, multiplicateur).
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub curve: Vec<[f32; 2]>,
    #[serde(default)] pub reverse: bool,
    #[serde(default)] pub freeze: bool,
    /// true : la voix suit la vitesse (effet « chipmunk »).
    #[serde(default)] pub shift_pitch: bool,
    #[serde(default)] pub off: bool,
    #[serde(default)] pub muted: bool,
    #[serde(default)] pub group: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub p: BTreeMap<String, f32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub k: BTreeMap<String, Vec<Key>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub s: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub fx: Vec<Fx>,
    /// Courbes RVB : maître, R, V, B ; points triés.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub curves: Vec<Vec<[f32; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub trans: Option<Trans>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub tracks: Vec<Track>,
    /// Temps forts musicaux (secondes source).
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub beats: Vec<f64>,
}
fn one() -> f64 { 1.0 }

impl Clip {
    pub fn new(id: u32, kind: Kind, start: f64, dur: f64) -> Self {
        Clip { id, kind, start, dur, name: String::new(), media: 0, inp: 0.0, speed: 1.0, curve: vec![], reverse: false, freeze: false,
            shift_pitch: false, off: false, muted: false, group: 0, p: Default::default(), k: Default::default(), s: Default::default(),
            fx: vec![], curves: vec![], trans: None, tracks: vec![], beats: vec![] }
    }
    pub fn end(&self) -> f64 { self.start + self.dur }
    /// Valeur d'un paramètre au temps local `t` (secondes depuis le début du clip).
    pub fn v(&self, id: &str, t: f64) -> f32 {
        if let Some(ks) = self.k.get(id) && !ks.is_empty() {
            if t <= ks[0].t { return ks[0].v; }
            for (i, w) in ks.windows(2).enumerate() {
                if t < w[1].t {
                    let h = (w[1].t - w[0].t).max(1e-6);
                    let x = ((t - w[0].t) / h) as f32;
                    if w[0].e == Ease::Smooth {
                        // pente aux deux bouts prise sur les clés voisines (Catmull-Rom à pas inégaux)
                        let s = |a: &Key, b: &Key| (b.v - a.v) / (b.t - a.t).max(1e-6) as f32 * h as f32;
                        let (m0, m1) = (if i > 0 { s(&ks[i - 1], &w[1]) } else { 0.0 }, if i + 2 < ks.len() { s(&w[0], &ks[i + 2]) } else { 0.0 });
                        let (x2, x3) = (x * x, x * x * x);
                        let v = (2.0 * x3 - 3.0 * x2 + 1.0) * w[0].v + (x3 - 2.0 * x2 + x) * m0 + (3.0 * x2 - 2.0 * x3) * w[1].v + (x3 - x2) * m1;
                        return param(id).map_or(v, |p| v.clamp(p.min, p.max));
                    }
                    return w[0].v + (w[1].v - w[0].v) * w[0].e.f(x);
                }
            }
            return ks[ks.len() - 1].v;
        }
        if let Some((f, k)) = self.fxp(id) { return match k { "amt" => f.amt, "spd" => f.spd, _ => f.size }; }
        self.p.get(id).copied().unwrap_or_else(|| param(id).map_or(0.0, |p| p.def))
    }
    fn fxp<'a>(&self, id: &'a str) -> Option<(&Fx, &'a str)> { let (f, k) = id.strip_prefix("fx:")?.rsplit_once(':')?; self.fx.iter().find(|x| x.id == f).map(|x| (x, k)) }
    /// Valeurs d'un effet au temps local `t` : force, vitesse, taille.
    pub fn fxv(&self, f: &Fx, t: f64) -> [f32; 3] {
        if !self.k.keys().any(|k| k.starts_with("fx:")) { return [f.amt, f.spd, f.size]; }
        [("amt", f.amt), ("spd", f.spd), ("size", f.size)].map(|(k, d)| { let id = format!("fx:{}:{k}", f.id); if self.k.contains_key(&id) { self.v(&id, t) } else { d } })
    }
    /// Retire un effet et ses images clés.
    pub fn fx_drop(&mut self, id: &str) { self.fx.retain(|f| f.id != id); let p = format!("fx:{id}:"); self.k.retain(|k, _| !k.starts_with(&p)); }
    /// Nom lisible d'un réglage animé.
    pub fn key_label(&self, id: &str) -> String {
        let l = param(id).map_or(id, |p| p.label);
        match id.strip_prefix("fx:").and_then(|r| r.rsplit_once(':')) { Some((f, _)) => format!("{} · {l}", crate::effects::fx_label(f)), None => l.into() }
    }
    pub fn st(&self, id: &str) -> &str {
        self.s.get(id).map(|s| s.as_str()).unwrap_or_else(|| STRS.iter().find(|s| s.0 == id).map_or("", |s| s.1))
    }
    /// Fixe un paramètre ; s'il est animé, pose ou modifie l'image-clé au temps local `t`.
    pub fn set(&mut self, id: &str, v: f32, t: f64) {
        if self.k.get(id).is_some_and(|k| !k.is_empty()) { self.set_key(id, t, v, None); }
        else if let Some(r) = id.strip_prefix("fx:") { if let Some((f, k)) = r.rsplit_once(':') && let Some(x) = self.fx.iter_mut().find(|x| x.id == f) { match k { "amt" => x.amt = v, "spd" => x.spd = v, _ => x.size = v } } }
        else if param(id).is_some_and(|p| (p.def - v).abs() < 1e-6) { self.p.remove(id); }
        else { self.p.insert(id.into(), v); }
    }
    pub fn set_key(&mut self, id: &str, t: f64, v: f32, e: Option<Ease>) {
        let ks = self.k.entry(id.into()).or_default();
        if let Some(k) = ks.iter_mut().find(|k| (k.t - t).abs() < 0.02) {
            k.v = v;
            if let Some(e) = e { k.e = e; }
        } else {
            ks.push(Key { t, v, e: e.unwrap_or(Ease::InOut) });
            ks.sort_by(|a, b| a.t.total_cmp(&b.t));
        }
    }
    pub fn set_str(&mut self, id: &str, v: &str) {
        if STRS.iter().any(|s| s.0 == id && s.1 == v) { self.s.remove(id); } else { self.s.insert(id.into(), v.into()); }
    }
    pub fn avg_speed(&self) -> f64 {
        if self.curve.len() < 2 { return self.speed.max(0.01); }
        let mut inv = 0.0;
        for w in self.curve.windows(2) { inv += (w[1][0] - w[0][0]) as f64 / (((w[0][1] + w[1][1]) * 0.5) as f64).max(0.05); }
        1.0 / inv.max(1e-6)
    }
    /// Durée consommée dans la source.
    pub fn src_len(&self) -> f64 { if self.freeze { 0.0 } else { self.dur * self.avg_speed() } }
    /// Temps source pour un temps local. Peut dépasser les bornes (utile aux transitions).
    pub fn src_t(&self, t: f64) -> f64 {
        if self.freeze { return self.inp; }
        let len = self.src_len();
        let u = if self.curve.len() < 2 || t <= 0.0 || t >= self.dur { t * self.avg_speed() } else {
            let mut left = t;
            let mut r = len;
            for w in self.curve.windows(2) {
                let seg = (w[1][0] - w[0][0]) as f64 * len;
                let sp = (((w[0][1] + w[1][1]) * 0.5) as f64).max(0.05);
                let d = seg / sp;
                if left <= d { r = w[0][0] as f64 * len + left * sp; break; }
                left -= d;
            }
            r
        };
        if self.reverse { self.inp + len - u } else { self.inp + u }
    }
    pub fn has_media(&self) -> bool { matches!(self.kind, Kind::Video | Kind::Image | Kind::Audio) }
    pub fn visual(&self) -> bool { matches!(self.kind, Kind::Video | Kind::Image | Kind::Text | Kind::Compound) }
    pub fn color_active(&self) -> bool {
        !self.curves.is_empty() || !self.st("lut").is_empty() || !self.st("filter").is_empty()
            || PARAMS.iter().any(|q| matches!(q.group, "color" | "light" | "detail" | "wheel" | "hsl") && (self.p.contains_key(q.id) || self.k.contains_key(q.id)))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: u32,
    pub kind: TrackKind,
    #[serde(default)] pub clips: Vec<Clip>,
    #[serde(default)] pub mute: bool,
    #[serde(default)] pub lock: bool,
    #[serde(default)] pub hide: bool,
}
impl Track {
    pub fn free(&self, a: f64, b: f64, except: u32) -> bool {
        self.clips.iter().all(|c| c.id == except || c.end() <= a + 1e-4 || c.start >= b - 1e-4)
    }
    pub fn sort(&mut self) { self.clips.sort_by(|a, b| a.start.total_cmp(&b.start)); }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Media {
    pub id: u32,
    pub path: String,
    pub name: String,
    pub kind: Kind,
    pub dur: f64,
    pub w: u32,
    pub h: u32,
    pub fps: f64,
    pub audio: bool,
    #[serde(default)] pub proxy: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker { pub t: f64, #[serde(default)] pub name: String, #[serde(default)] pub color: u8 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub fps: f64,
    /// "#rrggbb" ou "blur"
    pub bg: String,
    pub next: u32,
    pub media: Vec<Media>,
    /// De l'arrière vers l'avant pour l'image ; les pistes audio sont à la fin.
    pub tracks: Vec<Track>,
    #[serde(default)] pub markers: Vec<Marker>,
    #[serde(default = "yes")] pub magnet: bool,
    #[serde(default = "yes")] pub link: bool,
    #[serde(default)] pub range: Option<(f64, f64)>,
}
fn yes() -> bool { true }

impl Default for Project {
    fn default() -> Self {
        Project { name: "Sans titre".into(), w: 1920, h: 1080, fps: 30.0, bg: "#000000".into(), next: 2, media: vec![],
            tracks: vec![Track { id: 1, kind: TrackKind::Main, clips: vec![], mute: false, lock: false, hide: false }],
            markers: vec![], magnet: true, link: true, range: None }
    }
}
impl Project {
    pub fn nid(&mut self) -> u32 { self.next += 1; self.next - 1 }
    pub fn dur(&self) -> f64 { tracks_dur(&self.tracks) }
    pub fn clip(&self, id: u32) -> Option<&Clip> { self.tracks.iter().flat_map(|t| &t.clips).find(|c| c.id == id) }
    pub fn clip_mut(&mut self, id: u32) -> Option<&mut Clip> { self.tracks.iter_mut().flat_map(|t| &mut t.clips).find(|c| c.id == id) }
    pub fn loc(&self, id: u32) -> Option<(usize, usize)> {
        self.tracks.iter().enumerate().find_map(|(i, t)| t.clips.iter().position(|c| c.id == id).map(|j| (i, j)))
    }
    pub fn media(&self, id: u32) -> Option<&Media> { self.media.iter().find(|m| m.id == id) }
    pub fn snap(&self, t: f64) -> f64 { (t * self.fps).round() / self.fps }
    pub fn clip_label(&self, c: &Clip) -> String {
        if !c.name.is_empty() { return c.name.clone(); }
        match c.kind {
            Kind::Text => c.st("text").replace('\n', " "),
            Kind::Fx => crate::effects::fx_label(c.st("fx")).to_string(),
            Kind::Filter => crate::effects::filter_label(c.st("filter")).to_string(),
            Kind::Adjust => "Ajustement".into(),
            Kind::Compound => "Clip composé".into(),
            _ => self.media(c.media).map_or("média absent".into(), |m| m.name.clone()),
        }
    }
}
pub fn tracks_dur(ts: &[Track]) -> f64 { ts.iter().flat_map(|t| &t.clips).map(|c| c.end()).fold(0.0, f64::max) }

pub fn hex(s: &str) -> [f32; 3] {
    let n = u32::from_str_radix(s.trim_start_matches('#').get(..6).unwrap_or("ffffff"), 16).unwrap_or(0xffffff);
    [(n >> 16 & 255) as f32 / 255.0, (n >> 8 & 255) as f32 / 255.0, (n & 255) as f32 / 255.0]
}
pub fn tc(t: f64, fps: f64) -> String {
    let f = (t.max(0.0) * fps).round() as u64;
    let r = fps.round().max(1.0) as u64;
    let s = f / r;
    format!("{:02}:{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60, f % r)
}
