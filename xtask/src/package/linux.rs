//! `AppImage`, deb, rpm and a plain archive, and the browser extension, which is the same everywhere.

use std::fs;
use std::path::Path;

use super::{PORTABLE, Programs, build, dist, install_programs, source_date};
use crate::Result;
use crate::run::{cmd, fresh_dir, install, make_dir, output, run, write};
use crate::tidy::version;

/// Ubuntu 22.04 and Debian 12 have this C library or a newer one.
const GLIBC_FLOOR: (u32, u32) = (2, 35);
const ID: &str = "io.github.yappologistic.BloodLust";

/// What the packages have in common.
struct Job<'a> {
    root: &'a Path,
    dist: &'a Path,
    programs: Programs,
    version: String,
    /// See [`source_date`].
    date: String,
}

pub(super) fn package(root: &Path) -> Result {
    let programs = build(root)?;
    let glibc = check_glibc(root, &programs)?;
    let dist = &dist(root);
    fresh_dir(dist)?;
    let job = Job {
        root,
        dist,
        programs,
        version: version(root)?,
        date: source_date(root)?,
    };

    job.archive()?;
    job.deb(glibc)?;
    job.rpm()?;
    if std::env::consts::ARCH == "x86_64" {
        job.appimage()?;
        job.extension()?;
    }
    fs::remove_dir_all(dist.join("work")).map_err(|error| error.to_string())?;
    println!("package: {}", dist.display());
    Ok(())
}

