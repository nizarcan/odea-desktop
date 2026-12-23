use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

use super::install::{self, Installation, Prepared};

const IDENTIFIER: &str = "io.github.nizarcan.Odea";
const EXECUTABLE: &str = "Odea";

pub(super) fn bundle_root(executable: &Path) -> Result<&Path> {
    let root = executable
        .ancestors()
        .nth(3)
        .context("Missing app bundle")?;
    ensure!(
        root.extension().is_some_and(|extension| extension == "app")
            && root.join("Contents/MacOS").join(EXECUTABLE) == executable,
        "Move the app to Applications, then open it to update."
    );
    Ok(root)
}

/// Where a bundle's own `CFBundleExecutable` says its executable lives.
fn executable_path(bundle: &Path) -> Result<PathBuf> {
    let executable = plist(bundle, "CFBundleExecutable")?;
    Ok(bundle.join("Contents/MacOS").join(executable))
}

fn plist(bundle: &Path, key: &str) -> Result<String> {
    let output = Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", &format!("Print :{key}")])
        .arg(bundle.join("Contents/Info.plist"))
        .output()?;
    ensure!(output.status.success(), "The app bundle is missing {key}");
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn identity(bundle: &Path) -> Result<()> {
    ensure!(
        plist(bundle, "CFBundleIdentifier")? == IDENTIFIER
            && plist(bundle, "CFBundleExecutable")? == EXECUTABLE
            && plist(bundle, "CFBundlePackageType")? == "APPL",
        "The download is not an Odea app bundle"
    );
    Ok(())
}

pub(super) fn detect(executable: &Path) -> Result<()> {
    ensure!(
        !executable.starts_with("/Volumes")
            && !executable
                .components()
                .any(|part| part.as_os_str() == "AppTranslocation"),
        "Move the app to Applications, then open it to update."
    );
    let bundle = bundle_root(executable)?;
    let prefixes = [
        Some(PathBuf::from("/opt/homebrew")),
        Some(PathBuf::from("/usr/local")),
        std::env::var_os("HOMEBREW_PREFIX").map(PathBuf::from),
    ];
    for prefix in prefixes.into_iter().flatten() {
        ensure!(
            !cask_owns(&prefix.join("Caskroom").join(super::SLUG), bundle),
            "Update this installation with Homebrew."
        );
    }
    identity(bundle)
}

fn cask_owns(cask: &Path, bundle: &Path) -> bool {
    let Ok(bundle) = bundle.canonicalize() else {
        return false;
    };
    fs::read_dir(cask).is_ok_and(|versions| {
        versions.flatten().any(|version| {
            version
                .path()
                .join(format!("{}.app", super::PRODUCT))
                .canonicalize()
                .is_ok_and(|installed| installed == bundle)
        })
    })
}

fn team(bundle: &Path) -> Result<Option<String>> {
    let verify = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(bundle)
        .output()?;
    ensure!(
        verify.status.success(),
        "The app signature could not be verified"
    );
    let output = Command::new("/usr/bin/codesign")
        .args(["--display", "--verbose=4"])
        .arg(bundle)
        .output()?;
    ensure!(
        output.status.success(),
        "Cannot read the app signing identity"
    );
    Ok(String::from_utf8(output.stderr)?
        .lines()
        .find_map(|line| line.strip_prefix("TeamIdentifier="))
        .filter(|value| *value != "not set")
        .map(str::to_owned))
}

fn validate(bundle: &Path, installation: &Installation, version: &str) -> Result<()> {
    identity(bundle)?;
    ensure!(
        plist(bundle, "CFBundleShortVersionString")? == version,
        "The app bundle has the wrong version"
    );
    let incoming = team(bundle)?;
    if let Some(current) = team(bundle_root(&installation.executable)?)? {
        ensure!(
            incoming.as_deref() == Some(current.as_str()),
            "The update was signed by a different publisher"
        );
        let assessment = Command::new("/usr/sbin/spctl")
            .args(["--assess", "--type", "execute"])
            .arg(bundle)
            .output()?;
        ensure!(
            assessment.status.success(),
            "macOS could not approve this update for launch"
        );
    }
    install::verify_version(&executable_path(bundle)?, version)
}

struct Mounted(PathBuf);

fn mountpoint(archive: &Path) -> Result<PathBuf> {
    let mount = archive
        .parent()
        .context("Missing update directory")?
        .join(format!("mounted-{:016x}", rand::random::<u64>()));
    fs::create_dir(&mount)?;
    Ok(mount)
}

impl Mounted {
    fn open(archive: &Path) -> Result<Self> {
        // A failed detach can leave the previous attempt mounted. Never
        // traverse that volume or reuse its directory on a later attempt.
        let mount = mountpoint(archive)?;
        let output = Command::new("/usr/bin/hdiutil")
            .args(["attach", "-readonly", "-nobrowse", "-mountpoint"])
            .arg(&mount)
            .arg(archive)
            .output()?;
        if !output.status.success() {
            let _ = fs::remove_dir(&mount);
            anyhow::bail!("macOS could not open the downloaded disk image");
        }
        Ok(Self(mount))
    }

    fn bundle(&self) -> Result<PathBuf> {
        image_bundle(&self.0)
    }
}

fn image_bundle(root: &Path) -> Result<PathBuf> {
    let bundle = root.join(format!("{}.app", super::PRODUCT));
    ensure!(
        fs::symlink_metadata(&bundle).is_ok_and(|metadata| metadata.is_dir()),
        "The disk image has no valid Odea app bundle"
    );
    Ok(bundle)
}

impl Drop for Mounted {
    fn drop(&mut self) {
        let detached = Command::new("/usr/bin/hdiutil")
            .arg("detach")
            .arg(&self.0)
            .output()
            .is_ok_and(|output| output.status.success());
        if detached {
            let _ = fs::remove_dir(&self.0);
        }
    }
}

pub(super) fn validate_download(
    archive: &Path,
    installation: &Installation,
    version: &str,
) -> Result<()> {
    let mounted = Mounted::open(archive)?;
    validate(&mounted.bundle()?, installation, version)
}

/// Replaces the app bundle and returns the path of the executable now
/// installed there.
pub(super) fn replace(prepared: &Prepared) -> Result<PathBuf> {
    let target = bundle_root(&prepared.installation.executable)?;
    let backup = prepared.directory.join("previous");
    let candidate = prepared.directory.join(format!("{}.app", super::PRODUCT));
    ensure!(
        !backup.exists() && !candidate.exists(),
        "This update was already applied"
    );
    let mounted = Mounted::open(&prepared.payload)?;
    let source = mounted.bundle()?;
    validate(&source, &prepared.installation, &prepared.version)?;
    let copy = Command::new("/usr/bin/ditto")
        .arg(&source)
        .arg(&candidate)
        .output()?;
    ensure!(
        copy.status.success(),
        "Could not copy the downloaded app bundle"
    );
    validate(&candidate, &prepared.installation, &prepared.version)?;
    drop(mounted);
    fs::rename(target, &backup).context("Cannot back up the current app bundle")?;
    if let Err(error) = fs::rename(&candidate, target) {
        fs::rename(&backup, target).context("Could not restore the previous app bundle")?;
        return Err(error).context("Could not replace the app bundle");
    }
    executable_path(target)
}

pub(super) fn restore(prepared: &Prepared) -> Result<()> {
    let backup = prepared.directory.join("previous");
    if backup.is_dir() {
        let target = bundle_root(&prepared.installation.executable)?;
        if target.exists() {
            fs::rename(target, prepared.directory.join("failed.app"))
                .context("Could not move the failed update aside")?;
        }
        fs::rename(backup, target).context("Could not restore the previous app bundle")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_images_require_the_current_bundle_name() {
        let root = std::env::temp_dir().join(format!("odea-image-test-{}", rand::random::<u64>()));
        fs::create_dir(&root).unwrap();
        assert!(image_bundle(&root).is_err());
        for legacy in ["Previous.app", "Fastpotify.app"] {
            let old = root.join(legacy);
            fs::create_dir(&old).unwrap();
            assert!(image_bundle(&root).is_err(), "{legacy}");
        }
        let app = root.join("Odea.app");
        fs::create_dir(&app).unwrap();
        assert_eq!(image_bundle(&root).unwrap(), app);
        fs::remove_dir(&app).unwrap();
        std::os::unix::fs::symlink(root.join("Previous.app"), &app).unwrap();
        assert!(
            image_bundle(&root).is_err(),
            "never follow an app-bundle symlink"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn homebrew_ownership_recognizes_only_the_odea_cask() {
        let root = std::env::temp_dir().join(format!("odea-cask-test-{}", rand::random::<u64>()));
        let installed = root.join("Applications/Odea.app");
        let cask = root.join("Caskroom/odea");
        let version = cask.join("0.1.0");
        fs::create_dir_all(&installed).unwrap();
        fs::create_dir_all(&version).unwrap();
        std::os::unix::fs::symlink(&installed, version.join("Odea.app")).unwrap();
        assert!(cask_owns(&cask, &installed));
        assert!(!cask_owns(&root.join("Caskroom/unrelated"), &installed));
        for legacy in ["Previous.app", "Fastpotify.app"] {
            let old_installed = root.join("Applications").join(legacy);
            fs::create_dir_all(&old_installed).unwrap();
            std::os::unix::fs::symlink(&old_installed, version.join(legacy)).unwrap();
            assert!(!cask_owns(&cask, &old_installed), "{legacy}");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn another_mount_attempt_leaves_the_previous_volume_alone() {
        let directory =
            std::env::temp_dir().join(format!("odea-mount-test-{}", rand::random::<u64>()));
        fs::create_dir(&directory).unwrap();
        let archive = directory.join("update.dmg");
        let first = mountpoint(&archive).unwrap();
        fs::write(first.join("still-mounted"), b"existing volume").unwrap();
        let second = mountpoint(&archive).unwrap();
        assert_ne!(first, second);
        assert_eq!(
            fs::read(first.join("still-mounted")).unwrap(),
            b"existing volume"
        );
        assert!(second.is_dir());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn homebrew_app_symlink_does_not_claim_other_copies() {
        let directory =
            std::env::temp_dir().join(format!("odea-cask-test-{}", rand::random::<u64>()));
        let installed = directory.join("Applications/Odea.app");
        let cask = directory.join("Caskroom/odea");
        let copy = directory.join("dev/Odea.app");
        for path in [&installed, &copy, &cask.join("0.7.1")] {
            fs::create_dir_all(path).unwrap();
        }
        std::os::unix::fs::symlink(&installed, cask.join("0.7.1/Odea.app")).unwrap();
        assert!(cask_owns(&cask, &installed));
        assert!(!cask_owns(&cask, &copy));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn rollback_restores_resources_and_executable_together() {
        let directory =
            std::env::temp_dir().join(format!("odea-mac-test-{}", rand::random::<u64>()));
        let app = directory.join("Odea.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join("Contents/MacOS/Odea"), b"new executable").unwrap();
        fs::write(app.join("Contents/Info.plist"), b"new metadata").unwrap();
        let installation = Installation {
            executable: app.join("Contents/MacOS/Odea"),
            kind: install::Kind::MacBundle,
        };
        let stage = install::staging(&installation).unwrap();
        assert_eq!(stage.parent(), Some(directory.as_path()));
        assert!(
            stage
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(".odea-update-"))
        );
        let backup = stage.join("previous");
        fs::create_dir_all(backup.join("Contents/MacOS")).unwrap();
        fs::write(backup.join("Contents/MacOS/Odea"), b"old executable").unwrap();
        fs::write(backup.join("Contents/Info.plist"), b"old metadata").unwrap();
        let prepared = Prepared {
            installation,
            directory: stage.clone(),
            payload: stage.join("update.dmg"),
            sha256: String::new(),
            version: "0.1.2".into(),
        };
        restore(&prepared).unwrap();
        assert_eq!(
            fs::read(app.join("Contents/MacOS/Odea")).unwrap(),
            b"old executable"
        );
        assert_eq!(
            fs::read(app.join("Contents/Info.plist")).unwrap(),
            b"old metadata"
        );
        assert_eq!(
            fs::read(stage.join("failed.app/Contents/Info.plist")).unwrap(),
            b"new metadata"
        );
        assert!(!backup.exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn only_the_odea_bundle_layout_is_accepted() {
        assert_eq!(
            bundle_root(Path::new("/Applications/Odea.app/Contents/MacOS/Odea")).unwrap(),
            Path::new("/Applications/Odea.app")
        );
        for path in [
            "/Applications/Odea.app/Contents/MacOS/odea",
            "/Applications/Odea.app/Contents/MacOS/Previous",
            "/Applications/Odea.app/Contents/MacOS/fastpotify",
            "/Applications/Odea.app/Odea",
            "/Applications/Previous.app/Contents/MacOS/Previous",
            "/Applications/Fastpotify.app/Contents/MacOS/fastpotify",
            "/tmp/Contents/MacOS/Odea",
            "/usr/local/bin/odea",
        ] {
            assert!(bundle_root(Path::new(path)).is_err(), "{path}");
        }
        assert!(detect(Path::new("/Volumes/Odea/Odea.app/Contents/MacOS/Odea")).is_err());
        assert!(
            detect(Path::new(
                "/private/var/folders/test/AppTranslocation/test/Odea.app/Contents/MacOS/Odea"
            ))
            .is_err()
        );
        for path in [
            "/Applications/Previous.app/Contents/MacOS/Previous",
            "/Applications/Fastpotify.app/Contents/MacOS/fastpotify",
        ] {
            assert!(detect(Path::new(path)).is_err(), "{path}");
        }
    }

    fn write_info_plist(bundle: &Path, executable: &str) {
        fs::create_dir_all(bundle.join("Contents")).unwrap();
        fs::write(
            bundle.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key><string>{IDENTIFIER}</string>
    <key>CFBundleExecutable</key><string>{executable}</string>
    <key>CFBundlePackageType</key><string>APPL</string>
</dict>
</plist>
"#
            ),
        )
        .unwrap();
    }

    #[test]
    fn identity_accepts_only_the_odea_identity() {
        let bundle = std::env::temp_dir()
            .join(format!("odea-identity-test-{}", rand::random::<u64>()))
            .join("Odea.app");
        for executable in ["Odea", "odea", "Previous", "fastpotify"] {
            for identifier in [
                IDENTIFIER,
                "io.github.nizarcan.Previous",
                "me.paolino.fastpotify",
                "rocks.fastpotify.Fastpotify",
            ] {
                write_info_plist(&bundle, executable);
                let path = bundle.join("Contents/Info.plist");
                let contents = fs::read_to_string(&path)
                    .unwrap()
                    .replace(IDENTIFIER, identifier);
                fs::write(path, contents).unwrap();
                assert_eq!(
                    identity(&bundle).is_ok(),
                    identifier == IDENTIFIER && executable == EXECUTABLE,
                    "{identifier}/{executable}"
                );
            }
        }
        write_info_plist(&bundle, EXECUTABLE);
        let path = bundle.join("Contents/Info.plist");
        let contents = fs::read_to_string(&path)
            .unwrap()
            .replace("<string>APPL</string>", "<string>BNDL</string>");
        fs::write(path, contents).unwrap();
        assert!(identity(&bundle).is_err());
        fs::remove_dir_all(bundle.parent().unwrap()).unwrap();
    }

    #[test]
    fn executable_path_reads_the_bundle_executable() {
        let bundle = std::env::temp_dir()
            .join(format!(
                "odea-executable-path-test-{}",
                rand::random::<u64>()
            ))
            .join("Odea.app");
        write_info_plist(&bundle, EXECUTABLE);
        assert_eq!(
            executable_path(&bundle).unwrap(),
            bundle.join("Contents/MacOS/Odea")
        );
        fs::remove_dir_all(bundle.parent().unwrap()).unwrap();
    }
}
