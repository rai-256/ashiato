-- ST24: 記録ごとに「どの衛星にも出さない」の印（design D1・D2・D11・D16（仮）・D24（仮）・D26（仮））。
-- 2 回当てても落ちない形（`migrate()` は版の記録に無い版だけを当てるが、記録の無い古い DB には全版を当て、
-- `tools/check-immutable.sh` も全版を 2 回当てる）。取引は適用する側が持つ。
-- ビューは後ろの版が列を足すので、前の版（`202609120943_version_and_ledger` の `event_folded`・
-- `202610300030_contract_version` の `event_version_live`）に「印の列をもう持っているビューを作り直さない」守りを足した
-- （2 回目の当てでそれらがこの版の上に当たるため。配った印より前の版なので直してよい。ST48 Q1）。
-- 4 段階の感度の列・`default_sensitivity()`・錠の関数は変えない（D1・D5）。既存の行の印は空で始める（値を埋めない）。

-- ------------------------------------------------------------------ 1. 印の 2 列と CHECK（D16（仮））
ALTER TABLE core.event ADD COLUMN IF NOT EXISTS withheld_at timestamptz;
ALTER TABLE core.event ADD COLUMN IF NOT EXISTS withheld_by text;

-- NOT VALID で足す。足したばかりの列は全行が空で条件を満たすので全行を読む検査は要らない（以後の書き込みには効く）。
DO $mig$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_constraint
                  WHERE conrelid = 'core.event'::regclass AND conname = 'event_withheld_pair') THEN
    ALTER TABLE core.event ADD CONSTRAINT event_withheld_pair CHECK (
      (withheld_at IS NULL AND withheld_by IS NULL)
      OR (withheld_at IS NOT NULL AND withheld_by IS NOT NULL AND withheld_by IN ('user', 'user:span'))
    ) NOT VALID;
  END IF;
END
$mig$;

-- ------------------------------------------------------------------ 2. 台帳（追記のみ。D2）
CREATE TABLE IF NOT EXISTS core.withhold_ledger (
  seq            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  event_id       uuid NOT NULL,
  user_id        uuid NOT NULL,
  logical_source text NOT NULL,
  action         text NOT NULL CHECK (action IN ('withhold', 'release')),
  mark           text NOT NULL CHECK (mark IN ('user', 'user:span')),
  span_id        uuid,
  at             timestamptz NOT NULL DEFAULT now(),
  server_version text
);

CREATE INDEX IF NOT EXISTS withhold_ledger_by_event ON core.withhold_ledger (event_id, seq);

-- この台帳を開ける操作は無い。TRUNCATE は行トリガでは拒めないため、文トリガも置く。
-- 他の台帳の関数を共用すると、その関数を落とす古い down 移行が依存で当たらなくなるので、この版の専用にする。
CREATE OR REPLACE FUNCTION core.reject_withhold_ledger_change() RETURNS trigger AS $fn$
BEGIN
  RAISE EXCEPTION '出さない印の台帳は追記のみ。書き換えも削除も切り詰めもできない（ST24 / design D2）';
END;
$fn$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS withhold_ledger_append_only ON core.withhold_ledger;
CREATE TRIGGER withhold_ledger_append_only
  BEFORE UPDATE OR DELETE ON core.withhold_ledger
  FOR EACH ROW EXECUTE FUNCTION core.reject_withhold_ledger_change();

DROP TRIGGER IF EXISTS withhold_ledger_no_truncate ON core.withhold_ledger;
CREATE TRIGGER withhold_ledger_no_truncate
  BEFORE TRUNCATE ON core.withhold_ledger
  FOR EACH STATEMENT EXECUTE FUNCTION core.reject_withhold_ledger_change();

-- ------------------------------------------------------------------ 3. 印の時間帯（D11）
-- 行の削除・切り詰めと、`released_at` 以外の書き換え・`released_at` の書き直し（外した後の変更）を拒む。
CREATE TABLE IF NOT EXISTS core.withhold_span (
  id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id     uuid NOT NULL,
  stay_id     uuid NOT NULL,
  start_at    timestamptz NOT NULL,
  end_at      timestamptz NOT NULL,
  created_at  timestamptz NOT NULL DEFAULT now(),
  released_at timestamptz,
  CHECK (end_at >= start_at)
);

CREATE INDEX IF NOT EXISTS withhold_span_active
  ON core.withhold_span (user_id, start_at, end_at) WHERE released_at IS NULL;

