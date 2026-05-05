use axum::{
    extract::{State, Json},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use blurp_core::response::ApiResponse;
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
                (
                    StatusCode::OK,
                    Json(ApiResponse::success(MagicLinkResponse {
                        message: "Magic link sent to email".to_string(),
                    })),
                ).into_response()
            }
            Err(e) => {
                tracing::error!("Failed to create magic link: {:?}", e);
                (
                    StatusCode::BAD_REQUEST,
                    Json(ApiResponse::<()>::error(e.to_string())),
                ).into_response()
            }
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
                match user_service.get_or_create(&req.email).await {
                    Ok(user_id) => {
                        match jwt_service.issue(user_id, req.email.clone()) {
                            Ok(token) => {
                                (
                                    StatusCode::OK,
                                    Json(ApiResponse::success(AuthResponse {
                                        access_token: token,
                                        user_id: user_id.to_string(),
                                        email: req.email,
                                    })),
                                ).into_response()
                            }
                            Err(e) => {
                                (
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    Json(ApiResponse::<()>::error(e.to_string())),
                                ).into_response()
                            }
                        }
                    }
                    Err(e) => {
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(ApiResponse::<()>::error(e.to_string())),
                        ).into_response()
                    }
                }
            }
            Ok(false) => {
                (
                    StatusCode::UNAUTHORIZED,
                    Json(ApiResponse::<()>::error("Invalid or expired token".to_string())),
                ).into_response()
            }
            Err(e) => {
                (
                    StatusCode::BAD_REQUEST,
                    Json(ApiResponse::<()>::error(e.to_string())),
                ).into_response()
            }
        }
    }

    /// POST /api/auth/register
    pub async fn register(
        State(state): State<AppState>,
        Json(req): Json<RegisterRequest>,
    ) -> Response {
        let reg_service = RegistrationService::new(state.db.clone());
        let jwt_service = JwtService::new(state.config.auth.jwt_secret.clone(), 900);

        match reg_service
            .register_with_password(&req.email, &req.username, &req.password, req.name.as_deref())
            .await
        {
            Ok(user_id) => {
                match jwt_service.issue(user_id, req.email.clone()) {
                    Ok(token) => {
                        (
                            StatusCode::CREATED,
                            Json(ApiResponse::success(AuthResponse {
                                access_token: token,
                                user_id: user_id.to_string(),
                                email: req.email,
                            })),
                        ).into_response()
                    }
                    Err(e) => {
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(ApiResponse::<()>::error(e.to_string())),
                        ).into_response()
                    }
                }
            }
            Err(e) => {
                (
                    StatusCode::BAD_REQUEST,
                    Json(ApiResponse::<()>::error(e.to_string())),
                ).into_response()
            }
        }
    }

    /// POST /api/auth/login
    pub async fn login(
        State(state): State<AppState>,
        Json(req): Json<LoginRequest>,
    ) -> Response {
        let reg_service = RegistrationService::new(state.db.clone());
        let jwt_service = JwtService::new(state.config.auth.jwt_secret.clone(), 900);

        match reg_service.get_by_username(&req.username).await {
            Ok(Some((user_id, password_hash))) => {
                match PasswordService::verify_password(&req.password, &password_hash) {
                    Ok(true) => {
                        let user_service = UserService::new(state.db.clone());
                        match user_service.get_by_id(user_id).await {
                            Ok(Some((_id, email))) => {
                                match jwt_service.issue(user_id, email.clone()) {
                                    Ok(token) => {
                                        (
                                            StatusCode::OK,
                                            Json(ApiResponse::success(AuthResponse {
                                                access_token: token,
                                                user_id: user_id.to_string(),
                                                email,
                                            })),
                                        ).into_response()
                                    }
                                    Err(e) => {
                                        (
                                            StatusCode::INTERNAL_SERVER_ERROR,
                                            Json(ApiResponse::<()>::error(e.to_string())),
                                        ).into_response()
                                    }
                                }
                            }
                            _ => {
                                (
                                    StatusCode::UNAUTHORIZED,
                                    Json(ApiResponse::<()>::error("User not found".to_string())),
                                ).into_response()
                            }
                        }
                    }
                    Ok(false) => {
                        (
                            StatusCode::UNAUTHORIZED,
                            Json(ApiResponse::<()>::error("Invalid credentials".to_string())),
                        ).into_response()
                    }
                    Err(e) => {
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(ApiResponse::<()>::error(e.to_string())),
                        ).into_response()
                    }
                }
            }
            Ok(None) => {
                (
                    StatusCode::UNAUTHORIZED,
                    Json(ApiResponse::<()>::error("Invalid credentials".to_string())),
                ).into_response()
            }
            Err(e) => {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ApiResponse::<()>::error(e.to_string())),
                ).into_response()
            }
        }
    }

    /// POST /api/auth/logout
    pub async fn logout(
        State(_state): State<AppState>,
        Json(_req): Json<LogoutRequest>,
    ) -> Response {
        (
            StatusCode::OK,
            Json(ApiResponse::success(serde_json::json!({"message": "Logged out"}))),
        ).into_response()
    }
}
