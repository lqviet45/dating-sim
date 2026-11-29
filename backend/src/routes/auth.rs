use axum::{extract::State, http::StatusCode, routing::post, Json, Router};
use axum_extra::extract::CookieJar;
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    auth::{clear_cookie, hash_password, session_cookie, verify_password},
    error::{AppError, AppResult},
    routes::me::{load_me, MeResponse},
    AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
}

#[derive(Deserialize)]
pub struct RegisterRequest {
    email: String,
    password: String,
    display_name: String,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    email: String,
    password: String,
}

fn normalize_email(email: &str) -> AppResult<String> {
    let email = email.trim().to_lowercase();
    let valid = email.len() <= 254
        && email.split_once('@').is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'));
    if !valid {
        return Err(AppError::BadRequest("invalid email"));
    }
    Ok(email)
}

async fn register(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(req): Json<RegisterRequest>,
) -> AppResult<(StatusCode, CookieJar, Json<MeResponse>)> {
    let email = normalize_email(&req.email)?;
    let display_name = req.display_name.trim();
    if display_name.is_empty() || display_name.chars().count() > 40 {
        return Err(AppError::BadRequest("display name must be 1-40 characters"));
    }
    if req.password.chars().count() < 8 || req.password.len() > 128 {
        return Err(AppError::BadRequest("password must be 8-128 characters"));
    }

    let hash = hash_password(&req.password)?;
    let id = Uuid::new_v4();
    let inserted = sqlx::query(
        "INSERT INTO users (id, email, password_hash, display_name) VALUES ($1, $2, $3, $4)
         ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(&email)
    .bind(&hash)
    .bind(display_name)
    .execute(&state.db)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::Conflict("email already registered"));
    }

    let me = load_me(&state, id).await?;
    Ok((StatusCode::CREATED, jar.add(session_cookie(&state, id)?), Json(me)))
}

async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(req): Json<LoginRequest>,
) -> AppResult<(CookieJar, Json<MeResponse>)> {
    let email = req.email.trim().to_lowercase();
    let row: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id, password_hash FROM users WHERE lower(email) = $1")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?;

    // Same error for unknown email and wrong password, so emails can't be probed.
    let Some((id, _)) = row.filter(|(_, hash)| verify_password(&req.password, hash)) else {
        return Err(AppError::BadRequest("wrong email or password"));
    };
    let me = load_me(&state, id).await?;
    Ok((jar.add(session_cookie(&state, id)?), Json(me)))
}

async fn logout(jar: CookieJar) -> (CookieJar, StatusCode) {
    (jar.add(clear_cookie()), StatusCode::NO_CONTENT)
}
