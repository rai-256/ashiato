# ST27 実装タスク — AI の衛星（外部 AI・ローカル AI が使う MCP のプログラム）と、成功条件 2 の判定の (a)

読む順: `deep.md`（Q1〜Q4）→ `defaults.md`（C1〜C15）→ このファイル → `specs/ai-access/spec.md` → `specs/satellite-platform/spec.md` → `specs/data-sensitivity/spec.md` → `design.md` → `premises.md` → `docs/stories/ST27.md` → `CLAUDE.md`。

**前提**: requires の ST45 は archive 済みで main にある（`satellite_read.rs`・台帳・`GET /satellite/v1/records`）。CH38（`stay-places`・`place-periods`）と CH48（AI の資格情報で衛星向けの API を読む）も main にある。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、テストを走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: …`）、bash は `#` か echo。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change で新しく印を置く Scenario は 68 本**: `ai-access` の ADDED 65 本と、`satellite-platform` の MODIFIED で足した 3 本（`AI の資格情報で、自分が誰かを確かめるエンドポイントを読める`・`AI の資格情報で、導いた結果のエンドポイントを読める`・`AI の資格情報で導いた結果を読むと、台帳にエンドポイントごとの行が残る`）。全部このファイルのどこかの Task が名指しする。
  `satellite-platform` と `data-sensitivity` の MODIFIED で注記だけを直した要求の Scenario は、既存のテストが印を持っている。**名前を変えない・印を消さない**
- **深掘りの答え（第 1 回は推奨で先に書いた。本人の答えで推奨と違えば仕様が先に直る）**: Q1 PC で動く MCP のプログラムを作る / Q2 Claude Desktop（本体と同じ自宅 PC）/ Q3 最初の承認のまま渡す（8 種類）/ Q4 本人の設定に任せる（推奨の B と違う A。外部 AI とローカル AI のどちらとして読むかは、設定した資格情報が `me` で返す識別子だけで決まる。役を指定する引数 `--as` は作らない）。
  聞かない既定: C1〜C15（design の対応表）。仮: D2・D3・D4・D6・D7・D8・D9・D10・D11・D13（反転条件は design）
- **本体（`crates/server`）に AI の問い合わせの API を足さない。** 足すのは内部の API `GET /question-set` だけ。衛星向けの API・契約（`docs/satellite-api/v1/openapi.json`・版 1.3）・最初の承認・移行は変えない
- **AI の衛星（`crates/ai-satellite`）は `ashiato-server` に依存しない**（dev-dependencies も含めて。試験は衛星向けの API と同じ形で応答する試験用のサーバを crate の中で `std::net::TcpListener` で立てる）。本物の本体を要る Scenario は Task 9 の縦串のスクリプトが持つ
- **AI の衛星が本体へ出すリクエストは `/satellite/v1/me`・`records`・`stay-places`・`place-periods` だけ**。`PUT /satellite/v1/declaration` を呼ばない（D12）
- **資格情報の値・記録の中身・場所の名前・まとめた値・採点の答えの文を、標準エラー・`calls.jsonl`・`tracing` のログに出さない**（テストの値も偽の値だけ。`sat_TESTVALUE_…`）
- **`unsafe` を許すファイルを増やさない。** Windows の資格情報マネージャは `crates/winsvc/src/credential.rs` の境界だけを通す（`tools/check-unsafe-scope.sh`）
- **依存を増やさない**: MCP の部品（SDK）を足さない（D4（仮））。HTTP は `ureq` 3（`crates/collector-windows` と同じ機能の組）、JSON は `serde_json`、時刻は `chrono`。npm の依存も足さない
- **公開の配布物（`tools/release`）とインストーラ（`crates/installer`）を触らない**（D2（仮））
- **名前は統一する**: crate `crates/ai-satellite`（パッケージ `ashiato-ai-satellite`・バイナリ `ashiato-ai`）、サブコマンド `serve`・`credential set`・`credential clear`、引数 `--server`・`--credential-name`（既定 `default`）・`--config-dir`・`--state-dir`、
  資格情報の名前 `ashiato-ai/<名前>`（Windows でないときのファイルは `<名前>.credential`）、手元のファイル `calls.jsonl`・`ratings.jsonl`、
  ツール `whoami`・`read_records`・`stay_places`・`place_periods`・`place_time`・`phone_app_time`・`pc_app_time`・`site_visits`・`day`・`record_rating`、プロンプト `QS-1`〜`QS-10`、応答の欄 `as`（`external`・`local`）・`next_page`、
  本体の内部の API `GET /question-set`（本文 `window_days`・`questions`・`id`・`kinds`・`kind`・`collected`・`approved`・`external_ai`・`local_ai`・`complete`）、モジュール `crates/server/src/question_set.rs`、スクリプト `tools/question-set.sh`、
  テストの接頭辞 `st27_`（Rust。AI の衛星は `crates/ai-satellite/src/` の `#[cfg(test)]`、本体は `crates/server/src/st27_*_tests.rs`）
