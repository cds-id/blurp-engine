use blurp_core::error::AppError;
use chrono::{Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

pub struct StockService {
    pool: PgPool,
}

impl StockService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Reserve stock for checkout (locks inventory for 15 minutes)
    pub async fn reserve_stock(
        &self,
        variant_id: Uuid,
        quantity: i32,
        order_id: Option<Uuid>,
    ) -> Result<Uuid, AppError> {
        let expires_at = Utc::now() + Duration::minutes(15);
        
        let mut tx = self.pool.begin().await.map_err(AppError::Database)?;
        
        // Lock variant row and check available stock
        let available: i32 = sqlx::query_scalar(
            "SELECT catalog.get_available_stock($1)"
        )
        .bind(variant_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;
        
        if available < quantity {
            return Err(AppError::BadRequest(
                format!("Insufficient stock. Available: {}, Requested: {}", available, quantity)
            ));
        }
        
        // Create reservation
        let reservation_id = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO catalog.stock_reservations 
             (variant_id, order_id, quantity, expires_at)
             VALUES ($1, $2, $3, $4)
             RETURNING id"
        )
        .bind(variant_id)
        .bind(order_id)
        .bind(quantity)
        .bind(expires_at)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;
        
        tx.commit().await.map_err(AppError::Database)?;
        
        Ok(reservation_id)
    }

    /// Reserve stock for multiple items at once (atomic)
    pub async fn reserve_stock_batch(
        &self,
        items: &[(Uuid, i32)], // (variant_id, quantity)
        order_id: Option<Uuid>,
    ) -> Result<Vec<Uuid>, AppError> {
        let expires_at = Utc::now() + Duration::minutes(15);
        let mut tx = self.pool.begin().await.map_err(AppError::Database)?;
        let mut reservation_ids = Vec::new();
        
        for (variant_id, quantity) in items {
            // Check available stock
            let available: i32 = sqlx::query_scalar(
                "SELECT catalog.get_available_stock($1)"
            )
            .bind(variant_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)?;
            
            if available < *quantity {
                // Rollback happens automatically when tx is dropped
                return Err(AppError::BadRequest(
                    format!("Insufficient stock for variant {}. Available: {}, Requested: {}", 
                            variant_id, available, quantity)
                ));
            }
            
            // Create reservation
            let reservation_id = sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO catalog.stock_reservations 
                 (variant_id, order_id, quantity, expires_at)
                 VALUES ($1, $2, $3, $4)
                 RETURNING id"
            )
            .bind(variant_id)
            .bind(order_id)
            .bind(quantity)
            .bind(expires_at)
            .fetch_one(&mut *tx)
            .await
            .map_err(AppError::Database)?;
            
            reservation_ids.push(reservation_id);
        }
        
        tx.commit().await.map_err(AppError::Database)?;
        Ok(reservation_ids)
    }

    /// Release reservation (on cancel or expiry)
    pub async fn release_reservation(&self, reservation_id: Uuid) -> Result<(), AppError> {
        sqlx::query("DELETE FROM catalog.stock_reservations WHERE id = $1")
            .bind(reservation_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;
        
        Ok(())
    }

    /// Release all reservations for an order
    pub async fn release_order_reservations(&self, order_id: Uuid) -> Result<(), AppError> {
        sqlx::query("DELETE FROM catalog.stock_reservations WHERE order_id = $1")
            .bind(order_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;
        
        Ok(())
    }

    /// Confirm reservation -> deduct actual stock (on payment success)
    pub async fn confirm_reservation(&self, order_id: Uuid) -> Result<(), AppError> {
        let mut tx = self.pool.begin().await.map_err(AppError::Database)?;
        
        // Get all reservations for order
        let reservations: Vec<(Uuid, i32)> = sqlx::query_as(
            "SELECT variant_id, quantity FROM catalog.stock_reservations WHERE order_id = $1"
        )
        .bind(order_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(AppError::Database)?;
        
        // Deduct stock for each variant
        for (variant_id, quantity) in reservations {
            sqlx::query(
                "UPDATE catalog.variants SET stock = stock - $1, updated_at = NOW() WHERE id = $2"
            )
            .bind(quantity)
            .bind(variant_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        }
        
        // Delete reservations
        sqlx::query("DELETE FROM catalog.stock_reservations WHERE order_id = $1")
            .bind(order_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        
        tx.commit().await.map_err(AppError::Database)?;
        
        Ok(())
    }

    /// Get available stock for variant
    pub async fn get_available_stock(&self, variant_id: Uuid) -> Result<i32, AppError> {
        let stock = sqlx::query_scalar::<_, i32>(
            "SELECT catalog.get_available_stock($1)"
        )
        .bind(variant_id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;
        
        Ok(stock)
    }

    /// Cleanup expired reservations (background job)
    pub async fn cleanup_expired(&self) -> Result<i32, AppError> {
        let deleted = sqlx::query_scalar::<_, i32>(
            "SELECT catalog.cleanup_expired_reservations()"
        )
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;
        
        Ok(deleted)
    }
}
