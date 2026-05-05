pub mod email;
pub mod error;
pub mod jwt;
pub mod magic_link;
pub mod user;

pub use jwt::{Claims, JwtService};
pub use magic_link::MagicLinkService;
pub use user::UserService;

pub async fn migrate(pool: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
