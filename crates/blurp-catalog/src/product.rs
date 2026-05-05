use crate::models::{
    CreateProduct, CreateVariant, ListParams, PaginatedList, Product, ProductDetail, ProductMedia,
    UpdateProduct, Variant, VariantAttribute, VariantDetail,
};
use blurp_core::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

pub struct ProductService {
    pool: PgPool,
}

impl ProductService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, input: CreateProduct) -> Result<Product, AppError> {
        let mut tx = self.pool.begin().await.map_err(AppError::Database)?;

        // Insert product
        let product = sqlx::query_as::<_, Product>(
            "INSERT INTO catalog.products (category_id, name, slug, description, base_price_idr, weight_grams, sku, length_mm, width_mm, height_mm)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             RETURNING *"
        )
        .bind(input.category_id)
        .bind(&input.name)
        .bind(&input.slug)
        .bind(&input.description)
        .bind(input.base_price_idr)
        .bind(input.weight_grams)
        .bind(&input.sku)
        .bind(input.length_mm)
        .bind(input.width_mm)
        .bind(input.height_mm)
        .fetch_one(&mut *tx)
        .await
        .map_err(AppError::Database)?;

        // Insert variants if provided
        if let Some(variants) = input.variants {
            for v in variants {
                let variant = sqlx::query_as::<_, Variant>(
                    "INSERT INTO catalog.variants (product_id, name, sku, price_idr, stock, weight_grams, length_mm, width_mm, height_mm)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                     RETURNING *"
                )
                .bind(product.id)
                .bind(&v.name)
                .bind(&v.sku)
                .bind(v.price_idr)
                .bind(v.stock)
                .bind(v.weight_grams)
                .bind(v.length_mm)
                .bind(v.width_mm)
                .bind(v.height_mm)
                .fetch_one(&mut *tx)
                .await
                .map_err(AppError::Database)?;

                // Insert attributes
                if let Some(attrs) = v.attributes {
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
            }
        }

        tx.commit().await.map_err(AppError::Database)?;
        Ok(product)
    }

    pub async fn list(&self, params: ListParams) -> Result<PaginatedList<Product>, AppError> {
        let page = params.page.unwrap_or(1).max(1);
        let per_page = params.per_page.unwrap_or(20).min(100);
        let offset = ((page - 1) * per_page) as i64;
        let active_only = params.active_only.unwrap_or(true);

        let mut conditions = vec!["deleted_at IS NULL".to_string()];
        if active_only {
            conditions.push("is_active = true".to_string());
        }
        if let Some(cat_id) = params.category_id {
            conditions.push(format!("category_id = '{}'", cat_id));
        }
        if let Some(ref search) = params.search {
            conditions.push(format!("(name ILIKE '%{}%' OR sku ILIKE '%{}%')", search, search));
        }

        let where_clause = conditions.join(" AND ");

        let count_query = format!(
            "SELECT COUNT(*) FROM catalog.products WHERE {}",
            where_clause
        );
        let total: (i64,) = sqlx::query_as(&count_query)
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::Database)?;

        let list_query = format!(
            "SELECT * FROM catalog.products WHERE {} ORDER BY created_at DESC LIMIT {} OFFSET {}",
            where_clause, per_page, offset
        );
        let items: Vec<Product> = sqlx::query_as(&list_query)
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::Database)?;

        Ok(PaginatedList {
            items,
            total: total.0,
            page,
            per_page,
        })
    }

    pub async fn get_by_slug(&self, slug: &str) -> Result<ProductDetail, AppError> {
        let product = sqlx::query_as::<_, Product>(
            "SELECT * FROM catalog.products WHERE slug = $1 AND deleted_at IS NULL"
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("Product not found".into()))?;

        let variants = self.get_variants_with_attributes(product.id).await?;
        let media = self.get_media(product.id).await?;

        Ok(ProductDetail {
            product,
            variants,
            media,
        })
    }

    pub async fn get_by_id(&self, id: Uuid) -> Result<Product, AppError> {
        sqlx::query_as::<_, Product>(
            "SELECT * FROM catalog.products WHERE id = $1 AND deleted_at IS NULL"
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("Product not found".into()))
    }

    pub async fn get_detail_by_id(&self, id: Uuid) -> Result<ProductDetail, AppError> {
        let product = self.get_by_id(id).await?;
        let variants = self.get_variants_with_attributes(product.id).await?;
        let media = self.get_media(product.id).await?;
        Ok(ProductDetail { product, variants, media })
    }

    pub async fn update(&self, id: Uuid, input: UpdateProduct) -> Result<Product, AppError> {
        let existing = self.get_by_id(id).await?;

        let product = sqlx::query_as::<_, Product>(
            "UPDATE catalog.products
             SET name = $1, slug = $2, description = $3, base_price_idr = $4,
                 weight_grams = $5, sku = $6, length_mm = $7, width_mm = $8,
                 height_mm = $9, is_active = $10, updated_at = now()
             WHERE id = $11
             RETURNING *"
        )
        .bind(input.name.unwrap_or(existing.name))
        .bind(input.slug.unwrap_or(existing.slug))
        .bind(input.description.or(existing.description))
        .bind(input.base_price_idr.unwrap_or(existing.base_price_idr))
        .bind(input.weight_grams.unwrap_or(existing.weight_grams))
        .bind(input.sku.unwrap_or(existing.sku))
        .bind(input.length_mm.or(existing.length_mm))
        .bind(input.width_mm.or(existing.width_mm))
        .bind(input.height_mm.or(existing.height_mm))
        .bind(input.is_active.or(existing.is_active))
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(product)
    }

    pub async fn soft_delete(&self, id: Uuid) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE catalog.products SET deleted_at = now(), updated_at = now() WHERE id = $1 AND deleted_at IS NULL"
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(())
    }

    async fn get_variants_with_attributes(&self, product_id: Uuid) -> Result<Vec<VariantDetail>, AppError> {
        let variants = sqlx::query_as::<_, Variant>(
            "SELECT * FROM catalog.variants WHERE product_id = $1 AND deleted_at IS NULL ORDER BY created_at"
        )
        .bind(product_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        let mut details = Vec::new();
        for variant in variants {
            let attributes = sqlx::query_as::<_, VariantAttribute>(
                "SELECT * FROM catalog.variant_attributes WHERE variant_id = $1 ORDER BY key"
            )
            .bind(variant.id)
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::Database)?;

            details.push(VariantDetail { variant, attributes });
        }

        Ok(details)
    }

    async fn get_media(&self, product_id: Uuid) -> Result<Vec<ProductMedia>, AppError> {
        let media = sqlx::query_as::<_, ProductMedia>(
            "SELECT pm.id, pm.media_id, pm.position, pm.is_primary, pm.alt_text,
                    ma.cdn_url, ma.content_type
             FROM catalog.product_media pm
             JOIN media.media_assets ma ON pm.media_id = ma.id
             WHERE pm.product_id = $1
             ORDER BY pm.position"
        )
        .bind(product_id)
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(media)
    }
}
