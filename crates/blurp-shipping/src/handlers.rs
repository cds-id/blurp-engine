use crate::models::*;
use crate::shipping::ShippingService;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use axum::Json;
use blurp_core::response::ApiResponse;
use serde::Deserialize;

pub struct ShippingState {
    pub service: ShippingService,
    pub origin_district_id: i32,
}

impl Clone for ShippingState {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            origin_district_id: self.origin_district_id,
        }
    }
}

/// POST /api/shipping/cost
pub async fn calculate_cost(
    State(state): State<ShippingState>,
    Json(req): Json<CostRequest>,
) -> Response {
    match state.service.calculate_cost(req).await {
        Ok(response) => ApiResponse::success(response).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/shipping/provinces
pub async fn get_provinces(
    State(state): State<ShippingState>,
) -> Response {
    match state.service.get_provinces().await {
        Ok(provinces) => ApiResponse::success(provinces).into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub struct CityQuery {
    province_id: String,
}

/// GET /api/shipping/cities?province_id=X
pub async fn get_cities(
    State(state): State<ShippingState>,
    Query(query): Query<CityQuery>,
) -> Response {
    match state.service.get_cities(&query.province_id).await {
        Ok(cities) => ApiResponse::success(cities).into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(Debug, Deserialize)]
pub struct DistrictQuery {
    city_id: String,
}

/// GET /api/shipping/districts?city_id=X
pub async fn get_districts(
    State(state): State<ShippingState>,
    Query(query): Query<DistrictQuery>,
) -> Response {
    match state.service.get_districts(&query.city_id).await {
        Ok(districts) => ApiResponse::success(districts).into_response(),
        Err(e) => e.into_response(),
    }
}

/// GET /api/shipping/config
/// Public endpoint returning store's shipping origin for guest quote calculations
pub async fn get_config(
    State(state): State<ShippingState>,
) -> Response {
    ApiResponse::success(ShippingConfig {
        origin_district_id: state.origin_district_id,
    }).into_response()
}
