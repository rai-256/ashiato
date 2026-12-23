<!-- 処置の判定: re-review -->
# ST27 code-verify（st27-ai-satellite。HEAD 61e79a499、base origin/main 8e952453d）

## 申告と実測

申告: 機械の Task 11/11 が `[x]`（人間の確認待ち 12.1〜12.3 の 3 件は `[ ]`）。CI 全緑の申告は無い。この枝は origin に無い（`git ls-remote origin 'feat/st27*'` は空）ので、CI はまだ 1 回も走っていない。

| 項目 | 検証コマンド（tasks.md の本文） | 申告 | 実測（この席で実行） |
|---|---|---|---|
| 1.1 | `./tools/check-winsvc-credential-test.sh` / windows-gnu の clippy（winsvc） / `tools/check-unsafe-scope.sh` | `[x]` | rc=0 / rc=0 / rc=0。ただし台本は Linux では `--no-run` で、壊しても落ちない（R3） |
| 2.1 | `st27_cli_` ≥10 / clippy（windows-gnu） / `check-licenses` / `check-spdx` | `[x]` | 10 本 PASS / rc=0 / rc=0 / rc=0 一致 |
| 3.1 | `st27_mcp_` ≥9 | `[x]` | 18 本 PASS。一致。ただし起動の試験が 1/15 回で落ちる（R6） |
| 4.1 | `st27_tools_` ≥11 | `[x]` | 22 本 PASS 一致 |
| 5.1 | `st27_sum_` ≥15 | `[x]` | 19 本 PASS 一致 |
| 6.1 | `st27_local_` ≥12 | `[x]` | 16 本 PASS 一致 |
| 7.1 | `st27_question_set_` ≥10 / `check-openapi` / `check-satellite-contract` | `[x]` | 12 本 PASS / rc=0 / rc=0 一致 |
| 8.1 | `st27_ai_reads_` ≥4 / `ch48_` ≥5 | `[x]` | 4 本 PASS（`-p ashiato-server st27_` の 16 本に含む） / 6 本 PASS 一致 |
| 9.1 | `tools/smoke.sh` / `check-shared-appends` | `[x]` | rc=0（ST27 の節は全部 OK） / rc=0 一致 |
| 10.1 | `tools/check-st27-task-10.sh` / windows-gnu の clippy（2 crate） | `[x]` | rc=0 / rc=0。ただし台本は ci.yml のコメントの行でも通り、壊しても落ちない（R4） |
| 11.1 | `tools/check-workspace.sh` / 絞った検証 / 検査 8 本 + `check_scenarios.py` / `smoke.sh` / `check-vulns.sh` | `[x]` | rc=0（953 秒） / PASS / 全部 rc=0（`scenarios: OK`） / rc=0 / **rc=1**（R7） |

実測: **不一致 3 件**（1.1 と 10.1 の検証コマンドが振る舞いを守っていない。11.1 の `check-vulns.sh` は今 rc=1 で、PASS の証跡も無い）。ほかに、実装・試験・検査の指摘が 7 件ある。

手 1: 指摘なし（確かめた範囲: `place_time`・`day` の 540・420・60 分と、7 日前に広げた読み始め `2026-11-03T00:00:00+09:00`、日本時間の日 `2026-11-10` → `2026-11-10T00:00:00+09:00`〜`2026-11-11T00:00:00+09:00` を python の `datetime` で計算し直して一致。`question_set.rs` の 10 問の表を spec の表から python で読み直して 10/10 一致。10 問の文の試験は `docs/requirements.md` を読んで比べており、実装の写しではない）

