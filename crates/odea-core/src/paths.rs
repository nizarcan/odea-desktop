//! Where Odea keeps its files.
//!
//! Configuration, durable non-secret state, and disposable caches live in the
//! platform's conventional directories. Credentials use the platform store.

use std::path::PathBuf;

use directories::ProjectDirs;

#[derive(Clone, Debug)]
pub struct AppDirs {
    pub config: PathBuf,
    pub state: PathBuf,
    pub cache: PathBuf,
}

impl AppDirs {
    pub fn discover() -> Self {
        Self::for_name("odea")
    }

    fn for_name(name: &str) -> Self {
        let project = ProjectDirs::from("io.github", "nizarcan", name);
        match project {
            Some(project) => Self {
                config: project.config_dir().to_path_buf(),
                state: project
                    .state_dir()
                    .map(|path| path.to_path_buf())
                    .unwrap_or_else(|| project.data_local_dir().to_path_buf()),
                cache: project.cache_dir().to_path_buf(),
            },
            None => {
                let fallback = std::env::current_dir().unwrap_or_default();
                Self {
                    config: fallback.join(format!("{name}-config")),
                    state: fallback.join(format!("{name}-state")),
                    cache: fallback.join(format!("{name}-cache")),
                }
            }
        }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    pub fn session_file(&self) -> PathBuf {
        self.state.join("session.json")
    }

    /// The log of the current run, replaced at every start.
    pub fn log_file(&self) -> PathBuf {
        self.state.join("odea.log")
    }

    /// Where a panic is recorded before the process dies of it.
    pub fn panic_log(&self) -> PathBuf {
        self.state.join("panic.log")
    }

    /// Optional proxy password, owner-only, never written to settings.json.
    pub fn proxy_secret_file(&self) -> PathBuf {
        self.state.join("proxy_password")
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for dir in [&self.config, &self.state, &self.cache] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directories_and_log_use_the_odea_identity() {
        let dirs = AppDirs::discover();
        let named = AppDirs::for_name("odea");
        assert_eq!(dirs.config, named.config);
        assert_eq!(dirs.state, named.state);
        assert_eq!(dirs.cache, named.cache);
        assert_eq!(dirs.log_file().file_name().unwrap(), "odea.log");
        assert!(dirs.config.to_string_lossy().contains("odea"));
        assert!(dirs.state.to_string_lossy().contains("odea"));
        assert!(dirs.cache.to_string_lossy().contains("odea"));
        let other = AppDirs::for_name("otherplayer");
        assert_ne!(dirs.config, other.config);
        assert_ne!(dirs.state, other.state);
        assert_ne!(dirs.cache, other.cache);
    }
}
