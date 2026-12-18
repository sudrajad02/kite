use chrono::{DateTime, NaiveDateTime};
use url::Url;
use uuid::Uuid;

use crate::models::cookie::CookieRecord;

fn default_cookie_path(url: &Url) -> String {
    let raw = url.path();
    if raw.is_empty() || !raw.starts_with('/') {
        return "/".to_string();
    }
    if raw == "/" {
        return "/".to_string();
    }
    match raw.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(idx) => raw[..idx].to_string(),
    }
}

fn parse_http_date_secs(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if let Ok(dt) = DateTime::parse_from_rfc2822(trimmed) {
        return Some(dt.timestamp());
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.timestamp());
    }
    for fmt in [
        "%a, %d %b %Y %H:%M:%S GMT",
        "%a, %d-%b-%Y %H:%M:%S GMT",
        "%a, %d %b %y %H:%M:%S GMT",
        "%A, %d-%b-%y %H:%M:%S GMT",
        "%a %b %e %H:%M:%S %Y",
    ] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            return Some(naive.and_utc().timestamp());
        }
    }
    None
}

/// Parses an HTTP `Set-Cookie` header value into a `CookieRecord`.
pub fn parse_set_cookie(
    header_value: &str,
    request_url: &Url,
    now_secs: i64,
) -> Option<CookieRecord> {
    let req_host = request_url.host_str()?.to_ascii_lowercase();
    let mut parts = header_value.split(';');
    let name_val = parts.next()?.trim();
    let (raw_name, raw_val) = name_val.split_once('=')?;
    let name = raw_name.trim();
    if name.is_empty() {
        return None;
    }
    let value = raw_val.trim().to_string();

    let mut domain = req_host.clone();
    let mut path = default_cookie_path(request_url);
    let mut secure = false;
    let mut http_only = false;
    let mut max_age_expires: Option<i64> = None;
    let mut date_expires: Option<i64> = None;

    for attr in parts {
        let attr = attr.trim();
        if attr.is_empty() {
            continue;
        }
        if let Some((k, v)) = attr.split_once('=') {
            let k_lower = k.trim().to_ascii_lowercase();
            let v_trim = v.trim();
            match k_lower.as_str() {
                "domain" => {
                    let normalized = v_trim.trim_start_matches('.').to_ascii_lowercase();
                    if !normalized.is_empty()
                        && (req_host == normalized || req_host.ends_with(&format!(".{normalized}")))
                    {
                        domain = normalized;
                    }
                }
                "path" => {
                    if v_trim.starts_with('/') {
                        path = v_trim.to_string();
                    }
                }
                "max-age" => {
                    if let Ok(secs) = v_trim.parse::<i64>() {
                        max_age_expires = Some(if secs <= 0 {
                            0
                        } else {
                            now_secs.saturating_add(secs)
                        });
                    }
                }
                "expires" => {
                    if let Some(ts) = parse_http_date_secs(v_trim) {
                        date_expires = Some(ts);
                    }
                }
                _ => {}
            }
        } else {
            match attr.to_ascii_lowercase().as_str() {
                "secure" => secure = true,
                "httponly" => http_only = true,
                _ => {}
            }
        }
    }

    // RFC 6265 §5.3: Max-Age takes precedence over Expires.
    let expires_at = max_age_expires.or(date_expires);

    Some(CookieRecord {
        id: Uuid::new_v4().to_string(),
        domain,
        path,
        name: name.to_string(),
        value,
        secure,
        http_only,
        expires_at,
    })
}

pub fn cookie_matches_url(cookie: &CookieRecord, url: &Url, now_secs: i64) -> bool {
    if let Some(exp) = cookie.expires_at {
        if exp <= now_secs {
            return false;
        }
    }

    if cookie.secure && url.scheme() != "https" {
        return false;
    }

    let Some(host) = url.host_str() else {
        return false;
    };
    let req_host = host.to_ascii_lowercase();
    let cookie_domain = cookie.domain.trim_start_matches('.').to_ascii_lowercase();
    if cookie_domain.is_empty() {
        return false;
    }
    let domain_matches =
        req_host == cookie_domain || req_host.ends_with(&format!(".{cookie_domain}"));
    if !domain_matches {
        return false;
    }

    let req_path = if url.path().is_empty() {
        "/"
    } else {
        url.path()
    };
    let cookie_path = if cookie.path.is_empty() {
        "/"
    } else {
        cookie.path.as_str()
    };

    if req_path == cookie_path {
        return true;
    }
    if req_path.starts_with(cookie_path) {
        return cookie_path.ends_with('/')
            || req_path.as_bytes().get(cookie_path.len()) == Some(&b'/');
    }
    false
}

pub fn build_cookie_header(cookies: &[CookieRecord]) -> String {
    cookies
        .iter()
        .map(|c| format!("{}={}", c.name, c.value))
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_set_cookie_and_matching() {
        let url = Url::parse("https://api.example.com/v1/users/profile").expect("url");
        let now = 1_700_000_000i64;

        let parsed = parse_set_cookie(
            "sid=xyz123; Domain=.example.com; Path=/v1; Max-Age=3600; Secure; HttpOnly",
            &url,
            now,
        )
        .expect("parsed");

        assert_eq!(parsed.name, "sid");
        assert_eq!(parsed.value, "xyz123");
        assert_eq!(parsed.domain, "example.com");
        assert_eq!(parsed.path, "/v1");
        assert!(parsed.secure);
        assert!(parsed.http_only);
        assert_eq!(parsed.expires_at, Some(now + 3600));

        // Matches HTTPS subdomain & sub-path
        assert!(cookie_matches_url(
            &parsed,
            &Url::parse("https://sub.example.com/v1/items").unwrap(),
            now + 10
        ));
        // Rejects HTTP when Secure
        assert!(!cookie_matches_url(
            &parsed,
            &Url::parse("http://sub.example.com/v1/items").unwrap(),
            now + 10
        ));
        // Rejects boundary-mismatched path (/v10 != /v1)
        assert!(!cookie_matches_url(
            &parsed,
            &Url::parse("https://sub.example.com/v10/items").unwrap(),
            now + 10
        ));
        // Rejects when expired
        assert!(!cookie_matches_url(
            &parsed,
            &Url::parse("https://sub.example.com/v1/items").unwrap(),
            now + 4000
        ));
    }

    #[test]
    fn test_parse_expires_date() {
        let url = Url::parse("http://127.0.0.1:8080/login").expect("url");
        let now = 1_700_000_000i64;
        let parsed = parse_set_cookie(
            "theme=dark; Expires=Wed, 21 Oct 2037 07:28:00 GMT",
            &url,
            now,
        )
        .expect("parsed");
        assert_eq!(parsed.domain, "127.0.0.1");
        assert_eq!(parsed.path, "/");
        assert!(parsed.expires_at.unwrap() > now);
    }
}
