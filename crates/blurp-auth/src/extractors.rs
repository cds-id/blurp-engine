use axum::{
    extract::FromRequestParts,
    http::request::Parts,
};
use blurp_core::error::AppError;
use serde::Deserialize;
use uuid::Uuid;

use crate::jwt::Claims;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: String,
}

#[async_trait::async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let cookie_header = parts
            .headers
            .get("cookie")
            .and_then(|h| h.to_str().ok())
            .unwrap_or("");

        let token = cookie_header
            .split("; ")
            .find(|c| c.starts_with("auth_token="))
            .and_then(|c| c.strip_prefix("auth_token="))
            .ok_or(AppError::Unauthorized)?;

        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() != 3 {
            return Err(AppError::Unauthorized);
        }

        let payload = base64::engine::general_purpose::STANDARD_NO_PAD
            .decode(parts[1])
            .map_err(|_| AppError::Unauthorized)?;
        let claims: Claims =
            serde_json::from_slice(&payload).map_err(|_| AppError::Unauthorized)?;

        Ok(AuthUser {
            id: Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)?,
            email: claims.email,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct MagicLinkRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    pub token: String,
    pub email: String,
}