## R1. D5 が Q4 の手当てとする「役の表示」は、AI が読む本文には `whoami` にしか無い
- 成果物: crates/ai-satellite/src/lib.rs:579-583（`whoami` 以外の成功の応答）/ crates/ai-satellite/src/lib.rs:1321-1326（エラーの応答）/ openspec/changes/st27-ai-satellite/design.md（D5「AI の衛星は止めず、`as` と `whoami` に出すだけ」・Risks の取り違えの行）
- 根拠: 組み立て済みの `target/debug/ashiato-ai serve` を、python で立てた loopback の偽の本体（`me` は `ashiato.ai-local` を返す）につなぎ、`initialize`（`protocolVersion: 2025-03-26`）・`whoami`・`read_records(kind=stay)`・`read_records(kind=subjective。403 not_approved)` を流した。rc=0。
  `whoami` の `content[0].text` は `"ローカル AI として動作中"` だった。`read_records` の成功の `content[0].text` は `'{"records":[…]}'`、エラーの `content[0].text` は `"subjective は、この AI に承認されていない"` で、どちらにも `local` も `ローカル` も入っていない。役は、どちらも `result.as` と `structuredContent.as` にだけある。交渉した版が `2025-03-26` でも、`structuredContent` を返している。
  spec の Scenario（「`as` が `local`」）は満たしている。足りないのは D5 と Risks の側で、本人が Q4 の A で受けた取り違え（ローカル AI の資格情報を外部の AI のアプリに設定する）に対する手当ては「どちらとして読んでいるかが `as` と `whoami` に出る」ことだけだ。それなのに、AI の会話に入る本文に役が出るのは `whoami` を呼んだときだけ。
- kind: technical
- 提案: どの応答（エラーを含む）でも、`content` の text の先頭に役を書く（例: `[ローカル AI として読んだ] …`）。試験で `content[].text` に役があることを見る。Claude Desktop での見え方は 12.1 で確かめる。

## R2. 場所を 365 日より前に登録すると、その後も滞在が続いていても `place` が「収集の不足」になる
- 成果物: crates/server/src/question_set.rs:78-87（`collected` の `EXISTS`。`e.event_time >= now() - interval '365 days'`）/ web/src/places.ts:267・283（場所の記録の `event_time` は書いた時刻 `now`）/ openspec/changes/st27-ai-satellite/design.md（D11（仮））
- 根拠: `st27_question_set_tests.rs` に一時的な試験を足して走らせた（`s01-stay` の記録が昨日、`s01-place` の記録が 400 日前、主観が今日）。試験の後に元へ戻した（`git status --porcelain` は空）。結果は `REVIEW QS-1 = {"complete":false, … {"collected":false,"kind":"place"} …}` で、assert は `left: Bool(false) / right: true` で落ちた。
  場所の記録は、登録したときと名前・座標・半径を直したときにだけ書かれる（web/src/places.ts:267 `writtenAt: now.toISOString()` → :283 `event_time: built.writtenAt`）。滞在のように毎日は増えない。だから、1 年以上前に登録して直していない場所しか無いと、QS-1・QS-3・QS-4 はいつまでも「不足: place」になる。12.2 で本人がこの表を見て原因を 3 つに分けると、「渡し方」か「揃っている」であるはずの問いを「収集の不足」と誤る。
- kind: daily（判定は毎回計算し直すので、失うものは無い。D11（仮）の「線」の直し）
- 提案: `place` は日数で切らず、「消していない場所の記録が 1 件以上」で判定する。または、直近 365 日の滞在が当たっている場所があるかで判定する。D11（仮）と spec の要求の文を直し、境い目の試験（400 日前の場所と昨日の滞在で `complete` が真）を足す。

## R3. 1.1 の検証コマンドは Linux では試験を走らせず、資格情報を消す処理を壊しても rc=0 になる（手 7）
- 成果物: tools/check-winsvc-credential-test.sh:7（Linux では `cargo test … --no-run`）/ crates/winsvc/src/credential.rs:81（`delete_generic`）/ correction-review.md の 1.1
- 根拠: `delete_generic` を、消さずに `Ok(())` を返す形に壊して `./tools/check-winsvc-credential-test.sh` を走らせた。rc=0 で、出力は `Finished … Executable unittests src/lib.rs (…x86_64-pc-windows-gnu…/ashiato_winsvc-….exe)` だけだった（組み立てだけで、走らせていない）。後半の `grep -c 'fn st27_cred_' ≥ 1` も、関数の名前があるかしか見ない。
  振る舞いを確かめるのは CI の Windows の job（10.1 で足した step）だけで、この枝は origin に無い（`git ls-remote` は空、この枝の CI の実行も無い）。つまり `st27_cred_generic_round_trip_and_delete` は、まだどこでも 1 回も走っていない。
