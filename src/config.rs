// src/config.rs
// Configuration: one optional serve.json (or a custom path via --config)

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Options read from serve.json. Unknown fields are ignored, so configs
/// written for Vercel's serve keep parsing (their extra features just
/// don't apply here).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Configuration {
    /// Directory to serve, relative to the served directory
    #[serde(default)]
    pub public: Option<String>,

    /// Serve /about from about.html
    #[serde(default)]
    pub clean_urls: bool,

    /// Add (true) or strip (false) trailing slashes in SPA mode
    #[serde(default)]
    pub trailing_slash: bool,

    /// SPA mode: serve index.html for unknown routes (same as --single)
    #[serde(default)]
    pub render_single: bool,

    /// Follow symbolic links (same as --symlinks)
    #[serde(default)]
    pub symlinks: bool,

    /// Use ETag caching headers (Last-Modified when false)
    #[serde(default = "default_etag")]
    pub etag: bool,
}

fn default_etag() -> bool {
    true
}

impl Default for Configuration {
    fn default() -> Self {
        Configuration {
            public: None,
            clean_urls: false,
            trailing_slash: false,
            render_single: false,
            symlinks: false,
            etag: default_etag(),
        }
    }
}

#[derive(Debug)]
pub enum ConfigError {
    FileNotFound(String),
    ParseError(String),
    ValidationError(String),
    IoError(std::io::Error),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::FileNotFound(path) => write!(f, "Configuration file not found: {}", path),
            ConfigError::ParseError(msg) => write!(f, "Failed to parse configuration: {}", msg),
            ConfigError::ValidationError(msg) => {
                write!(f, "Configuration validation failed: {}", msg)
            }
            ConfigError::IoError(err) => write!(f, "IO error: {}", err),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<std::io::Error> for ConfigError {
    fn from(err: std::io::Error) -> Self {
        ConfigError::IoError(err)
    }
}

pub struct ConfigLoader {
    serve_dir: PathBuf,
}

impl ConfigLoader {
    pub fn new(serve_dir: PathBuf) -> Self {
        Self { serve_dir }
    }

    /// Load configuration from a custom path (must exist) or from an
    /// optional serve.json in the served directory. Both are parsed in
    /// serve.json format.
    pub fn load_configuration(
        &self,
        custom_config_path: Option<&str>,
    ) -> Result<Configuration, ConfigError> {
        let config_path = match custom_config_path {
            Some(custom) => {
                let path = PathBuf::from(custom);
                if !path.exists() {
                    return Err(ConfigError::FileNotFound(
                        path.to_string_lossy().to_string(),
                    ));
                }
                Some(path)
            }
            None => {
                let path = self.serve_dir.join("serve.json");
                path.exists().then_some(path)
            }
        };

        let mut config = match config_path {
            Some(path) => {
                let contents = fs::read_to_string(&path)?;
                log::info!("Loading configuration from: {}", path.display());
                serde_json::from_str(&contents)
                    .map_err(|e| ConfigError::ParseError(format!("{}: {}", path.display(), e)))?
            }
            None => Configuration::default(),
        };

        // Resolve the public directory path relative to the served directory
        if let Some(ref public_dir) = config.public {
            let public_path = if Path::new(public_dir).is_absolute() {
                PathBuf::from(public_dir)
            } else {
                self.serve_dir.join(public_dir)
            };

            if !public_path.exists() {
                return Err(ConfigError::ValidationError(format!(
                    "Public directory does not exist: {}",
                    public_path.display()
                )));
            }

            config.public = Some(public_path.to_string_lossy().to_string());
        }

        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_default_configuration() {
        let config = Configuration::default();
        assert!(config.public.is_none());
        assert!(!config.clean_urls);
        assert!(!config.trailing_slash);
        assert!(!config.render_single);
        assert!(!config.symlinks);
        assert!(config.etag);
    }

    #[test]
    fn test_load_serve_json() {
        let temp_dir = TempDir::new().unwrap();
        let serve_dir = temp_dir.path().to_path_buf();

        let public_dir = serve_dir.join("public");
        fs::create_dir_all(&public_dir).unwrap();

        let config_content = r#"{
            "public": "public/",
            "cleanUrls": true
        }"#;

        fs::write(serve_dir.join("serve.json"), config_content).unwrap();

        let loader = ConfigLoader::new(serve_dir);
        let config = loader.load_configuration(None).unwrap();

        assert!(config.public.is_some());
        assert!(config.clean_urls);
    }

    #[test]
    fn test_load_nonexistent_config_uses_defaults() {
        let temp_dir = TempDir::new().unwrap();
        let loader = ConfigLoader::new(temp_dir.path().to_path_buf());
        let config = loader.load_configuration(None).unwrap();

        assert!(!config.clean_urls);
        assert!(config.etag);
    }

