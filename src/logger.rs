// src/logger.rs
// Colored, timestamped logging: the single output sink for the process.

use chrono::{DateTime, Local};
use colored::*;
use std::fmt;
use std::io::IsTerminal;

#[derive(Debug, Clone, Copy)]
pub enum LogLevel {
    Http,
    Info,
    Warn,
    Error,
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            LogLevel::Http => write!(f, "{}", " HTTP ".on_blue().bold().white()),
            LogLevel::Info => write!(f, "{}", " INFO ".on_magenta().bold().white()),
            LogLevel::Warn => write!(f, "{}", " WARN ".on_yellow().bold().black()),
            LogLevel::Error => write!(f, "{}", " ERROR ".on_red().bold().white()),
        }
    }
}

pub struct Logger {
    pub enable_request_logging: bool,
    pub enable_timestamps: bool,
}

impl Logger {
    pub fn new() -> Self {
        Self {
            enable_request_logging: true,
            enable_timestamps: true,
        }
    }

    pub fn with_request_logging(mut self, enable: bool) -> Self {
        self.enable_request_logging = enable;
        self
    }

    pub fn with_timestamps(mut self, enable: bool) -> Self {
        self.enable_timestamps = enable;
        self
    }

    fn format_timestamp(&self) -> String {
        if self.enable_timestamps {
            let now: DateTime<Local> = Local::now();
            format!("{} ", now.format("%Y-%m-%d %H:%M:%S").to_string().dimmed())
        } else {
            String::new()
        }
    }

    pub fn log(&self, level: LogLevel, message: &str) {
        let timestamp = self.format_timestamp();
        println!("{}{} {}", timestamp, level, message);
    }

    pub fn http(
        &self,
        ip: &str,
        method: &str,
        path: &str,
        status: Option<u16>,
        response_time: Option<u128>,
    ) {
        if !self.enable_request_logging {
            return;
        }

        let timestamp = self.format_timestamp();
        let ip_colored = ip.yellow();
        let request = format!("{} {}", method, path).cyan();

        if let (Some(status), Some(time)) = (status, response_time) {
            let status_colored = if status < 400 {
                format!("{}", status).green()
            } else {
                format!("{}", status).red()
            };
            println!(
                "{}{} {} {} - {} in {} ms",
                timestamp,
                LogLevel::Http,
                ip_colored,
                request,
                status_colored,
                time
            );
        } else {
            println!("{}{} {} {}", timestamp, LogLevel::Http, ip_colored, request);
        }
    }

    pub fn info(&self, message: &str) {
        self.log(LogLevel::Info, message);
    }

    pub fn warn(&self, message: &str) {
        self.log(LogLevel::Warn, message);
    }

    pub fn error(&self, message: &str) {
        self.log(LogLevel::Error, message);
    }

    pub fn startup_info(&self, name: &str, version: &str, author: &str) {
        let startup_msg = format!(
            "Starting {} v{} by {}",
            name.bold(),
            version.bold(),
            author.bold()
        );
        self.info(&startup_msg);
    }

    pub fn server_info(&self, signature: &str, local_url: &str, network_url: Option<&str>) {
        self.info(&format!("Server: {}", signature.bold()));

        if std::env::var("NODE_ENV").as_deref() == Ok("production")
            || !std::io::stdout().is_terminal()
        {
            let suffix = format!(" at {}", local_url);
            self.info(&format!("Accepting connections{}", suffix));
        } else {
            // Fancy boxed output
            let mut message = format!("{}", "Serving!".green().bold());

            if !local_url.is_empty() {
                let prefix = if network_url.is_some() { "- " } else { "" };
                let space = if network_url.is_some() { "    " } else { "  " };
                message += &format!(
                    "\n\n{}{}{}{}",
                    "Local:".bold(),
                    space,
                    prefix,
                    local_url.bright_cyan()
                );
            }

            if let Some(network) = network_url {
                message += &format!("\n{}  {}", "- Network:".bold(), network.bright_cyan());
            }

            self.print_boxed(&message);
        }
    }

    pub fn print_boxed(&self, message: &str) {
        let lines: Vec<&str> = message.lines().collect();
        if lines.is_empty() {
            return;
        }

        // Calculate the width needed
        let max_width = lines
            .iter()
            .map(|line| strip_ansi_codes(line).len())
            .max()
            .unwrap_or(0);

        let box_width = max_width + 4; // 2 spaces padding on each side

        println!("┌{}┐", "─".repeat(box_width));
        println!("│{}│", " ".repeat(box_width));

        for line in lines {
            let stripped_len = strip_ansi_codes(line).len();
            let padding = " ".repeat((box_width - stripped_len) / 2);
            let right_padding = " ".repeat(box_width - stripped_len - padding.len());
            println!("│{}{}{}│", padding, line, right_padding);
        }

        println!("│{}│", " ".repeat(box_width));
        println!("└{}┘", "─".repeat(box_width));
        println!();
    }
}

impl Default for Logger {
    fn default() -> Self {
        Self::new()
    }
}

