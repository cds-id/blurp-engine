-- Order status event timeline
CREATE TABLE orders.order_events (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  order_id UUID NOT NULL REFERENCES orders.orders(id) ON DELETE CASCADE,
  status VARCHAR(50) NOT NULL,
  note TEXT,
  actor VARCHAR(100), -- 'system', 'user', 'admin:{admin_id}'
  created_at TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_order_events_order_id ON orders.order_events(order_id);
CREATE INDEX idx_order_events_created_at ON orders.order_events(order_id, created_at);
