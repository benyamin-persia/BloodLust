//! The app bundle in a disk image.

use std::path::Path;

use super::{MACOS_FLOOR, build, dist, install_programs};
use crate::Result;
use crate::run::{cmd, fresh_dir, install, read, run, write};
use crate::tidy::version;

pub(super) fn package(root: &Path) -> Result {
    if std::env::consts::ARCH != "aarch64" {
        return Err("the core cannot be built on a Mac with an Intel processor".into());
    }
    let version = version(root)?;
    let programs = build(root)?;
    let dist = dist(root);
    fresh_dir(&dist)?;

    let stage = dist.join("work");
    let app = stage.join("BloodLust.app");
    let contents = app.join("Contents");
    install_programs(&programs, &contents.join("MacOS"))?;
    let resources = contents.join("Resources");
    install(
        &root.join("assets/icon/bloodlust.icns"),
        &resources.join("bloodlust.icns"),
        0o644,
    )?;
    for text in ["LICENSE", "THIRD_PARTY_NOTICES.md"] {
        install(&root.join(text), &resources.join(text), 0o644)?;
    }
    let plist = read(&root.join("packaging/macos/Info.plist"))?;
    let plist = plist
        .replace("@VERSION@", &version)
        .replace("@MACOS_FLOOR@", MACOS_FLOOR);
    write(&contents.join("Info.plist"), plist)?;

    // Macs with Apple silicon start nothing without a signature. This one names nobody: there is
    // no paid certificate, which is why macOS asks before the first start.
    for part in [contents.join("MacOS/bloodlust-core"), app.clone()] {
        run(cmd("codesign", root)
            .args(["--force", "--sign", "-"])
            .arg(part))?;
    }
    run(cmd("codesign", root)
        .args(["--verify", "--deep", "--strict"])
        .arg(&app))?;

    run(cmd("ln", &stage).args(["-s", "/Applications", "Applications"]))?;
    // ULMO is the smallest of the formats, and every macOS since 10.15 opens it.
    run(cmd("hdiutil", root)
        .args([
            "create",
            "-quiet",
            "-fs",
            "HFS+",
            "-format",
            "ULMO",
            "-volname",
            "BloodLust",
        ])
        .arg("-srcfolder")
        .arg(&stage)
        .arg(dist.join(format!("BloodLust_{version}_aarch64.dmg"))))?;
    std::fs::remove_dir_all(&stage).map_err(|error| error.to_string())?;
    println!("package: {}", dist.display());
    Ok(())
}
