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
pub async fn create_payment(
    State(state): State<PaymentState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Json(req): Json<CreatePaymentRequest>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    // Verify order ownership
    let order = sqlx::query_as::<_, (Uuid, i32, String)>(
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

    if order.0 != user_id {
        return AppError::Forbidden.into_response();
    }

    let description = format!("Payment for order {}", order.2);
    match state.payment_service.create_payment(req.order_id, order.1, description).await {
        Ok(payment) => WithStatus(StatusCode::CREATED, ApiResponse::success(payment)).into_response(),
        Err(e) => e.into_response(),
    }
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
pub async fn get_payment(
    State(state): State<PaymentState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    axum::extract::Path(order_id): axum::extract::Path<Uuid>,
) -> Response {
    let user_id = match verify_jwt(auth.token()) {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    // Verify order ownership
    let order = sqlx::query_as::<_, (Uuid,)>(
        "SELECT user_id FROM orders.orders WHERE id = $1"
    )
    .bind(order_id)
    .fetch_optional(&state.db)
    .await;

    match order {
        Ok(Some(o)) if o.0 == user_id => {},
        Ok(Some(_)) => return AppError::Forbidden.into_response(),
        Ok(None) => return AppError::NotFound("Order not found".into()).into_response(),
        Err(e) => return AppError::Database(e).into_response(),
    }

    match state.payment_service.get_payment_by_order(order_id).await {
        Ok(payment) => ApiResponse::success(payment).into_response(),
        Err(e) => e.into_response(),
    }
}
