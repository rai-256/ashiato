# ST45 —— 承認した種類だけを衛星が読め、読んだ記録が残る

change: `openspec/changes/st45-satellite-read-gate/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D4（仮）. パラメータとエラーレスポンスの順（C13）
- D5（仮）. ページは絞った後に区切り、カーソルは不透明な文字列（C13）
- D7（仮）. 重複の行はまとめずに行ごとに返し、前の版・文字起こし・原本は返さない（C10・review/spec.md R10）
- D8（仮）. 台帳と読み出しの記録は同じトランザクションで、レスポンスの前に書く（C17）
- D11（仮）. 返さない記録は印・重複の行の印・消した・本文ごと消したで決める（C4・C5）
- D12（仮）. 書庫の印付けの隙間は、時間帯と消した時間に照らして閉じる（C6）
- D13（仮）. 欄の表に PC と主観の行を足さず、読み出しの関数の規則で持つ（Q4・整合の確認 C5）
- D14（仮）. 「欄ごと」は、その文字列を持つ一番近いオブジェクトのキー（C7・K2・review/spec.md R9）
- D15（仮）. 位置が中身の種類は `location`・`stay`・`place`。欄の表が先に効く（C9）
- D16（仮）. 消した滞在の時間は、書き出しの幅の計算を使い回して決める（Q1・整合の確認 C2）
- D24（仮）. 消した滞在の時間では、緯度経度を持ちうる論理ソースの解析した値を全部除く（Q1・review/spec.md R2）
- D28（仮）. 台帳の移行の当て直しの試験は、試験だけの database で走らせる（review/code.md R4）
- D17（仮）. 作り直しで消えた滞在の時間では除かない
- D18（仮）. 台帳の形（C11・C12・review/spec.md R6・R7・R19）
- D19（仮）. 台帳の量は数えるスクリプトを置き、確認バッチで本人の DB に当てる（C18）

全 Task の ledger の `Ruling:`（逐語）:
- 全 Task の ledger に `Ruling:` の行は無い。

## Task

13 Task のうち、埋めた Task は 13 本。

残した項目:
- 13.1（人間の確認待ち（確認バッチが持つ））: 13.1 本人の DB に `tools/st45-ledger-volume.sh` を当て、台帳の年の量が NFR-9 の拠点外の保管（年 12 GB 前後）の 1 割を超えないかを見る（超えたら 1 件 1 行の形は保ち、台帳の量を ST31 の拠点外の保管の試算に入れて決め直す。design D19（仮）・deep.md Q5）

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_ledger_ && test "$(cargo test -p ashiato-server st45_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 1e14720）
- 1.1 `scripts/quiet-run immutable -- tools/check-immutable.sh` → rc=0（PASS・head 1e14720）
- 1.1 `tools/check-migrations.sh` → rc=0（PASS・head 1e14720）
- 2.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_strip_ && test "$(cargo test -p ashiato-server st45_strip_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` → rc=0（PASS・head 1e14720）
- 3.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_read_ && test "$(cargo test -p ashiato-server st45_read_ -- --list 2>/dev/null | grep -c ": test$")" -ge 21'` → rc=0（PASS・head 1e14720）
- 3.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_ && test "$(cargo test -p ashiato-server satellite_ -- --list 2>/dev/null | grep -c ": test$")" -ge 40'` → rc=0（PASS・head 1e14720）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_withhold_ && test "$(cargo test -p ashiato-server st45_withhold_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7 && scripts/quiet-run ct -- cargo test -p ashiato-server st24_ && test "$(cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$")" -ge 104'` → rc=0（PASS・head 1e14720）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_fields_ && test "$(cargo test -p ashiato-server st45_fields_ -- --list 2>/dev/null | grep -c ": test$")" -ge 17'` → rc=0（PASS・head 1e14720）
- 6.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_erased_ && test "$(cargo test -p ashiato-server st45_erased_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10 && scripts/quiet-run ct -- cargo test -p ashiato-server export_ && test "$(cargo test -p ashiato-server export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 136'` → rc=0（PASS・head 1e14720）
- 7.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_audit_ && test "$(cargo test -p ashiato-server st45_audit_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10 && scripts/quiet-run ct -- cargo test -p ashiato-server access_ && test "$(cargo test -p ashiato-server access_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` → rc=0（PASS・head 1e14720）
- 8.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_export_ && test "$(cargo test -p ashiato-server st45_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1 && scripts/quiet-run ct -- cargo test -p ashiato-server export_ && test "$(cargo test -p ashiato-server export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 136'` → rc=0（PASS・head 1e14720）
- 9.1 `scripts/quiet-run contract -- tools/check-satellite-contract.sh` → rc=0（PASS・head 1e14720）
- 9.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_ && test "$(cargo test -p ashiato-server st42_ -- --list 2>/dev/null | grep -c ": test$")" -ge 36 && scripts/quiet-run ct -- cargo test -p ashiato-server st38_declare_ && test "$(cargo test -p ashiato-server st38_declare_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` → rc=0（PASS・head 1e14720）
- 9.1 `bash -c 'cargo run -q -p ashiato-server --bin satellite_api -- contract 1 | jq -e ".info.version == \"1.2\" and (.paths | has(\"/satellite/v1/records\"))" >/dev/null'` → rc=0（PASS・head 1e14720）
- 9.1 `bash -c '! git grep -n "版は 1.1" -- crates web tools'` → rc=0（PASS・head 1e14720）
- 10.1 `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts'` → rc=0（PASS・head 1e14720）
- 10.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run && npm run lint'` → rc=0（PASS・head 1e14720）
- 10.1 `bash -c '! git grep -n -e "承認しても、読み出しと書き込みの口ができるまで" -e "記録を読むことも書くこともできません" -- web tools'` → rc=0（PASS・head 1e14720）
- 11.1 `tools/st45-ledger-volume.sh --self-test` → rc=0（PASS・head 1e14720）
- 11.1 `tools/check-migrations.sh` → rc=0（PASS・head 1e14720）
- 11.1 `bash -c 'grep -q "^- 年の量:" openspec/changes/st45-satellite-read-gate/design.md && grep -q "^- インデックス:" openspec/changes/st45-satellite-read-gate/design.md'` → rc=0（PASS・head 1e14720）
- 12.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` → rc=0（PASS・head 1e14720）
- 14.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_audit_ && test "$(cargo test -p ashiato-server st45_audit_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11 && scripts/quiet-run ct -- cargo test -p ashiato-server st45_erased_ && test "$(cargo test -p ashiato-server st45_erased_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11 && scripts/quiet-run ct -- cargo test -p ashiato-server st45_fields_ && test "$(cargo test -p ashiato-server st45_fields_ -- --list 2>/dev/null | grep -c ": test$")" -ge 18'` → rc=0（PASS・head e944839）
- 14.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && python3 scripts/check_scenarios.py . st45-satellite-read-gate'` → rc=0（PASS・head e944839）

## レビュー（`review/code.md`）

- 指摘 22 件（escalated 3・fixed 15・rejected 4）
- 処置の re-review: 4 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

- docs/audit/2026-10-12-st17-consistency.md C2 — ST17 の主観の口（`/feelings` `/feelings/reminder`）を読み出しの門に通す（`docs/handoff/ST45.md`。review/code.md で触れていない）
- docs/audit/2026-10-17-st09-consistency.md C2 — 消した滞在の時間の写真と画像の撮影位置を、衛星と AI に渡さない（`docs/handoff/ST45.md`。review/code.md で触れていない）
- st09-media-capture R3 — 消した滞在の時間の動画の撮影位置も、衛星と AI に渡さない（`docs/handoff/ST45.md`。review/code.md で触れていない）
- st29-satellite-credentials review/deep.md R1 — 衛星の読み出しの台帳の粒度（衛星か、資格情報の 1 本か）（`docs/handoff/ST45.md`。review/code.md で触れていない）
- st38-satellite-kind-approvals C8 / Q2 — 欄の表（`core.kind_field`）を読み、種類をまたぐ欄を抜いて渡す（`docs/handoff/ST45.md`。review/code.md で触れていない）
- st24-withhold-from-satellites（defaults.md C10 / design D10）— 読み出しで「出さない」の印を、束ねた形まで効かせる（`docs/handoff/ST45.md`。review/code.md で触れていない）
- st24-withhold-from-satellites review/code.md R27 — `core.media_original_withheld` を論理ソースで絞り、索引を足す（`docs/handoff/ST45.md`。review/code.md で触れていない）
