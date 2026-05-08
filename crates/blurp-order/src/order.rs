use crate::models::*;
use blurp_cart::CartService;
use blurp_catalog::stock::StockService;
use blurp_core::error::AppError;
use blurp_shipping::ShippingService;
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

pub struct OrderService {
    pool: PgPool,
    shipping_service: ShippingService,
    origin_district_id: i32,
}

impl OrderService {
    pub fn new(pool: PgPool, shipping_service: ShippingService, origin_district_id: i32) -> Self {
        Self { pool, shipping_service, origin_district_id }
    }

    /// Calculate shipping quote with all courier options
    pub async fn calculate_shipping_quote(
        &self,
        user_id: Uuid,
        req: ShippingQuoteRequest,
    ) -> Result<ShippingQuoteResponse, AppError> {
        let cart_svc = CartService::new(self.pool.clone());
        
        // Get user's cart
        let cart_id = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM cart.carts WHERE user_id = $1 LIMIT 1"
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::BadRequest("Cart not found".into()))?;

        let cart = cart_svc.get_summary(cart_id).await?;

        if cart.line_items.is_empty() {
            return Err(AppError::BadRequest("Cart is empty".into()));
        }

        // Calculate total weight from cart items
        let mut total_weight_grams = 0;
        for item in &cart.line_items {
            let weight = sqlx::query_scalar::<_, Option<i32>>(
                "SELECT COALESCE(v.weight_grams, p.weight_grams) 
                 FROM catalog.variants v 
                 JOIN catalog.products p ON p.id = v.product_id 
                 WHERE v.id = $1"
            )
            .bind(item.variant_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::Database)?
            .flatten()
            .ok_or_else(|| AppError::BadRequest(
                format!("Weight not configured for variant {}", item.variant_id)
            ))?;
            
            total_weight_grams += weight * item.quantity;
        }

        // Get shipping costs for all couriers
        let shipping_cost = self.shipping_service.calculate_cost(blurp_shipping::CostRequest {
            origin_district_id: self.origin_district_id,
            destination_district_id: req.shipping_address.district_id,
            weight_grams: total_weight_grams,
            couriers: vec!["jne".to_string(), "jnt".to_string(), "sicepat".to_string()],
        }).await?;

        // Flatten all services from all couriers
        let mut shipping_options = Vec::new();
        for courier in shipping_cost.costs {
            for service in courier.services {
                shipping_options.push(ShippingOption {
                    courier_code: courier.courier_code.clone(),
                    courier_name: courier.courier_name.clone(),
                    service_code: service.service_code,
                    service_name: service.service_name,
                    cost_idr: service.cost_idr,
                    etd: service.etd,
                });
            }
        }

