-- Stock reservation for holding inventory during checkout/payment
CREATE TABLE IF NOT EXISTS catalog.stock_reservations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    variant_id UUID NOT NULL REFERENCES catalog.variants(id) ON DELETE CASCADE,
    order_id UUID,  -- NULL during cart, set after order creation
    quantity INT NOT NULL CHECK (quantity > 0),
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_stock_reservations_variant ON catalog.stock_reservations(variant_id);
CREATE INDEX IF NOT EXISTS idx_stock_reservations_expires ON catalog.stock_reservations(expires_at);
CREATE INDEX IF NOT EXISTS idx_stock_reservations_order ON catalog.stock_reservations(order_id);

-- Function to get available stock (stock - reserved)
CREATE OR REPLACE FUNCTION catalog.get_available_stock(p_variant_id UUID)
RETURNS INT AS $$
DECLARE
    v_stock INT;
    v_reserved INT;
BEGIN
    -- Get current stock
    SELECT stock INTO v_stock
    FROM catalog.variants
    WHERE id = p_variant_id;
    
    -- Get active reservations (not expired)
    SELECT COALESCE(SUM(quantity), 0) INTO v_reserved
    FROM catalog.stock_reservations
    WHERE variant_id = p_variant_id
      AND expires_at > NOW();
    
    RETURN GREATEST(v_stock - v_reserved, 0);
END;
$$ LANGUAGE plpgsql;

-- Cleanup expired reservations function
CREATE OR REPLACE FUNCTION catalog.cleanup_expired_reservations()
RETURNS INT AS $$
DECLARE
    v_deleted INT;
BEGIN
    DELETE FROM catalog.stock_reservations
    WHERE expires_at < NOW();
    
    GET DIAGNOSTICS v_deleted = ROW_COUNT;
    RETURN v_deleted;
END;
$$ LANGUAGE plpgsql;
