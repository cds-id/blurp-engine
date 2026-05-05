-- Guest order lookup tokens (signed JWT stored in email links)
CREATE TABLE IF NOT EXISTS orders.guest_order_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    order_id UUID NOT NULL REFERENCES orders.orders(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,  -- SHA256 hash of JWT
    email TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_guest_order_tokens_order ON orders.guest_order_tokens(order_id);
CREATE INDEX IF NOT EXISTS idx_guest_order_tokens_email ON orders.guest_order_tokens(email);
CREATE INDEX IF NOT EXISTS idx_guest_order_tokens_expires ON orders.guest_order_tokens(expires_at);
