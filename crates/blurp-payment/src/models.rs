use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ─── Payment Request ───────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePaymentRequest {
    pub order_id: Uuid,
    pub payment_method: String, // e.g., "BANK_TRANSFER", "EWALLET", "CREDIT_CARD"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentResponse {
    pub payment_id: Uuid,
    pub order_id: Uuid,
    pub external_id: String, // Xendit invoice ID
    pub status: String,
    pub amount_idr: i32,
    pub payment_url: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

// ─── Xendit Invoice Request ────────────────────────────────

#[derive(Debug, Serialize)]
pub struct XenditInvoiceRequest {
    pub external_id: String,
    pub amount: i32,
    pub description: String,
    pub invoice_duration: i32, // seconds
    pub currency: String,
    pub reminder_time: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub success_redirect_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_redirect_url: Option<String>,
}

// ─── Xendit Invoice Response ───────────────────────────────

#[derive(Debug, Deserialize)]
pub struct XenditInvoiceResponse {
    pub id: String,
    pub external_id: String,
    pub user_id: String,
    pub status: String,
    pub merchant_name: String,
    pub amount: i32,
    pub payer_email: Option<String>,
    pub description: String,
    pub expiry_date: String,
    pub invoice_url: String,
    pub currency: String,
    pub created: String,
    pub updated: String,
}

// ─── Xendit Webhook Callback ───────────────────────────────

#[derive(Debug, Deserialize)]
pub struct XenditWebhookCallback {
    pub id: String,
    pub external_id: String,
    pub user_id: String,
    pub status: String,
    pub merchant_name: String,
    pub amount: i32,
    pub paid_amount: Option<i32>,
    pub payer_email: Option<String>,
    pub description: String,
    pub created: String,
    pub updated: String,
    pub currency: String,
    pub paid_at: Option<String>,
    pub payment_method: Option<String>,
    pub payment_channel: Option<String>,
    pub payment_id: Option<String>,
}
