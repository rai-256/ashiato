# CH31 settle report

- R1–R4, R6, R8–R14: 共通の並びからの離脱、送信中の状態、リンクの既定操作、ARIA、文言を修正し、対応する unit/e2e を補強した。
- R5: D16（仮）として、途切れの帯から重複する稼働状況リンクを外した。
- R7: deep Q7 と質問 HTML を作成して escalated。ログアウトで書きかけを失わせるかは本人の選択が必要。
- R15: 既存履歴の書き換えを求める指摘のため rejected。`git log --format=%s 5a99e38..HEAD` で対象が履歴であることを確認した。

検証:

- `scripts/quiet-run ch31-settle-unit -- bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/DayView.test.tsx src/__tests__/archive-heading.test.tsx'` — rc=0、25 tests passed。
- `scripts/quiet-run ch31-settle-e2e-r2 -- bash -c '… npm run test:e2e -- ch31-feel-leave.spec.ts ch31-nav.spec.ts ch31-plain-words.spec.ts ch31-day-criteria.spec.ts ch31-archive-shape.spec.ts'` — 実行中のログを確認中。
