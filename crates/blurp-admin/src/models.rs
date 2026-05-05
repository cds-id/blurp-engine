use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct ShippingSettings {
    pub provider: String,
    pub origin_district_id: i32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GeneralSettings {
    pub app_name: String,
    pub app_url: String,
    pub environment: String,
}

#[derive(Debug, Deserialize)]
pub struct ShipOrderRequest {
    pub tracking_number: String,
    pub courier: String,
}
