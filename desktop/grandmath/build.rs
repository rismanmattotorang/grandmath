//! What a Windows program carries besides its code. Other systems need none of this.

use std::error::Error;
use std::path::Path;
use std::{env, fs};

const ICON: &str = "../../brand/app-icon/GrandMath.ico";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS")? != "windows" {
        return Ok(());
    }
    // The editor nests deeply. Windows gives a program 1 MB unless it asks for more; Zed asks
    // for the same.
    println!("cargo:rustc-link-arg=/stack:{}", 8 * 1024 * 1024);
    // A check from another system has no resource compiler.
    if !cfg!(windows) {
        return Ok(());
    }
    println!("cargo:rerun-if-changed={ICON}");
    let folder = env::var("OUT_DIR")?;
    let folder = Path::new(&folder);
    fs::copy(ICON, folder.join("grandmath.ico"))?;
    let version = env::var("CARGO_PKG_VERSION")?;
    let parts = version.replace('.', ",");
    let resources = folder.join("grandmath.rc");
    fs::write(
        &resources,
        format!(
            r#"#pragma code_page(65001)
1 ICON "grandmath.ico"
1 VERSIONINFO
FILEVERSION {parts},0
PRODUCTVERSION {parts},0
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "FileDescription", "GrandMath\0"
            VALUE "FileVersion", "{version}\0"
            VALUE "ProductName", "GrandMath\0"
            VALUE "ProductVersion", "{version}\0"
            VALUE "LegalCopyright", "The GrandMath authors and Zed Industries, Inc. GPL-3.0-or-later.\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
        ),
    )?;
    embed_resource::compile(&resources, embed_resource::NONE).manifest_required()?;
    Ok(())
}
