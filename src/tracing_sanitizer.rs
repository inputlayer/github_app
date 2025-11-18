//! Tracing sanitizer for redacting sensitive data from logs
//!
//! This module provides automatic sanitization of GitHub tokens and credentials
//! from all log output, preventing accidental exposure in logs, error messages,
//! and monitoring systems.

use regex::Regex;
use std::sync::OnceLock;

/// Global regex patterns for sanitization (compiled once, used everywhere)
static TOKEN_PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();

/// Initialize sanitization patterns
fn get_patterns() -> &'static Vec<Regex> {
    TOKEN_PATTERNS.get_or_init(|| {
        vec![
            // GitHub Personal Access Tokens (classic) - minimum 36 chars
            Regex::new(r"ghp_[A-Za-z0-9]{36,}").unwrap(),
            // GitHub OAuth Access Tokens
            Regex::new(r"gho_[A-Za-z0-9]{36,}").unwrap(),
            // GitHub App User Access Tokens
            Regex::new(r"ghu_[A-Za-z0-9]{36,}").unwrap(),
            // GitHub App Installation Access Tokens
            Regex::new(r"ghs_[A-Za-z0-9]{36,}").unwrap(),
            // GitHub App Refresh Tokens
            Regex::new(r"ghr_[A-Za-z0-9]{36,}").unwrap(),
            // Generic pattern for tokens in URLs (x-access-token:TOKEN@)
            Regex::new(r"(x-access-token:)[A-Za-z0-9_-]+(@)").unwrap(),
            // Generic pattern for any credentials in URLs (https://USER:PASS@)
            Regex::new(r"(https?://[^:/@\s]+:)[^@\s]+(@)").unwrap(),
            // Bearer tokens in Authorization headers
            Regex::new(r"(Bearer\s+)[A-Za-z0-9._-]+").unwrap(),
            // Basic auth in URLs (git://, http://, https://)
            Regex::new(r"(://[^:/@\s]+:)[^@\s]+(@)").unwrap(),
        ]
    })
}

/// Sanitize sensitive data from a string
///
/// This function removes:
/// - GitHub tokens (ghp_, gho_, ghu_, ghs_, ghr_)
/// - Credentials in URLs (https://user:pass@...)
/// - Bearer tokens
/// - x-access-token URLs
///
/// # Examples
///
/// ```
/// use github_app::sanitize_sensitive_data;
///
/// let input = "Failed to clone https://x-access-token:ghs_16C7e42F292c6912E7710c838347Ae178B4a@github.com/repo.git";
/// let output = sanitize_sensitive_data(input);
/// assert!(!output.contains("ghs_"));
/// assert!(output.contains("[REDACTED]"));
/// ```
pub fn sanitize_sensitive_data(input: &str) -> String {
    let patterns = get_patterns();
    let mut result = input.to_string();

    for (idx, pattern) in patterns.iter().enumerate() {
        result = match idx {
            // GitHub tokens - replace entire token
            0..=4 => pattern.replace_all(&result, "[REDACTED_TOKEN]").to_string(),
            // x-access-token URLs - keep structure, redact token
            5 => pattern.replace_all(&result, "$1[REDACTED]$2").to_string(),
            // Credentials in URLs - keep structure, redact password
            6 | 8 => pattern.replace_all(&result, "$1[REDACTED]$2").to_string(),
            // Bearer tokens - keep "Bearer", redact token
            7 => pattern.replace_all(&result, "$1[REDACTED]").to_string(),
            _ => result,
        };
    }

    result
}

/// Writer that sanitizes output before writing
#[derive(Clone)]
pub struct SanitizingMakeWriter;

