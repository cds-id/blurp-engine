use crate::models::{Category, CreateCategory, UpdateCategory};
use blurp_core::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

pub struct CategoryService {
    pool: PgPool,
}

impl CategoryService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, input: CreateCategory) -> Result<Category, AppError> {
        // Validate parent exists if provided
        if let Some(parent_id) = input.parent_id {
            let exists = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM catalog.categories WHERE id = $1)"
            )
            .bind(parent_id)
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::Database)?;

            if !exists {
                return Err(AppError::BadRequest("Parent category not found".into()));
            }
        }

        let category = sqlx::query_as::<_, Category>(
            "INSERT INTO catalog.categories (name, slug, description, parent_id)
             VALUES ($1, $2, $3, $4)
             RETURNING *"
        )
        .bind(&input.name)
        .bind(&input.slug)
        .bind(&input.description)
        .bind(input.parent_id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(category)
    }

    pub async fn list_tree(&self) -> Result<Vec<Category>, AppError> {
        let categories = sqlx::query_as::<_, Category>(
            "SELECT * FROM catalog.categories WHERE deleted_at IS NULL ORDER BY parent_id NULLS FIRST, name"
        )
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(categories)
    }

    pub async fn get_by_slug(&self, slug: &str) -> Result<Category, AppError> {
        let category = sqlx::query_as::<_, Category>(
            "SELECT * FROM catalog.categories WHERE slug = $1 AND deleted_at IS NULL"
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("Category not found".into()))?;

        Ok(category)
    }

    pub async fn get_by_id(&self, id: Uuid) -> Result<Category, AppError> {
        let category = sqlx::query_as::<_, Category>(
            "SELECT * FROM catalog.categories WHERE id = $1 AND deleted_at IS NULL"
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("Category not found".into()))?;

        Ok(category)
    }

    pub async fn update(&self, id: Uuid, input: UpdateCategory) -> Result<Category, AppError> {
        // Build dynamic update query
        let existing = self.get_by_id(id).await?;

        let name = input.name.unwrap_or(existing.name);
        let slug = input.slug.unwrap_or(existing.slug);
        let description = input.description.or(existing.description);
        let parent_id = match input.parent_id {
            Some(pid) => pid,
            None => existing.parent_id,
        };

        let category = sqlx::query_as::<_, Category>(
            "UPDATE catalog.categories
             SET name = $1, slug = $2, description = $3, parent_id = $4, updated_at = now()
             WHERE id = $5
             RETURNING *"
        )
        .bind(&name)
        .bind(&slug)
        .bind(&description)
        .bind(parent_id)
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(category)
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        // Block if category has active (non-deleted) products
        let has_products = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM catalog.products WHERE category_id = $1 AND deleted_at IS NULL)"
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        if has_products {
            return Err(AppError::BadRequest(
                "Cannot delete category with existing products".into(),
            ));
        }

        // Block if category has active children
        let has_children = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM catalog.categories WHERE parent_id = $1 AND deleted_at IS NULL)"
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::Database)?;

        if has_children {
            return Err(AppError::BadRequest(
                "Cannot delete category with child categories".into(),
            ));
        }

        // Soft-delete
        sqlx::query("UPDATE catalog.categories SET deleted_at = now(), updated_at = now() WHERE id = $1 AND deleted_at IS NULL")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;

        Ok(())
    }
}
