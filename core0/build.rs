use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rustc-link-search={}", dir.display());
    println!("cargo:rustc-link-arg=-Tlink.x");

    // G9.4 req. 1: the console `Ver` banner reports the git sha that
    // `xtask package` stamps into the container build tags, so a device
    // can be pinned to an exact build over one console line.
    let sha = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(&dir)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "nogit".to_string());
    println!("cargo:rustc-env=MC1R1_GIT_SHA={sha}");
    // NO `cargo:rerun-if-changed=../.git/HEAD` (removed, eef92f4):
    // .git/HEAD is the symbolic branch ref (mtime-frozen; moves on
    // branch switch, NOT on commits), so the script never re-ran on
    // commits and the sha froze. With no rerun-if-changed directive
    // the script re-runs whenever ANY file in the package changes
    // (cargo default: whole-package tracking), so the baked sha is
    // fresh per Core0 build; Core0 recompiles only when Core0 source
    // changes (desired).
}
