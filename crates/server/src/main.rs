use axum::Router;
use axum::serve;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use shared::state::AppState;

static _DATABASE_KEY: &str = "MONGODB";
static _DATABASE_NAME: &str = "snublejuice";
const _DEFAULT_PORT: u16 = 3000;

fn resolve_bind_addr() -> Result<SocketAddr, Box<dyn std::error::Error>> {
    let port: u16 = match std::env::var("PORT") {
        Ok(s) if !s.is_empty() => s.parse().map_err(|e| format!("Invalid PORT '{s}': {e}"))?,
        _ => _DEFAULT_PORT,
    };

    match std::env::var("BIND_ADDR") {
        Ok(s) if !s.is_empty() => {
            if let Ok(addr) = s.parse::<SocketAddr>() {
                Ok(addr)
            } else {
                let ip: IpAddr = s
                    .parse()
                    .map_err(|e| format!("Invalid BIND_ADDR '{s}': {e}"))?;
                Ok(SocketAddr::new(ip, port))
            }
        }
        _ => Ok(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let addr = resolve_bind_addr()?;
    let db = database::connect::get_database(_DATABASE_KEY, _DATABASE_NAME).await?;
    let state = AppState { db };

    let app = Router::<AppState>::new()
        .merge(frontend::router())
        .merge(authentication::router())
        .merge(api::router())
        .with_state(state);

    println!("http://snublejuice.localhost:{}", addr.port());
    println!("http://vinmonopolet.snublejuice.localhost:{}", addr.port());
    println!("http://taxfree.snublejuice.localhost:{}", addr.port());

    let listener = tokio::net::TcpListener::bind(addr).await?;
    serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}
