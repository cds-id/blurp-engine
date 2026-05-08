use crate::models::*;
use blurp_core::error::AppError;
use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

pub struct CartService {
    pool: PgPool,
}

impl CartService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    // ─── Cart Access ─────────────────────────────────────

    pub async fn ensure_user_cart(&self, user_id: Uuid) -> Result<Uuid, AppError> {
        let existing = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM cart.carts WHERE user_id = $1 ORDER BY updated_at DESC LIMIT 1"
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?;

        match existing {
            Some(id) => Ok(id),
            None => {
                let id = sqlx::query_scalar::<_, Uuid>(
                    "INSERT INTO cart.carts (user_id, expires_at)
                     VALUES ($1, now() + interval '30 days') RETURNING id"
                )
                .bind(user_id)
                .fetch_one(&self.pool)
                .await
                .map_err(AppError::Database)?;
                Ok(id)
            }
        }
    }

    pub async fn ensure_guest_cart(&self, guest_id: &str) -> Result<Uuid, AppError> {
        let existing = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM cart.carts WHERE guest_id = $1 ORDER BY updated_at DESC LIMIT 1"
        )
        .bind(guest_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?;

        match existing {
            Some(id) => Ok(id),
            None => {
                let id = sqlx::query_scalar::<_, Uuid>(
                    "INSERT INTO cart.carts (guest_id, expires_at)
                     VALUES ($1, now() + interval '30 days') RETURNING id"
                )
                .bind(guest_id)
                .fetch_one(&self.pool)
                .await
                .map_err(AppError::Database)?;
                Ok(id)
            }
        }
    }

    // ─── Line Items CRUD ──────────────────────────────────

    pub async fn add_item(
        &self,
        cart_id: Uuid,
        variant_id: Uuid,
        quantity: i32,
    ) -> Result<LineItem, AppError> {
        if quantity <= 0 {
            return Err(AppError::BadRequest("Quantity must be positive".into()));
        }

        // Fetch variant info
        let variant = self.fetch_variant(variant_id).await?;

        // Check stock
        if variant.stock < quantity {
            return Err(AppError::BadRequest(format!(
                "Insufficient stock: {} available", variant.stock
            )));
        }

        // Get existing qty in cart
        let existing_qty = sqlx::query_scalar::<_, i32>(
            "SELECT COALESCE(quantity, 0) FROM cart.cart_items
             WHERE cart_id = $1 AND variant_id = $2"
        )
        .bind(cart_id)
        .bind(variant_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .unwrap_or(0);

        let total_qty = existing_qty + quantity;
        if total_qty > variant.stock {
            return Err(AppError::BadRequest(format!(
                "Cannot add more: only {} remaining in stock",
                variant.stock - existing_qty
            )));
        }

        // Upsert
        let item_id = if existing_qty == 0 {
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO cart.cart_items (cart_id, variant_id, quantity)
                 VALUES ($1, $2, $3) RETURNING id"
            )
            .bind(cart_id)
            .bind(variant_id)
            .bind(quantity)
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::Database)?
        } else {
            sqlx::query_scalar::<_, Uuid>(
                "UPDATE cart.cart_items SET quantity = $1, updated_at = now()
                 WHERE cart_id = $2 AND variant_id = $3 RETURNING id"
            )
            .bind(total_qty)
            .bind(cart_id)
            .bind(variant_id)
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::Database)?
        };

        Ok(LineItem {
            cart_item_id: item_id,
            variant_id: variant.id,
            product_id: variant.product_id,
            product_name: variant.product_name,
            variant_name: variant.name,
            sku: variant.sku,
            price_idr: variant.price_idr,
            quantity: total_qty,
            subtotal_idr: variant.price_idr * total_qty,
            weight_grams: variant.weight_grams,
            image_url: variant.image_url,
        })
    }

    pub async fn update_quantity(&self, item_id: Uuid, quantity: i32) -> Result<(), AppError> {
        if quantity <= 0 {
            return self.remove_item(item_id).await;
        }

        // Get variant_id from item
        let variant_id = sqlx::query_scalar::<_, Uuid>(
            "SELECT variant_id FROM cart.cart_items WHERE id = $1"
        )
        .bind(item_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("Cart item not found".into()))?;

        // Check stock
        let stock = sqlx::query_scalar::<_, i32>(
            "SELECT stock FROM catalog.variants WHERE id = $1"
        )
        .bind(variant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        if quantity > stock {
            return Err(AppError::BadRequest(format!("Only {} in stock", stock)));
        }

        sqlx::query(
            "UPDATE cart.cart_items SET quantity = $1, updated_at = now() WHERE id = $2"
        )
        .bind(quantity)
        .bind(item_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(())
    }

    pub async fn remove_item(&self, item_id: Uuid) -> Result<(), AppError> {
        let rows = sqlx::query("DELETE FROM cart.cart_items WHERE id = $1")
            .bind(item_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?
            .rows_affected();

        if rows == 0 {
            return Err(AppError::NotFound("Cart item not found".into()));
        }
        Ok(())
    }

    pub async fn clear_cart(&self, cart_id: Uuid) -> Result<(), AppError> {
        sqlx::query("DELETE FROM cart.cart_items WHERE cart_id = $1")
            .bind(cart_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;
        Ok(())
    }

    // ─── Summary ───────────────────────────────────────────

    pub async fn get_summary(&self, cart_id: Uuid) -> Result<CartSummary, AppError> {
        let cart = sqlx::query_as::<_, CartRow>(
            "SELECT * FROM cart.carts WHERE id = $1"
        )
        .bind(cart_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("Cart not found".into()))?;

        let items = sqlx::query_as::<_, CartItemRow>(
            "SELECT * FROM cart.cart_items WHERE cart_id = $1 ORDER BY created_at"
        )
        .bind(cart_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        let mut line_items = Vec::new();
        let mut total_items = 0i32;
        let mut subtotal_idr = 0i32;
        let mut total_weight_grams = 0i32;

        for row in items {
            let v = self.fetch_variant(row.variant_id).await?;
            let subtotal = v.price_idr * row.quantity;
            let item_weight = v.weight_grams * row.quantity;
            total_items += row.quantity;
            subtotal_idr += subtotal;
            total_weight_grams += item_weight;
            line_items.push(LineItem {
                cart_item_id: row.id,
                variant_id: v.id,
                product_id: v.product_id,
                product_name: v.product_name,
                variant_name: v.name,
                sku: v.sku,
                price_idr: v.price_idr,
                quantity: row.quantity,
                subtotal_idr: subtotal,
                weight_grams: v.weight_grams,
                image_url: v.image_url,
            });
        }

        Ok(CartSummary {
            cart_id,
            user_id: cart.user_id,
            guest_id: cart.guest_id,
            line_items,
            total_items,
            subtotal_idr,
            total_weight_grams,
            coupon_discount_idr: None,
        })
    }

    // ─── Wishlist ──────────────────────────────────────────

    pub async fn toggle_wishlist(&self, user_id: Uuid, product_id: Uuid) -> Result<bool, AppError> {
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM cart.wishlist_items WHERE user_id = $1 AND product_id = $2)"
        )
        .bind(user_id)
        .bind(product_id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        if exists {
            sqlx::query(
                "DELETE FROM cart.wishlist_items WHERE user_id = $1 AND product_id = $2"
            )
            .bind(user_id)
            .bind(product_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;
            Ok(false)
        } else {
            sqlx::query(
                "INSERT INTO cart.wishlist_items (user_id, product_id) VALUES ($1, $2)"
            )
            .bind(user_id)
            .bind(product_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;
            Ok(true)
        }
    }

    pub async fn get_wishlist(&self, user_id: Uuid) -> Result<Vec<WishlistItem>, AppError> {
        let items = sqlx::query_as::<_, WishlistItem>(
            "SELECT w.id, w.user_id, w.product_id,
                    p.name AS product_name, p.slug,
                    m.cdn_url AS image_url, p.base_price_idr, w.created_at
             FROM cart.wishlist_items w
             JOIN catalog.products p ON p.id = w.product_id
             LEFT JOIN catalog.product_media pm ON pm.product_id = p.id AND pm.is_primary = true
             LEFT JOIN media.media_assets m ON m.id = pm.media_id
             WHERE w.user_id = $1
             ORDER BY w.created_at DESC"
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;
        Ok(items)
    }

    // ─── Private helpers ───────────────────────────────────

    async fn fetch_variant(&self, variant_id: Uuid) -> Result<VariantForCart, AppError> {
        sqlx::query_as::<_, VariantForCart>(
            "SELECT v.id, v.sku, v.price_idr, v.stock, v.name,
                    p.id AS product_id, p.name AS product_name, p.slug,
                    m.cdn_url AS image_url,
                    COALESCE(v.weight_grams, p.weight_grams) AS weight_grams
             FROM catalog.variants v
             JOIN catalog.products p ON p.id = v.product_id
             LEFT JOIN catalog.product_media pm ON pm.product_id = p.id AND pm.is_primary = true
             LEFT JOIN media.media_assets m ON m.id = pm.media_id
             WHERE v.id = $1"
        )
        .bind(variant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| match e {
            sqlx::Error::RowNotFound => AppError::NotFound("Variant not found".into()),
            _ => AppError::Database(e),
        })
    }
}

// ─── Private DB row types ──────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
struct CartRow {
    #[allow(dead_code)]
    id: Uuid,
    user_id: Option<Uuid>,
    guest_id: Option<String>,
    #[allow(dead_code)]
    expires_at: chrono::DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct VariantForCart {
    id: Uuid,
    sku: String,
    price_idr: i32,
    stock: i32,
    name: String,
    product_id: Uuid,
    product_name: String,
    #[allow(dead_code)]
    slug: String,
    image_url: Option<String>,
    weight_grams: i32,
}
