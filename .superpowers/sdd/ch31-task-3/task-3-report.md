# Task 3 実装報告

## 実装したこと

- `AchievementPanel` の達成表を「ソース／動いていた日／対象の日／必要な日（95 %）」に変更した。
- API の `threshold` を `Math.ceil` で表示し、対象の日が 0 の開始済みソースは「—」、未開始ソースは「未開始」のまま表示するようにした。
- 合否の文言と表の読み上げ名（`aria-label`）を利用者向けの言葉に変更した。
- 達成表の整数表示・対象日 0・読み上げ名の unit test と、API を `page.route` で差し替える 3 シナリオの e2e を追加した。
- ひとスクロール勘定の説明に、携帯幅の固定ナビゲーションと jsdom の扱いを追記した。

## テスト結果

- `scripts/verify-run 3.1` — PASS（64 files / 578 tests）
- `scripts/verify-run 3.2 --focused` — PASS（新規 e2e 3 passed、Scenario 印の検査 PASS）
- `scripts/verify-run 3.2` — PASS（指定 e2e 27 passed）
- `git diff --check` — PASS

## TDD Evidence

### RED

`npx vitest run src/__tests__/achievement-panel.test.tsx` を実装前に実行し、8 tests 中 4 failed。
見出し「動いていた日」「対象の日」「必要な日（95 %）」、合否の新文言、整数表示用 test id、対象日 0 の「—」が未実装だったため、期待した機能不足の失敗になった。

### GREEN

`npx vitest run src/__tests__/achievement-panel.test.tsx src/__tests__/one-scroll.test.tsx src/__tests__/archive-one-scroll.test.tsx` — 16/16 passing。
その後 `scripts/verify-run 3.1` と `scripts/verify-run 3.2` が PASS した。

## 変更ファイル

- `web/src/AchievementPanel.tsx`
- `web/src/messages.ts`
- `web/src/__tests__/achievement-panel.test.tsx`
- `web/src/__tests__/one-scroll.test.tsx`
- `web/src/__tests__/archive-one-scroll.test.tsx`
- `web/e2e/ch31-coverage-words.spec.ts`
- `openspec/changes/ch31-shared-nav-plain-words/evidence.jsonl`

## 自己レビュー

要求された表示変更と検証範囲に限定されており、サーバの判定計算や API 契約は変更していない。懸念なし。

## Fix report (review 1)

### F1

対象日 0 の 1 本目に加え、2 本目を `collection_started_on: null` に設定し、「未開始」と表全体に `0.00` が無いことを e2e で確認するようにした。

### F2

5 行すべての達成日数・対象日・切り上げ後の必要な日、4 つの列見出し、旧語「分母」「線」の不在、確定表示を e2e で確認するようにした。

### 検証

- `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-coverage-words.spec.ts'` — PASS（3 passed）
- `scripts/verify-run 3.2 --focused` — PASS（新規 e2e 3 passed、Scenario 印の検査 PASS）
- `scripts/verify-run 3.2` — PASS（指定 e2e 27 passed）

検証時に `verify-run` が一時フォルダ 3 件の残留を注意として報告したが、いずれも検証ハーネスが生成したフォルダで、テストコードの変更は行っていない。
