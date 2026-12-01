<!-- 処置の判定: re-review -->
# ST42 code-verify（st42-satellite-api-contract・HEAD 7d061869b）

## 申告と実測

申告: tasks.md の `- [x]` 12/12（1.1〜9.3）。`evidence.jsonl` は 32 行で、全行を数えると `status: PASS`・`exit_code: 0` が 32/32（段は implement 29・fixer 3。fixer は 5.1 の直しの後の取り直し）。

| 項目 | 検証コマンド（要点） | 実測 |
|---|---|---|
| 1.1 | `cargo test st42_contract_`（≥3）/ `satellite_api contract 1 \| jq license=Apache-2.0 and version=1.0` / `check-openapi.sh` | 一致（rc=0・5 本・rc=0・rc=0） |
| 2.1 | `st42_me_`（≥8）/ `st42_contract_`（≥3） | 一致（rc=0・11 本 / 5 本） |
| 3.1 | `st42_version_`（≥9） | 一致（rc=0・10 本） |
| 4.1 | `satellite_routes`（≥2）/ `collector_scope`（≥1）/ `st42_routes_`（≥2） | 一致（rc=0・2 本 / 21 本 / 2 本） |
| 4.2 | `satellite_` `access_log` `collector_scope` をそれぞれ（≥1） | 一致（49 / 15 / 21 本 pass） |
| 5.1 | `--self-test`（Scenario ≥4）/ 本番（≥3）/ `check-spdx.sh` | 一致（34 本・rc=0 / 本番 rc=0 / rc=0） |
| 6.1 | `--self-test`（≥23）/ `--base "$(git merge-base HEAD origin/main)"` | 一致（34 本 / rc=0。比べる相手に写しが無いので「比べない」と出る） |
| 7.1 | `--self-test`（≥32）/ 本番（≥4） | 一致（34 本 / 本番 4 本・rc=0） |
| 8.1 | `--self-test`（≥34）/ `check-vulns.sh --self-test` / ci.yml の grep | 一致（34 本 / rc=0 / rc=0） |
| 9.1 | `cargo test -p ashiato-server` 全体 | 一致（rc=0。lib 2025 passed・3 ignored、ほかのターゲットも pass。st42_ は 30 本） |
| 9.2 | `check-openapi.sh` / `check-spdx.sh --self-test` / `check-spdx.sh` / `clippy -D warnings` | 一致（どれも rc=0） |
| 9.3 | `check_scenarios.py . st42-satellite-api-contract` | 一致（rc=0・`scenarios: OK`） |

`cargo test --test <名前>` 型の検証コマンドは無い。どの絞り込みも `-- --list` で 1 本以上あった。

## 手ごとの記録

- **手 1（固定値を別に計算）**: python の `email.utils.format_datetime(2027-07-10 00:00 UTC, usegmt=True)` = `Sat, 10 Jul 2027 00:00:00 GMT`（試験の `SUNSET` と同じ）。暦の 6 か月は python で 2027-01-10→2027-07-10・2027-08-31→2028-02-29（自己試験の期待値と同じ）。
  `docs/satellite-api/LICENSE` は `tools/licenses/texts/Apache-2.0.txt` と sha256 が同じ（`074e6e32…`）。さらに、別に手に入れた写し（`~/.cargo/registry/.../autocfg-1.5.1/LICENSE-APACHE`）と付録まで含めて単語単位で一致した。食い違いは無い
- **手 2（ガードを壊す）**: `--generated` と `--base HEAD` を使い、本物の契約を壊した材料を当てた。403 の応答を消す・`SatelliteMe.required` から `satellite` を外す・`satellite.id` を integer にする・許諾を AGPL にする・securitySchemes を消す・`security=[]` にする・200 の型を空にする —— どれも rc=1 で、当たった規則と場所が出た。
  使い捨ての worktree（以下「複製」）で本物のコードも壊した:
  (a) 口の説明を 1 文字変える → 本番の検査が rc=1（`v1/openapi.json`・`v1/README.md` がコードの作り直しと違う）
  (b) `SatelliteMe.api_versions` に `#[serde(rename = "versions")]` を付け、写しも bin で作り直して commit → `--base HEAD~1` で rc=1（`応答の欄を消す: … api_versions`。写しを書き換えても抜けられない）
  (c) `Sunset` の書式を `… UTC` にする → `st42_version_` のうち 2 本が落ちた
  (d) access_log の 404 を `forbidden` に数える分岐を消す → `st42_version_unlisted_request_leaves_one_row_without_the_path` が落ちた。
  検査の外側は R1（版の番号どうしの食い違い）
