// src/spa.rs
// Single Page Application support and URL processing helpers

use actix_files::NamedFile;
use actix_web::{HttpRequest, HttpResponse, Result};
use std::path::PathBuf;

/// Simple SPA fallback handler with URL processing based on configuration
pub async fn simple_spa_handler(
    req: HttpRequest,
    directory: PathBuf,
    clean_urls: bool,
    trailing_slash: bool,
) -> Result<HttpResponse> {
    let path = req.path();

    // Apply URL processing without rewrites
    let processed_path = if clean_urls {
        apply_clean_urls(path)
    } else {
        path.to_string()
    };
    let processed_path = apply_trailing_slash(&processed_path, trailing_slash);

    // For root path, always try to serve index.html
    if processed_path == "/" || processed_path.is_empty() {
        let index_path = directory.join("index.html");
        if index_path.exists() {
            match NamedFile::open(&index_path) {
                Ok(file) => {
                    let response = file.into_response(&req);
                    return Ok(response);
                }
                Err(_) => return Ok(HttpResponse::NotFound().finish()),
            }
        }
    }

    // For static assets (files with extensions), let the file handler deal with them
    // by returning 404, which will cause actix to try other routes
    if path.contains('.') && !should_use_spa_fallback(&processed_path) {
        return Ok(HttpResponse::NotFound().finish());
    }

    // For all other routes (client-side routing), fallback to index.html
    let index_path = directory.join("index.html");

    if index_path.exists() {
        match NamedFile::open(&index_path) {
            Ok(file) => {
                let response = file.into_response(&req);
                Ok(response)
            }
            Err(_) => Ok(HttpResponse::NotFound().finish()),
        }
    } else {
        Ok(HttpResponse::NotFound().body("index.html not found - required for SPA mode"))
    }
}

/// Utility function to check if a route should use SPA fallback
pub fn should_use_spa_fallback(path: &str) -> bool {
    // Don't use SPA fallback for:
    // - API routes
    // - Static assets (files with extensions)
    // - Special routes starting with underscore
    // - Root path (/)

    if path == "/" {
        return false;
    }

    if path.starts_with("/api/") || path.starts_with("/_") || path.contains('.') {
        return false;
    }

    true
}

/// Clean URLs handler - removes .html extension from URLs
pub fn apply_clean_urls(path: &str) -> String {
    if path.ends_with(".html") && path != "/index.html" {
        path[..path.len() - 5].to_string()
    } else {
        path.to_string()
    }
}

/// Add trailing slash if configured
pub fn apply_trailing_slash(path: &str, add_trailing_slash: bool) -> String {
    if add_trailing_slash && !path.ends_with('/') && !path.contains('.') {
        format!("{}/", path)
    } else if !add_trailing_slash && path.ends_with('/') && path != "/" {
        path[..path.len() - 1].to_string()
    } else {
        path.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_use_spa_fallback() {
        // Should use SPA fallback
        assert!(should_use_spa_fallback("/about"));
        assert!(should_use_spa_fallback("/user/profile"));
        assert!(should_use_spa_fallback("/settings/account"));

        // Should NOT use SPA fallback
        assert!(!should_use_spa_fallback("/"));
        assert!(!should_use_spa_fallback("/api/users"));
        assert!(!should_use_spa_fallback("/_health"));
        assert!(!should_use_spa_fallback("/style.css"));
        assert!(!should_use_spa_fallback("/images/logo.png"));
        assert!(!should_use_spa_fallback("/js/app.min.js"));
    }

    #[test]
    fn test_should_use_spa_fallback_edge_cases() {
        // Test various file extensions
        assert!(!should_use_spa_fallback("/script.js"));
        assert!(!should_use_spa_fallback("/document.pdf"));
        assert!(!should_use_spa_fallback("/font.woff2"));

        // Test API variations
        assert!(should_use_spa_fallback("/api")); // Just /api without trailing slash
        assert!(!should_use_spa_fallback("/api/v1/users"));
        assert!(should_use_spa_fallback("/application")); // Not /api/

        // Test underscore prefixed paths
        assert!(!should_use_spa_fallback("/_next/static/chunks/main.js"));
        assert!(should_use_spa_fallback("/admin/login")); // No underscore

        // Test root and empty paths
        assert!(!should_use_spa_fallback("/"));
        assert!(should_use_spa_fallback("")); // Empty string doesn't match any exclude rules
    }

    #[test]
    fn test_apply_clean_urls() {
        assert_eq!(apply_clean_urls("/about.html"), "/about");
        assert_eq!(apply_clean_urls("/contact.html"), "/contact");
        assert_eq!(apply_clean_urls("/index.html"), "/index.html"); // Keep root index.html
        assert_eq!(apply_clean_urls("/folder/index.html"), "/folder/index");
        assert_eq!(apply_clean_urls("/style.css"), "/style.css"); // Not HTML
        assert_eq!(apply_clean_urls("/about"), "/about"); // Already clean
        assert_eq!(apply_clean_urls("/my.page.html"), "/my.page"); // Multiple dots
        assert_eq!(apply_clean_urls("/"), "/");
        assert_eq!(apply_clean_urls(""), "");
    }

    #[test]
    fn test_apply_trailing_slash() {
        // Add trailing slash
        assert_eq!(apply_trailing_slash("/about", true), "/about/");
        assert_eq!(
            apply_trailing_slash("/user/profile", true),
            "/user/profile/"
        );
        assert_eq!(apply_trailing_slash("/", true), "/"); // Root unchanged
        assert_eq!(apply_trailing_slash("/style.css", true), "/style.css"); // Files unchanged

        // Remove trailing slash
        assert_eq!(apply_trailing_slash("/about/", false), "/about");
        assert_eq!(
            apply_trailing_slash("/user/profile/", false),
            "/user/profile"
        );
        assert_eq!(apply_trailing_slash("/", false), "/"); // Root unchanged
        assert_eq!(apply_trailing_slash("/about", false), "/about"); // No slash to remove
    }

    #[test]
    fn test_special_characters_in_paths() {
        assert!(should_use_spa_fallback("/café/menu"));
        assert!(should_use_spa_fallback("/résumé"));
        assert!(should_use_spa_fallback("/测试/页面"));
        assert!(should_use_spa_fallback("/user%20profile"));

        // These should still not use SPA fallback due to dot
        assert!(!should_use_spa_fallback("/café.html"));
        assert!(!should_use_spa_fallback("/测试.js"));
    }
}
