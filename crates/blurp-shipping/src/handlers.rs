use crate::models::*;
use crate::shipping::ShippingService;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::Json;
use blurp_core::response::ApiResponse;

#[derive(Clone)]
pub struct ShippingState {
    pub service: ShippingService,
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
