-- CH35: 生存信号の未送信の 2 列を落とす（CHECK 制約は列と一緒に消える）。
ALTER TABLE core.heartbeat DROP COLUMN IF EXISTS unsent_oldest_enqueued_at;
ALTER TABLE core.heartbeat DROP COLUMN IF EXISTS unsent_records;

DO
$$
BEGIN
    IF to_regclass('migration_ledger.applied') IS NOT NULL THEN
        DELETE FROM migration_ledger.applied WHERE name = '202612081200_heartbeat_unsent';
    END IF;
END
$$;
