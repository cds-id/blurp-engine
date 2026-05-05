pub mod error;
pub mod handlers;
pub mod upload;

pub use handlers::MediaState;
pub use upload::MediaUploader;

pub async fn migrate(pool: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