impl Job<'_> {
    fn tree(&self, dir: &Path) -> Result {
        fresh_dir(dir)?;
        let share = dir.join("usr/share");
        install_programs(&self.programs, &dir.join("usr/lib/bloodlust"))?;
        make_dir(&dir.join("usr/bin"))?;
        link("../lib/bloodlust/bloodlust", &dir.join("usr/bin/bloodlust"))?;
        let put = |from: &str, to: &str| install(&self.root.join(from), &share.join(to), 0o644);
        put(
            "packaging/linux/BloodLust.desktop",
            &format!("applications/{ID}.desktop"),
        )?;
        put(
            "packaging/linux/metainfo.xml",
            &format!("metainfo/{ID}.metainfo.xml"),
        )?;
        put("LICENSE", "doc/bloodlust/copyright")?;
        put(
            "THIRD_PARTY_NOTICES.md",
            "doc/bloodlust/THIRD_PARTY_NOTICES.md",
        )?;
        for size in [16, 32, 48, 64, 128, 256, 512] {
            put(
                &format!("assets/icon/{size}.png"),
                &format!("icons/hicolor/{size}x{size}/apps/{ID}.png"),
            )?;
        }
        put(
            "assets/icon/symbolic.svg",
            &format!("icons/hicolor/symbolic/apps/{ID}-symbolic.svg"),
        )
    }

    /// A folder that runs from anywhere and keeps its data in itself.
    fn archive(&self) -> Result {
        let work = self.dist.join("work/archive");
        let dir = work.join("BloodLust");
        install_programs(&self.programs, &dir)?;
        for text in ["LICENSE", "THIRD_PARTY_NOTICES.md"] {
            install(&self.root.join(text), &dir.join(text), 0o644)?;
        }
        write(&dir.join(PORTABLE), "")?;
        let name = format!(
            "BloodLust_{}_linux-{}.tar.gz",
            self.version,
            std::env::consts::ARCH
        );
        run(cmd("tar", &work)
            .args(["--sort=name", "--owner=0", "--group=0", "--numeric-owner"])
            .arg(format!("--mtime=@{}", self.date))
            .args(["-I", "gzip -9n", "-cf"])
            .arg(self.dist.join(name))
            .arg("BloodLust"))
    }

    fn deb(&self, glibc: (u32, u32)) -> Result {
        let dir = self.dist.join("work/deb");
        self.tree(&dir)?;
        // What the files hold, not what they take on this disk.
        let size = output(
            cmd("du", self.root)
                .args(["-sk", "--apparent-size"])
                .arg(&dir),
        )?;
        let size = size.split_whitespace().next().unwrap_or("0");
        let arch = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "amd64"
        };
        let version = &self.version;
        let (major, minor) = glibc;
        write(
            &dir.join("DEBIAN/control"),
            format!(
                "Package: bloodlust\n\
                 Version: {version}\n\
                 Architecture: {arch}\n\
                 Maintainer: BloodLust contributors <bloodlust@users.noreply.github.com>\n\
                 Section: net\n\
                 Priority: optional\n\
                 Homepage: https://github.com/yappologistic/BloodLust\n\
                 Installed-Size: {size}\n\
                 Depends: libc6 (>= {major}.{minor}), libgcc-s1, libxkbcommon0, \
                 libwayland-client0, ca-certificates\n\
                 Recommends: libxkbcommon-x11-0, libvulkan1, mesa-vulkan-drivers, xdg-utils, \
                 xdg-desktop-portal\n\
                 Description: Download manager with a taste for speed\n \
                 Splits downloads into many connections, goes on where it stopped, keeps\n \
                 queues with a schedule and takes downloads over from the browser.\n"
            ),
        )?;
        let out = self.dist.join(format!("BloodLust_{version}_{arch}.deb"));
        run(cmd("dpkg-deb", self.root)
            .env("SOURCE_DATE_EPOCH", &self.date)
            .args(["--root-owner-group", "-Zxz", "-z9", "--build"])
            .arg(dir)
            .arg(out))
    }

    fn rpm(&self) -> Result {
        let dir = self.dist.join("work/rpm-tree");
        let top = self.dist.join("work/rpm");
        self.tree(&dir)?;
        let arch = std::env::consts::ARCH;
        let version = &self.version;
        let define = |name: &str, value: &str| ["--define".to_owned(), format!("{name} {value}")];
        run(cmd("rpmbuild", self.root)
            .env("SOURCE_DATE_EPOCH", &self.date)
            .args(["-bb", "--quiet", "--target", arch])
            .args(define("version", version))
            .args(define("tree", &dir.to_string_lossy()))
            .args(define("_topdir", &top.to_string_lossy()))
            .args(define("_binary_payload", "w9.xzdio"))
            .arg("packaging/linux/bloodlust.spec"))?;
        let name = format!("bloodlust-{version}-1.{arch}.rpm");
        install(
            &top.join("RPMS").join(arch).join(name),
            &self.dist.join(format!("BloodLust-{version}-1.{arch}.rpm")),
            0o644,
        )
    }

    /// The runtime program, then a compressed file system: that is all an `AppImage` is.
    fn appimage(&self) -> Result {
        let dir = self.dist.join("work/appimage");
        let runtime = self.dist.join("work/runtime");
        let image = self.dist.join("work/image");
        self.tree(&dir)?;
        link("usr/lib/bloodlust/bloodlust", &dir.join("AppRun"))?;
        let desktop = format!("{ID}.desktop");
        link(
            &format!("usr/share/applications/{desktop}"),
            &dir.join(&desktop),
        )?;
        let icon = format!("{ID}.png");
        link(
            &format!("usr/share/icons/hicolor/256x256/apps/{icon}"),
            &dir.join(&icon),
        )?;
        link(&icon, &dir.join(".DirIcon"))?;

        run(cmd("packaging/linux/appimage-runtime.sh", self.root).arg(&runtime))?;
        let mut squash = cmd("mksquashfs", self.root);
        squash.env("SOURCE_DATE_EPOCH", &self.date);
        squash.arg(&dir).arg(&image);
        squash.args(["-root-owned", "-noappend", "-no-xattrs", "-quiet"]);
        squash.args(["-no-progress", "-comp", "zstd"]);
        run(squash.args(["-Xcompression-level", "22", "-b", "1M"]))?;
        let mut bytes = fs::read(&runtime).map_err(|error| error.to_string())?;
        bytes.extend(fs::read(&image).map_err(|error| error.to_string())?);
        let name = format!("BloodLust_{}_amd64.AppImage", self.version);
        let out = self.dist.join(name);
        write(&out, bytes)?;
        crate::run::set_mode(&out, 0o755)
    }

    /// What Chromium's "load unpacked" and Firefox's "load temporary add-on" take.
    fn extension(&self) -> Result {
        let name = format!("BloodLust_{}_browser-extension.zip", self.version);
        run(cmd("git", self.root)
            .arg("-c")
            .arg(format!("safe.directory={}", self.root.display()))
            .args(["archive", "--format=zip", "-9", "-o"])
            .arg(self.dist.join(name))
            .args(["HEAD:extension", "--", "."])
            .args([":(exclude)tests", ":(exclude)package.json"]))
    }
}

