pub mod render;

use axum::{
    Router, middleware,
    routing::{get, post},
};
use axum_embed::ServeEmbed;
use rust_embed::RustEmbed;
use shared::{csrf::require_same_origin, state::AppState};

#[derive(RustEmbed, Clone)]
#[folder = "public/"]
struct Assets;

pub fn router() -> Router<AppState> {
    let protected_post = Router::new()
        .route("/data/products", post(render::fetch_products))
        .layer(middleware::from_fn(require_same_origin));

    Router::new()
        .route("/", get(render::site))
        .route("/favourites", get(render::favourites_site))
        .route(
            "/.well-known/change-password",
            get(render::change_password_well_known),
        )
        .route("/account/password", get(render::change_password_page))
        .route("/account/delete", get(render::delete_account_page))
        .route("/account/reminder", get(render::reminder_page))
        .merge(protected_post)
        .nest_service("/public", ServeEmbed::<Assets>::new())
}
