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
- 処置: fixed D5
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R2. 場所を 365 日より前に登録すると、その後も滞在が続いていても `place` が「収集の不足」になる
- 成果物: crates/server/src/question_set.rs:78-87（`collected` の `EXISTS`。`e.event_time >= now() - interval '365 days'`）/ web/src/places.ts:267・283（場所の記録の `event_time` は書いた時刻 `now`）/ openspec/changes/st27-ai-satellite/design.md（D11（仮））
- 根拠: `st27_question_set_tests.rs` に一時的な試験を足して走らせた（`s01-stay` の記録が昨日、`s01-place` の記録が 400 日前、主観が今日）。試験の後に元へ戻した（`git status --porcelain` は空）。結果は `REVIEW QS-1 = {"complete":false, … {"collected":false,"kind":"place"} …}` で、assert は `left: Bool(false) / right: true` で落ちた。
  場所の記録は、登録したときと名前・座標・半径を直したときにだけ書かれる（web/src/places.ts:267 `writtenAt: now.toISOString()` → :283 `event_time: built.writtenAt`）。滞在のように毎日は増えない。だから、1 年以上前に登録して直していない場所しか無いと、QS-1・QS-3・QS-4 はいつまでも「不足: place」になる。12.2 で本人がこの表を見て原因を 3 つに分けると、「渡し方」か「揃っている」であるはずの問いを「収集の不足」と誤る。
- kind: daily
- 提案: `place` は日数で切らず、「消していない場所の記録が 1 件以上」で判定する。または、直近 365 日の滞在が当たっている場所があるかで判定する。D11（仮）と spec の要求の文を直し、境い目の試験（400 日前の場所と昨日の滞在で `complete` が真）を足す。
- 処置: fixed D11 仮
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R3. 1.1 の検証コマンドは Linux では試験を走らせず、資格情報を消す処理を壊しても rc=0 になる（手 7）
- 成果物: tools/check-winsvc-credential-test.sh:7（Linux では `cargo test … --no-run`）/ crates/winsvc/src/credential.rs:81（`delete_generic`）/ correction-review.md の 1.1
- 根拠: `delete_generic` を、消さずに `Ok(())` を返す形に壊して `./tools/check-winsvc-credential-test.sh` を走らせた。rc=0 で、出力は `Finished … Executable unittests src/lib.rs (…x86_64-pc-windows-gnu…/ashiato_winsvc-….exe)` だけだった（組み立てだけで、走らせていない）。後半の `grep -c 'fn st27_cred_' ≥ 1` も、関数の名前があるかしか見ない。
  振る舞いを確かめるのは CI の Windows の job（10.1 で足した step）だけで、この枝は origin に無い（`git ls-remote` は空、この枝の CI の実行も無い）。つまり `st27_cred_generic_round_trip_and_delete` は、まだどこでも 1 回も走っていない。
- kind: premise
- 提案: 1.1 の完了の証跡を、CI の Windows の job で `st27_cred_` が 1 本以上走った結果に結ぶ。Linux の台本は組み立ての確認だと、名前と出力で明示する。あるいは Linux でも `wine` などで `.exe` を走らせる。
- 処置: escalated

