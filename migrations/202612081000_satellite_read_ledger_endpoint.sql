-- CH38 / design D5（仮）: 衛星の読み出しの台帳に、エンドポイント・使った種類・記録の行の役割の列を足す。
-- 当て直せる形（`migrate()` は毎回全版を当てる。`ADD COLUMN IF NOT EXISTS`）。戻し手順は 202612081000_satellite_read_ledger_endpoint.down.sql。
-- 台帳は追記のみ（更新できない）ので、既存の行は列の既定値で埋まる分だけで済ませる:
--   endpoint = '/satellite/v1/records'、kinds = NULL（「kind_id と同じ」と読む）、role = 'returned'。

ALTER TABLE core.satellite_read_request
  ADD COLUMN IF NOT EXISTS endpoint text NOT NULL DEFAULT '/satellite/v1/records'
    CONSTRAINT satellite_read_request_endpoint_check
    CHECK (endpoint IN ('/satellite/v1/records', '/satellite/v1/stay-places', '/satellite/v1/place-periods'));

ALTER TABLE core.satellite_read_request
  ADD COLUMN IF NOT EXISTS kinds smallint[] NULL;

ALTER TABLE core.satellite_read_record
  ADD COLUMN IF NOT EXISTS role text NOT NULL DEFAULT 'returned'
    CONSTRAINT satellite_read_record_role_check
    CHECK (role IN ('returned', 'used'));