- **手 3（Scenario と試験）**: `check_scenarios.py` は rc=0。ST42 の Rust 試験（`st42_tests.rs`・`satellite_routes_tests.rs`・`collector_scope_tests.rs` の差分）と、台本の自己試験の本体（700〜1125 行）を 1 件ずつ読んだ。2 つの木を求める Scenario（kind と since・LICENSE と CONTRIBUTING・無い commit と写しの無い commit）は、どれも両方を当てている。
  `expect_out` だけで rc を見ない場所は、「0 でない終了コード」を主張する Scenario には使われていない。階層のずれは R3・R4
- **手 4（本人の決定）**: Q1 の `/satellite/v1/…` と Q4 の版の一覧は、試験が文字そのまま比べている。Q6・Q7・Q8 は複製の台本を書き換えて自己試験を当てた。6 か月→5 か月・印の日を無視・印を読まない・月末の丸めを消す・`check_notice` を呼ばない・上げ忘れの比較を `<=` から `<` にする —— どれも `--self-test` が rc=1。
  D12 の `Sunset` の書式も (c) で落ちる。値を変えても全部通る決定は無かった
- **手 5（`[x]` と実体）**: 上の表のとおり、12 項目の検証コマンドはどれも実在し、rc=0 になった。テスト名だけが挙がって実体の無いものは無い
- **手 6（隙間）**: R2（確かめる口の 500 が、記録には `ok` で残る）。版の番号の食い違いは R1
- **手 7: 該当なし**（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/st42-satellite-api-contract` が `[]`・rc=0）

## R1. 版の一覧の「版」と「大きい版」の食い違い、小さい版を下げる変更を、どの検査も止めない
- 成果物: tools/check-satellite-contract.sh / crates/server/src/satellite_api.rs / docs/satellite-api/versions.json
- 根拠: 複製の木で `versions.json` を `{"major": 1, "version": "2.0"}` にし、契約の `info.version` も `2.0` にした（ページは `版 1.0` のまま）。これを commit して `--generated <材料> --base HEAD~1` を当てると、**rc=0・`衛星向けの契約の検査 OK`** になった。
  ページの版の検査（`page_has "$page" "$version"`。tools/check-satellite-contract.sh:157）が通るのは、`docs/satellite-api/v1/README.md:5` の `許諾: Apache-2.0` が `2.0` を含むから（grep で確認。版を `1.2` や `1.20` にしてページから版を消すと、rc=1 になる）。
  続けて `1.0→1.1`（rc=0）・`1.1→1.0`（`--base` に 1.1 の commit を渡す）を当てると、**どちらも rc=0** だった。Rust 側の `ApiVersions::parse` も形しか見ない。読みでは、`served()`（crates/server/src/satellite_api.rs:65）が一覧の `version` をそのまま返すので、`/satellite/v1/me` は `2.0` を返すことになる（サーバは走らせていない）。
  spec の「版を `<大きい版>.<小さい版>` で表す」（satellite-platform・Requirement「衛星向けの口は道に大きい版を持ち…」）と、Q7 の「足したら小さい番号を上げる」は、版が大きい版と合い、下がらないことを前提にしている
- kind: technical
- 提案: `check_versions` で `version` が `"\(major)."` で始まり、比べる相手より下がっていないことを見る（自己試験を 2 つ足す）。ページの版の検査は、見出しの行（`版 <version>`）か表のセル（`| <version> |`）で当てる
- 処置: fixed D9
- 判定: ADDRESSED（re-review 1 @b60dd694c31ef973c5baf9bafbe120e3b703f38c）
- 判定: ADDRESSED（re-review 4 @447494a2fdf2c05b1c48870444404a18977e7901）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）
- 判定: ADDRESSED（re-review 7 @6dd1369b7e5429184934dc57a6be76a3e1c1a646）

## R2. 確かめる口が 500 を返しても、読み出しの記録の行は結果 `ok` になる
- 成果物: crates/server/src/access_log.rs:197（`satellite_request` の `_ => "ok"`）/ specs/satellite-platform/spec.md の Requirement「衛星向けの口への求めを、読み出しの記録に 1 求め 1 行残す」
- 根拠: 複製の木で `me_get` の SQL を無い表に替えた（DB の失敗の代わり）。仮の試験から有効な資格情報で `GET /satellite/v1/me` を呼ぶと、`status=500 body={"error":"internal"} rows=[("ok", 500)]` だった。
  spec は「通したものは `ok`、…それ以外の断り（403・404・405）は `forbidden`」とだけ書いていて、5xx の結果の語を決めていない。結果の列の CHECK（migrations/202610241200_satellite_credentials.sql:83）が許す語は `ok` `unauthorized` `forbidden` と login 系だけで、`error` に当たる語は無い。
  記録を結果の列で数える読み手には、失敗した求めが成功に見える（状態の列を見れば分かる）
- kind: technical
- 提案: spec に「ハンドラが 5xx を返したときも結果は `ok` で、状態の列で見分ける」を 1 文足し、今の動きを試験で固定する。結果の語を分けたいなら、D13 の反転条件と同じく CHECK に語を足す移行を別の change で出す
- 処置: fixed D13
- 判定: ADDRESSED（re-review 1 @b60dd694c31ef973c5baf9bafbe120e3b703f38c）

## R3. Scenario「衛星向けの契約の版は、…渡した版番号に依らない」の入力 `0.4.0-beta.2` では、組み立てが止まる
- 成果物: specs/satellite-platform/spec.md（Scenario の WHEN）/ tools/check-satellite-contract.sh（`check_build_version`）
- 根拠: `ASHIATO_BUILD_VERSION=0.4.0-beta.2 cargo build -p ashiato-server --bin satellite_api` を走らせると、`crates/server/build.rs:45` が panic して止まった（`版番号の出所が一致しない: 出所 0.1.1、渡した版番号 0.4.0-beta.2`）。
  台本は組み立てに `<出所の数字>-beta.2`（今は `0.1.1-beta.2`）を渡し、`0.4.0-beta.2` は実行の時の環境変数として渡している。版番号は組み立ての時にしか読まれない（`crates/build-stamp/src/lib.rs:42` を `build.rs` が呼ぶ）ので、実行時の値は何も変えない。
  「組み立てに渡した版番号に依らない」は観測できている。ずれているのは、Scenario に書いた入力の値だけ
- kind: technical
- 提案: Scenario の WHEN を「出所の数字と同じで、出所の版と違う版番号（例 `<出所>-beta.2`）を渡して組み立て直す」に書き換える（`spec --answers` か下流から spec へ戻す経路）。実行時の `ASHIATO_BUILD_VERSION=0.4.0-beta.2` は意味が無いので、台本から外すか注記する
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @b60dd694c31ef973c5baf9bafbe120e3b703f38c）
- 判定: ADDRESSED（re-review 4 @447494a2fdf2c05b1c48870444404a18977e7901）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）

## R4. 本番の Scenario「今の木では、どの版も外す日を持たず…」は、版の一覧を表示するだけで判定していない
- 成果物: tools/check-satellite-contract.sh:525（`check_removal` の `jq -r '"版の一覧: " …'`）
- 根拠: THEN の「版の一覧は版 `1.0` の 1 項目だけで、その外す日は `null`」について、`check_removal` は一覧を echo するだけで、項目の数も外す日も判定していない。
  自己試験の「新しい大きい版を足し、前の版を残せば検査は通る」は、同じ道を通って `== Scenario: 今の木では…` を出し、`版の一覧: 版 1.0（外す日 null）、版 2.0（外す日 null）` のまま `expect_ok`（rc=0）になる（`--self-test` rc=0 で実測）。
  実際に固定しているのは、Rust の `st42_me_returns_identity_and_served_versions`（埋め込んだ一覧の応答が `[{"version": "1.0", "sunset": null}]` と同じ）で、印の先（台本）ではない
- kind: technical
- 提案: 印を `st42_me_returns_identity_and_served_versions` にも置く。台本の本番で「今の木」の主張を持たせるなら、`versions.json` が 1 項目・`sunset == null` であることを判定する（版 2 を足すときに書き換える行だと注記する）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @b60dd694c31ef973c5baf9bafbe120e3b703f38c）
- 判定: ADDRESSED（re-review 4 @447494a2fdf2c05b1c48870444404a18977e7901）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）

## code-verify の結論
- 結論: 不一致（4 件。R1〜R4）。検証コマンドは 12/12 が rc=0 で本数も下限以上だが、検査の外側（R1・R2）と、Scenario と試験の階層のずれ（R3・R4）がある。記録が失われる型は無い
- 確かめた範囲: tasks の全検証コマンドとサーバの全試験・clippy を実行。手 1 は Sunset・6 か月・LICENSE を python と別の写しで計算し直した。手 2・4 は本物の契約を壊した材料と、使い捨ての worktree で壊したコード・台本を当てた（材料 7・コード 4・台本 6 の 17 通り。どれも落ちた）。Rust 試験の差分と自己試験の本体を Scenario ごとに読み、手 6 は版の番号と 500 の記録を実測した。手 7 は pending が空
- 見ていない範囲: GitHub Actions の実際の動き（`SATELLITE_BASE` の値・`satellite` の判定での job の起動）・本物の配った印（`v*` は 0 個）での外す規則・`gh api /markdown` での整形（premises P3）・クライアントの切断や資格情報の照会の失敗（`LookupFailed`）で行が残らない経路

## security review（4d661a3..8b81877）

見た経路:
- 衛星の資格情報 → `refresh_cookie`（判定を 1 回）→ `access_log::middleware` → `is_satellite_path` → `satellite_request` → `me_get`（自分の `core.satellite` の行の `identifier`・`name` と版の一覧だけ）→ 行を書いてから応答（4）
- 衛星の資格情報 → 内部の口（`ApiDoc` の全口・`/satellites…` の管理の口・`/api` 付き）→ `Verdict::Forbidden` の 403。ハンドラを呼ばない（4）
- 資格情報なし・API の合言葉・画面のログイン → `/satellite`・`/satellite/`・`/satellite/{*rest}`・`/satellite/v1/me` の全メソッド → 401 `unauthorized` / 403 `not_satellite`。版・道の判定より先（4）
- 道の字面のずらし（`/satellite/../stays`・`..%2F`・`%2e%2e`・`;x`・`//satellite`・`%2F`・大文字）→ 受け口で 404 か、衛星の道に当たらず既存の fallback。内部の口のハンドラへ抜ける形は無い（4）
- 受け口の 404 の本文と読み出しの記録 → 届いた道の文字列を返さず、行の `route` は `MatchedPath`（`/satellite/{*rest}`）（2: access_log.rs `satellite_request`・satellite_api.rs `unmatched`。既存の試験 `st42_version_unlisted_request_leaves_one_row_without_the_path` が rc=0）
- ログ → `warn_unauthorized` は `credential_present` の真偽だけ、`internal_at("satellite_api.me", …)` は SQLSTATE だけ。資格情報の値・衛星の名前は出ない（2: access_log.rs `warn_unauthorized`・lib.rs `internal_at`）
- `Sunset` の見出し → 値は埋め込んだ `versions.json` の日付からだけ作り、求めの値を写さない（2: satellite_api.rs `sunset_header_for`）
- CI → `SATELLITE_BASE` は `env:` で渡し、`run:` の中に式を直に埋めない。新しい送信先・待ち受け・依存（Cargo.toml / lock / package.json）は無い（2: `.github/workflows/ci.yml` の差分・`git diff --stat`）
安全の決め手: 衛星の資格情報で 2xx を得られるのは `/satellite/v1/me` だけで、返すのは自分の識別子・名前と版の一覧だけ（記録の中身を返す口は衛星の道に無く、内部の口はすべて 403）—— 確かさ 4。
  仮の試験（`st42_tests.rs` の末尾に一時的に足して走らせ、元に戻した）で 衛星・資格情報なし・API の合言葉 × 19 の URI ＋ 5 メソッドを `router()` に通した: 衛星の 200 は `/satellite/v1/me`（`/api` 付き・`?x=1` 付きを含む）の `{"satellite":{"id":"dev.example.booklog","name":"読書ログ"},"api_versions":[…]}` だけ、`/stays` `/export` `/attributes` `/satellites` は 403 `forbidden`、資格情報なしの衛星の道はすべて 401 `{"error":"unauthorized"}`。
  あわせて `cargo test -p ashiato-server --lib -- every_route_refuses_satellite st44_routes_api_token_outside_403 st42_` が 30 passed（`every_route_refuses_satellite`・`st44_routes_api_token_outside_403`・`st42_routes_match_both_contracts_health_and_version_catchers` を含む）