// Helper function to strip ANSI color codes for width calculation
fn strip_ansi_codes(s: &str) -> String {
    let mut result = String::new();
    let mut in_escape = false;
    let mut chars = s.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            in_escape = true;
            continue;
        }

        if in_escape {
            if ch.is_ascii_alphabetic() {
                in_escape = false;
            }
            continue;
        }

        result.push(ch);
    }

    result
}

// Global logger instance
use std::sync::OnceLock;
static GLOBAL_LOGGER: OnceLock<Logger> = OnceLock::new();

/// Bridge for the `log` crate: routes log::info!/warn!/error! from any
/// module through the global Logger, so there is exactly one output sink.
struct LogFacade;

static LOG_FACADE: LogFacade = LogFacade;

impl log::Log for LogFacade {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let logger = get_logger();
        let message = record.args().to_string();
        match record.level() {
            log::Level::Error => logger.error(&message),
            log::Level::Warn => logger.warn(&message),
            _ => logger.info(&message),
        }
    }

    fn flush(&self) {}
}

pub fn init_logger(enable_request_logging: bool, enable_timestamps: bool) {
    let _ = GLOBAL_LOGGER.set(
        Logger::new()
            .with_request_logging(enable_request_logging)
            .with_timestamps(enable_timestamps),
    );

    // Route the `log` crate facade through the same sink. Ignore the error
    // if a logger is already registered (e.g. in tests).
    if log::set_logger(&LOG_FACADE).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

pub fn get_logger() -> &'static Logger {
    GLOBAL_LOGGER.get().unwrap_or(&DEFAULT_LOGGER)
}

static DEFAULT_LOGGER: Logger = Logger {
    enable_request_logging: true,
    enable_timestamps: true,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logger_creation_and_configuration() {
        let logger = Logger::new();
        assert!(logger.enable_request_logging);
        assert!(logger.enable_timestamps);

        let logger = Logger::new()
            .with_request_logging(false)
            .with_timestamps(false);
        assert!(!logger.enable_request_logging);
        assert!(!logger.enable_timestamps);
    }

    #[test]
    fn test_log_levels_display() {
        assert!(format!("{}", LogLevel::Http).contains("HTTP"));
        assert!(format!("{}", LogLevel::Info).contains("INFO"));
        assert!(format!("{}", LogLevel::Warn).contains("WARN"));
        assert!(format!("{}", LogLevel::Error).contains("ERROR"));
    }

    #[test]
    fn test_strip_ansi_codes() {
        let colored_text = "Hello".red().to_string();
        assert_eq!(strip_ansi_codes(&colored_text), "Hello");
        assert_eq!(strip_ansi_codes("Plain text"), "Plain text");

        let bold_red = "\x1b[1;31mBold Red\x1b[0m";
        assert_eq!(strip_ansi_codes(bold_red), "Bold Red");

        let nested = format!("{}{}Text{}", "Start".red(), "Middle".blue(), "End".green());
        assert_eq!(strip_ansi_codes(&nested), "StartMiddleTextEnd");

        assert_eq!(strip_ansi_codes(""), "");
    }

    #[test]
    fn test_timestamp_formatting() {
        let logger = Logger::new().with_timestamps(true);
        assert!(!logger.format_timestamp().is_empty());

        let logger = Logger::new().with_timestamps(false);
        assert!(logger.format_timestamp().is_empty());
    }

    #[test]
    fn test_http_logging_does_not_panic() {
        let logger = Logger::new().with_request_logging(true);
        logger.http("127.0.0.1", "GET", "/success", Some(200), Some(10));
        logger.http("127.0.0.1", "GET", "/not-found", Some(404), Some(2));
        logger.http("127.0.0.1", "GET", "/incomplete", None, None);

        // Disabled request logging should be silent but not panic
        let quiet = Logger::new().with_request_logging(false);
        quiet.http("127.0.0.1", "POST", "/api/users", Some(201), Some(45));
    }

    #[test]
    fn test_boxed_output_edge_cases() {
        let logger = Logger::new();
        logger.print_boxed("");
        logger.print_boxed("Single line message");
        logger.print_boxed("Short\nThis is a much longer line\nMed");
        logger.print_boxed("Unicode: 🚀 📦 ✅\nCafé résumé naïve\n测试内容");
    }

    // NOTE: unit tests run in parallel in one process and GLOBAL_LOGGER is a
    // process-wide OnceLock, so every test that touches the global logger
    // must expect the same values: request_logging=true, timestamps=true
    // (which equal the uninitialized DEFAULT_LOGGER, so ordering can't matter).

    #[test]
    fn test_global_logger_default() {
        let default_logger = get_logger();
        assert!(default_logger.enable_request_logging);
        assert!(default_logger.enable_timestamps);
    }

    #[test]
    fn test_log_facade_routes_without_panic() {
        init_logger(true, true);
        log::info!("facade info message");
        log::warn!("facade warn message");
        log::error!("facade error message");
        // Debug is filtered by the Info max level
        log::debug!("facade debug message");
    }
}
