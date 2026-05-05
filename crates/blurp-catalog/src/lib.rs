pub mod category;
pub mod error;
pub mod handlers;
pub mod models;
pub mod product;
pub mod stock;
pub mod variant;

pub async fn migrate(pool: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
