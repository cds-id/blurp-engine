-- Catalog schema enhancements: dimensions, category tree, variant attributes

-- Add dimensions to products (optional, product-level defaults)
ALTER TABLE catalog.products ADD COLUMN IF NOT EXISTS length_mm INT;
ALTER TABLE catalog.products ADD COLUMN IF NOT EXISTS width_mm INT;
ALTER TABLE catalog.products ADD COLUMN IF NOT EXISTS height_mm INT;

-- Add weight/dimension overrides to variants (optional, override product defaults)
ALTER TABLE catalog.variants ADD COLUMN IF NOT EXISTS weight_grams INT;
ALTER TABLE catalog.variants ADD COLUMN IF NOT EXISTS length_mm INT;
ALTER TABLE catalog.variants ADD COLUMN IF NOT EXISTS width_mm INT;
ALTER TABLE catalog.variants ADD COLUMN IF NOT EXISTS height_mm INT;

-- Add parent_id for category tree hierarchy
ALTER TABLE catalog.categories ADD COLUMN IF NOT EXISTS parent_id UUID REFERENCES catalog.categories(id);

-- Variant attributes (key-value pairs for size, color, etc.)
CREATE TABLE IF NOT EXISTS catalog.variant_attributes (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  variant_id UUID NOT NULL REFERENCES catalog.variants(id) ON DELETE CASCADE,
  key VARCHAR(100) NOT NULL,
  value VARCHAR(255) NOT NULL,
  UNIQUE(variant_id, key)
);

CREATE INDEX IF NOT EXISTS idx_variant_attributes_variant_id ON catalog.variant_attributes(variant_id);
CREATE INDEX IF NOT EXISTS idx_variant_attributes_key_value ON catalog.variant_attributes(key, value);
CREATE INDEX IF NOT EXISTS idx_categories_parent_id ON catalog.categories(parent_id);
