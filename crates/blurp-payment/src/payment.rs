use crate::models::*;
use blurp_catalog::stock::StockService;
use blurp_core::error::AppError;
use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct PaymentService {
    pool: PgPool,
    api_key: String,
    http_client: reqwest::Client,
}

impl PaymentService {
    pub fn new(pool: PgPool, api_key: String) -> Self {
        Self {
            pool,
            api_key,
            http_client: reqwest::Client::new(),
        }
    }

    /// Create payment invoice via Xendit
    pub async fn create_payment(
        &self,
        order_id: Uuid,
        amount_idr: i32,
        description: String,
    ) -> Result<PaymentResponse, AppError> {
        let external_id = format!("ORDER-{}", order_id);
        
        // Create Xendit invoice
        let xendit_req = XenditInvoiceRequest {
            external_id: external_id.clone(),
            amount: amount_idr,
            description,
            invoice_duration: 86400, // 24 hours
            currency: "IDR".to_string(),
            reminder_time: 1,
            success_redirect_url: Some("https://sorastore.com/payment/success".to_string()),
            failure_redirect_url: Some("https://sorastore.com/payment/failed".to_string()),
        };

        let response = self.http_client
            .post("https://api.xendit.co/v2/invoices")
            .basic_auth(&self.api_key, Some(""))
            .json(&xendit_req)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Xendit API error: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(AppError::Internal(format!(
                "Xendit returned {}: {}",
                status, body
            )));
        }

        let xendit_invoice: XenditInvoiceResponse = response.json().await
            .map_err(|e| AppError::Internal(format!("Failed to parse Xendit response: {}", e)))?;

        // Store payment record
        let payment_id = Uuid::now_v7();
        let expires_at = chrono::DateTime::parse_from_rfc3339(&xendit_invoice.expiry_date)
            .map_err(|e| AppError::Internal(format!("Invalid expiry date: {}", e)))?
            .with_timezone(&Utc);

        sqlx::query(
            r#"
            INSERT INTO payment.payments (
                id, order_id, external_id, provider, status, 
                amount_idr, payment_url, expires_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#
        )
        .bind(payment_id)
        .bind(order_id)
        .bind(&xendit_invoice.id)
        .bind("xendit")
        .bind(&xendit_invoice.status)
        .bind(amount_idr)
        .bind(&xendit_invoice.invoice_url)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        Ok(PaymentResponse {
            payment_id,
            order_id,
            external_id: xendit_invoice.id,
            status: xendit_invoice.status,
            amount_idr,
            payment_url: xendit_invoice.invoice_url,
            expires_at,
        })
    }

    /// Handle Xendit webhook callback
    pub async fn handle_webhook(&self, callback: XenditWebhookCallback) -> Result<(), AppError> {
        // Find payment by external_id (Xendit invoice id)
        let row = sqlx::query_as::<_, (Uuid, Uuid, String)>(
            "SELECT id, order_id, status FROM payment.payments WHERE external_id = $1"
        )
        .bind(&callback.id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound(format!("Payment not found: {}", callback.id)))?;

        let (payment_id, order_id, _old_status) = row;

        // Update payment status
        sqlx::query(
            "UPDATE payment.payments SET status = $1, updated_at = NOW() WHERE id = $2"
        )
        .bind(&callback.status)
        .bind(payment_id)
        .execute(&self.pool)
        .await
        .map_err(AppError::Database)?;

        // If paid, update order status to processing and confirm stock
        if callback.status == "PAID" {
            sqlx::query(
                "UPDATE orders.orders SET status = 'processing', updated_at = NOW() WHERE id = $1"
            )
            .bind(order_id)
            .execute(&self.pool)
            .await
            .map_err(AppError::Database)?;

            // Confirm stock reservation -> deduct actual inventory
            let stock_svc = StockService::new(self.pool.clone());
            if let Err(e) = stock_svc.confirm_reservation(order_id).await {
                tracing::error!("Failed to confirm stock for order {}: {:?}", order_id, e);
                // Continue - order is paid, handle inventory manually if needed
            }

            tracing::info!("Order {} marked as processing, stock deducted", order_id);
        }

        Ok(())
    }

    /// Get payment by order ID
    pub async fn get_payment_by_order(&self, order_id: Uuid) -> Result<PaymentResponse, AppError> {
        let row = sqlx::query_as::<_, (Uuid, Uuid, String, String, i32, String, chrono::DateTime<Utc>)>(
            r#"
            SELECT id, order_id, external_id, status, amount_idr, payment_url, expires_at
            FROM payment.payments
            WHERE order_id = $1
            ORDER BY created_at DESC
            LIMIT 1
            "#
        )
        .bind(order_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::Database)?
        .ok_or_else(|| AppError::NotFound("Payment not found".into()))?;

        Ok(PaymentResponse {
            payment_id: row.0,
            order_id: row.1,
            external_id: row.2,
            status: row.3,
            amount_idr: row.4,
            payment_url: row.5,
            expires_at: row.6,
        })
    }
}
