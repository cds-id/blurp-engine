use crate::models::*;
use crate::wishlist::WishlistService;
use crate::extractors::OptionalAuthUser;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use blurp_core::error::AppError;
use blurp_core::response::{ApiResponse, WithStatus};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct WishlistResponse {
    pub items: Vec<WishlistItemDetail>,
}

#[derive(Clone)]
pub struct WishlistState {
    pub service: WishlistService,
}

#[derive(Debug, Deserialize)]
pub struct SessionQuery {
    pub session_id: Option<String>,
}

/// GET /api/wishlist
pub async fn get_wishlist(
    State(state): State<WishlistState>,
    OptionalAuthUser(user): OptionalAuthUser,
    Query(q): Query<SessionQuery>,
) -> Response {
    match user {
        Some(user_id) => {
            match state.service.get_wishlist(user_id).await {
                Ok(items) => ApiResponse::success(WishlistResponse { items }).into_response(),
                Err(e) => e.into_response(),
            }
        }
        None => {
            let session_id = q.session_id.unwrap_or_else(|| "guest".to_string());
            match state.service.get_guest_wishlist(&session_id).await {
                Ok(items) => ApiResponse::success(WishlistResponse { items }).into_response(),
                Err(e) => e.into_response(),
            }
        }
    }
}

/// POST /api/wishlist
pub async fn add_to_wishlist(
    State(state): State<WishlistState>,
    OptionalAuthUser(user): OptionalAuthUser,
    Query(q): Query<SessionQuery>,
    Json(req): Json<AddWishlistRequest>,
) -> Response {
    match user {
        Some(user_id) => {
            // Logged-in user
            match state.service.add_item(user_id, req.variant_id).await {
                Ok(_) => WithStatus(
                    StatusCode::CREATED,
                    ApiResponse::success(serde_json::json!({"added": true})),
                ).into_response(),
                Err(e) => e.into_response(),
            }
        }
        None => {
            // Guest user
            let session_id = q.session_id.unwrap_or_else(|| "guest".to_string());
            match state.service.add_guest_item(&session_id, req.variant_id).await {
                Ok(_) => WithStatus(
                    StatusCode::CREATED,
                    ApiResponse::success(serde_json::json!({"added": true})),
                ).into_response(),
                Err(e) => e.into_response(),
            }
        }
    }
}

/// DELETE /api/wishlist
pub async fn remove_from_wishlist(
    State(state): State<WishlistState>,
    OptionalAuthUser(user): OptionalAuthUser,
    Query(q): Query<SessionQuery>,
    Json(req): Json<RemoveWishlistRequest>,
) -> Response {
    match user {
        Some(user_id) => {
            // Logged-in user
            match state.service.remove_item(user_id, req.variant_id).await {
                Ok(_) => ApiResponse::success(serde_json::json!({"removed": true})).into_response(),
                Err(e) => e.into_response(),
            }
        }
        None => {
            // Guest user
            let session_id = q.session_id.unwrap_or_else(|| "guest".to_string());
            match state.service.remove_guest_item(&session_id, req.variant_id).await {
                Ok(_) => ApiResponse::success(serde_json::json!({"removed": true})).into_response(),
                Err(e) => e.into_response(),
            }
        }
    }
}

/// DELETE /api/wishlist/clear
pub async fn clear_wishlist(
    State(state): State<WishlistState>,
    OptionalAuthUser(user): OptionalAuthUser,
    Query(q): Query<SessionQuery>,
) -> Response {
    match user {
        Some(user_id) => {
            // Logged-in user
            match state.service.clear_wishlist(user_id).await {
                Ok(_) => ApiResponse::success(serde_json::json!({"cleared": true})).into_response(),
                Err(e) => e.into_response(),
            }
        }
        None => {
            // Guest user
            let session_id = q.session_id.unwrap_or_else(|| "guest".to_string());
            match state.service.clear_guest_wishlist(&session_id).await {
                Ok(_) => ApiResponse::success(serde_json::json!({"cleared": true})).into_response(),
                Err(e) => e.into_response(),
            }
        }
    }
}

/// POST /api/wishlist/merge
/// Merge guest wishlist into user wishlist (called after login)
pub async fn merge_wishlist(
    State(state): State<WishlistState>,
    OptionalAuthUser(user): OptionalAuthUser,
    Query(q): Query<SessionQuery>,
) -> Response {
    let user_id = match user {
        Some(id) => id,
        None => return AppError::Unauthorized.into_response(),
    };

    let session_id = match q.session_id {
        Some(s) => s,
        None => return AppError::BadRequest("session_id required".into()).into_response(),
    };

    match state.service.merge_guest_wishlist(user_id, &session_id).await {
        Ok(merged) => ApiResponse::success(serde_json::json!({"merged": merged})).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/wishlist/check/:variant_id
pub async fn check_in_wishlist(
    State(state): State<WishlistState>,
    OptionalAuthUser(user): OptionalAuthUser,
    axum::extract::Path(variant_id): axum::extract::Path<Uuid>,
) -> Response {
    let user_id = match user {
        Some(id) => id,
        None => return ApiResponse::success(serde_json::json!({"in_wishlist": false})).into_response(),
    };

    match state.service.is_in_wishlist(user_id, variant_id).await {
        Ok(exists) => ApiResponse::success(serde_json::json!({"in_wishlist": exists})).into_response(),
        Err(e) => e.into_response(),
    }
}
