//! `cargo xtask release <dir>`: a release is whole, and has checksums.

use std::fs;
use std::path::Path;

use crate::Result;
use crate::run::{cmd, output, read, write};
use crate::tidy::version;

const SUMS: &str = "SHA256SUMS.txt";

/// Writes the checksums of the packages in `dir`, all of which have to be there.
pub(crate) fn checksums(root: &Path, dir: &Path) -> Result {
    let expected = packages(&version(root)?);
    let missing: Vec<&str> = expected
        .iter()
        .map(String::as_str)
        .filter(|file| !dir.join(file).is_file())
        .collect();
    if !missing.is_empty() {
        return Err(format!("{}: missing {}", dir.display(), missing.join(", ")));
    }
    let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name != SUMS)
        .collect();
    names.sort();
    let sums = output(cmd("sha256sum", &root.join(dir)).arg("--").args(&names))?;
    write(&dir.join(SUMS), sums)?;
    println!("release: {} files in {}", names.len() + 1, dir.display());
    Ok(())
}

/// Everything a release has. `README.md` names their ends.
fn packages(version: &str) -> Vec<String> {
    vec![
        format!("BloodLust_{version}_amd64.AppImage"),
        format!("BloodLust_{version}_amd64.deb"),
        format!("BloodLust_{version}_arm64.deb"),
        format!("BloodLust-{version}-1.x86_64.rpm"),
        format!("BloodLust-{version}-1.aarch64.rpm"),
        format!("BloodLust_{version}_linux-x86_64.tar.gz"),
        format!("BloodLust_{version}_linux-aarch64.tar.gz"),
        format!("BloodLust_{version}_x64-setup.exe"),
        format!("BloodLust_{version}_x64-portable.zip"),
        format!("BloodLust_{version}_aarch64.dmg"),
        format!("BloodLust_{version}_browser-extension.zip"),
    ]
}

/// This version's part of the changelog, for the release page and the app's update message.
pub(crate) fn notes(root: &Path) -> Result<String> {
    let version = version(root)?;
    section(&read(&root.join("CHANGELOG.md"))?, &version)
        .ok_or_else(|| format!("CHANGELOG.md: nothing about {version}"))
}

/// The text under `## <version>`, up to the next version. An entry is one line of it, however the
/// file wraps it: the app and the release page both keep line ends.
pub(crate) fn section(changelog: &str, version: &str) -> Option<String> {
    let is_heading = |line: &&str| {
        line.strip_prefix("## ")
            .is_some_and(|rest| rest.split_whitespace().next() == Some(version))
    };
    let mut lines = changelog
        .lines()
        .skip_while(|line| !is_heading(line))
        .skip(1);
    let text: Vec<&str> = lines
        .by_ref()
        .take_while(|line| !line.starts_with("## "))
        .collect();
    let text = text.join("\n").replace("\n  ", " ");
    let text = text.trim();
    (!text.is_empty()).then(|| format!("{text}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_ends_where_the_next_version_starts() {
        let log = "# Changelog\n\n## 1.2.0 (soon)\n\nNew.\n\n### More\n\n- a\n\n## 1.1.0\n\nOld.\n\n## 1.0.0\n";
        assert_eq!(
            section(log, "1.2.0").as_deref(),
            Some("New.\n\n### More\n\n- a\n")
        );
        assert_eq!(section(log, "1.1.0").as_deref(), Some("Old.\n"));
        assert_eq!(section(log, "1.0.0"), None, "an empty section is no notes");
        assert_eq!(section(log, "1.1"), None);
    }

    #[test]
    fn an_entry_is_one_line_of_the_notes() {
        let log = "## 1.0.0\n\n- One that is\n  wrapped twice\n  here.\n- Two.\n";
        assert_eq!(
            section(log, "1.0.0").as_deref(),
            Some("- One that is wrapped twice here.\n- Two.\n")
        );
    }

    /// A release is put together on Linux, where the tools for it are.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_release_is_whole_or_is_none() {
        let root = crate::root();
        let folder = crate::run::Folder::new("release");
        let packages = packages(&version(&root).unwrap());
        for package in &packages {
            let error = checksums(&root, &folder.0).unwrap_err();
            assert!(error.contains(package), "{error}");
            write(&folder.0.join(package), "x").unwrap();
        }
        // The second time, the list of the first is there and must not name itself.
        for _ in 0..2 {
            checksums(&root, &folder.0).unwrap();
            let sums = read(&folder.0.join(SUMS)).unwrap();
            assert_eq!(sums.lines().count(), packages.len(), "{sums}");
        }
    }

    #[test]
    fn the_readme_names_every_package() {
        let readme = read(&crate::root().join("README.md")).unwrap();
        for package in packages("1.2.3") {
            let end = package.split("1.2.3").nth(1).unwrap_or_default();
            let end = end
                .trim_start_matches(['_', '-', '.'])
                .trim_start_matches("1.");
            assert!(readme.contains(end), "{end}");
        }
    }
}
