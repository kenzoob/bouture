//! Titres : mise en page (cosmic-text), contour, ombre, lueur, fond, courbure, mots surlignés.
use crate::media::Frame;
use crate::model::*;
use cosmic_text::*;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub struct Engine {
    pub fs: FontSystem,
    sw: SwashCache,
    cache: HashMap<u64, (Arc<Frame>, u64)>,
    tick: u64,
}

/// « t0-t1 mot|t0-t1 mot » -> mots minutés (secondes locales au clip).
pub fn words(s: &str) -> Vec<(f64, f64, String)> {
    s.split('|').filter_map(|w| {
        let (t, m) = w.split_once(' ')?;
        let (a, b) = t.split_once('-')?;
        Some((a.parse().ok()?, b.parse().ok()?, m.to_string()))
    }).collect()
}
/// Retire les balises « [#rrggbb]mot[/] » ; rend (texte, couleur) par morceau.
pub fn spans(s: &str) -> Vec<(String, Option<[f32; 3]>)> {
    let mut out: Vec<(String, Option<[f32; 3]>)> = vec![];
    let mut col = None;
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        let r = &rest[i..];
        let tag = if r.starts_with("[/]") { Some((None, 3)) } else if r.starts_with("[#") && r.as_bytes().get(8) == Some(&b']') && r.as_bytes()[2..8].iter().all(|b| b.is_ascii_hexdigit()) { Some((Some(hex(&r[1..8])), 9)) } else { None };
        match tag {
            Some((c, n)) => { if i > 0 { out.push((rest[..i].into(), col)); } col = c; rest = &r[n..]; }
            None => { out.push((rest[..i + 1].into(), col)); rest = &r[1..]; }
        }
    }
    if !rest.is_empty() { out.push((rest.into(), col)); }
    out
}
pub fn plain(s: &str) -> String { spans(s).into_iter().map(|s| s.0).collect() }

