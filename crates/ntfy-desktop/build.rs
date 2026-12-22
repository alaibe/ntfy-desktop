//! Gives the Windows executable its icon, version and manifest.

use std::path::Path;

use rune_update::win_install::resources::{Resources, embed};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let (icon, manifest) = (assets.join("icon.ico"), assets.join("windows.manifest"));
    let resources = Resources::new(&icon, &manifest, "ntfy-desktop.exe", env!("CARGO_PKG_VERSION")).names(
        "ntfy desktop",
        "ntfy desktop",
        "Anthony Laibe",
    );
    if let Err(err) = embed(&resources) {
        panic!("{err}");
    }
}
