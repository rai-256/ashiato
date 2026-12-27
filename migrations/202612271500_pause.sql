-- 収集を種類と時刻を選んで止める（issue #612）。
-- 何度当てても同じ結果になる（起動のたびに全版を当てる）。

-- 止める・延ばす・再開する操作の台帳（追記のみ）。止めている時間は、この並びから計算する。
-- 計算した結果は core.coverage_span（kind = 'stopped'・note = 'pause'）に写し、稼働状況・途切れの判定・書き出しはそこを読む。
CREATE TABLE IF NOT EXISTS core.pause_op (
  seq         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  id          uuid NOT NULL UNIQUE,          -- 操作 1 回の識別子（送り直しの判定）
  user_id     uuid NOT NULL,
  pause_id    uuid NOT NULL,                 -- どの停止への操作か
  action      text NOT NULL CHECK (action IN ('start', 'extend', 'resume')),
  kinds       text[] NOT NULL DEFAULT '{}',  -- start だけが持つ
  start_at    timestamptz NULL,              -- start だけが持つ
  end_at      timestamptz NULL,              -- start と extend が持つ
  acted_at    timestamptz NOT NULL,          -- 操作した時刻（並べる順。未来の値は受けた時刻に切る）
  device_at   timestamptz NULL,              -- 端末が名乗った操作の時刻（切る前の値）
  via         text NOT NULL CHECK (via IN ('web', 'collector')),
  device_id   text NULL,
  received_at timestamptz NOT NULL DEFAULT now(),
  CONSTRAINT pause_op_shape CHECK (
    (action = 'start' AND cardinality(kinds) > 0 AND start_at IS NOT NULL AND end_at IS NOT NULL AND start_at < end_at)
    OR (action = 'extend' AND cardinality(kinds) = 0 AND start_at IS NULL AND end_at IS NOT NULL)
    OR (action = 'resume' AND cardinality(kinds) = 0 AND start_at IS NULL AND end_at IS NULL)
  )
);
CREATE UNIQUE INDEX IF NOT EXISTS pause_op_one_start ON core.pause_op (pause_id) WHERE action = 'start';
CREATE INDEX IF NOT EXISTS pause_op_by_user ON core.pause_op (user_id, seq);

CREATE OR REPLACE FUNCTION core.reject_pause_op_change() RETURNS trigger AS $fn$
BEGIN
  RAISE EXCEPTION '停止の操作の台帳は追記のみ';
END;
$fn$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS pause_op_append_only ON core.pause_op;
CREATE TRIGGER pause_op_append_only
  BEFORE UPDATE OR DELETE ON core.pause_op
  FOR EACH ROW EXECUTE FUNCTION core.reject_pause_op_change();
DROP TRIGGER IF EXISTS pause_op_no_truncate ON core.pause_op;
CREATE TRIGGER pause_op_no_truncate
  BEFORE TRUNCATE ON core.pause_op
  FOR EACH STATEMENT EXECUTE FUNCTION core.reject_pause_op_change();

-- 止めた時間の写真・動画の原本を、携帯が送り続けないための控え。内容ハッシュだけで、時刻も名前も持たない。
CREATE TABLE IF NOT EXISTS core.pause_skipped_original (
  user_id uuid NOT NULL,
  sha256  text NOT NULL,
  PRIMARY KEY (user_id, sha256)
);

-- 停止の指定が後から届いて隠した記録を引く（戻す時に、全部の記録を読まない）。
CREATE INDEX IF NOT EXISTS event_hidden_by_pause ON core.event (user_id) WHERE deleted_by = 'user:pause';

-- 書庫の 1 冊から、止めた時間だったので入れなかった件数（論理ソースごと）。
ALTER TABLE core.archive_ledger_source
  ADD COLUMN IF NOT EXISTS paused_count integer NOT NULL DEFAULT 0 CHECK (paused_count >= 0);
