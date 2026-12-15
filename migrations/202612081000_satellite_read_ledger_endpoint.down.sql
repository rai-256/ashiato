-- 戻し手順（202612081000_satellite_read_ledger_endpoint）。**不可逆** —— 列に入っていた、どのエンドポイントを読んだか・何を使ったかが失われる。
ALTER TABLE core.satellite_read_record DROP COLUMN IF EXISTS role;
ALTER TABLE core.satellite_read_request DROP COLUMN IF EXISTS kinds;
ALTER TABLE core.satellite_read_request DROP COLUMN IF EXISTS endpoint;

DO $$
BEGIN
    IF to_regclass('migration_ledger.applied') IS NOT NULL THEN
        DELETE FROM migration_ledger.applied WHERE name = '202612081000_satellite_read_ledger_endpoint';
    END IF;
END
$$;