- **壊してはいけないもの**（`docs/stories/ST27.md`）: ST45 の読み出しの門（承認されていない種類と「出さない」の印の付いた記録が AI の衛星に渡らないこと・読んだ記録が台帳に残ること）/ 衛星向けの契約 v1 / 本体に AI の問い合わせの API（MCP など）が無いこと（`satellite-platform` の CH48 の Scenario がそのまま通る）
- **AI の衛星を起こす試験は、Task 3 から全部、一時フォルダの `--config-dir` と `--state-dir` で起こす**（Task 6 で手元のログを足しても、本人の設定と状態のフォルダに書かない・落ちない）
- **長いコマンドは `scripts/quiet-run`**（cargo test・smoke）。直している途中は `-p <crate> st27_<接頭辞>` に絞って走らせ、通ったら最後に Task 11 の全体を走らせる

## Task 1: 資格情報マネージャの境界を、名前を受け取る形に広げる（D3（仮））

- [x] 1.1 `crates/winsvc/src/credential.rs` に、名前（target）を受け取る `write_generic(target, value)`・`read_generic(target) -> Result<Option<String>, String>`・`delete_generic(target)` を足し、`write_offsite_key`・`read_offsite_key` はそれを `"ashiato/offsite-key"` で呼ぶ形にする（拠点外の鍵の振る舞いは変えない）。`delete_generic` は項目が無いとき `Ok(())`。
  Windows でだけ走る試験（`#[cfg(windows)]`。名前は `st27_cred_` で始める）: 試験だけの名前（`ashiato-ai/test-<乱数>`）で書く → 読む → 消す → 読むと `None`。CI の Windows の job で走る（Task 10）。
  検証: `./tools/check-winsvc-credential.sh` rc=0（`st27_cred_` は Linux では走らない。走るのは CI の Windows の job（Task 10））/
  `cargo clippy -p ashiato-winsvc --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 /
  `tools/check-unsafe-scope.sh` rc=0

  （訂正 2026-12-22: 検証の入口を「bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-winsvc && test "$(grep -c "fn st27_cred_" crates/winsvc/src/credential.rs)" -ge 1'」から上の入口に。受け入れ条件は変えない。理由: winsvc crate は lib.rs 全体が cfg(windows) のため Linux の本文コマンドでは Windows 限定試験が 0 本になり、verify-run が FAIL と判定する。台本は Windows では実行し、Linux では同じ Windows test binary を compile-only で確認する。 実証: evidence.jsonl 2026-12-22T10:11:08+00:00 FAIL。承認: machine: evidence.jsonl 2026-12-22T10:11:25+00:00 PASS。記録: plan-corrections.md）
  （訂正 2026-12-23: 検証の入口を「./tools/check-winsvc-credential-test.sh」から上の入口に。受け入れ条件は変えない。理由: 旧い台本は Linux では組み立てだけで、資格情報を消す処理を壊しても落ちなかった（correction-review.md 1.1・review/code.md R26）。Linux では成功にしない形に直し、同じ credential.rs を OS の口の代わりの上で走らせて書く・読む・消すを見る台本に替える。本物の資格情報マネージャでの実行は CI の Windows の job（10.1） 実証: evidence.jsonl 2026-12-23T04:17:28+00:00 FAIL。承認: machine: evidence.jsonl 2026-12-23T04:18:10+00:00 PASS。記録: plan-corrections.md）
## Task 2: AI の衛星の crate・コマンド・資格情報の置き場・接続先の検査（D2（仮）・D3（仮）・D15）

- [x] 2.1 `crates/ai-satellite` を workspace に足す（`Cargo.toml` の `members`。許諾と lint は workspace を継ぐ。ファイルの先頭に SPDX の見出し）。依存は `anyhow`・`serde`・`serde_json`・`chrono`・`ureq`（collector-windows と同じ機能の組）と、`cfg(windows)` で `ashiato-winsvc`。`ashiato-server` に依存しない（dev-dependencies も）。
  コマンド: `ashiato-ai credential set [--credential-name <名前>] [--config-dir <dir>]`（標準入力の 1 行を読み、前後の空白を除いて入れる。端末なら入力を出さない）・`ashiato-ai credential clear [--credential-name <名前>] [--config-dir <dir>]`・`ashiato-ai serve --server <url> [--credential-name <名前>] [--config-dir <dir>] [--state-dir <dir>]`。`<名前>` は英小文字・数字・`-` の 1〜32 文字（既定 `default`）で、ほかは保管場所に触れずに 0 でない終了コード。知らない引数（`--as` も）は 0 でない終了コード。
  資格情報の置き場: Windows は Task 1 の境界（`ashiato-ai/<名前>`）、ほかは `--config-dir`（既定 `$XDG_CONFIG_HOME` か `~/.config` の `ashiato-ai`）の `<名前>.credential` を `0600` で書き、読むときに `0600` より広ければ読まずに止まる。`serve` は環境変数と引数から資格情報を読まない。
  接続先の検査（D15）: loopback（`127.0.0.1`・`::1`・`localhost`）の `http:` と `https:` だけを受ける。`serve` は検査と資格情報の読みが通るまで、どこにもリクエストを出さない。
  テスト（名前は `st27_cli_` で始める。`#[cfg(test)]` か、実行ファイルを `env!("CARGO_BIN_EXE_ashiato-ai")` で起こす `crates/ai-satellite/tests/st27_cli.rs`）:
  Scenario `AI の衛星のプログラムは本体のサーバのコードに依存しない`（`cargo metadata --format-version 1` で `ashiato-ai-satellite` の依存を全部辿り、`ashiato-server` が無い）・`資格情報を入れるコマンドは値を出さない`・`名前を付ければ、別の資格情報を別の置き場に入れられる`・`入れた資格情報を消せる`・`使えない名前は断る`・`役を指定する引数は受け付けない`・`引数や環境変数で渡した資格情報は使わない`・`持ち主のほかも読めるファイルの資格情報は読まない`・`平文の接続先では AI の衛星が起動しない`・`loopback への平文と https の接続先は受け付ける`（collector-windows の `base_url_cleartext_*` と同じ組の例も足す）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_cli_ && test "$(cargo test -p ashiato-ai-satellite st27_cli_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 /
  `cargo clippy -p ashiato-ai-satellite --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 /
  `tools/check-licenses.sh` rc=0 / `tools/check-spdx.sh` rc=0

## Task 3: MCP のやり取りと、起動時に資格情報から役を読む（D1・D4（仮）・D5）

- [x] 3.1 `serve` の中身: 改行区切りの JSON-RPC 2.0 を標準入力から読み、標準出力へ返す（標準出力には JSON-RPC のほかを書かない。理由は標準エラーへ）。`initialize`（相手の `protocolVersion` が `2025-06-18` か `2025-03-26` ならそれを、ほかなら `2025-06-18` を返す。`capabilities` は `tools` と `prompts`）・`notifications/initialized`・`ping`・`tools/list`・`tools/call`・`prompts/list`・`prompts/get` を受け、知らないメソッドは JSON-RPC の `-32601`。ツールの失敗は `tools/call` の結果の `isError: true` と日本語の理由で返す。
  起動時の確かめ（D5）: 接続先の検査 → 資格情報の読み → `GET /satellite/v1/me`。`satellite.id` が `ashiato.ai-external` なら外部 AI、`ashiato.ai-local` ならローカル AI として動き、役をプロセスの中に持つ（起動の引数で役を受けない。役と資格情報の一致は確かめない）。どちらでもなければ、`me` の名前を使った理由（「この資格情報は <名前> のもので、AI の衛星では使えない」）を標準エラーに出し、終了コード 2 で止まる。401 は「資格情報が認められない」、届かないときは「本体に届かない」で、どちらも終了コード 2。動いている途中の 401 は、そのツールと以後のツールをエラーにし、本体にリクエストを出さない。
  HTTP の係は collector-windows の `tls::agent_builder` と同じ作り方（OS の根の検証）。
  試験用のサーバ（衛星向けの API と同じ形で、試験が決めた応答を返し、受けたリクエストの URL パスとヘッダーを控える）を crate の中の試験の部品として置く（`std::net::TcpListener`）。ツールの試験はこの部品を Task 4〜6 でも使う。
  テスト（`st27_mcp_` で始める）: `initialize` → `tools/list` の往復 / 知らないメソッド / `me` の識別子の 3 つの場合（外部 AI は `as: external` で動く、ローカル AI は `as: local` で動く、読書ログは止まって `me` のほかを求めない）/ 401 と届かないとき / 標準出力に JSON-RPC のほかが出ない /
  Scenario `AI の衛星はネットワークで待ち受けない`（Linux で `/proc/<pid>/net/tcp`・`tcp6` の待ち受け（state `0A`）のうち、そのプロセスの fd が指す socket の inode を数える）・`動いている途中で資格情報が取り消されると、以後のツールはエラーになる`（この時点ではツールは `whoami` だけなので、`me` に 2 回目から 401 を返すサーバで確かめ、Task 4 で `read_records` と `place_periods` に広げる）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_mcp_ && test "$(cargo test -p ashiato-ai-satellite st27_mcp_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` rc=0

