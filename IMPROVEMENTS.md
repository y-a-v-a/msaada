# IMPROVEMENTS

Priority-ordered checklist of improvements based on code review. Items near the top are correctness/security; items lower down are structure and polish.

## Correctness & Security

- [x] **Cap POST body size.** `handle_post` (`src/main.rs:201`, `:230`, `:269`) drains `web::Payload` into a `BytesMut` with no ceiling — a single large POST can OOM the process. Add a `PayloadConfig` limit (e.g. 4 MiB default) and a CLI override.
  Done: introduced `PostSizeLimit(usize)` newtype (default 4 MiB) registered as `web::Data` on the app. `handle_post` now streams each branch (JSON / form / text / binary / multipart fields) through a shared `drain_with_limit` helper that returns `413 Payload Too Large` once the cap is exceeded. CLI override is `--max-post-size <BYTES>`. All 133 unit tests and the POST integration suite pass.

- [x] **Gate the POST echo behind a flag; default to 405.** The catch-all `#[post("/{path:.*}")]` handler silently hijacks every POST path. Add an opt-in `--echo-post` (or similar) flag; without it, POST to any path returns `405 Method Not Allowed`.
  Done: `--echo-post` enables the echo handler; without it a POST catch-all returns 405 with `Allow: GET, HEAD`. The `--test`/self-test endpoint was removed outright (curl does the same job), so the "implies" clause became moot. Integration test `post_disabled_by_default` covers the 405 path.

- [x] **Fix the traversal-defense fallback in `serve_file_with_rewrites`.** `src/main.rs:417-422` falls back to the raw (possibly relative) `serve_dir` when `canonicalize()` fails, which makes the `starts_with(&canonical_root)` check at `:450` silently no-op. Canonicalize once at startup and fail fast if it errors; don't recompute per request.
  Done: `effective_serve_dir` is canonicalized once at startup and the process exits if that fails. The handler no longer re-canonicalizes per request and treats the passed path as already-canonical. The per-file containment check now propagates `canonicalize()` failures as `PermissionDenied` instead of silently skipping them. Added `tests/traversal_defense.rs` with a raw-TCP client (so `..` segments reach the server verbatim) covering literal and percent-encoded traversal plus a symlink-escape case.

- [x] **Validate `--port`.** `src/main.rs:743` does `.parse::<u16>().unwrap()` — non-numeric input panics with a backtrace. Use `clap::value_parser!(u16).range(1..)` and let clap produce a friendly error.
  Done: `--port` now uses `clap::value_parser!(u16).range(1..)` and the `unwrap`-based string parse is gone. Bad input (`abc`, `0`, `65536`) exits with a clear `error: invalid value '...' for '--port <port>': ...` message and no backtrace.

- [x] **Encode TLS format invariants in the type.** `src/tls.rs:138` `self.key_path.as_ref().unwrap()` relies on a "validated in `from_args`" comment.
  Done: `TlsConfig` is now an enum — `Pem { cert_path, key_path }` (both required) and `SelfSigned` (in-memory rcgen certificate for `--ssl`). PKCS12 support was removed entirely, so `CertFormat`, the optional `key_path`, and the unwrap are all gone.

## Dependencies

- [x] **⚠️ URGENT: plan rustls 0.21 → 0.23 and replace `p12`.** Rustls 0.21 is EOL; `p12 = "0.6"` is unmaintained.
  Done: rustls 0.23 (ring provider, no aws-lc-rs), `rustls-pemfile` 2, `tokio-rustls` 0.26, `bind_rustls_0_23`. PKCS12 support (and with it `p12-keystore`) was subsequently removed in the v0.4 slimming — PEM files or `--ssl` only.

- [x] **Drop `env_logger`.** `src/main.rs:889` initializes `env_logger` after the custom logger is already in use. The two loggers are redundant and produce overlapping output.
  Done: `env_logger` removed; the custom logger registers itself as the `log` crate facade, so `log::info!/warn!/error!` from any module (including actix) flow through the single colored sink. Also removed unmaintained `atty` (RUSTSEC-2021-0145) in favor of `std::io::IsTerminal`.

