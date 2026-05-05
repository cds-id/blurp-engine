-- Create orders schema
CREATE SCHEMA IF NOT EXISTS orders;

-- Orders table
CREATE TABLE orders.orders (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL,
  order_number VARCHAR(50) UNIQUE NOT NULL,
  status VARCHAR(50) NOT NULL DEFAULT 'pending',
  subtotal_idr INT NOT NULL,
  shipping_cost_idr INT NOT NULL,
  tax_idr INT NOT NULL,
  total_idr INT NOT NULL,
  shipping_address JSONB NOT NULL,
  billing_address JSONB,
  notes TEXT,
  created_at TIMESTAMPTZ DEFAULT now(),
  updated_at TIMESTAMPTZ DEFAULT now()
);

-- Order items table
CREATE TABLE orders.order_items (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  order_id UUID NOT NULL REFERENCES orders.orders(id) ON DELETE CASCADE,
  variant_id UUID NOT NULL,
  quantity INT NOT NULL,
  unit_price_idr INT NOT NULL,
  created_at TIMESTAMPTZ DEFAULT now()
);

-- Fulfillment table
CREATE TABLE orders.fulfillment (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  order_id UUID NOT NULL REFERENCES orders.orders(id) ON DELETE CASCADE,
  status VARCHAR(50) NOT NULL DEFAULT 'pending',
  tracking_number VARCHAR(100),
  courier VARCHAR(50),
  shipped_at TIMESTAMPTZ,
  delivered_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ DEFAULT now(),
  updated_at TIMESTAMPTZ DEFAULT now()
);

-- Indexes
CREATE INDEX idx_orders_orders_user_id ON orders.orders(user_id);
CREATE INDEX idx_orders_orders_status ON orders.orders(status);
CREATE INDEX idx_orders_orders_order_number ON orders.orders(order_number);
CREATE INDEX idx_orders_order_items_order_id ON orders.order_items(order_id);
CREATE INDEX idx_orders_fulfillment_order_id ON orders.fulfillment(order_id);
CREATE INDEX idx_orders_fulfillment_status ON orders.fulfillment(status);
