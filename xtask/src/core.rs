//! The core: a Blood program that the window starts, built with its own compiler.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Result;
use crate::run::{self, cmd, install, make_dir};

/// Brings what the core's tests need, once. The compiler refuses to do anything before that, and
/// never goes to the network by itself.
pub(crate) fn fetch(root: &Path) -> Result {
    run::quietly(cmd("blood", &root.join("core")).args(["pkg", "fetch"]))
}

/// Builds the core to `core/build/` and puts a copy beside the app's own program, which is
/// where the app looks for it.
pub(crate) fn build(root: &Path, release: bool) -> Result {
    fetch(root)?;
    let core = root.join("core");
    make_dir(&core.join("build"))?;
    let name = program("bloodlust-core");
    let out = Path::new("build").join(&name);
    let mut blood = cmd("blood", &core);
    blood
        .arg("build")
        .arg(if release { "--release" } else { "--dev" })
        .arg("-o")
        .arg(&out);
    if release {
        blood.args(["--opt", "s", "--lto", "full"]);
        // Without it a release would need a processor with AVX2. A Mac has at least an M1, which
        // is what Blood takes there by itself, and with less its SHA-256 does not compile.
        if !cfg!(target_os = "macos") {
            blood.env("BLOOD_CPU", "generic");
        }
        // Without it a release would need the newest macOS.
        blood.env("MACOSX_DEPLOYMENT_TARGET", crate::package::MACOS_FLOOR);
        // Packed relocations need glibc 2.36, and Ubuntu 22.04 has 2.35.
        blood.env("BLOOD_NO_RELR", "1");
    }
    run::run(&mut blood)?;

    let beside = target(root)
        .join(if release { "release" } else { "debug" })
        .join(name);
    let next = beside.with_extension("new");
    install(&core.join(out), &next, 0o755)?;
    // A rename also works while an old copy is running, where writing over it would not.
    fs::rename(&next, &beside).map_err(|error| format!("{}: {error}", beside.display()))
}

/// Builds both programs and starts the app.
pub(crate) fn run(root: &Path, args: &[&str]) -> Result {
    let release = args.contains(&"--release");
    let app: Vec<&str> = args
        .iter()
        .filter(|arg| !["--release", "--"].contains(arg))
        .copied()
        .collect();
    build(root, release)?;
    let mut cargo = cmd("cargo", root);
    cargo.args(["run", "--package", "bloodlust"]);
    if release {
        cargo.arg("--release");
    }
    run::run(cargo.arg("--").args(app))
}

/// The file name of a program on this system.
pub(crate) fn program(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// Where cargo puts what it builds.
pub(crate) fn target(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |dir| root.join(dir))
}
