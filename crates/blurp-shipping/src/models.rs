use serde::{Deserialize, Serialize};

// ─── Shipping Config ───────────────────────────────────────

/// Public config for guest shipping quote calculations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShippingConfig {
    pub origin_district_id: i32,
}

// ─── Cost Calculation ──────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostRequest {
    pub origin_district_id: i32,
    pub destination_district_id: i32,
    pub weight_grams: i32,
    pub couriers: Vec<String>, // e.g., ["jne", "sicepat", "jnt"]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostResponse {
    pub origin_district_id: i32,
    pub destination_district_id: i32,
    pub weight_grams: i32,
    pub costs: Vec<CourierCost>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourierCost {
    pub courier_code: String,
    pub courier_name: String,
    pub services: Vec<ServiceCost>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceCost {
    pub service_code: String,
    pub service_name: String,
    pub description: String,
    pub cost_idr: i32,
    pub etd: String, // e.g., "1-2 hari"
}

// ─── RajaOngkir API Response (actual format) ───────────────

#[derive(Debug, Deserialize)]
pub struct RajaOngkirResponse {
    pub meta: RajaOngkirMeta,
    pub data: Vec<RajaOngkirService>,
}

#[derive(Debug, Deserialize)]
pub struct RajaOngkirMeta {
    pub message: String,
    pub code: i32,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct RajaOngkirService {
    pub name: String,
    pub code: String,
    pub service: String,
    pub description: String,
    pub cost: i32,
    pub etd: String,
}
