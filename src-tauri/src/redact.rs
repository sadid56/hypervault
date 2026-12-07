use regex::Regex;
use std::sync::OnceLock;

static URI_CRED_RE: OnceLock<Regex> = OnceLock::new();

fn uri_cred_regex() -> &'static Regex {
    URI_CRED_RE.get_or_init(|| {
        Regex::new(r"(?i)(mongodb(?:\+srv)?://)([^/@\s]+@)")
            .expect("valid mongodb URI credential regex")
    })
}

/// Redacts any database URI credentials from log lines or error messages.
pub fn redact_uri(input: &str, raw_uri: Option<&str>) -> String {
    let mut out = uri_cred_regex()
        .replace_all(input, "${1}***:***@")
        .into_owned();

    if let Some(uri) = raw_uri {
        if !uri.is_empty() && out.contains(uri) {
            let masked = uri_cred_regex()
                .replace_all(uri, "${1}***:***@")
                .into_owned();
            out = out.replace(uri, &masked);
        }
    }
    out
}

/// Extracts a safe, credential-free host display string from a MongoDB URI.
pub fn mask_host_from_uri(uri: &str) -> String {
    let trimmed = uri.trim();
    let without_scheme = trimmed
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(trimmed);

    // Drop userinfo if present (user:pass@host...)
    let after_at = without_scheme
        .rsplit_once('@')
        .map(|(_, host_part)| host_part)
        .unwrap_or(without_scheme);

    // Drop path / query
    let host_only = after_at
        .split(['/', '?'])
        .next()
        .unwrap_or(after_at)
        .trim();

    if host_only.is_empty() {
        "unknown-host".to_string()
    } else {
        host_only.to_string()
    }
}

/// Converts a profile name into a filesystem-safe lowercase slug.
pub fn slugify(name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    let mut last_dash = false;

    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }

    let trimmed = slug.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "backup".to_string()
    } else {
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redact_uri() {
        let line = "connected to mongodb+srv://admin:s3cr3tPass@cluster0.abc.mongodb.net/prod";
        let redacted = redact_uri(line, None);
        assert!(!redacted.contains("s3cr3tPass"));
        assert!(!redacted.contains("admin"));
        assert!(redacted.contains("mongodb+srv://***:***@cluster0.abc.mongodb.net/prod"));
    }

    #[test]
    fn test_mask_host() {
        assert_eq!(
            mask_host_from_uri("mongodb+srv://user:pass@cluster0.xyz.mongodb.net/db?retryWrites=true"),
            "cluster0.xyz.mongodb.net"
        );
        assert_eq!(
            mask_host_from_uri("mongodb://127.0.0.1:27017/local"),
            "127.0.0.1:27017"
        );
    }

    #[test]
    fn test_slugify() {
        assert_eq!(slugify("Willro Prod"), "willro-prod");
        assert_eq!(slugify("  Local DB (Test)! "), "local-db-test");
    }
}
