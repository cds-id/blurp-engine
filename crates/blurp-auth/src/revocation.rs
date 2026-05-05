use blurp_core::error::AppError;
use uuid::Uuid;

pub struct RevocationService {
    redis: redis::Client,
}

impl RevocationService {
    pub fn new(redis: redis::Client) -> Self {
        Self { redis }
    }

    pub async fn revoke(&self, user_id: Uuid) -> Result<(), AppError> {
        let mut conn = self
            .redis
            .get_multiplexed_async_connection()
            .await
            .map_err(|e| AppError::Redis(e))?;
        let key = format!("auth:revoked:{}", user_id);
        redis::cmd("SET")
            .arg(&key)
            .arg("1")
            .arg("EX")
            .arg(604800)
            .query_async(&mut conn)
            .await
            .map_err(|e| AppError::Redis(e))?;
        Ok(())
    }

    pub async fn is_revoked(&self, user_id: Uuid) -> Result<bool, AppError> {
        let mut conn = self
            .redis
            .get_multiplexed_async_connection()
            .await
            .map_err(|e| AppError::Redis(e))?;
        let key = format!("auth:revoked:{}", user_id);
        let exists: bool = redis::cmd("EXISTS")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .map_err(|e| AppError::Redis(e))?;
        Ok(exists)
    }
}
