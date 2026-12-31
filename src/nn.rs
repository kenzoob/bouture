//! Petit moteur de réseaux de neurones : lit un fichier ONNX et l'exécute sur le processeur.
//! Il ne connaît que les opérations des deux modèles fournis (personne, visage).
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct T { pub d: Vec<usize>, pub v: Vec<f32> }
#[derive(Default)]
struct Node { op: String, i: Vec<String>, o: Vec<String>, ints: HashMap<String, Vec<usize>>, last: Vec<String> }
pub struct Net { nodes: Vec<Node>, init: HashMap<String, T>, input: String, outs: Vec<String> }

// ---- lecture du format protobuf ----
enum V<'a> { N(u64), B(&'a [u8]) }
struct Pb<'a>(&'a [u8]);
fn varint(b: &mut &[u8]) -> Option<u64> { let (mut r, mut s) = (0u64, 0); loop { let (c, rest) = b.split_first()?; *b = rest; r |= ((c & 127) as u64) << s; if *c < 128 { return Some(r); } s += 7; if s > 63 { return None; } } }
impl<'a> Iterator for Pb<'a> {
    type Item = (u64, V<'a>);
    fn next(&mut self) -> Option<Self::Item> {
        if self.0.is_empty() { return None; }
        let k = varint(&mut self.0)?;
        let n = match k & 7 { 0 => return Some((k >> 3, V::N(varint(&mut self.0)?))), 1 => 8, 5 => 4, _ => varint(&mut self.0)? as usize };
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some((k >> 3, V::B(a)))
    }
}
fn txt(b: &[u8]) -> String { String::from_utf8_lossy(b).into_owned() }
fn ints(v: V, out: &mut Vec<usize>) { match v { V::N(n) => out.push(n as usize), V::B(mut b) => while !b.is_empty() { match varint(&mut b) { Some(n) => out.push(n as usize), None => break } } } }

impl Net {
    pub fn load(b: &[u8]) -> Option<Net> {
        let g = Pb(b).find_map(|(k, v)| match (k, v) { (7, V::B(g)) => Some(g), _ => None })?;
        let (mut nodes, mut init, mut input, mut outs) = (vec![], HashMap::new(), String::new(), vec![]);
        for (k, v) in Pb(g) {
            let V::B(b) = v else { continue };
            match k {
                1 => {
                    let mut n = Node::default();
                    for (k, v) in Pb(b) { if let V::B(b) = v { match k {
                        1 => n.i.push(txt(b)), 2 => n.o.push(txt(b)), 4 => n.op = txt(b),
                        5 => { let (mut name, mut l) = (String::new(), vec![]); for (k, v) in Pb(b) { match (k, v) { (1, V::B(b)) => name = txt(b), (3 | 8, v) => ints(v, &mut l), _ => {} } } n.ints.insert(name, l); }
                        _ => {}
                    } } }
                    nodes.push(n);
                }
                5 => {
                    let (mut t, mut name, mut raw, mut ty) = (T::default(), String::new(), &[][..], 1);
                    for (k, v) in Pb(b) { match (k, v) { (1, v) => ints(v, &mut t.d), (2, V::N(n)) => ty = n, (4, V::B(b)) | (9, V::B(b)) => raw = b, (8, V::B(b)) => name = txt(b), _ => {} } }
                    if ty == 1 { t.v = raw.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect(); }
                    init.insert(name, t);
                }
                11 | 12 => { let n = Pb(b).find_map(|(k, v)| match (k, v) { (1, V::B(b)) => Some(txt(b)), _ => None })?; if k == 11 { if input.is_empty() { input = n; } } else { outs.push(n); } }
                _ => {}
            }
        }
        // libère chaque résultat dès son dernier usage
        let mut seen: std::collections::HashSet<String> = outs.iter().cloned().collect();
        for n in nodes.iter_mut().rev() { for i in &n.i { if !init.contains_key(i) && seen.insert(i.clone()) { n.last.push(i.clone()); } } }
        Some(Net { nodes, init, input, outs })
    }
    /// Exécute le réseau ; rend les sorties dans l'ordre du fichier.
    pub fn run(&self, x: T) -> Option<Vec<T>> {
        let mut m: HashMap<&str, T> = HashMap::from([(self.input.as_str(), x)]);
        for n in &self.nodes {
            let g = |i: usize| n.i.get(i).and_then(|k| m.get(k.as_str()).or_else(|| self.init.get(k)));
            let at = |k: &str, d: usize| n.ints.get(k).cloned().filter(|v| !v.is_empty()).unwrap_or(vec![d]);
            let map = |f: fn(f32) -> f32| Some(T { d: g(0)?.d.clone(), v: g(0)?.v.iter().map(|x| f(*x)).collect() });
            let r = match n.op.as_str() {
                "Conv" => conv(g(0)?, g(1)?, g(2).map(|t| &t.v[..]), at("strides", 1)[0], at("pads", 0)[0], *at("pads", 0).last()?, at("group", 1)[0]),
                "ConvTranspose" => up_conv(g(0)?, g(1)?, g(2).map(|t| &t.v[..])),
                "Relu" => map(|x| x.max(0.0))?,
                "HardSwish" => map(|x| x * ((x + 3.0) / 6.0).clamp(0.0, 1.0))?,
                "Sigmoid" => map(|x| 1.0 / (1.0 + (-x).exp()))?,
                "Add" => zip(g(0)?, g(1)?, |a, b| a + b),
                "Mul" => zip(g(0)?, g(1)?, |a, b| a * b),
                "ReduceMean" => { let t = g(0)?; let p = t.d[2] * t.d[3]; T { d: vec![1, t.d[1], 1, 1], v: t.v.chunks_exact(p).map(|c| c.iter().sum::<f32>() / p as f32).collect() } }
                "MaxPool" => pool(g(0)?),
                "Resize" => double(g(0)?, !self.nodes.iter().any(|n| n.op == "MaxPool")),
                // (1, C, H, W) → (1, H·W, C)
                "Transpose" => { let t = g(0)?; let (c, p) = (t.d[1], t.d[2] * t.d[3]); let mut v = vec![0.0; c * p]; for i in 0..c { for j in 0..p { v[j * c + i] = t.v[i * p + j]; } } T { d: vec![1, p, c], v } }
                "Reshape" => g(0)?.clone(),
                // calculs de taille : inutiles, l'agrandissement est toujours de deux
                "Shape" | "Slice" | "Concat" => T::default(),
                _ => return None,
            };
            m.insert(n.o.first()?, r);
            for l in &n.last { m.remove(l.as_str()); }
        }
        self.outs.iter().map(|o| m.remove(o.as_str())).collect()
    }
}
fn zip(a: &T, b: &T, f: fn(f32, f32) -> f32) -> T {
    let (a, b) = if a.v.len() < b.v.len() { (b, a) } else { (a, b) };
    if a.v.len() == b.v.len() { return T { d: a.d.clone(), v: a.v.iter().zip(&b.v).map(|(x, y)| f(*x, *y)).collect() }; }
    let p = a.v.len() / b.v.len();
    T { d: a.d.clone(), v: a.v.chunks_exact(p).zip(&b.v).flat_map(|(c, y)| c.iter().map(|x| f(*x, *y))).collect() }
}
fn conv(x: &T, k: &T, bias: Option<&[f32]>, st: usize, p0: usize, p1: usize, grp: usize) -> T {
    let (h, w) = (x.d[2], x.d[3]);
    let (oc, ic, kh, kw) = (k.d[0], k.d[1], k.d[2], k.d[3]);
    let (oh, ow) = ((h + p0 + p1 - kh) / st + 1, (w + p0 + p1 - kw) / st + 1);
    let mut v = vec![0.0f32; oc * oh * ow];
    for (o, out) in v.chunks_exact_mut(oh * ow).enumerate() {
        if let Some(b) = bias { out.fill(b[o]); }
        let base = o / (oc / grp) * ic;
        for (y, row) in out.chunks_exact_mut(ow).enumerate() {
            for i in 0..ic {
                let src = &x.v[(base + i) * h * w..][..h * w];
                for ky in 0..kh {
                    let sy = (y * st + ky) as isize - p0 as isize;
                    if sy < 0 || sy >= h as isize { continue; }
                    let line = &src[sy as usize * w..][..w];
                    for kx in 0..kw {
                        let c = k.v[((o * ic + i) * kh + ky) * kw + kx];
                        // colonnes de sortie dont la source existe
                        let a = p0.saturating_sub(kx).div_ceil(st);
                        let e = ((w + p0).saturating_sub(kx)).div_ceil(st).min(ow);
                        if a >= e { continue; }
                        let s0 = a * st + kx - p0;
                        if st == 1 { for (d, s) in row[a..e].iter_mut().zip(&line[s0..]) { *d += c * s; } }
                        else { for (d, s) in row[a..e].iter_mut().zip(line[s0..].iter().step_by(st)) { *d += c * s; } }
                    }
                }
            }
        }
    }
    T { d: vec![1, oc, oh, ow], v }
}
/// Convolution transposée 2×2, pas de 2.
fn up_conv(x: &T, k: &T, bias: Option<&[f32]>) -> T {
    let (ic, h, w, oc) = (x.d[1], x.d[2], x.d[3], k.d[1]);
    let mut v = vec![0.0; oc * h * w * 4];
    for o in 0..oc {
        let out = &mut v[o * h * w * 4..][..h * w * 4];
        if let Some(b) = bias { out.fill(b[o]); }
        for i in 0..ic { let c = &k.v[(i * oc + o) * 4..][..4]; for y in 0..h { for px in 0..w { let s = x.v[(i * h + y) * w + px]; let q = y * 4 * w + px * 2; out[q] += s * c[0]; out[q + 1] += s * c[1]; out[q + 2 * w] += s * c[2]; out[q + 2 * w + 1] += s * c[3]; } } }
    }
    T { d: vec![1, oc, h * 2, w * 2], v }
}
fn pool(x: &T) -> T {
    let (c, h, w) = (x.d[1], x.d[2], x.d[3]);
    let (oh, ow) = (h / 2, w / 2);
    let mut v = Vec::with_capacity(c * oh * ow);
    for i in 0..c { let s = &x.v[i * h * w..][..h * w]; for y in 0..oh { for px in 0..ow { let q = y * 2 * w + px * 2; v.push(s[q].max(s[q + 1]).max(s[q + w]).max(s[q + w + 1])); } } }
    T { d: vec![1, c, oh, ow], v }
}
fn double(x: &T, smooth: bool) -> T {
    let (c, h, w) = (x.d[1], x.d[2], x.d[3]);
    let mut v = Vec::with_capacity(c * h * w * 4);
    let at = |i: usize, n: usize| { let p = (i as f32 + 0.5) / 2.0 - 0.5; let a = p.max(0.0) as usize; (a, (a + 1).min(n - 1), (p - a as f32).max(0.0)) };
    for i in 0..c { let s = &x.v[i * h * w..][..h * w]; for y in 0..h * 2 { let (y0, y1, fy) = at(y, h); for px in 0..w * 2 {
        if !smooth { v.push(s[y / 2 * w + px / 2]); continue; }
        let (x0, x1, fx) = at(px, w);
        let l = |r: usize| s[r * w + x0] * (1.0 - fx) + s[r * w + x1] * fx;
        v.push(l(y0) * (1.0 - fy) + l(y1) * fy);
    } } }
    T { d: vec![1, c, h * 2, w * 2], v }
}
