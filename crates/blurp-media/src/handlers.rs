use crate::upload::MediaUploader;
use axum::extract::{Multipart, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use blurp_core::error::AppError;
use blurp_core::response::ApiResponse;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
pub struct MediaState {
    pub db: PgPool,
    pub uploader: Arc<MediaUploader>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct MediaAsset {
    pub id: Uuid,
    pub key: String,
    pub bucket: String,
    pub content_type: String,
    pub size_bytes: i32,
    pub cdn_url: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ProductMedia {
    pub id: Uuid,
    pub media_id: Uuid,
    pub position: i32,
    pub is_primary: bool,
    pub alt_text: Option<String>,
    pub cdn_url: Option<String>,
    pub content_type: String,
}

#[derive(Debug, Deserialize)]
pub struct ReorderItem {
    pub media_id: Uuid,
    pub position: i32,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMediaRequest {
    pub is_primary: Option<bool>,
    pub alt_text: Option<String>,
    pub position: Option<i32>,
}

// ─── Product Media ───────────────────────────────────────────

pub async fn upload_product_media(
    State(state): State<MediaState>,
    Path(product_id): Path<Uuid>,
    mut multipart: Multipart,
) -> Response {
    // Get file from multipart
    let field = match multipart.next_field().await {
        Ok(Some(f)) => f,
        Ok(None) => return AppError::BadRequest("No file provided".into()).into_response(),
        Err(e) => return AppError::BadRequest(format!("Multipart error: {}", e)).into_response(),
    };

    let content_type = field.content_type().unwrap_or("application/octet-stream").to_string();
    let file_name = field.file_name().unwrap_or("upload").to_string();

    let extension = file_name
        .rsplit('.')
        .next()
        .unwrap_or("bin")
        .to_string();

    let data = match field.bytes().await {
        Ok(b) => b.to_vec(),
        Err(e) => return AppError::BadRequest(format!("Failed to read file: {}", e)).into_response(),
    };

    // Upload to R2
    let prefix = format!("products/{}", product_id);
    let result = match state.uploader.upload(data, &content_type, &prefix, &extension).await {
        Ok(r) => r,
        Err(e) => return AppError::Internal(e).into_response(),
    };

    // Save to media.media_assets
    let asset = sqlx::query_as::<_, MediaAsset>(
        "INSERT INTO media.media_assets (key, bucket, content_type, size_bytes, cdn_url)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, key, bucket, content_type, size_bytes, cdn_url"
    )
    .bind(&result.key)
    .bind(&state.uploader.bucket())
    .bind(&result.content_type)
    .bind(result.size_bytes)
    .bind(&result.cdn_url)
    .fetch_one(&state.db)
    .await;

    let asset = match asset {
        Ok(a) => a,
        Err(e) => return AppError::Database(e).into_response(),
    };

    // Get next position
    let max_pos: Option<i32> = sqlx::query_scalar(
        "SELECT MAX(position) FROM catalog.product_media WHERE product_id = $1"
    )
    .bind(product_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(None);

    let next_pos = max_pos.unwrap_or(-1) + 1;
    let is_primary = next_pos == 0; // First image is primary

    // Link to product
    let _ = sqlx::query(
        "INSERT INTO catalog.product_media (product_id, media_id, position, is_primary) 
         VALUES ($1, $2, $3, $4)"
    )
    .bind(product_id)
    .bind(asset.id)
    .bind(next_pos)
    .bind(is_primary)
    .execute(&state.db)
    .await;

    (StatusCode::CREATED, ApiResponse::success(asset)).into_response()
}

pub async fn list_product_media(
    State(state): State<MediaState>,
    Path(product_id): Path<Uuid>,
) -> Response {
    let media = sqlx::query_as::<_, ProductMedia>(
        "SELECT pm.id, pm.media_id, pm.position, pm.is_primary, pm.alt_text, 
                ma.cdn_url, ma.content_type
         FROM catalog.product_media pm
         JOIN media.media_assets ma ON pm.media_id = ma.id
         WHERE pm.product_id = $1
         ORDER BY pm.position"
    )
    .bind(product_id)
    .fetch_all(&state.db)
    .await;

    match media {
        Ok(m) => ApiResponse::success(m).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

pub async fn update_product_media(
    State(state): State<MediaState>,
    Path((product_id, media_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateMediaRequest>,
) -> Response {
    // If setting as primary, unset other primaries first
    if req.is_primary == Some(true) {
        let _ = sqlx::query(
            "UPDATE catalog.product_media SET is_primary = FALSE WHERE product_id = $1"
        )
        .bind(product_id)
        .execute(&state.db)
        .await;
    }

    let result = sqlx::query(
        "UPDATE catalog.product_media 
         SET is_primary = COALESCE($1, is_primary),
             alt_text = COALESCE($2, alt_text),
             position = COALESCE($3, position)
         WHERE product_id = $4 AND media_id = $5"
    )
    .bind(req.is_primary)
    .bind(&req.alt_text)
    .bind(req.position)
    .bind(product_id)
    .bind(media_id)
    .execute(&state.db)
    .await;

    match result {
        Ok(r) if r.rows_affected() > 0 => {
            ApiResponse::success(serde_json::json!({"updated": true})).into_response()
        }
        Ok(_) => AppError::NotFound("Media not found".into()).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

pub async fn reorder_product_media(
    State(state): State<MediaState>,
    Path(product_id): Path<Uuid>,
    Json(items): Json<Vec<ReorderItem>>,
) -> Response {
    for item in &items {
        let _ = sqlx::query(
            "UPDATE catalog.product_media SET position = $1 WHERE product_id = $2 AND media_id = $3"
        )
        .bind(item.position)
        .bind(product_id)
        .bind(item.media_id)
        .execute(&state.db)
        .await;
    }

    ApiResponse::success(serde_json::json!({"reordered": items.len()})).into_response()
}

// ─── Variant Media ───────────────────────────────────────────

pub async fn upload_variant_media(
    State(state): State<MediaState>,
    Path((product_id, variant_id)): Path<(Uuid, Uuid)>,
    mut multipart: Multipart,
) -> Response {
    // Get file from multipart
    let field = match multipart.next_field().await {
        Ok(Some(f)) => f,
        Ok(None) => return AppError::BadRequest("No file provided".into()).into_response(),
        Err(e) => return AppError::BadRequest(format!("Multipart error: {}", e)).into_response(),
    };

    let content_type = field.content_type().unwrap_or("application/octet-stream").to_string();
    let file_name = field.file_name().unwrap_or("upload").to_string();

    let extension = file_name
        .rsplit('.')
        .next()
        .unwrap_or("bin")
        .to_string();

    let data = match field.bytes().await {
        Ok(b) => b.to_vec(),
        Err(e) => return AppError::BadRequest(format!("Failed to read file: {}", e)).into_response(),
    };

    // Upload to R2
    let prefix = format!("products/{}/variants/{}", product_id, variant_id);
    let result = match state.uploader.upload(data, &content_type, &prefix, &extension).await {
        Ok(r) => r,
        Err(e) => return AppError::Internal(e).into_response(),
    };

    // Save to media.media_assets
    let asset = sqlx::query_as::<_, MediaAsset>(
        "INSERT INTO media.media_assets (key, bucket, content_type, size_bytes, cdn_url)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, key, bucket, content_type, size_bytes, cdn_url"
    )
    .bind(&result.key)
    .bind(&state.uploader.bucket())
    .bind(&result.content_type)
    .bind(result.size_bytes)
    .bind(&result.cdn_url)
    .fetch_one(&state.db)
    .await;

    let asset = match asset {
        Ok(a) => a,
        Err(e) => return AppError::Database(e).into_response(),
    };

    // Get next position
    let max_pos: Option<i32> = sqlx::query_scalar(
        "SELECT MAX(position) FROM catalog.variant_media WHERE variant_id = $1"
    )
    .bind(variant_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(None);

    let next_pos = max_pos.unwrap_or(-1) + 1;
    let is_primary = next_pos == 0;

    // Link to variant
    let _ = sqlx::query(
        "INSERT INTO catalog.variant_media (variant_id, media_id, position, is_primary) 
         VALUES ($1, $2, $3, $4)"
    )
    .bind(variant_id)
    .bind(asset.id)
    .bind(next_pos)
    .bind(is_primary)
    .execute(&state.db)
    .await;

    (StatusCode::CREATED, ApiResponse::success(asset)).into_response()
}

pub async fn list_variant_media(
    State(state): State<MediaState>,
    Path((_product_id, variant_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let media = sqlx::query_as::<_, ProductMedia>(
        "SELECT vm.id, vm.media_id, vm.position, vm.is_primary, vm.alt_text,
                ma.cdn_url, ma.content_type
         FROM catalog.variant_media vm
         JOIN media.media_assets ma ON vm.media_id = ma.id
         WHERE vm.variant_id = $1
         ORDER BY vm.position"
    )
    .bind(variant_id)
    .fetch_all(&state.db)
    .await;

    match media {
        Ok(m) => ApiResponse::success(m).into_response(),
        Err(e) => AppError::Database(e).into_response(),
    }
}

// ─── Delete Media ────────────────────────────────────────────

pub async fn delete_media(
    State(state): State<MediaState>,
    Path(id): Path<Uuid>,
) -> Response {
    // Get asset
    let asset = sqlx::query_as::<_, MediaAsset>(
        "SELECT id, key, bucket, content_type, size_bytes, cdn_url FROM media.media_assets WHERE id = $1"
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await;

    let asset = match asset {
        Ok(Some(a)) => a,
        Ok(None) => return AppError::NotFound("Media not found".into()).into_response(),
        Err(e) => return AppError::Database(e).into_response(),
    };

    // Delete from R2
    if let Err(e) = state.uploader.delete(&asset.key).await {
        tracing::warn!("Failed to delete from R2: {}", e);
    }

    // Delete from DB (cascade removes product_media/variant_media links)
    let _ = sqlx::query("DELETE FROM media.media_assets WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await;

    (StatusCode::NO_CONTENT, "").into_response()
}

// Legacy alias
pub async fn reorder_media(
    state: State<MediaState>,
    path: Path<Uuid>,
    json: Json<Vec<ReorderItem>>,
) -> Response {
    reorder_product_media(state, path, json).await
}
