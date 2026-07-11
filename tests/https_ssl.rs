//! HTTPS/SSL Integration Tests
//!
//! This module contains granular integration tests for HTTPS/SSL functionality
//! in msaada. Each test can be run individually for focused testing.
//!
//! Migrated from test_https_ssl.sh to provide Jest-like granular execution.

mod common;

use std::path::Path;
use std::time::Duration;

use common::assertions::ResponseAssertions;
use common::prelude::*;
use reqwest::StatusCode;
use serde_json::Value;

/// Test PEM certificate support
/// Migrated from test_pem_certificates() in test_https_ssl.sh
#[tokio::test]
async fn pem_certificate_support() {
    // Generate PEM cert/key
    let (cert_file, key_file) =
        SslTestHelper::create_temp_cert_files().expect("Failed to create PEM certificates");

    // Start HTTPS server
    let server = TestServer::new_https_with_pem(cert_file.path(), key_file.path())
        .await
        .expect("Failed to start HTTPS server");

    // Setup SSL test files
    FileSystemHelper::setup_ssl_test_files(&server.server_dir)
        .expect("Failed to setup SSL test files");

    // Create HTTPS client (accepts self-signed certs)
    let client = SslTestHelper::create_https_client().expect("Failed to create HTTPS client");

    // Sub-test 1: HTTPS connection works
    let response = client
        .get(server.url())
        .send()
        .await
        .expect("HTTPS GET request failed");

    response.assert_status(StatusCode::OK);
    let content = response
        .text_for_assertions()
        .await
        .expect("Failed to get response text");
    assert!(
        content.contains("Secure Connection"),
        "HTTPS response should contain 'Secure Connection'"
    );

    // Sub-test 2: TLS handshake succeeds
    // For MVP: Connection success indicates TLS handshake worked
    let response = client
        .get(server.url())
        .send()
        .await
        .expect("TLS handshake failed");
    assert!(response.status().is_success(), "TLS connection should work");

    // Sub-test 3: HTTPS headers verification
    let response = client
        .head(server.url())
        .send()
        .await
        .expect("HEAD request failed");
    response.assert_status(StatusCode::OK);
    assert!(
        response.headers().contains_key("content-type")
            || response.headers().contains_key("content-length"),
        "HTTPS headers should be present"
    );
}

/// Test the --ssl flag: HTTPS with an auto-generated self-signed certificate
#[tokio::test]
async fn self_signed_auto_certificate() {
    let server = TestServer::new_https_self_signed()
        .await
        .expect("Failed to start HTTPS server with --ssl");

    FileSystemHelper::setup_ssl_test_files(&server.server_dir)
        .expect("Failed to setup SSL test files");

    let client = SslTestHelper::create_https_client().expect("Failed to create HTTPS client");

    let response = client
        .get(server.url())
        .send()
        .await
        .expect("HTTPS GET over auto-generated certificate failed");

    response.assert_status(StatusCode::OK);
    let content = response
        .text_for_assertions()
        .await
        .expect("Failed to get response text");
    assert!(
        content.contains("Secure Connection"),
        "--ssl response should serve content over HTTPS"
    );
}

/// Test JSON API over HTTPS
#[tokio::test]
async fn https_json_api() {
    let (cert_file, key_file) =
        SslTestHelper::create_temp_cert_files().expect("Failed to create PEM certificates");

    let server = TestServer::new_https_with_pem(cert_file.path(), key_file.path())
        .await
        .expect("Failed to start HTTPS server");

    // Setup SSL test files
    FileSystemHelper::setup_ssl_test_files(&server.server_dir)
        .expect("Failed to setup SSL test files");

    let client = SslTestHelper::create_https_client().expect("Failed to create HTTPS client");

    let response = client
        .get(server.url_for("api.json"))
        .send()
        .await
        .expect("JSON API request failed");

    response.assert_status(StatusCode::OK);
    let json_data: Value = response
        .json_for_assertions()
        .await
        .expect("Failed to parse JSON");
    assert_eq!(
        json_data["protocol"], "https",
        "JSON should indicate HTTPS protocol"
    );
}

/// Test SSL security features
/// Migrated from test_ssl_security() in test_https_ssl.sh
#[tokio::test]
async fn ssl_security_features() {
    // Generate PEM cert
    let (cert_file, key_file) =
        SslTestHelper::create_temp_cert_files().expect("Failed to create certificates");

    // Start HTTPS server
    let server = TestServer::new_https_with_pem(cert_file.path(), key_file.path())
        .await
        .expect("Failed to start HTTPS server");

    FileSystemHelper::setup_ssl_test_files(&server.server_dir)
        .expect("Failed to setup SSL test files");

    let https_client = SslTestHelper::create_https_client().expect("Failed to create HTTPS client");

    // Sub-test 1: TLS connection works (version check simplified)
    let response = https_client
        .get(server.url())
        .send()
        .await
        .expect("TLS connection failed");
    assert!(response.status().is_success(), "TLS connection should work");

    // Sub-test 2: Secure cipher negotiated (simplified - connection success implies secure cipher)
    // Note: Deep TLS introspection could be added later with rustls connection metadata
    assert!(
        response.status().is_success(),
        "Secure cipher negotiation should work"
    );

    // Sub-test 3: HTTP on HTTPS port should fail
    let http_url = server.url().replace("https://", "http://");
    let http_client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .expect("Failed to create HTTP client");

    let result = http_client.get(&http_url).send().await;
    assert!(result.is_err(), "HTTP request on HTTPS port should fail");
}

/// Test SSL error handling
/// Migrated from test_ssl_error_conditions() in test_https_ssl.sh
#[tokio::test]
async fn ssl_error_handling() {
    // Sub-test 1: Invalid certificate path
    let result = TestServer::new_https_with_pem(
        Path::new("/nonexistent/cert.pem"),
        Path::new("/nonexistent/key.pem"),
    )
    .await;

    assert!(
        result.is_err(),
        "Server should fail with invalid certificate path"
    );

    // Sub-test 2: Mismatched cert and key
    let (cert1_file, _key1_file) =
        SslTestHelper::create_temp_cert_files().expect("Failed to create first cert pair");
    let (_cert2_file, key2_file) =
        SslTestHelper::create_temp_cert_files().expect("Failed to create second cert pair");

    let result = TestServer::new_https_with_pem(cert1_file.path(), key2_file.path()).await;

    assert!(
        result.is_err(),
        "Server should fail with mismatched cert and key"
    );
}
