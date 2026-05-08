use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ─── Cart Item (DB model) ──────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct CartItemRow {
    pub id: Uuid,
    pub cart_id: Uuid,
    pub variant_id: Uuid,
    pub quantity: i32,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

// ─── Line Item (for display/checkouts) ─────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineItem {
    pub cart_item_id: Uuid,
    pub variant_id: Uuid,
    pub product_id: Uuid,
    pub product_name: String,
    pub variant_name: String,
    pub sku: String,
    pub price_idr: i32,
    pub quantity: i32,
    pub subtotal_idr: i32,
    pub weight_grams: i32,
    pub image_url: Option<String>,
}

impl LineItem {
    pub fn calculate_subtotal(&self) -> i32 {
        self.price_idr * self.quantity
    }
}

// ─── Cart Summary ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CartSummary {
    pub cart_id: Uuid,
    pub user_id: Option<Uuid>,
    pub guest_id: Option<String>,
    pub line_items: Vec<LineItem>,
    pub total_items: i32,
    pub subtotal_idr: i32,
    pub total_weight_grams: i32,
    pub coupon_discount_idr: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct CartResponse {
    #[serde(flatten)]
    pub summary: CartSummary,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<CartMeta>,
}

#[derive(Debug, Serialize)]
pub struct CartMeta {
    pub saved_for_later: bool,
}

// ─── Wishlist ──────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct WishlistItem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub product_id: Uuid,
    pub product_name: String,
    pub slug: String,
    pub image_url: Option<String>,
    pub base_price_idr: i32,
    pub created_at: Option<DateTime<Utc>>,
}

// ─── Requests ──────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct AddCartItem {
    pub variant_id: Uuid,
    pub quantity: i32,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCartItem {
    pub quantity: i32,
}
