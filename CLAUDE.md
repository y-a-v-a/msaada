# MSAADA - Rust Project Guidelines

> "Msaada" is Swahili for "service/servant" - A slick, simple HTTP server for local development

## Build & Test Commands

- Build: `cargo build`
- Run: `cargo run -- --port <PORT> --dir <DIRECTORY>`
- Run with HTTPS (zero setup): `cargo run -- --port <PORT> --dir <DIRECTORY> --ssl`
- Run with HTTPS (own cert): `cargo run -- --port <PORT> --dir <DIRECTORY> --ssl-cert <CERT> --ssl-key <KEY>`
- Run with config: `cargo run -- --port <PORT> --dir <DIRECTORY> --config serve.json`
- Run SPA mode: `cargo run -- --port <PORT> --dir <DIRECTORY> --single`
- Release build: `cargo build --release`
- Package for distribution: `./package.sh`
- Test: `cargo test` (unit + integration)
- Test single suite: `cargo test --test <SUITE>` (http_server, post_requests, https_ssl, config, advanced_features, network_ports, traversal_defense)
- Test single test: `cargo test <TEST_NAME>`
- Check only: `cargo check`
- Format code: `cargo fmt`
- Lint: `cargo clippy`
- Update dependencies: `cargo update`

## Code Style Guidelines

- **Imports**: Group std imports first, then external crates, then local modules
- **Formatting**: Use rustfmt (run `cargo fmt` before commits)
- **Error Handling**: Use Result/Option types with pattern matching; avoid unwrap() in production code
- **Naming Conventions**:
  - snake_case for functions, variables, modules
  - CamelCase for types, traits, enums
  - SCREAMING_CASE for constants
- **Documentation**: Document public APIs with /// comments
- **Type Safety**: Use Rust's strong type system; avoid `as` casts when possible; encode invariants in types (see `TlsConfig`)
- **Logging**: Use the structured logger module; the `log` crate facade routes through it

## Module Architecture

### Core Modules

- **`main.rs`** - Application entry point, CLI parsing, routing, middleware, file serving
- **`config.rs`** - Optional serve.json configuration parsing
- **`logger.rs`** - Structured logging with colors and timestamps; single output sink (also registered as the `log` crate facade)
- **`network.rs`** - Port availability checking, auto-switching, network IP detection
- **`spa.rs`** - Single Page Application fallback utilities
- **`tls.rs`** - PEM certificate loading and in-memory self-signed certificate generation

### Template Files

- **`index_template.html`** - Template for generated HTML file
- **`style_template.css`** - Template for generated CSS file
- **`main_template.js`** - Template for generated JavaScript file

## Feature Set

### Core Features

- HTTP/HTTPS server with Actix-web
- Static file serving with path-traversal and dotfile protection
- Clean URLs (`/about` -> `about.html`) via serve.json
- SPA mode (`--single` or `renderSingle`)
- Opt-in POST echo endpoint (`--echo-post`) with JSON/form/multipart/text/binary support and a size cap (`--max-post-size`, default 4 MiB)
- Template file initialization (`--init`)

### HTTPS

- `--ssl`: self-signed ECDSA P-256 certificate for localhost/127.0.0.1/::1, generated in memory at startup (rcgen); nothing written to disk
- `--ssl-cert` + `--ssl-key`: PEM certificate chain and private key from files
- The two are mutually exclusive; `TlsConfig` is an enum so invalid combinations don't typecheck

### Networking & Middleware

- CORS support (`--cors`)
- Gzip compression by default (`--no-compression` to disable)
- Port availability checking with automatic port switching (`--no-port-switching` to force)
- Network interface detection: the LAN URL is printed for testing from other devices
- ETag or Last-Modified caching headers (`--no-etag`)
- Symlink following (`--symlinks`)

### Logging

- One output sink: the colored logger in `logger.rs`, which also serves as the `log` crate facade (actix logs flow through it)
- Request logging with status and timing (`--no-request-logging` to disable)
- Timestamps on by default (`--no-timestamps` to disable)

### Shutdown

- Actix-web's built-in SIGINT/SIGTERM handling: stop accepting, drain in-flight requests, `shutdown_timeout(5)` cap

## CLI Arguments Reference

### Required Arguments

- `--port, -p <PORT>` - Port number to serve on (1-65535)
- `--dir, -d <DIRECTORY>` - Directory to serve files from

### Optional Arguments

#### Basic Options
- `--init` - Initialize basic web files (index.html, style.css, main.js)
- `--config <PATH>` - Path to a configuration file in serve.json format

#### SSL/TLS Options
- `--ssl` - HTTPS with an auto-generated self-signed localhost certificate
- `--ssl-cert <PATH>` - Path to SSL/TLS certificate (PEM)
- `--ssl-key <PATH>` - Path to PEM private key (required with --ssl-cert)

#### Web Features
- `--cors` - Enable CORS headers
- `--single` - SPA mode (serve index.html for not-found routes)
- `--echo-post` - Enable the POST echo endpoint (default: POST returns 405)
- `--max-post-size <BYTES>` - Maximum POST body size (default 4194304)
- `--no-compression` - Disable gzip compression
- `--symlinks` - Follow symbolic links
- `--no-etag` - Use Last-Modified instead of ETag

#### Development Options
- `--no-request-logging` - Disable request logging
- `--no-timestamps` - Disable timestamps in log messages
- `--no-port-switching` - Don't auto-switch ports

## Dependencies

### Web Framework
- `actix-web` - Core web server framework (rustls 0.23 feature)
- `actix-files` - Static file serving
- `actix-multipart` - Multipart form handling (POST echo)
- `actix-cors` - CORS middleware

