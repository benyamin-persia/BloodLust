//! `cargo xtask package`: what people download.

mod linux;
mod macos;
pub(crate) mod windows;

use std::path::{Path, PathBuf};

use crate::run::{cmd, install, output, run};
use crate::{Result, core};

/// The oldest macOS that a core built by Blood runs on.
pub(crate) const MACOS_FLOOR: &str = "14.4";

pub(crate) fn package(root: &Path) -> Result {
    match std::env::consts::OS {
        "linux" => linux::package(root),
        "macos" => macos::package(root),
        "windows" => windows::programs(root),
        other => Err(format!("there are no packages for {other}")),
    }
}

/// An empty file with this name beside the program keeps the app's data beside it too.
const PORTABLE: &str = "portable";

/// The time of the commit, as the tools that pack expect it in `SOURCE_DATE_EPOCH`. With their own
/// time in it, no two packages from the same files would ever be the same.
fn source_date(root: &Path) -> Result<String> {
    // In a container the folder belongs to somebody else, which git refuses unless it is told.
    let ours = format!("safe.directory={}", root.display());
    let time = output(cmd("git", root).args(["-c", &ours, "log", "-1", "--format=%ct"]))?;
    Ok(time.trim().to_owned())
}

/// Where the packages go.
fn dist(root: &Path) -> PathBuf {
    core::target(root).join("dist")
}

/// Builds both programs as they are released.
fn build(root: &Path) -> Result<Programs> {
    core::build(root, true)?;
    let mut cargo = cmd("cargo", root);
    cargo
        .args(["rustc", "--release", "--locked", "--package", "bloodlust"])
        .arg("--no-default-features")
        .env("CARGO_ENCODED_RUSTFLAGS", short_paths()?.join("\u{1f}"))
        .env("MACOSX_DEPLOYMENT_TARGET", MACOS_FLOOR);
    if cfg!(target_os = "linux") {
        // One copy of functions that came out the same, which the other two linkers do unasked,
        // and no tables for unwinding. Windows needs those, and on a Mac, AppKit's errors pass
        // through our code.
        let script = root.join("packaging/linux/no-unwind.ld");
        cargo.args(["--", "-Clink-arg=-fuse-ld=lld", "-Clink-arg=-Wl,--icf=all"]);
        cargo.arg("-Clink-arg=-Wl,--no-eh-frame-hdr");
        cargo.arg(format!("-Clink-arg=-Wl,-T,{}", script.display()));
    }
    run(&mut cargo)?;
    let release = core::target(root).join("release");
    Ok(Programs {
        app: release.join(core::program("bloodlust")),
        core: release.join(core::program("bloodlust-core")),
    })
}

/// A panic names its place in the source. Without these flags it would also name the folders of
/// the computer that built the app, some two thousand times.
fn short_paths() -> Result<Vec<String>> {
    let cargo = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".cargo")))
        .ok_or("there is no home folder")?;
    let sources = ["registry/src", "git/checkouts"];
    let flag = |folder| {
        Some(format!(
            "--remap-path-prefix={}=",
            cargo.join(folder).to_str()?
        ))
    };
    let flags = sources.into_iter().map(flag).collect::<Option<_>>();
    flags.ok_or_else(|| "Cargo's folder has a name that is not text".into())
}

struct Programs {
    app: PathBuf,
    core: PathBuf,
}

/// Puts the programs side by side in `dir`, where the window looks for the core.
fn install_programs(programs: &Programs, dir: &Path) -> Result {
    install(&programs.app, &dir.join(core::program("bloodlust")), 0o755)?;
    install(
        &programs.core,
        &dir.join(core::program("bloodlust-core")),
        0o755,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_does_not_name_the_folders_of_its_builder() {
        let flags = short_paths().unwrap();
        let folders: Vec<_> = flags
            .iter()
            .filter_map(|flag| flag.strip_prefix("--remap-path-prefix="))
            .collect();
        assert_eq!(folders.len(), 2);
        for folder in folders {
            let folder = Path::new(folder.strip_suffix('=').unwrap());
            assert!(
                folder.is_dir(),
                "{} is not where Cargo is",
                folder.display()
            );
        }
    }
}
