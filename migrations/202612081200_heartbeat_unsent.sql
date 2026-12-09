-- CH35 / design D2: 生存信号に未送信の記録の件数と最も古い未送信を積んだ時刻を残す。
-- 値は生存信号の原文の鍵 `unsent_records` / `unsent_oldest_enqueued_at`（D3（仮）。最上位の欄は足さない）から、
-- 受け取るときにサーバが読んで入れる。読めない値だけを NULL（分からない）にする。既にある行は NULL のまま。
-- 書き換えを拒むトリガ（heartbeat_immutable）は変えない。列は INSERT のときだけ入る。
ALTER TABLE core.heartbeat
  ADD COLUMN IF NOT EXISTS unsent_records integer NULL;
ALTER TABLE core.heartbeat
  ADD COLUMN IF NOT EXISTS unsent_oldest_enqueued_at timestamptz NULL;

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint
     WHERE conrelid = 'core.heartbeat'::regclass AND conname = 'heartbeat_unsent_records_nonneg'
  ) THEN
    ALTER TABLE core.heartbeat
      ADD CONSTRAINT heartbeat_unsent_records_nonneg CHECK (unsent_records >= 0);
  END IF;
END $$;
