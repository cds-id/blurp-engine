pub mod extractors;
pub mod handlers;
pub mod models;
pub mod wishlist;

pub use extractors::*;
pub use handlers::*;
pub use models::*;
pub use wishlist::*;

pub async fn migrate(pool: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
