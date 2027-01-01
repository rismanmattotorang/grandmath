//! Puts the built web pages into the program. They come from `npm run build` in the folder
//! above. Without them the crate still compiles, and says that it has no pages.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn files(folder: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            files(&path, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let pages = root.join("../../apps/studio/dist");
    println!("cargo::rerun-if-changed={}", pages.display());
    let mut found = Vec::new();
    if pages.join("stage.html").is_file() {
        files(&pages, &mut found)?;
        found.sort();
    }
    let mut table = String::from("pub(crate) static FILES: &[(&str, &[u8])] = &[\n");
    for file in found {
        let Ok(name) = file.strip_prefix(&pages) else {
            continue;
        };
        let name = name.to_string_lossy().replace('\\', "/");
        // KaTeX brings each font three times. Every webview reads woff2.
        let is_old_copy = name.contains("KaTeX_") && !name.ends_with(".woff2");
        if is_old_copy || name.ends_with(".map") {
            continue;
        }
        let path = file.canonicalize()?;
        writeln!(
            table,
            "    ({name:?}, include_bytes!({:?})),",
            path.display().to_string()
        )
        .map_err(io::Error::other)?;
    }
    table.push_str("];\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default());
    fs::write(out.join("files.rs"), table)
}