## Task 4: 衛星向けの API を写すツールと、期間・応答の上限（D6（仮）・D7）

- [x] 4.1 ツール `whoami`・`read_records`（`kind`・`from`・`to`・`next_page`）・`stay_places`（`from`・`to`・`next_page`）・`place_periods` を `tools/list` に出し、`tools/call` で動かす。期間はオフセットつきの RFC 3339 か日本時間の `YYYY-MM-DD`（その日の 0 時から次の日の 0 時）。
  上限（D6（仮））を本体へリクエストを出す前に当て、越えたら上限の日数を書いたエラー。本体の 1,000 件のページから AI へ 200 件ずつ返す。続きのトークンは引数・本体のページの `cursor`・最後に返した記録の位置（出来事の時刻と識別子）・何件目からだけを持ち、記録を呼び出しをまたいで持たない。続きを渡されたら本体へそのページを出し直し、最後に返した記録より後から返す（D7。続きのトークンは 16 個まで、古いものから捨てる）。導いた結果も使い回さない（D7）。
  本体の 403 `not_approved` は「<種類> は、この AI に承認されていない」（導いた結果は「材料の種類（stay・place）のどれかが、この AI に承認されていない」）にし、件数を返さない。応答の全部に `as` を入れる。
  テスト（`st27_tools_` で始める。試験用のサーバの上で）: Scenario `記録を読むツールは、承認された種類の記録を返す`・`承認されていない種類は、件数なしで断られる`・`量の多い種類で 7 日を越える期間は、本体にリクエストを出さずに断る`・`量の少ない種類は 366 日まで読める`・`古い続きのトークンはエラーになる`・`日本時間の日で渡した期間は、その日の 0 時から次の日の 0 時になる`・`導いた結果のツールは、本体の結果をそのまま返す`・`whoami は動いている役と衛星の名前を返す` /
  1,450 件を 2 ページで返すサーバで、200 件ずつ 8 回で全部が重ならずに返り、続きのたびにサーバがリクエストを受ける / Scenario `承認を取り消した後の続きは、記録を返さない` / 続きの間にサーバが記録を 1 件減らしても、残りが重ならず抜けずに返る / 途中の 401 の試験（Task 3）を `read_records` → `place_periods` に広げる
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_tools_ && test "$(cargo test -p ashiato-ai-satellite st27_tools_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` rc=0

