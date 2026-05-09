-- Add popularity score column to products for sort=popular
-- Score is computed by cron job based on order history with recency weighting

ALTER TABLE catalog.products 
ADD COLUMN IF NOT EXISTS popularity_score INT NOT NULL DEFAULT 0;

-- Index for sort performance
CREATE INDEX IF NOT EXISTS idx_products_popularity ON catalog.products(popularity_score DESC);

-- Additional index for price sorting
CREATE INDEX IF NOT EXISTS idx_products_price ON catalog.products(base_price_idr);

-- Composite index for common filter+sort combinations
CREATE INDEX IF NOT EXISTS idx_products_category_popularity 
ON catalog.products(category_id, popularity_score DESC);

COMMENT ON COLUMN catalog.products.popularity_score IS 
'Weighted popularity score based on order history. Refreshed daily by cron. Higher = more popular.';
