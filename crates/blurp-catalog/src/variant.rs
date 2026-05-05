use crate::models::{CreateAttribute, CreateVariant, UpdateVariant, Variant, VariantAttribute};
use blurp_core::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

pub struct VariantService {
    pool: PgPool,
}

impl VariantService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, product_id: Uuid, input: CreateVariant) -> Result<Variant, AppError> {
        let mut tx = self.pool.begin().await.map_err(AppError::Database)?;

        let variant = sqlx::query_as::<_, Variant>(
            "INSERT INTO catalog.variants (product_id, name, sku, price_idr, stock, weight_grams, length_mm, width_mm, height_mm)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             RETURNING *"
        )
        .bind(product_id)
        .bind(&input.name)
        .bind(&input.sku)
        .bind(input.price_idr)
        .bind(input.stock)
        .bind(input.weight_grams)
        .bind(input.length_mm)
        .bind(input.width_mm)
        .bind(input.height_mm)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        if let Some(attrs) = input.attributes {
            for attr in attrs {
                sqlx::query(
                    "INSERT INTO catalog.variant_attributes (variant_id, key, value)
                     VALUES ($1, $2, $3)"
                )
                .bind(variant.id)
                .bind(&attr.key)
                .bind(&attr.value)
                .execute(&mut *tx)
                .await
                .map_err(AppError::Database)?;
            }
        }

        tx.commit().await.map_err(AppError::Database)?;
        Ok(variant)
    }

    pub async fn get_by_id(&self, id: Uuid) -> Result<Variant, AppError> {
        sqlx::query_as::<_, Variant>(
            "SELECT * FROM catalog.variants WHERE id = $1 AND deleted_at IS NULL"
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("Variant not found".into()))
    }

    pub async fn update(&self, id: Uuid, input: UpdateVariant) -> Result<Variant, AppError> {
        let existing = self.get_by_id(id).await?;

        let variant = sqlx::query_as::<_, Variant>(
            "UPDATE catalog.variants
             SET name = $1, sku = $2, price_idr = $3, stock = $4,
                 weight_grams = $5, length_mm = $6, width_mm = $7, height_mm = $8,
                 updated_at = now()
             WHERE id = $9
             RETURNING *"
        )
        .bind(input.name.unwrap_or(existing.name))
        .bind(input.sku.unwrap_or(existing.sku))
        .bind(input.price_idr.unwrap_or(existing.price_idr))
        .bind(input.stock.unwrap_or(existing.stock))
        .bind(input.weight_grams.or(existing.weight_grams))
        .bind(input.length_mm.or(existing.length_mm))
        .bind(input.width_mm.or(existing.width_mm))
        .bind(input.height_mm.or(existing.height_mm))
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(variant)
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        sqlx::query("UPDATE catalog.variants SET deleted_at = now(), updated_at = now() WHERE id = $1 AND deleted_at IS NULL")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;

        Ok(())
    }

    pub async fn set_attributes(&self, variant_id: Uuid, attrs: Vec<CreateAttribute>) -> Result<Vec<VariantAttribute>, AppError> {
        let mut tx = self.pool.begin().await.map_err(AppError::Database)?;

        // Delete existing attributes
        sqlx::query("DELETE FROM catalog.variant_attributes WHERE variant_id = $1")
            .bind(variant_id)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;

        // Insert new attributes
        for attr in &attrs {
            sqlx::query(
                "INSERT INTO catalog.variant_attributes (variant_id, key, value)
                 VALUES ($1, $2, $3)"
            )
            .bind(variant_id)
            .bind(&attr.key)
            .bind(&attr.value)
            .execute(&mut *tx)
            .await
            .map_err(AppError::Database)?;
        }

        tx.commit().await.map_err(AppError::Database)?;

        // Return all attributes
        self.get_attributes(variant_id).await
    }

    pub async fn get_attributes(&self, variant_id: Uuid) -> Result<Vec<VariantAttribute>, AppError> {
        let attrs = sqlx::query_as::<_, VariantAttribute>(
            "SELECT * FROM catalog.variant_attributes WHERE variant_id = $1 ORDER BY key"
        )
        .bind(variant_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(attrs)
    }
}