## R4. 10.1 の検証コマンドは ci.yml の文字列が含まれるかだけを見るので、コメントの行でも通る（手 7）
- 成果物: tools/check-st27-task-10.sh:6-9 / .github/workflows/ci.yml:102（コメント）・:103（旗の正規表現）/ correction-review.md の 10.1
- 根拠: ci.yml:103 の Windows の旗の対象を `^(crates/(server|collector-windows|installer)/|Cargo\.)` に狭め、`crates/ai-satellite/**` を変えても Windows の job が走らない形に壊して `tools/check-st27-task-10.sh` を走らせた。rc=0。`grep -q 'crates/ai-satellite'` が当たっていたのは旗の行ではなく、コメントの行（ci.yml:102「AI の衛星（crates/ai-satellite/**）…も含む」）だった。ほかの 3 条件も、文字列がファイルのどこかにあるかしか見ない。
- kind: premise
- 提案: 旗の正規表現を取り出し、`crates/ai-satellite/src/lib.rs` と `crates/winsvc/src/credential.rs` が当たるかを `grep -E` で試す。step は `#` で始まらない行の `run:` から探す（または yq で step を引く）。
- 処置: escalated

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
- 処置: fixed D6 仮
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R6. 起動に失敗する試験が、子プロセスの標準入力への書き込みで 1/15 回落ちる
- 成果物: crates/ai-satellite/tests/st27_mcp.rs:39-45（`write_all(...).expect("input")`）
- 根拠: 壊していない状態で `cargo test -q -p ashiato-ai-satellite` を 15 回走らせた。5 回目に `st27_mcp_unreachable_startup_is_rejected` が `panicked at crates/ai-satellite/tests/st27_mcp.rs:44:10` で落ちた（fails=1/15）。44 行目は `write_all` の `expect("input")` で、assert（:49）ではない。起動に失敗する場合、`serve` は標準入力を読む前に終了コード 2 で終わるので、先に終わった子への書き込みが失敗した、と読める（panic の文は写していない）。
  壊す試験の途中でも、壊した所と関係の無いこの起動の試験 3 本が落ちていた（N09 の 1 回目など）。そのため、壊す試験の「落ちた」は、起動の試験だけで落ちたものを数えていない。
- kind: technical
- 提案: 起動に失敗するはずの試験では標準入力を `Stdio::null()` にするか、`write_all` の `BrokenPipe` を許す。CI（Windows の job も同じ crate を走らせる）で赤くなる前に直す。
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R7. 11.1 は `[x]` だが、`tools/check-vulns.sh` の PASS の証跡が無く、今は rc=1
- 成果物: openspec/changes/st27-ai-satellite/tasks.md:132 / openspec/changes/st27-ai-satellite/evidence.jsonl / osv-scanner.toml
- 根拠: `scripts/quiet-run vulns -- tools/check-vulns.sh` が rc=1 で、出力は `Maven org.bouncycastle:bcprov-jdk18on 1.80.2 / 1.81 / 1.79 GHSA-cggx-vw4r-j93f aliases=CVE-2026-12860 severity=8.7` の 3 行だった。11.1 の PASS の証跡は `tools/check-workspace.sh` の 1 行だけで、`grep -c check-vulns evidence.jsonl` = 0。
  原因の依存はこの枝の外にある（`git diff --stat 8e952453d..HEAD -- collector-android` は空）。例外の表 `osv-scanner.toml` にも、`docs/` の下（stories・handoff・changes）にも、この勧告の記載は無い（grep 0 件）。
- kind: technical
- 提案: 11.1 の検証コマンドのうち、証跡の無いものを走らせ直して記録する。依存は AGENTS.md の「依存の脆弱性」の手順で扱う（`--write-locks` で互換の範囲で上げる。上げられなければ、90 日以内の例外の行を足して PR 本文に載せる）。携帯の依存なので、別の change に分けてもよい。その場合は、この change の 11.1 を rc=1 のまま `[x]` にしない。
- 処置: escalated

## R8. 資格情報を標準エラーに出しても、試験も `check-log-private.sh` も落ちない
- 成果物: crates/ai-satellite/src/bin/ashiato-ai.rs:34-35 / crates/ai-satellite/src/lib.rs:1341-1350（`serve_with_state_dir` の標準エラーへの `writeln!`）/ tools/check-log-private.sh（`scan()` の `"/src/bin/" in p` で除外）
- 根拠: 次の 2 つを、それぞれ一時的に足して走らせ、元へ戻した（`git status --porcelain` は空）。
  (a) bin の、資格情報を読んだ直後に `eprintln!("credential={credential}")` → `tools/check-log-private.sh` は rc=0「check-log-private: OK」、`cargo test -p ashiato-ai-satellite` も rc=0（86 本 PASS）。
  (b) lib の `serve_with_state_dir` に `writeln!(std::io::stderr().lock(), "credential={credential}")` → `check-log-private.sh` は rc=0、`cargo test` も 2 回目は rc=0（1 回目は R6 の起動の試験だけが落ちた）。
  `check-log-private.sh` は `src/bin/` を見ないので、AI の衛星のコマンドの入口（`ashiato-ai.rs`。`eprintln!` を使う）は丸ごと検査の外にある。lib の `writeln!(stderr)` は、検査の止める型（`println!`・`eprintln!`・tracing）の外にある。
  tasks の Global Constraints は「資格情報の値…を標準エラー…に出さない」と書く。それなのに、`serve` が起動に成功した経路で標準エラーに値が無いことを見る試験が無い。AI のアプリが MCP のサーバの標準エラーをログに残すと、値はそこに残る。
- kind: technical
- 提案: 起動に成功する `serve` の試験（偽の本体の上で 1 つツールを呼んで終える）で、標準エラーに資格情報の値が無いことを見る。`check-log-private.sh` の対象に `crates/ai-satellite/src/bin` を入れ、`writeln!(…stderr…)` も止める型に足す（またはその行に `// log-ok:` の理由を求める）。
- 処置: escalated

## R9. 「衛星の資格情報」「API キー」で断る試験は、ログインの Cookie も付けたまま送っている
- 成果物: crates/server/src/st27_question_set_tests.rs:78-84（`Ctx::get` は必ず Cookie を付ける）・:200-229（2 つの試験は `c.get(&[("authorization", …)])`）
- 根拠: 2 つの試験は、ログインの印と資格情報を両方付けて 403 を見ている。spec の WHEN は「ローカル AI の有効な資格情報を付けて」「API キーを付けて」（ログインの印は無い）。Cookie を付けない一時的な試験を足して走らせ、元へ戻した。結果は衛星の資格情報だけで `status=403 body=forbidden`、API キーだけで `status=403 body=forbidden` で、実装は spec どおりだった。ただし、今の試験は Cookie の無い経路を観測していない。衛星の資格情報の試験は、spec の「ローカル AI」ではなく `seed_satellite` の試験用の衛星で送っている（`st27_ai_reads_question_set_is_forbidden` は外部 AI の資格情報だけで送り、403 を見ている）。
- kind: technical
- 提案: 2 つの試験を、Cookie を付けない要求に直す（ローカル AI の資格情報は `World::builtin("ashiato.ai-local")` の作り方に揃える）。本文が内部の API のエラーの 1 つの文字列であることも見る。
- 処置: escalated

## R10. Scenario の数と印の置き場が、tasks の申告とずれている
- 成果物: openspec/changes/st27-ai-satellite/tasks.md:13 / crates/ai-satellite/tests/st27_mcp.rs:1251（`st27_continuation_logs_keep_each_period_offset`）/ tools/smoke.d/202612231200_st27-ai-satellite.sh
- 根拠: `grep -c '^#### Scenario:' specs/ai-access/spec.md` は 61（tasks は「ADDED 59 本」と書く）。`続きの呼び出しの行から、元の呼び出しと何件目からが引ける` は、どの Task も名指ししていない（tasks.md で grep 0 件）。その試験の名前は `st27_continuation_` で始まり、どの Task の検証コマンドの絞り（`st27_local_` など）にも入らないので、走るのは crate 全体を走らせたときだけ（壊すと落ちることは M32 で確かめた）。
  smoke の `# Scenario: 名前を指定すると、その名前の資格情報で読む` の下にあるのは `--credential-name external` の確認で、`local-app` を `ローカル AI` として読む確認は次の `# Scenario: AI でない衛星の資格情報では動かない` の下にある。`200 件を越える分は…` の節は、件数と台帳の行だけを見ている。spec の THEN の「同じ識別子は無く」は、本物の本体では見ていない（偽の本体の試験 `st27_tools_read_records_returns_large_results_in_distinct_pages` は見ている）。`python3 scripts/check_scenarios.py . st27-ai-satellite` は `scenarios: OK`。
- kind: daily
- 提案: tasks の本数を 61 に直し、6.1 にその Scenario を名指しして、試験の名前を `st27_local_` に揃える。smoke の印を、その Scenario を見ている節の上へ移す。450 件の節で、3 回分の `id` が重ならないことを `jq` で見る。
- 処置: fixed D9
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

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
- 処置: escalated

## R12. `tools/question-set.sh` は画面のログインの印を curl の引数に置き、ログアウトもしないので、プロセスの一覧からその印を拾える
- 成果物: tools/question-set.sh:73（`curl -sS -f -H "cookie: $cookie" "$server/question-set"`）
- 根拠: パスワードは引数・環境変数に載せないように組んである（`tools/question-set.sh:4`・`:46`）。ところが、ログインで受け取った印は `-H` の引数で渡している。偽の本体（`POST /session` で `Set-Cookie: ashiato_session=SECRETCOOKIE123` を返し、`GET` で 3 秒待つ）に向けて走らせ、その間に `ps -eo user,args` を取ると `curl -sS -f -H cookie: ashiato_session=SECRETCOOKIE123 http://127.0.0.1:18727/question-set …` が出た。`/proc/<pid>/cmdline` は既定で同じ機械の他のアカウントにも見える。台本は最後に `DELETE /session`（`crates/server/src/web_session.rs:1699`。`revoked_at` を付ける）を呼ばない。だから拾われた印は、期限が来るまで画面の全部（記録の中身すべて）を読める（確かさ 4）
- kind: technical
- loss: exported
- 提案: 印は一時フォルダ（`mktemp -d`。0700）の cookie のファイルに書き、curl には `-b <ファイル>` で渡す（または `-H @<ファイル>`）。`trap` の後始末で `DELETE /session` を呼んで取り消す。smoke の ST27 の節で、走っている間の `ps` に印が出ないことを見る。
- 処置: escalated


## /code-review（8e95245..1366a1d）

見た: Claude Code の組み込みの `/code-review`（12 件）。写しは scripts/code_review_record.py

## R13. 本物の滞在では `place_time` がいつも空になり、`day` の場所も出ない。終わりの時刻を `record["end_time"]` だけから読むが、本体が作る `s01-stay` は `end_time` の列を埋めず、終わりを `payload.end` に持つ(`stay_store.rs` の `insert_stay` と `span_of`)。衛星向け API は列の値だけを返すので `null` になり、その滞在を飛ばす。Fix: `end_time` が無ければ `payload.end` を読む。試験と縦串の材料も、本体が作る形(列は空、`payload.end` あり)に直す。
- 成果物: crates/ai-satellite/src/lib.rs:1060
- 根拠: サーバが位置の記録から 9:00〜17:00 の職場の滞在を作った日に `place_time` を呼ぶ。`/satellite/v1/records?kind=stay` は `end_time: null`、`payload.end: "…17:00…"` を返し、`parse_time` が `None` になって飛ばすので `places: []` が返る。縦串は `end_time` の列を手で入れた行を使っているため通ってしまう。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R14. 環境変数にプロキシがあると、資格情報と記録が平文で別の機械へ渡る。ureq 3.4.1 の既定は `Proxy::try_from_env()` で `ALL_PROXY`・`HTTPS_PROXY`・`HTTP_PROXY` を読み、`http_agent` はこれを切っていないので、`validate_server_url` の loopback 検査が意味を失う。Fix: `http_agent` の組み立てに `.proxy(None)` を足し、プロキシの環境変数があっても直接つなぐことを試験で見る。
- 成果物: crates/ai-satellite/src/lib.rs:315
- 根拠: `HTTP_PROXY=http://proxy.corp:3128`(`NO_PROXY` なし)の環境で `ashiato-ai serve --server http://127.0.0.1:8787` を起動する。検査は loopback として通るが、`Authorization: Bearer <資格情報>` 付きのリクエストは proxy.corp へ平文で送られる。プロキシが中継すれば記録もそこを通り、中継できなければ「本体に届かない」で起動しない。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D15
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R15. 画面のログインの印が、同じ機械のほかのアカウントからプロセス一覧で読める。`curl -H "cookie: $cookie"` と引数で渡しており、終わった後もログアウトしないので印は期限まで有効なまま残る。Fix: 0700 の一時フォルダのファイルから `-H @file` か `-b file` で渡し、`cleanup` で `DELETE /session` を呼ぶ。
- 処置: fixed 9.1
- 成果物: tools/question-set.sh:73
- 根拠: 本人が `tools/question-set.sh` を実行している間に、別のアカウントが `ps -eo args` か `/proc/<pid>/cmdline` を読む。`ashiato_session=…` を拾えば、台本が終わった後も画面の全記録を読める。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 2 @2af44830b886b26f6b92f9c5299b55d6af6e14ec）

## R16. Windows 以外では、AI の答えの本文を持つ `ratings.jsonl` と `calls.jsonl` を、ほかのアカウントも読める権限で作る。`append_state_line` の `create_dir_all` と `OpenOptions` は mode を指定せず、umask 任せになっている(資格情報のファイルは 0600)。Fix: unix ではフォルダを 0700、ファイルを 0600 で作り、既存の広い権限も直すか拒否する。
- 処置: fixed D10
- 成果物: crates/ai-satellite/src/lib.rs:651
- 根拠: umask 022 の Linux で `record_rating` を呼ぶ。`~/.local/state/ashiato-ai/ratings.jsonl` が 0644、フォルダが 0755 になり、上位のフォルダを辿れる別のアカウントが、場所や気分を含む答えの文を読める。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R17. 離席から同じウィンドウに戻った後の利用時間が、`pc_app_time` と `day` で丸ごと落ちる。前景の区間を `idle` で切った後、次の `foreground` の記録まで何も数えないが、収集アプリは戻ったときに前景が変わっていなければ新しい `foreground` を出さない(`engine.rs` の `observe_foreground`)。Fix: `transition: leave` の `range_end` から直前の前景の区間を再開する。spec の数え方の文も合わせて直す。
- 処置: fixed D6 仮
- 成果物: crates/ai-satellite/src/lib.rs:1173
- 根拠: 9:00 にエディタを前景にし、9:10〜9:20 に離席、戻って同じウィンドウのまま 10:00 まで作業して 10:00 に別のアプリへ移る。記録は 9:00 の foreground、9:10 の idle enter と leave、10:00 の foreground だけなので、エディタは 50 分ではなく 10 分と返る。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R18. `to` に日付を渡すと、その日の記録が黙って抜ける。`normalize_period` は `to` の日付をその日の 0 時にするが、spec は日付を「その日の 0 時から次の日の 0 時」と決めている。`tools/list` の説明にも `to` の日を含まないとは書かれていない。Fix: `to` が日付なら次の日の 0 時にする。含まない扱いを残すなら、各ツールの `inputSchema` の説明にそう書く。
- 処置: fixed D6 仮
- 成果物: crates/ai-satellite/src/lib.rs:81
- 根拠: 「9 月 1 日から 7 日」と聞かれた AI が `site_visits` を `from=2026-09-01`・`to=2026-09-07` で呼ぶと、7 日の訪問が入らない 6 日分が何の断りもなく返る。1 日だけのつもりで `from` と `to` を同じ日にすると「期間の終わりは始まりより後でなければなりません」で失敗する。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R19. 1 年以上前に登録した場所だけを使っていると、`/question-set` が QS-1・QS-3・QS-4 をずっと「不足: place」と返す。`kind_state` はどの種類にも「出来事の時刻が直近 365 日」を当てるが、場所の記録の時刻は登録や編集をした時刻で、滞在しても増えない。Fix: `place` は日数で切らず、消していない場所の記録があるかで判定する。
- 処置: fixed D11
- 成果物: crates/server/src/question_set.rs:87
- 根拠: 自宅と職場を 400 日前に登録し、以後は編集していない。滞在と主観は毎日ある。それでも `place.collected` が false になり、QS-1 の `complete` が false になる。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R20. `stay` は承認済みで `place` だけ未承認のとき、滞在の時間がまったく返らない。`place_time` は滞在を読めた後でも、`stays()` の `not_approved` で全体をエラーにし、`day` はそれを受けて `places: []` にする。spec の「その種類を除いた材料でまとめる」に反する。Fix: `place` の未承認だけを受け止め、名前なしの滞在として時間を返し、応答に `place` が承認されていないと書く。
- 処置: fixed D6 仮
- 成果物: crates/ai-satellite/src/lib.rs:1044
- 根拠: 本人がローカル AI の `place` の承認だけを取り消し、`stay` は残す。`place_time` は「place は、この AI に承認されていない」のエラーだけを返し、`day` は 8 時間の滞在がある日でも `places` が空になる。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R21. `day` の一覧が 200 行で切られても、AI には全部に見える。`cap_rows` が付けた「残りがある」印(`next_page`)を、`day` は `places`・`apps`・`sites` の配列だけを取り出すときに捨てている。spec は残りがあることを返すよう求めている。Fix: 一覧ごとに、切ったことを示す欄を `day` の応答へ写す。
- 処置: fixed D6 仮
- 成果物: crates/ai-satellite/src/lib.rs:1317
- 根拠: 1 日に 250 のホスト名を訪れた日に `day` を呼ぶ。`sites` は 200 行で、残り 50 行があることはどこにも出ない。同じ期間の `site_visits` なら `next_page: {"remaining":true}` が付く。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R22. 空の入力で `credential set` を実行すると、保存済みの資格情報が空の値で上書きされ、成功(終了コード 0)と返る。`line.trim()` の結果が空かどうかを見ずに保存している。発行した値は 1 回しか表示されないので、元に戻すには再発行が要る。Fix: 空なら保存せずにエラーで終える。
- 処置: fixed 2.1
- 成果物: crates/ai-satellite/src/bin/ashiato-ai.rs:29
- 根拠: `ashiato-ai credential set </dev/null` を実行するか、端末で貼り付けに失敗したまま Enter を押す。有効だった `default` の資格情報が消え、次の `serve` は「資格情報が認められない」で起動しない。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）

## R23. JSON-RPC のバッチ(配列)を送ると応答が 1 つも返らず、相手は待ち続ける。`dispatch` は配列に `id` が無いので通知とみなして `Null` を返すが、`initialize` で受け入れる版 `2025-03-26` はバッチの受信を必須にしている。Fix: 配列なら要素ごとに処理して応答の配列を返すか、`2025-03-26` を受け入れる版から外して配列に `-32600` を返す。
- 処置: fixed D4 仮
- 成果物: crates/ai-satellite/src/lib.rs:553
- 根拠: `2025-03-26` で接続したクライアントが `[{"jsonrpc":"2.0","id":1,"method":"tools/list"},{"jsonrpc":"2.0","id":2,"method":"ping"}]` を 1 行で送る。標準出力には何も出ず、クライアントは時間切れになる。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R24. 採点が保存されたのに、AI には失敗と伝わることがある。`record_rating` は先に `ratings.jsonl` へ書き、その後の `calls.jsonl` への追記が失敗すると `dispatch` が全体をエラーにする。追記のみのファイルなので、AI がやり直すと同じ採点が重なって残る。Fix: 採点を書く前にログへ書けることを確かめるか、採点に識別子を付けて重複を見分けられるようにする。
- 処置: fixed D9
- 成果物: crates/ai-satellite/src/lib.rs:570
- 根拠: `calls.jsonl` だけが書き込めない(読み取り専用、または別のプログラムが掴んでいる)状態で QS-1 に 4 点を付ける。`ratings.jsonl` に 1 行足された後「手元のログに書けないため、記録を返せない」が返り、AI が再試行するたびに同じ採点が 1 行ずつ増える。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

# ST27 code-verify 2 回目（HEAD a242fd81e。前回の HEAD 688c744b8 から）

## 申告と実測

申告: 機械の Task 13/13 が `[x]`（1.1〜11.1・13.1・14.1。人間の確認待ち 12.1〜12.3 は `[ ]`）。CI 全緑の申告は無い（枝は origin に無い）。

| 項目 | 検証コマンド（tasks.md の本文） | 申告 | 実測（この席で実行） |
|---|---|---|---|
| 1.1 | `./tools/check-winsvc-credential-test.sh` / windows-gnu の clippy（winsvc） / `check-unsafe-scope` | `[x]` | rc=0 / rc=0 / rc=0。ただし台本は前回から変わっておらず、`delete_generic` を壊しても rc=0（R26） |
| 2.1 | `st27_cli_` ≥10 ほか | `[x]` | 10 本 PASS。一致 |
| 3.1 | `st27_mcp_` ≥9 | `[x]` | 18 本 PASS。crate 全体を 20 回まわして落ちたのは 0 回（前回の R6 は解消）。一致 |
| 4.1 | `st27_tools_` ≥11 | `[x]` | 22 本 PASS。一致 |
| 5.1 | `st27_sum_` ≥15 | `[x]` | 26 本 PASS。一致 |
| 6.1 | `st27_local_` ≥12 | `[x]` | 16 本 PASS。一致 |
| 7.1 | `st27_question_set_` ≥10 / `check-openapi` / `check-satellite-contract` | `[x]` | 13 本 PASS / rc=0 / rc=0。一致 |
| 8.1 | `st27_ai_reads_` ≥4 / `ch48_` ≥5 | `[x]` | 4 本 / 6 本 PASS。一致 |
| 9.1 | `tools/smoke.sh` / `check-shared-appends` | `[x]` | rc=0（ST27 の節は全部 OK）/ rc=0。一致 |
| 10.1 | `tools/check-st27-task-10.sh` / windows-gnu の clippy（2 crate） | `[x]` | **rc=1** / rc=0（R25） |
| 11.1 | `tools/check-workspace.sh` / 絞った検証 / 検査 8 本と `check_scenarios.py` / `smoke.sh` / `check-vulns.sh` | `[x]` | rc=0（952 秒）/ PASS / rc=0（`scenarios: OK`）/ rc=0 / rc=0。一致（前回の R7 は解消） |
| 13.1 | `check-vulns` / `check-gradle-locks` / `:app:assembleDebug :app:testDebugUnitTest` / ロックの grep | `[x]` | rc=0（6 秒）/ rc=0 / rc=0（130 秒）/ rc=0。一致 |
| 14.1 | `st27_question_set_` と `--list` / `st27_sum_` と 3 本の `--list` / `check_scenarios` | `[x]` | rc=0 / rc=0 / rc=0。一致 |

実測: **不一致 2 件**（10.1 は今 rc=1。1.1 の検証は振る舞いを守っておらず、`plan_fix.py check` が 1.1 と 10.1 で rc=1）。ほかに、settle で決めた直し（deep-answers-4）のうち入っていないもの・試験の無いもの、直しで入った spec に無い振る舞いが 6 件ある。

手 1: 指摘なし（確かめた範囲: Task 14 の試験の期待値 45・20・10 分、滞在 480 分、`to=2026-09-07` が `2026-09-08T00:00:00+09:00` になることを python の `datetime` で計算し直して一致。試験の `00:00Z` は spec の「9:00」（日本時間）と同じ時刻）

手 2: 下の R26・R27・R29・R30。複製（`git archive HEAD`）の上で直しを 1 つずつ外し、そのたびに元へ戻した。
- 落ちた: `payload.end` の読み（R13）・`to` の日付 +1 日（R18）・離席の間の前景（M17）・`range_end` からの再開（M18）・60 分の区切り（M19）・`place` の 365 日の例外（14.1。`st27_question_set_old_place_is_collected` が落ちた）・携帯のロックを 1.81 に戻す（13.1 の grep が rc=1、`check-vulns.sh` が rc=1 で `GHSA-cggx-vw4r-j93f` ほか 4 件）
- 通った: R26〜R30 に書いたもの
- 等価として外した壊し方が 2 つある。ファイルの mode を `0o644` で作る壊し方は、直後の `set_permissions(0o600)` が直す。enter と leave の並べ替えを外す壊し方は、どちらが先に来ても結果が同じ
- `tools/question-set.sh` の直し（前回の R12・R15）は動きで確かめた。偽の本体（`Set-Cookie` に乱数の印を返す）に向けて走らせ、要求の間の `ps -eo args` に印は 0 件だった。GET と `DELETE /session` は印を持って届き、DELETE が 500 のときは rc=0 で、標準エラーに「ログアウトできませんでした」を出した。空の入力の `credential set` は HEAD の実物で rc=1（「資格情報は空にできません」）になり、元の値が残った

手 3: 指摘なし（確かめた範囲: `python3 scripts/check_scenarios.py . st27-ai-satellite` は `scenarios: OK`。`grep -c '^#### Scenario:' specs/ai-access/spec.md` は 65 で、tasks の「ADDED 65 本」と一致する。Task 14 で足した 4 本の Scenario は、spec の GIVEN の時刻と THEN の分数を試験の材料と assert に照らして一致を確かめた。そのうち 3 本は、外すと落ちる壊し方（M17・M18・14.1 の place）で観測を確かめた。`収集から外した窓の後は…` は、もとから成り立つ振る舞いの試験。spec の差分（`git diff 688c744b8..HEAD -- specs/`）は `pc_app_time` の離席の文・`collected` の `place` の例外と、その 4 本の Scenario だけだった。前回の R10 のうち縦串の分は直っていない。`tools/smoke.d/202612231200_st27-ai-satellite.sh` は差分に無く、印の位置と 450 件の `id` の重なりはそのまま。前回の R10 の範囲なので再掲しない）

手 4: 指摘なし（確かめた範囲: 本人の答え Q1〜Q4 の値。Q4 の `--as` を作らないことは `st27_cli_rejects_as_argument`、役が `me` の識別子だけで決まることは `st27_mcp_local_role_is_in_whoami_response`、Q3 の 8 種類は `st38_registry_tests.rs:472` の `count(EXTERNAL_AI) == 8`。どれも今もある。R7〜R12 の答えは本人ではなく AI の判断なので、手 4 ではなく R27〜R29 で扱った）

手 5: R25・R26（ほかの `[x]` は、本文のコマンドが実在し rc=0 で、`-- --list` の本数も下限以上）

手 6: R31・R32。ほかは指摘なし（確かめた範囲: 採点の書き込みを先に開いて確かめる直しは、開いた後で `calls.jsonl` への追記が失敗する経路（ディスクの空きなど）を残す。ただし壊さないと再現できず、実行していないので指摘にしない。`pc_app_time` で `range_end` が読めない leave の後は、次の前景まで数えない。数えない側に倒れるので、記録は失われない）

手 7: 該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/st27-ai-satellite` は `[]`。correction-review.md は追記していない。前回の 1.1・10.1 の「落ちなかった」が残り、`plan_fix.py check` は rc=1。R26 に書いた）

## R25. 10.1 は `[x]` だが、検証の台本 `tools/check-st27-task-10.sh` は今の HEAD で必ず rc=1 になる
- 成果物: tools/check-st27-task-10.sh:6-12（2eedf7eed で書き換え）/ .github/workflows/ci.yml:310・:368・:373 / openspec/changes/st27-ai-satellite/evidence.jsonl
- 根拠: `tools/check-st27-task-10.sh` は rc=1 で、`set -e` により最初の条件で止まる。条件を 1 つずつ走らせると、`run:` の行から探す 3 条件は全部 rc=1 になった。
  - `cargo test -p ashiato-winsvc --lib st27_cred_`（ci.yml:368）と `cargo test -p ashiato-ai-satellite`（:373）は `run: |` の中の行で、`^[[:space:]]+run:` の行に入らない
  - clippy（:310）は `      - run:` の形で、`-` があるので `^[[:space:]]+run:` に当たらない
  - 旗の条件は `filters:` から取り出す。ところが `grep -c 'filters:' ci.yml` は 0 で、旗は `has '^(crates/|Cargo\.)…'`（:103）の形で書かれている
  - 10.1 の PASS の証跡は a97896f1b のもの（evidence.jsonl の最後の 10.1）で、台本を書き換えた 2eedf7eed より前にある。書き換えた後の台本は一度も PASS していない
  - ci.yml 自体は 10.1 の中身を持っている（:310・:368・:373・:103）。落ちているのは検証のほう
- kind: technical
- 提案: step は `run:` の塊ごとに（`yq` か、`run: |` の続きの行も含めて）読み、旗は `has '…'` の正規表現を取り出して、`crates/ai-satellite/src/lib.rs` と `crates/winsvc/src/credential.rs` に当てる。直したら、ci.yml:103 を狭める壊し方で rc≠0 になることを確かめる。そのうえで `plan_fix` の訂正として通し、correction-review に「落ちた」を残す（R26 も同じ扱い）。
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 6 @c328e48f65999dc7f4b822015327257cd9fbfcba）

## R26. 1.1 の検証は前回から変わっておらず、資格情報を消す処理を壊しても rc=0 のまま。`plan_fix.py check` は 1.1 と 10.1 で落ちる
- 成果物: tools/check-winsvc-credential-test.sh:7（Linux では `--no-run`）/ crates/winsvc/src/credential.rs:81 / openspec/changes/st27-ai-satellite/correction-review.md
- 根拠: `git diff --stat 688c744b8..HEAD -- tools/check-winsvc-credential-test.sh crates/winsvc` は空だった。複製で `delete_generic` の先頭に `if !target.is_empty() { return Ok(()); }` を足して台本を走らせると、rc=0 で、出力は `Executable unittests … ashiato_winsvc-….exe`（組み立てだけ）だった。
  `python3 scripts/plan_fix.py check openspec/changes/st27-ai-satellite` は rc=1 で、`[FAIL] 1.1 …: 壊しても新しいコマンドが落ちなかった` と `[FAIL] 10.1 …` を出した。`deep-answers-4.txt` の「R3・R4」の行は、壊すと落ちる検証に直して plan_fix で差し替えると決めている。1.1 は手付かずのままで、10.1 は台本を差し替えずに中身だけを書き換えている（R25）。どちらも、merge gate を通らない
- kind: premise
- 提案: 1.1 の完了の証跡を、CI の Windows の job で `st27_cred_` が 1 本以上走った結果に結ぶ。手元で振る舞いを確かめたいなら、`wine` で `.exe` を走らせる。Linux の台本は「組み立ての確認」と名前と出力で明示し、振る舞いの検証とは呼ばない。plan_fix で訂正を出し直し、壊して落ちる結果を correction-review に残す。
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 5 @ad68516f6b6a165015eff7748be9cc522d9ec807）

## R27. settle の答え R8（資格情報を標準エラーに出さない検査）が入っておらず、bin で資格情報を `eprintln!` しても検査も試験も通る
- 成果物: tools/check-log-private.sh:269（`"/src/bin/" in p` で除外）/ crates/ai-satellite/src/bin/ashiato-ai.rs:38-41 / crates/ai-satellite/src/lib.rs:1455（標準エラーへの `writeln!`）
- 根拠: `git diff 688c744b8..HEAD --stat` に `tools/check-log-private.sh` は無く、`grep -n ai-satellite tools/check-log-private.sh` も 0 件だった。作業木で、bin が資格情報を読んだ直後（ashiato-ai.rs:39 の後、`if let Some(state_dir)` の前。serve の試験は `--state-dir` を付けてこの行を通る。st27_mcp.rs:32）に `eprintln!("credential={credential}")` を足して確かめ、元へ戻した。`tools/check-log-private.sh` は rc=0（`check-log-private: OK`）で、`cargo test -p ashiato-ai-satellite` も rc=0（10 + 83 本 PASS）だった。`deep-answers-4.txt` の R8 は、次の 3 つをすると決めている。
  - `crates/ai-satellite/src/bin` を検査の対象に入れる
  - `writeln!` も止める型に足す
  - 起動に成功する serve の試験で、標準エラーに値が無いことを見る

  3 つとも入っていない
- kind: technical
- 提案: 答えのとおりに入れる（運用上要る出力は `// log-ok:` で 1 か所ずつ許す）。入れたら、上と同じ `eprintln!` の壊し方で、検査と試験の両方が落ちることを確かめる。
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R28. settle の答え R9（Cookie を付けずに 403 を見る）が入っておらず、2 つの試験は今もログインの Cookie を付けて送る
- 成果物: crates/server/src/st27_question_set_tests.rs:78-84（`Ctx::get` は必ず `cookie` を付ける）・:219-229（`st27_question_set_rejects_satellite_credential`）・:232-252（`st27_question_set_rejects_missing_cookie_and_api_key` の後半）
- 根拠: `git diff 688c744b8..HEAD -- crates/server/src/st27_question_set_tests.rs` の変更は、`st27_question_set_old_place_is_collected` を足しただけだった。2 つの試験は今も `c.get(&[("authorization", …)])` で送っていて、`Ctx::get` はそこに必ずログインの Cookie を足す（:79-83 を読んだ）。答えは次の 2 つを決めている。
  - Cookie を付けず、ローカル AI の資格情報だけ・API キーだけの要求にする
  - 403 と、本文が内部の API のエラーの文字列であることを見る

  spec の WHEN（Cookie 無し）の経路は、どの試験も観測していない
- kind: technical
- 提案: 答えのとおり、この 2 本だけを Cookie 無しの要求に直す（ローカル AI は `World::builtin("ashiato.ai-local")` の作り方に揃える）。
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）

## R29. 指摘の直し 8 つに試験が無く、外しても全部の試験が通る（答えは「直しを外すと落ちる試験を 1 本ずつ足す」）
- 成果物: crates/ai-satellite/src/lib.rs:322・:590・:692・:492・:628・:1431・:1107・:1426 / crates/ai-satellite/src/bin/ashiato-ai.rs:29 / crates/ai-satellite/tests/st27_mcp.rs・st27_cli.rs
- 根拠: 複製で 1 つずつ外して `cargo test -p ashiato-ai-satellite`（93 本）を走らせ、そのたびに戻した。次の壊し方は、どれも rc=0 で全部の試験が通った。
  - R14: `.proxy(None)` を消す（:322）
  - R23: 配列の受け付けを消す（:590）
  - R24: 採点の前の `ensure_state_files_writable` を消す（:692）
  - R11/R16: フォルダの権限を `0o700` に直す処理を消す（:492）。ファイルの側を直す処理（:509）を消す壊し方も通った。tests には mode を見る試験が無く、`st27_cli_rejects_broad_credential_permissions` は資格情報のファイルを見ている
  - R1: 成功の本文の `[… として読んだ]`（:628）を消す。エラーの本文のもの（:1431）を消す壊し方も、別々に試して通った。`grep -n 'として読んだ' crates/ai-satellite/tests/*.rs` は 0 件
  - R20: `place` だけが未承認のときの受け止め（:1107）を消す
  - R21: `day` の `places_next_page`（:1426）を消す。`pc_apps_next_page` を消す壊し方も通った
  - R22: bin の空の資格情報の検査（ashiato-ai.rs:29）を外す

  `deep-answers-4.txt` は、R14・R20・R21・R22・R23・R24 に「直しを外すと落ちる試験を 1 本ずつ」、R11 に「権限が直ることを stat で見る試験」を足すと決めている。R1（処置 fixed D5）の前回の提案も、「`content[].text` に役があることを見る試験」だった
- kind: technical
- 提案: 上の壊し方のそれぞれで落ちる試験を足す（プロキシの環境変数を立てて試験用のサーバに直接届くこと、配列で応答の配列が返ること、`calls.jsonl` が書けないとき `ratings.jsonl` が増えないこと、umask の広い状態で作った後の stat、`content[0].text` の役の文字、`place` だけ 403 のときの `place_time` の行と `not_approved`、201 行で `day` の `*_next_page`、空の入力の `credential set` が rc≠0 で元の値が残ること）。
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R30. 前回 R5 の境い目の値は、今も書き換えると全部の試験が通る
- 成果物: crates/ai-satellite/src/lib.rs:63（`_ => 366`）・:675（`1..=5`）/ crates/server/src/question_set.rs:93（外部 AI の `a.revoked_at IS NULL`）/ crates/server/src/st27_question_set_tests.rs:361-377
- 根拠: 複製で次の壊し方を 1 つずつ試した。どれも rc=0 だった（ai-satellite は 93 本、`st27_question_set_` は 13 本 PASS）。
  - `_ => 366` → `367`
  - `1..=5` → `0..=5`
  - 外部 AI の承認の `a.revoked_at IS NULL` を消す

  取り消しの試験（:361）は、今もローカル AI の `stay` しか取り消していない。R5 の処置は `fixed D6 仮` だが、`git diff 688c744b8..HEAD` に境い目の試験は足されていない。前回の 7 件のうち、366→365・`stay_places` と `place_time` の 366・`day` の 2 日の 4 件は走らせ直していない（境い目の試験が足されていないことは、差分を読んで確かめた）
- kind: technical
- 提案: 前回の R5 の提案のとおり、次の境い目の試験を足す。
  - 366 日ちょうどは通り、366 日 + 1 秒は本体へ出さずに断る
  - 点 0 を断る
  - 外部 AI の承認を取り消すと `external_ai` が偽になる
- 処置: fixed D6 仮
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R31. 空の配列と通知だけの配列に、応答として `[]` を書き出す
- 成果物: crates/ai-satellite/src/lib.rs:590-599（配列の受け付け）・:1474（`if !response.is_null()` だけで書き出す）
- 根拠: 一時の試験で `SatelliteSession::dispatch` を呼んだ。`[]` は `[]` を、`[{"jsonrpc":"2.0","method":"notifications/initialized"}]` も `[]` を、入れ子の `[[{…"ping"}]]` は `[[{"id":1,…}]]` を返した。`target/debug/ashiato-ai serve` を偽の本体（`me` だけを返す）に向けて、`[]`・通知だけの配列・`ping` の 3 行を流した。標準出力は `[]`・`[]`・`{"id":9,…}` で、rc=0 だった（serve の繰り返しは null だけを飛ばす。lib.rs:1474）。JSON-RPC 2.0 は、空の配列には Invalid Request を 1 つ返し、通知だけの配列には何も返さない、と決めている。厳しい相手は `id` の無い `[]` を読めないおそれがある（Claude Desktop で配列を送るかは見ていない）
- kind: technical
- 提案: 空の配列は `-32600` を 1 つ返す。応答の配列が空なら何も書かない。要素が配列なら `-32600` を返す。R29 の配列の試験に、この 3 つを含める。
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）


## R32. 登録した場所に当たらない滞在を、`place` が承認済みでも「名前のない場所」の 1 行にまとめて返す（spec にも試験にも無い）
- 成果物: crates/ai-satellite/src/lib.rs:1137-1140（`unwrap_or((Value::Null, "名前のない場所"))`）/ openspec/changes/st27-ai-satellite/specs/ai-access/spec.md:246（`place_time` は「場所ごとに合計」）
- 根拠: 前回の HEAD では、場所に当たらない滞在は `continue` で飛ばしていた（688c744b8 の lib.rs:1069-1072）。R20 の直しで、`place` が未承認のときだけでなく、いつでも「名前のない場所」へ足す形になった。作業木に一時的な試験を置いて確かめ、元へ戻した。試験の材料は、`place` 承認済みで `stay-places` が空、`s01-stay` の滞在 1 件（2 時間）。`place_time` の応答は `{"places":[{"days":1,"minutes":120,"place_name":"名前のない場所"}],"not_approved":[]}` だった。どこにも登録していない滞在が全部 1 つの「場所」として合計され、`not_approved` は空なので、AI は「名前のない場所」という 1 か所に居たと読みうる。`grep -rn 名前のない場所` は specs・design・tests のどれにも当たらない。R29 の M10（:1107 を消す）が通ったように、この経路を固定する試験も無い
- kind: technical
- 提案: 「名前のない場所」へ足すのは `place` が未承認のときだけにし、承認済みで当たらない滞在は今までどおり数えない。両方を残すなら、場所に当たらない滞在の扱いを spec の `place_time`・`day` の文と Scenario に書き、試験で固定する。
- 処置: fixed D8 仮
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## code-verify の結論
- 結論: 不一致（2 件。R25・R26）。ほかに、settle の答えが入っていないもの・直しに試験の無いもの・直しで入った spec に無い振る舞いが 6 件ある（R27〜R32）。前回の R6・R7・R12・R13・R15・R18 と、Task 13・14 の守りは、実測で解消を確かめた
- 確かめた範囲: tasks の 13 項目の検証コマンドを全部実行した（`check-workspace.sh` 952 秒、`smoke.sh`、`check-vulns`・`check-gradle-locks`、Android の `assembleDebug` と `testDebugUnitTest`、検査 8 本と `check_scenarios`、windows-gnu の clippy 2 本、`check-shared-appends`）。試験の本数は `-- --list` で数えた。直しと決めた値は、HEAD の複製で 25 通りに壊した（落ちた 7・通った 16・等価 2。bin の `eprintln!`・ロックの版・`delete_generic` を含む）。`question-set.sh` は偽の本体で走らせ、ps と DELETE を見た。空の資格情報・バッチの応答・場所に当たらない滞在は、実物か一時的な試験で確かめた。crate の試験は 20 回まわした。期待値は python で計算し直した。`plan_fix.py pending` と `check` も走らせた
- 見ていない範囲: Windows の実機と CI（枝は push されておらず CI は 0 回。`st27_cred_` はまだどこでも走っていない）。Claude Desktop での見え方と P8・P9（12.1）。本番の DB（12.2・12.3）。携帯の `:app:assembleRelease` と計測テスト。smoke に `question-set.sh` の印とログアウトを見る守りは無く、動きを手で確かめただけで、壊して確かめてはいない。1 回目の `check-workspace.sh` は、先に走らせた `smoke.sh` が終わりに DB を止めた（コンテナが消えた）ため rc=101 になった。DB を起こして役を整え直した後の 2 回目を証跡にした
- 範囲判定: 全量（理由: 差分が `collector-android` の gradle の組み立て定義・2 つのロックファイル・`osv-scanner.toml`（設定）に触れる）

## security review（8e95245..ed87305）

見た経路: 端末・画面 → `GET /question-set`（`api_router` の `route_layer(access_log::middleware)` の内側。`crates/server/src/lib.rs:5323`・`access_log.rs:273-345`）→ 認証なし 401・API の合言葉 403・衛星の資格情報 403・ログインの印で 200（真偽だけで件数・時刻なし）（4）
- `tools/question-set.sh` → パスワードは stdin → jq → 一時ファイル、Cookie はヘッダのファイルで curl に渡し、終わりに `DELETE /session`（2。`tools/question-set.sh:33-78`）
- `ashiato-ai serve --server <URL>` → `validate_server_url`（https は何でも、http は `127.0.0.1`・`::1`・`localhost` だけ）→ ureq（`proxy(None)`・platform-verifier）→ `Authorization: Bearer` で `/satellite/v1/*` だけを読む（4）
- 検査をすり抜ける URL: `http://<外>\@127.0.0.1/` と `http://<外>%3A<port>@localhost` は `validate_server_url` を通るが、ureq が解析で断り、外の待ち受け（127.0.0.2）には何も届かない（4。下の台本）
- 本体が 302 で別の待ち受けへ転送 → 転送先へは `Authorization` を付けない（ureq の既定）（4。下の台本）
- AI の引数 → `SatelliteSession::dispatch` → `log_call` → `calls.jsonl`（R33）（4）
- `record_rating` → `ratings.jsonl` に答えの文（spec の約束どおり。本体で記録を消しても、この写しは手元に残る。合意の IMP-02・価値観 2 の範囲で、新しい指摘にはしない）（2。`crates/ai-satellite/src/lib.rs:659-695`）
- 資格情報: Windows は `ashiato-ai/<名前>`（名前は `[a-z0-9-]{1,32}` で検査）で資格情報マネージャ、ほかは 0600 のファイル（権限が広ければ読まない）。標準エラーへは手元のフォルダの絶対パスだけ（2。`lib.rs:1531-1642`・`bin/ashiato-ai.rs:7-12`）
- 足した依存: `rpassword 7`・ureq 3 の features はどちらも workspace の既存の crate と同じ名前・同じ指定。BouncyCastle は 1.79〜1.81 → 1.85 へ上げ、例外の表の行を消しただけ（2。`git diff` の `Cargo.lock`・`gradle.lockfile`）
安全の決め手: 新しい入口 `/question-set` は `api_router` の中にあり、`route_layer` の `access_log::middleware` の素通しの一覧（`access_log.rs:281-292`）に載っていないので、ログインの印でなければ 401/403 になる —— 確かさ 4。`scripts/quiet-run st27sec -- cargo test -p ashiato-server st27_` で 17 本が通った（`st27_question_set_rejects_missing_cookie_and_api_key`（印なし 401・API の合言葉 403）・`st27_question_set_rejects_satellite_credential`・`st27_ai_reads_question_set_is_forbidden` を含む）。AI の衛星の資格情報が平文で loopback の外に出ないことは、使い捨ての crate（`/tmp/st27sec`。本物の `ashiato_ai_satellite::connect` を呼ぶ）で 127.0.0.2 に待ち受けて確かめた: 検査を通さない対照では `authorization: Bearer SECRET-TOKEN` が届き、バックスラッシュの URL は検査を通るが何も届かず、302 で転送された先には `GET` だけが届いて `authorization` の行は無かった
見ていない範囲: Windows の実機（資格情報マネージャの読み書き・`%USERPROFILE%\ashiato-ai` の ACL）、Claude Desktop が `inputSchema` の外の引数を送るかどうか、BouncyCastle 1.85 の中身（版の上げだけを見た）

## R33. AI が渡した引数を検査せずに丸ごと `calls.jsonl` に書くので、スキーマの外の欄や期間の欄に入れた文が手元のログに残る
- 成果物: `crates/ai-satellite/src/lib.rs`
- 根拠: `log_call` が `record_rating` 以外の引数を `args.clone()` でそのまま書く（`crates/ai-satellite/src/lib.rs:727-737`）。ツールの側も、`inputSchema` の `additionalProperties:false` の外にある欄を断らない（`read_records` は `kind`・`from`・`to`・`next_page` だけを読む。`lib.rs:800-812`）。使い捨ての crate（`/tmp/st27sec`）で、偽の本体に `connect_with_state_dir` してから `dispatch` を 2 回呼んだ: `read_records` に `{"kind":"location","from":"2026-11-05","answer":"PRIVATE-PROBE 自宅に一番長く居た"}` を渡すと `isError=false` が返り、`calls.jsonl` に `"args":{"answer":"PRIVATE-PROBE 自宅に一番長く居た",…}` が書かれた。`stay_places` の `from` に `"PRIVATE-PROBE2 渋谷のカフェ"` を渡すと `invalid_arguments` で断られたが、その文も `"args":{"from":"PRIVATE-PROBE2 渋谷のカフェ"}` として書かれた。AI は読んだ記録（場所の名前・本文）を会話に持っているので、spec の「ログに、記録の中身・場所の名前・まとめた値…を書かない」（`specs/ai-access/spec.md:366`）を、AI の書き方しだいで破れる。`record_rating` で答えの文をわざわざ落としている（`lib.rs:733-735`）のに、ほかのツールでは同じ文が残る。このファイルは本体の削除が届かない写しになる（確かさ 4）
- kind: technical
- 提案: `log_call` で、ツールごとにスキーマにある欄（`kind`・`from`・`to`・`next_page` の offset）だけを拾って書く。`from`・`to` は `normalize_period` を通った値だけを書き、通らなかったときは書かない。あわせて、スキーマの外の欄が来たら `invalid_arguments` で断る。`PRIVATE-PROBE` を外の欄と `from` に入れて `calls.jsonl` に出ないことを見る試験を足す
- 処置: fixed D9
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## /code-review（8e95245..7c49f87）

見た: Claude Code の組み込みの `/code-review`（9 件）。写しは scripts/code_review_record.py

## R34. [security] Text the AI puts in tool arguments, such as place names or record contents, is stored permanently in `calls.jsonl`. `log_call` writes `args.clone()` for every tool except `record_rating`, and no tool rejects keys outside its schema. `record_rating` also logs an unvalidated `question`. Fix: log only the validated schema fields for each tool, and reject unknown keys with `invalid_arguments`.
- 成果物: crates/ai-satellite/src/lib.rs:736
- 根拠: The AI calls `read_records` with `{"kind":"location","from":"2026-11-05","answer":"自宅に一番長く居た"}`, or `stay_places` with `from` set to a place name. The text is appended verbatim to the append-only log. The spec says the log must never contain record contents or place names, and deleting records on the server does not remove this copy.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D9
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R35. PC app time is under-counted at the start of the period, and the response does not say so. `pc_app_time` (also used by `day`) reads window records only from `from`. It therefore misses a foreground app that started before `from`, and an idle `leave` record, whose event time is the start of the idle. Fix: read from before `from` and clip to the period as `place_time` does, or at least state the limitation in the note.
- 成果物: crates/ai-satellite/src/lib.rs:1230
- 根拠: The PC goes idle at 23:50 with an editor in front, and the user returns at 08:00 to the same window and works until 09:00. The `leave` record has event_time 23:50 the previous day and the collector emits no new foreground record. `day` for that date therefore omits the 08:00-09:00 editor time.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D6 仮
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R36. `place_periods` can return an unlimited number of rows to the AI. It passes the server body straight through, and that endpoint is not paged and includes every unnamed place over the whole history. The spec caps every tool response at 200 rows with a continuation. Fix: cap the rows at `PAGE_SIZE` and return a continuation token or a remaining marker.
- 成果物: crates/ai-satellite/src/lib.rs:1028
- 根拠: A user with years of history has 600 registered and unnamed places. One `place_periods` call sends all 600 rows to the external AI provider with no `next_page`, which breaks the 200-row limit and uses up the AI quota.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D6 仮
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R37. The Task 10 verification script always fails on the current tree (it exits 1 when run). It greps for lines matching `^[[:space:]]+run:`, but the workflow uses `- run:` and multi-line `run: |` blocks. It also looks for a `filters:` key that `ci.yml` does not have. Fix: parse the run blocks including their continuation lines, and test the paths against the regex in the `has '...'` line that sets `windows`.
- 成果物: tools/check-st27-task-10.sh:6
- 根拠: Running `tools/check-st27-task-10.sh`, the verification command in tasks.md 10.1, returns rc=1 even though `ci.yml` contains the required steps. Task 10.1 can never be re-verified, and a real regression in the CI wiring looks the same as today's failure.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）

## R38. A JSON-RPC batch holding only notifications, or an empty batch, gets `[]` written to stdout. `dispatch` always returns an array for array input, and `serve` suppresses only `null`. JSON-RPC requires no response for a notification-only batch and a single `-32600` error for an empty one. Fix: return `Null` when no responses remain, and an Invalid Request error for an empty array.
- 成果物: crates/ai-satellite/src/lib.rs:591
- 根拠: A client on protocol 2025-03-26 sends `[{"jsonrpc":"2.0","method":"notifications/initialized"}]`. The server prints `[]`, an invalid message that a strict client may treat as a protocol error and disconnect on.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R39. Stays that match no place appear as `名前のない場所` even when `place` is approved, and different unnamed places get identical labels. `place_time` uses this fallback for every missing or null name and returns neither `place_kind` nor an id. Fix: use the missing-stay fallback only when `place` is not approved, and return `place_kind` or an identifier so the rows can be told apart.
- 成果物: crates/ai-satellite/src/lib.rs:1140
- 根拠: A user spends 5 hours at one unregistered location and 3 hours at another. `place_time` returns two rows that are both named `名前のない場所`, with `not_approved` empty. The AI can add them up or describe them as one place, which gives a wrong answer to QS-1.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 仮
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R40. A `to` or `next_page` of the wrong type is silently ignored instead of being rejected. `args["to"].as_str()` turns a number or object into `None`, so the period falls back to one day. The same pattern is in `stay_places` (line 929) and `period_with_limit` (line 1037). Fix: return `invalid_arguments` when the key is present, not null and not a string.
- 成果物: crates/ai-satellite/src/lib.rs:808
- 根拠: The AI calls `place_time` with `{"from":"2026-11-01","to":20261130}`. It gets a successful result covering only 2026-11-01 and presents it as the total for November.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R41. The AI is never told how to write a period or which record kinds exist, so it can get silently wrong totals. The schemas in `mcp_tools` declare `from`, `to` and `kind` as bare strings. They do not say that a date-only `to` includes that whole day, while a timestamp `to` is exclusive. Fix: add descriptions covering the formats, the inclusive date and the period limits, and an enum of kinds.
- 成果物: crates/ai-satellite/src/lib.rs:127
- 根拠: Asked about November, the AI uses the common exclusive form `{"from":"2026-11-01","to":"2026-12-01"}` with `place_time`. `normalize_period` extends the end to 2026-12-02, so all of December 1 is added to the November total without any notice.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D6 仮
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R42. [security] The web password and login cookie can be sent unencrypted to another machine without a warning. The script accepts any `http://` value for `--server`, and adds `http://` to any `BIND` host, then posts the password there. The `ashiato-ai` program in the same change refuses this case. Fix: reject `http://` unless the host is loopback.
- 成果物: tools/question-set.sh:60
- 根拠: The operator runs `tools/question-set.sh --server http://ashiato.example.test:8080` instead of the https address. The script posts the login password in clear text, and anyone on the network path can read it and the session cookie.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 1 @4c0e642aec96cef8a40c2310920973e29545cf3f）
- 判定: ADDRESSED（re-review 2 @2af44830b886b26f6b92f9c5299b55d6af6e14ec）

## settle_review（re-review 1 @4c0e642）: 処置の直しが新しく壊したもの

## R43. `"${direct[@]}"` は、空の配列だと bash 4.3 以前の `set -u` で未束縛エラーになる。bash 4.4 以上なら問題ない。
- 成果物: tools/question-set.sh
- 根拠: tools/question-set.sh:34-41（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 2 @2af44830b886b26f6b92f9c5299b55d6af6e14ec）

## final review（8e95245..29e7b58）

`code-reviewer.md` の席 1 つ。Critical 0 / Important 1 / Minor 15。判定は「Ready to merge? With fixes」。重さは reviewer が付けたまま（小さな残りをまとめた 1 件は、処置を 1 つずつ付けられるように分けた）。

## R44. 数えていない状態で離席に入ると、離席の間に届いた前景を戻る前から数え、離席 1 回につき最大 60 分を余計に足す（R17・R35 と Task 14 の直しの漏れ）
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:1449-1497。離席の終わり（`range_end`）を `active` の中にしか持たず、`active` が `None`（除外の窓の後・電源の切れの後・読み始めより前からの前景）だと `leave` の `range_end` を捨てる。spec の「離席の間は数えない」「離席の間に前景の記録が届いたときは…戻った時刻から数える」に反し、`day` と QS-7 の答えが狂う。複製で実行して再現: 0:00 A・0:10〜0:40 離席・0:20 除外・0:21 A・0:50 B で A が 39 分（正しくは 20 分）、0:00 A・0:10 除外・0:20〜1:40 離席・0:21 Lock・1:40 B で Lock に 60 分（正しくは 0 分）。除外の設定は既定で空なので、主に当たるのは除外を設定した PC
- kind: technical
- 重さ: Important
- 提案: 離席の終わりを `active` と別の変数で持ち、`leave` で更新して、前景を数え始める時刻を `max(at, 離席の終わり)` にする。除外と電源の切れは `active` だけを消す。上の 2 例を試験に足す（crates/ai-satellite/tests/st27_guard.rs）。spec は変えなくてよい
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R45. `QS-01` と `QS-+1` を正しい問いとして受け、その表記のまま採点に保存する（Task 6 の F10 が残っている）
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:59-64（`parse::<usize>`）。spec は `QS-1`〜`QS-10` のほかを断る。`ratings.jsonl` は追記だけなので後から直せず、半年ごとの比べで別の問いに見える。実行して確認: どちらも `isError: false` で、`"question":"QS-01"` が 1 行書かれた。reviewer は R44 と一緒に直すことを勧めている
- kind: technical
- 重さ: Minor
- 提案: `QS-<n>` との完全一致で引く。試験は crates/ai-satellite/tests/st27_guard.rs
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R46. 携帯のアプリを package ではなく表示名で合計するので、名前の無い日は別の行に割れ、同じ名前の別アプリは混ざる（Task 5 の F12 が残っている）
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:1400-1413。`app_label` は引けなければ欄ごと省かれる。実行して確認: `com.foo` の 40 分 + 40 分（2 日目は名前なし）が `Foo` 40 と `com.foo` 40 に割れ、50 分の `Bar` より下に並んだ。別の 2 つの `Cal` は 60 分の 1 行になった。reviewer は R44 と一緒に直すことを勧めている
- kind: technical
- 重さ: Minor
- 提案: package で合計し、名前は表示だけに使う。同名を見分けられるよう行に `package` を足す。試験は crates/ai-satellite/tests/st27_mcp.rs と crates/ai-satellite/tests/st27_guard.rs
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R47. 本体の 1 ページが 10 MB を越えると、読めない理由が「本体に届かない」と誤って伝わり、その種類が読めない
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:443-446（`read_to_string`。ureq 3.4.1 の既定の上限は 10 MiB）と crates/ai-satellite/src/lib.rs:913。本体のページは 1,000 件で切るだけで、大きさの上限が無い。`day` はその種類が 1 つあるだけで全体が失敗する。11 KB の記録 1,000 件で再現した。実際のデータがこの大きさになるかは確かめていない。reviewer は R44 と一緒に直すことを勧めている
- kind: technical
- 重さ: Minor
- 提案: `into_with_config().limit(…)` で上限を明示して上げ、「応答を読めない」を「届かない」と分ける。試験は crates/ai-satellite/tests/st27_guard.rs
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R48. `read_generic` は、空の資格情報の項目で null を `from_raw_parts` に渡しうる（Task 1 の F1 が残っている）
- 成果物: crates/winsvc/src/credential.rs
- 根拠: crates/winsvc/src/credential.rs:69-72。名前を受け取る safe な公開の関数になったので、外で作られた空の項目が未定義動作になりうる。読んで確かめただけで、Windows が null を返すかは未確認
- kind: technical
- 重さ: Minor
- 提案: 長さ 0 か null なら空として扱う。試験を足すなら同じファイル
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）

## R49. 縦串の印と中身がずれたまま（R10 の処置は `fixed D9`・ADDRESSED だが、縦串の分は残っている）
- 成果物: tools/smoke.d/202612231200_st27-ai-satellite.sh
- 根拠: tools/smoke.d/202612231200_st27-ai-satellite.sh:185-202 で「名前を指定すると、その名前の資格情報で読む」の印の下は `external` を読むだけで、`local-app` の確かめは次の「AI でない衛星の資格情報では動かない」の印の下にある。tools/smoke.d/202612231200_st27-ai-satellite.sh:96-164 の 450 件の節は件数だけを見て、spec の「同じ識別子は無く」を本物の本体で見ていない（偽の本体の試験は見ている）。tools/smoke.d/202612231200_st27-ai-satellite.sh:213 の `OK revoked satellite kind` は読書ログを断った後の出力で、取り消しと紛らわしい。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: `local-app` の確かめを正しい印の下へ移し、3 ページの識別子に重なりが無いことを見て、出力の文を直す
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）

## R50. `/question-set` を衛星の資格情報で断る試験が、「ローカル AI」ではなく一般の衛星の資格情報を使っている（R28 の処置は一部だけ）
- 成果物: crates/server/src/st27_question_set_tests.rs
- 根拠: crates/server/src/st27_question_set_tests.rs:239（`seed_satellite`）。Cookie は外れたが、R9 の答えと Scenario の WHEN は「ローカル AI」。外部 AI は crates/server/src/st27_ai_reads_tests.rs の `st27_ai_reads_question_set_is_forbidden` が見ている。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: `st27_ai_reads_question_set_is_forbidden` で `ashiato.ai-local` も回し、Scenario の印もそこへ移す
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）

## R51. 「直近 365 日」が定数と SQL の 2 か所にあり、片方だけ変えると応答の `window_days` が判定とずれる
- 成果物: crates/server/src/question_set.rs
- 根拠: crates/server/src/question_set.rs:12（`WINDOW_DAYS`）と crates/server/src/question_set.rs:85（`interval '365 days'`）。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: SQL の日数も `WINDOW_DAYS` から渡す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R52. `SatelliteSession` が資格情報を持ったまま `Debug` を derive している
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:406-409。`{:?}` で出せば資格情報がそのまま出る。今は出力する所が無い。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: `Debug` を外すか、資格情報を伏せる実装にする
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R53. まとめるツールの「残りがある」印が、ほかのツールの続きのトークンと同じ `next_page` という名前で、渡すと引数のエラーになる
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:634（`{"remaining":true}`）。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: `has_more` などの別の欄に分ける。試験は crates/ai-satellite/tests/st27_mcp.rs と crates/ai-satellite/tests/st27_guard.rs、縦串が見ていれば tools/smoke.d/202612231200_st27-ai-satellite.sh
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R54. `day` が時刻も受け、その時刻からの 24 時間を「その日」として返す
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs の `day`。spec は日本時間の 1 日。実行して確認: `2026-11-10T15:00:00+09:00` を渡すと 15 時からの 24 時間になる
- kind: technical
- 重さ: Minor
- 提案: 日付だけを受け、時刻は `invalid_arguments` で断る。試験は crates/ai-satellite/tests/st27_guard.rs
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R55. 起動時に本体が 403・500 を返しても「本体に届かない」と出る
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:483。届いているのに接続の問題に見え、直す所を誤る。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: 401 と 2xx のほかは、状態の番号を添えて「本体が断った／失敗した」と出す。試験は crates/ai-satellite/tests/st27_guard.rs か crates/ai-satellite/tests/st27_cli.rs
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R56. Bouncy Castle を `1.85` に固定した 2 か所に、理由の注記が無い
- 成果物: collector-android/app/build.gradle.kts
- 根拠: collector-android/app/build.gradle.kts:24 と collector-android/build.gradle.kts:17。理由は GHSA-cggx-vw4r-j93f・design の D18 だが、コードからは辿れず、いつ外せるか分からない。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: 2 つのファイルに理由と外す条件を 1 行ずつ書く
- 処置: fixed D18
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）

## R57. 試験の印「2 回呼ぶとログが 2 行で、1 行目が書き換わらない」が spec に無い名前で、`check_scenarios.py` が警告を出す
- 成果物: crates/ai-satellite/tests/st27_mcp.rs
- 根拠: crates/ai-satellite/tests/st27_mcp.rs:1173。Global Constraints は「印の名前は spec の `#### Scenario:` と一字一句合わせる」。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: spec の Scenario の名前に合わせるか、印でないただのコメントにする
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R58. `CLAUDE.md` の「構成」のコードの表に `crates/ai-satellite` が無い
- 成果物: CLAUDE.md
- 根拠: CLAUDE.md の「コード（探索の入口…）」の表。レビューや Task の agent がここから当たりを付けるので、新しい crate が探索から漏れる。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: 表に 1 行足す（何が置かれているか・テストの置き場）
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）

## R59. design の D11 は `tools/web-login.sh` を使うと書くが、tasks 9.1 と実装は使わない（計画側の文の誤り）
- 成果物: openspec/changes/st27-ai-satellite/design.md
- 根拠: openspec/changes/st27-ai-satellite/design.md:133 と tools/question-set.sh。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: design の文を実装に合わせる
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 3 @4f3f3ce447b7b31af0e721aebfccf1571b4da8be）
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## final review 2（8e95245..79fab42）

`code-reviewer.md` の席 1 つ。Critical 0 / Important 0 / Minor 8。判定は「Ready to merge? Yes」（CI の Windows の job が緑になるのを確かめてから）。重さは reviewer が付けたまま。R44〜R59 の直しは全部読み、未修正のものは無かった（副作用は R60 だけ）。
reviewer が HEAD 79fab42 で走らせた検査: `cargo test -p ashiato-ai-satellite` rc=0、`cargo test -p ashiato-server st27_` 18 本 PASS、`tools/smoke.sh` rc=0。確かめていないこと: CI（この枝では未実行）、Windows の実機（資格情報マネージャ・`%USERPROFILE%` への書き込み）、Claude Desktop との接続、`cargo test --workspace` の全体、携帯の組み立てと試験、`tools/question-set.sh` の端末からの入力。

## R60. PC が 2 台のとき、片方の離席がもう片方の利用時間を消す場合が R44 の直しで増え、応答の注記からはそれが読み取れない
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:1513-1549（`idle_until`）と crates/ai-satellite/src/lib.rs:1565（注記）。新旧の両方で実行して再現: PC1 が 00:00〜09:00（UTC）に離席し、PC2 が 01:00〜02:10 に使った並びで、HEAD は `apps: []`、29e7b58 は 40 分 + 30 分。spec の「1 本の並びとして数える」「離席の間の前景は戻った時刻から」には合うので仕様違反ではないが、つけっぱなしの PC があるともう片方が 0 分になりうることを AI が知れない
- kind: technical
- 重さ: Minor
- 提案: 注記に「1 台の離席の間は、ほかの PC の利用も数えない」と足す。注記を見る試験があれば合わせる（crates/ai-satellite/tests/st27_mcp.rs と crates/ai-satellite/tests/st27_guard.rs）。PC が 2 台以上あるなら D6 の反転条件（端末を見分ける欄）を検討する
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R61. 携帯の日ごとの箱が日本時間の 0 時に始まらないと、利用時間が別の日に付く（実データが揃っているかは未確認）
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:1455-1461。箱の始まりだけで日を選ぶ。実行して確認: 2026-11-09 23:59（日本時間）に始まる 24 時間の箱を流すと、`from=2026-11-10` は空、`2026-11-09` に 120 分が全部付いた。収集側の `begin` は `getFirstTimeStamp()` の写しで、0 時に揃う保証は repo の中に見つからず、Android が実際に揃えるかも確かめていない。縦串の材料は 0 時ちょうどの手書き
- kind: technical
- 重さ: Minor
- 提案: tasks 12.2 で本番の `c01-app-usage-rollup` の日ごとの `begin` の時刻を見る。ずれていれば、重なりの長いほうの日に付けるか、応答に注記を足す（crates/ai-satellite/tests/st27_guard.rs と openspec/changes/st27-ai-satellite/specs/ai-access/spec.md の `phone_app_time` も合わせる）
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R62. `day` の主観の記録に 200 件の上限が無く、ログの `returned` は AI に渡していない記録まで数える
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:1671-1678 と crates/ai-satellite/src/lib.rs:264-274（`day_returned_count` が `material_counts` を足す）。実行して確認: 主観 250 件・`operation` 300 件の日で、主観が 250 件全部返り、`calls.jsonl` は `returned: 550`（`operation` は件数の数字しか渡していない）。spec は 1 回の応答を 200 件までとし、`returned` は AI に返した件数
- kind: technical
- 重さ: Minor
- 提案: 主観を `cap_rows` に通して `has_more` を付け、`day_returned_count` から `material_counts` を外す。試験は crates/ai-satellite/tests/st27_mcp.rs と crates/ai-satellite/tests/st27_guard.rs
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R63. 範囲の端の日付を引数に渡すと chrono が panic し、`serve` が落ちる
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:95-121（`normalize_period` の検査の無い足し算）。`dispatch` を直に呼んで再現: `day` に `from: "+262142-12-31"` で panic。`serve` のプロセスが終わることは読んで判断した。`9999-12-31` は落ちないが、「input contains invalid characters」という分からないエラーになり、ログの種別も `error` になる
- kind: technical
- 重さ: Minor
- 提案: 年を 4 桁に限り、足し算を `checked_add_*` にして `invalid_arguments` で断る。試験は crates/ai-satellite/tests/st27_guard.rs
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R64. 標準入力に UTF-8 でない行が 1 つ来ると、`serve` が応答を返さずに終わる
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:1733-1734。実行して確認: `\xff` の行の後に `ping` を送ると、応答は 1 つも無く終了コード 2。JSON が壊れた行には `-32700` を返して続けるので、扱いが揃っていない
- kind: technical
- 重さ: Minor
- 提案: `read_until(b'\n')` と `serde_json::from_slice` で読み、`-32700` を返して続ける。試験は crates/ai-satellite/tests/st27_guard.rs
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R65. `site_visits` が IPv6 のホストを壊す（Task 5 の F13 が残っている）
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:1585-1589（最後の `:` で切る）。実行して確認: `http://[::1]/a` は `[:`、`http://[fd00::2]/a` は `[fd00:` になる。同じ接頭辞の別のホストが 1 行に混ざりうる
- kind: technical
- 重さ: Minor
- 提案: `[` で始まれば `]` までをホストにする。試験は crates/ai-satellite/tests/st27_guard.rs
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R66. 続きのトークンが 500 字を越え、中身も読める（D7 は「中身の無い不透明な文字列」）
- 成果物: crates/ai-satellite/src/lib.rs
- 根拠: crates/ai-satellite/src/lib.rs:564-604（種類・期間・位置の JSON を 16 進にしたもの）。実行して確認: `cursor` の無い最初のページでも 516 字。AI が一字一句写す必要があり、写し間違えると「古い」と断られる。最後の記録の時刻と識別子が `calls.jsonl` にも残る（長さのほかは読んだだけ）
- kind: technical
- 重さ: Minor
- 提案: プロセスの中の表を引く短い乱数にする（続きが使えるのはプロセスの間だけなので失うものは無い）。トークンを使う試験は crates/ai-satellite/tests/st27_mcp.rs と crates/ai-satellite/tests/st27_guard.rs
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## R67. `/question-set` の `operationId` が `get` のままで、401 と 500 の応答も契約に載っていない（Task 7 の F7 が残っている）
- 成果物: crates/server/src/question_set.rs
- 根拠: crates/server/src/question_set.rs:113 と docs/openapi.json:1593。契約から型や関数を作ると意味の無い名前になる。読んで確かめた
- kind: technical
- 重さ: Minor
- 提案: `operation_id` と 401・500 の応答を足し、docs/openapi.json を作り直す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 4 @84866b03c3182271754f2f92690440721c817980）

## 手 7（machine-corrections 2026-12-23: 1.1 @04:18:10・10.1 @04:18:24）

| 訂正 | 新しい入口 | 壊したもの | 壊した後 | 戻した後 |
|---|---|---|---|---|
| 1.1 | `./tools/check-winsvc-credential.sh` | credential.rs:86 `delete_generic` が消さずに Ok | rc=1（st27_cred_ 2 本 FAILED） | rc=0 |
| 10.1 | `tools/check-ci-ai-satellite.py` | ci.yml:103 旗 windows から 2 crate を外す | rc=1（2 crate で旗が立たない） | rc=0 |

どちらも落ちたので、新しい指摘は無し（前回 落ちなかった R26・R25/R37 の壊し方を同じにして確かめた）。

## code-verify の結論
- 結論: 申告と実測が一致（手 7 の訂正 2 件はどちらも壊すと落ちた。新しい指摘 0 件）
- 確かめた範囲: 手 7 のみ。`plan_fix.py pending` の 1.1・10.1 について、守る振る舞いをコード側で壊して新しい入口を走らせ（rc=1）、戻して `git status --porcelain`・`git diff` が壊す前と同じこと・rc=0 を確かめた
- 見ていない範囲: 手 1〜6（この呼ばれ方では行わない）。1.1 の本物の資格情報マネージャでの実行と 10.1 の CI の Windows の job の実走（Windows の実機・GitHub Actions）
- 範囲判定: 差分と影響範囲だけ（対象: machine-corrections の訂正 1.1・10.1 の手 7）
