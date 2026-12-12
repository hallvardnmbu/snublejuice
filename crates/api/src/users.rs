use authentication::{
    auth::create_session,
    middle::{Authenticate, MaybeAuthenticate, hash_password, validate_password, verify_password},
};
use axum::{
    Form, Json,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Redirect},
};
use axum_extra::extract::cookie::CookieJar;

use database::users;
use shared::{
    errors::AppError,
    flash::{clear_session_cookie, referer_path, set_flash},
    models::{Index, Notify},
    query::{DeleteRequest, UpdatePasswordRequest},
    state::AppState,
};

pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<impl IntoResponse, AppError> {
    if let Some(session_id) = jar.get("session_id").map(|c| c.value().to_string()) {
        users::logout(&state.db, &session_id).await?;
    }
    Ok((clear_session_cookie(jar), Redirect::to("/")))
}

pub async fn notification(
    State(state): State<AppState>,
    headers: HeaderMap,
    MaybeAuthenticate(user): MaybeAuthenticate,
    Form(payload): Form<Notify>,
) -> Result<impl IntoResponse, AppError> {
    let back = referer_path(&headers);
    let Some(user) = user else {
        return Ok(Redirect::to(&back));
    };
    users::notification(&state.db, &user.user_id, payload.notify).await?;
    Ok(Redirect::to(&back))
}

pub async fn toggle_favourite(
    State(state): State<AppState>,
    auth: Authenticate,
    Json(payload): Json<Index>,
) -> Result<Json<String>, AppError> {
    users::toggle_favourite(&state.db, &auth.id, &payload.index).await?;
    Ok(Json("ok".to_string()))
}

pub async fn delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    MaybeAuthenticate(user): MaybeAuthenticate,
    Form(payload): Form<DeleteRequest>,
) -> Result<impl IntoResponse, AppError> {
    let back = referer_path(&headers);
    let Some(user) = user else {
        return Ok((clear_session_cookie(jar), Redirect::to("/")));
    };

    if !verify_password(&payload.password, &user.password) {
        return Ok((
            set_flash(jar, "Feil passord."),
            Redirect::to(&back),
        ));
    }

    users::delete_user(&state.db, &user.user_id).await?;
    Ok((clear_session_cookie(jar), Redirect::to("/")))
}

fn validate_password_update(
    payload: &UpdatePasswordRequest,
    current_hash: &str,
) -> Result<(), String> {
    if !verify_password(&payload.current_password, current_hash) {
        return Err("Feil passord.".to_string());
    }
    if payload.new_password != payload.confirm_password {
        return Err("Passordene samsvarer ikke.".to_string());
    }
    if let Err(AppError::BadRequest(msg)) = validate_password(&payload.new_password) {
        return Err(msg);
    }
    Ok(())
}

pub async fn update_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    MaybeAuthenticate(user): MaybeAuthenticate,
    Form(payload): Form<UpdatePasswordRequest>,
) -> Result<impl IntoResponse, AppError> {
    let back = referer_path(&headers);
    let Some(user) = user else {
        return Ok((clear_session_cookie(jar), Redirect::to("/")));
    };

    if let Err(msg) = validate_password_update(&payload, &user.password) {
        return Ok((set_flash(jar, &msg), Redirect::to(&back)));
    }

    let hashed_password =
        hash_password(&payload.new_password).map_err(|_| AppError::InternalServerError)?;

    users::update_password(&state.db, &user.user_id, &hashed_password).await?;
    users::delete_sessions_for_user(&state.db, &user.user_id).await?;
    let cookie = create_session(&state.db, user.user_id, user.username).await?;

    Ok((
        set_flash(jar.add(cookie), "Passordet er oppdatert."),
        Redirect::to(&back),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_password_update_checks_current_match_and_limits() {
        let hash = hash_password("old-secret").unwrap();
        let cases = [
            ("wrong", "new-secret", "new-secret", Some("Feil passord.")),
            ("old-secret", "new-secret", "diff", Some("Passordene samsvarer ikke.")),
            ("old-secret", "abc", "abc", Some("Passordet må være mellom 4 og 72 tegn.")),
            ("old-secret", "new-secret", "new-secret", None),
        ];
        for (current, new, confirm, expected) in cases {
            let req = UpdatePasswordRequest {
                current_password: current.into(),
                new_password: new.into(),
                confirm_password: confirm.into(),
            };
            assert_eq!(validate_password_update(&req, &hash).err().as_deref(), expected);
        }
    }
}
