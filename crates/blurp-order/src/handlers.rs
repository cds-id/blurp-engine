use crate::models::*;
use crate::order::OrderService;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use axum_extra::TypedHeader;
use axum_extra::headers::{Authorization, authorization::Bearer};
use blurp_auth::JwtService;
use blurp_core::error::AppError;
use blurp_core::response::{ApiResponse, Meta, WithStatus};
use blurp_notification::EmailService;
use blurp_payment::PaymentService;
use blurp_shipping::ShippingService;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

pub struct OrderState {
    pub db: PgPool,
    pub shipping_service: ShippingService,
    pub origin_district_id: i32,
    pub email: Option<Arc<EmailService>>,
    pub payment_service: PaymentService,
}

impl Clone for OrderState {
    fn clone(&self) -> Self {
        Self {
            db: self.db.clone(),
            shipping_service: self.shipping_service.clone(),
            origin_district_id: self.origin_district_id,
            email: self.email.clone(),
            payment_service: self.payment_service.clone(),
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
    bearer: Option<TypedHeader<Authorization<Bearer>>>,
    headers: axum::http::HeaderMap,
    Json(req): Json<CheckoutRequest>,
) -> Response {
    let guest_id = headers.get("x-guest-id").and_then(|v| v.to_str().ok());
    
    // Resolve user_id and cart_id
    let (user_id, cart_id) = match (bearer, guest_id) {
        // Authenticated user
        (Some(auth), _) => {
            let user_id = match verify_jwt(auth.token()) {
                Ok(id) => id,
                Err(e) => return e.into_response(),
            };
            let cart_svc = blurp_cart::CartService::new(state.db.clone());
            let cart_id = match cart_svc.ensure_user_cart(user_id).await {
                Ok(id) => id,
                Err(e) => return e.into_response(),
            };
            (Some(user_id), cart_id)
        },
        // Guest checkout
        (None, Some(gid)) => {
            let cart_svc = blurp_cart::CartService::new(state.db.clone());
            let cart_id = match cart_svc.ensure_guest_cart(gid).await {
                Ok(id) => id,
                Err(e) => return e.into_response(),
            };
            (None, cart_id)
        },
        // Neither auth nor guest ID
        (None, None) => {
            return AppError::BadRequest("Missing Authorization or X-Guest-ID header".to_string()).into_response();
        }
    };

    let email_for_notification = req.shipping_address.email.clone();
    let svc = OrderService::new(state.db, state.shipping_service, state.origin_district_id);
    
    match svc.checkout(user_id, cart_id, req).await {
        Ok(mut order) => {
            // Auto-create payment for guests
            if user_id.is_none() {
                let description = format!("Order {}", order.order.order_number);
                match state.payment_service.create_payment(
                    order.order.id,
                    order.order.total_idr,
                    description,
                ).await {
                    Ok(payment) => {
                        order.payment_url = Some(payment.payment_url);
                    }
                    Err(e) => {
                        tracing::error!("Failed to create payment for guest order {}: {:?}", order.order.id, e);
                        // Continue - order is created, payment can be retried
                    }
                }
            }

            // Send order confirmation email
            if let Some(ref email_svc) = state.email {
                if let Some(ref email) = email_for_notification {
                    let guest_token = order.guest_tracking_token.as_deref();
                    let _ = send_order_emails(email_svc, email, &order, guest_token).await;
                }
            }
            WithStatus(StatusCode::CREATED, ApiResponse::success(order)).into_response()
        }
        Err(e) => e.into_response(),
    }
}

async fn send_order_emails(
    email_svc: &EmailService,
    to_email: &str,
    order: &OrderDetail,
    guest_token: Option<&str>,
) {
    use blurp_notification::models::{OrderConfirmationData, OrderItemData, GuestTrackingData};
    
    // Build items list
    let items: Vec<OrderItemData> = order.items.iter().map(|item| {
        OrderItemData {
            product_name: item.product_name.clone(),
            variant_name: item.variant_name.clone(),
            quantity: item.quantity,
            price_idr: item.subtotal_idr as i64,
        }
    }).collect();
    
    // Extract name from shipping address JSON
    let shipping_json = &order.order.shipping_address;
    let name = shipping_json.get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Customer")
        .to_string();
    
    // Format shipping address
    let shipping_addr = format_shipping_address(shipping_json);
    
    // Build tracking link if guest token exists
    let base_url = dotenvy::var("BLURP__APP__BASE_URL")
        .unwrap_or_else(|_| "https://sorastore.com".to_string());
    let tracking_link = guest_token.map(|t| format!("{}/track?token={}", base_url, t));
    
    // Send order confirmation
    let data = OrderConfirmationData {
        name: name.clone(),
        order_number: order.order.order_number.clone(),
        total_idr: order.order.total_idr as i64,
        items,
        shipping_address: shipping_addr,
        tracking_link: tracking_link.clone(),
    };
    
    if let Err(e) = email_svc.send_order_confirmation(to_email, data).await {
        tracing::error!("Failed to send order confirmation: {:?}", e);
    }
    
    // Send guest tracking email if token exists
    if let Some(token) = guest_token {
        let data = GuestTrackingData {
            name,
            order_number: order.order.order_number.clone(),
            tracking_link: format!("{}/track?token={}", base_url, token),
        };
        if let Err(e) = email_svc.send_guest_tracking(to_email, data).await {
            tracing::error!("Failed to send guest tracking email: {:?}", e);
        }
    }
}

fn format_shipping_address(addr: &serde_json::Value) -> String {
    let name = addr.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let phone = addr.get("phone").and_then(|v| v.as_str()).unwrap_or("");
    let street = addr.get("street").and_then(|v| v.as_str()).unwrap_or("");
    let city = addr.get("city").and_then(|v| v.as_str()).unwrap_or("");
    let province = addr.get("province").and_then(|v| v.as_str()).unwrap_or("");
    let postal = addr.get("postal_code").and_then(|v| v.as_str()).unwrap_or("");
    
    format!("{name}\n{phone}\n{street}\n{city}, {province} {postal}")
}

/// GET /api/orders
#[derive(Debug, serde::Deserialize)]
pub struct ListOrdersQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub status: Option<String>,
}

pub async fn list_orders(
    State(state): State<OrderState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Query(query): Query<ListOrdersQuery>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).min(50).max(1);

    let svc = OrderService::new(state.db, state.shipping_service, state.origin_district_id);
    match svc.list_orders_paginated(user_id, query.status.as_deref(), page, per_page).await {
        Ok((orders, total)) => ApiResponse::success(orders)
            .with_meta(Meta::paginated(page, per_page, total))
            .into_response(),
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
            if order.order.user_id != Some(user_id) {
                return AppError::Forbidden.into_response();
            }
            ApiResponse::success(order).into_response()
        }
        Err(e) => e.into_response(),
    }
}

/// POST /api/orders/:id/cancel
pub async fn cancel_order(
    State(state): State<OrderState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(order_id): Path<Uuid>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let svc = OrderService::new(state.db, state.shipping_service, state.origin_district_id);
    match svc.cancel_order(user_id, order_id).await {
        Ok(order) => ApiResponse::success(order).into_response(),
        Err(e) => e.into_response(),
    }
}

/// POST /api/orders/:id/reorder
pub async fn reorder(
    State(state): State<OrderState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(order_id): Path<Uuid>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let svc = OrderService::new(state.db, state.shipping_service, state.origin_district_id);
    match svc.reorder(user_id, order_id).await {
        Ok(result) => ApiResponse::success(result).into_response(),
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
