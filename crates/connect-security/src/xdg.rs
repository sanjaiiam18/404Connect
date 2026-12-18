use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::SecurityError;

const APP_DIR_NAME: &str = "404-connect";

/// XDG-compliant directory layout for 404 Connect configuration, data, cache, and runtime files.
#[derive(Debug, Clone)]
pub struct XdgPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub runtime_dir: PathBuf,
}

impl XdgPaths {
    /// Resolve paths from XDG environment variables (`XDG_CONFIG_HOME`, `XDG_DATA_HOME`,
    /// `XDG_CACHE_HOME`, `XDG_RUNTIME_DIR`) with standard `$HOME` fallbacks.
    pub fn resolve() -> Result<Self, SecurityError> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| SecurityError::XdgResolution("HOME is not set".into()))?;

        let config_base = env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));

        let data_base = env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));

        let cache_base = env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"));

        let runtime_base = env::var_os("XDG_RUNTIME_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir);

        Ok(Self {
            config_dir: config_base.join(APP_DIR_NAME),
            data_dir: data_base.join(APP_DIR_NAME),
            cache_dir: cache_base.join(APP_DIR_NAME),
            runtime_dir: runtime_base.join(APP_DIR_NAME),
        })
    }

    /// Create an isolated directory layout rooted under `root` (for testing / multi-instance mode).
    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref();
        Self {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
            runtime_dir: root.join("runtime"),
        }
    }

    /// Ensure all directories exist with restrictive owner-only permissions (`0700`) for data/config.
    pub fn ensure_dirs(&self) -> Result<(), SecurityError> {
        for (dir, mode) in [
            (&self.config_dir, 0o700),
            (&self.data_dir, 0o700),
            (&self.cache_dir, 0o750),
            (&self.runtime_dir, 0o700),
        ] {
            fs::create_dir_all(dir).map_err(|e| SecurityError::Io {
                path: dir.display().to_string(),
                source: e,
            })?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let perms = fs::Permissions::from_mode(mode);
                fs::set_permissions(dir, perms).map_err(|e| SecurityError::Io {
                    path: dir.display().to_string(),
                    source: e,
                })?;
            }
        }
        Ok(())
    }

    pub fn identity_metadata_path(&self) -> PathBuf {
        self.data_dir.join("identity.json")
    }

    pub fn cert_path(&self) -> PathBuf {
        self.data_dir.join("device.crt")
    }

    pub fn key_path(&self) -> PathBuf {
        self.data_dir.join("device.key")
    }

    pub fn trust_db_path(&self) -> PathBuf {
        self.data_dir.join("trust.db")
    }

    pub fn sync_db_path(&self) -> PathBuf {
        self.data_dir.join("sync.db")
    }

    pub fn default_download_dir(&self) -> PathBuf {
        if let Some(dl) = env::var_os("XDG_DOWNLOAD_DIR").filter(|v| !v.is_empty()) {
            return PathBuf::from(dl).join("404Connect");
        }
        if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
            let dl = PathBuf::from(&home).join("Downloads");
            if dl.exists() {
                return dl.join("404Connect");
            }
        }
        self.data_dir.join("downloads")
    }

    pub fn config_file_path(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }
}