### TLS
- `rustls` - TLS implementation (ring provider)
- `rustls-pemfile` - PEM file parsing
- `tokio-rustls` - Async TLS
- `rcgen` - Self-signed certificate generation for --ssl

### Configuration & Parsing
- `clap` - Command-line argument parsing
- `serde` & `serde_json` - JSON serialization
- `mime` - MIME type handling
- `urlencoding` - URL encoding/decoding

### Utilities
- `tokio` - Async runtime
- `futures-util` - Async utilities
- `bytes` - Byte buffer utilities
- `chrono` - Log timestamps
- `colored` - Terminal colors
- `log` - Logging facade (routed through the custom logger)
- `port_check` - Port availability checking
- `local-ip-address` - Network interface detection

### Development (dev-dependencies)
- `tempfile`, `reqwest`, `tokio-test`, `assert_matches`, `walkdir`, `port_scanner`

## Configuration File Format

Configuration is optional: a `serve.json` in the served directory, or any
file passed via `--config` (parsed in serve.json format). Legacy formats
(now.json, package.json "static") are not read.

```json
{
  "public": "dist",
  "cleanUrls": true,
  "trailingSlash": false,
  "renderSingle": false,
  "symlinks": false,
  "etag": true
}
```

Unknown fields are ignored, so serve.json files written for Vercel's serve
keep parsing — their extra features (rewrites, redirects, headers, ...)
simply don't apply here.

### Configuration Precedence

1. Command-line arguments (highest priority)
2. serve.json (if exists)
3. Default values

## POST Request API

### Endpoint

With `--echo-post`, any path accepts POST requests and returns the posted
data as JSON. Without the flag, POST returns 405 Method Not Allowed with
an `Allow: GET, HEAD` header.

### Supported Content Types

1. **JSON**: `application/json`
2. **Form Data**: `application/x-www-form-urlencoded`
3. **Multipart Form**: `multipart/form-data` (with file uploads)
4. **Plain Text**: `text/plain`
5. **Binary**: Any other content type

### Response Format

```json
{
  "path": "/api/endpoint",
  "content_type": "application/json",
  "json_data": { ... },
  "form_data": { ... },
  "text_data": "...",
  "files": [
    {
      "field_name": "upload",
      "filename": "document.pdf",
      "size": 12345
    }
  ]
}
```

Bodies larger than `--max-post-size` (default 4 MiB) get `413 Payload Too Large`.

## Testing

### Unit Tests

Each module includes unit tests. Run with:
```bash
cargo test                 # All tests
cargo test config::        # Module tests
cargo test -- --nocapture  # With output
```

### Integration Tests

Integration suites live in `tests/` and spawn real server processes:

```bash
cargo test --test http_server        # Static serving, caching, hidden files
cargo test --test post_requests      # POST echo (JSON/form/multipart/text/binary)
cargo test --test https_ssl          # PEM certs, --ssl self-signed, TLS errors
cargo test --test config             # serve.json handling
cargo test --test advanced_features  # CORS, compression, SPA mode
cargo test --test network_ports      # Port switching, concurrency, IPv6
cargo test --test traversal_defense  # Path traversal protection (raw TCP)
```

Note: two network_ports sub-tests behave differently as root (privileged
ports and unreadable directories don't fail) — the harness handles both
outcomes.

## Troubleshooting

### Common Issues

1. **Port Already in Use**
   - Server auto-switches to available port
   - Use `--no-port-switching` to force specific port

2. **Certificate Errors**
   - `--ssl-cert` expects PEM and requires `--ssl-key`
   - For zero-setup local HTTPS use `--ssl`
   - Browsers warn once on self-signed certificates; that's expected

3. **Configuration Not Loading**
   - Check JSON syntax is valid
   - Verify file is named serve.json (or pass `--config <path>`)

4. **SPA Routing Issues**
   - Enable `--single` flag for client-side routing

5. **POST Returns 405**
   - The echo endpoint is opt-in: add `--echo-post`

6. **CORS Errors**
   - Add `--cors` flag to enable CORS headers

## Architecture Details

### Request Flow

1. Request received by Actix-web server
2. Middleware processing (logging, headers, CORS, compression)
3. Route matching (POST catch-all, then file handler / SPA fallback)
4. Response generation with appropriate headers

### Error Handling Strategy

- Custom error types per module (`TlsError`, `ConfigError`)
- Propagate errors with `?` operator
- Helpful error messages to users; exit early on startup misconfiguration
- Traversal and dotfile access rejected with 403

## Contributing Guidelines

1. **Code Quality**
   - Run `cargo fmt` before committing
   - Run `cargo clippy` and fix warnings
   - Add tests for new functionality
   - Update documentation

2. **Pull Requests**
   - Create feature branch from main
   - Write descriptive commit messages
   - Include tests and documentation
   - Ensure CI passes

## Continuous Integration

The project uses GitHub Actions:

1. **CI Pipeline** (`.github/workflows/ci.yaml`) - push to main/develop, PRs; Ubuntu/macOS/Windows; `cargo test --all-targets` plus lint/audit
2. **Quick Tests** (`.github/workflows/test.yaml`) - PRs with code changes, Ubuntu-only fast feedback
3. **Release Pipeline** (`.github/workflows/release.yaml`) - releases; test gate, multi-platform binary builds

## License

MIT License - See LICENSE file for details

## Copyright

Copyright © 2022-2025 Vincent Bruijn (vebruijn@gmail.com)
