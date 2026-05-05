-- Add deleted_at for soft-delete to products, variants, categories
-- is_active remains: published/unpublished (admin sees all, public only sees is_active=true AND deleted_at IS NULL)

ALTER TABLE catalog.products  ADD COLUMN deleted_at TIMESTAMPTZ DEFAULT NULL;
ALTER TABLE catalog.variants  ADD COLUMN deleted_at TIMESTAMPTZ DEFAULT NULL;
ALTER TABLE catalog.categories ADD COLUMN deleted_at TIMESTAMPTZ DEFAULT NULL;

-- Index for common filter
CREATE INDEX idx_catalog_products_deleted_at  ON catalog.products(deleted_at)  WHERE deleted_at IS NULL;
CREATE INDEX idx_catalog_variants_deleted_at  ON catalog.variants(deleted_at)  WHERE deleted_at IS NULL;
CREATE INDEX idx_catalog_categories_deleted_at ON catalog.categories(deleted_at) WHERE deleted_at IS NULL;

-- category_id nullable so deleting category doesn't cascade to products
ALTER TABLE catalog.products ALTER COLUMN category_id DROP NOT NULL;
-- Also allow SET NULL on FK for clean category deletes
ALTER TABLE catalog.products DROP CONSTRAINT products_category_id_fkey;
ALTER TABLE catalog.products ADD CONSTRAINT products_category_id_fkey
  FOREIGN KEY (category_id) REFERENCES catalog.categories(id) ON DELETE SET NULL;
