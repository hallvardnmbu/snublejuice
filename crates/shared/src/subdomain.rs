use axum::{extract::FromRequestParts, http::request::Parts};

use crate::errors::AppError;

#[derive(Debug)]
pub enum Subdomain {
    Landing,
    Vinmonopolet,
    Taxfree,
}

impl Subdomain {
    pub fn is_taxfree(&self) -> bool {
        matches!(self, Self::Taxfree)
    }
    pub fn is_vinmonopolet(&self) -> bool {
        matches!(self, Self::Vinmonopolet)
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Vinmonopolet => "vinmonopolet",
            Self::Taxfree => "taxfree",
            Self::Landing => "landing",
        }
    }
}

const ALLOWED_BASE_DOMAINS: &[&str] = &["snublejuice.no", "snublejus.no", "snublejuice.localhost"];
const DEFAULT_BASE_DOMAIN: &str = "snublejuice.no";

pub fn base_domain_from_host(host: &str) -> String {
    let (hostname, port) = host
        .split_once(':')
        .map(|(h, p)| (h, Some(p)))
        .unwrap_or((host, None));
    let lower = hostname.to_ascii_lowercase();
    let domain = if ALLOWED_BASE_DOMAINS.contains(&lower.as_str()) {
        lower
    } else {
        let stripped = lower.split('.').skip(1).collect::<Vec<_>>().join(".");
        if ALLOWED_BASE_DOMAINS.contains(&stripped.as_str()) {
            stripped
        } else {
            return DEFAULT_BASE_DOMAIN.to_string();
        }
    };
    match port.filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
        Some(p) => format!("{domain}:{p}"),
        None => domain,
    }
}

pub fn landing_url_from_host(host: &str) -> String {
    format!("//{}", base_domain_from_host(host))
}

impl<S> FromRequestParts<S> for Subdomain
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let host = parts
            .headers
            .get("host")
            .and_then(|h| h.to_str().ok())
            .ok_or_else(|| AppError::BadRequest("Missing Host header".to_string()))?;

        let subdomain = host.split('.').next().unwrap_or("");
        match subdomain.to_lowercase().as_str() {
            "vinmonopolet" => Ok(Subdomain::Vinmonopolet),
            "taxfree" => Ok(Subdomain::Taxfree),
            _ => Ok(Subdomain::Landing),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;

    #[test]
    fn name_and_is_taxfree() {
        assert_eq!(Subdomain::Vinmonopolet.name(), "vinmonopolet");
        assert_eq!(Subdomain::Taxfree.name(), "taxfree");
        assert_eq!(Subdomain::Landing.name(), "landing");
        assert!(!Subdomain::Vinmonopolet.is_taxfree());
        assert!(Subdomain::Taxfree.is_taxfree());
        assert!(!Subdomain::Landing.is_taxfree());
    }

    #[test]
    fn landing_url_from_host_strips_subdomain() {
        assert_eq!(
            landing_url_from_host("vinmonopolet.snublejuice.no"),
            "//snublejuice.no"
        );
        assert_eq!(
            landing_url_from_host("vinmonopolet.snublejus.no"),
            "//snublejus.no"
        );
        assert_eq!(
            landing_url_from_host("taxfree.snublejuice.localhost:3000"),
            "//snublejuice.localhost:3000"
        );
        assert_eq!(landing_url_from_host("snublejuice.no"), "//snublejuice.no");
        assert_eq!(
            landing_url_from_host("vinmonopolet.evil.com"),
            "//snublejuice.no"
        );
        assert_eq!(
            landing_url_from_host("vinmonopolet.snublejuice.no:1'-alert(1)-'"),
            "//snublejuice.no"
        );
    }

    #[test]
    fn base_domain_from_host_validates_and_preserves_port() {
        assert_eq!(base_domain_from_host("snublejuice.no"), "snublejuice.no");
        assert_eq!(base_domain_from_host("snublejus.no"), "snublejus.no");
        assert_eq!(
            base_domain_from_host("snublejuice.localhost:3000"),
            "snublejuice.localhost:3000"
        );
        assert_eq!(base_domain_from_host("www.snublejuice.no"), "snublejuice.no");
        assert_eq!(base_domain_from_host("evil.com"), "snublejuice.no");
        assert_eq!(
            base_domain_from_host("snublejuice.no:1'-alert(1)-'"),
            "snublejuice.no"
        );
    }

    #[tokio::test]
    async fn from_request_parts_parses_host_header() {
        async fn extract(host: &str) -> Subdomain {
            let mut parts = Request::builder()
                .header("host", host)
                .body(Body::empty())
                .unwrap()
                .into_parts()
                .0;
            Subdomain::from_request_parts(&mut parts, &())
                .await
                .unwrap()
        }

        assert!(matches!(
            extract("vinmonopolet.snublejuice.no").await,
            Subdomain::Vinmonopolet
        ));
        assert!(matches!(
            extract("TAXFREE.snublejuice.no").await,
            Subdomain::Taxfree
        ));
        assert!(matches!(
            extract("snublejuice.no").await,
            Subdomain::Landing
        ));
    }

    #[tokio::test]
    async fn from_request_parts_rejects_missing_host() {
        let mut parts = Request::builder()
            .body(Body::empty())
            .unwrap()
            .into_parts()
            .0;
        let err = Subdomain::from_request_parts(&mut parts, &())
            .await
            .err()
            .unwrap();
        assert!(matches!(err, AppError::BadRequest(_)));
    }
}
