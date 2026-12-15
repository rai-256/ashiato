-- ST45: 衛星が読んだ記録の台帳（design D18（仮））。追記のみ。
-- 当て直せる形（`migrate()` は毎回全版を当てる）。戻し手順は 202611201000_satellite_read_ledger.down.sql。
-- `event_id` に外部キーを張らない（記録の行は本文ごと消しても残る。台帳は記録の表の都合に縛られない）。

-- ------------------------------------------------------------------ 1. リクエストの行（1 リクエスト 1 行）
CREATE TABLE IF NOT EXISTS core.satellite_read_request (
  seq            bigserial   PRIMARY KEY,
  user_id        uuid        NOT NULL,
  at             timestamptz NOT NULL,
  satellite_id   uuid        NOT NULL,
  credential_id  uuid        NOT NULL,
  kind_id        smallint    NULL,   -- 種類の名前に当たったときだけ
  period_from    timestamptz NULL,
  period_to      timestamptz NULL,
  after_time     timestamptz NULL,   -- カーソルの位置。読めたときだけ
  after_id       uuid        NULL,
  result         text        NOT NULL
                   CONSTRAINT satellite_read_request_result_check
                   CHECK (result IN ('ok', 'invalid_query', 'unknown_kind', 'field_only_kind',
                                     'not_approved', 'invalid_cursor', 'internal')),
  returned       integer     NOT NULL,
  server_version text        NOT NULL
);

-- ------------------------------------------------------------------ 2. 記録の行（返した記録 1 件につき 1 行）
CREATE TABLE IF NOT EXISTS core.satellite_read_record (
  request_seq bigint  NOT NULL REFERENCES core.satellite_read_request(seq),
  user_id     uuid    NOT NULL,        -- FR-29。リクエストの行と同じ値
  ord         integer NOT NULL,        -- レスポンスの中の順
  event_id    uuid    NOT NULL,
  content_hash text   NOT NULL,
  repr_sha256 text    NOT NULL CONSTRAINT satellite_read_record_repr_check CHECK (repr_sha256 ~ '^[0-9a-f]{64}$'),
  removed     jsonb   NOT NULL DEFAULT '[]'::jsonb,
  PRIMARY KEY (request_seq, ord)
);

-- ------------------------------------------------------------------ 3. 追記のみの錠（core.access_log と同じ形。他の版の関数を使わない）
CREATE OR REPLACE FUNCTION core.reject_satellite_read_ledger_change() RETURNS trigger AS $fn$
BEGIN
  RAISE EXCEPTION '衛星の読み出しの台帳（%）は書き換えも削除もできない（ST45 / design D18）', TG_TABLE_NAME;
END;
$fn$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS satellite_read_request_immutable ON core.satellite_read_request;
CREATE TRIGGER satellite_read_request_immutable
  BEFORE UPDATE OR DELETE ON core.satellite_read_request
  FOR EACH ROW EXECUTE FUNCTION core.reject_satellite_read_ledger_change();
DROP TRIGGER IF EXISTS satellite_read_request_no_truncate ON core.satellite_read_request;
CREATE TRIGGER satellite_read_request_no_truncate
  BEFORE TRUNCATE ON core.satellite_read_request
  FOR EACH STATEMENT EXECUTE FUNCTION core.reject_satellite_read_ledger_change();

DROP TRIGGER IF EXISTS satellite_read_record_immutable ON core.satellite_read_record;
CREATE TRIGGER satellite_read_record_immutable
  BEFORE UPDATE OR DELETE ON core.satellite_read_record
  FOR EACH ROW EXECUTE FUNCTION core.reject_satellite_read_ledger_change();
DROP TRIGGER IF EXISTS satellite_read_record_no_truncate ON core.satellite_read_record;
CREATE TRIGGER satellite_read_record_no_truncate
  BEFORE TRUNCATE ON core.satellite_read_record
  FOR EACH STATEMENT EXECUTE FUNCTION core.reject_satellite_read_ledger_change();
