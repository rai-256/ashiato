-- 戻し手順（202611201000_satellite_read_ledger）。**不可逆** —— 衛星が何を読んだかの台帳が失われる。取り直す手段は無い。
-- 逆順: 錠 → 記録の行 → リクエストの行 → 関数 → 版の記録の自分の行。
DROP TRIGGER IF EXISTS satellite_read_record_no_truncate ON core.satellite_read_record;
DROP TRIGGER IF EXISTS satellite_read_record_immutable ON core.satellite_read_record;
DROP TRIGGER IF EXISTS satellite_read_request_no_truncate ON core.satellite_read_request;
DROP TRIGGER IF EXISTS satellite_read_request_immutable ON core.satellite_read_request;
DROP TABLE IF EXISTS core.satellite_read_record;
DROP TABLE IF EXISTS core.satellite_read_request;
DROP FUNCTION IF EXISTS core.reject_satellite_read_ledger_change();

DO $$
BEGIN
    IF to_regclass('migration_ledger.applied') IS NOT NULL THEN
        DELETE FROM migration_ledger.applied WHERE name = '202611201000_satellite_read_ledger';
    END IF;
END
$$;