見ていない範囲: 本物の待ち受け（tailscale serve・TLS）越しの求め、`crates/server/src/bin/satellite_api.rs` と `tools/check-satellite-contract.sh` の文書の生成（入力はコードが作る契約と木の中のファイルだけで、外から届く値は無いことまでを確かめ、出力の整形は辿っていない）

指摘なし

## /code-review（4d661a3..e6769e3）

見た: Claude Code の組み込みの `/code-review`（5 件）。写しは scripts/code_review_record.py

## R5. The access log records failed satellite requests as successful. The outcome mapping in `satellite_request` sends every status other than 401/403/404/405 to the "ok" branch, and that includes the 500 `internal` that `me_get` returns when its DB lookup fails. Fix: map 5xx (and any other non-2xx) to a non-ok outcome that the CHECK constraint allows, or match only 2xx to "ok" and handle anything else explicitly.
- 成果物: crates/server/src/access_log.rs:193
- 根拠: The `SELECT identifier, name FROM core.satellite` query in `me_get` fails (connection drop) → the handler returns 500 {"error":"internal"} → the access_log row says outcome='ok', status=500. Anyone auditing "who read what" by outcome counts it as a successful read.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 結果 ok・状態 500 の行になることは再現の通り（`access_log::satellite_outcome(500)` は `ok`。新しい試験 `st42_me_handler_failure_is_recorded_as_passed_with_its_status` がこれを固定）だが、誤りではない。結果の列は認可の結果で、ハンドラの成否ではない —— 内部の口の行は middleware がハンドラの前に `ok`・200 で書き（access_log.rs の `Verdict::Pass => ("ok", 200)`）、ハンドラの 500 は結果に出ない。衛星の行はそれより強く、状態の列に実際の 500 が残るので、「何を読めたか」は状態の列で見分けられる。直し方として挙がった「5xx を CHECK が許す非 ok の語に写す」は、許す語が `unauthorized` / `forbidden` と login 系しか無く（migrations/202610241200_satellite_credentials.sql:83）、どれに写しても認可で断ったと偽る。語を足すには移行が要り、D13 が「結果の語は今の CHECK の中から選び、移行を足さない」と決めている。そこで R2 の処置として spec に「ハンドラが 500 を返しても `ok`・500 は状態の列で見分ける」を書き、D13 の反転条件に「5xx を ok と読むのが誤らせると分かったら CHECK に `error` を足す移行を作る」を足した
- 判定: ADDRESSED（re-review 1 @b60dd694c31ef973c5baf9bafbe120e3b703f38c）

