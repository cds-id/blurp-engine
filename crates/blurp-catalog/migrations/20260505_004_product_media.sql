-- Product media junction table
CREATE TABLE IF NOT EXISTS catalog.product_media (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id UUID NOT NULL REFERENCES catalog.products(id) ON DELETE CASCADE,
    media_id UUID NOT NULL REFERENCES media.media_assets(id) ON DELETE CASCADE,
    position INT NOT NULL DEFAULT 0,
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    alt_text TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(product_id, media_id)
);

CREATE INDEX idx_product_media_product ON catalog.product_media(product_id);
CREATE INDEX idx_product_media_position ON catalog.product_media(product_id, position);

-- Variant media junction table (for variant-specific images)
CREATE TABLE IF NOT EXISTS catalog.variant_media (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    variant_id UUID NOT NULL REFERENCES catalog.variants(id) ON DELETE CASCADE,
    media_id UUID NOT NULL REFERENCES media.media_assets(id) ON DELETE CASCADE,
    position INT NOT NULL DEFAULT 0,
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    alt_text TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(variant_id, media_id)
);

CREATE INDEX idx_variant_media_variant ON catalog.variant_media(variant_id);
CREATE INDEX idx_variant_media_position ON catalog.variant_media(variant_id, position);

-- Ensure only one primary per product/variant
CREATE UNIQUE INDEX idx_product_media_primary ON catalog.product_media(product_id) WHERE is_primary = TRUE;
CREATE UNIQUE INDEX idx_variant_media_primary ON catalog.variant_media(variant_id) WHERE is_primary = TRUE;
