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
  acted_at    timestamptz NOT NULL,          -- 操作した時刻（止める時間の端になる。端末の操作は端末の値のまま）
  order_at    timestamptz NOT NULL,          -- 操作した時刻をサーバの時計に直した値（並べる順だけに使う）
  device_at   timestamptz NULL,              -- 端末が名乗った操作の時刻（送り直しの照合に使う）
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

-- 記録 1 件が、止めた時間 [s, e) に当たるか。**取り込みの守りと、後から届いた停止で隠す・戻す処理が、同じこの判定を使う。**
-- 始まり（event_time）の時刻で見る。例外は次の 4 つ:
--   収集の具合の記録（取りこぼしの主張・時計の測定）: 当たらない
--   書庫の訪問・移動: 一部でもかかれば当たる（止めた時間に居た場所を言う記録なので）
--   アプリ利用の集計: event_time は箱の終わり。日ごとの箱は一部でもかかれば当たる。週・月・年の箱は、最後に使った時刻などが
--     止めた時間の中のときだけ当たる（かかるだけで捨てると、数時間の停止で 1 年ぶんの集計が消える）
--   PC のウィンドウの、中身の無い幅（離席・停止・除外）: 止めた時間の後まで続くものは当たらない（後ろの時間の事情が消えるので）
-- 記録が占める時間の外枠 [lo, hi)。当たる停止は必ずこれに重なる（取り込みは、これで停止を索引で絞ってから当たりを見る）。
CREATE OR REPLACE FUNCTION core.pause_box(
  src text, at timestamptz, until timestamptz, body jsonb, OUT lo timestamptz, OUT hi timestamptz
) AS $fn$
  SELECT
    CASE WHEN src = 'c01-app-usage-rollup' THEN least(at, core.try_timestamptz(body->>'begin')) ELSE at END,
    CASE WHEN src IN ('c03-timeline-visit', 'c03-timeline-move', 'c03-legacy-visit', 'c03-legacy-activity') THEN greatest(
           at + interval '1 microsecond', until,
           CASE WHEN body->>'end_time' ~ '^[0-9]{1,15}$' THEN to_timestamp((body->>'end_time')::bigint / 1000.0)
                ELSE core.try_timestamptz(body->>'end_time') END)
         ELSE at + interval '1 microsecond' END
$fn$ LANGUAGE sql STABLE;

CREATE OR REPLACE FUNCTION core.pause_hits(
  src text, at timestamptz, until timestamptz, body jsonb, s timestamptz, e timestamptz
) RETURNS boolean AS $fn$
  SELECT CASE
    WHEN (src = 'c01-app-usage' AND body->>'kind' = 'gap')
      OR (src = 'c02-window' AND body->>'kind' = 'clock-skew') THEN false
    WHEN src IN ('c03-timeline-visit', 'c03-timeline-move', 'c03-legacy-visit', 'c03-legacy-activity') THEN
      at < e AND (core.pause_box(src, at, until, body)).hi > s
    WHEN src = 'c01-app-usage-rollup' AND core.try_timestamptz(body->>'begin') IS NOT NULL THEN
      core.try_timestamptz(body->>'begin') < e AND at > s
      AND (coalesce(body->>'granularity', '') NOT IN ('weekly', 'monthly', 'yearly') OR EXISTS (
             SELECT 1 FROM unnest(ARRAY['last_used', 'last_visible', 'last_foreground_service_used']) AS k(name)
              WHERE core.try_timestamptz(body->>k.name) >= s AND core.try_timestamptz(body->>k.name) < e))
    WHEN src = 'c02-window' AND core.try_timestamptz(body->>'range_end') > e THEN false
    ELSE at >= s AND at < e
  END
$fn$ LANGUAGE sql STABLE;

-- 書庫の 1 冊から、止めた時間だったので入れなかった件数（論理ソースごと）。
ALTER TABLE core.archive_ledger_source
  ADD COLUMN IF NOT EXISTS paused_count integer NOT NULL DEFAULT 0 CHECK (paused_count >= 0);