## R6. A PR that changes only `docs/satellite-api/versions.json` does not count as a product change. The file is embedded into the server binary with `include_str!`, and it decides which versions are served, the `api_versions` list and the `Sunset` header. But `code()` excludes everything under `docs/`, and the `windows` check in ci.yml also skips `docs/satellite-api/`. Fix: treat `docs/satellite-api/versions.json` as `code` (and in the windows `has` check), or move the file out of `docs/`.
- 成果物: tools/release/changes.sh:7
- 根拠: A PR sets `.versions[0].sunset` (or adds a version) and changes nothing else → `changes.sh code` returns 1 → the release numbering (ST61) and the Windows server-zip run treat it as non-product, yet the shipped server now sends a `Sunset` header and a different `api_versions` list.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D15 仮
- 判定: NOT ADDRESSED（re-review 1 @b60dd694c31ef973c5baf9bafbe120e3b703f38c）: changes.sh と ci.yml の windows 判定は直ったが、tools/release/windows-build-key.sh:17-24 の除外 'docs/*' が versions.json に当たり鍵が変わらない。PR の run は ci.yml package-windows の id: reuse で前の組み立てを引いて package.sh を飛ばすので、install-windows が古い一覧を埋め込んだ zip を試して緑になりうる。:15 のコメントと :490-495 の自己試験・Requirement も合わせる必要がある
- 判定: ADDRESSED（re-review 2 @167ee101f62b4b5ef06fad9aadce234c2432397f）

