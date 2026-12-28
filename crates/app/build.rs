use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let fonts_dir = manifest_dir.join("..").join("..").join("assets").join("fonts");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let specs = [
        ("OSWALD_BOLD", "Oswald-Bold.ttf"),
        ("JB_REG", "JetBrainsMono-Regular.ttf"),
        ("JB_BOLD", "JetBrainsMono-Bold.ttf"),
    ];

    let mut code = String::new();
    for (const_name, filename) in specs {
        let path = fonts_dir.join(filename);
        println!("cargo:rerun-if-changed={}", path.display());
        if path.exists() {
            let abs = path.canonicalize().unwrap_or(path);
            let lit = format!("{:?}", abs.to_string_lossy());
            code.push_str(&format!(
                "pub const {const_name}: Option<&'static [u8]> = Some(include_bytes!({lit}) as &'static [u8]);\n"
            ));
        } else {
            code.push_str(&format!(
                "pub const {const_name}: Option<&'static [u8]> = None;\n"
            ));
        }
    }

    fs::write(out_dir.join("embedded_fonts.rs"), code).expect("write embedded_fonts.rs");
}