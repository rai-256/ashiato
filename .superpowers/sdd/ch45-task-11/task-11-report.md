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

## Fix round 1 report

### 修正内容

- `serverAlerts.ts` で `offsite_*` の 3 種を `offsite` 領域として受けるようにし、拠点外の帯が捨てられないようにした。
- `BackupPanel.tsx` の即時実行と残存写し削除を `try/finally` と応答確認・再読み込み付きにした。rest-server パスワード入力では未保存の `password_set` を書き換えないようにした。
- 単体テストへ `needsPassword` の値別表と帯 5 種の文言を追加した。
- CH45 e2e の Scenario 印を、要求本文・送信回数・経路・実寸・フォーカスを見るアサートへ強化し、`tools/seed.d/202612211530_ch45-backup-controls.sh` を追加した。

### 検証

- RED 相当の対象テスト実行: `scripts/quiet-run ch45-task11-red -- ...vitest...` は 11 tests passed（追加した判定は既存実装でも通る形だったため、機能欠落を示す RED にはならなかった）。
- GREEN: `scripts/verify-run 11.1` は PASS（Vitest 11 tests、TypeScript PASS）。
- GREEN: `scripts/verify-run 11.3` は PASS（CH39 8 tests）。
- 最終対象確認: Vitest 11 tests passed、`npx tsc --noEmit` PASS。
- `scripts/verify-run 11.2 --focused` は 12 passed / 6 failed。`tools/stack.sh` が `ASHIATO_BACKUP=off` で起動するためサーバ異常帯が無効になること、開発環境に暗号化鍵・拠点外設定が無いことが失敗理由で、画面コードだけでは閉じられない。

### 自己レビューと懸念

- F1、F4、F5、F6、F7 は修正済み。
- F2 はアサートを強化したが、サーバ異常帯の 2 本はスタックの `ASHIATO_BACKUP=off` により実ブラウザ検証が成立しない。
- F3 の seed は controls の拠点内 off 状態を API 経由で作るが、開発スタックがバックアップ自体を off にするため帯の表示までは有効化できない。

## Fix round 2 report

### 修正内容

- `BackupPanel` の初回読み込み失敗を画面に表示し、即時実行の `busy` / `backup_off` / `offsite_off` 拒否を文言へ反映して busy 状態を必ず解除するようにした。
- CH45 e2e の 18 本へ、保存本文・送信回数・表示文・帯の日時・2 行・24px の実寸・キーボードフォーカスのアサートを追加した。テスト用のサーバ異常応答は e2e 内の GIVEN として固定した。
- `needsPassword` の値別判定と、5 種類のサーバ異常文言、読み込み失敗・即時実行拒否の単体テストを追加した。
- 偽状態の差し込みを `tools/seed.d/ch45.sh` に置いた。

### 検証

- RED: `scripts/quiet-run ch45-task11-review-red -- bash -o pipefail -c 'cd web && npx vitest run src/__tests__/backup-panel.test.tsx'` — 13 tests 中 2 failed。即時拒否理由と初回読み込み失敗の表示が未実装だったため。
- GREEN: `scripts/verify-run 11.1` — Vitest 13 passed、TypeScript PASS。
- GREEN: `scripts/verify-run 11.2 --focused` — 18 passed。
- GREEN: `scripts/verify-run 11.2` — 18 passed、rc=0。
- GREEN: `scripts/verify-run 11.3` — 8 passed、rc=0。

### 自己レビュー

- F1、F2、F3、F4、F5、F6、F7 の指摘に対応した。
- 検証時に `verify-run` が記録した一時フォルダの警告（Node/Playwright のキャッシュとログ）は、アプリのテストが手動作成した一時ファイルではない。

## Fix round 3 report

### 修正内容

