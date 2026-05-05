use crate::models::*;

// ─── Base Template ─────────────────────────────────────────

fn base_html(title: &str, content: &str) -> String {
    format!(r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{}</title>
    <style>
        body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; line-height: 1.6; color: #333; margin: 0; padding: 0; background: #f5f5f5; }}
        .container {{ max-width: 600px; margin: 0 auto; padding: 20px; }}
        .card {{ background: #fff; border-radius: 8px; padding: 32px; box-shadow: 0 2px 4px rgba(0,0,0,0.1); }}
        .logo {{ text-align: center; margin-bottom: 24px; }}
        .logo h1 {{ color: #2563eb; margin: 0; font-size: 28px; }}
        .btn {{ display: inline-block; padding: 12px 24px; background: #2563eb; color: #fff !important; text-decoration: none; border-radius: 6px; font-weight: 600; }}
        .btn:hover {{ background: #1d4ed8; }}
        .footer {{ text-align: center; margin-top: 24px; color: #666; font-size: 14px; }}
        .items-table {{ width: 100%; border-collapse: collapse; margin: 16px 0; }}
        .items-table th, .items-table td {{ padding: 12px; text-align: left; border-bottom: 1px solid #eee; }}
        .items-table th {{ background: #f9fafb; font-weight: 600; }}
        .total-row {{ font-weight: 600; font-size: 18px; }}
    </style>
</head>
<body>
    <div class="container">
        <div class="card">
            <div class="logo"><h1>SoraStore</h1></div>
            {}
        </div>
        <div class="footer">
            <p>&copy; 2026 SoraStore. All rights reserved.</p>
            <p>If you didn't request this email, please ignore it.</p>
        </div>
    </div>
</body>
</html>"#, title, content)
}

fn format_idr(amount: i64) -> String {
    let s = amount.to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.insert(0, '.');
        }
        result.insert(0, c);
    }
    format!("Rp {}", result)
}

// ─── Registration ──────────────────────────────────────────

pub fn registration_html(data: &RegistrationData) -> String {
    let content = format!(r#"
        <h2>Welcome, {}!</h2>
        <p>Thank you for creating an account with SoraStore. Please verify your email address to complete your registration.</p>
        <p style="text-align: center; margin: 32px 0;">
            <a href="{}" class="btn">Verify Email Address</a>
        </p>
        <p style="color: #666; font-size: 14px;">If the button doesn't work, copy and paste this link into your browser:</p>
        <p style="word-break: break-all; color: #2563eb; font-size: 14px;">{}</p>
    "#, data.name, data.verification_link, data.verification_link);
    
    base_html("Verify your email - SoraStore", &content)
}

pub fn registration_text(data: &RegistrationData) -> String {
    format!(r#"Welcome, {}!

Thank you for creating an account with SoraStore. Please verify your email address by clicking the link below:

{}

If you didn't create this account, please ignore this email.

- The SoraStore Team"#, data.name, data.verification_link)
}

// ─── Welcome ───────────────────────────────────────────────

pub fn welcome_html(data: &WelcomeData) -> String {
    let content = format!(r#"
        <h2>Welcome to SoraStore, {}!</h2>
        <p>Your account has been verified and you're all set to start shopping!</p>
        <p>Here's what you can do:</p>
        <ul>
            <li>Browse our latest products</li>
            <li>Add items to your cart</li>
            <li>Track your orders</li>
            <li>Save your favorite items</li>
        </ul>
        <p style="text-align: center; margin: 32px 0;">
            <a href="https://sorastore.com" class="btn">Start Shopping</a>
        </p>
    "#, data.name);
    
    base_html("Welcome to SoraStore!", &content)
}

pub fn welcome_text(data: &WelcomeData) -> String {
    format!(r#"Welcome to SoraStore, {}!

Your account has been verified and you're all set to start shopping!

Visit https://sorastore.com to browse our products.

- The SoraStore Team"#, data.name)
}

// ─── Magic Link ────────────────────────────────────────────

pub fn magic_link_html(data: &MagicLinkData) -> String {
    let content = format!(r#"
        <h2>Login to SoraStore</h2>
        <p>Hi {},</p>
        <p>Click the button below to log in to your account. This link will expire in {} minutes.</p>
        <p style="text-align: center; margin: 32px 0;">
            <a href="{}" class="btn">Log In Now</a>
        </p>
        <p style="color: #666; font-size: 14px;">If you didn't request this login link, you can safely ignore this email.</p>
        <p style="word-break: break-all; color: #2563eb; font-size: 14px;">{}</p>
    "#, data.name, data.expires_in_minutes, data.magic_link, data.magic_link);
    
    base_html("Login to SoraStore", &content)
}

pub fn magic_link_text(data: &MagicLinkData) -> String {
    format!(r#"Hi {},

Click this link to log in to your SoraStore account. This link will expire in {} minutes:

{}

If you didn't request this, please ignore this email.

- The SoraStore Team"#, data.name, data.expires_in_minutes, data.magic_link)
}

// ─── Password Reset ────────────────────────────────────────

pub fn password_reset_html(data: &PasswordResetData) -> String {
    let content = format!(r#"
        <h2>Reset Your Password</h2>
        <p>Hi {},</p>
        <p>We received a request to reset your password. Click the button below to create a new password. This link will expire in {} minutes.</p>
        <p style="text-align: center; margin: 32px 0;">
            <a href="{}" class="btn">Reset Password</a>
        </p>
        <p style="color: #666; font-size: 14px;">If you didn't request a password reset, you can safely ignore this email.</p>
    "#, data.name, data.expires_in_minutes, data.reset_link);
    
    base_html("Reset your password - SoraStore", &content)
}

pub fn password_reset_text(data: &PasswordResetData) -> String {
    format!(r#"Hi {},

We received a request to reset your password. Click this link to create a new password (expires in {} minutes):

{}

If you didn't request this, please ignore this email.

- The SoraStore Team"#, data.name, data.expires_in_minutes, data.reset_link)
}

// ─── Order Confirmation ────────────────────────────────────

pub fn order_confirmation_html(data: &OrderConfirmationData) -> String {
    let mut items_html = String::new();
    for item in &data.items {
        items_html.push_str(&format!(r#"
            <tr>
                <td>{} - {}</td>
                <td style="text-align: center;">{}</td>
                <td style="text-align: right;">{}</td>
            </tr>
        "#, item.product_name, item.variant_name, item.quantity, format_idr(item.price_idr)));
    }

    let tracking_section = if let Some(ref link) = data.tracking_link {
        format!(r#"
            <p style="text-align: center; margin: 24px 0;">
                <a href="{}" class="btn">Track Your Order</a>
            </p>
        "#, link)
    } else {
        String::new()
    };

    let content = format!(r#"
        <h2>Order Confirmed!</h2>
        <p>Hi {},</p>
        <p>Thank you for your order! We've received your order <strong>{}</strong> and will process it shortly.</p>
        
        <h3>Order Details</h3>
        <table class="items-table">
            <thead>
                <tr>
                    <th>Item</th>
                    <th style="text-align: center;">Qty</th>
                    <th style="text-align: right;">Price</th>
                </tr>
            </thead>
            <tbody>
                {}
                <tr class="total-row">
                    <td colspan="2">Total</td>
                    <td style="text-align: right;">{}</td>
                </tr>
            </tbody>
        </table>
        
        <h3>Shipping Address</h3>
        <p>{}</p>
        
        {}
    "#, data.name, data.order_number, items_html, format_idr(data.total_idr), data.shipping_address, tracking_section);
    
    base_html(&format!("Order Confirmed - {}", data.order_number), &content)
}

pub fn order_confirmation_text(data: &OrderConfirmationData) -> String {
    let mut items_text = String::new();
    for item in &data.items {
        items_text.push_str(&format!("- {} x {} ({}): {}\n", 
            item.quantity, item.product_name, item.variant_name, format_idr(item.price_idr)));
    }

    let tracking = if let Some(ref link) = data.tracking_link {
        format!("\nTrack your order: {}\n", link)
    } else {
        String::new()
    };

    format!(r#"Hi {},

Thank you for your order! Order {} has been confirmed.

Order Details:
{}
Total: {}

Shipping to:
{}
{}
- The SoraStore Team"#, data.name, data.order_number, items_text, format_idr(data.total_idr), data.shipping_address, tracking)
}

// ─── Order Shipped ─────────────────────────────────────────

pub fn order_shipped_html(data: &OrderShippedData) -> String {
    let tracking_btn = if let Some(ref link) = data.tracking_link {
        format!(r#"
            <p style="text-align: center; margin: 24px 0;">
                <a href="{}" class="btn">Track Package</a>
            </p>
        "#, link)
    } else {
        String::new()
    };

    let content = format!(r#"
        <h2>Your Order Has Shipped!</h2>
        <p>Hi {},</p>
        <p>Great news! Your order <strong>{}</strong> is on its way.</p>
        
        <div style="background: #f9fafb; padding: 16px; border-radius: 8px; margin: 24px 0;">
            <p style="margin: 0;"><strong>Courier:</strong> {}</p>
            <p style="margin: 8px 0 0;"><strong>Tracking Number:</strong> {}</p>
        </div>
        
        {}
    "#, data.name, data.order_number, data.courier, data.tracking_number, tracking_btn);
    
    base_html(&format!("Order Shipped - {}", data.order_number), &content)
}

pub fn order_shipped_text(data: &OrderShippedData) -> String {
    let tracking = if let Some(ref link) = data.tracking_link {
        format!("\nTrack your package: {}\n", link)
    } else {
        String::new()
    };

    format!(r#"Hi {},

Great news! Your order {} is on its way.

Courier: {}
Tracking Number: {}
{}
- The SoraStore Team"#, data.name, data.order_number, data.courier, data.tracking_number, tracking)
}

// ─── Guest Order Tracking ──────────────────────────────────

pub fn guest_tracking_html(data: &GuestTrackingData) -> String {
    let content = format!(r#"
        <h2>Track Your Order</h2>
        <p>Hi {},</p>
        <p>Here's your tracking link for order <strong>{}</strong>. Use this link to check your order status anytime.</p>
        <p style="text-align: center; margin: 32px 0;">
            <a href="{}" class="btn">Track Order</a>
        </p>
        <p style="color: #666; font-size: 14px;">This link is valid for 30 days. Bookmark it for easy access!</p>
        <p style="word-break: break-all; color: #2563eb; font-size: 14px;">{}</p>
    "#, data.name, data.order_number, data.tracking_link, data.tracking_link);
    
    base_html(&format!("Track Order - {}", data.order_number), &content)
}

pub fn guest_tracking_text(data: &GuestTrackingData) -> String {
    format!(r#"Hi {},

Here's your tracking link for order {}:

{}

This link is valid for 30 days. Bookmark it for easy access!

- The SoraStore Team"#, data.name, data.order_number, data.tracking_link)
}
