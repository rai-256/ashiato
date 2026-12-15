-- 戻し手順（202612031200_satellite_kinds）。**不可逆** —— 種類の割当て・宣言・承認・最初の承認の印は失われる。
-- 逆順: 最初の承認の印 → 承認 → 宣言 → 欄の表 → 論理ソースの種類 → 種類の表 → 版の記録の自分の行。
DROP TABLE IF EXISTS core.initial_approval_applied;
DROP TRIGGER IF EXISTS satellite_approval_no_truncate ON core.satellite_approval;
DROP TRIGGER IF EXISTS satellite_approval_guard ON core.satellite_approval;
DROP TABLE IF EXISTS core.satellite_approval;
DROP FUNCTION IF EXISTS core.satellite_approval_guard();
DROP TRIGGER IF EXISTS satellite_declaration_no_truncate ON core.satellite_declaration;
DROP TRIGGER IF EXISTS satellite_declaration_guard ON core.satellite_declaration;
DROP TABLE IF EXISTS core.satellite_declaration;
DROP FUNCTION IF EXISTS core.satellite_declaration_guard();
DROP TABLE IF EXISTS core.kind_field;
DROP TRIGGER IF EXISTS source_kind_fill ON core.source;
DROP FUNCTION IF EXISTS core.source_kind_fill();
ALTER TABLE core.source DROP COLUMN IF EXISTS kind_id;
DROP TRIGGER IF EXISTS data_kind_no_truncate ON core.data_kind;
DROP TRIGGER IF EXISTS data_kind_guard ON core.data_kind;
DROP TABLE IF EXISTS core.data_kind;
DROP FUNCTION IF EXISTS core.data_kind_guard();

-- 版の記録の表は適用する側（migrate）が作る。表が無い DB（試験の素の DB）では何もしない。
DO $$
BEGIN
    IF to_regclass('migration_ledger.applied') IS NOT NULL THEN
        DELETE FROM migration_ledger.applied WHERE name = '202612031200_satellite_kinds';
    END IF;
END
$$;
