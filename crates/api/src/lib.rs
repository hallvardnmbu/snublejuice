use axum::{
    Router, middleware,
    routing::{get, post},
};

use shared::{csrf::require_same_origin, state::AppState};

pub mod products;
pub mod users;

pub fn router() -> Router<AppState> {
    let protected_post = Router::<AppState>::new()
        .route("/account/logout", post(users::logout))
        .route("/account/notification", post(users::notification))
        .route("/account/favourite", post(users::toggle_favourite))
        .route("/account/password", post(users::update_password))
        .route("/account/delete", post(users::delete))
        .layer(middleware::from_fn(require_same_origin));

    Router::<AppState>::new()
        .merge(protected_post)
        .route("/data/image/{index}", get(products::get_image))
}
