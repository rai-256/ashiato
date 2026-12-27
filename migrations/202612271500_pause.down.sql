-- 戻すと、止めた時間の指定と操作の経緯が消える（以後に届く記録は入る）。止めた時間に入れなかった記録は戻らない。
DELETE FROM core.coverage_span WHERE kind = 'stopped' AND note = 'pause';
DROP TABLE IF EXISTS core.pause_op;
DROP FUNCTION IF EXISTS core.reject_pause_op_change();
DROP TABLE IF EXISTS core.pause_skipped_original;
DROP INDEX IF EXISTS core.event_hidden_by_pause;
ALTER TABLE core.archive_ledger_source DROP COLUMN IF EXISTS paused_count;

DO $$
BEGIN
    IF to_regclass('migration_ledger.applied') IS NOT NULL THEN
        DELETE FROM migration_ledger.applied WHERE name = '202612271500_pause';
    END IF;
END
$$;
