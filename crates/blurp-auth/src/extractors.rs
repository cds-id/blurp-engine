use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum_extra::headers::{Authorization, authorization::Bearer};
use axum_extra::TypedHeader;
use blurp_core::error::AppError;
use uuid::Uuid;

use crate::jwt::JwtService;

/// Extractor for authenticated user (required)
pub struct AuthUser(pub Uuid);

#[async_trait::async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let TypedHeader(Authorization(bearer)) = 
            TypedHeader::<Authorization<Bearer>>::from_request_parts(parts, state)
                .await
                .map_err(|_| AppError::Unauthorized.into_response())?;

        let secret = dotenvy::var("BLURP__AUTH__JWT_SECRET")
            .unwrap_or_else(|_| "default-secret-change-me".to_string());
        
        let jwt_service = JwtService::new(secret, 900);
        
        match jwt_service.verify(bearer.token()) {
            Ok(claims) => {
                let user_id = Uuid::parse_str(&claims.sub)
                    .map_err(|_| AppError::Unauthorized.into_response())?;
                Ok(AuthUser(user_id))
            }
            Err(_) => Err(AppError::Unauthorized.into_response()),
        }
    }
}

/// Extractor for optional authenticated user (guest or logged-in)
pub struct OptionalAuthUser(pub Option<Uuid>);

#[async_trait::async_trait]
impl<S> FromRequestParts<S> for OptionalAuthUser
where
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let auth_header = TypedHeader::<Authorization<Bearer>>::from_request_parts(parts, state).await;
        
        match auth_header {
            Ok(TypedHeader(Authorization(bearer))) => {
                let secret = dotenvy::var("BLURP__AUTH__JWT_SECRET")
                    .unwrap_or_else(|_| "default-secret-change-me".to_string());
                
                let jwt_service = JwtService::new(secret, 900);
                
                match jwt_service.verify(bearer.token()) {
                    Ok(claims) => {
                        if let Ok(user_id) = Uuid::parse_str(&claims.sub) {
                            Ok(OptionalAuthUser(Some(user_id)))
                        } else {
                            Ok(OptionalAuthUser(None))
                        }
                    }
                    Err(_) => Ok(OptionalAuthUser(None)),
                }
            }
            Err(_) => Ok(OptionalAuthUser(None)),
        }
    }
}
