use crate::category::CategoryService;
use crate::models::*;
use crate::product::ProductService;
use crate::variant::VariantService;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use blurp_core::response::{ApiResponse, Meta, WithStatus};
use sqlx::PgPool;
use uuid::Uuid;

// ─── Category Handlers ──────────────────────────────────────

pub async fn create_category(
    State(pool): State<PgPool>,
    axum::Json(input): axum::Json<CreateCategory>,
) -> Response {
    let svc = CategoryService::new(pool);
    match svc.create(input).await {
        Ok(cat) => WithStatus(StatusCode::CREATED, ApiResponse::success(cat)).into_response(),
        Err(e) => e.into_response(),
    }
}

pub async fn list_categories(State(pool): State<PgPool>) -> Response {
    let svc = CategoryService::new(pool);
    match svc.list_tree().await {
        Ok(cats) => ApiResponse::success(cats).into_response(),
        Err(e) => e.into_response(),
    }
}

pub async fn get_category(
    State(pool): State<PgPool>,
    Path(id_or_slug): Path<String>,
) -> Response {
    let svc = CategoryService::new(pool);
    let result = if let Ok(id) = id_or_slug.parse::<Uuid>() {
        svc.get_by_id(id).await
    } else {
        svc.get_by_slug(&id_or_slug).await
    };
    match result {
        Ok(cat) => ApiResponse::success(cat).into_response(),
        Err(e) => e.into_response(),
    }
}

pub async fn update_category(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
    axum::Json(input): axum::Json<UpdateCategory>,
) -> Response {
    let svc = CategoryService::new(pool);
    match svc.update(id, input).await {
        Ok(cat) => ApiResponse::success(cat).into_response(),
        Err(e) => e.into_response(),
    }
}

pub async fn delete_category(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> Response {
    let svc = CategoryService::new(pool);
    match svc.delete(id).await {
        Ok(()) => (StatusCode::NO_CONTENT, "").into_response(),
        Err(e) => e.into_response(),
    }
}

// ─── Product Handlers ───────────────────────────────────────

pub async fn create_product(
    State(pool): State<PgPool>,
    axum::Json(input): axum::Json<CreateProduct>,
) -> Response {
    let svc = ProductService::new(pool);
    match svc.create(input).await {
        Ok(product) => WithStatus(StatusCode::CREATED, ApiResponse::success(product)).into_response(),
        Err(e) => e.into_response(),
    }
}

pub async fn list_products(
    State(pool): State<PgPool>,
    Query(params): Query<ListParams>,
) -> Response {
    let svc = ProductService::new(pool);
    match svc.list(params).await {
        Ok(list) => {
            let meta = Meta::paginated(list.page, list.per_page, list.total as u64);
            ApiResponse::success(list.items).with_meta(meta).into_response()
        }
        Err(e) => e.into_response(),
    }
}

pub async fn get_product(
    State(pool): State<PgPool>,
    Path(id_or_slug): Path<String>,
) -> Response {
    let svc = ProductService::new(pool);
    let result = if let Ok(id) = id_or_slug.parse::<Uuid>() {
        svc.get_detail_by_id(id).await
    } else {
        svc.get_by_slug(&id_or_slug).await
    };
    match result {
        Ok(detail) => ApiResponse::success(detail).into_response(),
        Err(e) => e.into_response(),
    }
}

pub async fn update_product(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
    axum::Json(input): axum::Json<UpdateProduct>,
) -> Response {
    let svc = ProductService::new(pool);
    match svc.update(id, input).await {
        Ok(product) => ApiResponse::success(product).into_response(),
        Err(e) => e.into_response(),
    }
}

pub async fn delete_product(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> Response {
    let svc = ProductService::new(pool);
    match svc.soft_delete(id).await {
        Ok(()) => (StatusCode::NO_CONTENT, "").into_response(),
        Err(e) => e.into_response(),
    }
}

// ─── Variant Handlers ───────────────────────────────────────

pub async fn create_variant(
    State(pool): State<PgPool>,
    Path(product_id): Path<Uuid>,
    axum::Json(input): axum::Json<CreateVariant>,
) -> Response {
    let svc = VariantService::new(pool);
    match svc.create(product_id, input).await {
        Ok(variant) => WithStatus(StatusCode::CREATED, ApiResponse::success(variant)).into_response(),
        Err(e) => e.into_response(),
    }
}

pub async fn update_variant(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
    axum::Json(input): axum::Json<UpdateVariant>,
) -> Response {
    let svc = VariantService::new(pool);
    match svc.update(id, input).await {
        Ok(variant) => ApiResponse::success(variant).into_response(),
        Err(e) => e.into_response(),
    }
}

pub async fn delete_variant(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> Response {
    let svc = VariantService::new(pool);
    match svc.delete(id).await {
        Ok(()) => (StatusCode::NO_CONTENT, "").into_response(),
        Err(e) => e.into_response(),
    }
}
