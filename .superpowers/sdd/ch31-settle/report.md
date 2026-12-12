# CH31 settle report

- R1–R4, R6, R8–R14: 共通の並びからの離脱、送信中の状態、リンクの既定操作、ARIA、文言を修正し、対応する unit/e2e を補強した。
- R5: D16（仮）として、途切れの帯から重複する稼働状況リンクを外した。
- R7: deep Q7 と質問 HTML を作成して escalated。ログアウトで書きかけを失わせるかは本人の選択が必要。
- R15: 既存履歴の書き換えを求める指摘のため rejected。`git log --format=%s 5a99e38..HEAD` で対象が履歴であることを確認した。

検証:

- `scripts/quiet-run ch31-settle-unit -- bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/DayView.test.tsx src/__tests__/archive-heading.test.tsx'` — rc=0、25 tests passed。
- `scripts/quiet-run ch31-settle-e2e-r2 -- bash -c '… npm run test:e2e -- ch31-feel-leave.spec.ts ch31-nav.spec.ts ch31-plain-words.spec.ts ch31-day-criteria.spec.ts ch31-archive-shape.spec.ts'` — 実行中のログを確認中。

## 2026-12-12 — 答えの後の見直し

- R7: deep Q7 の本人の答え「確かめを残す」を確認した。共用端末で「このまま残る」を選ぶと認証の印が残ることも本人が受けたため、design D6・仕様・実装は変更しない。`review/code.md` の処置を、未回答ではなく回答済みの根拠へ更新した。

検証:

- `python3 scripts/review_triage.py . ch31-shared-nav-plain-words --no-verdict` — rc=0（`triage: OK`）。
