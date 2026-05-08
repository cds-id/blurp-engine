mod openapi;

use blurp_admin::handlers as admin;
use blurp_auth::AuthHandlers;
use blurp_cart::handlers as cart;
use blurp_catalog::handlers as catalog;
use blurp_media::{handlers as media, MediaState, MediaUploader};
use blurp_order::handlers as order;
use blurp_payment::{handlers as payment, PaymentService, PaymentState};
use blurp_shipping::{handlers as shipping, ShippingService, ShippingState};
use blurp_wishlist::{handlers as wishlist, WishlistService, WishlistState};
use blurp_worker;
use blurp_core::BlurpConfig;
use sqlx::postgres::PgPoolOptions;
use blurp_auth::AppState;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .json()
        .init();

    tracing::info!("Starting Blurp Engine");

    let config = BlurpConfig::load()?;

    tracing::info!("Connecting to database...");
    let db = PgPoolOptions::new()
        .max_connections(config.database.max_connections)
        .connect(&config.database.url)
        .await?;

    tracing::info!("Database pool created");

    let redis = redis::Client::open(config.redis.url.clone())?;
    tracing::info!("Connected to Redis");

    // Setup email service (try Mailgun first, fall back to SMTP)
    let email_service: Option<Arc<blurp_notification::EmailService>> = {
        use blurp_notification::{EmailService, MailgunProvider, SmtpProvider};

        if let Ok(provider) = MailgunProvider::from_env() {
            tracing::info!("Email: Mailgun configured");
            Some(Arc::new(EmailService::new(Box::new(provider))))
        } else if let Ok(provider) = SmtpProvider::from_env() {
            tracing::info!("Email: SMTP configured");
            Some(Arc::new(EmailService::new(Box::new(provider))))
        } else {
            tracing::warn!("Email: No provider configured");
            None
        }
    };

    let state = AppState {
        db,
        redis,
        config: Arc::new(config.clone()),
        email: email_service,
    };

    // Start background workers
    blurp_worker::start_workers(state.db.clone(), state.redis.clone());

    let uploader = Arc::new(MediaUploader::new(&config));
    let media_state = MediaState {
        db: state.db.clone(),
        uploader,
    };

    let shipping_service = ShippingService::new(
        config.shipping.api_key.clone(),
        state.redis.clone(),
    );
    let shipping_state = ShippingState {
        service: shipping_service.clone(),
    };
    let order_state = order::OrderState {
        db: state.db.clone(),
        shipping_service,
        origin_district_id: config.shipping.origin_district_id,
        email: state.email.clone(),
    };

    let payment_service = PaymentService::new(
        state.db.clone(),
        config.payment.api_key.clone(),
    );
    let payment_state = PaymentState {
        db: state.db.clone(),
        payment_service,
    };

    let media_routes = axum::Router::new()
        .route("/products/{id}/media", axum::routing::post(media::upload_product_media).get(media::list_product_media))
        .route("/products/{id}/media/{media_id}", axum::routing::put(media::update_product_media))
        .route("/products/{id}/media/reorder", axum::routing::put(media::reorder_product_media))
        .route("/products/{id}/variants/{variant_id}/media", axum::routing::post(media::upload_variant_media).get(media::list_variant_media))
        .route("/media/{id}", axum::routing::delete(media::delete_media))
        .with_state(media_state);

    let catalog_routes = axum::Router::new()
        .route("/categories", axum::routing::post(catalog::create_category).get(catalog::list_categories))
        .route("/categories/{id}", axum::routing::get(catalog::get_category).put(catalog::update_category).delete(catalog::delete_category))
        .route("/products", axum::routing::post(catalog::create_product).get(catalog::list_products))
        .route("/products/{id}", axum::routing::get(catalog::get_product).put(catalog::update_product).delete(catalog::delete_product))
        .route("/products/{id}/variants", axum::routing::post(catalog::create_variant))
        .route("/variants/{id}", axum::routing::put(catalog::update_variant).delete(catalog::delete_variant))
        .with_state(state.db.clone());

    let cart_routes = axum::Router::new()
        .route("/", axum::routing::get(cart::get_cart).delete(cart::clear_cart))
        .route("/items", axum::routing::post(cart::add_item))
        .route("/items/{id}", axum::routing::put(cart::update_item).delete(cart::remove_item))
        .route("/wishlist", axum::routing::get(cart::get_wishlist).post(cart::toggle_wishlist))
        .with_state(state.db.clone());

    let order_routes = axum::Router::new()
        .route("/shipping-quote", axum::routing::post(order::shipping_quote))
        .route("/checkout", axum::routing::post(order::checkout))
        .route("/guest/lookup", axum::routing::post(order::guest_order_lookup))
        .route("/", axum::routing::get(order::list_orders))
        .route("/{id}", axum::routing::get(order::get_order))
        .route("/{id}/cancel", axum::routing::post(order::cancel_order))
        .route("/{id}/reorder", axum::routing::post(order::reorder))
        .with_state(order_state);

    let shipping_routes = axum::Router::new()
        .route("/cost", axum::routing::post(shipping::calculate_cost))
        .route("/provinces", axum::routing::get(shipping::get_provinces))
        .route("/cities", axum::routing::get(shipping::get_cities))
        .route("/districts", axum::routing::get(shipping::get_districts))
        .with_state(shipping_state);

    let payment_routes = axum::Router::new()
        .route("/", axum::routing::post(payment::create_payment))
        .route("/webhook", axum::routing::post(payment::webhook))
        .route("/{order_id}", axum::routing::get(payment::get_payment))
        .with_state(payment_state);

    let admin_state = admin::AdminState {
        db: state.db.clone(),
        email: state.email.clone(),
    };
    let admin_routes = axum::Router::new()
        // Dashboard & Reports
        .route("/dashboard", axum::routing::get(admin::dashboard))
        .route("/reports/revenue", axum::routing::get(admin::revenue_report))
        .route("/reports/products", axum::routing::get(admin::product_report))
        // Users
        .route("/users", axum::routing::get(admin::list_users))
        .route("/users/{id}", axum::routing::get(admin::get_user).put(admin::update_user).delete(admin::delete_user))
        // Orders
        .route("/orders", axum::routing::get(admin::list_orders))
        .route("/orders/{id}", axum::routing::get(admin::get_order))
        .route("/orders/{id}/status", axum::routing::put(admin::update_order_status))
        .route("/orders/{id}/ship", axum::routing::put(admin::ship_order))
        // Products
        .route("/products", axum::routing::get(admin::list_products))
        .route("/products/{id}", axum::routing::get(admin::get_product).put(admin::update_product).delete(admin::delete_product))
        // Variants
        .route("/variants/{id}", axum::routing::put(admin::update_variant))
        .route("/variants/{id}/stock", axum::routing::put(admin::update_stock))
        // Settings
        .route("/settings/shipping", axum::routing::get(admin::get_shipping_settings))
        .route("/settings/general", axum::routing::get(admin::get_general_settings))
        .with_state(admin_state);

    let wishlist_service = WishlistService::new(state.db.clone());
    let wishlist_state = WishlistState {
        service: wishlist_service,
    };
    let wishlist_routes = axum::Router::new()
        .route("/", axum::routing::get(wishlist::get_wishlist).post(wishlist::add_to_wishlist).delete(wishlist::remove_from_wishlist))
        .route("/clear", axum::routing::delete(wishlist::clear_wishlist))
        .route("/merge", axum::routing::post(wishlist::merge_wishlist))
        .route("/check/{variant_id}", axum::routing::get(wishlist::check_in_wishlist))
        .with_state(wishlist_state);

    let mut app = axum::Router::new()
        .route("/health", axum::routing::get(|| async { axum::Json(serde_json::json!({"status": "ok"})) }))
        .route("/api/auth/magic-link", axum::routing::post(AuthHandlers::request_magic_link))
        .route("/api/auth/callback", axum::routing::post(AuthHandlers::magic_link_callback))
        .route("/api/auth/register", axum::routing::post(AuthHandlers::register))
        .route("/api/auth/login", axum::routing::post(AuthHandlers::login))
        .route("/api/auth/logout", axum::routing::post(AuthHandlers::logout))
        .route("/api/auth/refresh", axum::routing::post(AuthHandlers::refresh))
        .route("/api/auth/forgot-password", axum::routing::post(AuthHandlers::forgot_password))
        .route("/api/auth/reset-password", axum::routing::post(AuthHandlers::reset_password))
        .route("/api/users/me", axum::routing::get(AuthHandlers::me).put(AuthHandlers::update_me))
        .route("/api/users/me/password", axum::routing::post(AuthHandlers::change_password))
        .route("/api/users/me/addresses", axum::routing::get(AuthHandlers::list_addresses).post(AuthHandlers::create_address))
        .route("/api/users/me/addresses/{id}", axum::routing::get(AuthHandlers::get_address).put(AuthHandlers::update_address).delete(AuthHandlers::delete_address))
        .route("/api/users/me/addresses/{id}/default", axum::routing::put(AuthHandlers::set_default_address))
        .route("/api/users/me/notifications", axum::routing::get(AuthHandlers::get_notifications).put(AuthHandlers::update_notifications))
        .with_state(state)
        .nest("/api/catalog", catalog_routes)
        .nest("/api/catalog", media_routes)
        .nest("/api/cart", cart_routes)
        .nest("/api/wishlist", wishlist_routes)
        .nest("/api/orders", order_routes)
        .nest("/api/shipping", shipping_routes)
        .nest("/api/payments", payment_routes)
        .nest("/api/admin", admin_routes);

    // Add Swagger UI only in development
    if matches!(config.app.environment, blurp_core::config::Env::Dev) {
        use utoipa::OpenApi;
        use utoipa_swagger_ui::SwaggerUi;
        
        tracing::info!("Swagger UI enabled at /swagger-ui");
        app = app.merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", openapi::ApiDoc::openapi()));
    }

    // CORS
    let cors = tower_http::cors::CorsLayer::new()
        .allow_origin(
            config.app.url.parse::<axum::http::HeaderValue>()
                .map(tower_http::cors::AllowOrigin::exact)
                .unwrap_or_else(|_| tower_http::cors::AllowOrigin::any())
        )
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::DELETE,
            axum::http::Method::PATCH,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::CONTENT_TYPE,
            axum::http::header::AUTHORIZATION,
            axum::http::header::ACCEPT,
            axum::http::HeaderName::from_static("x-guest-id"),
        ])
        .allow_credentials(true)
        .max_age(std::time::Duration::from_secs(3600));

    let app = app.layer(cors);

    let listener = TcpListener::bind(&config.server.bind_addr).await?;
    tracing::info!("Listening on {} (CORS origin: {})", config.server.bind_addr, config.app.url);

    axum::serve(listener, app).await?;

    Ok(())
}
