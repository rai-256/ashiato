-- 本番の様子を見る集計の view（issue #620）。件数・日時・ソース名・種別・版だけを出す。
-- **記録の本文・位置・ファイル名・端末の番号の欄を足さない。** 出す物を増やすのは本人に聞く（docs/running.md「本番の様子を見る」）。
-- 権限は全員（PUBLIC）に渡す。読むだけの役割 ashiato_status はインストーラが移行の前にも後にも作るので、名指しで渡すと
-- 順によって付かない。ほかの役割は、管理者・表の所有者・サーバ（記録の表を読める）と、DB を丸ごと写す役割だけ。
-- view は表の所有者の権限で表を読む。全部の記録を読む重い集計は置かない（ソースと届いた時刻の索引だけで答える形にする）。
CREATE SCHEMA IF NOT EXISTS status;
GRANT USAGE ON SCHEMA status TO PUBLIC;

-- 利用者は本人 1 人（インストーラの既定の番号）
CREATE OR REPLACE VIEW status.source_arrival WITH (security_barrier = true) AS
SELECT s.logical_source AS source,
       to_char(l.last AT TIME ZONE 'Asia/Tokyo', 'YYYY-MM-DD HH24:MI') AS last_at,
       (SELECT count(*) FROM core.event e
         WHERE e.user_id = '00000000-0000-0000-0000-000000000000'
           AND e.logical_source = s.logical_source
           AND e.ingest_time > now() - interval '7 days') AS events_7d
  FROM core.source s,
       LATERAL (SELECT max(e.ingest_time) AS last FROM core.event e
                 WHERE e.user_id = '00000000-0000-0000-0000-000000000000'
                   AND e.logical_source = s.logical_source) l
 WHERE l.last IS NOT NULL;

CREATE OR REPLACE VIEW status.heartbeat WITH (security_barrier = true) AS
SELECT logical_source AS source,
       to_char(max(received_at) AT TIME ZONE 'Asia/Tokyo', 'YYYY-MM-DD HH24:MI') AS last_at,
       count(*) FILTER (WHERE NOT capturable) AS not_capturable
  FROM core.heartbeat
 WHERE received_at > now() - interval '30 days'
 GROUP BY logical_source;

CREATE OR REPLACE VIEW status.outage WITH (security_barrier = true) AS
SELECT logical_source AS source, kind, count(*) AS notices,
       to_char(max(judged_at) AT TIME ZONE 'Asia/Tokyo', 'YYYY-MM-DD HH24:MI') AS last_at
  FROM core.outage_ledger
 WHERE judged_at > now() - interval '30 days'
 GROUP BY logical_source, kind;

CREATE OR REPLACE VIEW status.archive WITH (security_barrier = true) AS
SELECT parser_version, outcome, count(*) AS archives,
       to_char(max(finished_at) AT TIME ZONE 'Asia/Tokyo', 'YYYY-MM-DD HH24:MI') AS last_at
  FROM core.archive_ledger
 GROUP BY parser_version, outcome;

CREATE OR REPLACE VIEW status.archive_pending WITH (security_barrier = true) AS
SELECT count(*) AS files, count(DISTINCT sha256) AS archives FROM core.archive_pending_shape;

CREATE OR REPLACE VIEW status.archive_scan WITH (security_barrier = true) AS
SELECT to_char(scanned_at AT TIME ZONE 'Asia/Tokyo', 'YYYY-MM-DD HH24:MI') AS last_at, attempts, successes
  FROM core.archive_scan_counter
 WHERE user_id = '00000000-0000-0000-0000-000000000000';

CREATE OR REPLACE VIEW status.version_history WITH (security_barrier = true) AS
SELECT seq, to_char(at AT TIME ZONE 'Asia/Tokyo', 'YYYY-MM-DD HH24:MI') AS at, to_version, outcome
  FROM core.update_history;

CREATE OR REPLACE VIEW status.db_size WITH (security_barrier = true) AS
SELECT pg_database_size(current_database()) / 1048576 AS mib;

GRANT SELECT ON ALL TABLES IN SCHEMA status TO PUBLIC;
