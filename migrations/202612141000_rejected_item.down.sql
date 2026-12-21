DROP TABLE IF EXISTS core.rejected_item;
DELETE FROM migration_ledger.applied WHERE name = '202612141000_rejected_item';
