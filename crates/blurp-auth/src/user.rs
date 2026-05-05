use blurp_core::error::AppError;
use sqlx::PgPool;
use uuid::Uuid;

pub struct UserService {
    pool: PgPool,
}

impl UserService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Get or create user by email
    pub async fn get_or_create(&self, email: &str) -> Result<Uuid, AppError> {
        let user_id = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT id FROM auth.users WHERE email = $1"
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AppError::Database(e))?
        .flatten();

        if let Some(id) = user_id {
            return Ok(id);
        }

        // Create new user
        let new_id = Uuid::new_v7();
        sqlx::query(
            "INSERT INTO auth.users (id, email, name, is_guest) VALUES ($1, $2, $3, false)"
        )
        .bind(new_id)
        .bind(email)
        .bind(email.split('@').next().unwrap_or("User"))
        .execute(&self.pool)
        .await
        .map_err(|e| AppError::Database(e))?;

        Ok(new_id)
    }

    /// Get user by ID
    pub async fn get_by_id(&self, user_id: Uuid) -> Result<Option<(Uuid, String)>, AppError> {
        sqlx::query_as::<_, (Uuid, String)>("SELECT id, email FROM auth.users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| AppError::Database(e))
    }
}
