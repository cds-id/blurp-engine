use crate::middleware::verify_admin;
use crate::models::*;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use axum_extra::headers::{Authorization, authorization::Bearer};
use axum_extra::TypedHeader;
use blurp_core::error::AppError;
use blurp_core::response::ApiResponse;
use blurp_notification::{EmailService, OrderShippedData};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

// ─── Admin State ────────────────────────────────────────────

#[derive(Clone)]
pub struct AdminState {
    pub db: PgPool,
    pub email: Option<Arc<EmailService>>,
}

// ─── Pagination ─────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct PaginationQuery {
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_per_page")]
    pub per_page: u32,
    pub search: Option<String>,
    pub status: Option<String>,
}

fn default_page() -> u32 { 1 }
fn default_per_page() -> u32 { 20 }

#[derive(Debug, Serialize)]
pub struct PaginatedResponse<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}

// ═══════════════════════════════════════════════════════════
// DASHBOARD
// ═══════════════════════════════════════════════════════════

#[derive(Debug, Serialize)]
pub struct DashboardStats {
    pub total_users: i64,
    pub total_orders: i64,
    pub total_products: i64,
    pub total_revenue_idr: i64,
    pub pending_orders: i64,
}

pub async fn dashboard(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let users: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auth.users")
        .fetch_one(&state.db).await.unwrap_or((0,));
    let orders: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM orders.orders")
        .fetch_one(&state.db).await.unwrap_or((0,));
    let products: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM catalog.products WHERE is_active = true")
        .fetch_one(&state.db).await.unwrap_or((0,));
    let revenue: (i64,) = sqlx::query_as("SELECT COALESCE(SUM(total_idr), 0)::BIGINT FROM orders.orders WHERE status IN ('processing', 'shipped', 'delivered')")
        .fetch_one(&state.db).await.unwrap_or((0,));
    let pending: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM orders.orders WHERE status = 'pending'")
        .fetch_one(&state.db).await.unwrap_or((0,));

    ApiResponse::success(DashboardStats {
        total_users: users.0,
        total_orders: orders.0,
        total_products: products.0,
        total_revenue_idr: revenue.0,
        pending_orders: pending.0,
    }).into_response()
}

// ═══════════════════════════════════════════════════════════
// REPORTS
// ═══════════════════════════════════════════════════════════

