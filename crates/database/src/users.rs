use mongodb::{
    Collection, Database,
    bson::{DateTime, doc, oid::ObjectId},
    error::{ErrorKind, WriteFailure},
    options::{Collation, CollationStrength},
};
use std::time::{Duration, SystemTime};

use shared::{
    errors::AppError,
    models::{ONE_MONTH, Session, User},
};

pub async fn get_user_by_name(db: &Database, username: &str) -> Option<User> {
    let collection: Collection<User> = db.collection("users");

    // Case-insensitive, so "Bob" and "bob" are the same account.
    let collation = Collation::builder()
        .locale("en")
        .strength(CollationStrength::Secondary)
        .build();

    collection
        .find_one(doc! { "username": username })
        .collation(collation)
        .await
        .unwrap_or_default()
}

pub async fn create_user(db: &Database, user: &User) -> Result<(), AppError> {
    let collection = db.collection::<User>("users");

    match collection.insert_one(user).await {
        Ok(_) => Ok(()),
        // Lost a race against a concurrent signup (needs a unique index on username).
        Err(error)
            if matches!(
                &*error.kind,
                ErrorKind::Write(WriteFailure::WriteError(e)) if e.code == 11000
            ) =>
        {
            Err(AppError::BadRequest(
                "Brukeren finnes allerede.".to_string(),
            ))
        }
        Err(error) => Err(error.into()),
    }
}

pub async fn get_user_by_id(db: &Database, user_id: &ObjectId) -> Option<User> {
    let collection: Collection<User> = db.collection("users");

    collection
        .find_one(doc! { "_id": user_id })
        .await
        .unwrap_or_default()
}

pub async fn toggle_favourite(
    db: &Database,
    user_id: &ObjectId,
    index: &i64,
) -> Result<(), AppError> {
    let collection = db.collection::<User>("users");

    match get_user_by_id(db, user_id).await {
        Some(_) => {
            collection
                .update_one(
                    doc! { "_id": user_id },
                    vec![doc! {
                        "$set": {
                            "favourites": {
                                "$cond": {
                                    "if": { "$in": [index, "$favourites"] },
                                    "then": {
                                        "$filter": {
                                            "input": "$favourites",
                                            "as": "item",
                                            "cond": { "$ne": ["$$item", index] },
                                        }
                                    },
                                    "else": { "$concatArrays": ["$favourites", [index]] },
                                }
                            }
                        }
                    }],
                )
                .await?;
        }
        None => return Err(AppError::NotFound),
    }

    Ok(())
}

pub async fn notification(db: &Database, user_id: &ObjectId, notify: bool) -> Result<(), AppError> {
    let collection = db.collection::<User>("users");

    let result = collection
        .update_one(
            doc! { "_id": user_id },
            doc! { "$set": { "notify": notify } },
        )
        .await?;

    if result.matched_count == 0 {
        return Err(AppError::NotFound);
    }

    Ok(())
}

pub async fn update_password(
    db: &Database,
    user_id: &ObjectId,
    hashed_password: &str,
) -> Result<(), AppError> {
    let collection = db.collection::<User>("users");

    let result = collection
        .update_one(
            doc! { "_id": user_id },
            doc! { "$set": { "password": hashed_password } },
        )
        .await?;

    if result.matched_count == 0 {
        return Err(AppError::NotFound);
    }

    Ok(())
}

pub async fn logout(db: &Database, session_id: &str) -> Result<(), AppError> {
    let collection = db.collection::<Session>("sessions");

    collection
        .delete_one(doc! { "session_id": session_id })
        .await?;
    Ok(())
}

pub async fn get_user_by_session_id(db: &Database, session_id: &str) -> Result<Session, AppError> {
    let collection = db.collection::<Session>("sessions");

    match collection
        .find_one(doc! {
            "session_id": session_id,
            "expiresAfter": { "$gt": DateTime::now() },
        })
        .await?
    {
        Some(session) => Ok(session),
        None => Err(AppError::NotFound),
    }
}

pub async fn update_expiration(db: Database, session_id: String) -> Result<(), AppError> {
    let collection = db.collection::<Session>("sessions");

    let expires_after =
        DateTime::from_system_time(SystemTime::now() + Duration::from_secs(ONE_MONTH));
    collection
        .update_one(
            doc! { "session_id": &session_id },
            doc! { "$set": { "expiresAfter": expires_after }},
        )
        .await?;

    Ok(())
}

pub async fn delete_user(db: &Database, user_id: &ObjectId) -> Result<(), AppError> {
    delete_sessions_for_user(db, user_id).await?;
    db.collection::<User>("users")
        .delete_one(doc! { "_id": user_id })
        .await?;
    Ok(())
}

pub async fn delete_sessions_for_user(db: &Database, user_id: &ObjectId) -> Result<(), AppError> {
    let collection = db.collection::<Session>("sessions");
    collection.delete_many(doc! { "user_id": user_id }).await?;
    Ok(())
}

pub async fn store_session(db: &Database, session: Session) -> Result<(), AppError> {
    let collection = db.collection::<Session>("sessions");

    collection.insert_one(session).await?;
    Ok(())
}
