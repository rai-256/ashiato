-- 戻し手順（202612031300_source_export_view）。読み出しの定義だけで、データは失われない。
DROP VIEW IF EXISTS core.source_export;

-- 版の記録の表は適用する側（migrate）が作る。表が無い DB（試験の素の DB）では何もしない。
DO $$
BEGIN
    IF to_regclass('migration_ledger.applied') IS NOT NULL THEN
        DELETE FROM migration_ledger.applied WHERE name = '202612031300_source_export_view';
    END IF;
END
$$;
