-- Payment schema
CREATE SCHEMA IF NOT EXISTS payment;

CREATE TABLE IF NOT EXISTS payment.payments (
    id UUID PRIMARY KEY,
    order_id UUID NOT NULL,
    external_id TEXT NOT NULL, -- Xendit invoice ID
    provider TEXT NOT NULL DEFAULT 'xendit',
    status TEXT NOT NULL DEFAULT 'PENDING',
    amount_idr INTEGER NOT NULL,
    payment_url TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    paid_at TIMESTAMPTZ,
    payment_method TEXT,
    payment_channel TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_payments_order_id ON payment.payments(order_id);
CREATE INDEX idx_payments_external_id ON payment.payments(external_id);
CREATE INDEX idx_payments_status ON payment.payments(status);
