# Msaada

> "Msaada" is Swahili for "service/servant"

[![CI](https://github.com/y-a-v-a/msaada/actions/workflows/ci.yaml/badge.svg)](https://github.com/y-a-v-a/msaada/actions/workflows/ci.yaml)
[![Tests](https://github.com/y-a-v-a/msaada/actions/workflows/test.yaml/badge.svg)](https://github.com/y-a-v-a/msaada/actions/workflows/test.yaml)
[![Release](https://github.com/y-a-v-a/msaada/actions/workflows/release.yaml/badge.svg)](https://github.com/y-a-v-a/msaada/actions/workflows/release.yaml)

A slick, simple HTTP server for local web development. Serve static files
from any directory — with HTTPS one flag away, SPA routing, CORS, and a
POST echo endpoint for frontend development.

## Features

- 🚀 **Fast & Lightweight**: Built with Rust and Actix-web
- 🔒 **Instant HTTPS**: `--ssl` generates a self-signed localhost certificate in memory — no files to create; bring your own PEM certificate if you prefer
- 🏃 **SPA Support**: Single Page Application routing with `--single`
- 🌐 **CORS Support**: Enable cross-origin requests with `--cors`
- 🔄 **POST Echo**: `--echo-post` echoes any POST request back as JSON — handy for form and fetch testing
- 🚦 **Smart Port Management**: Automatic port switching when ports are occupied, with your network IP printed for phone testing
- 📦 **Gzip Compression**: Automatic response compression (opt out with `--no-compression`)
- ⚡ **ETag/Caching**: Smart caching with ETag or Last-Modified headers
- 🎨 **Colored Logging**: Clean terminal output with timestamps and per-request lines
- ⚙️ **Optional serve.json**: One small config file when flags aren't enough
- 📝 **Auto-Initialize**: `--init` creates starter HTML, CSS, and JavaScript files
- 🛑 **Graceful Shutdown**: Clean drain of in-flight requests on Ctrl-C

## Installation

### Using pre-built binaries

Download the latest release from [GitHub Releases](https://github.com/y-a-v-a/msaada/releases) and extract it to a directory in your PATH.

### Building from source

```bash
# Clone the repository
git clone https://github.com/y-a-v-a/msaada.git
cd msaada

# Build in release mode
cargo build --release

# The binary will be in target/release/msaada
```

## Usage

### Basic Usage

```bash
# Serve the current directory on port 3000
msaada --port 3000 --dir .

# Serve a specific directory on port 8080
msaada --port 8080 --dir /path/to/website

# Initialize basic web files and serve
msaada --port 3000 --dir /path/to/empty/dir --init
```

### Advanced Usage

```bash
# HTTPS with zero setup (self-signed certificate for localhost)
msaada --port 3000 --dir . --ssl

# HTTPS with your own PEM certificate
msaada --port 443 --dir . \
  --ssl-cert /path/to/cert.pem \
  --ssl-key /path/to/key.pem

# Single Page Application with CORS
msaada --port 3000 --dir ./dist \
  --single \
  --cors

# Frontend form testing: echo every POST back as JSON
msaada --port 3000 --dir ./src --echo-post
```

## Command-Line Options

### Basic Options

- `--port, -p <PORT>` - Port number to serve on (required)
- `--dir, -d <DIRECTORY>` - Directory to serve files from (required)
- `--init` - Initialize basic web files (index.html, style.css, main.js)
- `--config <PATH>` - Path to a configuration file in serve.json format

### SSL/TLS Options

- `--ssl` - Serve over HTTPS with an auto-generated self-signed certificate for localhost
- `--ssl-cert <PATH>` - Path to an SSL/TLS certificate (PEM format)
- `--ssl-key <PATH>` - Path to the PEM private key (required with `--ssl-cert`)

### Web Features

- `--cors` - Enable CORS headers (Access-Control-Allow-Origin: *)
- `--single` - SPA mode: serve index.html for not-found routes
- `--echo-post` - Enable the POST echo endpoint (without it, POST returns 405)
- `--max-post-size <BYTES>` - Cap for POST bodies (default 4 MiB)
- `--no-compression` - Disable gzip compression
- `--symlinks` - Follow symbolic links instead of showing 404
- `--no-etag` - Use Last-Modified header instead of ETag for caching

### Development Options

- `--no-request-logging` - Disable request logging to console
- `--no-timestamps` - Disable timestamps in log messages
- `--no-port-switching` - Don't switch ports when specified port is taken

## Configuration File

Configuration is optional. When a `serve.json` exists in the served
directory (or a file is passed via `--config`), these keys apply:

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

- `public` - Subdirectory to serve as the document root
- `cleanUrls` - Serve `/about` from `about.html`
- `trailingSlash` - Add (true) or strip (false) trailing slashes in SPA mode
- `renderSingle` - SPA mode, same as `--single`
- `symlinks` - Follow symbolic links, same as `--symlinks`
- `etag` - ETag caching headers (Last-Modified when false)

Unknown keys are ignored, so a `serve.json` written for Vercel's serve
still parses. Command-line flags always win over the config file.

## Examples

### HTTPS Development Server

```bash
# Zero-setup HTTPS (self-signed, browsers will show a warning once)
msaada --port 3000 --dir ./public --ssl

# Or bring your own certificate
msaada --port 443 --dir ./public \
  --ssl-cert cert.pem \
  --ssl-key key.pem
```

### React/Vue/Angular Development

```bash
# Serve SPA with hot-reload friendly settings
msaada --port 3000 --dir ./build \
  --single \
  --cors \
  --no-etag
```

### Static Documentation Site

```bash
# Serve docs with compression and caching
msaada --port 8080 --dir ./docs
# Compression and ETag are enabled by default
```

## POST Request Handling

With `--echo-post`, the server accepts POST requests on any path and
echoes them back as JSON. Without the flag, POST requests get a
405 Method Not Allowed.

### Supported Content Types

- **JSON**: `application/json`
- **Form Data**: `application/x-www-form-urlencoded`
- **Multipart Forms**: `multipart/form-data` (with file uploads)
- **Plain Text**: `text/plain`
- **Binary Data**: Any other content type

### Example POST Request

```bash
msaada --port 3000 --dir . --echo-post

curl -X POST \
  -H "Content-Type: application/json" \
  -d '{"name":"John","age":30}' \
  http://localhost:3000/api/test
```

Response:
```json
{
  "path": "/api/test",
  "content_type": "application/json",
  "json_data": {
    "name": "John",
    "age": 30
  }
}
```

## Testing

```bash
# Run all tests (unit + integration)
cargo test

# Run a specific integration suite
cargo test --test http_server

# Run with output
cargo test -- --nocapture
```

## Architecture

Msaada is built with a modular architecture:

- **Core Server** (`main.rs`): Actix-web based HTTP/HTTPS server, routing, middleware
- **Configuration** (`config.rs`): Optional serve.json parsing
- **Logging** (`logger.rs`): Structured, colored logging — the single output sink
- **Network** (`network.rs`): Port management and network IP detection
- **TLS** (`tls.rs`): PEM certificate loading and self-signed generation
- **SPA** (`spa.rs`): Single Page Application fallback handling

## Security Notes

- This server is intended for **development use only**
- HTTPS support uses rustls; `--ssl` certificates are self-signed and per-process
- No authentication or authorization built-in
- File serving is restricted to the specified directory (path traversal is blocked)
- Hidden files (dotfiles) are not served, except `.well-known`

## Troubleshooting

### Port Already in Use

The server will automatically try another port unless `--no-port-switching` is used:
```bash
# Let server find available port
msaada --port 3000 --dir .

# Force specific port
msaada --port 3000 --dir . --no-port-switching
```

### Certificate Issues

`--ssl-cert` expects PEM format and requires `--ssl-key`. For zero-setup
local HTTPS, use `--ssl` instead — no files needed.

### SPA Routing Issues

Enable SPA mode for client-side routing:
```bash
msaada --port 3000 --dir ./dist --single
```

## Contributing

Contributions are welcome! Please read the [CLAUDE.md](CLAUDE.md) file for development guidelines.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Copyright

Copyright © 2022-2025 Vincent Bruijn (vebruijn@gmail.com)