#[derive(Debug, Deserialize)]
pub struct ReportQuery {
    pub days: Option<i32>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct RevenueDataPoint {
    pub date: chrono::NaiveDate,
    pub order_count: i64,
    pub revenue_idr: i64,
}

pub async fn revenue_report(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Query(q): Query<ReportQuery>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let days = q.days.unwrap_or(30);
    let report = sqlx::query_as::<_, RevenueDataPoint>(
        "SELECT DATE(created_at) as date, COUNT(*) as order_count, COALESCE(SUM(total_idr), 0)::BIGINT as revenue_idr
         FROM orders.orders 
         WHERE status IN ('processing', 'shipped', 'delivered') AND created_at >= NOW() - INTERVAL '1 day' * $1
         GROUP BY DATE(created_at) ORDER BY date DESC"
    )
    .bind(days)
    .fetch_all(&state.db)
    .await;

    match report {
        Ok(data) => ApiResponse::success(data).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ProductSalesData {
    pub product_id: Uuid,
    pub product_name: String,
    pub units_sold: i64,
    pub total_revenue_idr: i64,
}

pub async fn product_report(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let report = sqlx::query_as::<_, ProductSalesData>(
        "SELECT p.id as product_id, p.name as product_name, SUM(oi.quantity)::BIGINT as units_sold, SUM(oi.quantity * oi.unit_price_idr)::BIGINT as total_revenue_idr
         FROM orders.order_items oi
         JOIN orders.orders o ON o.id = oi.order_id
         JOIN catalog.variants v ON v.id = oi.variant_id
         JOIN catalog.products p ON p.id = v.product_id
         WHERE o.status IN ('processing', 'shipped', 'delivered')
         GROUP BY p.id, p.name
         ORDER BY units_sold DESC LIMIT 20"
    )
    .fetch_all(&state.db)
    .await;

    match report {
        Ok(data) => ApiResponse::success(data).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

// ═══════════════════════════════════════════════════════════
// USERS
// ═══════════════════════════════════════════════════════════

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct AdminUser {
    pub id: Uuid,
    pub username: Option<String>,
    pub email: Option<String>,
    pub is_admin: Option<bool>,
    pub is_guest: Option<bool>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_users(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Query(q): Query<PaginationQuery>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let limit = q.per_page as i64;
    let offset = ((q.page - 1) * q.per_page) as i64;
    let search = q.search.unwrap_or_default();
    let search_pattern = format!("%{}%", search);

    let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM auth.users WHERE username ILIKE $1 OR email ILIKE $1")
        .bind(&search_pattern).fetch_one(&state.db).await.unwrap_or((0,));

    let users = sqlx::query_as::<_, AdminUser>(
        "SELECT id, username, email, is_admin, is_guest, created_at FROM auth.users WHERE username ILIKE $1 OR email ILIKE $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3"
    )
    .bind(&search_pattern).bind(limit).bind(offset)
    .fetch_all(&state.db).await;

    match users {
        Ok(items) => {
            let total_pages = ((total.0 as f64) / (q.per_page as f64)).ceil() as u32;
            ApiResponse::success(PaginatedResponse { items, total: total.0, page: q.page, per_page: q.per_page, total_pages }).into_response()
        }
        Err(e) => AppError::Database(e).into_response(),
    }
}

pub async fn get_user(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(user_id): Path<Uuid>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let user = sqlx::query_as::<_, AdminUser>(
        "SELECT id, username, email, is_admin, is_guest, created_at FROM auth.users WHERE id = $1"
    ).bind(user_id).fetch_optional(&state.db).await;

    match user {
        Ok(Some(u)) => ApiResponse::success(u).into_response(),
        Ok(None) => AppError::NotFound("User not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserRequest {
    pub is_admin: Option<bool>,
    pub email: Option<String>,
}

pub async fn update_user(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(user_id): Path<Uuid>,
    Json(req): Json<UpdateUserRequest>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let result = sqlx::query(
        "UPDATE auth.users SET is_admin = COALESCE($1, is_admin), email = COALESCE($2, email), updated_at = NOW() WHERE id = $3"
    ).bind(req.is_admin).bind(&req.email).bind(user_id).execute(&state.db).await;

    match result {
        Ok(r) if r.rows_affected() > 0 => ApiResponse::success(serde_json::json!({"updated": true})).into_response(),
        Ok(_) => AppError::NotFound("User not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

pub async fn delete_user(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(user_id): Path<Uuid>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let result = sqlx::query("DELETE FROM auth.users WHERE id = $1")
        .bind(user_id).execute(&state.db).await;

    match result {
        Ok(r) if r.rows_affected() > 0 => ApiResponse::success(serde_json::json!({"deleted": true})).into_response(),
        Ok(_) => AppError::NotFound("User not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

// ═══════════════════════════════════════════════════════════
// ORDERS
// ═══════════════════════════════════════════════════════════

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct AdminOrder {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub order_number: String,
    pub status: String,
    pub total_idr: i32,
    pub shipping_address: serde_json::Value,
    pub courier_code: Option<String>,
    pub tracking_number: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn list_orders(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Query(q): Query<PaginationQuery>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let limit = q.per_page as i64;
    let offset = ((q.page - 1) * q.per_page) as i64;
    let status_filter = q.status.clone();

    let (total, orders) = if let Some(status) = status_filter {
        let t: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM orders.orders WHERE status = $1")
            .bind(&status).fetch_one(&state.db).await.unwrap_or((0,));
        let o = sqlx::query_as::<_, AdminOrder>(
            "SELECT o.id, o.user_id, o.order_number, o.status, o.total_idr, o.shipping_address, o.courier_code, f.tracking_number, o.created_at FROM orders.orders o LEFT JOIN orders.fulfillment f ON f.order_id = o.id WHERE o.status = $1 ORDER BY o.created_at DESC LIMIT $2 OFFSET $3"
        ).bind(&status).bind(limit).bind(offset).fetch_all(&state.db).await;
        (t, o)
    } else {
        let t: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM orders.orders")
            .fetch_one(&state.db).await.unwrap_or((0,));
        let o = sqlx::query_as::<_, AdminOrder>(
            "SELECT o.id, o.user_id, o.order_number, o.status, o.total_idr, o.shipping_address, o.courier_code, f.tracking_number, o.created_at FROM orders.orders o LEFT JOIN orders.fulfillment f ON f.order_id = o.id ORDER BY o.created_at DESC LIMIT $1 OFFSET $2"
        ).bind(limit).bind(offset).fetch_all(&state.db).await;
        (t, o)
    };

    match orders {
        Ok(items) => {
            let total_pages = ((total.0 as f64) / (q.per_page as f64)).ceil() as u32;
            ApiResponse::success(PaginatedResponse { items, total: total.0, page: q.page, per_page: q.per_page, total_pages }).into_response()
        }
        Err(e) => AppError::Database(e).into_response(),
    }
}

pub async fn get_order(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(order_id): Path<Uuid>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let order = sqlx::query_as::<_, AdminOrder>(
        "SELECT o.id, o.user_id, o.order_number, o.status, o.total_idr, o.shipping_address, o.courier_code, f.tracking_number, o.created_at FROM orders.orders o LEFT JOIN orders.fulfillment f ON f.order_id = o.id WHERE o.id = $1"
    ).bind(order_id).fetch_optional(&state.db).await;

    match order {
        Ok(Some(o)) => ApiResponse::success(o).into_response(),
        Ok(None) => AppError::NotFound("Order not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateOrderStatusRequest {
    pub status: String,
}

pub async fn update_order_status(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(order_id): Path<Uuid>,
    Json(req): Json<UpdateOrderStatusRequest>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let result = sqlx::query("UPDATE orders.orders SET status = $1, updated_at = NOW() WHERE id = $2")
        .bind(&req.status).bind(order_id).execute(&state.db).await;

    match result {
        Ok(r) if r.rows_affected() > 0 => ApiResponse::success(serde_json::json!({"updated": true})).into_response(),
        Ok(_) => AppError::NotFound("Order not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

pub async fn ship_order(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(order_id): Path<Uuid>,
    Json(req): Json<ShipOrderRequest>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    // Update order status
    let result = sqlx::query(
        "UPDATE orders.orders SET status = 'shipped', courier_code = $1, updated_at = NOW() WHERE id = $2"
    ).bind(&req.courier).bind(order_id).execute(&state.db).await;

    if let Err(e) = result {
        return AppError::Database(e).into_response();
    }

    // Update fulfillment with tracking info
    let result = sqlx::query(
        "UPDATE orders.fulfillment SET tracking_number = $1, courier = $2, shipped_at = NOW(), status = 'shipped', updated_at = NOW() WHERE order_id = $3"
    ).bind(&req.tracking_number).bind(&req.courier).bind(order_id).execute(&state.db).await;

    if let Err(e) = result {
        return AppError::Database(e).into_response();
    }

    // Send shipment email
    if let Some(ref email_svc) = state.email {
        let info = sqlx::query_as::<_, (String, serde_json::Value)>(
            "SELECT order_number, shipping_address FROM orders.orders WHERE id = $1"
        ).bind(order_id).fetch_optional(&state.db).await;

        if let Ok(Some((order_number, addr))) = info {
            if let Some(email) = addr.get("email").and_then(|v| v.as_str()) {
                let name = addr.get("name").and_then(|v| v.as_str()).unwrap_or("Customer");
                let data = OrderShippedData {
                    name: name.to_string(),
                    order_number: order_number.clone(),
                    courier: req.courier.clone(),
                    tracking_number: req.tracking_number.clone(),
                    tracking_link: None,
                };
                let _ = email_svc.send_order_shipped(email, data).await;
            }
        }
    }

    ApiResponse::success(serde_json::json!({"shipped": true})).into_response()
}

// ═══════════════════════════════════════════════════════════
// PRODUCTS
// ═══════════════════════════════════════════════════════════

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct AdminProduct {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub sku: String,
    pub base_price_idr: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

pub async fn list_products(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Query(q): Query<PaginationQuery>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let limit = q.per_page as i64;
    let offset = ((q.page - 1) * q.per_page) as i64;
    let search = q.search.unwrap_or_default();
    let search_pattern = format!("%{}%", search);

    let total: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM catalog.products WHERE deleted_at IS NULL AND (name ILIKE $1 OR sku ILIKE $1)")
        .bind(&search_pattern).fetch_one(&state.db).await.unwrap_or((0,));

    let products = sqlx::query_as::<_, AdminProduct>(
        "SELECT id, name, slug, sku, base_price_idr, is_active, created_at FROM catalog.products WHERE deleted_at IS NULL AND (name ILIKE $1 OR sku ILIKE $1) ORDER BY created_at DESC LIMIT $2 OFFSET $3"
    ).bind(&search_pattern).bind(limit).bind(offset).fetch_all(&state.db).await;

    match products {
        Ok(items) => {
            let total_pages = ((total.0 as f64) / (q.per_page as f64)).ceil() as u32;
            ApiResponse::success(PaginatedResponse { items, total: total.0, page: q.page, per_page: q.per_page, total_pages }).into_response()
        }
        Err(e) => AppError::Database(e).into_response(),
    }
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct AdminVariant {
    pub id: Uuid,
    pub product_id: Uuid,
    pub name: String,
    pub sku: String,
    pub price_idr: i32,
    pub stock: i32,
    pub weight_grams: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct AdminProductDetail {
    #[serde(flatten)]
    pub product: AdminProduct,
    pub variants: Vec<AdminVariant>,
}

pub async fn get_product(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(product_id): Path<Uuid>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let product = sqlx::query_as::<_, AdminProduct>(
        "SELECT id, name, slug, sku, base_price_idr, is_active, created_at FROM catalog.products WHERE id = $1 AND deleted_at IS NULL"
    ).bind(product_id).fetch_optional(&state.db).await;

    match product {
        Ok(Some(p)) => {
            let variants = sqlx::query_as::<_, AdminVariant>(
                "SELECT id, product_id, name, sku, price_idr, stock, weight_grams FROM catalog.variants WHERE product_id = $1"
            ).bind(product_id).fetch_all(&state.db).await.unwrap_or_default();
            ApiResponse::success(AdminProductDetail { product: p, variants }).into_response()
        }
        Ok(None) => AppError::NotFound("Product not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateProductRequest {
    pub name: Option<String>,
    pub base_price_idr: Option<i32>,
    pub is_active: Option<bool>,
}

pub async fn update_product(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(product_id): Path<Uuid>,
    Json(req): Json<UpdateProductRequest>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let result = sqlx::query(
        "UPDATE catalog.products SET name = COALESCE($1, name), base_price_idr = COALESCE($2, base_price_idr), is_active = COALESCE($3, is_active), updated_at = NOW() WHERE id = $4"
    ).bind(&req.name).bind(req.base_price_idr).bind(req.is_active).bind(product_id).execute(&state.db).await;

    match result {
        Ok(r) if r.rows_affected() > 0 => ApiResponse::success(serde_json::json!({"updated": true})).into_response(),
        Ok(_) => AppError::NotFound("Product not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

pub async fn delete_product(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(product_id): Path<Uuid>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let result = sqlx::query("UPDATE catalog.products SET deleted_at = NOW(), updated_at = NOW() WHERE id = $1 AND deleted_at IS NULL")
        .bind(product_id).execute(&state.db).await;

    match result {
        Ok(r) if r.rows_affected() > 0 => ApiResponse::success(serde_json::json!({"deleted": true})).into_response(),
        Ok(_) => AppError::NotFound("Product not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

// ═══════════════════════════════════════════════════════════
// VARIANTS
// ═══════════════════════════════════════════════════════════

#[derive(Debug, Deserialize)]
pub struct UpdateVariantRequest {
    pub name: Option<String>,
    pub price_idr: Option<i32>,
    pub is_active: Option<bool>,
}

pub async fn update_variant(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(variant_id): Path<Uuid>,
    Json(req): Json<UpdateVariantRequest>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let result = sqlx::query(
        "UPDATE catalog.variants SET name = COALESCE($1, name), price_idr = COALESCE($2, price_idr), updated_at = NOW() WHERE id = $3"
    ).bind(&req.name).bind(req.price_idr).bind(variant_id).execute(&state.db).await;

    match result {
        Ok(r) if r.rows_affected() > 0 => ApiResponse::success(serde_json::json!({"updated": true})).into_response(),
        Ok(_) => AppError::NotFound("Variant not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateStockRequest {
    pub stock: Option<i32>,
    pub adjust: Option<i32>,
}

pub async fn update_stock(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    Path(variant_id): Path<Uuid>,
    Json(req): Json<UpdateStockRequest>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let result = if let Some(stock) = req.stock {
        sqlx::query("UPDATE catalog.variants SET stock = $1, updated_at = NOW() WHERE id = $2")
            .bind(stock).bind(variant_id).execute(&state.db).await
    } else if let Some(adjust) = req.adjust {
        sqlx::query("UPDATE catalog.variants SET stock = stock + $1, updated_at = NOW() WHERE id = $2")
            .bind(adjust).bind(variant_id).execute(&state.db).await
    } else {
        return AppError::Validation("Provide stock or adjust".into()).into_response();
    };

    match result {
        Ok(r) if r.rows_affected() > 0 => ApiResponse::success(serde_json::json!({"updated": true})).into_response(),
        Ok(_) => AppError::NotFound("Variant not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

// ═══════════════════════════════════════════════════════════
// SETTINGS
// ═══════════════════════════════════════════════════════════

pub async fn get_shipping_settings(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let origin = dotenvy::var("BLURP__SHIPPING__ORIGIN_DISTRICT_ID").unwrap_or_else(|_| "151".into()).parse().unwrap_or(151);
    let provider = dotenvy::var("BLURP__SHIPPING__PROVIDER").unwrap_or_else(|_| "rajaongkir".into());

    ApiResponse::success(ShippingSettings { provider, origin_district_id: origin }).into_response()
}

pub async fn get_general_settings(
    State(state): State<AdminState>,
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
) -> Response {
    let _admin_id = match verify_admin(&state.db, auth.token()).await {
        Ok(id) => id,
        Err(e) => return e.into_response(),
    };

    let app_name = dotenvy::var("BLURP__APP__NAME").unwrap_or_else(|_| "SoraStore".into());
    let app_url = dotenvy::var("BLURP__APP__BASE_URL").unwrap_or_else(|_| "https://sorastore.com".into());
    let environment = dotenvy::var("BLURP__APP__ENVIRONMENT").unwrap_or_else(|_| "development".into());

    ApiResponse::success(GeneralSettings { app_name, app_url, environment }).into_response()
}