## Task 5: まとめて渡すツール（D6（仮）・D8（仮））

- [x] 5.1 ツール `place_time`・`phone_app_time`・`pc_app_time`・`site_visits`・`day` を足す（材料・上限・数え方は spec の「まとめて渡すツールで、長い期間を小さく渡す」と design D6（仮）の表、期間の広げ方は D8（仮））。まとめた行は長い順（同じなら名前の順）、200 行を越えたら上位 200 行と残りがあること。材料の種類のうち `not_approved` が返ったものは応答に「承認されていない」と書き、残りでまとめる。`location` は読まない。
  滞在は `logical_source` が `s01-stay` のものだけを数える。閲覧履歴は URL と出来事の時刻が同じ行を 1 回に数える。携帯のアプリは `c01-app-usage-rollup` だけを数える。ウィンドウの区間は `foreground`・`idle`・`powered-off`・`excluded` で切り、`clock-skew` で切らない。
  ウィンドウの記録と閲覧履歴の記録の欄は `crates/collector-windows` の送る形（`contract.rs`・`history/contract.rs`）、携帯のアプリの利用とその 1 日ごとのまとめの欄は `collector-android` の送る形から読み、試験用のサーバはその形の記録を返す（本物の本体の記録の形での確かめは Task 9）。
  テスト（`st27_sum_` で始める。試験用のサーバの上で）: Scenario `場所ごとの時間は、タイムラインの訪問を数えない`・`24 時間を越えて前から続く滞在も、期間に重なる部分を数える`・`1 日の様子は、前の日から続く滞在も持つ`・`まとめた行が 200 を越えると、上位 200 行と残りがあることを返す`・`場所ごとの時間は、前の日から続く滞在の重なる部分も数える`・`携帯のアプリの時間は 1 日ごとのまとめから数え、1 回ごとの利用の記録を二重に数えない`・`PC のアプリの時間は、次の前景か離席の記録までを数える`・`時計のずれの記録は、前景の区間を切らない`・`前景の 1 区間は 60 分で切る`・`サイトごとの訪問の回数を数える`・`同じ訪問の重複の行は 1 回に数え、前置きの違うホスト名は分ける`・`1 日の様子は、承認されていない種類を承認されていないと書く`・`まとめるツールは位置の記録を読まない`・`PC と携帯のアプリの時間とサイトは 31 日を越える期間を断る` /
  `place_time` の `stay` と `stay-places` のリクエストの `from` が 7 日前になる
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_sum_ && test "$(cargo test -p ashiato-ai-satellite st27_sum_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` rc=0

