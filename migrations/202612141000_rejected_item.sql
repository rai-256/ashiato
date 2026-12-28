-- 拒否され、携帯側に残っている 1 件の一時的な控え（ST64 / D20）。
CREATE TABLE IF NOT EXISTS core.rejected_item (
  endpoint text NOT NULL,
  user_id uuid NOT NULL,
  device_id text NULL,
  logical_source text NULL,
  sent_id uuid NULL,
  content_hash text NOT NULL,
  device_created_at timestamptz NULL,
  reason text NOT NULL,
  first_rejected_at timestamptz NOT NULL DEFAULT now(),
  last_rejected_at timestamptz NOT NULL DEFAULT now(),
  rejection_count bigint NOT NULL DEFAULT 1 CHECK (rejection_count > 0),
  UNIQUE (endpoint, user_id, content_hash)
);

CREATE INDEX IF NOT EXISTS rejected_item_by_device
  ON core.rejected_item (user_id, device_id, logical_source);
