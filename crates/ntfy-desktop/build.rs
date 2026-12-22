//! Gives the Windows executable its icon, version and manifest.

use std::path::Path;

use rune_update::win_install::resources::{Resources, embed};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icon = Path::new("../../assets/icon.ico");
    let manifest = Path::new("../../assets/windows.manifest");
    let resources = Resources::new(icon, manifest, "ntfy-desktop.exe", env!("CARGO_PKG_VERSION"));
    embed(&resources.names("ntfy desktop", "ntfy desktop", "Anthony Laibe")).unwrap();
}
