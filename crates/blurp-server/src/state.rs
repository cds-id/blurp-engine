use blurp_core::config::BlurpConfig;
use blurp_core::traits::{EmailProvider, PaymentProvider, ShippingProvider, StorageProvider};
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: redis::Client,
    pub config: Arc<BlurpConfig>,
    pub payment: Arc<dyn PaymentProvider>,
    pub shipping: Arc<dyn ShippingProvider>,
    pub email: Arc<dyn EmailProvider>,
    pub storage: Arc<dyn StorageProvider>,
}
