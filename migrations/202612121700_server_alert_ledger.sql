-- CH39: サーバの異常の始まり・変化・復旧・届けたことを追記する台帳（design D8）。
CREATE TABLE IF NOT EXISTS core.server_alert_ledger (
  id           bigserial PRIMARY KEY,
  user_id      uuid NOT NULL,
  alert_id     bigint NULL,
  event        text NOT NULL CHECK (event IN ('opened', 'changed', 'closed', 'delivered')),
  domain       text NOT NULL,
  kind         text NULL,
  counted_from timestamptz NULL,
  judged_at    timestamptz NOT NULL DEFAULT now(),
  device_id    text NULL,
  CONSTRAINT server_alert_ledger_shape CHECK (
    (event = 'opened' AND alert_id IS NULL AND kind IS NOT NULL AND counted_from IS NOT NULL AND device_id IS NULL)
    OR (event = 'changed' AND alert_id IS NOT NULL AND kind IS NOT NULL AND counted_from IS NOT NULL AND device_id IS NULL)
    OR (event = 'closed' AND alert_id IS NOT NULL AND kind IS NULL AND counted_from IS NULL AND device_id IS NULL)
    OR (event = 'delivered' AND alert_id IS NOT NULL AND kind IS NULL AND counted_from IS NULL AND device_id IS NOT NULL)
  )
);

CREATE UNIQUE INDEX IF NOT EXISTS server_alert_ledger_delivered_once
  ON core.server_alert_ledger (alert_id, device_id) WHERE event = 'delivered';

CREATE OR REPLACE FUNCTION core.reject_server_alert_ledger_change() RETURNS trigger AS $fn$
BEGIN
  RAISE EXCEPTION 'サーバの異常の台帳（%）は追記のみ', TG_TABLE_NAME;
END;
$fn$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS server_alert_ledger_append_only ON core.server_alert_ledger;
CREATE TRIGGER server_alert_ledger_append_only
  BEFORE UPDATE OR DELETE ON core.server_alert_ledger
  FOR EACH ROW EXECUTE FUNCTION core.reject_server_alert_ledger_change();

DROP TRIGGER IF EXISTS server_alert_ledger_no_truncate ON core.server_alert_ledger;
CREATE TRIGGER server_alert_ledger_no_truncate
  BEFORE TRUNCATE ON core.server_alert_ledger
  FOR EACH STATEMENT EXECUTE FUNCTION core.reject_server_alert_ledger_change();