impl SanitizingMakeWriter {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SanitizingMakeWriter {
    fn default() -> Self {
        Self::new()
    }
}

// Implement tracing-subscriber's MakeWriter trait
impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for SanitizingMakeWriter {
    type Writer = SanitizingWriter<std::io::Stdout>;

    fn make_writer(&'a self) -> Self::Writer {
        SanitizingWriter {
            inner: std::io::stdout(),
        }
    }
}

/// Format writer that sanitizes output
pub struct SanitizingWriter<W> {
    inner: W,
}

impl<W: std::io::Write> std::io::Write for SanitizingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // Convert to string, sanitize, write sanitized version
        let input = String::from_utf8_lossy(buf);
        let sanitized = sanitize_sensitive_data(&input);
        self.inner.write_all(sanitized.as_bytes())?;
        Ok(buf.len()) // Return original length for compatibility
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_github_token_ghp() {
        let input = "Token: ghp_1234567890ABCDEFGHIJKLMNOPQRSTUVabcd";
        let output = sanitize_sensitive_data(input);
        assert_eq!(output, "Token: [REDACTED_TOKEN]");
    }

    #[test]
    fn test_sanitize_github_token_ghs() {
        let input = "Error with ghs_ABCDEFGHIJKLMNOPQRSTUVabcdef12345678";
        let output = sanitize_sensitive_data(input);
        assert_eq!(output, "Error with [REDACTED_TOKEN]");
    }

    #[test]
    fn test_sanitize_github_token_gho() {
        let input = "OAuth: gho_ABCDEFGHIJKLMNOPQRSTUVabcdef12345678";
        let output = sanitize_sensitive_data(input);
        assert_eq!(output, "OAuth: [REDACTED_TOKEN]");
    }

    #[test]
    fn test_sanitize_x_access_token_url() {
        let input = "Clone failed: https://x-access-token:ghs_16C7e42F292c6912E7710c838347Ae178B4a@github.com/owner/repo.git";
        let output = sanitize_sensitive_data(input);
        assert!(output.contains("x-access-token:[REDACTED]@github.com"));
        assert!(!output.contains("ghs_"));
    }

    #[test]
    fn test_sanitize_url_with_credentials() {
        let input = "Error: https://user:secretpassword@example.com/path";
        let output = sanitize_sensitive_data(input);
        assert!(output.contains("https://user:[REDACTED]@example.com"));
        assert!(!output.contains("secretpassword"));
    }

    #[test]
    fn test_sanitize_bearer_token() {
        let input = "Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9";
        let output = sanitize_sensitive_data(input);
        assert!(output.contains("Bearer [REDACTED]"));
        assert!(!output.contains("eyJhbG"));
    }

    #[test]
    fn test_sanitize_multiple_tokens() {
        let input = "Failed with ghp_1234567890ABCDEFGHIJKLMNOPQRSTUVabcd at https://x-access-token:ghs_ABCDEFGHIJKLMNOPQRSTUVabcdef12345678@github.com/repo.git using Bearer abc123def456";
        let output = sanitize_sensitive_data(input);

        // Verify tokens are redacted
        assert!(!output.contains("ghp_1234567890"));
        assert!(!output.contains("ghs_ABCDEFGH"));
        assert!(!output.contains("abc123def456"));

        // Check for redaction markers (at least 2: gh tokens in URL, bearer token)
        let redacted_count = output.matches("[REDACTED]").count();
        assert!(
            redacted_count >= 2,
            "Should redact at least 2 tokens, found: {}. Output: {}",
            redacted_count,
            output
        );
    }

    #[test]
    fn test_no_sanitization_needed() {
        let input = "Normal log message with no secrets";
        let output = sanitize_sensitive_data(input);
        assert_eq!(output, input);
    }

    #[test]
    fn test_preserve_url_structure() {
        let input =
            "git clone --branch main https://x-access-token:TOKEN@github.com/owner/repo.git .";
        let output = sanitize_sensitive_data(input);
        assert!(output.contains("github.com/owner/repo.git"));
        assert!(output.contains("--branch main"));
        assert!(!output.contains("TOKEN"));
    }

    #[test]
    fn test_empty_string() {
        let input = "";
        let output = sanitize_sensitive_data(input);
        assert_eq!(output, "");
    }

    #[test]
    fn test_git_protocol_url() {
        let input = "git://user:pass@github.com/repo.git";
        let output = sanitize_sensitive_data(input);
        assert!(output.contains("git://user:[REDACTED]@github.com"));
    }
}
