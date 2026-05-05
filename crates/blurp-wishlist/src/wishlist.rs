use crate::models::*;
use blurp_core::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct WishlistService {
    pool: PgPool,
}

impl WishlistService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Get user wishlist with product details
    pub async fn get_wishlist(&self, user_id: Uuid) -> Result<Vec<WishlistItemDetail>, AppError> {
        let items = sqlx::query_as::<_, WishlistItemDetail>(
            "SELECT 
                w.id,
                w.variant_id,
                p.id as product_id,
                p.name as product_name,
                p.slug as product_slug,
                v.name as variant_name,
                v.sku as variant_sku,
                v.price_idr,
                v.stock,
                m.cdn_url as image_url,
                w.created_at
             FROM wishlist.items w
             JOIN catalog.variants v ON v.id = w.variant_id
             JOIN catalog.products p ON p.id = v.product_id
             LEFT JOIN LATERAL (
                 SELECT ma.cdn_url
                 FROM catalog.product_media pm
                 JOIN media.media_assets ma ON ma.id = pm.media_id
                 WHERE pm.product_id = p.id AND pm.is_primary = true
                 LIMIT 1
             ) m ON true
             WHERE w.user_id = $1
             ORDER BY w.created_at DESC"
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(items)
    }

    /// Get guest wishlist with product details
    pub async fn get_guest_wishlist(&self, session_id: &str) -> Result<Vec<WishlistItemDetail>, AppError> {
        let items = sqlx::query_as::<_, WishlistItemDetail>(
            "SELECT 
                w.id,
                w.variant_id,
                p.id as product_id,
                p.name as product_name,
                p.slug as product_slug,
                v.name as variant_name,
                v.sku as variant_sku,
                v.price_idr,
                v.stock,
                m.cdn_url as image_url,
                w.created_at
             FROM wishlist.guest_items w
             JOIN catalog.variants v ON v.id = w.variant_id
             JOIN catalog.products p ON p.id = v.product_id
             LEFT JOIN LATERAL (
                 SELECT ma.cdn_url
                 FROM catalog.product_media pm
                 JOIN media.media_assets ma ON ma.id = pm.media_id
                 WHERE pm.product_id = p.id AND pm.is_primary = true
                 LIMIT 1
             ) m ON true
             WHERE w.session_id = $1
             ORDER BY w.created_at DESC"
        )
        .bind(session_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(items)
    }

    /// Add item to user wishlist
    pub async fn add_item(&self, user_id: Uuid, variant_id: Uuid) -> Result<(), AppError> {
        // Check variant exists
        let exists: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM catalog.variants WHERE id = $1)"
        )
        .bind(variant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        if !exists.0 {
            return Err(AppError::NotFound("Variant not found".into()));
        }

        // Insert (ignore if duplicate)
        sqlx::query(
            "INSERT INTO wishlist.items (user_id, variant_id)
             VALUES ($1, $2)
             ON CONFLICT (user_id, variant_id) DO NOTHING"
        )
        .bind(user_id)
        .bind(variant_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(())
    }

    /// Add item to guest wishlist
    pub async fn add_guest_item(&self, session_id: &str, variant_id: Uuid) -> Result<(), AppError> {
        // Check variant exists
        let exists: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM catalog.variants WHERE id = $1)"
        )
        .bind(variant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        if !exists.0 {
            return Err(AppError::NotFound("Variant not found".into()));
        }

        // Insert (ignore if duplicate)
        sqlx::query(
            "INSERT INTO wishlist.guest_items (session_id, variant_id)
             VALUES ($1, $2)
             ON CONFLICT (session_id, variant_id) DO NOTHING"
        )
        .bind(session_id)
        .bind(variant_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(())
    }

    /// Remove item from user wishlist
    pub async fn remove_item(&self, user_id: Uuid, variant_id: Uuid) -> Result<(), AppError> {
        let result = sqlx::query(
            "DELETE FROM wishlist.items WHERE user_id = $1 AND variant_id = $2"
        )
        .bind(user_id)
        .bind(variant_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound("Item not in wishlist".into()));
        }

        Ok(())
    }

    /// Remove item from guest wishlist
    pub async fn remove_guest_item(&self, session_id: &str, variant_id: Uuid) -> Result<(), AppError> {
        let result = sqlx::query(
            "DELETE FROM wishlist.guest_items WHERE session_id = $1 AND variant_id = $2"
        )
        .bind(session_id)
        .bind(variant_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound("Item not in wishlist".into()));
        }

        Ok(())
    }

    /// Clear user wishlist
    pub async fn clear_wishlist(&self, user_id: Uuid) -> Result<(), AppError> {
        sqlx::query("DELETE FROM wishlist.items WHERE user_id = $1")
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;

        Ok(())
    }

    /// Clear guest wishlist
    pub async fn clear_guest_wishlist(&self, session_id: &str) -> Result<(), AppError> {
        sqlx::query("DELETE FROM wishlist.guest_items WHERE session_id = $1")
            .bind(session_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;

        Ok(())
    }

    /// Merge guest wishlist into user wishlist on login
    pub async fn merge_guest_wishlist(&self, user_id: Uuid, session_id: &str) -> Result<usize, AppError> {
        let mut tx = self.pool.begin().await.map_err(AppError::Database)?;

        // Get guest items
        let guest_items: Vec<(Uuid,)> = sqlx::query_as(
            "SELECT variant_id FROM wishlist.guest_items WHERE session_id = $1"
        )
        .bind(session_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        let mut merged = 0;
        for (variant_id,) in guest_items {
            // Insert into user wishlist (ignore duplicates)
            let result = sqlx::query(
                "INSERT INTO wishlist.items (user_id, variant_id)
                 VALUES ($1, $2)
                 ON CONFLICT (user_id, variant_id) DO NOTHING"
            )
            .bind(user_id)
            .bind(variant_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

            if result.rows_affected() > 0 {
                merged += 1;
            }
        }

        // Delete guest items
        sqlx::query("DELETE FROM wishlist.guest_items WHERE session_id = $1")
            .bind(session_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

        tx.commit().await.map_err(AppError::Database)?;

        Ok(merged)
    }

    /// Check if variant is in user wishlist
    pub async fn is_in_wishlist(&self, user_id: Uuid, variant_id: Uuid) -> Result<bool, AppError> {
        let exists: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM wishlist.items WHERE user_id = $1 AND variant_id = $2)"
        )
        .bind(user_id)
        .bind(variant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(exists.0)
    }
}
