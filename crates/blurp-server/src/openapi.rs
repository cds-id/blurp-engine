use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Blurp Engine API",
        version = "0.1.0",
        description = "E-commerce backend API built with Rust and Axum",
    ),
    tags(
        (name = "auth", description = "Authentication endpoints"),
        (name = "catalog", description = "Product catalog management"),
        (name = "cart", description = "Shopping cart operations"),
        (name = "wishlist", description = "Wishlist management"),
        (name = "orders", description = "Order processing"),
        (name = "shipping", description = "Shipping calculations"),
        (name = "payments", description = "Payment processing"),
        (name = "admin", description = "Admin operations"),
    ),
)]
pub struct ApiDoc;
