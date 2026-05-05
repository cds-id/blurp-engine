pub mod error;
pub mod middleware;
pub mod models;
pub mod handlers;

pub use handlers::*;
pub use models::*;

pub async fn migrate(pool: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
