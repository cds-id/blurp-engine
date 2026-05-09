use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ─── Category ───────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub parent_id: Option<Uuid>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCategory {
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub parent_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCategory {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub parent_id: Option<Option<Uuid>>,
}

// ─── Product ────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Product {
    pub id: Uuid,
    pub category_id: Option<Uuid>,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub base_price_idr: i32,
    pub weight_grams: i32,
    pub sku: String,
    pub is_active: Option<bool>,
    pub length_mm: Option<i32>,
    pub width_mm: Option<i32>,
    pub height_mm: Option<i32>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Product with primary image for list views
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ProductListItem {
    pub id: Uuid,
    pub category_id: Option<Uuid>,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub base_price_idr: i32,
    pub weight_grams: i32,
    pub sku: String,
    pub is_active: Option<bool>,
    pub length_mm: Option<i32>,
    pub width_mm: Option<i32>,
    pub height_mm: Option<i32>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<DateTime<Utc>>,
    /// Primary image URL from product_media
    pub primary_image_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProduct {
    pub category_id: Option<Uuid>,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub base_price_idr: i32,
    pub weight_grams: i32,
    pub sku: String,
    pub length_mm: Option<i32>,
    pub width_mm: Option<i32>,
    pub height_mm: Option<i32>,
    pub variants: Option<Vec<CreateVariant>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProduct {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub base_price_idr: Option<i32>,
    pub weight_grams: Option<i32>,
    pub sku: Option<String>,
    pub length_mm: Option<i32>,
    pub width_mm: Option<i32>,
    pub height_mm: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct ProductDetail {
    #[serde(flatten)]
    pub product: Product,
    pub variants: Vec<VariantDetail>,
    pub media: Vec<ProductMedia>,
}

// ─── Variant ────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Variant {
    pub id: Uuid,
    pub product_id: Uuid,
    pub name: String,
    pub sku: String,
    pub price_idr: i32,
    pub stock: i32,
    pub weight_grams: Option<i32>,
    pub length_mm: Option<i32>,
    pub width_mm: Option<i32>,
    pub height_mm: Option<i32>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct CreateVariant {
    pub name: String,
    pub sku: String,
    pub price_idr: i32,
    pub stock: i32,
    pub weight_grams: Option<i32>,
    pub length_mm: Option<i32>,
    pub width_mm: Option<i32>,
    pub height_mm: Option<i32>,
    pub attributes: Option<Vec<CreateAttribute>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateVariant {
    pub name: Option<String>,
    pub sku: Option<String>,
    pub price_idr: Option<i32>,
    pub stock: Option<i32>,
    pub weight_grams: Option<i32>,
    pub length_mm: Option<i32>,
    pub width_mm: Option<i32>,
    pub height_mm: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct VariantDetail {
    #[serde(flatten)]
    pub variant: Variant,
    pub attributes: Vec<VariantAttribute>,
}

// ─── Variant Attribute ──────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct VariantAttribute {
    pub id: Uuid,
    pub variant_id: Uuid,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateAttribute {
    pub key: String,
    pub value: String,
}

// ─── Product Media ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ProductMedia {
    pub id: Uuid,
    pub media_id: Uuid,
    pub position: i32,
    pub is_primary: bool,
    pub alt_text: Option<String>,
    pub cdn_url: Option<String>,
    pub content_type: String,
}

// ─── Pagination & Filters ────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ListParams {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    /// Filter by category - can be repeated for multi-category
    #[serde(default)]
    pub category_id: Vec<Uuid>,
    pub active_only: Option<bool>,
    pub search: Option<String>,
    /// Minimum price filter (inclusive)
    pub min_price_idr: Option<i32>,
    /// Maximum price filter (inclusive)
    pub max_price_idr: Option<i32>,
    /// Sort order: newest, popular, price_asc, price_desc
    pub sort: Option<SortOrder>,
    /// Attribute filters in format "key:value" - can be repeated
    #[serde(default)]
    pub attribute: Vec<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    Newest,
    Popular,
    PriceAsc,
    PriceDesc,
}

impl Default for SortOrder {
    fn default() -> Self {
        SortOrder::Newest
    }
}

#[derive(Debug, Serialize)]
pub struct PaginatedList<T: Serialize> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: u32,
    pub per_page: u32,
    pub total_pages: u32,
}
