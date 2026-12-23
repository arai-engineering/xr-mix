use std::{env, fs, path::Path};

fn bundle(root: &Path, path: &Path, output: &mut String) {
    for entry in fs::read_dir(path).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() {
            bundle(root, &p, output);
        } else if p.is_file() {
            let name = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            output.push_str(&format!(
                "{name:?} => Some(include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/web/dist/\", {name:?}))),\n",
            ));
        }
    }
}

fn main() {
    let dir = Path::new("web/dist");
    println!("cargo:rerun-if-changed=web/dist");
    let mut output = String::from("fn asset(name: &str) -> Option<&'static [u8]> {match name {\n");
    if dir.exists() {
        bundle(dir, dir, &mut output);
    }
    if output.contains("include_bytes!") {
        output.push_str("_ => None,}}");
    } else {
        output = "fn asset(_: &str) -> Option<&'static [u8]> { None }".into();
    }
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("assets.rs"),
        output,
    )
    .unwrap();
}
