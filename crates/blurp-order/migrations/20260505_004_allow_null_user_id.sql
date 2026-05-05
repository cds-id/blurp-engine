-- Allow NULL user_id for guest orders
ALTER TABLE orders.orders ALTER COLUMN user_id DROP NOT NULL;

-- Add index for guest orders (where user_id IS NULL)
CREATE INDEX idx_orders_guest ON orders.orders(id) WHERE user_id IS NULL;
