use serde::{Deserialize, Serialize};

// ─── Settings ───────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct ShippingSettings {
    pub provider: String,
    pub origin_district_id: i32,
}

#[derive(Debug, Deserialize)]
pub struct UpdateShippingSettings {
    pub origin_district_id: i32,
}

#[derive(Debug, Serialize)]
pub struct GeneralSettings {
    pub app_name: String,
    pub app_url: String,
    pub environment: String,
}

// ─── Order Management ───────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct UpdateOrderStatus {
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateFulfillment {
    pub tracking_number: Option<String>,
    pub courier: Option<String>,
    pub shipped_at: Option<String>,
}
