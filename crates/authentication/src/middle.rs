use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
};
use axum_extra::extract::cookie::CookieJar;
use bcrypt::{DEFAULT_COST, hash, verify};
use mongodb::{Database, bson::oid::ObjectId};
use std::sync::LazyLock;
use tokio::spawn;

use database::users;
use shared::{errors::AppError, models::User};

pub struct Authenticate {
    pub id: ObjectId,
    pub session_id: String,
    pub user: User,
}

impl<S> FromRequestParts<S> for Authenticate
where
    Database: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let db = Database::from_ref(state);

        let jar = CookieJar::from_request_parts(parts, state)
            .await
            .map_err(|_| AppError::InternalServerError)?;

        // Check for the session cookie.
        let session_id = jar
            .get("session_id")
            .map(|c| c.value().to_string())
            .ok_or(AppError::Unauthorized)?;

        // Check the session cookie validity.
        let session = users::get_user_by_session_id(&db, &session_id)
            .await
            .map_err(|_| AppError::Unauthorized)?;

        let user = users::get_user_by_id(&db, &session.user_id)
            .await
            .ok_or(AppError::Unauthorized)?;

        // Slide the expiration date forward.
        let db_clone = db.clone();
        let session_id_clone = session_id.clone();
        spawn(async move {
            let _ = users::update_expiration(db_clone, session_id_clone).await;
        });

        Ok(Authenticate {
            id: session.user_id,
            session_id,
            user,
        })
    }
}

pub fn verify_password(password: &str, hashed: &str) -> bool {
    verify(password, hashed).unwrap_or(false)
}

/// A valid hash to verify against when the user does not exist, to even out timing.
pub fn dummy_hash() -> &'static str {
    static HASH: LazyLock<String> =
        LazyLock::new(|| hash_password("dummy-password").unwrap_or_default());
    &HASH
}

pub fn hash_password(password: &str) -> Result<String, bcrypt::BcryptError> {
    hash(password, DEFAULT_COST)
}

/// Validates password length (4+ characters, and at most 72 bytes for bcrypt).
pub fn validate_password(password: &str) -> Result<(), AppError> {
    if password.chars().count() < 4 || password.len() > 72 {
        return Err(AppError::BadRequest(
            "Passordet må være mellom 4 og 72 tegn.".to_string(),
        ));
    }
    Ok(())
}

pub struct MaybeAuthenticate(pub Option<User>);

impl<S> FromRequestParts<S> for MaybeAuthenticate
where
    Database: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Authenticate::from_request_parts(parts, state).await {
            Ok(auth) => Ok(MaybeAuthenticate(Some(auth.user))),
            Err(_) => Ok(MaybeAuthenticate(None)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify_password_roundtrip() {
        let hashed = hash_password("snuble-secret").unwrap();
        assert!(verify_password("snuble-secret", &hashed));
        assert!(!verify_password("wrong-password", &hashed));
    }

    #[test]
    fn verify_password_rejects_invalid_hash() {
        assert!(!verify_password("password", "not-a-bcrypt-hash"));
    }
}