## R7. The contract for `GET /satellite/v1/me` does not list a 500 response, although the server returns 500 `{"error":"internal"}` on this route. Both the middleware (access-log write failure) and the handler (DB failure) produce it, and the page's refusal table lists `internal` 500. Fix: add `(status = 500, description = ..., body = SatelliteRefusal)` to the `utoipa::path` responses and regenerate the docs.
- 成果物: crates/server/src/satellite_api.rs:196
- 根拠: A satellite author generates a client from openapi.json → a 500 with a JSON body is an undeclared status, so strict generated clients raise a generic or unknown-response error instead of decoding the `SatelliteRefusal` body.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 1 @b60dd694c31ef973c5baf9bafbe120e3b703f38c）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）
- 判定: ADDRESSED（re-review 7 @6dd1369b7e5429184934dc57a6be76a3e1c1a646）

## R8. The satellite contract step fails outright when the base commit cannot be resolved, but the `changes` job handles the same case by running everything. `SATELLITE_BASE` comes from `github.event.before`, which is the all-zero sha after a force-push to main and can also point to a commit that no longer exists. Fix: fall back to the merge-base, or skip the compatibility comparison with a message when the base is not a commit, as `changes` does.
- 成果物: .github/workflows/ci.yml:158
- 根拠: A force-push to main gives `before` = 0000000… (or an unreachable sha) → `changes` prints 'base が引けないので全部走らせる' → `rust` runs → `check-satellite-contract.sh --base 0000…` hits ng '比べる相手を読めない' → CI goes red with no real contract problem.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D10
- 判定: ADDRESSED（re-review 1 @b60dd694c31ef973c5baf9bafbe120e3b703f38c）
- 判定: ADDRESSED（re-review 2 @167ee101f62b4b5ef06fad9aadce234c2432397f）
- 判定: ADDRESSED（re-review 3 @287a1705eca60381f2609bd0e39d4fac6ef9e665）
- 判定: ADDRESSED（re-review 4 @447494a2fdf2c05b1c48870444404a18977e7901）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）

