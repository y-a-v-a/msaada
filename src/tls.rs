// src/tls.rs
// TLS/SSL certificate loading and configuration

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use rustls_pemfile::{certs, private_key};
use std::fs::File;
use std::io::{self, BufReader};
use std::path::PathBuf;
use std::sync::Once;

/// TLS configuration. Each variant carries exactly the data it needs, so
/// invalid combinations are unrepresentable.
#[derive(Debug, Clone)]
pub enum TlsConfig {
    /// PEM certificate chain and private key loaded from files.
    Pem {
        cert_path: PathBuf,
        key_path: PathBuf,
    },
    /// Self-signed certificate for localhost, generated in memory at startup.
    SelfSigned,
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
                write!(
                    f,
                    "Private key is required (--ssl-key) when using --ssl-cert"
                )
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
    /// Load server configuration for rustls.
    pub fn load_server_config(&self) -> Result<ServerConfig, TlsError> {
        install_default_crypto_provider();
        match self {
            TlsConfig::Pem {
                cert_path,
                key_path,
            } => load_pem_config(cert_path, key_path),
            TlsConfig::SelfSigned => generate_self_signed_config(),
        }
    }
}

/// Load a PEM certificate chain and private key from files.
fn load_pem_config(cert_path: &PathBuf, key_path: &PathBuf) -> Result<ServerConfig, TlsError> {
    // Load certificate chain
    let cert_file = File::open(cert_path)?;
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
    let key_file = File::open(key_path)?;
    let mut key_reader = BufReader::new(key_file);

    let private_key = private_key(&mut key_reader)
        .map_err(|e| TlsError::InvalidPrivateKey(format!("Failed to parse private key: {}", e)))?
        .ok_or_else(|| TlsError::InvalidPrivateKey("No valid private key found".to_string()))?;

    // Create server configuration
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(cert_chain, private_key)?;

    Ok(config)
}

/// Generate an in-memory self-signed certificate for localhost.
/// The key never touches disk and the certificate lives for the process.
fn generate_self_signed_config() -> Result<ServerConfig, TlsError> {
    use rcgen::{Certificate, CertificateParams};

    // rcgen turns parseable IP strings into IP SANs and the rest into DNS SANs
    let mut params = CertificateParams::new(vec![
        "localhost".to_string(),
        "127.0.0.1".to_string(),
        "::1".to_string(),
    ]);
    params.alg = &rcgen::PKCS_ECDSA_P256_SHA256;

    let cert = Certificate::from_params(params).map_err(|e| {
        TlsError::ConfigError(format!("Failed to generate self-signed certificate: {}", e))
    })?;

    let cert_der = CertificateDer::from(cert.serialize_der().map_err(|e| {
        TlsError::InvalidCertificate(format!("Failed to serialize certificate: {}", e))
    })?);
    let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.serialize_private_key_der()));

    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert_der], key_der)?;

    Ok(config)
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
    self_signed: bool,
    cert: Option<&str>,
    key: Option<&str>,
) -> Result<Option<TlsConfig>, TlsError> {
    if self_signed {
        if cert.is_some() || key.is_some() {
            return Err(TlsError::ConfigError(
                "--ssl generates its own certificate; don't combine it with --ssl-cert/--ssl-key"
                    .to_string(),
            ));
        }
        return Ok(Some(TlsConfig::SelfSigned));
    }

    match (cert, key) {
        (Some(cert_path), Some(key_path)) => Ok(Some(TlsConfig::Pem {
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
        let result = validate_ssl_args(false, None, None);
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_validate_ssl_args_valid() {
        let result = validate_ssl_args(false, Some("cert.pem"), Some("key.pem"));
        assert!(result.is_ok());

        match result.unwrap().expect("config should be present") {
            TlsConfig::Pem {
                cert_path,
                key_path,
            } => {
                assert_eq!(cert_path, PathBuf::from("cert.pem"));
                assert_eq!(key_path, PathBuf::from("key.pem"));
            }
            other => panic!("expected Pem config, got {:?}", other),
        }
    }

    #[test]
    fn test_validate_ssl_args_missing_key() {
        let result = validate_ssl_args(false, Some("cert.pem"), None);
        assert!(matches!(result, Err(TlsError::MissingPrivateKey)));
    }

    #[test]
    fn test_validate_ssl_args_key_without_cert() {
        let result = validate_ssl_args(false, None, Some("key.pem"));
        assert!(matches!(result, Err(TlsError::ConfigError(_))));
    }

    #[test]
    fn test_validate_ssl_args_self_signed() {
        let result = validate_ssl_args(true, None, None);
        assert!(matches!(result, Ok(Some(TlsConfig::SelfSigned))));
    }

    #[test]
    fn test_validate_ssl_args_self_signed_conflicts_with_files() {
        let result = validate_ssl_args(true, Some("cert.pem"), Some("key.pem"));
        assert!(matches!(result, Err(TlsError::ConfigError(_))));

        let result = validate_ssl_args(true, Some("cert.pem"), None);
        assert!(matches!(result, Err(TlsError::ConfigError(_))));
    }

    #[test]
    fn test_self_signed_config_loads() {
        let config = TlsConfig::SelfSigned;
        assert!(config.load_server_config().is_ok());
    }

    #[test]
    fn test_load_server_config_missing_files() {
        let config = TlsConfig::Pem {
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
