use crate::models::*;
use crate::location::*;
use blurp_core::error::AppError;
use redis::AsyncCommands;
use serde_json;
use std::collections::HashMap;

#[derive(Clone)]
pub struct ShippingService {
    api_key: String,
    redis: redis::Client,
    http_client: reqwest::Client,
}

impl ShippingService {
    pub fn new(api_key: String, redis: redis::Client) -> Self {
        Self {
            api_key,
            redis,
            http_client: reqwest::Client::new(),
        }
    }

    /// Calculate shipping cost with Redis cache
    pub async fn calculate_cost(&self, req: CostRequest) -> Result<CostResponse, AppError> {
        // Generate cache key
        let cache_key = format!(
            "shipping:cost:{}:{}:{}:{}",
            req.origin_district_id,
            req.destination_district_id,
            req.weight_grams,
            req.couriers.join(",")
        );

        // Try cache first
        let mut conn = self.redis.get_multiplexed_async_connection()
            .await
            .map_err(|e| AppError::Internal(format!("Redis connection error: {}", e)))?;

        if let Ok(cached) = conn.get::<_, String>(&cache_key).await {
            if let Ok(response) = serde_json::from_str::<CostResponse>(&cached) {
                tracing::info!("Shipping cost cache hit: {}", cache_key);
                return Ok(response);
            }
        }

        // Cache miss - call RajaOngkir API
        tracing::info!("Shipping cost cache miss, calling RajaOngkir API");
        let response = self.fetch_from_rajaongkir(req.clone()).await?;

        // Cache for 1 hour
        let serialized = serde_json::to_string(&response)
            .map_err(|e| AppError::Internal(format!("Serialization error: {}", e)))?;
        
        let _: () = conn.set_ex(&cache_key, serialized, 3600)
            .await
            .map_err(|e| AppError::Internal(format!("Redis set error: {}", e)))?;

        Ok(response)
    }

