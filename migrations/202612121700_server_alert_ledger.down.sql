DROP TABLE IF EXISTS core.server_alert_ledger;
DROP FUNCTION IF EXISTS core.reject_server_alert_ledger_change();

DO $$
BEGIN
    IF to_regclass('migration_ledger.applied') IS NOT NULL THEN
        DELETE FROM migration_ledger.applied WHERE name = '202612121700_server_alert_ledger';
    END IF;
END
$$;
