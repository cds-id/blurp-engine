use crate::models::*;
use crate::order::OrderService;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use axum_extra::TypedHeader;
use axum_extra::headers::{Authorization, authorization::Bearer};
use blurp_auth::JwtService;
use blurp_core::error::AppError;
use blurp_core::response::{ApiResponse, WithStatus};
use blurp_shipping::ShippingService;
use sqlx::PgPool;
use uuid::Uuid;

pub struct OrderState {
    pub db: PgPool,
    pub shipping_service: ShippingService,
    pub origin_district_id: i32,
}

impl Clone for OrderState {
    fn clone(&self) -> Self {
        Self {
            db: self.db.clone(),
            shipping_service: self.shipping_service.clone(),
            origin_district_id: self.origin_district_id,
        }
    }
}

// ─── Checkout & Orders ─────────────────────────────────────

/// POST /api/orders/shipping-quote — calculate shipping options
pub async fn shipping_quote(
    State(state): State<OrderState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Json(req): Json<ShippingQuoteRequest>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let svc = OrderService::new(state.db, state.shipping_service, state.origin_district_id);
    match svc.calculate_shipping_quote(user_id, req).await {
        Ok(quote) => ApiResponse::success(quote).into_response(),
        Err(e) => e.into_response(),
    }
}

/// POST /api/orders/checkout
pub async fn checkout(
    State(state): State<OrderState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Json(req): Json<CheckoutRequest>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    // Get user's cart
    let cart_svc = blurp_cart::CartService::new(state.db.clone());
    let cart_id = match cart_svc.ensure_user_cart(user_id).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let svc = OrderService::new(state.db, state.shipping_service, state.origin_district_id);
    match svc.checkout(user_id, cart_id, req).await {
        Ok(order) => WithStatus(StatusCode::CREATED, ApiResponse::success(order)).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/orders
pub async fn list_orders(
    State(state): State<OrderState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let svc = OrderService::new(state.db, state.shipping_service, state.origin_district_id);
    match svc.list_orders(user_id).await {
        Ok(orders) => ApiResponse::success(orders).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/orders/:id
pub async fn get_order(
    State(state): State<OrderState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(order_id): Path<Uuid>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let svc = OrderService::new(state.db, state.shipping_service, state.origin_district_id);
    match svc.get_order(order_id).await {
        Ok(order) => {
            // Verify ownership
            if order.order.user_id != user_id {
                return AppError::Forbidden.into_response();
            }
            ApiResponse::success(order).into_response()
        }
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

// ─── Guest Order Lookup ────────────────────────────────────

/// POST /api/orders/guest/lookup
pub async fn guest_order_lookup(
    State(state): State<OrderState>,
    Json(req): Json<GuestOrderLookupRequest>,
) -> Response {
    let svc = OrderService::new(state.db, state.shipping_service, state.origin_district_id);
    
    match svc.get_order_by_guest_token(&req.token).await {
        Ok(order) => ApiResponse::success(order).into_response(),
        Err(e) => e.into_response(),
    }
}
