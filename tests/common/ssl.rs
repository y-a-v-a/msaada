//! SSL/TLS testing utilities
//!
//! This module provides utilities for generating test certificates and
//! configuring HTTPS clients for testing SSL functionality.
#![allow(dead_code)] // SSL helpers are only compiled into HTTPS-oriented integration suites.

use std::time::Duration;

use reqwest::Client;
use tempfile::NamedTempFile;

/// SSL/TLS testing utilities
pub struct SslTestHelper;

impl SslTestHelper {
    /// Generate a self-signed certificate for testing
    pub fn generate_test_certificate() -> Result<(String, String), Box<dyn std::error::Error>> {
        use rcgen::{Certificate, CertificateParams};

        let mut params = CertificateParams::new(vec!["localhost".to_string()]);
        params.alg = &rcgen::PKCS_ECDSA_P256_SHA256;

        let cert = Certificate::from_params(params)?;
        let cert_pem = cert.serialize_pem()?;
        let key_pem = cert.serialize_private_key_pem();

        Ok((cert_pem, key_pem))
    }

    /// Create temporary certificate files for testing
    pub fn create_temp_cert_files(
    ) -> Result<(NamedTempFile, NamedTempFile), Box<dyn std::error::Error>> {
        let (cert_pem, key_pem) = Self::generate_test_certificate()?;

        let mut cert_file = NamedTempFile::new()?;
        std::io::Write::write_all(&mut cert_file, cert_pem.as_bytes())?;

        let mut key_file = NamedTempFile::new()?;
        std::io::Write::write_all(&mut key_file, key_pem.as_bytes())?;

        Ok((cert_file, key_file))
    }

    /// Create HTTPS client that accepts self-signed certificates
    pub fn create_https_client() -> Result<Client, Box<dyn std::error::Error>> {
        let client = Client::builder()
            .no_proxy()
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(30))
            .build()?;

        Ok(client)
    }

}
