//! Build script: embeds every Chronicles quest file under `content/backend/quests/` (`ADR-0067`
//! §6), so a catalog that gains a file needs no client edit. Writes the list `catalog/embed.rs`
//! includes and asks Cargo to rerun when the directory changes.

use std::{env, fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let dir = manifest.join("../../content/backend/quests");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("content/backend/quests")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.extension().is_some_and(|e| e == "json")
                && path.file_name().is_some_and(|n| n != "meta.json")
        })
        .collect();
    files.sort();
    let mut out = String::from("&[\n");
    for path in &files {
        let path = fs::canonicalize(path).expect("quest file path");
        let name = path.file_name().expect("file name").to_string_lossy();
        out.push_str(&format!(
            "    ({name:?}, include_str!({:?})),\n",
            path.display().to_string()
        ));
    }
    out.push_str("]\n");
    let target = PathBuf::from(env::var("OUT_DIR").expect("out dir")).join("chronicle_quests.rs");
    fs::write(target, out).expect("write the embedded quest list");
}