CREATE OR REPLACE FUNCTION core.reject_withhold_span_change() RETURNS trigger AS $fn$
BEGIN
  IF TG_OP = 'UPDATE' THEN
    IF  NEW.id         IS NOT DISTINCT FROM OLD.id
    AND NEW.user_id    IS NOT DISTINCT FROM OLD.user_id
    AND NEW.stay_id    IS NOT DISTINCT FROM OLD.stay_id
    AND NEW.start_at   IS NOT DISTINCT FROM OLD.start_at
    AND NEW.end_at     IS NOT DISTINCT FROM OLD.end_at
    AND NEW.created_at IS NOT DISTINCT FROM OLD.created_at
    AND OLD.released_at IS NULL
    AND NEW.released_at IS NOT NULL THEN
      RETURN NEW;   -- 外す操作（空 → 値）だけが通る
    END IF;
  END IF;
  RAISE EXCEPTION '印の時間帯は外す（released_at を空から値にする）以外の書き換えも、削除も切り詰めもできない（ST24 / design D11）';
END;
$fn$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS withhold_span_guard ON core.withhold_span;
CREATE TRIGGER withhold_span_guard
  BEFORE UPDATE OR DELETE ON core.withhold_span
  FOR EACH ROW EXECUTE FUNCTION core.reject_withhold_span_change();

DROP TRIGGER IF EXISTS withhold_span_no_truncate ON core.withhold_span;
CREATE TRIGGER withhold_span_no_truncate
  BEFORE TRUNCATE ON core.withhold_span
  FOR EACH STATEMENT EXECUTE FUNCTION core.reject_withhold_span_change();

-- ------------------------------------------------------------------ 4. 読み出しの形（D26（仮））
-- `SELECT *` の展開を作り直す（末尾に列が増えるだけなので置き換えられる）。
CREATE OR REPLACE VIEW core.event_live AS
  SELECT * FROM core.event WHERE deleted_at IS NULL;

-- 履歴は自分の印を持たず、**親の値**を読む（感度と同じ。履歴は親に従う）。
CREATE OR REPLACE VIEW core.event_version_live AS
  SELECT v.id, v.event_id, v.user_id, v.logical_source, v.version_no,
         v.event_time, v.content_hash, v.raw, v.payload,
         v.source_updated_at, v.external_ref, v.superseded_at,
         v.tz_offset_min, v.tz_id, v.schema_version, v.unit_system, v.crs,
         e.sensitivity,          -- **親の値**（Q21。履歴は自分の感度を持たない）
         e.origin,
         e.external_id,
         v.end_time, v.end_tz_offset_min, v.end_tz_id,
         v.collector_version, v.web_version, v.server_version,
         v.contract_version,
         e.withheld_at, e.withheld_by   -- **親の値**
    FROM core.event_version v
    JOIN core.event e ON e.id = v.event_id
   WHERE e.deleted_at IS NULL;

-- 畳んだ形は、畳んだ行のどれかに印があれば印あり（厳しい側。`min` は空でない最小の時刻）。
-- 印の付き方も持つ（`min` は空を飛ばし、1 件の印 `user` を滞在の印 `user:span` より先に取る。`day_records` の読み出しと同じ）。
CREATE OR REPLACE VIEW core.event_folded AS
  SELECT user_id,
         logical_source,
         content_hash,
         count(*)                                            AS folded_rows,
         min(event_time)                                     AS event_time,
         (array_agg(id           ORDER BY ingest_time, id))[1] AS id,
         (array_agg(raw          ORDER BY ingest_time, id))[1] AS raw,
         (array_agg(payload      ORDER BY ingest_time, id))[1] AS payload,
         (array_agg(origin       ORDER BY ingest_time, id))[1] AS origin,
         max(sensitivity)                                    AS sensitivity,  -- **厳しい側に倒す**（扉 #15）
         array_agg(external_id ORDER BY ingest_time, id)
           FILTER (WHERE external_id IS NOT NULL)            AS external_ids,
         min(withheld_at)                                    AS withheld_at,
         min(withheld_by)                                    AS withheld_by
    FROM core.event_live
   GROUP BY user_id, logical_source, content_hash;

-- ------------------------------------------------------------------ 5. 文字起こしと写真の原本の印を読むビュー（D24（仮））
-- 削除済みの親も数える（厳しい側。戻したときに印が残る）。
CREATE OR REPLACE VIEW core.text_extraction_withheld AS
  SELECT t.id, t.user_id, t.event_id, e.withheld_at, e.withheld_by
    FROM core.text_extraction t
    JOIN core.event e ON e.id = t.event_id;

CREATE OR REPLACE VIEW core.media_original_withheld AS
  SELECT m.user_id, m.sha256, min(e.withheld_at) AS withheld_at
    FROM core.media_original m
    LEFT JOIN core.event e
           ON e.user_id = m.user_id AND e.payload->>'sha256' = m.sha256
   GROUP BY m.user_id, m.sha256;
