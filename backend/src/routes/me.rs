use axum::{extract::State, Json};
use chrono::NaiveDate;
use serde::Serialize;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    AppState,
};

#[derive(Serialize)]
pub struct UserView {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
}

#[derive(Serialize)]
pub struct PartnerView {
    pub id: Uuid,
    pub display_name: String,
}

#[derive(Serialize)]
pub struct CoupleView {
    pub id: Uuid,
    pub started_on: Option<NaiveDate>,
    pub partner: PartnerView,
}

#[derive(Serialize)]
pub struct MeResponse {
    pub user: UserView,
    pub couple: Option<CoupleView>,
}

pub async fn me(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<MeResponse>> {
    Ok(Json(load_me(&state, user.id).await?))
}

pub async fn load_me(state: &AppState, user_id: Uuid) -> AppResult<MeResponse> {
    let user: Option<(Uuid, String, String)> =
        sqlx::query_as("SELECT id, email, display_name FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await?;
    // A valid token for a deleted user is treated as logged out.
    let (id, email, display_name) = user.ok_or(AppError::Unauthorized)?;

    let couple: Option<(Uuid, Option<NaiveDate>, Uuid, String)> = sqlx::query_as(
        "SELECT c.id, c.started_on, p.id, p.display_name
         FROM couple_members me
         JOIN couples c ON c.id = me.couple_id
         JOIN couple_members pm ON pm.couple_id = c.id AND pm.user_id <> me.user_id
         JOIN users p ON p.id = pm.user_id
         WHERE me.user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?;

    Ok(MeResponse {
        user: UserView { id, email, display_name },
        couple: couple.map(|(id, started_on, pid, pname)| CoupleView {
            id,
            started_on,
            partner: PartnerView { id: pid, display_name: pname },
        }),
    })
}
