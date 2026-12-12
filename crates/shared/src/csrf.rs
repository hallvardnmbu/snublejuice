use axum::{
    extract::Request,
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::flash::is_production;

/// Rejects state-changing requests whose `Sec-Fetch-Site` or `Origin` does not match `Host`.
pub async fn require_same_origin(req: Request, next: Next) -> Response {
    if !is_same_origin(req.headers()) {
        return (StatusCode::FORBIDDEN, "CSRF validation failed").into_response();
    }
    next.run(req).await
}

pub fn is_same_origin(headers: &HeaderMap) -> bool {
    is_same_origin_with_scheme(headers, is_production())
}

fn is_same_origin_with_scheme(headers: &HeaderMap, require_https: bool) -> bool {
    if let Some(sec_fetch_site) = headers
        .get("sec-fetch-site")
        .and_then(|v| v.to_str().ok())
        && !sec_fetch_site.eq_ignore_ascii_case("same-origin")
    {
        return false;
    }

    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());

    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let Some(host) = host else {
            return false;
        };
        let origin_host = if require_https {
            origin.strip_prefix("https://")
        } else {
            origin
                .strip_prefix("https://")
                .or_else(|| origin.strip_prefix("http://"))
        }
        .map(|s| s.trim_end_matches('/'));
        return origin_host.is_some_and(|o| o.eq_ignore_ascii_case(host));
    }

    headers.contains_key("sec-fetch-site")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_same_origin_headers() {
        let mut h = HeaderMap::new();
        assert!(!is_same_origin_with_scheme(&h, false));

        h.insert(header::HOST, "snublejuice.no".parse().unwrap());
        h.insert(header::ORIGIN, "https://snublejuice.no".parse().unwrap());
        assert!(is_same_origin_with_scheme(&h, false));
        assert!(is_same_origin_with_scheme(&h, true));

        h.insert(header::ORIGIN, "http://snublejuice.no".parse().unwrap());
        assert!(is_same_origin_with_scheme(&h, false));
        assert!(!is_same_origin_with_scheme(&h, true));

        h.insert(header::ORIGIN, "https://evil.snublejuice.no".parse().unwrap());
        assert!(!is_same_origin_with_scheme(&h, false));

        h.insert(header::ORIGIN, "https://snublejuice.no".parse().unwrap());
        h.insert("sec-fetch-site", "cross-site".parse().unwrap());
        assert!(!is_same_origin_with_scheme(&h, false));
    }
}