    async fn fetch_from_rajaongkir(&self, req: CostRequest) -> Result<CostResponse, AppError> {
        let courier_str = req.couriers.join(":");
        
        let params = [
            ("origin", req.origin_district_id.to_string()),
            ("destination", req.destination_district_id.to_string()),
            ("weight", req.weight_grams.to_string()),
            ("courier", courier_str),
            ("price", "lowest".to_string()),
        ];

        let response = self.http_client
            .post("https://rajaongkir.komerce.id/api/v1/calculate/district/domestic-cost")
            .header("key", &self.api_key)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .form(&params)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("RajaOngkir API error: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(AppError::Internal(format!(
                "RajaOngkir API returned {}: {}",
                status, body
            )));
        }

        let body_text = response.text().await
            .map_err(|e| AppError::Internal(format!("Failed to read response: {}", e)))?;

        let api_response: RajaOngkirResponse = serde_json::from_str(&body_text)
            .map_err(|e| AppError::Internal(format!("Failed to parse RajaOngkir response: {} - Body: {}", e, body_text)))?;

        // Check API status
        if api_response.meta.code != 200 {
            return Err(AppError::Internal(format!(
                "RajaOngkir error: {}",
                api_response.meta.message
            )));
        }

        // Group services by courier
        let mut courier_map: HashMap<String, (String, Vec<ServiceCost>)> = HashMap::new();
        
        for service in &api_response.data {
            courier_map.entry(service.code.clone())
                .or_insert_with(|| (service.name.clone(), Vec::new()))
                .1
                .push(ServiceCost {
                    service_code: service.service.clone(),
                    service_name: service.description.clone(),
                    description: service.description.clone(),
                    cost_idr: service.cost,
                    etd: service.etd.clone(),
                });
        }

        let costs = courier_map.into_iter().map(|(code, (name, services))| {
            CourierCost {
                courier_code: code,
                courier_name: name,
                services,
            }
        }).collect();

        Ok(CostResponse {
            origin_district_id: req.origin_district_id,
            destination_district_id: req.destination_district_id,
            weight_grams: req.weight_grams,
            costs,
        })
    }

    // ─── Location Search ───────────────────────────────────

    /// Get all provinces (cached 24h)
    pub async fn get_provinces(&self) -> Result<Vec<Province>, AppError> {
        let cache_key = "shipping:provinces";
        let mut conn = self.redis.get_multiplexed_async_connection()
            .await
            .map_err(|e| AppError::Internal(format!("Redis error: {}", e)))?;

        // Try cache
        if let Ok(cached) = conn.get::<_, String>(cache_key).await {
            if let Ok(provinces) = serde_json::from_str::<Vec<Province>>(&cached) {
                return Ok(provinces);
            }
        }

        // Fetch from API
        let response = self.http_client
            .get("https://rajaongkir.komerce.id/api/v1/destination/province")
            .header("key", &self.api_key)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("RajaOngkir API error: {}", e)))?;

        let body: RajaOngkirProvinceResponse = response.json().await
            .map_err(|e| AppError::Internal(format!("Parse error: {}", e)))?;

        if body.meta.code != 200 {
            return Err(AppError::Internal(format!("RajaOngkir error: {}", body.meta.message)));
        }

        let provinces: Vec<Province> = body.data.into_iter().map(|p| Province {
            province_id: p.id.to_string(),
            province: p.name,
        }).collect();

        // Cache 24h
        let serialized = serde_json::to_string(&provinces)
            .map_err(|e| AppError::Internal(format!("Serialization error: {}", e)))?;
        let _: () = conn.set_ex(cache_key, serialized, 86400).await
            .map_err(|e| AppError::Internal(format!("Redis error: {}", e)))?;

        Ok(provinces)
    }

    /// Get cities by province (cached 24h)
    pub async fn get_cities(&self, province_id: &str) -> Result<Vec<City>, AppError> {
        let cache_key = format!("shipping:cities:{}", province_id);
        let mut conn = self.redis.get_multiplexed_async_connection()
            .await
            .map_err(|e| AppError::Internal(format!("Redis error: {}", e)))?;

        // Try cache
        if let Ok(cached) = conn.get::<_, String>(&cache_key).await {
            if let Ok(cities) = serde_json::from_str::<Vec<City>>(&cached) {
                return Ok(cities);
            }
        }

        // Fetch from API
        let response = self.http_client
            .get(format!("https://rajaongkir.komerce.id/api/v1/destination/city/{}", province_id))
            .header("key", &self.api_key)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("RajaOngkir API error: {}", e)))?;

        let body: RajaOngkirCityResponse = response.json().await
            .map_err(|e| AppError::Internal(format!("Parse error: {}", e)))?;

        if body.meta.code != 200 {
            return Err(AppError::Internal(format!("RajaOngkir error: {}", body.meta.message)));
        }

        let cities: Vec<City> = body.data.into_iter().map(|c| City {
            city_id: c.id.to_string(),
            province_id: province_id.to_string(),
            province: String::new(), // Not provided by API
            city_name: c.name,
            postal_code: String::new(), // Not provided by API
        }).collect();

        // Cache 24h
        let serialized = serde_json::to_string(&cities)
            .map_err(|e| AppError::Internal(format!("Serialization error: {}", e)))?;
        let _: () = conn.set_ex(&cache_key, serialized, 86400).await
            .map_err(|e| AppError::Internal(format!("Redis error: {}", e)))?;

        Ok(cities)
    }

    /// Get districts by city (cached 24h)
    pub async fn get_districts(&self, city_id: &str) -> Result<Vec<District>, AppError> {
        let cache_key = format!("shipping:districts:{}", city_id);
        let mut conn = self.redis.get_multiplexed_async_connection()
            .await
            .map_err(|e| AppError::Internal(format!("Redis error: {}", e)))?;

        // Try cache
        if let Ok(cached) = conn.get::<_, String>(&cache_key).await {
            if let Ok(districts) = serde_json::from_str::<Vec<District>>(&cached) {
                return Ok(districts);
            }
        }

        // Fetch from API
        let response = self.http_client
            .get(format!("https://rajaongkir.komerce.id/api/v1/destination/district/{}", city_id))
            .header("key", &self.api_key)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("RajaOngkir API error: {}", e)))?;

        let body: RajaOngkirDistrictResponse = response.json().await
            .map_err(|e| AppError::Internal(format!("Parse error: {}", e)))?;

        if body.meta.code != 200 {
            return Err(AppError::Internal(format!("RajaOngkir error: {}", body.meta.message)));
        }

        let districts: Vec<District> = body.data.into_iter().map(|d| District {
            district_id: d.id.to_string(),
            city_id: city_id.to_string(),
            city_name: String::new(), // Not provided by API
            province: String::new(), // Not provided by API
            district_name: d.name,
        }).collect();

        // Cache 24h
        let serialized = serde_json::to_string(&districts)
            .map_err(|e| AppError::Internal(format!("Serialization error: {}", e)))?;
        let _: () = conn.set_ex(&cache_key, serialized, 86400).await
            .map_err(|e| AppError::Internal(format!("Redis error: {}", e)))?;

        Ok(districts)
    }
}
