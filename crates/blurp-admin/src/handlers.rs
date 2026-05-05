use crate::middleware::verify_admin;
use crate::models::*;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use axum_extra::headers::{Authorization, authorization::Bearer};
use axum_extra::TypedHeader;
use blurp_core::error::AppError;
use blurp_core::response::ApiResponse;
use blurp_order::{Order, OrderService};
use sqlx::PgPool;
use uuid::Uuid;

// ─── Settings ───────────────────────────────────────────────

/// GET /api/admin/settings/shipping
pub async fn get_shipping_settings(
    State(pool): State<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Response {
    let _admin_id = match verify_admin(&pool, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let origin_district_id = dotenvy::var("BLURP__SHIPPING__ORIGIN_DISTRICT_ID")
        .unwrap_or_else(|_| "151".to_string())
        .parse::<i32>()
        .unwrap_or(151);

    let provider = dotenvy::var("BLURP__SHIPPING__PROVIDER")
        .unwrap_or_else(|_| "rajaongkir".to_string());

    ApiResponse::success(ShippingSettings {
        provider,
        origin_district_id,
    }).into_response()
}

/// GET /api/admin/settings/general
pub async fn get_general_settings(
    State(pool): State<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Response {
    let _admin_id = match verify_admin(&pool, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let app_name = dotenvy::var("BLURP__APP__NAME")
        .unwrap_or_else(|_| "Blurp Engine".to_string());
    let app_url = dotenvy::var("BLURP__APP__URL")
        .unwrap_or_else(|_| "http://localhost:8080".to_string());
    let environment = dotenvy::var("BLURP__APP__ENVIRONMENT")
        .unwrap_or_else(|_| "dev".to_string());

    ApiResponse::success(GeneralSettings {
        app_name,
        app_url,
        environment,
    }).into_response()
}

// ─── Order Management ───────────────────────────────────────

/// GET /api/admin/orders
pub async fn list_all_orders(
    State(pool): State<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Response {
    let _admin_id = match verify_admin(&pool, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let orders = sqlx::query_as::<_, Order>(
        "SELECT * FROM orders.orders ORDER BY created_at DESC LIMIT 100"
    )
    .fetch_all(&pool)
    .await;

    match orders {
        Ok(orders) => ApiResponse::success(orders).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

/// PUT /api/admin/orders/:id/status
pub async fn update_order_status(
    State(pool): State<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(order_id): Path<Uuid>,
    Json(req): Json<UpdateOrderStatus>,
) -> Response {
    let _admin_id = match verify_admin(&pool, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let result = sqlx::query(
        "UPDATE orders.orders SET status = $1, updated_at = NOW() WHERE id = $2"
    )
    .bind(&req.status)
    .bind(order_id)
    .execute(&pool)
    .await;

    match result {
        Ok(r) if r.rows_affected() > 0 => {
            ApiResponse::success(serde_json::json!({"updated": true})).into_response()
        }
        Ok(_) => AppError::NotFound("Order not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

/// PUT /api/admin/orders/:id/fulfillment
pub async fn update_fulfillment(
    State(pool): State<PgPool>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(order_id): Path<Uuid>,
    Json(req): Json<UpdateFulfillment>,
) -> Response {
    let _admin_id = match verify_admin(&pool, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let shipped_at = req.shipped_at.as_ref().and_then(|s| {
        chrono::DateTime::parse_from_rfc3339(s).ok()
    });

    let result = sqlx::query(
        "UPDATE orders.fulfillment 
         SET tracking_number = COALESCE($1, tracking_number),
             courier = COALESCE($2, courier),
             shipped_at = COALESCE($3, shipped_at),
             updated_at = NOW()
         WHERE order_id = $4"
    )
    .bind(&req.tracking_number)
    .bind(&req.courier)
    .bind(shipped_at)
    .bind(order_id)
    .execute(&pool)
    .await;

    match result {
        Ok(r) if r.rows_affected() > 0 => {
            ApiResponse::success(serde_json::json!({"updated": true})).into_response()
        }
        Ok(_) => AppError::NotFound("Fulfillment not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}
