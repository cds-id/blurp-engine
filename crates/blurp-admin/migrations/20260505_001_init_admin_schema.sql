-- Create admin schema
CREATE SCHEMA IF NOT EXISTS admin;

-- Settings table
CREATE TABLE admin.settings (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  key VARCHAR(255) UNIQUE NOT NULL,
  value JSONB NOT NULL,
  updated_at TIMESTAMPTZ DEFAULT now()
);

-- Audit log table
CREATE TABLE admin.audit_log (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID,
  action VARCHAR(255) NOT NULL,
  resource_type VARCHAR(100),
  resource_id UUID,
  changes JSONB,
  created_at TIMESTAMPTZ DEFAULT now()
);

-- Indexes
CREATE INDEX idx_admin_settings_key ON admin.settings(key);
CREATE INDEX idx_admin_audit_log_user_id ON admin.audit_log(user_id);
CREATE INDEX idx_admin_audit_log_resource_type ON admin.audit_log(resource_type);
CREATE INDEX idx_admin_audit_log_created_at ON admin.audit_log(created_at);