fn u8c(c: [f32; 3]) -> Color { Color::rgb((c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8) }

/// Distance (pixels) au texte le plus proche, exacte et linéaire (Felzenszwalb).
fn edt(m: &[u8], w: usize, h: usize) -> Vec<f32> {
    const INF: f32 = 1e12;
    let mut g: Vec<f32> = m.iter().map(|v| if *v > 127 { 0.0 } else { INF }).collect();
    let n = w.max(h);
    let (mut f, mut d, mut v, mut z) = (vec![0.0f32; n], vec![0.0f32; n], vec![0usize; n], vec![0.0f32; n + 1]);
    let mut pass = |g: &mut [f32], start: usize, step: usize, n: usize| {
        for i in 0..n { f[i] = g[start + i * step]; }
        let mut k = 0usize;
        v[0] = 0; z[0] = -INF; z[1] = INF;
        for q in 1..n {
            let ip = |a: usize, b: usize| ((f[a] + (a * a) as f32) - (f[b] + (b * b) as f32)) / (2.0 * (a as f32 - b as f32));
            let mut s = ip(q, v[k]);
            while k > 0 && s <= z[k] { k -= 1; s = ip(q, v[k]); }
            k += 1;
            v[k] = q; z[k] = s; z[k + 1] = INF;
        }
        k = 0;
        for q in 0..n {
            while z[k + 1] < q as f32 { k += 1; }
            let e = q as f32 - v[k] as f32;
            d[q] = e * e + f[v[k]];
        }
        for i in 0..n { g[start + i * step] = d[i]; }
    };
    for x in 0..w { pass(&mut g, x, w, h); }
    for y in 0..h { pass(&mut g, y * w, 1, w); }
    g.iter().map(|v| v.min(1e9).sqrt()).collect()
}
fn blur(a: &mut Vec<f32>, w: usize, h: usize, r: usize) {
    if r == 0 { return; }
    let mut b = vec![0.0; a.len()];
    let k = 1.0 / (2 * r + 1) as f32;
    for _ in 0..2 {
        for y in 0..h {
            let row = &a[y * w..(y + 1) * w];
            let mut s: f32 = row[..r.min(w)].iter().sum();
            for x in 0..w { if x + r < w { s += row[x + r]; } b[y * w + x] = s * k; if x >= r { s -= row[x - r]; } }
        }
        for x in 0..w {
            let mut s: f32 = (0..r.min(h)).map(|y| b[y * w + x]).sum();
            for y in 0..h { if y + r < h { s += b[(y + r) * w + x]; } a[y * w + x] = s * k; if y >= r { s -= b[(y - r) * w + x]; } }
        }
    }
}

impl Engine {
    pub fn new() -> Self { Engine { fs: FontSystem::new(), sw: SwashCache::new(), cache: Default::default(), tick: 0 } }
    pub fn families(&self) -> Vec<String> {
        let mut v: Vec<String> = self.fs.db().faces().filter_map(|f| f.families.first().map(|f| f.0.clone())).filter(|f| !f.starts_with('@')).collect();
        v.sort_by_key(|s| s.to_lowercase());
        v.dedup();
        v
    }
    /// La police demandée, ou sa plus proche voisine installée (un projet Windows s'ouvre sur Mac ou Linux sans perdre son allure).
    fn font(&self, want: &str) -> String {
        let has = |n: &str| self.fs.db().faces().any(|f| f.families.iter().any(|x| x.0.eq_ignore_ascii_case(n)));
        if has(want) { return want.into(); }
        let near: &[&str] = match want {
            "Bahnschrift" => &["DIN Alternate", "DIN Condensed", "Barlow", "Roboto Condensed"],
            "Georgia" => &["Times New Roman", "DejaVu Serif", "Liberation Serif", "Noto Serif"],
            "Segoe Script" => &["Bradley Hand", "Snell Roundhand", "URW Chancery L", "Z003"],
            "Consolas" => &["Menlo", "DejaVu Sans Mono", "Liberation Mono", "Noto Sans Mono"],
            "Impact" => &["Anton", "Oswald", "Arial Black"],
            _ => &[],
        };
        near.iter().chain(&["Segoe UI", "Helvetica Neue", "Inter", "Noto Sans", "DejaVu Sans", "Liberation Sans"]).find(|n| has(n)).map_or(want, |n| n).to_string()
    }
    pub fn add_font(&mut self, path: &str) -> bool { self.fs.db_mut().load_font_file(path).is_ok() }

    /// Bloc de texte prêt à poser, `z` = suréchantillonnage. `vis` = part des lettres visibles.
    pub fn raster(&mut self, c: &Clip, t: f64, cw: i32, ch: i32, z: f32, vis: f32) -> Option<Arc<Frame>> {
        let raw = c.st("text");
        if raw.is_empty() { return None; }
        let v = |id: &str| c.v(id, t);
        let wd = words(c.st("words"));
        let active = if c.st("hl_color").is_empty() { -1 } else { wd.iter().rposition(|w| t >= w.0 - 0.02).filter(|i| t < wd[*i].1 + 0.35).map_or(-1, |i| i as i32) };
        let chars = plain(raw).chars().filter(|c| !c.is_whitespace()).count();
        let shown = ((vis.clamp(0.0, 1.0) * chars as f32) + 0.001).ceil() as usize;
        let mut hs = std::hash::DefaultHasher::new();
        (raw, active, shown, cw, ch, z.to_bits()).hash(&mut hs);
        for id in ["font", "color", "stroke_color", "shadow_color", "glow_color", "bg_color", "align", "hl_color"] { c.st(id).hash(&mut hs); }
        for id in ["size", "ls", "lh", "wrap", "bend", "bold", "italic", "under", "caps", "stroke", "tshadow", "tsh_dist", "tsh_blur", "glow", "bg", "bg_round", "bg_pad"] { v(id).to_bits().hash(&mut hs); }
        let key = hs.finish();
        self.tick += 1;
        if let Some(r) = self.cache.get_mut(&key) { r.1 = self.tick; return Some(r.0.clone()); }

        let px = (v("size") / 100.0 * cw.min(ch) as f32 * z).max(2.0);
        if let Some(k) = crate::drapeaux::code(raw) && shown > 0 {
            let (w, h, p) = crate::drapeaux::draw(k, (px * 0.86) as usize)?;
            let f = Arc::new(Frame { w: w as u32, h: h as u32, px: p, key });
            self.cache.insert(key, (f.clone(), self.tick));
            return Some(f);
        }
        let font = self.font(c.st("font"));
        let mut at = Attrs::new().family(Family::Name(&font));
        if v("bold") > 0.5 { at = at.weight(Weight::BOLD); }
        if v("italic") > 0.5 { at = at.style(Style::Italic); }
        if v("ls") != 0.0 { at = at.letter_spacing(v("ls")); }
        let base = hex(c.st("color"));
        // morceaux colorés + mot actif
        let caps = v("caps") > 0.5;
        let mut sp: Vec<(String, [f32; 3])> = vec![];
        let hl = hex(c.st("hl_color"));
        let mut wi = -1i32;
        let mut inw = false;
        for (s, col) in spans(raw) {
            let s = if caps { s.to_uppercase() } else { s };
            for g in s.chars() {
                if g.is_whitespace() { inw = false; } else if !inw { inw = true; wi += 1; }
                let k = if inw && active >= 0 && wi == active { hl } else { col.unwrap_or(base) };
                match sp.last_mut() { Some(l) if l.1 == k => l.0.push(g), _ => sp.push((g.to_string(), k)) }
            }
        }
        let align = match c.st("align") { "left" => Align::Left, "right" => Align::Right, "justify" => Align::Justified, _ => Align::Center };
        let mut b = Buffer::new(&mut self.fs, Metrics::new(px, px * v("lh").max(0.3)));
        b.set_size(Some((v("wrap") * cw as f32 * z).max(px)), None);
        b.set_wrap(Wrap::WordOrGlyph);
        b.set_rich_text(sp.iter().map(|(s, k)| (s.as_str(), at.clone().color(u8c(*k)))), &at, Shaping::Advanced, Some(align));
        b.shape_until_scroll(&mut self.fs, false);

        // boîte utile
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for r in b.layout_runs() {
            y0 = y0.min(r.line_top); y1 = y1.max(r.line_top + r.line_height);
            for g in r.glyphs { x0 = x0.min(g.x); x1 = x1.max(g.x + g.w); }
        }
        if x0 > x1 { return None; }
        let stroke = v("stroke") * px * 0.22;
        let glow = v("glow") * px * 0.6;
        let sh = v("tshadow");
        let (sd, sb) = (v("tsh_dist") * px * 0.35, v("tsh_blur") * px * 0.25);
        let bg = v("bg");
        let bp = if bg > 0.0 { v("bg_pad") * px } else { 0.0 };
        let pad = (stroke.max(glow).max(if sh > 0.0 { sd + sb * 2.0 } else { 0.0 }).max(bp) + px * 0.25).ceil();
        let (w, h) = (((x1 - x0) + pad * 2.0).ceil() as usize, ((y1 - y0) + pad * 2.0).ceil() as usize);
        if w * h > 40_000_000 { return None; }
        let (ox, oy) = (pad - x0, pad - y0);
        let mut fill = vec![0.0f32; w * h * 4];
        let mut mask = vec![0u8; w * h];
        let mut put = |x: i32, y: i32, c: [f32; 3], a: f32| {
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 || a <= 0.0 { return; }
            let i = y as usize * w + x as usize;
            for k in 0..3 { fill[i * 4 + k] = c[k] * a + fill[i * 4 + k] * (1.0 - a); }
            fill[i * 4 + 3] = a + fill[i * 4 + 3] * (1.0 - a);
            mask[i] = mask[i].max((a * 255.0) as u8);
        };
        let mut n = 0usize;
        for r in b.layout_runs() {
            for g in r.glyphs {
                let ws = r.text.get(g.start..g.end).is_some_and(|s| s.trim().is_empty());
                if !ws { n += 1; }
                if n > shown { break; }
                let ph = g.physical((ox, oy + r.line_y), 1.0);
                let col = g.color_opt.map_or(base, |c| [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0]);
                if v("under") > 0.5 {
                    let yy = (oy + r.line_y + px * 0.12) as i32;
                    for y in yy..yy + (px * 0.06).max(1.0) as i32 { for x in (g.x + ox) as i32..(g.x + g.w + ox).ceil() as i32 { put(x, y, col, 1.0); } }
                }
                let Some(im) = self.sw.get_image(&mut self.fs, ph.cache_key) else { continue };
                let (iw, ih) = (im.placement.width as usize, im.placement.height as usize);
                for y in 0..ih { for x in 0..iw {
                    let (qx, qy) = (ph.x + im.placement.left + x as i32, ph.y - im.placement.top + y as i32);
                    match im.content {
                        SwashContent::Mask => put(qx, qy, col, im.data[y * iw + x] as f32 / 255.0),
                        _ => { let p = &im.data[(y * iw + x) * 4..]; put(qx, qy, [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0], p[3] as f32 / 255.0) }
                    }
                } }
            }
        }
        // assemblage de l'arrière vers l'avant
        let mut out = vec![0.0f32; w * h * 4];
        let over = |out: &mut [f32], i: usize, c: [f32; 3], a: f32| { for k in 0..3 { out[i * 4 + k] = c[k] * a + out[i * 4 + k] * (1.0 - a); } out[i * 4 + 3] = a + out[i * 4 + 3] * (1.0 - a); };
        if bg > 0.0 && shown > 0 {
            let c3 = hex(c.st("bg_color"));
            let (bx, by, hx, hy) = (w as f32 / 2.0, h as f32 / 2.0, (x1 - x0) / 2.0 + bp, (y1 - y0) / 2.0 + bp * 0.6);
            let r = v("bg_round") * hx.min(hy);
            for y in 0..h { for x in 0..w {
                let (qx, qy) = ((x as f32 + 0.5 - bx).abs() - hx + r, (y as f32 + 0.5 - by).abs() - hy + r);
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                let a = (0.5 - d).clamp(0.0, 1.0) * bg;
                if a > 0.0 { over(&mut out, y * w + x, c3, a); }
            } }
        }
        let dist = if stroke > 0.3 || glow > 0.3 { edt(&mask, w, h) } else { vec![] };
        let solid = |i: usize| if stroke > 0.3 { (stroke - dist[i] + 0.5).clamp(0.0, 1.0).max(mask[i] as f32 / 255.0) } else { mask[i] as f32 / 255.0 };
        if sh > 0.0 {
            let c3 = hex(c.st("shadow_color"));
            let mut a: Vec<f32> = (0..w * h).map(solid).collect();
            blur(&mut a, w, h, sb.round() as usize);
            let o = (sd * 0.7071).round() as usize;
            for y in o..h { for x in o..w { let s = a[(y - o) * w + x - o] * sh; if s > 0.002 { over(&mut out, y * w + x, c3, s); } } }
        }
        if glow > 0.3 {
            let c3 = hex(c.st("glow_color"));
            for i in 0..w * h { let d = (dist[i] - stroke).max(0.0) / glow; if d < 1.0 { over(&mut out, i, c3, (1.0 - d).powi(2) * 0.85); } }
        }
        if stroke > 0.3 {
            let c3 = hex(c.st("stroke_color"));
            for i in 0..w * h { let a = solid(i); if a > 0.0 { over(&mut out, i, c3, a); } }
        }
        for i in 0..w * h {
            let a = fill[i * 4 + 3];
            if a > 0.0 { for k in 0..4 { out[i * 4 + k] = fill[i * 4 + k] + out[i * 4 + k] * (1.0 - a); } }
        }
        let bend = v("bend");
        let (out, w, h) = if bend.abs() > 0.02 { arc(&out, w, h, bend) } else { (out, w, h) };
        let f = Arc::new(Frame { w: w as u32, h: h as u32, px: out.iter().map(|v| (v * 255.0 + 0.5) as u8).collect(), key });
        if self.cache.len() > 48 { let lim = self.tick.saturating_sub(24); self.cache.retain(|_, r| r.1 > lim); }
        self.cache.insert(key, (f.clone(), self.tick));
        Some(f)
    }
}

/// Enroule le bloc sur un arc de cercle.
fn arc(src: &[f32], w: usize, h: usize, bend: f32) -> (Vec<f32>, usize, usize) {
    let ang = bend.abs() * std::f32::consts::PI * 1.9;
    let r = w as f32 / ang; // rayon au milieu du bloc
    let hf = h as f32;
    let ro = r + hf / 2.0;
    let half = (ang / 2.0).min(std::f32::consts::PI);
    let ow = (2.0 * ro * if half > std::f32::consts::FRAC_PI_2 { 1.0 } else { half.sin() }).ceil() as usize + 2;
    let ri = (r - hf / 2.0).max(0.0);
    let oh = (ro - if half > std::f32::consts::FRAC_PI_2 { ro * half.cos() } else { ri * half.cos() }).ceil() as usize + 2;
    let mut out = vec![0.0; ow * oh * 4];
    for y in 0..oh { for x in 0..ow {
        let dx = x as f32 + 0.5 - ow as f32 / 2.0;
        let yy = if bend > 0.0 { y as f32 } else { (oh - 1 - y) as f32 };
        let dy = ro - yy;
        let a = dx.atan2(dy);
        let d = dx.hypot(dy);
        let u = a * r + w as f32 / 2.0 - 0.5;
        let v = if bend > 0.0 { ro - d } else { hf - (ro - d) } - 0.5;
        if u < 0.0 || v < 0.0 || u >= w as f32 - 1.0 || v >= hf - 1.0 { continue; }
        let (i, j, fu, fv) = (u as usize, v as usize, u.fract(), v.fract());
        for k in 0..4 {
            let g = |i: usize, j: usize| src[(j * w + i) * 4 + k];
            out[(y * ow + x) * 4 + k] = (g(i, j) * (1.0 - fu) + g(i + 1, j) * fu) * (1.0 - fv) + (g(i, j + 1) * (1.0 - fu) + g(i + 1, j + 1) * fu) * fv;
        }
    } }
    (out, ow, oh)
}
