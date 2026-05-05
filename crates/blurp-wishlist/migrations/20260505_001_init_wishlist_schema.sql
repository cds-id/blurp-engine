-- Wishlist schema
CREATE SCHEMA IF NOT EXISTS wishlist;

-- Wishlist items table
CREATE TABLE wishlist.items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL,
    variant_id UUID NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(user_id, variant_id)
);

CREATE INDEX idx_wishlist_user_id ON wishlist.items(user_id);
CREATE INDEX idx_wishlist_variant_id ON wishlist.items(variant_id);

-- Guest wishlist (session-based, merged on login)
CREATE TABLE wishlist.guest_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id VARCHAR(255) NOT NULL,
    variant_id UUID NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(session_id, variant_id)
);

CREATE INDEX idx_guest_wishlist_session ON wishlist.guest_items(session_id);
CREATE INDEX idx_guest_wishlist_variant ON wishlist.guest_items(variant_id);
