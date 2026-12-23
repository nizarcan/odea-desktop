//! Omarchy theme setup.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn read_small(path: &Path) -> io::Result<String> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(64 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 64 * 1024 {
        return Err(io::Error::other("Omarchy theme file exceeds 64 KiB"));
    }
    String::from_utf8(bytes).map_err(io::Error::other)
}

#[derive(Clone)]
pub(super) struct Setup {
    assets: PathBuf,
    home: PathBuf,
}

impl Setup {
    pub(super) fn discover() -> Option<Self> {
        let executable = std::env::current_exe().ok()?;
        Some(Self {
            assets: executable.parent()?.parent()?.join("share/odea/omarchy"),
            home: directories::BaseDirs::new()?.home_dir().to_path_buf(),
        })
    }

    pub(super) fn available(&self) -> bool {
        self.assets.is_dir()
            && self.home.join(".config/omarchy").is_dir()
            && self
                .home
                .join(".local/state/omarchy/current/theme")
                .is_dir()
    }

    pub(super) fn install(&self, themes: &Path) -> io::Result<()> {
        let config = self.home.join(".config/omarchy");
        let current = self.home.join(".local/state/omarchy/current/theme");
        // Only an installed package on a configured Omarchy desktop opts in.
        // Cargo builds, portable binaries and other desktops do nothing.
        if !self.available() {
            return Ok(());
        }
        let template = read_small(&self.assets.join("odea.json.tpl"))?;
        let hook = read_small(&self.assets.join("odea-theme"))?;
        let hook_path = config.join("hooks/theme-set.d/odea-theme");
        let template_path = config.join("themed/odea.json.tpl");
        create_only(&template_path, template.as_bytes(), 0o644)?;
        create_only(&hook_path, hook.as_bytes(), 0o755)?;

        let destination = themes.join("omarchy.json");
        if fs::symlink_metadata(&destination).is_ok() {
            return Ok(());
        }
        // Seed the current palette without reapplying the desktop theme.
        // Future changes use Omarchy's own template renderer and installed hook.
        let rendered = current.join("odea.json");
        let palette = if rendered.is_file() {
            read_small(&rendered)?
        } else {
            let output = Command::new("omarchy-theme-color")
                .arg("--file")
                .arg(current.join("colors.toml"))
                .arg("--all")
                .stdin(Stdio::null())
                .output()?;
            if !output.status.success() || output.stdout.len() > 64 * 1024 {
                return Err(io::Error::other(
                    "Omarchy's current colors could not be read",
                ));
            }
            let colors = std::str::from_utf8(&output.stdout).map_err(io::Error::other)?;
            render_seed(&read_small(&template_path)?, colors)?
        };
        super::custom::parse_palette(&palette).map_err(io::Error::other)?;
        create_only(&destination, palette.as_bytes(), 0o644)
    }
}

fn create_only(destination: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let parent = destination
        .parent()
        .ok_or_else(|| io::Error::other("missing parent"))?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".odea-setup-{:016x}", rand::random::<u64>()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&temporary)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        match fs::hard_link(&temporary, destination) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            result => result,
        }
    })();
    let _ = fs::remove_file(temporary);
    result
}

