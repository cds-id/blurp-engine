use crate::cart::CartService;
use crate::models::*;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use axum_extra::TypedHeader;
use axum_extra::headers::{Authorization, authorization::Bearer};
use blurp_auth::{Claims, JwtService};
use blurp_core::error::AppError;
use blurp_core::response::{ApiResponse, WithStatus};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

// ─── Cart Handlers ─────────────────────────────────────────

/// GET /api/cart
pub async fn get_cart(
    State(db): State<PgPool>,
    bearer: Option<TypedHeader<Authorization<Bearer>>>,
    headers: axum::http::HeaderMap,
) -> Response {
    let guest_id = headers.get("x-guest-id").and_then(|v| v.to_str().ok());
    let cart_id = match resolve_cart_id(&db, bearer.as_ref(), guest_id).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };
    let svc = CartService::new(db);
    match svc.get_summary(cart_id).await {
        Ok(summary) => ApiResponse::success(CartResponse { summary, meta: None }).into_response(),
        Err(e) => e.into_response(),
    }
}

/// POST /api/cart/items
pub async fn add_item(
    State(db): State<PgPool>,
    bearer: Option<TypedHeader<Authorization<Bearer>>>,
    guest_id: axum::http::HeaderMap,
    Json(req): Json<AddCartItem>,
) -> Response {
    let guest_id_str = guest_id.get("x-guest-id").and_then(|v| v.to_str().ok());
    let cart_id = match resolve_cart_id(&db, bearer.as_ref(), guest_id_str).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };
    let svc = CartService::new(db);
    match svc.add_item(cart_id, req.variant_id, req.quantity).await {
        Ok(item) => WithStatus(StatusCode::CREATED, ApiResponse::success(item)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// PUT /api/cart/items/:id
pub async fn update_item(
    State(db): State<PgPool>,
    Path(item_id): Path<Uuid>,
    Json(req): Json<UpdateCartItem>,
) -> Response {
    let svc = CartService::new(db);
    match svc.update_quantity(item_id, req.quantity).await {
        Ok(()) => ApiResponse::success(serde_json::json!({"updated": true})).into_response(),
        Err(e) => e.into_response(),
    }
}

/// DELETE /api/cart/items/:id
pub async fn remove_item(
    State(db): State<PgPool>,
    Path(item_id): Path<Uuid>,
) -> Response {
    let svc = CartService::new(db);
    match svc.remove_item(item_id).await {
        Ok(()) => (StatusCode::NO_CONTENT, "").into_response(),
        Err(e) => e.into_response(),
    }
}

/// DELETE /api/cart
pub async fn clear_cart(
    State(db): State<PgPool>,
    bearer: Option<TypedHeader<Authorization<Bearer>>>,
    headers: axum::http::HeaderMap,
) -> Response {
    let guest_id = headers.get("x-guest-id").and_then(|v| v.to_str().ok());
    let cart_id = match resolve_cart_id(&db, bearer.as_ref(), guest_id).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };
    let svc = CartService::new(db);
    match svc.clear_cart(cart_id).await {
        Ok(()) => (StatusCode::NO_CONTENT, "").into_response(),
        Err(e) => e.into_response(),
    }
}

/// POST /api/cart/wishlist
pub async fn toggle_wishlist(
    State(db): State<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Json(req): Json<ToggleWishlistRequest>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };
    let svc = CartService::new(db);
    match svc.toggle_wishlist(user_id, req.product_id).await {
        Ok(is_added) => ApiResponse::success(serde_json::json!({
            "is_wishlisted": is_added,
            "product_id": req.product_id,
        })).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/cart/wishlist
pub async fn get_wishlist(
    State(db): State<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };
    let svc = CartService::new(db);
    match svc.get_wishlist(user_id).await {
        Ok(items) => ApiResponse::success(items).into_response(),
        Err(e) => e.into_response(),
    }
}

// ─── Helpers ───────────────────────────────────────────────

fn jwt_secret() -> String {
    dotenvy::var("BLURP__AUTH__JWT_SECRET")
        .unwrap_or_else(|_| "default-secret-change-me".to_string())
}

fn verify_jwt(token: &str) -> Result<Uuid, AppError> {
    let svc = JwtService::new(jwt_secret(), 900);
    let claims = svc.verify(token)?;
    Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)
}

async fn resolve_cart_id(
    db: &PgPool,
    bearer: Option<&TypedHeader<Authorization<Bearer>>>,
    guest_id: Option<&str>,
) -> Result<Uuid, AppError> {
    let svc = CartService::new(db.clone());

    if let Some(bh) = bearer {
        let svc_jwt = JwtService::new(jwt_secret(), 900);
        if let Ok(claims) = svc_jwt.verify(bh.token()) {
            if let Ok(user_id) = Uuid::parse_str(&claims.sub) {
                return svc.ensure_user_cart(user_id).await;
            }
        }
    }

    // Guest fallback — use client-provided guest ID or reject
    match guest_id {
        Some(id) if !id.is_empty() => svc.ensure_guest_cart(id).await,
        _ => Err(AppError::BadRequest("Missing X-Guest-ID header for guest cart".to_string())),
    }
}

#[derive(Debug, Deserialize)]
pub struct ToggleWishlistRequest {
    product_id: Uuid,
}
