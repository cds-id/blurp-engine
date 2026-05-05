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

#[derive(Debug, Deserialize)]
pub struct ReorderItem {
    pub media_id: Uuid,
    pub sort_order: i32,
}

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

    // Get extension from filename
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

    // Link to product
    let max_sort: (Option<i32>,) = sqlx::query_as(
        "SELECT MAX(sort_order) FROM catalog.product_media WHERE product_id = $1"
    )
    .bind(product_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or((Some(0),));

    let next_sort = max_sort.0.unwrap_or(0) + 1;

    let _ = sqlx::query(
        "INSERT INTO catalog.product_media (product_id, media_id, sort_order) VALUES ($1, $2, $3)"
    )
    .bind(product_id)
    .bind(asset.id)
    .bind(next_sort)
    .execute(&state.db)
    .await;

    (StatusCode::CREATED, ApiResponse::success(asset)).into_response()
}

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

    // Delete from DB (cascade removes product_media link)
    let _ = sqlx::query("DELETE FROM media.media_assets WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await;

    (StatusCode::NO_CONTENT, "").into_response()
}

pub async fn reorder_media(
    State(state): State<MediaState>,
    Path(product_id): Path<Uuid>,
    Json(items): Json<Vec<ReorderItem>>,
) -> Response {
    for item in &items {
        let _ = sqlx::query(
            "UPDATE catalog.product_media SET sort_order = $1 WHERE product_id = $2 AND media_id = $3"
        )
        .bind(item.sort_order)
        .bind(product_id)
        .bind(item.media_id)
        .execute(&state.db)
        .await;
    }

    ApiResponse::success(serde_json::json!({"reordered": items.len()})).into_response()
}
