use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ─── Order ─────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Order {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub order_number: String,
    pub status: String,
    pub subtotal_idr: i32,
    pub shipping_cost_idr: i32,
    pub tax_idr: i32,
    pub total_idr: i32,
    pub shipping_address: serde_json::Value,
    pub billing_address: Option<serde_json::Value>,
    pub notes: Option<String>,
    pub courier_code: Option<String>,
    pub service_code: Option<String>,
    pub service_name: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct OrderItem {
    pub id: Uuid,
    pub order_id: Uuid,
    pub variant_id: Uuid,
    pub quantity: i32,
    pub unit_price_idr: i32,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderDetail {
    #[serde(flatten)]
    pub order: Order,
    pub items: Vec<OrderItemDetail>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<OrderEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fulfillment: Option<Fulfillment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guest_tracking_token: Option<String>,
    /// Payment URL for guest checkouts (auto-created payment)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderItemDetail {
    pub id: Uuid,
    pub variant_id: Uuid,
    pub product_name: String,
    pub variant_name: String,
    pub sku: String,
    pub quantity: i32,
    pub unit_price_idr: i32,
    pub subtotal_idr: i32,
    pub image_url: Option<String>,
}

// ─── Checkout Request ──────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CheckoutRequest {
    pub shipping_address: Address,
    pub billing_address: Option<Address>,
    pub notes: Option<String>,
    pub courier_code: String,
    pub service_code: String,
}

#[derive(Debug, Deserialize)]
pub struct ShippingQuoteRequest {
    pub shipping_address: Address,
}

#[derive(Debug, Serialize)]
pub struct ShippingQuoteResponse {
    pub subtotal_idr: i32,
    pub total_weight_grams: i32,
    pub shipping_options: Vec<ShippingOption>,
}

#[derive(Debug, Serialize)]
pub struct ShippingOption {
    pub courier_code: String,
    pub courier_name: String,
    pub service_code: String,
    pub service_name: String,
    pub cost_idr: i32,
    pub etd: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Address {
    pub name: String,
    pub email: Option<String>,  // For guest order tracking
    pub phone: String,
    pub street: String,
    pub city: String,
    pub province: String,
    pub postal_code: String,
    pub country: String,
    pub district_id: i32, // RajaOngkir district ID for shipping calc
}

// ─── Order Events ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct OrderEvent {
    pub id: Uuid,
    pub order_id: Uuid,
    pub status: String,
    pub note: Option<String>,
    pub actor: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

// ─── Fulfillment ───────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Fulfillment {
    pub id: Uuid,
    pub order_id: Uuid,
    pub status: String,
    pub tracking_number: Option<String>,
    pub courier: Option<String>,
    pub shipped_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

// ─── Guest Order Tracking ──────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
pub struct GuestOrderToken {
    pub order_id: String,
    pub email: String,
    pub exp: i64,  // Unix timestamp
}

#[derive(Debug, Deserialize)]
pub struct GuestOrderLookupRequest {
    pub token: String,
}
