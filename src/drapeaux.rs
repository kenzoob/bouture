//! Drapeaux dessinés par le code : nets à toute taille, présents sur tous les systèmes.
//! Repère : 150 × 100. Une forme par mot : `h`/`v` bandes, `r` rectangle, `c` disque, `m` croissant,
//! `s` étoile, `e` étoile en traits, `l` ligne épaisse, `p` polygone.

const F: &[(&str, &str)] = &[
    ("bj", "h,Y,R r,0,0,60,100,G"), ("tg", "h,G,Y,G,Y,G r,0,0,60,60,R s,30,31,23,W"), ("ng", "v,G,W,G"),
    ("gh", "h,R,Y,G s,75,52,18,K"), ("ci", "v,O,W,G"), ("sn", "v,G,Y,R s,75,52,16,G"), ("ml", "v,G,Y,R"),
    ("bf", "h,R,G s,75,53,19,Y"), ("ne", "h,O,W,G c,75,50,13,O"), ("gn", "v,R,Y,G"), ("gw", "h,Y,G r,0,0,50,100,R s,25,52,17,K"),
    ("gm", "r,0,0,150,100,W r,0,0,150,33,R r,0,39,150,22,B r,0,67,150,33,G"), ("sl", "h,G,W,S"),
    ("lr", "h,R,W,R,W,R,W,R,W,R,W,R r,0,0,45,45.5,B s,22.5,24,18,W"),
    ("cm", "v,G,R,Y s,75,52,17,Y"), ("ga", "h,G,Y,B"), ("cg", "r,0,0,150,100,Y p,G,0,0,100,0,0,100 p,R,150,0,150,100,50,100"),
    ("cd", "r,0,0,150,100,S l,0,100,150,0,30,Y l,0,100,150,0,21,R s,24,26,20,Y"), ("td", "v,N,Y,R"),
    ("cf", "h,B,W,G,Y r,63,0,24,100,R s,20,14,12,Y"), ("rw", "r,0,0,150,50,S r,0,50,150,25,Y r,0,75,150,25,G c,122,22,12,Y"),
    ("et", "h,G,Y,R c,75,50,29,B e,75,52,23,Y,2.4"), ("tz", "p,G,0,0,150,0,0,100 p,S,150,0,150,100,0,100 l,0,100,150,0,38,Y l,0,100,150,0,27,K"),
    ("mg", "h,R,G r,0,0,50,100,W"), ("mu", "h,R,B,Y,G"), ("so", "r,0,0,150,100,S s,75,54,26,W"),
    ("za", "h,R,B l,0,0,75,50,34,W l,0,100,75,50,34,W l,75,50,150,50,34,W l,0,0,75,50,20,G l,0,100,75,50,20,G l,75,50,150,50,20,G p,Y,0,12,57,50,0,88 p,K,0,22,42,50,0,78"),
    ("ma", "r,0,0,150,100,R e,75,53,26,G,3.6"), ("dz", "v,G,W m,75,50,25,81,50,20,R s,90,50,12,R,18"),
    ("tn", "r,0,0,150,100,R c,75,50,26,W m,74,50,19,79,50,15,R s,80,50,10,R,18"), ("ly", "r,0,0,150,100,K r,0,0,150,25,R r,0,75,150,25,G m,71,50,13,75,50,10.5,W s,86,50,7,W,18"),
    ("sd", "h,R,W,K p,G,0,0,50,50,0,100"), ("bw", "r,0,0,150,100,S r,0,37,150,26,W r,0,41,150,18,K"),
    ("fr", "v,B,W,R"), ("be", "v,K,Y,R"), ("de", "h,K,R,Y"), ("it", "v,G,W,R"), ("es", "r,0,0,150,100,R r,0,25,150,50,Y"),
    ("nl", "h,R,W,B"), ("lu", "h,R,W,S"), ("at", "h,R,W,R"), ("ch", "r,0,0,150,100,R r,65,20,20,60,W r,45,40,60,20,W"),
    ("ie", "v,G,W,O"), ("pl", "h,W,R"), ("ua", "h,B,Y"), ("ro", "v,B,Y,R"), ("bg", "h,W,G,R"), ("hu", "h,R,W,G"), ("ee", "h,B,K,W"),
    ("lt", "h,Y,G,R"), ("lv", "r,0,0,150,100,M r,0,40,150,20,W"), ("ru", "h,W,B,R"), ("cz", "h,W,R p,B,0,0,75,50,0,100"),
    ("se", "r,0,0,150,100,B r,45,0,20,100,Y r,0,40,150,20,Y"), ("dk", "r,0,0,150,100,R r,48,0,14,100,W r,0,43,150,14,W"),
    ("fi", "r,0,0,150,100,W r,42,0,26,100,B r,0,37,150,26,B"), ("no", "r,0,0,150,100,R r,41,0,27,100,W r,0,37,150,26,W r,48,0,13,100,B r,0,43.5,150,13,B"),
    ("is", "r,0,0,150,100,B r,41,0,24,100,W r,0,38,150,24,W r,47,0,12,100,R r,0,44,150,12,R"),
    ("gr", "h,B,W,B,W,B,W,B,W,B r,0,0,55.6,55.6,B r,22.2,0,11.1,55.6,W r,0,22.2,55.6,11.1,W"),
    ("gb", "r,0,0,150,100,N l,0,0,150,100,20,W l,0,100,150,0,20,W l,0,0,150,100,7,R l,0,100,150,0,7,R r,58,0,34,100,W r,0,33,150,34,W r,65,0,20,100,R r,0,40,150,20,R"),
    ("br", "r,0,0,150,100,G p,Y,75,9,137,50,75,91,13,50 c,75,50,24,N l,53,45,75,46.5,4,W l,75,46.5,96,58,4,W"), ("ar", "h,S,W,S c,75,50,9,Y"),
    ("co", "r,0,0,150,50,Y r,0,50,150,25,B r,0,75,150,25,R"), ("pe", "v,R,W,R"), ("cl", "h,W,R r,0,0,50,50,B s,25,27,14,W"),
    ("cu", "h,B,W,B,W,B p,R,0,0,86,50,0,100 s,28,53,16,W"), ("jm", "r,0,0,150,100,K p,G,0,0,150,0,75,50 p,G,0,100,150,100,75,50 l,0,0,150,100,17,Y l,0,100,150,0,17,Y"),
    ("ht", "h,B,R"), ("pa", "h,W,R p,R,75,0,150,0,150,50,75,50 p,B,0,50,75,50,75,100,0,100 s,37,27,13,B s,112,77,13,R"),
    ("ca", "r,0,0,150,100,W r,0,0,37.5,100,R r,112.5,0,37.5,100,R p,R,75,14,81,26,87,23,84.5,40,93,31,95,36,104,34,101,43,105,46,90,59,92,65,77,63,78,82,72,82,73,63,58,65,60,59,45,46,49,43,46,34,55,36,57,31,65.5,40,63,23,69,26"),
    ("jp", "r,0,0,150,100,W c,75,50,30,R"), ("cn", "r,0,0,150,100,R s,25,26,16,Y s,50,10,5,Y s,60,20,5,Y s,60,35,5,Y s,50,45,5,Y"),
    ("vn", "r,0,0,150,100,R s,75,54,30,Y"), ("in", "h,O,W,G c,75,50,15,N c,75,50,12.6,W e,75,50,13,N,1.2 c,75,50,2.8,N"),
    ("id", "h,R,W"), ("th", "r,0,0,150,100,R r,0,16.7,150,66.6,W r,0,33.3,150,33.4,N"), ("bd", "r,0,0,150,100,G c,68,50,30,R"),
    ("tr", "r,0,0,150,100,R m,52,50,25,58,50,20,W s,86,50,13,W,18"), ("pk", "r,0,0,150,100,G r,0,0,37.5,100,W m,93,50,30,101,43,27,W s,109,34,10,W,50"),
    ("ae", "h,G,W,K r,0,0,37.5,100,R"), ("ps", "h,K,W,G p,R,0,0,50,50,0,100"), ("kw", "h,G,W,R p,K,0,0,37.5,33.3,37.5,66.7,0,100"),
    ("il", "r,0,0,150,100,W r,0,10,150,15,B r,0,75,150,15,B l,75,31,58.5,59.5,3,B l,58.5,59.5,91.5,59.5,3,B l,91.5,59.5,75,31,3,B l,75,69,58.5,40.5,3,B l,58.5,40.5,91.5,40.5,3,B l,91.5,40.5,75,69,3,B"),
    ("us", ""), ("eu", ""),
];
/// Code pays (« bj ») d'un emoji drapeau connu.
pub fn code(s: &str) -> Option<&'static str> {
    let v: Vec<u32> = s.trim().chars().map(|c| c as u32).collect();
    if v.len() != 2 || v.iter().any(|c| !(0x1F1E6..=0x1F1FF).contains(c)) { return None; }
    let k: String = v.iter().map(|c| (b'a' + (c - 0x1F1E6) as u8) as char).collect();
    F.iter().find(|f| f.0 == k).map(|f| f.0)
}
/// « bj » → 🇧🇯, si le drapeau existe.
pub fn emoji(k: &str) -> Option<String> {
    let k = k.to_lowercase();
    F.iter().any(|f| f.0 == k).then(|| k.bytes().filter_map(|b| char::from_u32(0x1F1E6 + (b - b'a') as u32)).collect())
}
fn col(c: &str) -> [f32; 3] {
    let v: u32 = match c { "R" => 0xD7202F, "G" => 0x0B8A4A, "Y" => 0xFCD116, "W" => 0xFFFFFF, "K" => 0x111111, "B" => 0x0A4FA3, "N" => 0x10236B, "O" => 0xF2801E, "S" => 0x3FA6DE, _ => 0x8E1B32 };
    [(v >> 16) as f32 / 255.0, (v >> 8 & 255) as f32 / 255.0, (v & 255) as f32 / 255.0]
}
fn inside(p: &[(f32, f32)], x: f32, y: f32) -> bool {
    let (mut r, mut j) = (false, p.len() - 1);
    for i in 0..p.len() { if (p[i].1 > y) != (p[j].1 > y) && x < (p[j].0 - p[i].0) * (y - p[i].1) / (p[j].1 - p[i].1) + p[i].0 { r = !r; } j = i; }
    r
}
fn seg(a: (f32, f32), b: (f32, f32), x: f32, y: f32) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}
enum Sh { Bands(bool, Vec<[f32; 3]>), Rect(f32, f32, f32, f32), Disc(f32, f32, f32), Moon([f32; 6]), Poly(Vec<(f32, f32)>), Lines(Vec<((f32, f32), (f32, f32))>, f32) }
fn star(x: f32, y: f32, r: f32, a: f32) -> Vec<(f32, f32)> {
    (0..10).map(|i| { let t = (a - 90.0 + i as f32 * 36.0).to_radians(); let q = if i % 2 == 0 { r } else { r * 0.382 }; (x + q * t.cos(), y + q * t.sin()) }).collect()
}
fn parse(spec: &str) -> Vec<(Sh, [f32; 3])> {
    spec.split_whitespace().map(|w| {
        let p: Vec<&str> = w.split(',').collect();
        let n: Vec<f32> = p[1..].iter().filter_map(|x| x.parse().ok()).collect();
        let c = p[1..].iter().find(|x| x.starts_with(|c: char| c.is_ascii_uppercase())).map_or([0.0; 3], |c| col(c));
        let s = match p[0] {
            "h" | "v" => Sh::Bands(p[0] == "h", p[1..].iter().map(|c| col(c)).collect()),
            "r" => Sh::Rect(n[0], n[1], n[2], n[3]),
            "c" => Sh::Disc(n[0], n[1], n[2]),
            "m" => Sh::Moon([n[0], n[1], n[2], n[3], n[4], n[5]]),
            "s" => Sh::Poly(star(n[0], n[1], n[2], n.get(3).copied().unwrap_or(0.0))),
            "e" => { let v = star(n[0], n[1], n[2], 0.0); Sh::Lines((0..5).map(|i| (v[i * 2], v[(i * 2 + 4) % 10])).collect(), n[3]) }
            "l" => Sh::Lines(vec![((n[0], n[1]), (n[2], n[3]))], n[4]),
            _ => Sh::Poly(n.chunks_exact(2).map(|q| (q[0], q[1])).collect()),
        };
        (s, c)
    }).collect()
}
/// Image RGBA prémultipliée du drapeau, coins légèrement arrondis. `h` : hauteur en pixels.
pub fn draw(k: &str, h: usize) -> Option<(usize, usize, Vec<u8>)> {
    let spec = match k {
        "us" => { let mut s = String::from("h,R,W,R,W,R,W,R,W,R,W,R,W,R r,0,0,60,53.8,N"); for r in 0..9 { for c in 0..(6 - r % 2) { s += &format!(" s,{},{},2.3,W", 5 + (r % 2) * 5 + c * 10, 5.6 + r as f32 * 5.35); } } s }
        "eu" => { let mut s = String::from("r,0,0,150,100,N"); for i in 0..12 { let a = (i as f32 * 30.0).to_radians(); s += &format!(" s,{:.2},{:.2},5.6,Y", 75.0 + 33.3 * a.cos(), 50.0 + 33.3 * a.sin()); } s }
        _ => F.iter().find(|f| f.0 == k)?.1.to_string(),
    };
    let sh = parse(&spec);
    let h = h.clamp(8, 1200);
    let w = h * 3 / 2;
    let (u, rad) = (100.0 / h as f32, 5.0f32);
    let mut px = vec![0u8; w * h * 4];
    const N: usize = 4;
    for y in 0..h { for x in 0..w {
        let mut acc = [0.0f32; 4];
        for i in 0..N * N {
            let (fx, fy) = ((x as f32 + (i % N) as f32 / N as f32 + 0.125) * u, (y as f32 + (i / N) as f32 / N as f32 + 0.125) * u);
            let (qx, qy) = (((fx - 75.0).abs() - 75.0 + rad).max(0.0), ((fy - 50.0).abs() - 50.0 + rad).max(0.0));
            if qx.hypot(qy) > rad { continue; }
            let mut c = [0.0; 3];
            for (s, k) in &sh {
                let hit = match s {
                    Sh::Bands(hz, v) => { let t = if *hz { fy / 100.0 } else { fx / 150.0 }; c = v[((t * v.len() as f32) as usize).min(v.len() - 1)]; false }
                    Sh::Rect(a, b, w, h) => fx >= *a && fx < a + w && fy >= *b && fy < b + h,
                    Sh::Disc(a, b, r) => (fx - a).hypot(fy - b) < *r,
                    Sh::Moon(m) => (fx - m[0]).hypot(fy - m[1]) < m[2] && (fx - m[3]).hypot(fy - m[4]) >= m[5],
                    Sh::Poly(p) => inside(p, fx, fy),
                    Sh::Lines(v, w) => v.iter().any(|l| seg(l.0, l.1, fx, fy) < w / 2.0),
                };
                if hit { c = *k; }
            }
            for j in 0..3 { acc[j] += c[j]; }
            acc[3] += 1.0;
        }
        let o = (y * w + x) * 4;
        for j in 0..4 { px[o + j] = (acc[j] * 255.0 / (N * N) as f32 + 0.5) as u8; }
    } }
    Some((w, h, px))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tous() {
        let v: Vec<_> = F.iter().map(|f| draw(f.0, 60).unwrap()).collect();
        let (cols, rows) = (10, v.len().div_ceil(10));
        let mut o = vec![40u8; cols * 96 * rows * 66 * 4];
        for (i, (w, h, p)) in v.iter().enumerate() { let (x0, y0) = (i % cols * 96 + 3, i / cols * 66 + 3); for y in 0..*h { for x in 0..*w { let a = (y * w + x) * 4; let b = ((y0 + y) * cols * 96 + x0 + x) * 4; if p[a + 3] > 0 { o[b..b + 4].copy_from_slice(&p[a..a + 4]); } } } }
        std::fs::write(std::env::temp_dir().join(format!("drapeaux-{}x{}.rgba", cols * 96, rows * 66)), o).unwrap();
        for f in F { assert_eq!(code(&emoji(f.0).unwrap()), Some(f.0)); }
    }
}
