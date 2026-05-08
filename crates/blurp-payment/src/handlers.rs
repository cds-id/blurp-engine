use crate::models::*;
use crate::payment::PaymentService;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::Json;
use axum_extra::TypedHeader;
use axum_extra::headers::{Authorization, authorization::Bearer};
use blurp_auth::JwtService;
use blurp_core::error::AppError;
use blurp_core::response::{ApiResponse, WithStatus};
use axum::http::StatusCode;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct PaymentState {
    pub db: PgPool,
    pub payment_service: PaymentService,
}

fn jwt_secret() -> String {
    dotenvy::var("BLURP__AUTH__JWT_SECRET")
        .unwrap_or_else(|_| "default-secret-change-me".to_string())
}

fn verify_jwt(token: &str) -> Result<Uuid, AppError> {
    let svc = JwtService::new(jwt_secret(), 900);
    let claims = svc.verify(token)?;
    Uuid::parse_str(&claims.sub).map_err(|_| AppError::Unauthorized)
}

/// POST /api/payments — create payment for an order
/// Accepts Bearer JWT (logged-in) or X-Guest-ID header (guest)
pub async fn create_payment(
    State(state): State<PaymentState>,
    bearer: Option<TypedHeader<Authorization<Bearer>>>,
    headers: axum::http::HeaderMap,
    Json(req): Json<CreatePaymentRequest>,
) -> Response {
    let guest_id = headers.get("x-guest-id").and_then(|v| v.to_str().ok());
    
    // Resolve auth: JWT user or guest
    let auth_context = match (bearer, guest_id) {
        (Some(auth), _) => {
            match verify_jwt(auth.token()) {
                Ok(id) => AuthContext::User(id),
                Err(e) => return e.into_response(),
            }
        }
        (None, Some(gid)) => AuthContext::Guest(gid.to_string()),
        (None, None) => {
            return AppError::BadRequest("Missing Authorization or X-Guest-ID header".to_string()).into_response();
        }
    };

    // Fetch order for verification
    let order = sqlx::query_as::<_, OrderForPayment>(
        "SELECT user_id, total_idr, order_number FROM orders.orders WHERE id = $1"
    )
    .bind(req.order_id)
    .fetch_optional(&state.db)
    .await;

    let order = match order {
        Ok(Some(o)) => o,
        Ok(None) => return AppError::NotFound("Order not found".into()).into_response(),
        Err(e) => return AppError::Database(e).into_response(),
    };

    // Verify ownership based on auth context
    match &auth_context {
        AuthContext::User(user_id) => {
            if order.user_id != Some(*user_id) {
                return AppError::Forbidden.into_response();
            }
        }
        AuthContext::Guest(gid) => {
            // For guest orders, user_id is None - verify via cart guest_id
            if order.user_id.is_some() {
                return AppError::Forbidden.into_response();
            }
            // Verify guest owns the cart that created this order
            let owns_order = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(
                    SELECT 1 FROM cart.carts c 
                    WHERE c.guest_id = $1 
                    AND EXISTS(SELECT 1 FROM orders.orders o WHERE o.id = $2 AND o.user_id IS NULL)
                )"
            )
            .bind(gid)
            .bind(req.order_id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(false);
            
            if !owns_order {
                return AppError::Forbidden.into_response();
            }
        }
    }

    let description = format!("Payment for order {}", order.order_number);
    match state.payment_service.create_payment(req.order_id, order.total_idr, description).await {
        Ok(payment) => WithStatus(StatusCode::CREATED, ApiResponse::success(payment)).into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(sqlx::FromRow)]
struct OrderForPayment {
    user_id: Option<Uuid>,
    total_idr: i32,
    order_number: String,
}

enum AuthContext {
    User(Uuid),
    Guest(String),
}

/// POST /api/payments/webhook — Xendit webhook callback
pub async fn webhook(
    State(state): State<PaymentState>,
    headers: axum::http::HeaderMap,
    Json(callback): Json<XenditWebhookCallback>,
) -> Response {
    // Verify X-Callback-Token header
    let expected_token = dotenvy::var("BLURP__PAYMENT__WEBHOOK_SECRET")
        .unwrap_or_default();
    
    let callback_token = headers
        .get("x-callback-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if !expected_token.is_empty() && callback_token != expected_token {
        tracing::warn!("Webhook rejected: invalid callback token");
        return AppError::Unauthorized.into_response();
    }

    tracing::info!("Xendit webhook: {} status={}", callback.id, callback.status);

    match state.payment_service.handle_webhook(callback).await {
        Ok(()) => ApiResponse::success(serde_json::json!({"received": true})).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/payments/:order_id — get payment status for order
/// Accepts Bearer JWT (logged-in) or X-Guest-ID header (guest)
pub async fn get_payment(
    State(state): State<PaymentState>,
    bearer: Option<TypedHeader<Authorization<Bearer>>>,
    headers: axum::http::HeaderMap,
    axum::extract::Path(order_id): axum::extract::Path<Uuid>,
) -> Response {
    let guest_id = headers.get("x-guest-id").and_then(|v| v.to_str().ok());
    
    // Resolve auth: JWT user or guest
    let auth_context = match (bearer, guest_id) {
        (Some(auth), _) => {
            match verify_jwt(auth.token()) {
                Ok(id) => AuthContext::User(id),
                Err(e) => return e.into_response(),
            }
        }
        (None, Some(gid)) => AuthContext::Guest(gid.to_string()),
        (None, None) => {
            return AppError::BadRequest("Missing Authorization or X-Guest-ID header".to_string()).into_response();
        }
    };

    // Verify order ownership
    let order = sqlx::query_as::<_, (Option<Uuid>,)>(
        "SELECT user_id FROM orders.orders WHERE id = $1"
    )
    .bind(order_id)
    .fetch_optional(&state.db)
    .await;

    let order = match order {
        Ok(Some(o)) => o,
        Ok(None) => return AppError::NotFound("Order not found".into()).into_response(),
        Err(e) => return AppError::Database(e).into_response(),
    };

    // Verify ownership based on auth context
    match &auth_context {
        AuthContext::User(user_id) => {
            if order.0 != Some(*user_id) {
                return AppError::Forbidden.into_response();
            }
        }
        AuthContext::Guest(gid) => {
            if order.0.is_some() {
                return AppError::Forbidden.into_response();
            }
            // Verify guest owns the cart that created this order
            let owns_order = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(
                    SELECT 1 FROM cart.carts c 
                    WHERE c.guest_id = $1 
                    AND EXISTS(SELECT 1 FROM orders.orders o WHERE o.id = $2 AND o.user_id IS NULL)
                )"
            )
            .bind(gid)
            .bind(order_id)
            .fetch_one(&state.db)
            .await
            .unwrap_or(false);
            
            if !owns_order {
                return AppError::Forbidden.into_response();
            }
        }
    }

    match state.payment_service.get_payment_by_order(order_id).await {
        Ok(payment) => ApiResponse::success(payment).into_response(),
        Err(e) => e.into_response(),
    }
}