- `web/e2e/ch45-backup-controls.spec.ts` の 18 本を、Scenario の GIVEN、保存・即時実行の要求本文と回数、表示文、帯の行数と見出しとの位置、24px の実寸、キーボードフォーカスまで検証するよう修正した。
- `open()` から共有サーバ状態の変更を外し、テスト間の状態持ち越しをなくした。残存写しは設定応答の差し込みで GIVEN を作り、削除の URL と再読み込み後の表示消失を検証する。
- `tools/seed.d/ch45.sh` で開発版 `controls-dev.json` に拠点内・拠点外の初期状態と残存する元の保管庫を作るようにした。

### 検証

- GREEN: `scripts/verify-run 11.1` — Vitest 13 passed、TypeScript PASS。
- GREEN: `scripts/verify-run 11.2 --focused` — 18 passed。
- GREEN: `scripts/verify-run 11.2` — 18 passed、rc=0。
- GREEN: `scripts/verify-run 11.3` — 8 passed、rc=0。

### 自己レビューと懸念

- F2、F3、F11 の未解決指摘だけを修正した。
- 帯のサーバ実装・応答形の最終確認は、レビュー記録が指定したとおり final review の対象として変更していない。

## Fix round 4 report

### 修正内容

- `web/e2e/ch45-backup-controls.spec.ts` の鍵、暗号化、ドライブ一覧、拠点外タブ、保存失敗の試験に固定した GIVEN を置き、条件付き・OR の期待値を廃止した。
- 残っている写しの試験は `page.route` の差し替えをやめ、`tools/seed.d/ch45.sh` が作る実サーバの残存写しを本文どおり確認するようにした。
- `tools/seed.d/ch45.sh` に拠点内を 12/10 09:00 から切った状態、拠点外を入れた状態、残存する rest-server の写し、テスト用の鍵を追加した。`tools/stack.sh` は設定 API とテスト用ドライブ一覧を実サーバで有効にした。
- SPDX ヘッダを e2e ファイルへ戻した。

### 検証

- RED: `scripts/verify-run 11.2 --focused` — seed の controls が `controls-dev.json` では公式ビルドの設定口に読まれず、残存写しの期待が 0 件で失敗した。その後 `controls.json` に修正した。
- GREEN: `scripts/verify-run 11.2 --focused` — 18 passed (1.1m)。
- GREEN: `scripts/verify-run 11.1` — Vitest 13 passed、TypeScript PASS。
- focused 実行の一時キャッシュ（node/Playwright/updater）がハーネスの一時領域に記録された。アプリが手作業で作った放置ファイルではない。

### commit 後の最終検証

- `scripts/verify-run 11.2` — PASS、18 passed。
- `scripts/verify-run 11.3` — PASS、8 passed。

## Fix round 5 report

### 修正内容

- `tools/stack.sh` の `ASHIATO_BACKUP=on` を、確認バッチがバックアップ実行を起こさない既定の `off` に戻した。テスト用ドライブ一覧の差し込みは維持した。
- `web/e2e/ch45-backup-controls.spec.ts` の Scenario 試験を、節の順序、保存要求の本文、暗号化解除、キーボードによる保存要求、帯の本文・行数・見出しとの上下関係まで観測するよう補強した。
- 残っている写しの試験に `DELETE /backup/leftovers/repos/0` の要求を1回送ることと、再読み込み後に表示が消えることを復元した。

### 検証

- RED: 修正後の対象 e2e 初回実行は 17 passed / 1 failed。追加した順序アサートが Node.js 側の `Node` 未定義で失敗し、実装上の期待と無関係なテスト記述エラーを確認した。
- GREEN: `scripts/quiet-run task11-e2e -- ...playwright test e2e/ch45-backup-controls.spec.ts` — 18 passed、rc=0。
- GREEN: `scripts/verify-run 11.2 --focused` — 18 passed。
- GREEN: `scripts/verify-run 11.2` — 18 passed、rc=0、`evidence.jsonl` に記録。
- GREEN: `scripts/verify-run 11.3` — 8 passed、rc=0、`evidence.jsonl` に記録。

### 自己レビュー

- 指定された F2・F15・F16 のみを修正した。
- 変更後の `git diff --check` は成功し、既存の Scenario の印・期待文言は変更していない。