## Task 6: 手元のログ・10 問のプロンプト・採点と、全ツールを通す試験（D9・D10）

- [x] 6.1 手元のログ `calls.jsonl`（D9の置き場と欄）を、ツールの結果を AI に返す前に追記で 1 行書いて flush する。書けなければツールのエラーで記録を返さない。`record_rating` の行は `question` と `score` だけ。続きの呼び出しの行は、元の呼び出しの引数と何件目から（`offset`）も持つ（D9）。手元のフォルダは D10 の置き場（Windows は `%USERPROFILE%\ashiato-ai\`）で、`serve` は起動時にその絶対パスを標準エラーに 1 行出す。
  プロンプト `QS-1`〜`QS-10` を `prompts/list`・`prompts/get` で出す（文は要件の表を定数で持つ）。ツール `record_rating`（`question`・`answer`・`score`）は `ratings.jsonl` に `at`・`as`・`satellite`・`question`・`answer`・`score` を 1 行足す。説明に「本人が点を言ったときだけ呼ぶ。点を AI が付けない」。範囲外は書かずにエラー。
  テスト（`st27_local_` で始める）: Scenario `ツールを呼ぶと、中身なしの 1 行がログに足される`・`ログに書けないときは、記録を返さない`・`採点のツールの答えの文はログに残らない`・`10 問がプロンプトとして一字一句そのまま出る`（`docs/requirements.md` の「成功条件 2 の質問セット」の表を読んで比べる）・`採点を手元のファイルに 1 行残す`・`採点のツールの説明は、本人が点を言ったときだけ呼ぶと書く`・`範囲の外の点と知らない問いは断る`・`読んだ記録の中身を手元のファイルに書かない` /
  全 10 個のツールを 1 回ずつ呼ぶ試験: Scenario `ツールを呼んでも、衛星向けの API のほかへリクエストを出さない`・`どのリクエストにも設定した資格情報を付ける`・`どのツールの応答も、動いている役を持つ` /
  2 回呼ぶとログが 2 行で、1 行目が書き換わらない
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_local_ && test "$(cargo test -p ashiato-ai-satellite st27_local_ -- --list 2>/dev/null | grep -c ": test$")" -ge 12'` rc=0

## Task 7: 本体の内部の API `GET /question-set`（D11（仮））

- [x] 7.1 `crates/server/src/question_set.rs` に 10 問と要る種類の表（spec の表）を定数で持ち、`GET /question-set` を router に足す（画面のログインの印だけで通る。印が無ければ 401、衛星の資格情報と API キーは 403。どちらもほかの内部の読み出しと同じ本文・同じ層の扱い。読み出しの記録に 1 リクエスト 1 行）。
  種類ごとの `collected` は、その種類に今属する論理ソースの記録で、消していないもの・出来事の時刻が `now() - 365 日` 以上のものの `EXISTS`。`approved` は「外部 AI」「ローカル AI」の取り消していない読む承認の行の有無。件数・時刻を本文に持たせない。`src/bin/openapi.rs` で `docs/openapi.json` を作り直す（衛星向けの契約は変えない）。
  テスト（`crates/server/src/st27_question_set_tests.rs`。名前は `st27_question_set_` で始める）: Scenario `記録のある種類と無い種類で、問いごとに揃っているかが返る`・`365 日より前の記録と消した記録は、揃っているに数えない`・`AI ごとの承認が種類ごとに返る`・`本文に件数と時刻を持たない`・`衛星の資格情報では、揃っているかのエンドポイントは通らない`・`ログインの印の無いリクエストと API キーでは、揃っているかのエンドポイントは通らない`・`揃っているかのエンドポイントを読むと、読み出しの記録に残る` /
  表の 10 問の要る種類が spec の表と一致する / 種類を選び直した論理ソースは選び直した後の種類で数える / 本人が承認を取り消すと `approved` が偽になる
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st27_question_set_ && test "$(cargo test -p ashiato-server st27_question_set_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 /
  `scripts/quiet-run openapi -- tools/check-openapi.sh` rc=0 /
  `scripts/quiet-run contract -- tools/check-satellite-contract.sh` rc=0

## Task 8: AI の資格情報で `GET /satellite/v1/me` と導いた結果のエンドポイントを読む試験（D14）

