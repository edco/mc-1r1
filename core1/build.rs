use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rustc-link-search={}", dir.display());
    println!("cargo:rustc-link-arg=-Tlink.x");
    // NOTE: Do NOT emit `cargo:rerun-if-changed=link.x` alone — that suppresses
    // Cargo's default package-wide rerun check and leaves MC1R1_CORE1_GIT_SHA
    // frozen across commits.

    // Per-core build identity: Core 1 (DSP/firmware side) stamps its
    // OWN git sha so the console `ver` and the harness can pin Core 1
    // independently of Core 0 (PORTING-LOG.md eef92f4: the Core0-anchored
    // sha never moved on Core1-only rebuilds). NO
    // `cargo:rerun-if-changed=../.git/HEAD` here - that is the frozen-sha
    // trap (.git/HEAD is the symbolic branch ref, mtime-frozen, it does
    // NOT move on commits). Core 1 rebuilds on Core1 source changes
    // (inherent), which refreshes the stamp.
    let sha = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(&dir)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "nogit".to_string());
    println!("cargo:rustc-env=MC1R1_CORE1_GIT_SHA={sha}");
}
