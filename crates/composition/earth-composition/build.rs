//! Notes which revision of the source the build is made from, so that a
//! recording can say what it was made with.

use std::process::Command;

/// What git answers, or `None` where there is no git or no repository.
fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (output.status.success() && !text.is_empty()).then(|| text.to_owned())
}

fn main() {
    let revision = git(&["rev-parse", "--short=12", "HEAD"]).unwrap_or_else(|| "unknown".into());
    // Work that is not committed yet makes another program.
    let changed = git(&["status", "--porcelain", "--untracked-files=no"]).is_some();
    let mark = if changed { "+" } else { "" };
    let of = |name: &str| std::env::var(name).unwrap_or_default();
    let (target, profile) = (of("TARGET"), of("PROFILE"));
    println!("cargo:rustc-env=EARTH_BUILD={revision}{mark} {target} {profile}");
    // The log grows with every commit and every change of branch.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src");
    if let Some(log) = git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "logs/HEAD",
    ]) {
        println!("cargo:rerun-if-changed={log}");
    }
}