/// The newest C library that the two programs ask for. In CI it must not be newer than the
/// oldest system the README promises; a package built at home is for the system it was built on.
fn check_glibc(root: &Path, programs: &Programs) -> Result<(u32, u32)> {
    let mut newest = (2, 0);
    for program in [&programs.app, &programs.core] {
        let headers = output(cmd("objdump", root).arg("-p").arg(program))?;
        newest = newest.max(newest_glibc(&headers));
    }
    fits(newest, std::env::var_os("CI").is_some())
}

fn fits(newest: (u32, u32), for_all: bool) -> Result<(u32, u32)> {
    let (major, minor) = GLIBC_FLOOR;
    if newest <= GLIBC_FLOOR || !for_all {
        return Ok(newest);
    }
    Err(format!(
        "the programs need glibc {}.{}, not {major}.{minor}",
        newest.0, newest.1
    ))
}

/// The "Version References" of a program. A program with packed relocations names a feature, not
/// a version: `GLIBC_ABI_DT_RELR` came with 2.36.
fn newest_glibc(headers: &str) -> (u32, u32) {
    if headers.contains("GLIBC_ABI_DT_RELR") {
        return newest_glibc(&headers.replace("ABI_DT_RELR", "2.36"));
    }
    let versions = headers.split("GLIBC_").skip(1).filter_map(|rest| {
        let end = rest
            .find(|c: char| c != '.' && !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let mut parts = rest.get(..end)?.split('.');
        Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
    });
    versions.max().unwrap_or((2, 0))
}

#[cfg(unix)]
fn link(target: &str, at: &Path) -> Result {
    std::os::unix::fs::symlink(target, at).map_err(|error| format!("{}: {error}", at.display()))
}

#[cfg(not(unix))]
fn link(_: &str, at: &Path) -> Result {
    Err(format!(
        "{}: Linux packages are built on Linux",
        at.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::{GLIBC_FLOOR, fits, newest_glibc};
    use crate::run::read;

    #[test]
    fn a_release_runs_where_the_readme_says() {
        let (major, minor) = GLIBC_FLOOR;
        let readme = read(&crate::root().join("README.md")).unwrap();
        assert!(readme.contains(&format!("glibc {major}.{minor} or newer")));
        assert_eq!(fits((major, minor), true), Ok((major, minor)));
        assert_eq!(fits((major, minor + 1), false), Ok((major, minor + 1)));
        assert!(fits((major, minor + 1), true).is_err());
    }

    #[test]
    fn the_newest_symbol_counts() {
        let headers = "  required from libc.so.6:\n    0x069691b9 0x00 14 GLIBC_2.9\n    \
                       0x069691b4 0x00 02 GLIBC_2.34\n    0x09691a75 0x00 03 GLIBC_2.2.5\n    \
                       0x0963cf85 0x00 11 GLIBC_PRIVATE\n";
        assert_eq!(newest_glibc(headers), (2, 34));
        let packed = format!("{headers}    0x0fd0e42 0x00 05 GLIBC_ABI_DT_RELR\n");
        assert_eq!(newest_glibc(&packed), (2, 36));
        assert_eq!(newest_glibc("nothing"), (2, 0));
    }
}
