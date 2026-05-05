use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use blurp_core::error::AppError;
use serde_json::json;

use crate::{
    extractors::{CallbackQuery, MagicLinkRequest},
    AuthState,
};

pub async fn send_magic_link(
    State(state): State<AuthState>,
    Json(req): Json<MagicLinkRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    let token = state.magic_link.create(&req.email).await?;
    let link = format!("{}/auth/callback?token={}&email={}", state.app_url, token, req.email);
    state.email.send_magic_link(&req.email, &link).await?;

    Ok(Json(json!({
        "message": "Magic link sent to your email"
    })))
}

pub async fn callback(
    State(state): State<AuthState>,
    Query(query): Query<CallbackQuery>,
) -> Result<Response, AppError> {
    let valid = state.magic_link.verify(&query.email, &query.token).await?;
    if !valid {
        return Err(AppError::BadRequest("Invalid or expired token".to_string()));
    }

    let user_id = state.user.get_or_create(&query.email).await?;
    let jwt = state.jwt.issue(user_id, query.email)?;

    Ok((
        StatusCode::FOUND,
        [
            ("Location", "/"),
            ("Set-Cookie", &format!("auth_token={}; HttpOnly; Path=/; Max-Age=900", jwt)),
        ],
    )
        .into_response())
}

pub async fn logout(State(_state): State<AuthState>) -> Result<Json<serde_json::Value>, AppError> {
    Ok(Json(json!({
        "message": "Logged out"
    })))
}
