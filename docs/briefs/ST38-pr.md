# ST38 —— 衛星ごとに、読む種類と書く種類を承認できる

change: `openspec/changes/st38-satellite-kind-approvals/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D3（仮）. マイアクティビティの製品名で種類を決める（Q5 の推奨）
- D6（仮）. 種類をまたぐ欄は表で持ち、欄の場所は文字列で書く（Q2 の推奨・C8）
- D8（仮）. 最初の 2 つの AI は宣言の行を持たず、未分類を除く全種類を読むと宣言したものとみなす
- D9（仮）. 承認の画面の形（Q7 の推奨の形）
- D10（仮）. 承認待ちの帯はどの画面でも見出しの上に出す（Q7）
- D12（仮）. パスワードを変えた後の一覧は画面だけで作り、今の口を使う（Q6 の推奨）
- D18（仮）. 本人が取り消した種類は見送りと同じに扱う
- D19（仮）. 選び直せるのはマイアクティビティの製品だけ（Q5 の推奨）
- D20（仮）. 欄の表は論理ソースの名前の形で引く（review/spec.md R3）
- D21（仮）. 見送った種類が承認待ちに戻るのは、その種類が外されてもう一度宣言されたときだけ（review/spec.md R12）
- D22（仮）. 衛星の小節は見出しで畳める。最初は開いていて、畳んだことを覚えない（第 1 回の合意の違和感）
- D23（仮）. 本体の種類の行も今の利用者識別子を持つ（review/code.md R3）

全 Task の ledger の `Ruling:`（逐語）:
- Task 10: parked — F1（合言葉を変えた直後に古い印の Set-Cookie が新しい印を上書きして 401 になる競合。web/e2e/st59-change-secrets.spec.ts:46） — Ruling: サーバの設計の選択（印に秘密の世代を持たせる／変更後は寿命の出し直しを止める）が要り、Task 10 の範囲を越える。ST59 からの既存の不具合で、起きる隙間も狭い。issue #410 で change として直す（本人 2026-12-03）

## Task

11 Task のうち、埋めた Task は 11 本。

残した項目:
- 12.1（人間の確認待ち（確認バッチが持つ））: 12.1 本物の書庫を取り込んだ画面で、マイアクティビティの製品ごとの種類を見る（検索・YouTube・Chrome が「検索・視聴の履歴」に、ほかが「未分類」に入っているか。製品名の一覧が実物と合うか。premises P8・D3）

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_registry_ && test "$(cargo test -p ashiato-server st38_registry_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` → rc=0（PASS・head 65c17a3）
- 1.1 `tools/check-migrations.sh` → rc=0（PASS・head 65c17a3）
- 1.1 `tools/check-openapi.sh` → rc=0（PASS・head 65c17a3）
- 2.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_myactivity_ && test "$(cargo test -p ashiato-server st38_myactivity_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 4875ac8）
- 2.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server archive_'` → rc=0（PASS・head 4875ac8）
- 3.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_reassign_ && test "$(cargo test -p ashiato-server st38_reassign_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` → rc=0（PASS・head 2fa857b）
- 3.1 `tools/check-openapi.sh` → rc=0（PASS・head 2fa857b）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_issue_ && test "$(cargo test -p ashiato-server st38_issue_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` → rc=0（PASS・head 319b974）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_'` → rc=0（PASS・head 319b974）
- 4.1 `tools/check-openapi.sh` → rc=0（PASS・head 319b974）
- 4.1 `scripts/quiet-run smoke -- tools/smoke.sh` → rc=0（PASS・head 319b974）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_declare_ && test "$(cargo test -p ashiato-server st38_declare_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` → rc=0（PASS・head 69e828b）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_routes && scripts/quiet-run ct -- cargo test -p ashiato-server st42_'` → rc=0（PASS・head 69e828b）
- 5.1 `scripts/quiet-run contract -- tools/check-satellite-contract.sh` → rc=0（PASS・head 69e828b）
- 5.1 `tools/check-satellite-contract.sh --self-test` → rc=0（PASS・head 69e828b）
- 6.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_approve_ && test "$(cargo test -p ashiato-server st38_approve_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'` → rc=0（PASS・head 556443c）
- 6.1 `tools/check-openapi.sh` → rc=0（PASS・head 556443c）
- 7.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_pending_ && test "$(cargo test -p ashiato-server st38_pending_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9 && scripts/quiet-run ct -- cargo test -p ashiato-server satellite_'` → rc=0（PASS・head bfc14d0）
- 8.1 `scripts/quiet-run immutable -- tools/check-immutable.sh` → rc=0（PASS・head 11e93d3）
- 8.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_export_ && test "$(cargo test -p ashiato-server st38_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1 && scripts/quiet-run ct -- cargo test -p ashiato-server export_'` → rc=0（PASS・head 11e93d3）
- 9.1 `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts'` → rc=0（PASS・head a43b6ca）
- 9.1 `bash -c 'test "$(grep -c "// Scenario:" web/e2e/st38-approvals.spec.ts)" -ge 20'` → rc=0（PASS・head a43b6ca）
- 9.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run && npm run lint'` → rc=0（PASS・head a43b6ca）
- 10.1 `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts st59-change-secrets.spec.ts'` → rc=0（PASS・head b13c720）
- 10.1 `bash -c 'test "$(grep -c "// Scenario:" web/e2e/st38-approvals.spec.ts)" -ge 25'` → rc=0（PASS・head b13c720）
- 11.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` → rc=0（PASS・head e5c33f8）
- 11.1 `bash -c 'tools/check-openapi.sh && tools/check-satellite-contract.sh && tools/check-migrations.sh && tools/check-log-private.sh && tools/check-secrets.sh && python3 scripts/check_scenarios.py . st38-satellite-kind-approvals'` → rc=0（PASS・head e5c33f8）
- 11.1 `scripts/quiet-run smoke -- tools/smoke.sh` → rc=0（PASS・head e5c33f8）
- 11.1 `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e'` → rc=0（PASS・head e5c33f8）