## R9. The compatibility check never looks at `enum` on response fields, so adding or removing a response enum value passes silently. design D9 says to add this rule "when response enums start being used", but nothing detects that moment. Fix: report any `enum` difference on response places as breaking now, or fail when a response `enum` appears, so the rule cannot be forgotten.
- 成果物: tools/check-satellite-contract.sh:260
- 根拠: A later Story changes a response field to `enum: ["a","b"]` and then adds "c" in the same major version → no breaking change and no minor-bump error is reported → a satellite with an exhaustive match breaks.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D9
- 判定: ADDRESSED（re-review 1 @b60dd694c31ef973c5baf9bafbe120e3b703f38c）
- 判定: ADDRESSED（re-review 4 @447494a2fdf2c05b1c48870444404a18977e7901）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）

## settle_review（re-review 1 @b60dd69）: 処置の直しが新しく壊したもの

## R10. main への force-push で before が引けないとき、比べるのは直前の 1 commit（HEAD^）だけになる。それより前の commit に入った壊す変更・版の引き下げ・版を外す変更は比べられずに緑になる（以前は赤で止まった）。出力の 1 行以外に印は残らない。D10 に書いた選択ではある
- 成果物: .github/workflows/ci.yml
- 根拠: .github/workflows/ci.yml:162（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed D10
- 判定: NOT ADDRESSED（re-review 2 @167ee101f62b4b5ef06fad9aadce234c2432397f）: ::warning（.github/workflows/ci.yml:180）で痕跡は残るが、検出の欠けは残る。v* の印が無いと bases は HEAD^ だけ（ci.yml:174-179。この checkout の git tag -l 'v*' は 0 件）で、比べる範囲は直し前と同じ。印があっても、印より後に足して HEAD^ より前に消した口や、1.1→1.0 の引き下げ（印が 1.0）は緑になる。D10 は代償として書いたが、処置は fixed のまま。
- 判定: ADDRESSED（re-review 3 @287a1705eca60381f2609bd0e39d4fac6ef9e665）
- 判定: ADDRESSED（re-review 4 @447494a2fdf2c05b1c48870444404a18977e7901）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）

## settle_review（re-review 3 @287a170）: 処置の直しが新しく壊したもの

## R11. 相手の一覧を作る git の失敗が握りつぶされる。手順は bash -e で pipefail が無く、`{ git rev-parse HEAD^; git log …; } | awk` の終了コードは awk のもの。git log が失敗すると HEAD^ だけと比べて緑、両方失敗すると一覧が空でループが回らず exit 0（直し前は rev-parse の失敗で落ちた）。set -o pipefail と && か別々の代入にする。
- 成果物: .github/workflows/ci.yml
- 根拠: .github/workflows/ci.yml:173（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: fixed D10
- 判定: ADDRESSED（re-review 4 @447494a2fdf2c05b1c48870444404a18977e7901）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）

## R12. 大きい版を正しく外した後は、代わりの経路がいつも赤になる。check_removed は notice を比べる相手の一覧から読む（tools/check-satellite-contract.sh:465-475, :533）ので、履歴にある notice を入れる前の状態（今の versions.json は notice: null）が「notice が無い」で落ちる。今の木では起きない。
- 成果物: .github/workflows/ci.yml
- 根拠: .github/workflows/ci.yml:173（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: fixed D10
- 判定: ADDRESSED（re-review 4 @447494a2fdf2c05b1c48870444404a18977e7901）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）

## R13. 「main が取ったどの状態の口・版とも比べる」は言い過ぎ。一覧は新しい HEAD^ の first-parent の履歴なので、force-push が履歴から落とした状態（口を足した commit の巻き戻しなど）は相手に入らず緑になる。この限界が代償として書かれていない。
- 成果物: openspec/changes/st42-satellite-api-contract/design.md
- 根拠: openspec/changes/st42-satellite-api-contract/design.md:77（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: fixed D10
- 判定: ADDRESSED（re-review 4 @447494a2fdf2c05b1c48870444404a18977e7901）
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）

## final review（4d661a3..4f5c641）

見た: superpowers の code-reviewer（ブランチ全体の review package・Task 1〜8 の ⚠️ と Minor・ledger の Ruling）。手元で `cargo test -p ashiato-server` 全体・`check-satellite-contract.sh --base <merge-base>` / `--base HEAD` / `--self-test`・`check-openapi.sh`・`check-spdx.sh`・fmt・clippy・`check_scenarios.py`・`windows-build-key.sh --self-test` がどれも rc=0。Task 1・2・6 の ⚠️ は解消を確かめた。Task 4 の ⚠️（`SatelliteApiDoc::openapi()` と `contract(&versions, N)` の口の集合）は R14

