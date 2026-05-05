-- Create media schema
CREATE SCHEMA IF NOT EXISTS media;

-- Media assets table
CREATE TABLE media.media_assets (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  key VARCHAR(500) UNIQUE NOT NULL,
  bucket VARCHAR(100) NOT NULL,
  content_type VARCHAR(100) NOT NULL,
  size_bytes INT NOT NULL,
  cdn_url TEXT,
  uploaded_by UUID,
  created_at TIMESTAMPTZ DEFAULT now()
);

-- Indexes
CREATE INDEX idx_media_assets_key ON media.media_assets(key);
CREATE INDEX idx_media_assets_uploaded_by ON media.media_assets(uploaded_by);
CREATE INDEX idx_media_assets_created_at ON media.media_assets(created_at);
