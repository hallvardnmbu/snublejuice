pub mod auth;
pub mod middle;

use std::{
    net::{IpAddr, SocketAddr},
    sync::{Arc, OnceLock},
};

use axum::{Router, extract::ConnectInfo, http::Request, middleware, routing::post};
use shared::{csrf::require_same_origin, state::AppState};
use tower_governor::{
    GovernorError, GovernorLayer, governor::GovernorConfigBuilder, key_extractor::KeyExtractor,
};

fn trusted_proxy_ip() -> Option<IpAddr> {
    static TRUSTED_PROXY: OnceLock<Option<IpAddr>> = OnceLock::new();
    *TRUSTED_PROXY.get_or_init(|| match std::env::var("TRUSTED_PROXY_IP") {
        Ok(val) if !val.is_empty() => Some(
            val.parse::<IpAddr>()
                .unwrap_or_else(|e| panic!("Invalid TRUSTED_PROXY_IP '{val}': {e}")),
        ),
        _ => None,
    })
}

fn is_trusted_proxy(ip: IpAddr) -> bool {
    ip.is_loopback() || trusted_proxy_ip().is_some_and(|trusted| trusted == ip)
}

/// Keys on `X-Real-IP` only when the peer is a trusted proxy (loopback or `TRUSTED_PROXY_IP`),
/// otherwise falls back to the peer `ConnectInfo<SocketAddr>` IP.
#[derive(Clone, Debug)]
struct RealIpKeyExtractor;

impl KeyExtractor for RealIpKeyExtractor {
    type Key = IpAddr;

    fn extract<T>(&self, req: &Request<T>) -> Result<Self::Key, GovernorError> {
        let peer_ip = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip())
            .ok_or(GovernorError::UnableToExtractKey)?;

        if is_trusted_proxy(peer_ip)
            && let Some(real_ip) = req
                .headers()
                .get("x-real-ip")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.trim().parse().ok())
        {
            return Ok(real_ip);
        }

        Ok(peer_ip)
    }
}

pub fn router() -> Router<AppState> {
    let _ = trusted_proxy_ip();

    let governor_conf = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(2)
            .burst_size(5)
            .key_extractor(RealIpKeyExtractor)
            .finish()
            .unwrap(),
    );

    Router::new()
        .route("/account/login", post(auth::login))
        .route("/account/signup", post(auth::signup))
        .layer(middleware::from_fn(require_same_origin))
        .layer(GovernorLayer::new(governor_conf))
}
