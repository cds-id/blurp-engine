use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum_extra::headers::{Authorization, authorization::Bearer};
use axum_extra::TypedHeader;
use blurp_auth::JwtService;
use blurp_core::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

/// Verify admin access and return user_id
pub async fn verify_admin(
    pool: &PgPool,
    token: &str,
) -> Result<Uuid, AppError> {
    // Verify JWT
    let jwt_secret = dotenvy::var("BLURP__AUTH__JWT_SECRET")
        .unwrap_or_else(|_| "default-secret-change-me".to_string());
    let jwt_svc = JwtService::new(jwt_secret, 900);
    let claims = jwt_svc.verify(token)?;
    
    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::Unauthorized)?;

    // Check if user is admin
    let is_admin = sqlx::query_scalar::<_, bool>(
        "SELECT is_admin FROM auth.users WHERE id = $1"
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(AppError::Database)?
    .unwrap_or(false);

    if !is_admin {
        return Err(AppError::Forbidden);
    }

    Ok(user_id)
}

/// Helper macro for admin handlers
/// Usage in handlers: let _admin_id = require_admin!(pool, auth);
#[macro_export]
macro_rules! require_admin {
    ($pool:expr, $auth:expr) => {
        match $crate::middleware::verify_admin(&$pool, $auth.token()).await {
            Ok(id) => id,
            Err(e) => return e.into_response(),
        }
    };
}
