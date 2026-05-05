-- Add courier selection fields to orders
ALTER TABLE orders.orders 
ADD COLUMN courier_code TEXT,
ADD COLUMN service_code TEXT,
ADD COLUMN service_name TEXT;
