// src/tls.rs
// TLS/SSL certificate loading and configuration

use rustls::pki_types::CertificateDer;
use rustls::ServerConfig;
use rustls_pemfile::{certs, private_key};
use std::fs::File;
use std::io::{self, BufReader};
use std::path::PathBuf;
use std::sync::Once;

/// TLS configuration: a PEM certificate chain plus its private key.
/// Both paths are required, which the type itself guarantees.
#[derive(Debug, Clone)]
pub struct TlsConfig {
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
}

#[derive(Debug)]
pub enum TlsError {
    IoError(io::Error),
    InvalidCertificate(String),
    InvalidPrivateKey(String),
    MissingPrivateKey,
    ConfigError(String),
}

impl std::fmt::Display for TlsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TlsError::IoError(e) => write!(f, "IO error: {}", e),
            TlsError::InvalidCertificate(msg) => write!(f, "Invalid certificate: {}", msg),
            TlsError::InvalidPrivateKey(msg) => write!(f, "Invalid private key: {}", msg),
            TlsError::MissingPrivateKey => {
                write!(f, "Private key is required (--ssl-key) when using --ssl-cert")
            }
            TlsError::ConfigError(msg) => write!(f, "TLS configuration error: {}", msg),
        }
    }
}

impl std::error::Error for TlsError {}

impl From<io::Error> for TlsError {
    fn from(err: io::Error) -> Self {
        TlsError::IoError(err)
    }
}

impl From<rustls::Error> for TlsError {
    fn from(err: rustls::Error) -> Self {
        TlsError::ConfigError(format!("Rustls error: {}", err))
    }
}

impl TlsConfig {
    /// Load server configuration for rustls from the PEM files.
    pub fn load_server_config(&self) -> Result<ServerConfig, TlsError> {
        install_default_crypto_provider();

        // Load certificate chain
        let cert_file = File::open(&self.cert_path)?;
        let mut cert_reader = BufReader::new(cert_file);
        let cert_chain: Vec<CertificateDer<'static>> = certs(&mut cert_reader)
            .collect::<io::Result<Vec<_>>>()
            .map_err(|e| {
                TlsError::InvalidCertificate(format!("Failed to parse certificates: {}", e))
            })?;

        if cert_chain.is_empty() {
            return Err(TlsError::InvalidCertificate(
                "No certificates found in file".to_string(),
            ));
        }

        // Load private key (private_key() tries PKCS8, PKCS1, and SEC1 formats)
        let key_file = File::open(&self.key_path)?;
        let mut key_reader = BufReader::new(key_file);

        let private_key = private_key(&mut key_reader)
            .map_err(|e| {
                TlsError::InvalidPrivateKey(format!("Failed to parse private key: {}", e))
            })?
            .ok_or_else(|| TlsError::InvalidPrivateKey("No valid private key found".to_string()))?;

        // Create server configuration
        let config = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(cert_chain, private_key)?;

        Ok(config)
    }
}

/// Install the ring-based default CryptoProvider exactly once per process.
fn install_default_crypto_provider() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Utility function to validate SSL certificate arguments
pub fn validate_ssl_args(
    cert: Option<&str>,
    key: Option<&str>,
) -> Result<Option<TlsConfig>, TlsError> {
    match (cert, key) {
        (Some(cert_path), Some(key_path)) => Ok(Some(TlsConfig {
            cert_path: PathBuf::from(cert_path),
            key_path: PathBuf::from(key_path),
        })),
        (Some(_), None) => Err(TlsError::MissingPrivateKey),
        (None, Some(_)) => Err(TlsError::ConfigError(
            "SSL key provided without certificate".to_string(),
        )),
        (None, None) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_ssl_args_none() {
        let result = validate_ssl_args(None, None);
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_validate_ssl_args_valid() {
        let result = validate_ssl_args(Some("cert.pem"), Some("key.pem"));
        assert!(result.is_ok());

        let config = result.unwrap().expect("config should be present");
        assert_eq!(config.cert_path, PathBuf::from("cert.pem"));
        assert_eq!(config.key_path, PathBuf::from("key.pem"));
    }

    #[test]
    fn test_validate_ssl_args_missing_key() {
        let result = validate_ssl_args(Some("cert.pem"), None);
        assert!(matches!(result, Err(TlsError::MissingPrivateKey)));
    }

    #[test]
    fn test_validate_ssl_args_key_without_cert() {
        let result = validate_ssl_args(None, Some("key.pem"));
        assert!(matches!(result, Err(TlsError::ConfigError(_))));
    }

    #[test]
    fn test_load_server_config_missing_files() {
        let config = TlsConfig {
            cert_path: PathBuf::from("/nonexistent/cert.pem"),
            key_path: PathBuf::from("/nonexistent/key.pem"),
        };
        assert!(matches!(
            config.load_server_config(),
            Err(TlsError::IoError(_))
        ));
    }

    #[test]
    fn test_error_display_formatting() {
        let io_error = TlsError::IoError(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "file not found",
        ));
        assert!(io_error.to_string().contains("IO error"));

        let cert_error = TlsError::InvalidCertificate("bad cert".to_string());
        assert_eq!(cert_error.to_string(), "Invalid certificate: bad cert");

        let key_error = TlsError::InvalidPrivateKey("bad key".to_string());
        assert_eq!(key_error.to_string(), "Invalid private key: bad key");

        let missing_key = TlsError::MissingPrivateKey;
        assert!(missing_key.to_string().contains("--ssl-key"));

        let config_error = TlsError::ConfigError("config issue".to_string());
        assert_eq!(
            config_error.to_string(),
            "TLS configuration error: config issue"
        );
    }
}