- [x] 8.1 `crates/server/src/st27_ai_reads_tests.rs`（名前は `st27_ai_reads_` で始める）に Scenario `AI の資格情報で、自分が誰かを確かめるエンドポイントを読める`・`AI の資格情報で、導いた結果のエンドポイントを読める`・`AI の資格情報で導いた結果を読むと、台帳にエンドポイントごとの行が残る` を置く（材料は CH38 の試験の作り方に揃える。台帳の行はエンドポイントの列で見る）。
  あわせて、AI の資格情報で `GET /question-set` が 403 になることを確かめる（印なし）。CH48 の試験（`ch48_`）が今のまま通ること
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st27_ai_reads_ && test "$(cargo test -p ashiato-server st27_ai_reads_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch48_ && test "$(cargo test -p ashiato-server ch48_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` rc=0

## Task 9: 縦串 —— 本物の本体と `ashiato-ai` と `tools/question-set.sh`（D5・D6（仮）・D7・D11（仮））

- [x] 9.1 `tools/question-set.sh` を置く（ログインして `GET /question-set` を読み、表にする。パスワードは端末なら入力を出さずに、パイプなら標準入力の 1 行を読み、引数と環境変数からは読まない。ログインの本文は `jq -Rnc '{password: input}'` に標準入力で渡し、パスワードを子プロセスの引数にも環境変数にも載せない（`tools/web-login.sh` の `login` は `WEB_PASSWORD` と `jq --arg` を使うので呼ばない）。接続先は `--server`（無ければ `.env` のサーバの接続先））。要る道具は bash・curl・jq。
  `tools/smoke.d/<作成時刻>_st27-ai-satellite.sh` を新しく置く（`tools/smoke.sh` の本体に書き足さない）。`cargo build -p ashiato-ai-satellite` の `ashiato-ai` を使い、資格情報は `--config-dir`、手元のログは `--state-dir` の一時フォルダ。
  画面のログインで「外部 AI」「ローカル AI」と衛星「読書ログ」の資格情報を発行し、`ashiato-ai serve` に JSON-RPC の行を標準入力で渡して、出力と終了コードと本体の台帳を見る。
  Scenario（`#` の印）: `ローカル AI の資格情報を設定すると、ローカル AI として読む`・`外部 AI の資格情報を設定すると、外部 AI として読む`・`名前を指定すると、その名前の資格情報で読む`・`AI でない衛星の資格情報では動かない`・`取り消した資格情報では動かない`・`200 件を越える分は続きのトークンで返し、続きのたびに本体へ聞き直す`・`揃っているかを表にして出す` /
  本物の記録の形での確かめ（印なし）: 取り込みの API に収集アプリと同じ形（`c02-window` の前景と離席・`c02-browser-history`・`c01-app-usage-rollup`・主観）で記録を入れ、登録した場所と滞在を作ってから、10 個のツールを 1 回ずつ「ローカル AI」として呼び、`pc_app_time` のアプリの名前と分・`site_visits` のホスト名・`phone_app_time` のアプリの名前・`place_time` の場所の名前・`day` の主観の本文が、入れた値どおりに返ることを見る
  検証: `scripts/quiet-run smoke -- tools/smoke.sh` rc=0 /
  `tools/check-shared-appends.sh` rc=0

## Task 10: CI の Windows の job で、資格情報マネージャと AI の衛星の単体を走らせる（D3（仮））

- [x] 10.1 `.github/workflows/ci.yml` の `collector-windows-runtime` の job に `cargo test -p ashiato-winsvc --lib st27_cred_` と `cargo test -p ashiato-ai-satellite`（走った本数が 1 以上であることも確かめる。既存の step の書き方に揃える）を足し、`collector-windows` の job の Windows 向けのクロスの clippy に `-p ashiato-ai-satellite` を足す。job を走らせる旗（`windows`）の対象のパスに `crates/ai-satellite/**` と `crates/winsvc/**` を入れる。
  検証: `tools/check-ci-ai-satellite.py` rc=0 /
  `cargo clippy -p ashiato-ai-satellite -p ashiato-winsvc --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0

  （訂正 2026-12-23: 検証の入口を「bash -c 'grep -q "cargo test -p ashiato-winsvc --lib st27_cred_" .github/workflows/ci.yml && grep -q "cargo test -p ashiato-ai-satellite" .github/workflows/ci.yml && grep -q "ashiato-ai-satellite.*x86_64-pc-windows-gnu\|x86_64-pc-windows-gnu.*ashiato-ai-satellite" .github/workflows/ci.yml && grep -q "crates/ai-satellite" .github/workflows/ci.yml'」から上の入口に。受け入れ条件は変えない。理由: 静的な CI 配線検査なのに、コマンド文字列中の cargo test を共通の実行本数判定が誤検出して rc=0 を FAIL にするため、同じ4条件をリポジトリ内の検査台本へ移す 実証: evidence.jsonl 2026-12-22T17:51:00+00:00 FAIL。承認: machine: evidence.jsonl 2026-12-22T17:51:15+00:00 PASS。記録: plan-corrections.md）
  （訂正 2026-12-23: 検証の入口を「tools/check-st27-task-10.sh」から上の入口に。受け入れ条件は変えない。理由: 旧い台本は ci.yml の run の塊と旗の書き方を読めず必ず落ちる（review/code.md R25・R37）。job ごとに run の行を読み、旗の正規表現を 2 つの crate のパスに当てる台本に替える 実証: evidence.jsonl 2026-12-23T04:17:48+00:00 FAIL。承認: machine: evidence.jsonl 2026-12-23T04:18:24+00:00 PASS。記録: plan-corrections.md）
## Task 11: 全体

- [x] 11.1 `cargo fmt --all -- --check`・`cargo clippy --workspace --all-targets -- -D warnings`・`cargo test --workspace`・契約と境界と許諾と SPDX の検査・Scenario の突き合わせ・縦串
  検証: `tools/check-workspace.sh` rc=0 /
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_ && scripts/quiet-run ct -- cargo test -p ashiato-server st27_'` rc=0 /
  `bash -c 'tools/check-openapi.sh && tools/check-satellite-contract.sh && tools/check-satellite-boundary.sh && tools/check-unsafe-scope.sh && tools/check-log-private.sh && tools/check-secrets.sh && tools/check-licenses.sh && tools/check-spdx.sh && python3 scripts/check_scenarios.py . st27-ai-satellite'` rc=0 /
  `scripts/quiet-run smoke -- tools/smoke.sh` rc=0 /
  `scripts/quiet-run vulns -- tools/check-vulns.sh` rc=0

  （訂正 2026-12-23: 検証の入口を「bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'」から上の入口に。受け入れ条件は変えない。理由: 全体の試験には拠点外（ST31）の試験用 rest-server が要り、元のコマンドは起こさないので、手元の検証では st31_ の試験が必ず落ちる（CI は rust の job が別の段で起こす）。共通の準備（verify-env.sh）に置くと、どの Task・change の検証でも起きるので、この検査の間だけ起こして片付ける台本にした。見るもの（fmt・clippy・cargo test --workspace）は同じ 実証: evidence.jsonl 2026-12-22T22:52:01+00:00 FAIL。承認: machine: evidence.jsonl 2026-12-22T23:21:01+00:00 PASS。記録: plan-corrections.md）
## 人間の確認待ち（確認バッチ）

- [ ] 12.1 本人の Windows の PC（Q2 の答えの PC）で、確認バッチの準備で組んだ `ashiato-ai.exe` を置き、`ashiato-ai credential set` で「外部 AI」の資格情報を入れ、Claude Desktop の設定ファイルに `serve --server <本体の接続先>` を書いて起動し直す。Claude Desktop のツールの一覧に AI の衛星のツールが出て、`whoami` が外部 AI を返すこと（資格情報マネージャを、Claude Desktop が起動した AI の衛星から読めること。premises P8・design D3（仮））と、プロンプト `QS-1`〜`QS-10` を Claude Desktop から選べること（premises P9・design D10）と、ツールを 1 回呼んだ後に `calls.jsonl` が `serve` の出した手元のフォルダ（`%USERPROFILE%\ashiato-ai\`）に実際にあること（design D10。Claude Desktop がパッケージの形でも AppData の下へ移されていない）を確かめる。あわせて、Claude Desktop の設定ファイルが実際にどこにあったか（`%APPDATA%\Claude\` か、パッケージの `LocalCache\Roaming\Claude\` か。premises P1）を書き留める。どちらかが成り立たなければ、その D の反転条件に進む
  > 物理: device（本人の PC の Claude Desktop と Windows の利用者の資格情報マネージャは、CI と試験の機械では再現できない）
- [ ] 12.2 本人が Claude Desktop から QS-1〜QS-10 を 1 問ずつ投げ、答えを読んで 1〜5 で採点し、`record_rating` で `ratings.jsonl` に残す。あわせて、repo のある開発の PC（WSL。bash・curl・jq がある）から `tools/question-set.sh --server <本番の本体の接続先（私設網の https）>` を走らせて表を見て、点の低い問いの原因を「収集の不足」「承認していない」「渡し方」に分ける（NFR-14 の (a) と (b)。完了の判定「固定した 10 問を投げて、必要なデータ種が揃っているかが機械的に判定できる」）。採点の前後で、本番の衛星の読み出しの台帳の行の増え方（リクエストの行と記録の行）を数えて design の Risks に「10 問の量:」で始まる行として書く。まとめ方や上限のせいで答えられなかった問いがあれば、D6（仮）・D7の反転条件に進む
  > 物理: realdata（10 問の答えの良し悪しと台帳の量は本人の 1 年分の記録と本人の判断にだけあり、試験の材料で再現できない）
- [ ] 12.3 本番の DB で、本体が位置から作った滞在（`s01-stay`・消していないもの）の最長の長さを数え、premises P10 の結果に書く。7 日を越える滞在があれば、design D8（仮）の反転条件に進む
  > 物理: realdata（本番の滞在の長さは本人の DB にだけある）

## Task 13: 携帯の Bouncy Castle を 1.85 に上げ、脆弱性検査を通す（D18）

- [x] 13.1 design D18 のとおりに、`collector-android/app/build.gradle.kts`（全構成）と `collector-android/build.gradle.kts`（`buildscript` の classpath）で `org.bouncycastle` の版を 1.85 に指定する。ロックは `./collector-android/gradlew -p collector-android --no-daemon --no-configuration-cache --write-locks -q :app:dependencies :app:compileDebugKotlin` で書き直し、差分が `org.bouncycastle` の行だけであることを `git diff` で見る。
  `tools/check-vulns.sh` が「勧告がもう出ない」と出した行を `osv-scanner.toml` から外す（2026-12-23 に試したときは 7 行）。上げると壊れる構成があったときだけ、D18 の形で例外の行を足し、ID・理由・期限を ledger の `Ruling:` の行に書く（PR 本文に写る）。
  `tools/check-gradle-locks.sh` は HEAD の木を見るので、変更を commit してから検証を走らせる。Task 11 の 11.1 の本文にある `tools/check-vulns.sh` は、PASS の証跡をこの項目で残す（11.1 の行は書き換えない）。
  検証: `scripts/quiet-run vulns -- tools/check-vulns.sh` rc=0 /
  `scripts/quiet-run locks -- tools/check-gradle-locks.sh` rc=0 /
  `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:assembleDebug :app:testDebugUnitTest` rc=0 /
  `bash -c 'cd collector-android && grep -q "^org.bouncycastle:bcprov-jdk18on:1.85=" app/gradle.lockfile && grep -q "^org.bouncycastle:bcprov-jdk18on:1.85=" buildscript-gradle.lockfile && ! grep -h "^org.bouncycastle:" app/gradle.lockfile buildscript-gradle.lockfile | grep -qv ":1.85=" && ! grep "^org.bouncycastle:" app/gradle.lockfile | grep -q releaseRuntimeClasspath && ! grep -q "GHSA-cggx-vw4r-j93f" ../osv-scanner.toml'` rc=0（どちらのロックファイルも 1.85 だけで、配る携帯アプリの依存に入らず、例外で通していない。壊れる構成を例外にしたときだけ、この条件を実態に合わせて `plan_fix.py` で直す）

## Task 14: 離席の間の前景の数え方を直し、離席の後と古い場所の登録を試験で固定する（D6（仮）・D11（仮））

- [x] 14.1 spec に足した Scenario 4 本の試験と印を置き、`pc_app_time` の不具合を 1 つ直す。
  `離席の間に前景の記録が届いても、離席の間は数えない` は、いまのコードでは落ちる（離席の間に届いた前景の時刻から数え始め、アプリ A が 40 分になる）。`crates/ai-satellite/tests/st27_mcp.rs` に `st27_sum_pc_app_time_ignores_foreground_during_idle` を足し、落ちることを確かめてから、`crates/ai-satellite/src/lib.rs` を design D6（仮）のとおりに直す。
  `収集から外した窓の後は、離席から戻っても次の前景まで数えない` は、いまのコードでも成り立つ。同じファイルに `st27_sum_pc_app_time_stays_stopped_after_excluded` を足す。
  残りの 2 本の振る舞いはもう実装してある（2eedf7eed・1878d8fb6）。
  `離席から同じウィンドウに戻ると、戻った時刻から数え直す` は `crates/ai-satellite/tests/st27_mcp.rs` の `st27_sum_pc_app_time_resumes_after_idle` が同じ材料で見ているので、印を足す。
  `365 日より前に登録した場所も、揃っているに数える` は `crates/server/src/st27_question_set_tests.rs` に `st27_question_set_old_place_is_collected` を足す（400 日前の場所と、直近の滞在・主観）。`question_set.rs` の `place` の例外を外すと落ちることを確かめ、元に戻す。
  前からある Scenario `続きの呼び出しの行から、元の呼び出しと何件目からが引ける` は、`st27_mcp.rs` の `st27_continuation_logs_keep_each_period_offset` に印がある（どの Task も名指ししていなかったので、ここで走らせる）。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st27_question_set_ && test "$(cargo test -p ashiato-server st27_question_set_old_place_is_collected -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0 /
  `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_sum_ && scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_continuation_logs_keep_each_period_offset && test "$(cargo test -p ashiato-ai-satellite st27_continuation_logs_keep_each_period_offset -- --list 2>/dev/null | grep -c ": test$")" -eq 1 && test "$(cargo test -p ashiato-ai-satellite st27_sum_pc_app_time_ -- --list 2>/dev/null | grep -cE "(resumes_after_idle|ignores_foreground_during_idle|stays_stopped_after_excluded): test$")" -eq 3'` rc=0 /
  `python3 scripts/check_scenarios.py . st27-ai-satellite` rc=0