- kind: premise
- 提案: 1.1 の完了の証跡を、CI の Windows の job で `st27_cred_` が 1 本以上走った結果に結ぶ。Linux の台本は組み立ての確認だと、名前と出力で明示する。あるいは Linux でも `wine` などで `.exe` を走らせる。

## R4. 10.1 の検証コマンドは ci.yml の文字列が含まれるかだけを見るので、コメントの行でも通る（手 7）
- 成果物: tools/check-st27-task-10.sh:6-9 / .github/workflows/ci.yml:102（コメント）・:103（旗の正規表現）/ correction-review.md の 10.1
- 根拠: ci.yml:103 の Windows の旗の対象を `^(crates/(server|collector-windows|installer)/|Cargo\.)` に狭め、`crates/ai-satellite/**` を変えても Windows の job が走らない形に壊して `tools/check-st27-task-10.sh` を走らせた。rc=0。`grep -q 'crates/ai-satellite'` が当たっていたのは旗の行ではなく、コメントの行（ci.yml:102「AI の衛星（crates/ai-satellite/**）…も含む」）だった。ほかの 3 条件も、文字列がファイルのどこかにあるかしか見ない。
- kind: premise
- 提案: 旗の正規表現を取り出し、`crates/ai-satellite/src/lib.rs` と `crates/winsvc/src/credential.rs` が当たるかを `grep -E` で試す。step は `#` で始まらない行の `run:` から探す（または yq で step を引く）。

## R5. 設計で決めた値のいくつかは、書き換えても全部の試験が通る（手 2・手 4）
- 成果物: crates/ai-satellite/src/lib.rs:61（`_ => 366`）・:870（`stay_places` の 366）・:1039（`place_time` の 366）・:1251（`day` の 1 日）・:628（点の範囲 `1..=5`）/ crates/server/src/question_set.rs:93（外部 AI の `a.revoked_at IS NULL`）/ crates/server/src/st27_question_set_tests.rs:345-362
- 根拠: 1 か所ずつ書き換えて `cargo test -p ashiato-ai-satellite`（86 本）か `cargo test -p ashiato-server st27_question_set_`（12 本）を走らせ、そのたびに元へ戻した（終わった後の `git status --porcelain` は空）。次の 7 件は rc=0 で、全部の試験が通った:
  - `read_records` のほかの種類の上限 366→367・366→365
  - `place_time` の 366→367
  - `stay_places` の 366→367
  - `day` の 1 日→2 日
  - 点 0 を受ける（`1..=5`→`0..=5`）
  - 外部 AI の承認の `a.revoked_at IS NULL` を外す（取り消しの試験は、ローカル AI の `stay` しか取り消さない。:351）

  深掘りの本人の答えの値は固定されている。Q4 の `--as` は `st27_cli_rejects_as_argument`。役が `me` の識別子だけで決まることは `st27_mcp_local_role_is_in_whoami_response` ほか。Q3 の 8 種類は `st38_registry_applying_twice_keeps_initial_approvals` の `count(EXTERNAL_AI) == 8`。上の 7 件は D6（仮）と spec の値。
- kind: technical
- 提案: 境い目の試験を足す。
  - 366 日ちょうどは通り、366 日 + 1 秒は本体へ出さずに断る（3 つのツールで）
  - `day` に `to` を渡して 2 日を断る
  - 点 0 を断る
  - 外部 AI の承認を取り消すと `external_ai` が偽になる

## R6. 起動に失敗する試験が、子プロセスの標準入力への書き込みで 1/15 回落ちる
- 成果物: crates/ai-satellite/tests/st27_mcp.rs:39-45（`write_all(...).expect("input")`）
- 根拠: 壊していない状態で `cargo test -q -p ashiato-ai-satellite` を 15 回走らせた。5 回目に `st27_mcp_unreachable_startup_is_rejected` が `panicked at crates/ai-satellite/tests/st27_mcp.rs:44:10` で落ちた（fails=1/15）。44 行目は `write_all` の `expect("input")` で、assert（:49）ではない。起動に失敗する場合、`serve` は標準入力を読む前に終了コード 2 で終わるので、先に終わった子への書き込みが失敗した、と読める（panic の文は写していない）。
  壊す試験の途中でも、壊した所と関係の無いこの起動の試験 3 本が落ちていた（N09 の 1 回目など）。そのため、壊す試験の「落ちた」は、起動の試験だけで落ちたものを数えていない。
- kind: technical
- 提案: 起動に失敗するはずの試験では標準入力を `Stdio::null()` にするか、`write_all` の `BrokenPipe` を許す。CI（Windows の job も同じ crate を走らせる）で赤くなる前に直す。

## R7. 11.1 は `[x]` だが、`tools/check-vulns.sh` の PASS の証跡が無く、今は rc=1
- 成果物: openspec/changes/st27-ai-satellite/tasks.md:132 / openspec/changes/st27-ai-satellite/evidence.jsonl / osv-scanner.toml
- 根拠: `scripts/quiet-run vulns -- tools/check-vulns.sh` が rc=1 で、出力は `Maven org.bouncycastle:bcprov-jdk18on 1.80.2 / 1.81 / 1.79 GHSA-cggx-vw4r-j93f aliases=CVE-2026-12860 severity=8.7` の 3 行だった。11.1 の PASS の証跡は `tools/check-workspace.sh` の 1 行だけで、`grep -c check-vulns evidence.jsonl` = 0。
  原因の依存はこの枝の外にある（`git diff --stat 8e952453d..HEAD -- collector-android` は空）。例外の表 `osv-scanner.toml` にも、`docs/` の下（stories・handoff・changes）にも、この勧告の記載は無い（grep 0 件）。
- kind: technical
- 提案: 11.1 の検証コマンドのうち、証跡の無いものを走らせ直して記録する。依存は AGENTS.md の「依存の脆弱性」の手順で扱う（`--write-locks` で互換の範囲で上げる。上げられなければ、90 日以内の例外の行を足して PR 本文に載せる）。携帯の依存なので、別の change に分けてもよい。その場合は、この change の 11.1 を rc=1 のまま `[x]` にしない。

## R8. 資格情報を標準エラーに出しても、試験も `check-log-private.sh` も落ちない
- 成果物: crates/ai-satellite/src/bin/ashiato-ai.rs:34-35 / crates/ai-satellite/src/lib.rs:1341-1350（`serve_with_state_dir` の標準エラーへの `writeln!`）/ tools/check-log-private.sh（`scan()` の `"/src/bin/" in p` で除外）
- 根拠: 次の 2 つを、それぞれ一時的に足して走らせ、元へ戻した（`git status --porcelain` は空）。
  (a) bin の、資格情報を読んだ直後に `eprintln!("credential={credential}")` → `tools/check-log-private.sh` は rc=0「check-log-private: OK」、`cargo test -p ashiato-ai-satellite` も rc=0（86 本 PASS）。
  (b) lib の `serve_with_state_dir` に `writeln!(std::io::stderr().lock(), "credential={credential}")` → `check-log-private.sh` は rc=0、`cargo test` も 2 回目は rc=0（1 回目は R6 の起動の試験だけが落ちた）。
  `check-log-private.sh` は `src/bin/` を見ないので、AI の衛星のコマンドの入口（`ashiato-ai.rs`。`eprintln!` を使う）は丸ごと検査の外にある。lib の `writeln!(stderr)` は、検査の止める型（`println!`・`eprintln!`・tracing）の外にある。
  tasks の Global Constraints は「資格情報の値…を標準エラー…に出さない」と書く。それなのに、`serve` が起動に成功した経路で標準エラーに値が無いことを見る試験が無い。AI のアプリが MCP のサーバの標準エラーをログに残すと、値はそこに残る。
- kind: technical
- 提案: 起動に成功する `serve` の試験（偽の本体の上で 1 つツールを呼んで終える）で、標準エラーに資格情報の値が無いことを見る。`check-log-private.sh` の対象に `crates/ai-satellite/src/bin` を入れ、`writeln!(…stderr…)` も止める型に足す（またはその行に `// log-ok:` の理由を求める）。

## R9. 「衛星の資格情報」「API キー」で断る試験は、ログインの Cookie も付けたまま送っている
- 成果物: crates/server/src/st27_question_set_tests.rs:78-84（`Ctx::get` は必ず Cookie を付ける）・:200-229（2 つの試験は `c.get(&[("authorization", …)])`）
- 根拠: 2 つの試験は、ログインの印と資格情報を両方付けて 403 を見ている。spec の WHEN は「ローカル AI の有効な資格情報を付けて」「API キーを付けて」（ログインの印は無い）。Cookie を付けない一時的な試験を足して走らせ、元へ戻した。結果は衛星の資格情報だけで `status=403 body=forbidden`、API キーだけで `status=403 body=forbidden` で、実装は spec どおりだった。ただし、今の試験は Cookie の無い経路を観測していない。衛星の資格情報の試験は、spec の「ローカル AI」ではなく `seed_satellite` の試験用の衛星で送っている（`st27_ai_reads_question_set_is_forbidden` は外部 AI の資格情報だけで送り、403 を見ている）。
- kind: technical
- 提案: 2 つの試験を、Cookie を付けない要求に直す（ローカル AI の資格情報は `World::builtin("ashiato.ai-local")` の作り方に揃える）。本文が内部の API のエラーの 1 つの文字列であることも見る。

## R10. Scenario の数と印の置き場が、tasks の申告とずれている
- 成果物: openspec/changes/st27-ai-satellite/tasks.md:13 / crates/ai-satellite/tests/st27_mcp.rs:1251（`st27_continuation_logs_keep_each_period_offset`）/ tools/smoke.d/202612231200_st27-ai-satellite.sh
- 根拠: `grep -c '^#### Scenario:' specs/ai-access/spec.md` は 61（tasks は「ADDED 59 本」と書く）。`続きの呼び出しの行から、元の呼び出しと何件目からが引ける` は、どの Task も名指ししていない（tasks.md で grep 0 件）。その試験の名前は `st27_continuation_` で始まり、どの Task の検証コマンドの絞り（`st27_local_` など）にも入らないので、走るのは crate 全体を走らせたときだけ（壊すと落ちることは M32 で確かめた）。
  smoke の `# Scenario: 名前を指定すると、その名前の資格情報で読む` の下にあるのは `--credential-name external` の確認で、`local-app` を `ローカル AI` として読む確認は次の `# Scenario: AI でない衛星の資格情報では動かない` の下にある。`200 件を越える分は…` の節は、件数と台帳の行だけを見ている。spec の THEN の「同じ識別子は無く」は、本物の本体では見ていない（偽の本体の試験 `st27_tools_read_records_returns_large_results_in_distinct_pages` は見ている）。`python3 scripts/check_scenarios.py . st27-ai-satellite` は `scenarios: OK`。
- kind: daily
- 提案: tasks の本数を 61 に直し、6.1 にその Scenario を名指しして、試験の名前を `st27_local_` に揃える。smoke の印を、その Scenario を見ている節の上へ移す。450 件の節で、3 回分の `id` が重ならないことを `jq` で見る。

## code-verify の結論
- 結論: 不一致（3 件。R3・R4・R7）。ほかに実装・試験・検査の指摘が 7 件（R1・R2・R5・R6・R8・R9・R10）
- 確かめた範囲: tasks の 11 項目の検証コマンドを全部実行した（`check-workspace.sh` 953 秒・`smoke.sh`・検査 8 本と `check_scenarios.py`・windows-gnu の clippy 3 本・`check-openapi`・`check-satellite-contract`・`check-vulns`）。Scenario 88 本（ai-access 61・satellite-platform 10・data-sensitivity 17）の印を grep で確かめた。そのうち ST27 が足した 64 本は、試験の本文を読むか壊して落ちることで観測を確かめた（`st27_mcp.rs` は壊す試験と、壊していない Scenario の試験の assert を読んだ）。期待値を python で計算し直した。ai-satellite と question_set を 50 通りに壊した（39 件は落ちた。11 件は通り、その内訳は R5 の 7 件・R8 の 2 件・等価な壊し方 2 件）。`ashiato-ai` を偽の本体につないで役の欄を見た。手 6 の一時的な試験を 2 つ走らせた（400 日前の場所・Cookie の無い要求）。`check-log-private.sh` の外側を壊して確かめた。手 7 の 3 件の訂正を壊して確かめた（1.1・10.1 は落ちなかった。11.1 は落ちた）
- 見ていない範囲: Windows の実機（資格情報マネージャの往復・CI の Windows の job。この枝は push されておらず CI が 0 回）。Claude Desktop での見え方と P8・P9（12.1）。本番の DB（12.2・12.3）。この枝が ST31 の試験 `crates/server/src/offsite/sender.rs:2671・2823` の restore を `<id>:<path>` に変えたことの妥当性（commit 9dbfd1983 に理由が無い。戻して元の失敗を見ることはしていない）。`check-secrets.sh`（gitleaks の既定の規則）と `check-satellite-boundary.sh`（`crates/server/src` だけを見る）は、ai-satellite の側で壊していない。壊し方 M15（`s01-stay` の絞りを外す）と M16（`c01-app-usage-rollup` の絞りを外す）は通ったが、場所の引き当てと `granularity` の絞りが同じ行を先に弾くので、壊しても振る舞いが変わらないとみなして指摘にしていない
- 範囲判定: 初回の全量

## security review（8e95245..688c744）

見た経路:
- 端末 → 本体 `GET /question-set`（`crates/server/src/lib.rs:5323` で `api_router` に足した）→ 画面のログインの層 → 種類ごとの真偽だけを返す。Cookie 無しは 401、API キーと衛星の資格情報は 403（4）
- AI のアプリ → `ashiato-ai serve` の標準入力（JSON-RPC）→ `get_json`（`crates/ai-satellite/src/lib.rs:331`）→ 本体 `/satellite/v1/*` に Bearer を付けて送る。ネットワークでは待ち受けない（3）
- `--server` → `validate_server_url`（`lib.rs:1396`）→ ureq。`http://127.0.0.1@evil` `#@` `localhost.evil` は弾く。`http://[::1]x.evil.example/` と `http://evil.example\@127.0.0.1/` は検査を通るが、ureq はそれぞれ `[::1]` に繋ぐか invalid uri で止まり、外の機械には届かない（4）
- 本体からのリダイレクト → ureq 3.4.1 の既定は `RedirectAuthHeaders::Never`（`ureq-3.4.1/src/config.rs:895`）なので、リダイレクト先には資格情報が付かない（2）
- `credential set/clear --credential-name` → `validate_credential_name`（`lib.rs:1421`。`[a-z0-9-]{1,32}`）→ Windows では `ashiato-ai/<名前>`（`lib.rs:1472`）。拠点外の鍵 `ashiato/offsite-key` にも、`../` で別のパスにも届かない（3）
- MCP の引数 `next_page` → 発行済みの 16 件と一致しないものは `StalePage`（`lib.rs:769`）。偽の続きの token で期間・種類の上限を越えられない（3）
- `record_rating` → `ratings.jsonl`（AI の答えの文を含む）と `calls.jsonl` → `append_state_line`（`lib.rs:646`）（4。R11）
- `tools/question-set.sh` → `POST /session`（パスワードは一時ファイルから `@` で渡す）→ `curl -H "cookie: …" /question-set`（4。R12）
- 依存: `Cargo.lock` の差分に足されたのは `ashiato-ai-satellite` 自身だけ（`rpassword`・`ureq` はもう lock にある版）（4）

安全の決め手: `/question-set` は `api_router` の中にあり、画面のログインの層を必ず通る —— 確かさ 4。`scripts/quiet-run st27sec -- cargo test -p ashiato-server st27_` で 16 passed。そのうち `st27_question_set_rejects_missing_cookie_and_api_key`（Cookie 無しは 401、API キーは 403）・`st27_question_set_rejects_satellite_credential`・`st27_ai_reads_question_set_is_forbidden`（AI の資格情報は 403）が通った（R9 のとおり、403 の 2 本は Cookie も付けて送っている。Cookie 無しの 401 は R9 と関係なく成り立つ）
見ていない範囲: Windows の実機で `%USERPROFILE%\ashiato-ai\` に付く ACL と、資格情報マネージャの `CRED_PERSIST_LOCAL_MACHINE` で他の Windows のアカウントから読めるかどうか（この枝の CI は 0 回）。Claude Desktop が `calls.jsonl` の引数に何を入れるか（引数をそのまま書くので、AI が会話の文を引数に入れると手元に残る）。https の接続先に付く証明書の検証（`PlatformVerifier`）は、実際の握手では確かめていない

## R11. Windows でない機械では、AI の答えの文を持つ `ratings.jsonl` と手元のフォルダを、他のアカウントから読める権限で作る
- 成果物: crates/ai-satellite/src/lib.rs:646-664（`append_state_line`）/ lib.rs:1375（`default_state_dir`）
- 根拠: `append_state_line` は `create_dir_all` と `OpenOptions::new().create(true).append(true)` で、mode を指定していない。同じ crate の資格情報のファイルは `0600` で作り、それより広ければ読まない（`lib.rs:1462`・`lib.rs:1486`）。手元のフォルダにはその守りが無い。一時の crate から `connect_with_state_dir` で偽の本体（loopback）に繋いで `record_rating` を 1 回呼び、umask `0002` のもとで stat を取った: フォルダ `775`、`ratings.jsonl` `664`、`calls.jsonl` `664`。`ratings.jsonl` の中身は `{"answer":"カフェ（北口）に 120 時間",…}`。umask が `022` の普通の機械でも `644`/`755` になる。design D10 は「答えは記録の中身を含みうるので外へ出さない（価値観 2）」を理由に手元に置くと決めている。だから同じ機械の他のアカウントに読めるのは、その理由と食い違う。本体で記録を消しても、答えの文はこのファイルに残る（確かさ 4）
- kind: technical
- loss: exported
- 提案: Windows でない機械では、手元のフォルダを `0700`、`calls.jsonl`・`ratings.jsonl` を `0600` で作る（`OpenOptionsExt::mode`。フォルダが前から広い権限なら資格情報と同じく止める）。stat を見る試験を `st27_local_` に足す。

## R12. `tools/question-set.sh` は画面のログインの印を curl の引数に置き、ログアウトもしないので、プロセスの一覧からその印を拾える
- 成果物: tools/question-set.sh:73（`curl -sS -f -H "cookie: $cookie" "$server/question-set"`）
- 根拠: パスワードは引数・環境変数に載せないように組んである（`tools/question-set.sh:4`・`:46`）。ところが、ログインで受け取った印は `-H` の引数で渡している。偽の本体（`POST /session` で `Set-Cookie: ashiato_session=SECRETCOOKIE123` を返し、`GET` で 3 秒待つ）に向けて走らせ、その間に `ps -eo user,args` を取ると `curl -sS -f -H cookie: ashiato_session=SECRETCOOKIE123 http://127.0.0.1:18727/question-set …` が出た。`/proc/<pid>/cmdline` は既定で同じ機械の他のアカウントにも見える。台本は最後に `DELETE /session`（`crates/server/src/web_session.rs:1699`。`revoked_at` を付ける）を呼ばない。だから拾われた印は、期限が来るまで画面の全部（記録の中身すべて）を読める（確かさ 4）
- kind: technical
- loss: exported
- 提案: 印は一時フォルダ（`mktemp -d`。0700）の cookie のファイルに書き、curl には `-b <ファイル>` で渡す（または `-H @<ファイル>`）。`trap` の後始末で `DELETE /session` を呼んで取り消す。smoke の ST27 の節で、走っている間の `ps` に印が出ないことを見る。

