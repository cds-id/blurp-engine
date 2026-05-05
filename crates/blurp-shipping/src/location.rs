use serde::{Deserialize, Serialize};

// ─── Location Search ───────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Province {
    pub province_id: String,
    pub province: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct City {
    pub city_id: String,
    pub province_id: String,
    pub province: String,
    pub city_name: String,
    pub postal_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct District {
    pub district_id: String,
    pub city_id: String,
    pub city_name: String,
    pub province: String,
    pub district_name: String,
}

// ─── RajaOngkir Location API Responses ─────────────────────

#[derive(Debug, Deserialize)]
pub struct RajaOngkirProvinceResponse {
    pub meta: RajaOngkirMeta,
    pub data: Vec<RajaOngkirProvince>,
}

#[derive(Debug, Deserialize)]
pub struct RajaOngkirProvince {
    pub id: i32,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct RajaOngkirCityResponse {
    pub meta: RajaOngkirMeta,
    pub data: Vec<RajaOngkirCity>,
}

#[derive(Debug, Deserialize)]
pub struct RajaOngkirCity {
    pub id: i32,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct RajaOngkirDistrictResponse {
    pub meta: RajaOngkirMeta,
    pub data: Vec<RajaOngkirDistrict>,
}

#[derive(Debug, Deserialize)]
pub struct RajaOngkirDistrict {
    pub id: i32,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct RajaOngkirMeta {
    pub message: String,
    pub code: i32,
    pub status: String,
}
