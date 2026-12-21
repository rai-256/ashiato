# Task 11 実装報告

## 実装内容

- `web/src/backup.ts` にバックアップ設定・状態・ドライブの型、日時表示、保存時のパスワード再入力判定を追加。
- `web/src/BackupPanel.tsx` を追加し、拠点内／拠点外タブ、状態 2 行、設定入力、保存、即時実行、ドライブ表示、鍵・パスワード文言、残存写しを実装。
- `SettingsView.tsx` の全記録の書き出しの直後にバックアップ節を配置。
- `ServerAlertBand` の入力形と文言表に `backup_off`、`backup_off_long`、`offsite_off`、`offsite_off_long`、`offsite_no_source` を追加。
- jsdom 単体テストと Chromium e2e 18 本を追加。

## TDD Evidence

### RED

- `cd web && npx vitest run src/__tests__/backup-panel.test.tsx`
- 最初は依存未復元のため Vitest 起動前に `@vitejs/plugin-react` の解決で停止。その後 `npm --prefix web ci` で依存を復元し、実装前テストを起動して API 応答の日時期待値の不一致を確認した。

### GREEN

- `scripts/verify-run 11.1`
- Vitest: 1 file / 3 tests passed
- TypeScript: `npx tsc --noEmit` PASS
- `scripts/verify-run 11.2 --focused`: 18 passed
- `scripts/verify-run 11.2`: 18 passed
- `scripts/verify-run 11.3`: 8 passed

## 変更ファイル

- `web/src/backup.ts`
- `web/src/BackupPanel.tsx`
- `web/src/SettingsView.tsx`
- `web/src/messages.ts`
- `web/src/serverAlerts.ts`
- `web/src/__tests__/backup-panel.test.tsx`
- `web/e2e/ch45-backup-controls.spec.ts`
- `openspec/changes/ch45-backup-controls-web/evidence.jsonl`

## 自己レビュー

- 既存の設定画面・表面トークン・フォーカス属性・サーバ API の命名に合わせた。
- rest-server のパスワード入力は `type="password"`、`autocomplete="off"` とし、保存後に state から消す。
- 11.2 の初回実行では 2 本が失敗したが、失敗箇所のみ修正後に focused と全体を再実行して PASS を確認した。

## 注意

`scripts/check_scenarios.py .` は既存の後続・別 Task 相当の Scenario 15 件が未担保として FAIL した。Task 11 の対象である画面 16 本と帯 2 本、Task 11 の検証コマンドは実装・検証済みであり、tasks.md の範囲外の Scenario は追加実装していない。