## R14. `contract(&versions, N)` が口を版で絞らないので、版 2 を足すと版の規則の検査が spec どおりに通らない
- 成果物: crates/server/src/satellite_api.rs / crates/server/src/st42_tests.rs / tools/check-satellite-contract.sh
- 根拠: crates/server/src/satellite_api.rs:267-276 の `contract()` は `SatelliteApiDoc::openapi()` の全体を写して `info.version` を差し替えるだけで、`paths` を `/satellite/v<N>/` に絞らない。版 2 の口を `SatelliteApiDoc` に足すと、`contract 1` にも `contract 2` にも v1 と v2 の両方の口が載る。reviewer が本物の契約に `COMPARE_JQ` を当てて再現: 版 2 を足すと版 1 の側で「小さい版の上げ忘れ: … 口を足す GET /satellite/v2/me」、版 1 を正しく外しても版 2 の側で「壊す変更（口を消す）: GET /satellite/v1/me」。
  spec の Requirement「壊す変更は新しい大きい版として出し、前の版の口・契約…を残して並べて動かす」と Scenario「新しい大きい版を足し、前の版を残せば検査は通る」が、本物の bin の出力では満たされない。自己試験の `add_v2`（tools/check-satellite-contract.sh:1030 付近）は v1 の材料の道を `/v2/` に書き換えた「その版の口だけの契約」を手で作るので、bin が出さない形で試していて捕まえない。crates/server/src/st42_tests.rs:859 付近の `starts_with(&prefix)` の絞り込みも同じ形を隠している（Task 4 の F1）。今の木は版 1 だけなので、今壊れているものは無い
- kind: technical
- 提案: `contract()` で `paths` を `/satellite/v{major}/` で始まるものだけに絞る（版 1 の写しは変わらない）。`st42_tests.rs` は絞り込みをやめて「契約の全部の口が prefix で始まる」を assert する。経路の試験（`st42_routes_match_both_contracts_…`）は版ごとの契約の和を見る形にする。自己試験の v2 の材料は、全部の口を持つ文書から版で絞る本物の形を通す
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）
- 判定: ADDRESSED（re-review 7 @6dd1369b7e5429184934dc57a6be76a3e1c1a646）

## R15. `changes.sh code` の意味が変わったのに、tasks.md の Global Constraints と design D10 が「意味を変えない」のまま
- 成果物: openspec/changes/st42-satellite-api-contract/tasks.md / openspec/changes/st42-satellite-api-contract/design.md
- 根拠: openspec/changes/st42-satellite-api-contract/tasks.md:22 は「`tools/release/changes.sh code` の意味を変えない（ST61 が番号を付ける判定に使う。D10）」。R6 の処置（D15 仮）で tools/release/changes.sh:7-14 が `docs/satellite-api/versions.json` を code に数えるようになった。直しの中身は妥当だが、文書とコードが食い違ったまま残る。ST61 は code を版の番号付けに使うので、「版の一覧だけの PR でも製品の版が進む」ことが下流に伝わらない
- kind: technical
- 提案: D10（か D15）に「`docs/satellite-api/versions.json` だけの変更も code に数える（ST61 の番号付けも進む）」を書き、tasks.md の制約の文を合わせる
- 処置: fixed D10
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）

## R16. 版の一覧で同じ大きい版が 2 回あっても、どこも断らない
- 成果物: crates/server/src/satellite_api.rs / tools/check-satellite-contract.sh
- 根拠: crates/server/src/satellite_api.rs:46 の `ApiVersions::parse` は形しか見ず、`of_path` と `contract` は先頭の項目を使う。tools/check-satellite-contract.sh:56-59 の `listed_versions` は同じ版を 2 回回す。`versions.json` に `major: 1` が 2 項目あると、`api_versions` に 2 行出て、片方の `sunset` が効かない（Task 1 の F2 が残っている）
- kind: technical
- 提案: `ApiVersions::parse` で大きい版の重なりを断り（試験 1 本）、台本の `listed_versions` でも重なりを ng にする
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）
- 判定: ADDRESSED（re-review 7 @6dd1369b7e5429184934dc57a6be76a3e1c1a646）

## R17. 版のページの作り直しのコマンドが文字どおり `page <大きい版>` で出る
- 成果物: crates/server/src/bin/satellite_api.rs / docs/satellite-api/v1/README.md
- 根拠: crates/server/src/bin/satellite_api.rs:106 が `generated_note("page <大きい版>")` で、書き出した docs/satellite-api/v1/README.md:3 にもそのまま出る。読み手はそのままでは走らせられない（Task 5 の F3 が残っている）
- kind: technical
- 提案: 契約の大きい版から `format!("page {major}")` を組み、写しを作り直す
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）

## R18. CI の比べる相手の式が `changes` の job と `rust` の step に書き写されている
- 成果物: .github/workflows/ci.yml
- 根拠: .github/workflows/ci.yml:36 と :183 に `github.event.pull_request.base.sha || github.event.before` が 2 回ある。片方だけ直すと、出し分けと衛星の検査が別の相手を見る（Task 8 の F1 が残っている）
- kind: technical
- 提案: `changes` の job が出力 `base` を出し、`rust` の job は `needs.changes.outputs.base` を受け取る
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 5 @9d1842b818c9a78ff34ffb58f3e72de7864341f7）

