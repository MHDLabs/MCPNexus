use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::os::unix::fs::PermissionsExt;
use std::{fs, io, path::PathBuf};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub config_file: PathBuf,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub socket_file: PathBuf,
    pub firefox_socket_file: PathBuf,
}

impl AppPaths {
    pub fn discover() -> io::Result<Self> {
        let dirs = ProjectDirs::from("dev", "MHDLabs", "MCPNexus")
            .ok_or_else(|| io::Error::other("could not determine user directories"))?;
        let config_dir = dirs.config_dir().to_path_buf();
        let data_dir = dirs.data_dir().to_path_buf();
        let runtime_dir = dirs
            .runtime_dir()
            .map(PathBuf::from)
            .unwrap_or_else(|| dirs.cache_dir().to_path_buf());
        Ok(Self {
            config_file: config_dir.join("config.toml"),
            config_dir,
            log_dir: data_dir.join("logs"),
            data_dir,
            socket_file: runtime_dir.join("mcpnexus.sock"),
            firefox_socket_file: runtime_dir.join("firefox.sock"),
        })
    }

    pub fn ensure(&self) -> io::Result<()> {
        fs::create_dir_all(&self.config_dir)?;
        fs::create_dir_all(&self.data_dir)?;
        fs::create_dir_all(&self.log_dir)?;
        set_private_dir(&self.config_dir)?;
        set_private_dir(&self.data_dir)?;
        set_private_dir(&self.log_dir)?;
        if let Some(parent) = self.socket_file.parent() {
            fs::create_dir_all(parent)?;
            set_private_dir(parent)?;
        }
        if let Some(parent) = self.firefox_socket_file.parent() {
            fs::create_dir_all(parent)?;
            set_private_dir(parent)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SecurityMode {
    #[default]
    Restricted,
    Trusted,
}

impl SecurityMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Restricted => "restricted",
            Self::Trusted => "trusted",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SecurityConfig {
    pub mode: SecurityMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub log_level: String,
    pub request_timeout_seconds: u64,
    pub disabled_tools: Vec<String>,
    pub cloudflare: CloudflareConfig,
    pub security: SecurityConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudflareConfig {
    pub account_id: Option<String>,
    pub worker_name: String,
    pub endpoint: Option<String>,
    #[serde(alias = "auth_token")]
    pub relay_token: Option<String>,
    pub client_token: Option<String>,
}

impl Default for CloudflareConfig {
    fn default() -> Self {
        Self {
            account_id: None,
            worker_name: "mcpnexus".into(),
            endpoint: None,
            relay_token: None,
            client_token: None,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            log_level: "info".into(),
            request_timeout_seconds: 30,
            disabled_tools: Vec::new(),
            cloudflare: CloudflareConfig::default(),
            security: SecurityConfig::default(),
        }
    }
}

fn set_private_dir(path: &std::path::Path) -> io::Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

fn set_private_file(path: &std::path::Path) -> io::Result<()> {
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

impl AppConfig {
    pub fn load(paths: &AppPaths) -> io::Result<Self> {
        if !paths.config_file.exists() {
            let config = Self::default();
            config.save(paths)?;
            return Ok(config);
        }
        set_private_file(&paths.config_file)?;
        let source = fs::read_to_string(&paths.config_file)?;
        toml::from_str(&source).map_err(io::Error::other)
    }

    pub fn save(&self, paths: &AppPaths) -> io::Result<()> {
        paths.ensure()?;
        let serialized = toml::to_string_pretty(self).map_err(io::Error::other)?;
        let temp = paths.config_file.with_extension("toml.tmp");
        fs::write(&temp, serialized)?;
        set_private_file(&temp)?;
        fs::rename(temp, &paths.config_file)?;
        set_private_file(&paths.config_file)
    }

    pub fn masked_toml(&self) -> io::Result<String> {
        let mut safe = self.clone();
        if safe.cloudflare.relay_token.is_some() {
            safe.cloudflare.relay_token = Some("********".into());
        }
        if safe.cloudflare.client_token.is_some() {
            safe.cloudflare.client_token = Some("********".into());
        }
        toml::to_string_pretty(&safe).map_err(io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths {
            config_dir: dir.path().into(),
            config_file: dir.path().join("config.toml"),
            data_dir: dir.path().into(),
            log_dir: dir.path().join("logs"),
            socket_file: dir.path().join("mcpnexus.sock"),
            firefox_socket_file: dir.path().join("firefox.sock"),
        };
        AppConfig::default().save(&paths).unwrap();
        let loaded = AppConfig::load(&paths).unwrap();
        assert_eq!(loaded.log_level, "info");
        assert_eq!(loaded.request_timeout_seconds, 30);
    }

    #[cfg(unix)]
    #[test]
    fn config_and_state_directories_are_private() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths {
            config_dir: dir.path().join("config"),
            config_file: dir.path().join("config/config.toml"),
            data_dir: dir.path().join("data"),
            log_dir: dir.path().join("data/logs"),
            socket_file: dir.path().join("run/mcpnexus.sock"),
            firefox_socket_file: dir.path().join("run/firefox.sock"),
        };
        paths.ensure().unwrap();
        AppConfig::default().save(&paths).unwrap();
        assert_eq!(
            fs::metadata(&paths.config_dir)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        assert_eq!(
            fs::metadata(&paths.data_dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            fs::metadata(&paths.config_file)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }

    #[test]
    fn old_configs_default_to_restricted_remote_control() {
        let config: AppConfig = toml::from_str(
            r#"
                log_level = "info"
                request_timeout_seconds = 30
                disabled_tools = []
            "#,
        )
        .unwrap();
        assert_eq!(config.security.mode, SecurityMode::Restricted);
    }

    #[test]
    fn legacy_shared_token_migrates_to_daemon_relay_credential() {
        let config: AppConfig = toml::from_str(
            r#"
            [cloudflare]
            auth_token = "legacy-secret"
        "#,
        )
        .unwrap();
        assert_eq!(
            config.cloudflare.relay_token.as_deref(),
            Some("legacy-secret")
        );
        assert!(config.cloudflare.client_token.is_none());
    }

    #[test]
    fn config_display_masks_both_cloudflare_secrets() {
        let mut config = AppConfig::default();
        config.cloudflare.relay_token = Some("private-relay-token".into());
        config.cloudflare.client_token = Some("private-client-token".into());
        let shown = config.masked_toml().unwrap();
        assert!(!shown.contains("private-relay-token"));
        assert!(!shown.contains("private-client-token"));
        assert!(shown.contains("********"));
    }
}
