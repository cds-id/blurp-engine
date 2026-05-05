use crate::models::*;
use blurp_cart::CartService;
use blurp_core::error::AppError;
use blurp_shipping::ShippingService;
use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

pub struct OrderService {
    pool: PgPool,
    shipping_service: ShippingService,
}

impl OrderService {
    pub fn new(pool: PgPool, shipping_service: ShippingService) -> Self {
        Self { pool, shipping_service }
    }

    /// Create order from cart
    pub async fn checkout(
        &self,
        user_id: Uuid,
        cart_id: Uuid,
        req: CheckoutRequest,
    ) -> Result<OrderDetail, AppError> {
        let cart_svc = CartService::new(self.pool.clone());
        let cart = cart_svc.get_summary(cart_id).await?;

        if cart.line_items.is_empty() {
            return Err(AppError::BadRequest("Cart is empty".into()));
        }

        // Calculate total weight from cart items
        let total_weight_grams = cart.line_items.iter()
            .map(|item| item.quantity * 500) // TODO: get actual weight from product
            .sum::<i32>();

        // Calculate shipping cost via RajaOngkir
        // Origin: hardcoded warehouse district (Jakarta Selatan = 151)
        let shipping_cost = self.shipping_service.calculate_cost(blurp_shipping::CostRequest {
            origin_district_id: 151,
            destination_district_id: req.shipping_address.district_id,
            weight_grams: total_weight_grams,
            couriers: vec!["jne".to_string()], // Default to JNE REG
        }).await?;

        // Get cheapest service
        let shipping_cost_idr = shipping_cost.costs
            .iter()
            .flat_map(|c| &c.services)
            .map(|s| s.cost_idr)
            .min()
            .unwrap_or(15000); // Fallback to 15k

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
             (user_id, order_number, status, subtotal_idr, shipping_cost_idr, tax_idr, total_idr, shipping_address, billing_address, notes)
             VALUES ($1, $2, 'pending', $3, $4, $5, $6, $7, $8, $9)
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

        // Clear cart
        sqlx::query("DELETE FROM cart.cart_items WHERE cart_id = $1")
            .bind(cart_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

        tx.commit().await.map_err(AppError::Database)?;

        // Fetch full order detail
        self.get_order(order_id).await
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
             LEFT JOIN catalog.product_media pm ON pm.product_id = p.id AND pm.sort_order = 1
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

        Ok(OrderDetail {
            order,
            items: item_details,
        })
    }

    /// List user orders
    pub async fn list_orders(&self, user_id: Uuid) -> Result<Vec<Order>, AppError> {
        let orders = sqlx::query_as::<_, Order>(
            "SELECT * FROM orders.orders WHERE user_id = $1 ORDER BY created_at DESC"
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;
        Ok(orders)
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

    async fn generate_order_number(&self) -> Result<String, AppError> {
        let timestamp = Utc::now().format("%Y%m%d%H%M%S");
        let random: u32 = rand::random::<u32>() % 10000;
        Ok(format!("ORD-{}-{:04}", timestamp, random))
    }
}

// ─── Private row types ─────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
struct OrderItemRow {
    id: Uuid,
    order_id: Uuid,
    variant_id: Uuid,
    quantity: i32,
    unit_price_idr: i32,
    sku: String,
    variant_name: String,
    product_name: String,
    image_url: Option<String>,
}
