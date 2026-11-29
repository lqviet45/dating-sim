use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use rand::Rng;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    routes::me::{load_me, MeResponse},
    AppState,
};

/// No 0/O, 1/I/L, so codes are easy to read aloud and type.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const CODE_LEN: usize = 8;
const INVITE_TTL_HOURS: i64 = 24;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", axum::routing::patch(update_couple).delete(leave_couple))
        .route("/invite", get(get_invite).post(create_invite).delete(cancel_invite))
        .route("/join", post(join))
}

#[derive(Serialize)]
pub struct InviteView {
    code: String,
    expires_at: DateTime<Utc>,
}

fn new_code() -> String {
    let mut rng = rand::thread_rng();
    (0..CODE_LEN).map(|_| CODE_ALPHABET[rng.gen_range(0..CODE_ALPHABET.len())] as char).collect()
}

/// Accepts "abcd-efgh", "ABCD EFGH" etc.
fn normalize_code(code: &str) -> String {
    code.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

async fn is_in_couple(db: &sqlx::PgPool, user_id: Uuid) -> AppResult<bool> {
    let row: Option<(Uuid,)> = sqlx::query_as("SELECT couple_id FROM couple_members WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(db)
        .await?;
    Ok(row.is_some())
}

async fn get_invite(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<Option<InviteView>>> {
    let row: Option<(String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT code, expires_at FROM couple_invites WHERE inviter_id = $1 AND expires_at > now()",
    )
    .bind(user.id)
    .fetch_optional(&state.db)
    .await?;
    Ok(Json(row.map(|(code, expires_at)| InviteView { code, expires_at })))
}

/// Creates a fresh invite code, replacing any previous one.
async fn create_invite(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<(StatusCode, Json<InviteView>)> {
    if is_in_couple(&state.db, user.id).await? {
        return Err(AppError::Conflict("you are already in a couple"));
    }
    let expires_at = Utc::now() + Duration::hours(INVITE_TTL_HOURS);
    // Retry on the (very unlikely) chance of a code collision.
    for _ in 0..5 {
        let code = new_code();
        let res = sqlx::query(
            "INSERT INTO couple_invites (code, inviter_id, expires_at) VALUES ($1, $2, $3)
             ON CONFLICT (inviter_id) DO UPDATE SET code = EXCLUDED.code,
                 expires_at = EXCLUDED.expires_at, created_at = now()",
        )
        .bind(&code)
        .bind(user.id)
        .bind(expires_at)
        .execute(&state.db)
        .await;
        match res {
            Ok(_) => return Ok((StatusCode::CREATED, Json(InviteView { code, expires_at }))),
            Err(sqlx::Error::Database(e)) if e.constraint() == Some("couple_invites_pkey") => continue,
            Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => return Err(AppError::Unauthorized),
            Err(e) => return Err(e.into()),
        }
    }
    Err(AppError::Internal(anyhow::anyhow!("could not generate a unique invite code")))
}

async fn cancel_invite(State(state): State<AppState>, user: AuthUser) -> AppResult<StatusCode> {
    sqlx::query("DELETE FROM couple_invites WHERE inviter_id = $1")
        .bind(user.id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct JoinRequest {
    code: String,
}

async fn join(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<JoinRequest>,
) -> AppResult<Json<MeResponse>> {
    let code = normalize_code(&req.code);
    if code.len() != CODE_LEN {
        return Err(AppError::BadRequest("invite code must be 8 characters"));
    }

    let mut tx = state.db.begin().await?;
    // Lock the invite so two people can't redeem the same code at once.
    let invite: Option<(Uuid, DateTime<Utc>)> = sqlx::query_as(
        "SELECT inviter_id, expires_at FROM couple_invites WHERE code = $1 FOR UPDATE",
    )
    .bind(&code)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((inviter_id, expires_at)) = invite else {
        return Err(AppError::NotFound("invite code not found"));
    };
    if expires_at <= Utc::now() {
        return Err(AppError::NotFound("invite code has expired"));
    }
    if inviter_id == user.id {
        return Err(AppError::BadRequest("you can't use your own invite code"));
    }

    let couple_id = Uuid::new_v4();
    sqlx::query("INSERT INTO couples (id) VALUES ($1)")
        .bind(couple_id)
        .execute(&mut *tx)
        .await?;
    // couple_members.user_id is the primary key, so this fails if either
    // person is already in a couple, even under concurrent requests.
    let res = sqlx::query("INSERT INTO couple_members (user_id, couple_id) VALUES ($1, $3), ($2, $3)")
        .bind(inviter_id)
        .bind(user.id)
        .bind(couple_id)
        .execute(&mut *tx)
        .await;
    match res {
        Ok(_) => {}
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(AppError::Conflict("you or your partner is already in a couple"));
        }
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => return Err(AppError::Unauthorized),
        Err(e) => return Err(e.into()),
    }
    sqlx::query("DELETE FROM couple_invites WHERE inviter_id = ANY($1)")
        .bind(vec![inviter_id, user.id])
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    tracing::info!(%couple_id, "couple created");
    Ok(Json(load_me(&state, user.id).await?))
}

#[derive(Deserialize)]
pub struct UpdateCoupleRequest {
    started_on: Option<NaiveDate>,
}

async fn update_couple(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<UpdateCoupleRequest>,
) -> AppResult<Json<MeResponse>> {
    if req.started_on.is_some_and(|d| d > Utc::now().date_naive()) {
        return Err(AppError::BadRequest("start date can't be in the future"));
    }
    let res = sqlx::query(
        "UPDATE couples SET started_on = $1
         WHERE id = (SELECT couple_id FROM couple_members WHERE user_id = $2)",
    )
    .bind(req.started_on)
    .bind(user.id)
    .execute(&state.db)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("you are not in a couple"));
    }
    Ok(Json(load_me(&state, user.id).await?))
}

/// Either partner can end the couple. Both accounts become single again.
async fn leave_couple(State(state): State<AppState>, user: AuthUser) -> AppResult<StatusCode> {
    let res = sqlx::query(
        "DELETE FROM couples WHERE id = (SELECT couple_id FROM couple_members WHERE user_id = $1)",
    )
    .bind(user.id)
    .execute(&state.db)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("you are not in a couple"));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_normalization() {
        assert_eq!(normalize_code("abcd-efgh"), "ABCDEFGH");
        assert_eq!(normalize_code(" ab cd ef gh "), "ABCDEFGH");
    }

    #[test]
    fn codes_use_alphabet() {
        let code = new_code();
        assert_eq!(code.len(), CODE_LEN);
        assert!(code.bytes().all(|b| CODE_ALPHABET.contains(&b)));
    }
}