        Ok(ShippingQuoteResponse {
            subtotal_idr: cart.subtotal_idr,
            total_weight_grams,
            shipping_options,
        })
    }

    /// Create order from cart
    pub async fn checkout(
        &self,
        user_id: Option<Uuid>,
        cart_id: Uuid,
        req: CheckoutRequest,
    ) -> Result<OrderDetail, AppError> {
        let cart_svc = CartService::new(self.pool.clone());
        let cart = cart_svc.get_summary(cart_id).await?;

        if cart.line_items.is_empty() {
            return Err(AppError::BadRequest("Cart is empty".into()));
        }

        // Calculate total weight from cart items (resolve from variant → product)
        let mut total_weight_grams = 0;
        for item in &cart.line_items {
            // Fetch variant and product to get weight
            let weight = sqlx::query_scalar::<_, Option<i32>>(
                "SELECT COALESCE(v.weight_grams, p.weight_grams) 
                 FROM catalog.variants v 
                 JOIN catalog.products p ON p.id = v.product_id 
                 WHERE v.id = $1"
            )
            .bind(item.variant_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::Database)?
            .flatten()
            .ok_or_else(|| AppError::BadRequest(
                format!("Weight not configured for variant {}", item.variant_id)
            ))?;
            
            total_weight_grams += weight * item.quantity;
        }

        // Calculate shipping cost for selected courier only
        let shipping_cost = self.shipping_service.calculate_cost(blurp_shipping::CostRequest {
            origin_district_id: self.origin_district_id,
            destination_district_id: req.shipping_address.district_id,
            weight_grams: total_weight_grams,
            couriers: vec![req.courier_code.clone()],
        }).await?;

        // Find selected service
        let selected_service = shipping_cost.costs
            .iter()
            .find(|c| c.courier_code == req.courier_code)
            .and_then(|c| c.services.iter().find(|s| s.service_code == req.service_code))
            .ok_or_else(|| AppError::BadRequest("Invalid courier/service selection".into()))?;

        let shipping_cost_idr = selected_service.cost_idr;
        let service_name = selected_service.service_name.clone();

        // Reserve stock for all cart items
        let stock_svc = StockService::new(self.pool.clone());
        let stock_items: Vec<(Uuid, i32)> = cart.line_items
            .iter()
            .map(|item| (item.variant_id, item.quantity))
            .collect();
        
        let reservation_ids = stock_svc.reserve_stock_batch(&stock_items, None).await?;

        let mut tx = self.pool.begin().await.map_err(AppError::Database)?;

        // Generate order number
        let order_number = self.generate_order_number().await?;

        // Calculate totals
        let subtotal = cart.subtotal_idr;
        let shipping = shipping_cost_idr;
        let tax = 0;
        let total = subtotal + shipping + tax;

        // Create order
        let order_id = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO orders.orders 
             (user_id, order_number, status, subtotal_idr, shipping_cost_idr, tax_idr, total_idr, 
              shipping_address, billing_address, notes, courier_code, service_code, service_name)
             VALUES ($1, $2, 'pending', $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
             RETURNING id"
        )
        .bind(user_id)
        .bind(&order_number)
        .bind(subtotal)
        .bind(shipping)
        .bind(tax)
        .bind(total)
        .bind(serde_json::to_value(&req.shipping_address).unwrap())
        .bind(req.billing_address.as_ref().map(|a| serde_json::to_value(a).unwrap()))
        .bind(&req.notes)
        .bind(&req.courier_code)
        .bind(&req.service_code)
        .bind(&service_name)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        // Create order items (snapshot prices)
        for item in &cart.line_items {
            sqlx::query(
                "INSERT INTO orders.order_items (order_id, variant_id, quantity, unit_price_idr)
                 VALUES ($1, $2, $3, $4)"
            )
            .bind(order_id)
            .bind(item.variant_id)
            .bind(item.quantity)
            .bind(item.price_idr)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        }

        // Create fulfillment record
        sqlx::query(
            "INSERT INTO orders.fulfillment (order_id, status) VALUES ($1, 'pending')"
        )
        .bind(order_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        // Update stock reservations with order_id
        for reservation_id in &reservation_ids {
            sqlx::query(
                "UPDATE catalog.stock_reservations SET order_id = $1 WHERE id = $2"
            )
            .bind(order_id)
            .bind(reservation_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        }

        // Record order created event
        sqlx::query(
            "INSERT INTO orders.order_events (order_id, status, note, actor) VALUES ($1, 'pending', 'Order placed', 'system')"
        )
        .bind(order_id)
        .execute(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        // Clear cart
        sqlx::query("DELETE FROM cart.cart_items WHERE cart_id = $1")
            .bind(cart_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

        tx.commit().await.map_err(AppError::Database)?;

        // Generate guest tracking token if email provided
        let guest_token = if let Some(ref email) = req.shipping_address.email {
            match self.generate_guest_token(order_id, email).await {
                Ok(token) => Some(token),
                Err(e) => {
                    tracing::warn!("Failed to generate guest token: {:?}", e);
                    None
                }
            }
        } else {
            None
        };

        // Fetch full order detail
        let mut order = self.get_order(order_id).await?;
        order.guest_tracking_token = guest_token;
        Ok(order)
    }

    /// Get order by ID
    pub async fn get_order(&self, order_id: Uuid) -> Result<OrderDetail, AppError> {
        let order = sqlx::query_as::<_, Order>(
            "SELECT * FROM orders.orders WHERE id = $1"
        )
        .bind(order_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("Order not found".into()))?;

        let items = sqlx::query_as::<_, OrderItemRow>(
            "SELECT oi.id, oi.order_id, oi.variant_id, oi.quantity, oi.unit_price_idr,
                    v.sku, v.name AS variant_name,
                    p.name AS product_name,
                    m.cdn_url AS image_url
             FROM orders.order_items oi
             JOIN catalog.variants v ON v.id = oi.variant_id
             JOIN catalog.products p ON p.id = v.product_id
             LEFT JOIN catalog.product_media pm ON pm.product_id = p.id AND pm.is_primary = true
             LEFT JOIN media.media_assets m ON m.id = pm.media_id
             WHERE oi.order_id = $1"
        )
        .bind(order_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        let item_details = items.into_iter().map(|row| OrderItemDetail {
            id: row.id,
            variant_id: row.variant_id,
            product_name: row.product_name,
            variant_name: row.variant_name,
            sku: row.sku,
            quantity: row.quantity,
            unit_price_idr: row.unit_price_idr,
            subtotal_idr: row.unit_price_idr * row.quantity,
            image_url: row.image_url,
        }).collect();

        // Fetch events
        let events = sqlx::query_as::<_, OrderEvent>(
            "SELECT * FROM orders.order_events WHERE order_id = $1 ORDER BY created_at ASC"
        )
        .bind(order_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        // Fetch fulfillment
        let fulfillment = sqlx::query_as::<_, Fulfillment>(
            "SELECT * FROM orders.fulfillment WHERE order_id = $1"
        )
        .bind(order_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(OrderDetail {
            order,
            items: item_details,
            events,
            fulfillment,
            guest_tracking_token: None,
            payment_url: None,
        })
    }

    /// List user orders with pagination and optional status filter
    pub async fn list_orders(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<Order>, AppError> {
        self.list_orders_paginated(user_id, None, 1, 50).await.map(|(orders, _)| orders)
    }

    /// List user orders with pagination and optional status filter
    pub async fn list_orders_paginated(
        &self,
        user_id: Uuid,
        status: Option<&str>,
        page: u32,
        per_page: u32,
    ) -> Result<(Vec<Order>, u64), AppError> {
        let offset = ((page.saturating_sub(1)) * per_page) as i64;
        let limit = per_page as i64;

        let (orders, total) = if let Some(status) = status {
            let total = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM orders.orders WHERE user_id = $1 AND status = $2"
            )
            .bind(user_id)
            .bind(status)
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::Database)? as u64;

            let orders = sqlx::query_as::<_, Order>(
                "SELECT * FROM orders.orders WHERE user_id = $1 AND status = $2 ORDER BY created_at DESC LIMIT $3 OFFSET $4"
            )
            .bind(user_id)
            .bind(status)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::Database)?;

            (orders, total)
        } else {
            let total = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM orders.orders WHERE user_id = $1"
            )
            .bind(user_id)
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::Database)? as u64;

            let orders = sqlx::query_as::<_, Order>(
                "SELECT * FROM orders.orders WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3"
            )
            .bind(user_id)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::Database)?;

            (orders, total)
        };

        Ok((orders, total))
    }

    /// Cancel order (only if status is pending)
    pub async fn cancel_order(&self, user_id: Uuid, order_id: Uuid) -> Result<Order, AppError> {
        let order = self.get_order(order_id).await?;

        if order.order.user_id != Some(user_id) {
            return Err(AppError::Forbidden);
        }

        if order.order.status != "pending" {
            return Err(AppError::BadRequest(format!(
                "Cannot cancel order with status '{}'. Only pending orders can be cancelled.",
                order.order.status
            )));
        }

        // Release stock reservations (delete rows + restore variant stock)
        let reservations = sqlx::query_as::<_, (Uuid, i32)>(
            "SELECT variant_id, quantity FROM catalog.stock_reservations WHERE order_id = $1"
        )
        .bind(order_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        for (variant_id, qty) in &reservations {
            sqlx::query("UPDATE catalog.variants SET stock = stock + $1 WHERE id = $2")
                .bind(qty)
                .bind(variant_id)
                .execute(&self.pool)
                .await
                .map_err(AppError::Database)?;
        }

        sqlx::query("DELETE FROM catalog.stock_reservations WHERE order_id = $1")
            .bind(order_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;

        // Update order status
        sqlx::query(
            "UPDATE orders.orders SET status = 'cancelled', updated_at = now() WHERE id = $1"
        )
        .bind(order_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        // Update fulfillment
        sqlx::query(
            "UPDATE orders.fulfillment SET status = 'cancelled', updated_at = now() WHERE order_id = $1"
        )
        .bind(order_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        // Record event
        self.record_event(order_id, "cancelled", Some("Order cancelled by customer"), "user").await?;

        // Fetch updated order
        sqlx::query_as::<_, Order>(
            "SELECT * FROM orders.orders WHERE id = $1"
        )
        .bind(order_id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)
    }

    /// Reorder: copy items from past order into user's cart
    pub async fn reorder(&self, user_id: Uuid, order_id: Uuid) -> Result<serde_json::Value, AppError> {
        let order = self.get_order(order_id).await?;

        if order.order.user_id != Some(user_id) {
            return Err(AppError::Forbidden);
        }

        let cart_svc = CartService::new(self.pool.clone());
        let cart_id = cart_svc.ensure_user_cart(user_id).await?;

        let mut added = 0u32;
        let mut skipped = Vec::new();

        for item in &order.items {
            // Check variant still exists and has stock
            let stock = sqlx::query_scalar::<_, i32>(
                "SELECT COALESCE(stock, 0) FROM catalog.variants WHERE id = $1 AND deleted_at IS NULL"
            )
            .bind(item.variant_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::Database)?;

            match stock {
                Some(s) if s > 0 => {
                    let qty = item.quantity.min(s);
                    // Check if already in cart
                    let existing = sqlx::query_scalar::<_, i64>(
                        "SELECT COUNT(*) FROM cart.cart_items WHERE cart_id = $1 AND variant_id = $2"
                    )
                    .bind(cart_id)
                    .bind(item.variant_id)
                    .fetch_one(&self.pool)
                    .await
                    .map_err(AppError::Database)?;

                    if existing > 0 {
                        sqlx::query(
                            "UPDATE cart.cart_items SET quantity = quantity + $1, updated_at = now() WHERE cart_id = $2 AND variant_id = $3"
                        )
                        .bind(qty)
                        .bind(cart_id)
                        .bind(item.variant_id)
                        .execute(&self.pool)
                        .await
                        .map_err(AppError::Database)?;
                    } else {
                        sqlx::query(
                            "INSERT INTO cart.cart_items (cart_id, variant_id, quantity) VALUES ($1, $2, $3)"
                        )
                        .bind(cart_id)
                        .bind(item.variant_id)
                        .bind(qty)
                        .execute(&self.pool)
                        .await
                        .map_err(AppError::Database)?;
                    }
                    added += 1;
                }
                _ => {
                    skipped.push(item.product_name.clone());
                }
            }
        }

        Ok(serde_json::json!({
            "cart_id": cart_id.to_string(),
            "items_added": added,
            "items_skipped": skipped,
        }))
    }

    /// Update order status
    pub async fn update_status(&self, order_id: Uuid, status: &str) -> Result<(), AppError> {
        let rows = sqlx::query(
            "UPDATE orders.orders SET status = $1, updated_at = now() WHERE id = $2"
        )
        .bind(status)
        .bind(order_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?
        .rows_affected();

        if rows == 0 {
            return Err(AppError::NotFound("Order not found".into()));
        }
        Ok(())
    }

    /// Update fulfillment
    pub async fn update_fulfillment(
        &self,
        order_id: Uuid,
        tracking: Option<String>,
        courier: Option<String>,
    ) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE orders.fulfillment 
             SET tracking_number = COALESCE($1, tracking_number),
                 courier = COALESCE($2, courier),
                 updated_at = now()
             WHERE order_id = $3"
        )
        .bind(tracking)
        .bind(courier)
        .bind(order_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;
        Ok(())
    }

    /// Record an order event
    pub async fn record_event(
        &self,
        order_id: Uuid,
        status: &str,
        note: Option<&str>,
        actor: &str,
    ) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO orders.order_events (order_id, status, note, actor) VALUES ($1, $2, $3, $4)"
        )
        .bind(order_id)
        .bind(status)
        .bind(note)
        .bind(actor)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;
        Ok(())
    }

    async fn generate_order_number(&self) -> Result<String, AppError> {
        let timestamp = Utc::now().format("%Y%m%d%H%M%S");
        let random: u32 = rand::random::<u32>() % 10000;
        Ok(format!("ORD-{}-{:04}", timestamp, random))
    }

    /// Generate guest order tracking token (valid 30 days)
    pub async fn generate_guest_token(
        &self,
        order_id: Uuid,
        email: &str,
    ) -> Result<String, AppError> {
        let secret = dotenvy::var("BLURP__AUTH__JWT_SECRET")
            .unwrap_or_else(|_| "default-secret-change-me".to_string());
        
        let expires_at = Utc::now() + Duration::days(30);
        
        let claims = GuestOrderToken {
            order_id: order_id.to_string(),
            email: email.to_string(),
            exp: expires_at.timestamp(),
        };
        
        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .map_err(|e| AppError::Internal(format!("Token generation failed: {}", e)))?;
        
        // Store token hash for verification
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        let token_hash = hex::encode(hasher.finalize());
        
        sqlx::query(
            "INSERT INTO orders.guest_order_tokens (order_id, token_hash, email, expires_at)
             VALUES ($1, $2, $3, $4)"
        )
        .bind(order_id)
        .bind(&token_hash)
        .bind(email)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;
        
        Ok(token)
    }

    /// Verify guest token and return order
    pub async fn get_order_by_guest_token(
        &self,
        token: &str,
    ) -> Result<OrderDetail, AppError> {
        let secret = dotenvy::var("BLURP__AUTH__JWT_SECRET")
            .unwrap_or_else(|_| "default-secret-change-me".to_string());
        
        // Decode token
        let token_data = decode::<GuestOrderToken>(
            token,
            &DecodingKey::from_secret(secret.as_bytes()),
            &Validation::default(),
        )
        .map_err(|_| AppError::Unauthorized)?;
        
        let claims = token_data.claims;
        let order_id = Uuid::parse_str(&claims.order_id)
            .map_err(|_| AppError::BadRequest("Invalid order ID".into()))?;
        
        // Verify token hash exists and not expired
        let mut hasher = Sha256::new();
        hasher.update(token.as_bytes());
        let token_hash = hex::encode(hasher.finalize());
        
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(
                SELECT 1 FROM orders.guest_order_tokens 
                WHERE token_hash = $1 AND expires_at > NOW()
            )"
        )
        .bind(&token_hash)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;
        
        if !exists {
            return Err(AppError::Unauthorized);
        }
        
        self.get_order(order_id).await
    }
}

// ─── Private row types ─────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
struct OrderItemRow {
    #[allow(dead_code)]
    id: Uuid,
    #[allow(dead_code)]
    order_id: Uuid,
    variant_id: Uuid,
    quantity: i32,
    unit_price_idr: i32,
    sku: String,
    variant_name: String,
    product_name: String,
    image_url: Option<String>,
}
