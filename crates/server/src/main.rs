use axum::Router;
use axum::serve;
use std::net::SocketAddr;

use shared::state::AppState;

static _DATABASE_KEY: &str = "MONGODB";
static _DATABASE_NAME: &str = "snublejuice";
static _PORT: u16 = 3000;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = database::connect::get_database(_DATABASE_KEY, _DATABASE_NAME).await?;
    let state = AppState { db };

    let app = Router::<AppState>::new()
        .merge(frontend::router())
        .merge(authentication::router())
        .merge(api::router())
        .with_state(state);

    let addr: SocketAddr = std::env::var("BIND_ADDR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], _PORT)));

    println!("http://snublejuice.localhost:{}", _PORT);
    println!("http://vinmonopolet.snublejuice.localhost:{}", _PORT);
    println!("http://taxfree.snublejuice.localhost:{}", _PORT);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}
