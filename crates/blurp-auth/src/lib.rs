pub mod email;
pub mod error;
pub mod extractors;
pub mod handlers;
pub mod jwt;
pub mod magic_link;
pub mod revocation;
pub mod user;

use std::sync::Arc;

pub use extractors::AuthUser;
pub use jwt::{Claims, JwtService};
pub use magic_link::MagicLinkService;
pub use user::UserService;

#[derive(Clone)]
pub struct AuthState {
    pub app_url: String,
    pub jwt: Arc<JwtService>,
    pub magic_link: Arc<MagicLinkService>,
    pub user: Arc<UserService>,
    pub email: Arc<email::MailgunEmailProvider>,
}

pub async fn migrate(pool: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("./migrations").run(pool).await
}
