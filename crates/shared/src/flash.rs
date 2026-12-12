use axum::http::{HeaderMap, header};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use time::Duration as TimeDuration;

pub const FLASH_COOKIE: &str = "flash";

pub fn is_production() -> bool {
    std::env::var("ENVIRONMENT").is_ok_and(|e| e == "production")
}

pub fn cookie_domain() -> String {
    std::env::var("COOKIE_DOMAIN").unwrap_or_else(|_| "snublejuice.localhost".to_string())
}

pub fn session_cookie(session_id: String, max_age: TimeDuration) -> Cookie<'static> {
    Cookie::build(("session_id", session_id))
        .path("/")
        .domain(cookie_domain())
        .http_only(true)
        .secure(is_production())
        .same_site(SameSite::Lax)
        .max_age(max_age)
        .build()
}

fn flash_cookie(message: String, max_age: TimeDuration) -> Cookie<'static> {
    Cookie::build((FLASH_COOKIE, message))
        .path("/")
        .http_only(true)
        .secure(is_production())
        .same_site(SameSite::Lax)
        .max_age(max_age)
        .build()
}

pub fn set_flash(jar: CookieJar, message: &str) -> CookieJar {
    jar.add(flash_cookie(message.to_string(), TimeDuration::seconds(10)))
}

pub fn take_flash(jar: CookieJar) -> (CookieJar, Option<String>) {
    if let Some(cookie) = jar.get(FLASH_COOKIE) {
        let message = cookie.value().to_string();
        (jar.remove(flash_cookie(String::new(), TimeDuration::ZERO)), Some(message))
    } else {
        (jar, None)
    }
}

pub fn clear_session_cookie(jar: CookieJar) -> CookieJar {
    jar.remove(session_cookie(String::new(), TimeDuration::ZERO))
}

fn is_safe_relative_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains('\\')
        && !path.bytes().any(|b| b.is_ascii_control())
}

pub fn referer_path(headers: &HeaderMap) -> String {
    let Some(referer) = headers.get(header::REFERER).and_then(|v| v.to_str().ok()) else {
        return "/".to_string();
    };

    if is_safe_relative_path(referer) {
        return referer.to_string();
    }

    if let Some(after_scheme) = referer
        .strip_prefix("https://")
        .or_else(|| referer.strip_prefix("http://"))
        && let Some(slash_idx) = after_scheme.find('/')
    {
        let path = &after_scheme[slash_idx..];
        if is_safe_relative_path(path) {
            return path.to_string();
        }
    }

    "/".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_set_and_take_roundtrip() {
        let jar = CookieJar::new();
        let jar = set_flash(jar, "Feil brukernavn eller passord.");
        assert_eq!(
            jar.get(FLASH_COOKIE).map(|c| c.value()),
            Some("Feil brukernavn eller passord.")
        );

        let (jar, msg) = take_flash(jar);
        assert_eq!(msg.as_deref(), Some("Feil brukernavn eller passord."));
        assert!(jar.get(FLASH_COOKIE).is_none());
    }

    #[test]
    fn referer_path_extracts_local_path() {
        let mut headers = HeaderMap::new();
        assert_eq!(referer_path(&headers), "/");

        headers.insert(
            header::REFERER,
            "https://vinmonopolet.snublejuice.no/favourites"
                .parse()
                .unwrap(),
        );
        assert_eq!(referer_path(&headers), "/favourites");

        headers.insert(header::REFERER, "https://snublejuice.no".parse().unwrap());
        assert_eq!(referer_path(&headers), "/");

        headers.insert(header::REFERER, "/\\evil.com".parse().unwrap());
        assert_eq!(referer_path(&headers), "/");

        headers.insert(
            header::REFERER,
            "https://snublejuice.no/\\evil.com".parse().unwrap(),
        );
        assert_eq!(referer_path(&headers), "/");

        headers.insert(header::REFERER, "/\t/evil.com".parse().unwrap());
        assert_eq!(referer_path(&headers), "/");

        headers.insert(
            header::REFERER,
            "https://snublejuice.no/\t/evil.com".parse().unwrap(),
        );
        assert_eq!(referer_path(&headers), "/");
    }

    #[test]
    fn is_safe_relative_path_rejects_unsafe_paths() {
        assert!(is_safe_relative_path("/"));
        assert!(is_safe_relative_path("/favourites?page=2"));
        assert!(!is_safe_relative_path("//evil.com"));
        assert!(!is_safe_relative_path("/\\evil.com"));
        assert!(!is_safe_relative_path("/\t/evil.com"));
        assert!(!is_safe_relative_path("/\r\nevil.com"));
        assert!(!is_safe_relative_path("/\x7fevil.com"));
        assert!(!is_safe_relative_path("https://evil.com"));
    }
}
