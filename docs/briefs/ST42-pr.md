# ST42 —— 衛星向けの API の契約を、版を付けて読める形で公開する

change: `openspec/changes/st42-satellite-api-contract/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D3（仮）. ページは 2 枚で、契約から機械で作る（聞かない既定。Q5 を外して既定にした）
- D5（仮）. 衛星向けの口の断りの本文と種別（聞かない既定 3）
- D6（仮）. 確かめる口は `GET /satellite/v1/me` で、衛星自身と版の一覧だけを返す（Q4 の推奨・ST29 Q7）
- D8（仮）. 版の一覧は `docs/satellite-api/versions.json` の 1 つ
- D9（仮）. 壊す変更の規則（Q2 の推奨: 自前の台本で、決めた規則を見る）
- D10（仮）. 衛星向けの契約の検査は新しい台本 `tools/check-satellite-contract.sh`（聞かない既定。Q3 の推奨）
- D11（仮）. 版の受け口と、資格情報・版の判定の順
- D12（仮）. 前の版を外す規則と、外す日の予告（Q6・Q8 の推奨）
- D13（仮）. 衛星向けの道の読み出しの記録
- D15（仮）. 版の一覧は、Windows の配布物の組み立ての鍵に入れる（review/code.md R6）

全 Task の ledger の `Ruling:`（逐語）:
- Ruling: securitySchemes の名前は `satellite_credential` にし、方式は文書全体の `security` で全部の口に付ける — 口を足すたびに付け忘れない — 違えば口ごとの付与に直すだけ（契約はまだ出していない）
- Ruling: 版の一覧はサーバの `App` が持ち、試験は `App::with_satellite_versions` で差し替える — 「別の一覧を渡せる口」を Task 3 が使う — 違えば 1 欄の移し替え
- Ruling: 埋め込んだ版の一覧が読めないときはサーバと bin が起動で落ちる（`expect`） — 読めないことは試験 `st42_contract_` が先に落とす — 違えば Result に変えるだけ
- Ruling: 衛星向けの道の行の結果は、返す状態が 401 → `unauthorized`、403・404・405 → `forbidden`、ほか（ハンドラの 500 を含む）→ `ok`（通した）で、状態の列は実際の番号 — D13 は 200 と断りだけを決めている。移行を足さない — 違えば match の 1 行
- Ruling: 資格情報の照会が DB で失敗した衛星向けの道の求めは、500 `{"error": "internal"}` で行を書かない — 呼び出し元の種類が分からず、今の内部の口も書かない — 違えば行を足すだけ
- Ruling: 判定の後に外された衛星で名前が引けないときは 401 `unauthorized` — 認められない資格情報と同じに扱う — 違えば状態の番号を変えるだけ
- Ruling: 衛星向けの契約の確かめる口に載せる応答は 200・401・403 まで（500 は断りの型の説明だけ） — Task の本文どおり。500 を状態として足すのは壊さない側（小さい版を上げる） — 公開後に足すなら版が 1.1 になる
- Ruling: `Sunset` は `/satellite/v<N>`（後ろの `/` なし）の応答にも付ける — spec は「その大きい版の道へのすべての応答」で、`/satellite/v1` は版 1 の道（`not_found`）として返す。design D11 の `/satellite/v<N>/` より spec を正本にした — 間違いなら版の判定の 1 関数を分けて戻す（保存するデータは無い）
- Ruling: 版 1 の契約の確かめる口に 404（`unsupported_version`。型 `SatelliteUnsupportedVersion`）と 405 の応答を載せ、`not_found` と `Sunset` は `info.description` に書いた — 受け口は契約の口にしないので、版 1 の衛星が読める場所がこの 2 つ — 間違いなら注記を直して契約を書き出し直す
- Ruling: 「版番号 0.4.0-beta.2 を渡して作り直す」は、bin をもう一度 ASHIATO_BUILD_VERSION=<出所の数字>-beta.2 で組み立て、その実行に 0.4.0-beta.2 を渡して、版番号なしで組んで作ったものと比べる — 版は組み立て時に埋め込まれるので実行時に渡すだけでは何も試せず（review F1）、build.rs は出所の版（0.1.1）と数字の違う版番号では組み立てを止める — 本番の検査 1 回につきサーバの crate の組み直しが 2 回まで増える（手元で全体 15 秒）
- Ruling: ページを作るコードは bin（crates/server/src/bin/satellite_api.rs）に置き、断りの種別の表は bin の定数にする（契約の型の説明との一致は bin の試験 st42_page_refusals_match_contract_description が見る） — D2 が置き場を satellite_api.rs か bin としており、サーバの実行時のコードに描画を混ぜないため — 他から使うならライブラリへ移すだけ
- Ruling: --generated のフォルダは docs/satellite-api/ と同じ並び（README.md・v<N>/openapi.json・v<N>/README.md） — 比べる相手と 1 対 1 で、Task 6・7 の材料もそのまま置ける — 並びを変えるなら台本の中だけ
- Ruling: 本文の形式（content の media type）が消えたら、応答は「応答の欄を消す」、送る側は「形式を変える」の壊す変更に数える — D9 の表の「欄が無い」「形式が違う」の当てはめで、数えないと本文の差し替えが足す変更に見える — 厳しすぎたら小さい版を上げるだけでは通らず、COMPARE_JQ の compare_content を 1 行直す
- Ruling: allOf は同じ場所に重ね、oneOf・anyOf は並びの番号で比べる — 組み合わせの対応を推測しない — 並べ替えだけで落ちたら（誤検出の側）、対応の付け方を直す
- Ruling: 資格情報の方式の比べは description を除く — 説明の直しは衛星を壊さない — 説明で意味を変える壊し方は見えない（D9 が認めた見逃し）
- Ruling: --base に空の値を渡したら分かれ目に落とさず「読めない」で落とす — CI が比べる相手を引けないまま通るのを防ぐ — 呼ぶ側が空を渡す場面があれば Task 8 の配線で扱う
- Ruling: 外す版の notice は比べる相手の版の一覧の項目から読む — 版を外す変更は項目ごと消せるので new の一覧には無いことがある。置き場を 1 つにする — 違えば、notice を足すのと版を外すのを 1 つの変更にできず 2 回に分かれる（落ちる側に倒れる）
- Ruling: 配った印は `v[0-9]*` だけを数える — `check-contract-version.sh` と同じ版の印の形にし、版の印でない `v` 始まりの名前で数え始めが早まらないようにする — 違えば台本の 1 行を直す（外せる日は遅い側にしかずれない）
- Ruling: サーバの経路は作り直した全部の契約の道の和で見る — 契約は版ごとにその版の口だけを持つ（R14）ので、台本が捕まえるのは一覧に残した版の口が空になった場合で、一覧から外した版の経路がサーバに残っていないことは Rust の経路の試験 `st42_routes_match_both_contracts_health_and_version_catchers` が見る。一部の口の削除は D9 の「口を消す」が見る — 違えば台本の 1 行を直す
- Ruling: ci.yml の all() の並びは satellite を末尾に足した — check-vulns-wiring.sh の自己試験が「stamp deps」の字面を書き換えて欠けを作るので、間に挟むと試験が空振りする — 並び順だけで、直すのは 1 行
- Ruling: docs/testing.md の CI の表の rust の行に条件と検査を足した — 表が走る条件を「code」とだけ書いたままになるため — 表の 1 行を戻すだけ

## Task

9 Task のうち、埋めた Task は 9 本。
残した項目は無い。

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server st42_contract_ && test "$(cargo test -p ashiato-server st42_contract_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head 4d661a3）
- 1.1 `bash -c 'cargo run -q -p ashiato-server --bin satellite_api -- contract 1 | jq -e ".info.license.identifier == \"Apache-2.0\" and .info.version == \"1.0\"" >/dev/null'` → rc=0（PASS・head 4d661a3）
- 1.1 `scripts/quiet-run openapi -- tools/check-openapi.sh` → rc=0（PASS・head 4d661a3）
- 2.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_me_ && test "$(cargo test -p ashiato-server st42_me_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` → rc=0（PASS・head 3affeed）
- 2.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server st42_contract_ && test "$(cargo test -p ashiato-server st42_contract_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head 3affeed）
- 3.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_version_ && test "$(cargo test -p ashiato-server st42_version_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` → rc=0（PASS・head 4e2e3f9）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_routes && test "$(cargo test -p ashiato-server satellite_routes -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 5a93cd3）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server collector_scope && test "$(cargo test -p ashiato-server collector_scope -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` → rc=0（PASS・head 5a93cd3）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_routes_ && test "$(cargo test -p ashiato-server st42_routes_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 5a93cd3）
- 4.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; for p in satellite_ access_log collector_scope; do scripts/quiet-run ct -- cargo test -p ashiato-server "$p" || exit 1; test "$(cargo test -p ashiato-server "$p" -- --list 2>/dev/null | grep -c ": test$")" -ge 1 || exit 1; done'` → rc=0（PASS・head 5a93cd3）
- 5.1 `bash -c 'out="$(tools/check-satellite-contract.sh --self-test)" && test "$(printf "%s\n" "$out" | grep -c "^== Scenario: ")" -ge 4'` → rc=0（PASS・head 4e52ffd）
- 5.1 `bash -c 'out="$(tools/check-satellite-contract.sh)" && test "$(printf "%s\n" "$out" | grep -c "^== Scenario: ")" -ge 3'` → rc=0（PASS・head 4e52ffd）
- 5.1 `tools/check-spdx.sh` → rc=0（PASS・head 4e52ffd）
- 6.1 `bash -c 'out="$(tools/check-satellite-contract.sh --self-test)" && test "$(printf "%s\n" "$out" | grep -c "^== Scenario: ")" -ge 23'` → rc=0（PASS・head d34a46c）
- 6.1 `bash -c 'scripts/quiet-run sat -- tools/check-satellite-contract.sh --base "$(git merge-base HEAD origin/main)"'` → rc=0（PASS・head d34a46c）
- 7.1 `bash -c 'out="$(tools/check-satellite-contract.sh --self-test)" && test "$(printf "%s\n" "$out" | grep -c "^== Scenario: ")" -ge 32'` → rc=0（PASS・head bf8041f）
- 7.1 `bash -c 'out="$(tools/check-satellite-contract.sh)" && test "$(printf "%s\n" "$out" | grep -c "^== Scenario: ")" -ge 4'` → rc=0（PASS・head bf8041f）
- 8.1 `bash -c 'out="$(tools/check-satellite-contract.sh --self-test)" && test "$(printf "%s\n" "$out" | grep -c "^== Scenario: ")" -ge 34'` → rc=0（PASS・head ca6aade）
- 8.1 `tools/check-vulns.sh --self-test` → rc=0（PASS・head ca6aade）
- 8.1 `bash -c 'grep -q "check-satellite-contract.sh --self-test" .github/workflows/ci.yml && grep -q "check-satellite-contract.sh --base" .github/workflows/ci.yml && grep -q "outputs.satellite" .github/workflows/ci.yml'` → rc=0（PASS・head ca6aade）
- 9.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server'` → rc=0（PASS・head fbb42b1）
- 9.2 `scripts/quiet-run openapi -- tools/check-openapi.sh` → rc=0（PASS・head fbb42b1）
- 9.2 `tools/check-spdx.sh --self-test` → rc=0（PASS・head fbb42b1）
- 9.2 `tools/check-spdx.sh` → rc=0（PASS・head fbb42b1）
- 9.2 `scripts/quiet-run clippy -- cargo clippy -p ashiato-server --all-targets -- -D warnings` → rc=0（PASS・head fbb42b1）
- 9.3 `python3 scripts/check_scenarios.py . st42-satellite-api-contract` → rc=0（PASS・head fbb42b1）

## レビュー（`review/code.md`）

- 指摘 22 件（fixed 21・rejected 1）
- 処置の re-review: 7 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
