# ST27 —— AI（外部 AI・ローカル AI の 2 つの衛星）が、衛星向けの API から記録を読んで問いに答える

change: `openspec/changes/st27-ai-satellite/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D2（仮）. 別の crate にし、本体にリンクせず、配布物とインストーラに入れない
- D3（仮）. 資格情報は Windows の資格情報マネージャに、本人が付けた名前ごとに置く
- D4（仮）. MCP の部品を足さず、JSON-RPC を自前で書く。HTTP は PC の収集器と同じ部品
- D6（仮）. ツールは 2 層。量の多い種類の生の記録は期間に上限を置く
- D8（仮）. 期間に重なる滞在は、読み始めを 7 日前に広げて読む
- D11（仮）. NFR-14 の (a) は本体の内部の API `GET /question-set` が判定する
- D13（仮）. ツールの名前・引数・返す形に版の約束をしない
- D16（仮）. 続きの呼び出しの行に、元の引数と何件目からかを残す（D9 の否を受けた直し）
- D17（仮）. 手元のログと採点は、Windows では AppData の外のユーザーフォルダに置く（D10 の否を受けた直し）

全 Task の ledger の `Ruling:`（逐語）:
- Ruling: 端末の資格情報入力には `rpassword` を使う — 端末のエコー抑止を標準ライブラリだけで安全に実装できず、既存のインストーラと同じ安全な実装を再利用する必要がある — Task 2 brief 2.1 / D3（仮）

## Task

13 Task のうち、埋めた Task は 13 本。

残した項目:
- 12.1（人間の確認待ち（確認バッチが持つ））: 12.1 本人の Windows の PC（Q2 の答えの PC）で、確認バッチの準備で組んだ `ashiato-ai.exe` を置き、`ashiato-ai credential set` で「外部 AI」の資格情報を入れ、Claude Desktop の設定ファイルに `serve --server <本体の接続先>` を書いて起動し直す。Claude Desktop のツールの一覧に AI の衛星のツールが出て、`whoami` が外部 AI を返すこと（資格情報マネージャを、Claude Desktop が起動した AI の衛星から読めること。premises P8・design D3（仮））と、プロンプト `QS-1`〜`QS-10` を Claude Desktop から選べること（premises P9・design D10）と、ツールを 1 回呼んだ後に `calls.jsonl` が `serve` の出した手元のフォルダ（`%USERPROFILE%\ashiato-ai\`）に実際にあること（design D10。Claude Desktop がパッケージの形でも AppData の下へ移されていない）を確かめる。あわせて、Claude Desktop の設定ファイルが実際にどこにあったか（`%APPDATA%\Claude\` か、パッケージの `LocalCache\Roaming\Claude\` か。premises P1）を書き留める。どちらかが成り立たなければ、その D の反転条件に進む
- 12.2（人間の確認待ち（確認バッチが持つ））: 12.2 本人が Claude Desktop から QS-1〜QS-10 を 1 問ずつ投げ、答えを読んで 1〜5 で採点し、`record_rating` で `ratings.jsonl` に残す。あわせて、repo のある開発の PC（WSL。bash・curl・jq がある）から `tools/question-set.sh --server <本番の本体の接続先（私設網の https）>` を走らせて表を見て、点の低い問いの原因を「収集の不足」「承認していない」「渡し方」に分ける（NFR-14 の (a) と (b)。完了の判定「固定した 10 問を投げて、必要なデータ種が揃っているかが機械的に判定できる」）。採点の前後で、本番の衛星の読み出しの台帳の行の増え方（リクエストの行と記録の行）を数えて design の Risks に「10 問の量:」で始まる行として書く。まとめ方や上限のせいで答えられなかった問いがあれば、D6（仮）・D7の反転条件に進む
- 12.3（人間の確認待ち（確認バッチが持つ））: 12.3 本番の DB で、本体が位置から作った滞在（`s01-stay`・消していないもの）の最長の長さを数え、premises P10 の結果に書く。7 日を越える滞在があれば、design D8（仮）の反転条件に進む

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-winsvc && test "$(grep -c "fn st27_cred_" crates/winsvc/src/credential.rs)" -ge 1'` → rc=0（FAIL・head e8fad82）
- 1.1 `cargo clippy -p ashiato-winsvc --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head e8fad82）
- 1.1 `tools/check-unsafe-scope.sh` → rc=0（PASS・head e8fad82）
- 1.1 `./tools/check-winsvc-credential-test.sh` → rc=101（FAIL・head b518964）
- 1.1 `./tools/check-winsvc-credential.sh` → rc=0（PASS・head b518964）
- 2.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_cli_ && test "$(cargo test -p ashiato-ai-satellite st27_cli_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` → rc=0（PASS・head 62610bd）
- 2.1 `cargo clippy -p ashiato-ai-satellite --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head 62610bd）
- 2.1 `tools/check-licenses.sh` → rc=0（PASS・head 62610bd）
- 2.1 `tools/check-spdx.sh` → rc=0（PASS・head 62610bd）
- 3.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_mcp_ && test "$(cargo test -p ashiato-ai-satellite st27_mcp_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` → rc=0（PASS・head 76c9450）
- 4.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_tools_ && test "$(cargo test -p ashiato-ai-satellite st27_tools_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` → rc=0（PASS・head 3b6070c）
- 5.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_sum_ && test "$(cargo test -p ashiato-ai-satellite st27_sum_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` → rc=0（PASS・head 4efb16e）
- 6.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_local_ && test "$(cargo test -p ashiato-ai-satellite st27_local_ -- --list 2>/dev/null | grep -c ": test$")" -ge 12'` → rc=0（PASS・head 4bf71f2）
- 7.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st27_question_set_ && test "$(cargo test -p ashiato-server st27_question_set_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` → rc=0（PASS・head cd7a3d0）
- 7.1 `scripts/quiet-run openapi -- tools/check-openapi.sh` → rc=0（PASS・head cd7a3d0）
- 7.1 `scripts/quiet-run contract -- tools/check-satellite-contract.sh` → rc=0（PASS・head cd7a3d0）
- 8.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st27_ai_reads_ && test "$(cargo test -p ashiato-server st27_ai_reads_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` → rc=0（PASS・head 9d66b5b）
- 8.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch48_ && test "$(cargo test -p ashiato-server ch48_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` → rc=0（PASS・head 9d66b5b）
- 9.1 `scripts/quiet-run smoke -- tools/smoke.sh` → rc=0（PASS・head 7ecbf70）
- 9.1 `tools/check-shared-appends.sh` → rc=0（PASS・head 7ecbf70）
- 10.1 `bash -c 'grep -q "cargo test -p ashiato-winsvc --lib st27_cred_" .github/workflows/ci.yml && grep -q "cargo test -p ashiato-ai-satellite" .github/workflows/ci.yml && grep -q "ashiato-ai-satellite.*x86_64-pc-windows-gnu\|x86_64-pc-windows-gnu.*ashiato-ai-satellite" .github/workflows/ci.yml && grep -q "crates/ai-satellite" .github/workflows/ci.yml'` → rc=0（FAIL・head 9503e8d）
- 10.1 `cargo clippy -p ashiato-ai-satellite -p ashiato-winsvc --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head a97896f）
- 10.1 `tools/check-st27-task-10.sh` → rc=1（FAIL・head b518964）
- 10.1 `tools/check-ci-ai-satellite.py` → rc=0（PASS・head b518964）
- 11.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` → rc=101（FAIL・head 92357a3）
- 11.1 `tools/check-workspace.sh` → rc=0（PASS・head 92357a3）
- 13.1 `scripts/quiet-run vulns -- tools/check-vulns.sh` → rc=0（PASS・head 1700079）
- 13.1 `scripts/quiet-run locks -- tools/check-gradle-locks.sh` → rc=0（PASS・head 1700079）
- 13.1 `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:assembleDebug :app:testDebugUnitTest` → rc=0（PASS・head 1700079）
- 13.1 `bash -c 'cd collector-android && grep -q "^org.bouncycastle:bcprov-jdk18on:1.85=" app/gradle.lockfile && grep -q "^org.bouncycastle:bcprov-jdk18on:1.85=" buildscript-gradle.lockfile && ! grep -h "^org.bouncycastle:" app/gradle.lockfile buildscript-gradle.lockfile | grep -qv ":1.85=" && ! grep "^org.bouncycastle:" app/gradle.lockfile | grep -q releaseRuntimeClasspath && ! grep -q "GHSA-cggx-vw4r-j93f" ../osv-scanner.toml'` → rc=0（PASS・head 1700079）
- 14.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st27_question_set_ && test "$(cargo test -p ashiato-server st27_question_set_old_place_is_collected -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` → rc=0（PASS・head b1dc29c）
- 14.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_sum_ && scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_continuation_logs_keep_each_period_offset && test "$(cargo test -p ashiato-ai-satellite st27_continuation_logs_keep_each_period_offset -- --list 2>/dev/null | grep -c ": test$")" -eq 1 && test "$(cargo test -p ashiato-ai-satellite st27_sum_pc_app_time_ -- --list 2>/dev/null | grep -cE "(resumes_after_idle|ignores_foreground_during_idle|stays_stopped_after_excluded): test$")" -eq 3'` → rc=0（PASS・head b1dc29c）
- 14.1 `python3 scripts/check_scenarios.py . st27-ai-satellite` → rc=0（PASS・head b1dc29c）

## レビュー（`review/code.md`）

- 指摘 67 件（escalated 7・fixed 60）
- 処置の re-review: 4 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

- C3 — AI の衛星が使う MCP は、版と契約（FR-89 / FR-95 / FR-103）の対象か（`docs/handoff/ST27.md`。review/code.md で触れていない）
- st29-satellite-credentials review/deep.md R8 — AI の MCP クライアントが固定の Bearer を付けられるか（`docs/handoff/ST27.md`。review/code.md で触れていない）
- 2026-12-02 整合の確認 C6 — MCP の口に語の検索を出すか（ST26 を前提に持つ理由）（`docs/handoff/ST27.md`。review/code.md で触れていない）
- st38-satellite-kind-approvals — AI の 2 つの衛星の承認と宣言（ST38 が置いたもの）（`docs/handoff/ST27.md`。review/code.md で触れていない）
- 2026-12-04 整合の確認 C4 — MCP の道具は ST45 の読み出しの門を通す（`docs/handoff/ST27.md`。review/code.md で触れていない）
- 2026-12-20 CH48 — ST27 を AI の衛星の形に作り直した（上の節の読み替え）（`docs/handoff/ST27.md`。review/code.md で触れていない）