## final review（4d661a3..26250e7）

見た: superpowers の code-reviewer（2 回目。ブランチ全体の review package・重点は R14〜R18 の直し 4f5c641..26250e7・Task 1〜8 の findings の Minor と ⚠️・ledger の Ruling）。reviewer の手元で `cargo test -p ashiato-server` 全体（lib 2028 passed・失敗 0）・`cargo test -p ashiato-server st42`・`check-satellite-contract.sh --self-test` / `--base 4d661a3` / `--base HEAD` がどれも rc=0。R14〜R18 の直しが新しく壊したものは無い。Critical・Important は無く、残るのは今の木（版 1 だけ）では起きない Minor の 3 件。Task 8 の ⚠️（Actions の上で `changes` の出力 `base` が `rust` に渡るか）は PR の最初の CI で確かめる。shellcheck は手元に無く未実施（Task 7 の F3）

## R19. 版で絞るのが `paths` だけで、`components.schemas` は全部の版の契約に載る
- 成果物: crates/server/src/satellite_api.rs / crates/server/src/bin/satellite_api.rs
- 根拠: crates/server/src/satellite_api.rs:289 付近の `only_major` は `paths` を `/satellite/v<N>/` に絞るが `components` は写したまま。crates/server/src/bin/satellite_api.rs:135 付近の版のページも `components.schemas` を全部並べる。版 2 の型（例: `MeV2`）を `SatelliteApiDoc` に足すと、版 1 の `openapi.json` とページにその型が出て、版 1 の公開物が変わるのに版は 1.0 のまま。互換の検査（COMPARE_JQ）は口から `$ref` を辿るので誤らない。今の木は版 1 だけなので起きない
- kind: technical
- 提案: 残した口から辿れる schema だけを残す（か、共有の部品が全部の版の契約に載ることを design に書く）。版 2 を足す Story で扱ってもよい
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）
- 判定: ADDRESSED（re-review 7 @6dd1369b7e5429184934dc57a6be76a3e1c1a646）

## R20. 大きい版の重なりを断るのが `ApiVersions::parse` を通る道だけ
- 成果物: crates/server/src/satellite_api.rs
- 根拠: crates/server/src/satellite_api.rs:39-56 の `ApiVersions` は `pub versions` と `Deserialize` を外に出すので、`serde_json::from_str::<ApiVersions>` や直の組み立て（試験の `App::with_satellite_versions` に渡す一覧など）は R16 の重なりの検査を通らない
- kind: technical
- 提案: `#[serde(try_from = ...)]` で検査を型に寄せるか、欄を非公開にして `parse` だけを入口にする
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）
- 判定: ADDRESSED（re-review 7 @6dd1369b7e5429184934dc57a6be76a3e1c1a646）

## R21. Task 7 の Ruling 3 と台本の注記の理由が R14 の後は古い
- 成果物: tools/check-satellite-contract.sh / .superpowers/sdd/st42-task-7/progress.md
- 根拠: .superpowers/sdd/st42-task-7/progress.md:3 の Ruling「契約の元は 1 つの `SatelliteApiDoc` なので、どれかに `/satellite/v<N>/` が残れば経路は残っている」と tools/check-satellite-contract.sh:531-534 の注記は、契約が全部の口を持っていた前提。R14 の後は版ごとの契約に他の版の口が載らないので、`check_removed` の「サーバの経路に無い」は一覧に載った版の口が空になった場合だけを捕まえ、一覧から外した版の経路が残っていないことを保証するのは Rust の `st42_routes_match_both_contracts_…` になった。判定は正しく動く。Ruling の行は PR 本文に写るので、古い理由がそのまま読み手に出る
- kind: technical
- 提案: 注記と Ruling の理由を今の形（外した版の経路の残りは Rust の経路の試験が見る）に書き直す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 6 @2ec7b1afeb1da703f7b47c2cfd8bbaa9574d2245）

## settle_review（re-review 6 @2ec7b1a）: 処置の直しが新しく壊したもの

## R22. `reachable_schemas` の起点は `paths` の中の `#/components/schemas/` への `$ref` だけで、`components.responses` など型以外の部品を経由する参照は辿らない。後の Story が口の応答を共有の部品（`$ref: #/components/responses/…`）にすると、その部品だけが指す型が落ち、契約に先の無い `$ref` が残る。今の契約の `components` は `schemas` と `securitySchemes` だけなので、今は起きない。
- 成果物: crates/server/src/satellite_api.rs
- 根拠: crates/server/src/satellite_api.rs:329（re-review 6 の New Breakage。Minor）
- kind: technical
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 7 @6dd1369b7e5429184934dc57a6be76a3e1c1a646）
