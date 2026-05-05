-- Create payment schema
CREATE SCHEMA IF NOT EXISTS payment;

-- Invoices table
CREATE TABLE payment.invoices (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  order_id UUID NOT NULL,
  external_id VARCHAR(255) UNIQUE NOT NULL,
  amount_idr INT NOT NULL,
  status VARCHAR(50) NOT NULL DEFAULT 'pending',
  payment_url TEXT,
  expires_at TIMESTAMPTZ NOT NULL,
  created_at TIMESTAMPTZ DEFAULT now(),
  updated_at TIMESTAMPTZ DEFAULT now()
);

-- Transactions table
CREATE TABLE payment.transactions (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  invoice_id UUID NOT NULL REFERENCES payment.invoices(id),
  external_id VARCHAR(255) UNIQUE NOT NULL,
  amount_idr INT NOT NULL,
  status VARCHAR(50) NOT NULL,
  method VARCHAR(50),
  settled_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ DEFAULT now()
);

-- Settlements table
CREATE TABLE payment.settlements (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  settlement_date DATE NOT NULL UNIQUE,
  total_idr INT NOT NULL,
  transaction_count INT NOT NULL,
  created_at TIMESTAMPTZ DEFAULT now()
);

-- Indexes
CREATE INDEX idx_payment_invoices_order_id ON payment.invoices(order_id);
CREATE INDEX idx_payment_invoices_external_id ON payment.invoices(external_id);
CREATE INDEX idx_payment_invoices_status ON payment.invoices(status);
CREATE INDEX idx_payment_invoices_expires_at ON payment.invoices(expires_at);
CREATE INDEX idx_payment_transactions_invoice_id ON payment.transactions(invoice_id);
CREATE INDEX idx_payment_transactions_external_id ON payment.transactions(external_id);
CREATE INDEX idx_payment_settlements_settlement_date ON payment.settlements(settlement_date);
