-- 戻し手順（202612030900_withhold_mark）。**不可逆** ——
-- 印の列と 2 つの表を落とすので、付けた印と台帳・時間帯は失われる。
-- 逆順: ビュー（印を読むもの → 前の形）→ 時間帯 → 台帳 → CHECK → 列。
DROP VIEW IF EXISTS core.media_original_withheld;
DROP VIEW IF EXISTS core.text_extraction_withheld;
DROP VIEW IF EXISTS core.event_folded;
DROP VIEW IF EXISTS core.event_version_live;
DROP VIEW IF EXISTS core.event_live;

DROP TRIGGER IF EXISTS withhold_span_no_truncate ON core.withhold_span;
DROP TRIGGER IF EXISTS withhold_span_guard ON core.withhold_span;
DROP TABLE IF EXISTS core.withhold_span;
DROP FUNCTION IF EXISTS core.reject_withhold_span_change();

DROP TRIGGER IF EXISTS withhold_ledger_no_truncate ON core.withhold_ledger;
DROP TRIGGER IF EXISTS withhold_ledger_append_only ON core.withhold_ledger;
DROP TABLE IF EXISTS core.withhold_ledger;
DROP FUNCTION IF EXISTS core.reject_withhold_ledger_change();

ALTER TABLE core.event DROP CONSTRAINT IF EXISTS event_withheld_pair;
ALTER TABLE core.event DROP COLUMN IF EXISTS withheld_by;
ALTER TABLE core.event DROP COLUMN IF EXISTS withheld_at;

CREATE VIEW core.event_live AS SELECT * FROM core.event WHERE deleted_at IS NULL;

CREATE VIEW core.event_version_live AS
  SELECT v.id, v.event_id, v.user_id, v.logical_source, v.version_no,
         v.event_time, v.content_hash, v.raw, v.payload,
         v.source_updated_at, v.external_ref, v.superseded_at,
         v.tz_offset_min, v.tz_id, v.schema_version, v.unit_system, v.crs,
         e.sensitivity,          -- **親の値**（Q21。履歴は自分の感度を持たない）
         e.origin,
         e.external_id,
         v.end_time, v.end_tz_offset_min, v.end_tz_id,
         v.collector_version, v.web_version, v.server_version,
         v.contract_version
    FROM core.event_version v
    JOIN core.event e ON e.id = v.event_id
   WHERE e.deleted_at IS NULL;

CREATE VIEW core.event_folded AS
  SELECT user_id,
         logical_source,
         content_hash,
         count(*)                                            AS folded_rows,
         min(event_time)                                     AS event_time,
         (array_agg(id           ORDER BY ingest_time, id))[1] AS id,
         (array_agg(raw          ORDER BY ingest_time, id))[1] AS raw,
         (array_agg(payload      ORDER BY ingest_time, id))[1] AS payload,
         (array_agg(origin       ORDER BY ingest_time, id))[1] AS origin,
         max(sensitivity)                                    AS sensitivity,
         array_agg(external_id ORDER BY ingest_time, id)
           FILTER (WHERE external_id IS NOT NULL)            AS external_ids
    FROM core.event_live
   GROUP BY user_id, logical_source, content_hash;

DO $$
BEGIN
    IF to_regclass('migration_ledger.applied') IS NOT NULL THEN
        DELETE FROM migration_ledger.applied WHERE name = '202612030900_withhold_mark';
    END IF;
END
$$;
