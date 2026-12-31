// Embarque les transitions GLSL et les codes des icônes Lucide dans l'exécutable.
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=build.rs");
    let out = env::var("OUT_DIR").unwrap();
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut names: Vec<String> = fs::read_dir("assets/transitions")
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(".glsl"))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    let mut s = String::from("pub static TRANSITIONS: &[(&str, &str)] = &[\n");
    for n in names {
        let src = fs::read_to_string(format!("assets/transitions/{n}")).unwrap_or_default();
        // Deux transitions demandent une image externe : elles sont écartées.
        if src.contains("uniform sampler2D") {
            continue;
        }
        s += &format!("({:?}, include_str!({:?})),\n", n.trim_end_matches(".glsl"), format!("{root}/assets/transitions/{n}"));
    }
    s += "];\n";
    fs::write(Path::new(&out).join("transitions.rs"), s).unwrap();

    let j = fs::read_to_string("assets/icons.json").unwrap();
    let mut s = String::new();
    for part in j.trim().trim_matches(|c| c == '{' || c == '}').split(',') {
        let Some((k, v)) = part.split_once(':') else { continue };
        let k = k.trim().trim_matches('"').replace('-', "_").to_uppercase();
        let Ok(n) = v.trim().parse::<u32>() else { continue };
        let k = if k.starts_with(|c: char| c.is_ascii_digit()) { format!("N{k}") } else { k };
        s += &format!("pub const {k}: &str = \"\\u{{{n:x}}}\";\n");
    }
    fs::write(Path::new(&out).join("icons.rs"), s).unwrap();

    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/logo.ico").set("ProductName", "Bouture").set("FileDescription", "Bouture").set("OriginalFilename", "Bouture.exe").set("LegalCopyright", "Licence MIT");
        if let Err(e) = r.compile() { println!("cargo:warning=icône non intégrée : {e}"); }
    }
}
