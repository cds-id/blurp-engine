pub mod error;
pub mod models;
pub mod order;
pub mod handlers;

pub use models::*;
pub use order::OrderService;
pub use handlers::*;

pub async fn migrate(pool: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