    #[test]
    fn test_now_json_and_package_json_are_ignored() {
        let temp_dir = TempDir::new().unwrap();
        let serve_dir = temp_dir.path().to_path_buf();

        fs::write(
            serve_dir.join("now.json"),
            r#"{"now": {"static": {"cleanUrls": true}}}"#,
        )
        .unwrap();
        fs::write(
            serve_dir.join("package.json"),
            r#"{"static": {"cleanUrls": true}}"#,
        )
        .unwrap();

        let loader = ConfigLoader::new(serve_dir);
        let config = loader.load_configuration(None).unwrap();

        // Legacy config files no longer participate; defaults apply
        assert!(!config.clean_urls);
    }

    #[test]
    fn test_custom_config_file_not_found() {
        let temp_dir = TempDir::new().unwrap();
        let loader = ConfigLoader::new(temp_dir.path().to_path_buf());
        let result = loader.load_configuration(Some("nonexistent.json"));

        assert!(matches!(result, Err(ConfigError::FileNotFound(_))));
    }

    #[test]
    fn test_custom_config_path_parses_serve_json_format() {
        let temp_dir = TempDir::new().unwrap();
        let serve_dir = temp_dir.path().to_path_buf();

        let custom = serve_dir.join("my-config.json");
        fs::write(&custom, r#"{"cleanUrls": true, "etag": false}"#).unwrap();

        let loader = ConfigLoader::new(serve_dir);
        let config = loader
            .load_configuration(Some(custom.to_str().unwrap()))
            .unwrap();

        assert!(config.clean_urls);
        assert!(!config.etag);
    }

    #[test]
    fn test_invalid_json() {
        let temp_dir = TempDir::new().unwrap();
        let serve_dir = temp_dir.path().to_path_buf();

        fs::write(serve_dir.join("serve.json"), "{ invalid json }").unwrap();

        let loader = ConfigLoader::new(serve_dir);
        let result = loader.load_configuration(None);

        assert!(matches!(result, Err(ConfigError::ParseError(_))));
    }

    #[test]
    fn test_unknown_fields_are_ignored() {
        let temp_dir = TempDir::new().unwrap();
        let serve_dir = temp_dir.path().to_path_buf();

        // Fields from Vercel's serve (rewrites, headers, ...) parse but do nothing
        let config_content = r#"{
            "cleanUrls": true,
            "rewrites": [{"source": "/api/(.*)", "destination": "/api.html"}],
            "redirects": [{"source": "/old", "destination": "/new", "type": 301}],
            "headers": [{"source": "**", "headers": [{"key": "X", "value": "y"}]}],
            "directoryListing": false,
            "unlisted": ["*.log"]
        }"#;

        fs::write(serve_dir.join("serve.json"), config_content).unwrap();

        let loader = ConfigLoader::new(serve_dir);
        let config = loader.load_configuration(None).unwrap();

        assert!(config.clean_urls);
    }

    #[test]
    fn test_validation_nonexistent_public_directory() {
        let temp_dir = TempDir::new().unwrap();
        let serve_dir = temp_dir.path().to_path_buf();

        fs::write(
            serve_dir.join("serve.json"),
            r#"{"public": "nonexistent-dir"}"#,
        )
        .unwrap();

        let loader = ConfigLoader::new(serve_dir);
        let result = loader.load_configuration(None);

        assert!(matches!(result, Err(ConfigError::ValidationError(_))));
    }

    #[test]
    fn test_absolute_path_public_directory() {
        let temp_dir = TempDir::new().unwrap();
        let serve_dir = temp_dir.path().to_path_buf();

        let abs_public_dir = temp_dir.path().join("absolute_public");
        fs::create_dir_all(&abs_public_dir).unwrap();

        let config_content = format!(r#"{{"public": "{}"}}"#, abs_public_dir.to_string_lossy());

        fs::write(serve_dir.join("serve.json"), config_content).unwrap();

        let loader = ConfigLoader::new(serve_dir);
        let config = loader.load_configuration(None).unwrap();

        assert!(config.public.unwrap().contains("absolute_public"));
    }

    #[test]
    fn test_all_supported_options() {
        let temp_dir = TempDir::new().unwrap();
        let serve_dir = temp_dir.path().to_path_buf();

        let public_dir = serve_dir.join("dist");
        fs::create_dir_all(&public_dir).unwrap();

        let config_content = r#"{
            "public": "dist",
            "cleanUrls": true,
            "trailingSlash": true,
            "renderSingle": true,
            "symlinks": true,
            "etag": false
        }"#;

        fs::write(serve_dir.join("serve.json"), config_content).unwrap();

        let loader = ConfigLoader::new(serve_dir);
        let config = loader.load_configuration(None).unwrap();

        assert!(config.public.is_some());
        assert!(config.clean_urls);
        assert!(config.trailing_slash);
        assert!(config.render_single);
        assert!(config.symlinks);
        assert!(!config.etag);
    }
}
