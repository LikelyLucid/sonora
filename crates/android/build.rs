use std::env;
use std::fs;
use std::path::PathBuf;

/// Embeds the same bundled fonts the desktop app uses, so type and icons match on Android.
fn main() {
    let assets = workspace().join("assets/fonts");
    let faces = embed::folder(&assets, "ttf");
    let embedded = embed::embedded(&faces, |item| format!("fonts/{}.ttf", item.name));
    let source = format!("const FONTS: &[(&str, &[u8])] = {embedded};\n");
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets the output")).join("fonts.rs");
    fs::write(&out, source).expect("cannot write the font registry");
    embed::rerun_if_changed(workspace().join("assets/linux/sonora.svg"));
    println!("cargo:rerun-if-changed=build.rs");
}

fn workspace() -> PathBuf {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo names the crate"));
    manifest.join("..").join("..")
}
