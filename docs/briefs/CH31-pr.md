# CH31 —— 画面の共通の行き先と、画面に出る作り手の言葉を直す

change: `openspec/changes/ch31-shared-nav-plain-words/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D2（仮）. 並びの高さは 48 px 以下、1 行
- D15（仮）. 携帯の幅と PC の幅の境は 768 CSS px
- D4（仮）. 気分を書く画面では 4 つのどれも今いる画面にしない
- D5（仮）. 送っていない入力の確かめは画面の中に出す
- D8（仮）. 読み出しの失敗の文と「詳しく」
- D9（仮）. 形の確認の直し方は箱の外に開く
- D10（仮）. 基準の文の言い方
- D17（仮）. 途切れの帯は稼働状況へのリンクを保つ

全 Task の ledger に `Ruling:` の行は無い。

## Task

9 Task のうち、埋めた Task は 9 本。
残した項目は無い。

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` → rc=0（PASS・head 69ec4ca）
- 1.1 `bash -c '! grep -rn "入口を決め直すのは ST25" web/src'` → rc=0（PASS・head 69ec4ca）
- 1.2 `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-nav.spec.ts day-timeline.spec.ts surface.spec.ts st38-approvals.spec.ts st59-change-secrets.spec.ts'` → rc=0（PASS・head 0c2f7b7）
- 2.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` → rc=0（PASS・head 558c68b）
- 2.2 `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-feel-leave.spec.ts feel.spec.ts feel-ch01.spec.ts feel-limits.spec.ts feel-parts.spec.ts day-feeling.spec.ts'` → rc=0（PASS・head 558c68b）
- 3.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` → rc=0（PASS・head ff985c0）
- 3.2 `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-coverage-words.spec.ts coverage-sources.spec.ts coverage-year.spec.ts archive-layout.spec.ts'` → rc=0（PASS・head 3c16c78）
- 4.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` → rc=0（PASS・head 1c8119f）
- 4.2 `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-archive-shape.spec.ts latest-archive.spec.ts archive-layout.spec.ts'` → rc=0（PASS・head 1c8119f）
- 5.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/DayView.test.tsx'` → rc=0（PASS・head fd49201）
- 5.1 `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-day-criteria.spec.ts day-stays.spec.ts'` → rc=0（PASS・head fd49201）
- 5.1 `bash -c 'for s in "基準を変えて作り直すと一覧の基準の表示が変わる" "基準の違う滞在が混ざると行に基準が添えられる"; do grep -qF "// Scenario: $s" web/e2e/ch31-day-criteria.spec.ts || { echo "無い: $s"; exit 1; }; done'` → rc=0（PASS・head fd49201）
- 6.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` → rc=0（PASS・head 4a19561）
- 6.2 `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-plain-words.spec.ts'` → rc=0（PASS・head 4a19561）
- 6.2 `bash -c 'for s in "どの画面の見える文字にも作り手の言葉が出ない" "読み出しに失敗しても、エラーの名前は開くまで出ない" "操作に失敗しても、エラーの名前は開くまで出ない" "引き継いだソースは表示名で出る" "引き継いだ元の表示名が分からなければ「前のソース」"; do grep -qF "// Scenario: $s" web/e2e/ch31-plain-words.spec.ts || { echo "無い: $s"; exit 1; }; done'` → rc=0（PASS・head 4a19561）
- 7.1 `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-login.spec.ts login.spec.ts login-cookie.spec.ts'` → rc=0（PASS・head e92489c）
- 7.1 `bash -c 'for s in "ログイン画面は携帯の幅でも PC の幅でも中央にある" "ログイン画面に見出しがあり、入力欄とボタンは 44 px を下回らない"; do grep -qF "// Scenario: $s" web/e2e/ch31-login.spec.ts || { echo "無い: $s"; exit 1; }; done'` → rc=0（PASS・head e92489c）
- 8.1 `bash -c 'grep -qF "## ★ 2026-12-05 画面をまたぐ枠（CH31）" docs/ui-direction.md && base=$(git merge-base origin/main HEAD) && git diff "$base" -- docs/ui-direction.md | grep -E "^-[^-]" | wc -l | grep -qx 0'` → rc=0（PASS・head 6cf7208）
- 8.2 `python3 -c 'import glob,json;f=glob.glob("tools/recording/scenarios.d/*_ch31.json");assert len(f)==1,f;d=json.load(open(f[0],encoding="utf-8"));assert d[0]["id"]=="CH31-screens" and d[0]["story"]=="CH31";import os;assert os.path.exists(d[0]["spec"]),d[0]["spec"]'` → rc=0（PASS・head cfdf350）
- 8.2 `scripts/quiet-run rec -- scripts/record-run run HEAD --story CH31` → rc=0（PASS・head cfdf350）
- 8.2 `scripts/quiet-run rec -- bash -c 'scripts/record-run run "$(git merge-base origin/main HEAD)" --story CH31'` → rc=0（PASS・head cfdf350）
- 8.2 `bash -c 'grep -qE "^前の画面の録画: .+（[0-9a-f]{7,}）" docs/changes/CH31.md'` → rc=0（PASS・head cfdf350）
- 9.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run && npm run build'` → rc=0（PASS・head 056ed90）
- 9.1 `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e'` → rc=0（PASS・head 056ed90）
- 9.2 `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(web/src/|web/e2e/|docs/ui-direction\.md|docs/changes/CH31\.md|tools/recording/scenarios\.d/[0-9]{12}_ch31\.json|tools/recording/ch31/|openspec/changes/ch31-shared-nav-plain-words/|docs/briefs/CH31|\.superpowers/|$)"'` → rc=0（PASS・head 056ed90）

## レビュー（`review/code.md`）

- 指摘 41 件（escalated 1・fixed 38・rejected 2）
- 処置の re-review: 8 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
