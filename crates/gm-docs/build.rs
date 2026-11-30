//! With the `manual` feature, embeds `docs/` (its `sections.toml` and every published page) so
//! `gitmaster manual` reads the same files the website is built from.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let target = out.join("docs.rs");
    if env::var_os("CARGO_FEATURE_MANUAL").is_none() {
        fs::write(&target, "").expect("write docs.rs");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    let root = root.canonicalize().expect("docs/ exists next to crates/");
    // A directory makes cargo rerun the script when any file under it changes.
    println!("cargo::rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    let mut code = String::from(
        "/// Every file of `docs/` that the manual reads: (path under `docs/`, text).\npub static FILES: &[(&str, &str)] = &[\n",
    );
    for rel in files {
        let is_markdown = Path::new(&rel)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"));
        let is_page = is_markdown && rel != "README.md";
        if !is_page && rel != "sections.toml" {
            continue;
        }
        let path = root.join(&rel);
        writeln!(
            code,
            "    ({rel:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .expect("write to a string");
    }
    code.push_str("];\n");
    fs::write(&target, code).expect("write docs.rs");
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("read docs/") {
        let path = entry.expect("read docs/").path();
        if path.is_dir() {
            walk(root, &path, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}
