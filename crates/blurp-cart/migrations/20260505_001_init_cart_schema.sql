-- Create cart schema
CREATE SCHEMA IF NOT EXISTS cart;

-- Carts table
CREATE TABLE cart.carts (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID,
  guest_id VARCHAR(255),
  expires_at TIMESTAMPTZ NOT NULL,
  created_at TIMESTAMPTZ DEFAULT now(),
  updated_at TIMESTAMPTZ DEFAULT now()
);

-- Cart items table
CREATE TABLE cart.cart_items (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  cart_id UUID NOT NULL REFERENCES cart.carts(id) ON DELETE CASCADE,
  variant_id UUID NOT NULL,
  quantity INT NOT NULL,
  created_at TIMESTAMPTZ DEFAULT now(),
  updated_at TIMESTAMPTZ DEFAULT now()
);

-- Wishlist items table
CREATE TABLE cart.wishlist_items (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL,
  product_id UUID NOT NULL,
  created_at TIMESTAMPTZ DEFAULT now()
);

-- Indexes
CREATE INDEX idx_cart_carts_user_id ON cart.carts(user_id);
CREATE INDEX idx_cart_carts_guest_id ON cart.carts(guest_id);
CREATE INDEX idx_cart_carts_expires_at ON cart.carts(expires_at);
CREATE INDEX idx_cart_cart_items_cart_id ON cart.cart_items(cart_id);
CREATE INDEX idx_cart_cart_items_variant_id ON cart.cart_items(variant_id);
CREATE INDEX idx_cart_wishlist_items_user_id ON cart.wishlist_items(user_id);
CREATE INDEX idx_cart_wishlist_items_product_id ON cart.wishlist_items(product_id);