/// Resolve the color placeholders used by our shipped JSON template for its
/// first use. Omarchy itself remains responsible for later theme changes.
fn render_seed(template: &str, colors: &str) -> io::Result<String> {
    let colors: BTreeMap<_, _> = colors
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect();
    let mut output = String::new();
    let mut rest = template;
    while let Some((before, token)) = rest.split_once("{{") {
        output.push_str(before);
        let (token, after) = token
            .split_once("}}")
            .ok_or_else(|| io::Error::other("incomplete palette placeholder"))?;
        let words: Vec<_> = token.split_whitespace().collect();
        let get = |key: &str| {
            colors
                .get(key)
                .copied()
                .ok_or_else(|| io::Error::other("missing Omarchy color"))
        };
        match words.as_slice() {
            [key] => output.push_str(get(key)?),
            ["mix", from, to, percent] => {
                let percent: u32 = percent
                    .strip_suffix('%')
                    .and_then(|p| p.parse().ok())
                    .filter(|p| *p <= 100)
                    .ok_or_else(|| io::Error::other("unsupported palette mix"))?;
                let rgb = |value: &str| -> io::Result<u32> {
                    let hex = value
                        .strip_prefix('#')
                        .filter(|s| s.len() == 6)
                        .ok_or_else(|| io::Error::other("expected an RGB color"))?;
                    u32::from_str_radix(hex, 16).map_err(io::Error::other)
                };
                let (from, to) = (rgb(get(from)?)?, rgb(get(to)?)?);
                output.push('#');
                for shift in [16, 8, 0] {
                    let value = (((from >> shift) & 255) * (100 - percent)
                        + ((to >> shift) & 255) * percent
                        + 50)
                        / 100;
                    output.push_str(&format!("{value:02x}"));
                }
            }
            _ => return Err(io::Error::other("unsupported palette placeholder")),
        }
        rest = after;
    }
    output.push_str(rest);
    super::custom::parse_palette(&output).map_err(io::Error::other)?;
    Ok(output)
}

pub(super) struct ThemeWatch {
    _watcher: notify::RecommendedWatcher,
    changed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl ThemeWatch {
    pub(super) fn start(local: &Path, setup: Option<&Setup>, wake: crate::Waker) -> Option<Self> {
        use notify::{RecursiveMode, Watcher};
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        let changed = Arc::new(AtomicBool::new(false));
        let dirty = changed.clone();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if event
                    .is_ok_and(|e| e.kind.is_create() || e.kind.is_modify() || e.kind.is_remove())
                    && !dirty.swap(true, Ordering::AcqRel)
                {
                    wake();
                }
            })
            .ok()?;
        watcher.watch(local, RecursiveMode::NonRecursive).ok()?;
        if let Some(setup) = setup.filter(|s| s.available()) {
            watcher
                .watch(
                    &setup.home.join(".local/state/omarchy/current"),
                    RecursiveMode::Recursive,
                )
                .ok()?;
        }
        Some(Self {
            _watcher: watcher,
            changed,
        })
    }

    pub(super) fn take_changed(&self) -> bool {
        self.changed
            .swap(false, std::sync::atomic::Ordering::AcqRel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("odea omarchy setup {}", rand::random::<u64>()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn setup_creates_odea_files_without_touching_other_hooks() {
        let root = Scratch::new();
        let assets = root.0.join("package/share/odea/omarchy");
        let home = root.0.join("user");
        let config = home.join(".config/omarchy");
        let hooks = config.join("hooks/theme-set.d");
        let current = home.join(".local/state/omarchy/current/theme");
        let themes = home.join(".config/odea/themes");
        for path in [&assets, &hooks, &current] {
            fs::create_dir_all(path).unwrap();
        }
        let hook = "#!/bin/sh\necho odea\n";
        let template = r#"{"base":"dark","colors":{}}"#;
        fs::write(assets.join("odea-theme"), hook).unwrap();
        fs::write(assets.join("odea.json.tpl"), template).unwrap();
        fs::write(current.join("odea.json"), template).unwrap();
        let other_hook = hooks.join("other-theme");
        fs::write(&other_hook, "user hook").unwrap();

        let setup = Setup {
            assets,
            home: home.clone(),
        };
        setup.install(&themes).unwrap();

        let hook_path = hooks.join("odea-theme");
        let template_path = config.join("themed/odea.json.tpl");
        assert_eq!(fs::read_to_string(&hook_path).unwrap(), hook);
        assert_ne!(
            fs::metadata(&hook_path).unwrap().permissions().mode() & 0o100,
            0
        );
        assert_eq!(fs::read_to_string(&template_path).unwrap(), template);
        assert!(themes.join("omarchy.json").is_file());
        assert_eq!(fs::read_to_string(&other_hook).unwrap(), "user hook");

        fs::write(&hook_path, "edited hook").unwrap();
        setup.install(&themes).unwrap();
        assert_eq!(fs::read_to_string(&hook_path).unwrap(), "edited hook");
    }
}
