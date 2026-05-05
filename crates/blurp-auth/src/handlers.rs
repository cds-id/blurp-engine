use axum::{
    extract::{State, Json},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use blurp_core::error::AppError;
use blurp_core::response::{ApiResponse, WithStatus};
use crate::AppState;
use crate::{JwtService, MagicLinkService, UserService, PasswordService, RegistrationService};

#[derive(Debug, Serialize, Deserialize)]
pub struct MagicLinkRequest {
    pub email: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MagicLinkResponse {
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CallbackRequest {
    pub email: String,
    pub token: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub user_id: String,
    pub email: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub username: String,
    pub password: String,
    pub name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LogoutRequest {
    pub token: String,
}

pub struct AuthHandlers;

impl AuthHandlers {
    /// POST /api/auth/magic-link
    pub async fn request_magic_link(
        State(state): State<AppState>,
        Json(req): Json<MagicLinkRequest>,
    ) -> Response {
        let magic_link_service = MagicLinkService::new(state.db.clone(), 900);

        match magic_link_service.create(&req.email).await {
            Ok(token) => {
                tracing::info!("Magic link token for {}: {}", req.email, token);
                ApiResponse::success(MagicLinkResponse {
                    message: "Magic link sent to email".to_string(),
                }).into_response()
            }
            Err(e) => AppError::BadRequest(e.to_string()).into_response(),
        }
    }

    /// POST /api/auth/callback
    pub async fn magic_link_callback(
        State(state): State<AppState>,
        Json(req): Json<CallbackRequest>,
    ) -> Response {
        let magic_link_service = MagicLinkService::new(state.db.clone(), 900);
        let user_service = UserService::new(state.db.clone());
        let jwt_service = JwtService::new(state.config.auth.jwt_secret.clone(), 900);

        match magic_link_service.verify(&req.email, &req.token).await {
            Ok(true) => {
                let user_id = match user_service.get_or_create(&req.email).await {
                    Ok(id) => id,
                    Err(e) => return AppError::Internal(e.to_string()).into_response(),
                };
                match jwt_service.issue(user_id, req.email.clone()) {
                    Ok(token) => ApiResponse::success(AuthResponse {
                        access_token: token,
                        user_id: user_id.to_string(),
                        email: req.email,
                    }).into_response(),
                    Err(e) => AppError::Internal(e.to_string()).into_response(),
                }
            }
            Ok(false) => AppError::Unauthorized.into_response(),
            Err(e) => AppError::BadRequest(e.to_string()).into_response(),
        }
    }

    /// POST /api/auth/register
    pub async fn register(
        State(state): State<AppState>,
        Json(req): Json<RegisterRequest>,
    ) -> Response {
        let reg_service = RegistrationService::new(state.db.clone());
        let jwt_service = JwtService::new(state.config.auth.jwt_secret.clone(), 900);

        let user_id = match reg_service
            .register_with_password(&req.email, &req.username, &req.password, req.name.as_deref())
            .await
        {
            Ok(id) => id,
            Err(e) => return AppError::BadRequest(e.to_string()).into_response(),
        };

        match jwt_service.issue(user_id, req.email.clone()) {
            Ok(token) => WithStatus(
                StatusCode::CREATED,
                ApiResponse::success(AuthResponse {
                    access_token: token,
                    user_id: user_id.to_string(),
                    email: req.email,
                }),
            ).into_response(),
            Err(e) => AppError::Internal(e.to_string()).into_response(),
        }
    }

    /// POST /api/auth/login
    pub async fn login(
        State(state): State<AppState>,
        Json(req): Json<LoginRequest>,
    ) -> Response {
        let reg_service = RegistrationService::new(state.db.clone());
        let jwt_service = JwtService::new(state.config.auth.jwt_secret.clone(), 900);

        let (user_id, password_hash) = match reg_service.get_by_username(&req.username).await {
            Ok(Some(pair)) => pair,
            Ok(None) => return AppError::Unauthorized.into_response(),
            Err(e) => return AppError::Internal(e.to_string()).into_response(),
        };

        match PasswordService::verify_password(&req.password, &password_hash) {
            Ok(true) => {}
            Ok(false) => return AppError::Unauthorized.into_response(),
            Err(e) => return AppError::Internal(e.to_string()).into_response(),
        }

        let user_service = UserService::new(state.db.clone());
        let email = match user_service.get_by_id(user_id).await {
            Ok(Some((_id, email))) => email,
            _ => return AppError::Unauthorized.into_response(),
        };

        match jwt_service.issue(user_id, email.clone()) {
            Ok(token) => ApiResponse::success(AuthResponse {
                access_token: token,
                user_id: user_id.to_string(),
                email,
            }).into_response(),
            Err(e) => AppError::Internal(e.to_string()).into_response(),
        }
    }

    /// POST /api/auth/logout
    pub async fn logout(
        State(_state): State<AppState>,
        Json(_req): Json<LogoutRequest>,
    ) -> Response {
        ApiResponse::success(serde_json::json!({"message": "Logged out"})).into_response()
    }
}