## レビュー（`review/code.md`）

- 指摘 31 件（deferred 1・fixed 28・rejected 2）
- 処置の re-review: 5 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

- R6. 欄を抜いて渡す処理（Q2 の実行）と、原本の EXIF の位置は ST45 に回されている。ただし ST45 の Story の本文には載っていない —— deferred ST45
- st12-archive-ingestion の「後続へ送るもの」— 検索・視聴の履歴を外部 AI に出してよいか（`docs/handoff/ST38.md`。review/code.md で触れていない）
- docs/audit/2026-10-12-st17-consistency.md C6 — ST17 の論理ソース `s01-feeling` を種類「主観」に属させる（`docs/handoff/ST38.md`。review/code.md で触れていない）
- docs/audit/2026-10-12-st33-consistency.md C8 — 登録の宣言に「緯度経度を持つか・幅の読み方」を足す（書き出しが読む）（`docs/handoff/ST38.md`。review/code.md で触れていない）
- 2026-10-12-st12-consistency.md C1 — 検索・視聴の履歴の原文が、その時いた位置（`locationInfos`）を持つことがある（`docs/handoff/ST38.md`。review/code.md で触れていない）
- st09-media-capture R21 — ST09 が足したメディアの論理ソースの種類（FR-88 / FR-102）（`docs/handoff/ST38.md`。review/code.md で触れていない）
- st29-satellite-credentials C14 — 外して登録し直した衛星の承認は空から（`docs/handoff/ST38.md`。review/code.md で触れていない）
- st29-satellite-credentials R1 — 衛星が登録する種類の名前を、ST29 の名前の形で検査する（`docs/handoff/ST38.md`。review/code.md で触れていない）
- st11-health-history-permission R3 — ST11 の論理ソース `c01-health-permission` を種類「稼働状況」に属させる（`docs/handoff/ST38.md`。review/code.md で触れていない）