## Structure

- [ ] **Split `main.rs`.** Still ~1,000 lines holding CLI spec, middleware, POST handler, file handler, and `main()`. Suggested split:
  - `cli.rs` — the `clap::Command` builder
  - `handlers/post.rs` — `handle_post`, multipart/json/form parsing
  - `handlers/files.rs` — `serve_file`, `normalize_request_path`, `is_hidden_path`
  - `middleware.rs` — `CustomLogger` transform
  - `main.rs` — orchestration only

- [x] **Remove `env::set_var("RUST_LOG")`.** Stop overwriting user env vars; just configure your own logger directly.
  Done as part of the logger consolidation — no env vars are touched for logging anymore.

- [ ] **Remove `env::set_current_dir(dir)`.** Action-at-a-distance; forces every downstream path to reason about "which directory am I actually in?". Keep paths explicit via `serve_dir`/`effective_serve_dir` and never `chdir`.

- [x] **Simplify `config.rs` public-dir resolution.** The public path was resolved to absolute, then re-resolved with the same relative/absolute check inside `validate_config`.
  Done in the config slim: resolution and existence validation happen once, in one place.

- [x] **Drop `now.json` support.**
  Done, and then some: the config slim removed `now.json`, the `package.json` "static" field, and the precedence rules. One optional `serve.json` (or `--config <path>` in the same format) remains. Unknown fields are ignored so Vercel-serve configs still parse. The parsed-but-never-applied fields (`headers`, `directoryListing`, `unlisted`, `redirects`) were also dropped.

## Dead Code

- [x] **Wire up `ShutdownManager`; delete `setup_basic_signal_handling`.**
  Resolved by deletion: `shutdown.rs` is gone entirely. Actix-web's built-in SIGINT/SIGTERM handling does the graceful drain, capped by `shutdown_timeout(5)`. Verified live (SIGINT → clean exit 0).

- [x] **Fix the `force_shutdown` capture bug.**
  Moot — the file containing it was deleted (see above).

- [x] **Delete `spa_fallback_handler` in `src/spa.rs`.**
  Done during the rewrite-engine removal.

- [x] **Delete `apply_url_rewrites` helper in `src/spa.rs` tests.**
  Done — the whole rewrite feature was removed, taking the test-local helper with it.

## Rewrite Engine

- [x] **Replace hand-rolled rewrite code with crates.** / **Cache compiled regexes.**
  Resolved by deletion: the entire rewrite engine (`rewrite.rs`, 953 lines, plus its 18-test suite and the `regex` dependency) was removed in the v0.4 slimming. `--single` SPA fallback and `cleanUrls` cover local-dev routing.

## Ergonomics

- [ ] **Make `logger::get_logger()` panic if not initialized** (`src/logger.rs`). The silent `DEFAULT_LOGGER` fallback ignores `--no-timestamps` if any code path logs before `init_logger`. Change to `.expect("logger not initialized")`; fix any call sites that trip it.

- [x] **Self-test endpoint: remove the one-shot `AtomicBool` guard.**
  Resolved by deletion: the `/self-test` endpoint, `--test` flag, and the `awc` client dependency were removed.

- [ ] **Tighten CORS defaults.** `Cors::permissive()` means "allow everything." Keep it as default when `--cors` is set, but document it and consider an allowlist option.

## Testing

- [ ] **Move large test modules into `tests/`.** `config.rs` test module shrank considerably with the config slim, but the split is still worth considering for `main.rs` handlers once main.rs is split.

- [x] **Add a traversal-defense test.** After fixing the canonicalization fallback, add a test that requests `../../etc/passwd` (and URL-encoded variants) and asserts 403/404, not file contents.
  Done together with the canonicalization fix — see `tests/traversal_defense.rs`.

- [x] **Make `network_ports` tests root-safe.** (Added during the v0.4 slimming.) Two sub-tests spawned msaada with `Command::output()` expecting startup failures (privileged port 80, unreadable directory); as root both succeed and the suite hung forever. A timeout-based helper now handles both outcomes.
