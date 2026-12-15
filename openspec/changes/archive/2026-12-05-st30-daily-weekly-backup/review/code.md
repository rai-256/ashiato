<!-- 処置の判定: re-review -->

# code-verify — st30-daily-weekly-backup（2026-11-30）

HEAD `930eeeb84`（`feat/st30-daily-weekly-backup`）。作業ツリーは始めと終わりで `git status --porcelain` が空。
壊す試し（手 2・手 4・手 6）は `$TMPDIR/st30mut`（作業ツリーの rsync の複製、別の target）で行い、本体のコードには触れていない。手 7 だけは本体で壊し、元に戻した。

## 申告と実測

申告: 12/12 Task が `[x]`（1.1〜12.1）。下の表は tasks.md の検証コマンドを全部、同じ字面で走らせた結果（`.env` を読み、DB は `docker compose` の db、port 55530）。

| Task | 検証コマンド（要点） | 申告 | 実測 |
|---|---|---|---|
| 1.1 | `cargo test -p ashiato-server --lib st30_plan_`・`--list` ≥ 30 | rc=0 | rc=0・61 本 一致 |
| 2.1 | `st30_media_`・≥ 8 | rc=0 | rc=0・19 本 一致 |
| 3.1 | `st30_run_`・≥ 10 / `check-artifacts.sh --self-test` | rc=0 | rc=0・20 本 / rc=0 一致 |
| 4.1 | `st30_keep_`・≥ 16 / `check-licenses.sh` / `check-vulns.sh` | rc=0 | rc=0・27 本 / rc=0（55 件・不許可 0）/ rc=0 一致 |
| 5.1 | `st30_sched_`・≥ 15 / `purge_compaction`・≥ 1 / `check-scheduled-clock.sh` | rc=0 | rc=0・19 本 / rc=0・9 本 / rc=0 一致（ただし R3） |
| 6.1 | `st30_status_`・≥ 6 / `check-openapi.sh` / `check-log-private.sh` | rc=0 | rc=0・7 本 / rc=0 / rc=0 一致 |
| 7.1 | `tools/check-st30-handoff.sh` / grep の束 | rc=0 | rc=0 / rc=0 一致（ただし R2） |
| 8.1 | `tools/backup-roundtrip.sh` / `--list` ≥ 9 | rc=0 | rc=0「OK: backup-roundtrip（9 本）」/ 9 行 一致 |
| 9.1 | `st30_setup_`・≥ 10 / Windows 向け clippy / `check-artifacts.sh --self-test` | rc=0 | rc=0・13 本 / rc=0 / rc=0 一致 |
| 10.1 | `backup-install.sh --self-test` / `check-ng-observations.sh` | rc=0 | rc=0 / rc=0 一致。**終わりの条件の CI `install-windows` は未実行**（R5） |
| 11.1 | `st30_place_`・≥ 25 / `check-openapi.sh` / `check-log-private.sh` | rc=0 | rc=0・28 本 / rc=0 / rc=0 一致 |
| 12.1 | `ashiato-setup st30_backupdir_`・≥ 12 / clippy / `--self-test` / grep / `check_scenarios.py` | rc=0 | rc=0・20 本 / rc=0 / rc=0 / rc=0 / `scenarios: OK` rc=0 一致。**CI は未実行**（R5） |

`cargo test --test <名前>` の形は tasks.md に無い。

## 手ごとの結果

- **手 1: 該当なし**（確かめた範囲: SHA-256 を直に書いた期待値は試験に無い（`st30_tests.rs:2872-2874` の 32 桁は印の id で、計算した値ではない）。目録の `sha256`（Rust の `sha2`）は、`tools/backup-restore-files.sh:69-89` が Python の `hashlib.sha256` で取り出したファイルごとに計算し直して比べている。本物の `postgres:17` で走らせた `tools/backup-roundtrip.sh` は rc=0 で通ったので、2 つの実装の値は一致した。状態の語（`clock_ahead`・`no_space` など）は spec の閉じた一覧（data-durability:409 ほか）と同じ字面で、実装の出力を写した値ではない）
- **手 2（ガードを壊す）**: `check-artifacts.sh --self-test` は、試験の組み立てだけの口 `backup run [--full]` を足した zip と、4 つの道具のどれかが欠けた zip で落ちることを自分で確かめている（読んで、実行して rc=0）。`check-scheduled-clock.sh` は ST30 のコードを見ていない（R3）。`check-log-private.sh` は追跡している `crates/*/src` を全部見る（台本の頭の説明を読んだ。壊して走らせてはいない）ので、`backup/` も対象に入る
- **手 3（Scenario と試験）**: `check_scenarios.py` は `scenarios: OK`（warn は他の Story の印だけ）。抜き出して読んだ印は、`時計が 40 日進んでも古い組は消えない`・`組の原本の写しは元の原本と中身を共有しない`・`夜の書き直しの間はバックアップが待つ`・`バックアップの間は夜の書き直しが待つ`・`組に設定のファイルの合言葉の値が無い`・`眠りから覚めて取る時刻を過ぎていれば、次の見直しで取る` の 6 本。主張と試験の階層がずれていたのは 2 件（R1・R4）。ほかに `組に設定のファイルの合言葉の値が無い` が見るのは偽の `pg_basebackup` が書いた `db/` で、本物の DB の写しの中身は観測していない（走らせていないので R にしない）
- **手 4（本人の決定が試験で固定されているか）**: 複製で定数を 1 つずつ変え、`cargo test -p ashiato-server st30_` を走らせた。結果は全部落ちた:
  `KEEP_DAYS` 30→31（Q1）5 本落ちた / `CLOCK_AHEAD_LIMIT` 2 日→3 日（Q7）4 本 / `BOOT_WAIT` 10 分→11 分（Q4）1 本 / `RETRY_WAIT` 1 時間→2 時間 4 本 / `DAILY_ATTEMPTS` 3→4 4 本 / `MIN_MARGIN_BYTES` 20 GB→21 GB 3 本 / `MARGIN_DRIVE_DIVISOR` 10→11 1 本 / 開発版の分 30→31 3 本 / 取る時刻 2 時→3 時 42 本 / 日曜の判定を月曜に 10 本。
  本人の答えの数値で「値を変えても全部通る」ものは無い。壊したのは数値だけで、する / しないの決定（Q3 のハードリンクの共有・Q8 の置き場・Q9 の設定を写さない・Q10）は壊していない。仮の D24 の 60 秒は手 3 の R4
- **手 5（`[x]` と実体）**: 名指しされた試験とコマンドは全部実在し、rc=0 で、本数も下限を超える（上の表）。食い違いは R5 の 1 件（CI 待ちの終わりの条件が満たされないまま `[x]`）
- **手 6（隙間）**: R1（時計が先へ進んだままの 2 回目の回で、古い組がまとめて消える）・R6（Q5 の「画面と通知は後の Story」を持つ Story が無い）
- **手 7（機械が承認した訂正）**: `plan_fix.py pending` は 1 件（7.1、`2026-11-29T13:37:51+00:00`）。結果は `落ちなかった`（`correction-review.md` と R2）

## R1. 時計が 40 日先へ進んだままだと、2 回目の回で過去の組が全部消える。守りは Q7 の context の規則（「前回の成功から 2 日を超えて先」）の字面どおりだが、本人が選んだ案の得と代償（「まとめて消えない」「時計がおかしい間は古いものが消えず」）と食い違う
- 成果物: crates/server/src/backup/plan.rs / crates/server/src/backup/run.rs / crates/server/src/st30_tests.rs / design.md D18
- 根拠: 作業ツリーの複製の `st30_tests.rs` と `plan.rs` に観測用の試験を足して走らせた（本体には足していない）。既存の道具で 40 日分の毎日の組（`daily(before(today,40), before(today,1))`、today=2026-12-04）を置き、時計を 40 日先（2027-01-13）にして 1 回、その次の日に 1 回、`round_at` で取った。
  - 本番の判定がこの日に何を取るか: `plan::decide` に同じ形の履歴と 2027-01-13 2:00 を渡すと `Take(Full)` だった（最後の完全が前の日曜より前なので、plan.rs:329-341 の `kind_for` が完全にする）
  - 1 回目を完全、2 回目を増分にした観測の出力は `PROBE2 laid=40 first=Full after_first_round=41 second=Incremental real_sets_kept_after_second_round=0 folders_now=2`（rc=0）。1 回目は消さない（`clock_ahead`）。2 回目は前回の成功（時計がずれた 1 回目の時刻）から 1 日しか経っていないので守りが外れ、**時計が進む前の組 40 本を全部消した**。残ったのは時計がずれてから取った 2 組だけ
  - 試験の道具の `round_on`（種類を試験の `kind_on` で決め、1 回目が増分になる）で走らせたときは、40 本のうち最後の鎖の 5 本が残った（`PROBE laid=40 after_first_round=41 real_sets_kept_after_second_round=5`）。本番の種類（完全）では上のとおり 0 本になる
  原因は `plan.rs:436-449` の `retention_skip` で、比べる相手が「前回の取れた回」だけになっている。時計がずれたまま 1 回取れると、その回が新しい基準になる。この規則は Q7 の `context`（「『ずっと先』の幅は、前回の成功から 2 日を超えて先、のように決める」）と design D18（design.md:114「比べるのはこの 2 つだけなので、時計が直って次の組が取れれば元どおり消す」）の字面どおりで、時計がずれたまま次の日が来る場合はどちらにも書かれていない。
  一方、本人が Q7 で選んだ案（deep-questions.json Q7 の options[0]）は、得を「時計の狂いでバックアップがまとめて消えない」、代償を「時計がおかしい間は古いものが消えず、置き場が少し増える」と書く。points[0] が避けたいとした「時計が 30 日以上進むと…最新の 1 組の外は全部消える」は、1 日遅れて起きる。
  この Scenario を受ける試験 `st30_keep_clock_forty_days_ahead_removes_nothing`（st30_tests.rs:1475）が見るのは 1 回目だけ。`st30_keep_skipped_round_records_its_reason`（:1487）は 2 回目を走らせる（:1502）が、確かめるのは `retention_skipped` の欄だけで、どの組が残ったかを見ていない
- kind: irreversible
- 提案: 「時計がおかしい間」をどこまでとみなすかを決め直す。例: 時計が大きく先へ進んだ回の後は、本人が確かめるまで、または通し番号と時刻の順が N 回続けて揃うまで消さない。少なくとも、2 回目の回で何が残るかを見る Scenario を足す。規則の字面と得・代償の文のどちらに合わせるかは本人の答えの読み方なので、人間に返す
- 処置: escalated

## R2. 7.1 の訂正後の検証 `tools/check-st30-handoff.sh` は、tasks.md が足すよう求める申し送りの片方（ST32 の D10「配る戻す命令は戻した印を必ず置く」）を消しても落ちない
- 成果物: tools/check-st30-handoff.sh / docs/handoff/ST32.md / tasks.md 7.1 / plan-corrections.md
- 根拠: docs/handoff/ST32.md:22-27 の節「## st30-daily-weekly-backup D10 — 配る戻す命令の形と、戻した印」を作業ツリーで消した（`grep -c D10` = 0）。その状態で `tools/check-st30-handoff.sh` は rc=0 だった。元に戻した後、`git status --porcelain` と `git diff` が壊す前と同じであることを cmp で確かめた。
  台本は ST32・ST31 それぞれで、見出しに change 名を含む節が 1 つ以上あり、それが brief に載ることしか見ない（`check-handoff-reaches-brief.sh` の `sections` が空でなければよい）。tasks.md:86 が名指しする 2 つ目の申し送り（premises P14。印を置かずに戻すと次の増分が分かれた歴史に積まれる）が消えても、この台本は気づかない。7.1 の 2 つ目のコマンド（grep の束）は、壊した状態では走らせていない。ただ、ST32.md について見ているのは字面の `Q6` だけで、D10 の節は見ていない。機械の承認（`plan_fix.py --approved machine`）は、新しいコマンドが PASS することしか見ていない
- kind: premise
- 提案: 7.1 の検証に、ST32.md の D10 の節（例: 見出しの `D10` と `backups\restored` の文字）を名指しで照らす条件を足す。または台本に、照らす節の見出しの語を Story ごとに渡す。訂正の承認を人間に返す
- 処置: escalated

## R3. Task 5 の検証 `tools/check-scheduled-clock.sh` は ST13 の `scheduled.rs` だけを見ていて、バックアップの予定が壁時計を読んでも rc=0 になる
- 成果物: tools/check-scheduled-clock.sh / tasks.md 5.1・Global Constraints「予定は壁時計を直に読まない」/ crates/server/src/backup/mod.rs
- 根拠: 台本の対象は `FILE=${SCHEDULED_FILE:-crates/server/src/scheduled.rs}`（:14）の 1 ファイル。複製の `crates/server/src/backup/mod.rs` の末尾に `pub fn wall() -> chrono::DateTime<chrono::Utc> { chrono::Utc::now() }` を足して走らせると、「定期取得の枠は壁時計を読まない OK」で rc=0 だった（確かめた後、元に戻した）。
  今のコードが守っていることは確かめた。`grep Utc::now crates/server/src/backup/*.rs` が当たるのは、試験の組み立てだけの `run.rs:1309` の 1 か所だけ。ただし Task 5 の検証として挙がったこのコマンドは、その制約を何も見ていない
- kind: technical
- 提案: tasks.md 5.1 の検証からこの台本を外し、制約を担保するのは差し込んだ時計の試験（`st30_sched_`）だと書く。または `backup/mod.rs`・`plan.rs` のうち予定を決める関数に限った検査を別の台本で足す（`plan.rs` は chrono の型を使うので、今の台本の型のままでは当てられない）
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 3 @ac003ad9af4b1252603816b5241fc80e5c7935b5）

## R4. spec の「次の見直し（1 分以内）」は、どの試験にも固定されていない。見直しの間隔を 120 秒にしても全部通る
- 成果物: crates/server/src/purge_compaction.rs:21（`POLL`）/ crates/server/src/backup/mod.rs:87 / specs/data-durability/spec.md:121 / st30_tests.rs:2108
- 根拠: 複製で `pub const POLL: Duration = Duration::from_secs(120)` にして `cargo test -p ashiato-server`（絞らずに全部）を走らせた。lib は `2179 passed; 0 failed`（観測用の 1 本を含む）。ほかに `tests/server_startup.rs` の `st48_migrate::st51_bin_migrate_attempt_survives_restore` が 1 本落ちた。この試験は `docker compose port db 5432` を作業場所の compose で照らすので、複製の場所の違いで落ちたと読める。本体の HEAD で `cargo test -p ashiato-server` を絞らずに走らせると rc=0（lib 2178 passed、`server_startup` 53 passed）だった。ただし、複製で POLL を 120 秒にしたときに落ちた原因が場所の違いだと切り分けたわけではない。
  `st30_sched_wake_after_the_hour_takes_at_the_next_review` は `server.tick` で 1 回の `POLL` を進めているので、`POLL` が何秒でも通る。spec の Scenario（data-durability:141-142「9:00 になってから 1 分経つ」）を観測していない。60 秒は仮の D24 で、本人の答えではない
- kind: technical
- 提案: 差し込んだ時計で 9:00 から 60 秒だけ進め、その時点で取れていることを見る（`tick` を使わず、時間を 60 秒進める）試験に直す。または `POLL <= 60 秒` を試験で固定する
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 3 @ac003ad9af4b1252603816b5241fc80e5c7935b5）

## R5. Task 10・12 は `[x]` だが、終わりの条件（PR の CI の job `install-windows` が通る）がまだ一度も満たされていない。Windows の印 28 本は走ったことがない
- 成果物: tasks.md 10.1・12.1 / tools/release/backup-install.sh / .github/workflows/ci.yml:696-700
- 根拠: `gh pr list --head feat/st30-daily-weekly-backup --state all` は `[]` を返す。`origin/feat/st30-daily-weekly-backup` も無い（`git log` が unknown revision）。`gh run list --branch …` も空。
  `tools/release/backup-install.sh --list | sort -u | wc -l` = 28（Task 10 の 12 本と Task 12 の 16 本）。evidence.jsonl の 10.1・12.1 にあるのは `--self-test`・`--list`・cargo・clippy・grep の PASS だけで、`install-windows` の記録は無い。
  tasks.md:116 によれば、premises P3・P6・P13 の Windows 側と D30（仮）の DLL は、この job でしか確かめられない。P15（exFAT を断る）も同じ job で見る（tasks.md:130）。ACL・サービスのアカウント・`pg_combinebackup.exe` での組み直しもここに含まれる
- kind: technical
- 提案: PR を draft のまま開いて `install-windows` を走らせる。記録の `== Scenario:` の行と `--list` が一致するまで、10.1・12.1 は申告を「CI 待ち」として扱い、merge gate で見る
- 処置: rejected: 終わりの条件（CI 待ち）は `[x]` でなく merge gate が見る。tasks.md 10.1・12.1 は検証の 3 つ（`--self-test`・`check-ng-observations.sh`・`check_scenarios.py` ほか）と「**終わりの条件（CI 待ち）**」を分けて書き、`[x]` は前者の Task gate でグラフが付ける。後者は PR を開いた後の `merge_gate.sh`（「head を main に追従 → その head の CI」。`.harness2/docs/flow-gates.md` の表）と `auto_merge.py`（「いまの head の CI が全部緑」）が見る。この branch は `crates/` を変えるので `ci.yml` の changes の判定（:59 `has '^(crates/|Cargo\.)…'` → `windows=true`）で job `install-windows`（:639〜642）が PR で走り、記録の `== Scenario:` と `--list` の突き合わせ（:696〜700）が落ちれば CI が赤で merge されない。PR がまだ無い（push・PR はこの後のグラフの publish）ので未実行なのは正常。成果物を変えずに直す余地が無い
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 9 @1b6517e59985ab7e3a940ed209e7d54ce9a3f565）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）
- 判定: ADDRESSED（re-review 11 @5bfe457065ad0d77c89a778c971af729f66fff91）

## R6. Q5 の答え「サーバの状態に残すだけ（画面と通知は後の Story）」の「後の Story」が無い。バックアップが失敗し続けても本人が気づく道が、どの Story にも無い
- 成果物: deep.md Q5 / design.md D16 / docs/stories/ / docs/handoff/
- 根拠: `docs/stories/ST*.md`（ST30 を除く）と `docs/requirements.md` で、「バックアップ」と「失敗・知らせ・通知」が同じ行に出る箇所を `grep -nE` で探すと 0 件だった。`grep -rln "backup-status\|バックアップの状態" docs/stories docs/handoff docs/requirements.md` も 0 件。「バックアップ」を含む Story 8 本（ST09・ST28・ST35・ST52・ST54・ST55・ST62・ST64）の該当行を見た。ST09 は容量の根拠、ST28 は拠点外の写し、ST35 は容量が増えること、ST55 は置き場の権限、ST52・ST54・ST62・ST64 は署名鍵の写しの話で、失敗を画面や通知で示すものは無い。`docs/handoff/` にも、`GET /backup-status` を画面で見せる・知らせる申し送りは無い。
  状態は `GET /backup-status` とログにしか出ないので、本人が口を叩かない限り、失敗が続いて最新の写しが古くなっても気づけない。拠点内が唯一の写しの間（ST31 の前）、この隙間がそのまま失う道になる
- kind: defer
- 提案: 画面の帯か通知で `last_failure`・`chosen_unavailable`・`retention_skipped` を見せる Story を `/requirements` から足すか、既にある画面の Story（例: 稼働状況）へ申し送る。`docs/handoff/ST<NN>.md` に Q5 の番号つきで置く
- 処置: deferred ST32

## code-verify の結論
- 結論: 申告と実測が一致しない（6 件。R1〜R6）。tasks.md の検証コマンドは全部 rc=0 で、本数も下限を超える。本体の HEAD での `cargo test -p ashiato-server` も、絞らずに走らせて rc=0。ずれは、本人の Q7 の答えと D18 の読み方の間（R1）、検証が守る範囲（R2・R3・R4）、CI 待ちの `[x]`（R5）、申し送り先の無い決定（R6）から出た
- 確かめた範囲: 12 Task の検証コマンドを全部同じ字面で走らせた（cargo の `st30_*`・`purge_compaction`、Windows 向け clippy、check-artifacts・licenses・vulns・openapi・log-private・scheduled-clock・ng-observations・`backup-install.sh --self-test`、本物の `postgres:17` での `backup-roundtrip.sh` 9 本、`check_scenarios.py`）。複製で本人の決定の定数 10 個と `POLL` を 1 つずつ変えた。壁時計を読むコードを足して検査が落ちるか試し、時計がずれたままの 2 回目の回を、本番の種類（完全）と試験の道具の種類の両方で観測した。手 7 は 7.1 の訂正を本体で壊して戻した。Scenario の印は 6 本を抜き出して読んだ
- 見ていない範囲: 本物の `pg_basebackup` が `db/` に書く中身（合言葉が無いことは偽の道具でしか見ていない）。`check-log-private.sh` を壊して走らせること。Windows の本物（CI の `install-windows`。ACL・サービスのアカウント・exFAT・同梱の `pg_*.exe`・VHD のドライブ）。112 本の印のうち抜き出した 6 本の外は、試験が主張を観測しているかを 1 本ずつは読んでいない。外付けを抜き差しする実機。長時間の運用（37 日分が溜まった置き場の大きさ）

## security review（4de6689..851ef01）

見た経路:
- `GET /backup-status` → `api_router` の `route_layer(access_log::middleware)`（crates/server/src/lib.rs:4527）→ 資格情報なしは 401・収集アプリの token は 403（`COLLECTOR_ALLOWED` に無い。collector_scope.rs:6）・`credential_exempt` にも無い → `status::get` が返すのは時刻・数・大きさ・閉じた語だけ（4）
- 状態の口の `missing_archive_copies` → DB の `stored_path` を `try_exists` するだけで、場所は応答にもログにも出ない（status.rs:171〜218）（3）
- 写しの役割の合言葉: installer の `secrets::new_role_password`（OS の乱数）→ `server.json` → `BackupConfig.password`（`Debug` は出さない。run.rs:150）→ `pg_basebackup` に `PGPASSWORD` の環境で渡し、引数に載せず、出力は捨てる（run.rs:1166〜1191）。`psql` には `\getenv` で渡す（backup_setup.rs:13・48）（2）
- ログの行: `backup*` の kind はどれも閉じた語・件数だけで、場所・誤りの本文を持たない（run.rs:625〜760・908・985、mod.rs）。`st30_status_failure_carries_only_the_fixed_word` が誤りの本文の漏れを落とす（2）
- `ashiato-setup backup-dir <フォルダ>` → `check_folder`（`\\`・ドライブの文字でない場所・状態とプログラムの置き場の中を断る）→ PowerShell へは `quoted`（曲がった引用符も重ねる）だけで入る → `Replace` はリンクを開かず、最終の場所と持ち主（管理者か SYSTEM か作った本人）を同じハンドルで確かめてから DACL を受け継ぎなしの 2 項目に替える（backup_dir.rs:36〜230、commands.rs:702〜760）（2）
- 選んだ置き場への書き: サーバは `ashiato-backups`・`sets` を作らず、`place.json` の印（読めるのはサーバと本人だけ）が合うときだけ書く（design D34・run.rs `readable_chosen`）。ほかの利用者が別のフォルダを差し替えても印を作れない（2）
- 手で戻す台本: 目録の場所に `""`・`.`・`..`・区切り・ドライブの文字があれば止まり、`depends_on` も名前 1 つだけを受ける（tools/backup-restore-files.sh の `read_manifest`・`chain_of`）（2）
- 試験の組み立てだけの口（`backup` のサブコマンド・`ASHIATO_SERVER_TEST_BACKUP_*`）→ `cfg(ashiato_test_build)`（`ASHIATO_RELEASE=1` では立たない。build.rs:37〜40）→ 配る zip に字面が無いことを `check-artifacts.sh` が見る（2）
- 既定の置き場 `C:\ProgramData\ashiato\backups\sets` は状態の置き場の ACL（サーバの書き・本人の読み）を受け継ぎ、本人は `db` もすでに読める（commands.rs:472〜490）ので、組を足しても読める者は増えない（2）
- 依存: `sysinfo 0.37.2`（`default-features = false, features = ["disk"]`）。crates.io の正しい名前で、使うのはドライブの空きだけ（Cargo.lock:2730）（2）

安全の決め手: `/backup-status` は `api_router` の中にあり、すべての経路に掛かる `access_log::middleware` の判定（ログインまたは収集アプリの一覧）を通る —— 確かさ 4。`scripts/quiet-run st30sec -- cargo test -p ashiato-server --lib st30_status_requires_the_web_login` が rc=0（1 passed）。資格情報なしで 401、収集アプリの token で 403、どちらの本文にも `last_success` が無い
見ていない範囲: 本物の Windows での ACL の読み返し・`pg_hba.conf` の replication の行（同梱の PostgreSQL の既定と CI の `install-windows`。まだ走っていない。R5）・本物の `pg_basebackup` が組の `db/` に書く中身（設定と合言葉を写さないこと。D20）

指摘なし

範囲外: 組を戻すと、組を取った後に本文ごと消した記録が戻る（D17。本人の答えは Q6「受け入れて ST32・ST31 へ申し送る」。`docs/handoff/ST31.md`・`ST32.md` に書かれている）

## /code-review（4de6689..8837f13）

見た: Claude Code の組み込みの `/code-review`（8 件）。写しは scripts/code_review_record.py

## R7. When the drive is full for more than 2 days, backups stop for good. Old sets are then never cleaned up, so space is never freed. After a NoSpace failure, `run_to` runs the retention step with `previous_success` set to the last success in the status record. Once that success is more than `CLOCK_AHEAD_LIMIT` (2 days) old, `retention_skip` returns `ClockAhead` every day. Fix: do not apply the clock-ahead guard on NoSpace rounds, or measure it from the last round attempted instead of the last success.
- 成果物: crates/server/src/backup/run.rs:719
- 根拠: Last success is Nov 1. NoSpace on Nov 2, 3 and 4, with no set yet past 30 days. From Nov 4 on, every NoSpace round records `retention_skipped: clock_ahead` and returns without deleting anything. Sets that later pass 30 days are never removed, the drive stays full, and no backup succeeds again until someone steps in.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: escalated

## R8. Running `backup-dir` again with the folder already chosen orphans every existing set in it. `select_backup_dir` always makes a new mark id, overwrites `place.json` and saves the new id. The server only counts sets whose `manifest.place` equals the current mark (`scan_place`), so the old sets are no longer counted, chained or deleted by retention. Fix: if the chosen folder already holds a `place.json` whose id matches the settings, keep that id instead of making a new one.
- 成果物: crates/installer/src/main.rs:3430
- 根拠: The user picked E:\keep weeks ago (30 sets exist) and runs `backup-dir E:\keep` again to make sure. The next round sees no sets, takes a new full, and the 30 old sets stay on E: forever because retention ignores sets with the old mark. The external drive fills up.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 選び直すたびに新しい印にして、前の印の組を数えず・消さないのは本文どおりの仕様（Q8 の答えを受けた design D34（仮）「前に使ったフォルダを選び直しても新しい印。D36（仮）」・D36（仮）「前に使ったフォルダを選び直しても `backup-dir` は新しい印を置くので、選び直す前の組には触らない（review/spec.md R24）」・distribution spec:77「新しい印（`place.json`。選ぶたびに新しく作る）」と Scenario「前に使ったフォルダを選び直すと、印は新しくなり、前の組は残る」（:139）・data-durability spec:484 と Scenario「同じフォルダを選び直す前の組は、保持で消えない」（:580）、第 2 回 Q10 で本人が選んだ D38 の「残っている組は今の印を持つ組だけ」）。試験 `st30_backupdir_each_selection_makes_a_new_mark` と `st30_place_sets_of_an_older_mark_survive_reselection` が固定している。前の組が残って空きを食う費用は D36（仮）の代償と反転条件（「片付けずに困ると分かったら、`backup-dir` に前の置き場の組を消す口を足す」）に書いてあり、出力も前の組を消さないことを示す。印を引き継ぐと、選び直した時点で前の組がその置き場の鎖と保持の対象に戻り、仕様が守る「選び直す前の組には触らない」が崩れる
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）

## R9. If selecting a folder fails after the mark is written, a folder that was already selected stops working. `write_place_mark` deletes and rewrites `place.json` with the new id before `write_settings` runs. If `write_settings` then fails, `cleanup_steps` only removes the mark when the folder was created in this run, so the old place keeps the new id while the settings keep the old id. Fix: write the mark to a temporary name and rename it only after the settings are saved, or restore the previous `place.json` on failure.
- 成果物: crates/installer/src/main.rs:3357
- 根拠: E:\keep is already selected with id A. `backup-dir E:\keep` (or another failing re-run) writes id B to `place.json`, then `write_settings` fails. The settings still say A, `probe_chosen` sees mark B ≠ A, and every round falls back to the default place with `chosen_unavailable`.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D47
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）

## R10. One file with a non-UTF-8 name in the media or archive-copy folder makes every daily backup fail. `walk` returns an `InvalidData` error for the whole tree, and both `ensure_room`/`unshared_bytes` and `copy_files` turn that into `MediaCopyFailed`. The DB copy is thrown away too, and this repeats every day. Fix: skip such entries and count them (like `skipped_links`), or encode the name losslessly, instead of failing the whole round.
- 成果物: crates/server/src/backup/files.rs:305
- 根拠: A file named with invalid UTF-8 bytes (Linux) or with an unpaired surrogate (Windows) is placed in the media dir. From then on every round fails with `media_copy_failed` after 3 attempts a day, and no new set is ever taken.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D48 仮
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）

## R11. The user can choose a folder that is inside (or is) the media or archive-copy source folder. Each set would then copy the earlier sets into itself. `check_folder` only refuses the state dir and the program dir; it never compares against the configured `ASHIATO_MEDIA_DIR` or archive-copy dir. Fix: also refuse folders that overlap the media and archive-copy dirs from the settings, in either direction.
- 成果物: crates/installer/src/backup_dir.rs:36
- 根拠: The settings have ASHIATO_MEDIA_DIR=D:\photos and the user runs `backup-dir D:\photos`. The sets go to D:\photos\ashiato-backups\sets, the next walk of the media dir includes them, and each full copies all earlier sets. Size grows about geometrically until NoSpace.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D47
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）

## R12. For the rest of a day that hit the daily limit, the scheduler writes and deletes a test file on the chosen drive every 60 seconds. The probe is skipped only for Running/NotYetDue/DoneToday, so DailyLimit, RetryLater, Updating, Rewriting and BootDelay all run `config.destination(true)` each minute. Fix: also skip the probe for waits that a writable check cannot change (DailyLimit on the chosen place, Updating, Rewriting), or rate-limit it.
- 成果物: crates/server/src/backup/mod.rs:156
- 根拠: The chosen external HDD fails 3 times at 02:00, 03:00 and 04:00. From 04:01 to midnight, `can_write` creates, fsyncs and deletes `write-test.tmp` about 1200 times. The drive never spins down, and the probe file keeps churning.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D43
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 3 @ac003ad9af4b1252603816b5241fc80e5c7935b5）

## R13. `sets.bytes` in `/backup-status` overstates disk use. A full set hard-links unchanged files to the previous full set, but `count_place` adds `tree_bytes` for each set, so shared files are counted once per set. Fix: dedupe by file identity (dev/inode or file index), or label the field as the logical total.
- 成果物: crates/server/src/backup/status.rs:144
- 根拠: 4 weekly fulls share 50 GB of unchanged media through hard links. The status reports about 200 GB while the drive holds about 50 GB, so the user may delete sets or buy a drive for no reason.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）

## R14. The unknown-argument error still says only `migrate` is accepted. This change adds the `backup` subcommand in test builds, and `update-history` already existed. Fix: list the subcommands that are actually accepted, built by cfg.
- 成果物: crates/server/src/main.rs:48
- 根拠: A tester types `ashiato-server backup` in the wrong form, or gets a typo in another subcommand. The message says `使えるのは migrate だけ`, which is wrong.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）

# code-verify 2 回目 — st30-daily-weekly-backup（2026-11-30。Task 13・14 と R3〜R14 の直しの後）

HEAD `10ae3f74b`。作業ツリーの `git status --porcelain` と `git diff` は始めと終わりで同じ（sha256 `a478ac39…`。未追跡の `correction-review.md` 1 つ。前の回のもので、グラフの `provisional_review` が commit する記録なので指摘にしない）。
壊す試しと観測用の試験は全部 `$TMPDIR/mut`（rsync の複製・別の target・`ASHIATO_DB_PORT=55530`）で行い、本体のコードには触れていない。R1〜R14 と処置は書き換えていない。

## 申告と実測（2 回目）

申告: 14/14 Task が `[x]`。検証コマンドは tasks.md の `検証:` の行から字面のまま抜き出して全部走らせた（同じ字面は 1 回）。

| Task | 検証コマンド（要点） | 申告 | 実測 |
|---|---|---|---|
| 1.1 | `st30_plan_`・≥ 30 | rc=0 | rc=0・61 本 一致 |
| 2.1 | `st30_media_`・≥ 8 | rc=0 | rc=0・20 本 一致 |
| 3.1 | `st30_run_`・≥ 10 / `check-artifacts.sh --self-test` | rc=0 | rc=0・20 本 / rc=0（743 秒）一致 |
| 4.1 | `st30_keep_`・≥ 16 / licenses / vulns | rc=0 | rc=0 / rc=0 / rc=0 一致 |
| 5.1 | `st30_sched_`・≥ 15 / `purge_compaction`・≥ 1 / `check-scheduled-clock.sh` | rc=0 | rc=0・19 本 / rc=0 / rc=0 一致（ただし R18・R20） |
| 6.1 | `st30_status_`・≥ 6 / openapi / log-private | rc=0 | rc=0 / rc=0 / rc=0 一致 |
| 7.1 | `check-st30-handoff.sh` / grep の束 | rc=0 | rc=0 / rc=0 一致 |
| 8.1 | `backup-roundtrip.sh` / `--list` ≥ 9 | rc=0 | rc=0（232 秒）/ rc=0 一致 |
| 9.1 | `st30_setup_`・≥ 10 / Windows 向け clippy / self-test | rc=0 | rc=0 / rc=0 / rc=0 一致 |
| 10.1 | `backup-install.sh --self-test` / ng-observations | rc=0 | rc=0 / rc=0 一致。CI `install-windows` は未実行（R5 のまま。PR も remote の枝も無い） |
| 11.1 | `st30_place_`・≥ 25 / openapi / log-private | rc=0 | rc=0 / rc=0 / rc=0 一致 |
| 12.1 | `st30_backupdir_`・≥ 12 / clippy / self-test / grep / scenarios | rc=0 | 全部 rc=0 一致（ただし R19） |
| 13.1 | `st30_ahead_`・≥ 21 / `st30_`・≥ 199 / openapi / log-private / scenarios | rc=0 | 全部 rc=0・`st30_ahead_` 30 本・`st30_` 213 本。**ただし `st30_` は走らせ直すと 8 回中 3 回落ちた（R18）** |
| 14.1 | `check-st30-handoff.sh` / `--self-test` の `OK: 6/6` | rc=0 | rc=0 / rc=0 一致 |

`cargo test --test <名前>` の形は無い。

## 手ごとの結果（2 回目）

- **手 1: 該当なし**（確かめた範囲: 足された `st30_ahead_`・`st30_backupdir_`・`st30_cli_`・`st30_media_` の試験の期待値に、計算した値（hash など）の直書きは無い。1 回目の手 1 は変わらない）
- **手 2**: `check-st30-handoff.sh` は複製で ST32 の D10・Q5、ST31 の R14 の節を消すと、それぞれ節の名前を示して rc=1（R2 の直しは効いている）。節の見出しを残して D10 の本文を空にすると rc=0（Q13 で本人が選んだのは見出しの名指しなので指摘にしない）。`check-scheduled-clock.sh` は `backup/mod.rs` に `chrono::Utc::now()` を足した写しで rc=1（R3 の直しは効いている）、対象を空にすると rc=0（R20）
- **手 3**: `check_scenarios.py` は `scenarios: OK`。Task 13 の Scenario の印 18 本を全部読み、主張（組の残り・理由の語・時刻）を観測していると見た。ずれは無い。Q3 の Scenario の試験は製品の組み立てを通らない（R17）
- **手 4**: 複製で 25 通りを 1 つずつ壊し `cargo test -p ashiato-server --lib st30_` を走らせた（落ちた本数には R18 の揺れる試験が混ざりうる。どれも名指しの試験が 1 本以上落ちている）。
  Q11: 30 日→29 日 4 本・→31 日 5 本・飛んだ間のずらし 2 本・戻りの数え直し 3 本・残す日の基準 14 本・残す鎖を使わない 13 本・見送った回で除く 1 本が落ちた。
  Q12: `last_attempt` を取れた回だけにする 4 本・失敗の回を数えない 1 本・失敗の回の `clock_ahead` 1 本・空きの足りない回の保持 4 本。
  記録を失ったとき: 数え直しを消す 1 本・`recount_pending` 1 本・読めない置き場の通し番号 1 本。
  R4（`POLL` 61 秒）1 本・R12（1 時間の間 / 判定）各 1 本・R10 1 本・Q8 の印 2 本・Q10 3 本。
  落ちなかったのは 5 つ: Q3 の共有（R17）・読み切れない回の見送り（R16）・重ねて数えない守り・`note_unread_places`（どちらも残し過ぎる側で、消える側の観測は無い）・保持を走らせない失敗の回に `clock_behind` も残す（spec は `clock_ahead` だけを求める。失うものは無い）
- **手 5**: 名指しされた試験とコマンドは全部実在し rc=0、本数も下限以上。CI 待ちは R5 のまま
- **手 6**: R15（記録を失った後に 2 つが重なると、進む前の組が残すはずの 30 日の中で消える）
- **手 7: 該当なし**（確かめた範囲: `plan_fix.py pending` は `[]`、`plan_fix.py check` は OK。7.1 は本人の承認に替わっている）
- 処置 `deferred ST32` の R6 は、`docs/handoff/ST32.md` の Q5 の節として実在し、消すと 7.1 が落ちる

## R15. 状態の記録を失い、読めなかった選んだ置き場が戻った回がちょうど時計の 2 回目の飛びだと、残している記録を数え直さず、次の回で進む前の組が全部消える
- 成果物: crates/server/src/backup/run.rs / crates/server/src/st30_tests.rs
- 根拠: 複製に観測用の試験を足して走らせた。既定の置き場に 2026-11-01〜12-04 の組 → 時計が 40 日先へ進んだ回（既定。完全）→ 選んだ置き場に毎日 10 回 → `status.json` を失い、外付けを外した回（既定。完全）→ 外付けが戻り、同じ回に時計がもう一度 40 日進んで選んだ置き場に完全 → 次の日の回。
  出力は記録を失わない対照が `PROBE lose=false laid=33 kept=33`、失った側が `PROBE lose=true laid=33 kept=0`（最初の飛びからの回は、その回を含めて 14 回。1 日 1 回なら約 2 週間）。消えたのは既定の置き場の、時計が進む前の組の全部。
  2 回目の飛びの後の記録は、対照では最初の件の `counting_from` が 2027-02-19T17:00Z へずれ、失った側では 2027-01-21T17:00Z のまま。原因は run.rs の `count_clock`: `recount_pending` の数え直しが選んだ置き場の組からこの回の件を作ると `recounted` が真になり、`count_round` を丸ごと飛ばすので、ほかの置き場の件に「2 日とだけ数えて 1 日目を後ろへずらす」が当たらない（spec data-durability:277 の SHALL。1 日目より前に戻ったときの :278 も同じ道で飛ぶ）。
  起きるのは、記録の喪失・外付けの外れ・時計の 2 回の飛びが重なったときだけ
- kind: technical
- 提案: 重ねて足さないのは「この回の件」だけにし、残している件のずらし・戻りの数え直しは必ず当てる（例: `count_round` を先に、数え直した件を除いた `clock_jumps` に当ててから、数え直しを足す）。上の筋の試験を足す
- 処置: fixed D53
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 3 @ac003ad9af4b1252603816b5241fc80e5c7935b5）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R16. 記録を失い置き場も読み切れない回の見送り（D53 の 1 つ目）を、どの試験も固定していない。外すと進む前の組が全部消えるのに `st30_` は全部通る
- 成果物: crates/server/src/st30_tests.rs / crates/server/src/backup/run.rs / design.md D53
- 根拠: 複製の run.rs:724 の `if status.last_attempt.is_none() && unreadable_place {` を `if false && unreadable_place {` にして `cargo test -p ashiato-server --lib st30_ -- --skip st30_sched_backup_waits` は `214 passed; 0 failed`（skip したのは R18 の揺れる試験）。
  観測用の試験（既定の置き場に 34 組と 40 日先の組、記録なし、既定の置き場の権限を 0 にして選んだ置き場に 1 回、戻して 2 回取る）は、今のコードで `UNREAD laid=34 kept=34`、見送りを外すと `UNREAD laid=34 kept=0`
- kind: technical
- 提案: 上の観測の形を `st30_ahead_` の試験にする（unix の権限 0 で置き場を読めなくする）
- 処置: fixed D53
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 3 @ac003ad9af4b1252603816b5241fc80e5c7935b5）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R17. 本人の Q3（変わらない原本は前の週と共有する）を、製品の組み立てで固定する試験が無い。ハードリンクを必ず失敗させても `st30_` は全部通る
- 成果物: crates/server/src/backup/run.rs / crates/server/src/st30_tests.rs / tools/backup-roundtrip.sh
- 根拠: 複製の run.rs:988 の `link: |from, to| fs::hard_link(from, to)` を、必ず `Err` を返す形にして `cargo test -p ashiato-server --lib st30_` は rc=0・`215 passed; 0 failed`（観測用の 2 本を含む）。
  Scenario「毎週の完全は、変わらない原本を前の完全と共有する」の試験は `files.rs` の段へ試験の側の `hard_link`（st30_tests.rs:87）を渡すので、`run.rs` の `take` がリンクと `previous_full` を渡すことを見ていない。
  `tools/backup-roundtrip.sh`・`tools/release/backup-install.sh` を 共有 / ハードリンク / nlink / inode / `-ef` などで grep しても、共有を見る行は無い。外れると失敗にならず毎週全部を写し、置き場が原本 × 5〜6 週分に膨らむ
- kind: technical
- 提案: `run_once` で完全を 2 回取り、2 つの組の `media/` の同じファイルの `ino` が等しい（1 週目の元の置き場のファイルとは違う）ことを見る試験を足す
- 処置: fixed D14
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 3 @ac003ad9af4b1252603816b5241fc80e5c7935b5）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R18. `st30_sched_backup_waits_for_the_rewrite` が揺れる。本体の HEAD のまま `st30_` を 8 回走らせて 3 回落ちた（13.1 の検証と CI が落ちる）
- 成果物: crates/server/src/st30_tests.rs
- 根拠: 本体の試験の実行ファイルで `st30_` を 8 回（毎回 213 本・約 41 秒）走らせ、3 回 `212 passed; 1 failed`。毎回 st30_tests.rs:2688 の `[TableResult { table: "core.event", outcome: "failed", sqlstate: None }, …]`。
  `st30_sched_` だけを 8 回走らせると全部通る（19 本）。複製で `rewrite` の誤りを出させて 8 回走らせると 1 回落ち、中身は `ACQ PoolTimedOut`（purge_compaction.rs:253 の `pool.acquire()`）。試験は tokio の時計を止めて 60 秒ずつ進めるので、書き直しが接続を待つ間に時計が進むと接続の待ちの上限が先に来る、と読める（時計を進めた瞬間との一致は見ていない）。
  落ちるのは止めた時計の試験の中で、製品の書き直しの誤りだという観測は無い
- kind: technical
- 提案: 書き直しが `pool.acquire()` を通り終えた（例: `pg_stat_activity` で `VACUUM FULL` が待っている）ことを見てから時計を進める。直したら `st30_` を 10 回走らせて全部通ることを示す
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 3 @ac003ad9af4b1252603816b5241fc80e5c7935b5）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R19. R9・R11 の直し（断るときに前の印を戻す・写す元と重なる置き場を断る）は、`main.rs` の呼び出しを無効にしても試験も Windows 向け clippy も通る
- 成果物: crates/installer/src/main.rs / crates/installer/src/backup_dir.rs / tools/release/backup-install.sh
- 根拠: 複製の main.rs:3454-3455 を `let _ = backup_dir::check_sources(…);`（断らない）、:3502 を `failed(Some(&bytes[..0]))`（空の印に戻す）にして、`cargo test -p ashiato-setup` は 167 passed・25 passed・0 failed、`cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` も通った。
  足された試験 2 本は純粋な関数（`check_sources`・`failed_mark_steps`）だけを見る。`tools/release/backup-install.sh` に重なりを断る Scenario は無く（`原本`・`重な` の grep は 0 件）、spec にも「重なる置き場」の文は無い
- kind: technical
- 提案: `backup-install.sh` に「写す元の置き場と重なるフォルダを選ぶと断り、何も作らない」を足す（spec の distribution に Scenario も要る）。印を戻す方は、失敗を差し込めないなら、どの `MarkBefore` がどの手順になるかを純粋な関数に寄せて試験する
- 処置: fixed D47
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 9 @1b6517e59985ab7e3a940ed209e7d54ce9a3f565）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）
- 判定: ADDRESSED（re-review 11 @5bfe457065ad0d77c89a778c971af729f66fff91）

## R20. `check-scheduled-clock.sh` は、バックアップの `*.rs` が 1 つも無くても「OK」で rc=0 になる
- 成果物: tools/check-scheduled-clock.sh
- 根拠: 空のフォルダを渡す `BACKUP_SCHEDULE_DIR=$TMPDIR/empty tools/check-scheduled-clock.sh` が、`grep: …/empty/*.rs: No such file or directory` の後に「バックアップの予定は壁時計を直に読まない OK」で rc=0。フォルダの有無だけを見て、対象の本数を見ていない。`"$BACKUP_DIR"/*.rs` は直下だけなので、`backup/` の下に段を作って移しても同じ（下の段は走らせていない）。grep の失敗が `|| true` で消える
- kind: technical
- 提案: 対象が 1 本以上あることを確かめ、`find … -name '*.rs'` で下の段も見る。grep の rc=2 は落とす
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）

## code-verify の結論
- 結論: 申告と実測が一致しない（6 件。R15〜R20。検証コマンドは全部 rc=0 だが、13.1 の `st30_` は走らせ直すと 8 回中 3 回落ちる）。R1・R2・R7 の直しは効いている
- 確かめた範囲: 14 Task の検証コマンドを全部字面のまま（本物の `postgres:17` の往復・Windows 向け clippy・依存の検査を含む）。複製で 25 通りの変異（Q3・Q8・Q10〜Q12・D50・D53・R4・R10・R12）とインストーラの変異 2 回、時計と記録の観測用の試験 3 本、申し送り・壁時計の検査を壊す試し、`st30_` を本体のまま 8 回。Task 13 の Scenario の印 18 本は全部読んだ
- 見ていない範囲: Windows の本物（CI の `install-windows` は未実行。ACL・サービス・exFAT・`backup-dir`・同梱の `pg_*.exe`）。本物の `pg_basebackup` の `db/` の中身。外付けの抜き差しの実機。Task 13 の外の Scenario の印は、1 回目に抜き出した 6 本の他は 1 本ずつは読んでいない。`check-log-private.sh`・`backup-install.sh` を壊す試し

## security review（4de6689..46a256e）

見た経路:
- `GET /backup-status` → `api_router` の `access_log::middleware` → 資格情報なしは 401・収集アプリの token は 403 → 応答は時刻・数・大きさ・閉じた語だけ。前回（851ef01）の後に `lib.rs`・`access_log.rs` の差分は無い（4）
- 前回の後に足された `status.json` の欄（`last_attempt`・`clock_jumps`・`recount_pending`）→ 状態の置き場だけに書き、`BackupStatus` の欄に無い。新しいログの行に場所・名前・誤りの本文は無い（run.rs・status.rs を全部読んだ）（3）
- 組の名前・目録 → `SetName::parse` の形に合うフォルダだけ。消すのは `sets_dir` の直下の組の名前で、目録の中の場所は消す・書く場所に使わない（run.rs:852。増分の依り先も `SetName` か目録の照合だけ）（3）
- 選んだ置き場の `.part`（目録の無い組）→ `clean_leftovers` → `prepare_part` → `pg_basebackup`・`copy_files` → 組（4。R21）
- 既定の置き場の `.part` → 置き場を替えた後の回 → `clean_leftovers`（書く置き場だけ）・保持（取れた組だけ）（4。R22）
- `backup-dir`（前回の後の直し R9・R11 を含む）→ `check_folder`・`check_sources`・`Replace`・`write_place_mark`・断るときの片付け。外から来る文字列は `quoted` でだけ式に入る（2。やり直しの回の抜けは R21）
- 写しの役割の合言葉 → 環境でだけ渡る（`PGPASSWORD`・`\getenv`）。引数・ログに無い（3）
- 走らせ直しと更新が起こす一時の DB → `127.0.0.1` の一時の番号・`sspi map=repair` だけ。規則とログは Drop と `rollback` の始めで消す（main.rs の `TemporaryRules`・`discard_stale_temporary_database`）（2）
- 試験の DB のコンテナ（`backup-roundtrip.sh`）→ `-p 127.0.0.1::5432`。新しい外の送信先・証明書の検査の緩めは無い（2）
- 依存 `sysinfo 0.37.2`（`disk` だけ）と互換の範囲の版上げ（rustix・url ほか）。前回の後に `Cargo.toml` の差分は無い（2）

安全の決め手: `/backup-status` は `access_log::middleware` の判定を必ず通る —— 確かさ 4。作業ツリーの複製で `cargo test -p ashiato-server --lib -- st30_status_requires_the_web_login` が ok（資格情報なし 401・収集アプリの token 403）。ファイルの側の決め手「選んだ組の置き場の中にある物は、サーバか管理者が置いた」は成り立たない（R21）
見ていない範囲: 本物の Windows（ACL・junction・`backup-dir` の通し。CI の `install-windows` はまだ走っていない）。R21 の、間に物を置く競り合いそのもの。本物の `pg_basebackup` の `db/` の中身。`backup-install.sh` の中

## R21. 同じ PC のほかの利用者が、`backup-dir` の 1 回目を断らせて 2 回目を通させると、サーバはその人が仕込んだ `.part` を引き継ぎ、DB と原本の写しをその人が読める権限で（または、その人のリンクの先へ）書く。リンクなら先のファイルも消す
- 成果物: crates/installer/src/main.rs（`write_place_mark`・`prepare_backup_place`）・crates/server/src/backup/run.rs（`clean_leftovers`・`prepare_part`）・crates/server/src/backup/files.rs（`copy_tree`・`prune`）
- 根拠: 入口（インストーラ。確かさ 3）: 選ぶフォルダの親は、ほかの利用者が書ける（C: 以外の NTFS の既定・外付け）。新しい `sets` は親の権限を継いで作られ、`Replace` が絞るまで（PowerShell の起動と `Add-Type` の間）に `<組の名前>.part` を自分の明示の権限つきで置ける。1 回目は空でないので断る（main.rs:3401 `empty_if_created`）が、`cleanup_steps`（backup_dir.rs:278）は空のフォルダしか消せず、`sets` は**持ち主が管理者に替わったまま**残る（`Replace` が先に済んでいる）。2 回目は `created` に `sets` が入らない → `CheckDirectory` は持ち主が管理者なので通る → 直下の DACL は読み返しと合う → 空かの確かめは作った回だけなので飛ばす → 設定に書かれる。D47（仮）の「前からある `sets` は、持ち主が管理者か SYSTEM のときだけ受け入れる（ほかの利用者の物を置かせない）」が、この道具自身の断りで破れる。`Replace` は中の物の明示の権限・持ち主を替えない
  出口（サーバ。確かさ 4。作業ツリーの複製に試験を足し、サーバの本体のコードは変えずに走らせた。3 本とも「安全なら通る」形で FAILED）: (a) `20260101T000000Z-full.part`（0777）と `media`（0777）を先に置いて完全を 1 回取ると、取れた組と `media` は 0777 のまま（`SEC mode 777 20261130T170000Z-full` / `777 media` / `775 db`。本来は 0700）。Windows では継ぐ明示の ACE がこれに当たる。(b) `.part/media` を外のフォルダへのリンクにすると、`holds_files` の `is_dir()`・`create_private_dirs`・`prune`・写しがどれもリンクを辿り、外にあった `victim.txt` が消え、原本 `a.jpg` が外に書かれた（`SEC outside: ["a.jpg"]`）。Windows の junction は試していない
- kind: technical
- loss: exported
- 提案: インストーラ: 前からある `sets` は、空か、前の印 `place.json` が普通のファイルとしてある（通った回の跡）ときだけ受け、どちらでもなければ断る。断った回に残る `sets` も次に通らないようにする。
  サーバ: 引き継ぐのは自分が作ったと分かる残りだけにする（選んだ置き場では引き継がず消す、でもよい）。`media`・`archive-copy` がリンクなら辿らず、リンクだけを消す。上の (a)(b) を試験にする
- 処置: fixed D54 仮
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R22. 置き場を替えると、元の置き場の書きかけの組（DB 全体と原本の写し）がいつまでも残る。後で本文ごと消した記録も、30 日の保持の外でそこに残る
- 成果物: crates/server/src/backup/run.rs（`take`・`clean_leftovers`・`retention`）・design D46（仮）
- 根拠: 片付けは書く置き場の残りだけ（run.rs:878・904 の `scan_place(target)`）、保持は目録のある組だけ（`scan.sets`）。書かない方の `.part` を見る者がいない。できる形: 既定の置き場で DB を写し終えて原本で失敗した・途中で落ちた後に選ぶ。`backup-dir` 自身も、取っている最中かを見ずにサービスを止める（main.rs:3473）。選んだ置き場に届かない日の既定の回が失敗し、翌日に戻ったときも同じ。
  複製の試験で、既定の置き場に `20261129T000000Z-full.part`（`db/base`・`media/a.jpg`）を残し、置き場を選び、元の `a.jpg` を消して、60 日毎日取った（全部成功）: `SEC chosen sets 31 / default leftover ["db/base", "media/a.jpg"]`。選んだ置き場は 31 組に減ったのに、既定の書きかけは 60 日後も全部残る（確かさ 4）。spec「WHEN 次の回を取る THE SYSTEM SHALL 目録の無い組を片付ける」とも合わない。D17・Q6 が受け入れたのは、保持で消えていく組に残ることで、これは消える時が無い
- kind: technical
- loss: exported
- 提案: 既定の置き場の残りは、選んだ置き場に書く回でも片付ける（選んだ置き場が読める・書ける回なら、その逆も）。引き継ぎは書く置き場だけでよい。上の形を試験にする
- 処置: fixed D57 仮

範囲外: 前に選んでいた置き場の組（D36（仮））と目録の読めない組は、消した記録を含んだまま残り続ける（どちらも決めた形。前者は `docs/install.md` に書かれている）
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## /code-review（4de6689..4985d57）

見た: Claude Code の組み込みの `/code-review`（10 件）。写しは scripts/code_review_record.py

## R23. Stopping the Windows service during a backup does not finish until the backup step does. `succeeds` runs pg_basebackup/pg_verifybackup, and `copy_files` hashes and copies all originals, inside `spawn_blocking`. `run_windows_service` drops its tokio runtime before it returns, and that drop waits for running blocking tasks with no limit. Fix: keep the child handle and kill it on the stop signal, make the copy loop check a cancel flag, or end the runtime with `shutdown_timeout`/`shutdown_background`.
- 成果物: crates/server/src/backup/run.rs:1285
- 根拠: A multi-GB backup starts at 2:00, or 10 minutes after a late boot. The user then runs an update, an install re-run, `password` or `backup-dir`. `stop_service_and_wait_command` gives up after 180 s because the service stays in STOP_PENDING, so the command fails. On OS shutdown the process is killed partway, and an orphaned pg_basebackup can keep holding the `.part` files.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D55 仮
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R24. The server reads and parses every set's full manifest every 60 seconds, all day. `survey` calls `sets_in` for each place on each review, before it knows whether a backup is due. Each manifest lists every original with its path and SHA-256. Fix: return early when it is not yet due or already done today using `status.json`, or keep a small header file per set and cache the scan by directory mtime.
- 成果物: crates/server/src/backup/mod.rs:136
- 根拠: With 50,000 originals a manifest is about 7 MB. With 35 retained sets, and more while the clock guard holds old ones, the server reads and deserializes over 250 MB every minute, even when the answer is DoneToday. That causes constant CPU and memory use, and an external chosen drive never spins down.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D43
- 判定: NOT ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）: mod.rs:269-272: 選んだ置き場があり今日の組が既定にあって、選んだ置き場が DailyLimit のとき、waits(Default, 空の組) は seen.done を見ず偽になる。review では decide(Default) が DoneToday で試しを書かないので write_tested (mod.rs:193) も seen.done (mod.rs:205) も更新されず、最後の試しの 1 時間後から日付が変わるまで毎分 survey が全目録を読む（コードを辿って確認。実行はしていない）
- 判定: NOT ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）: backup/mod.rs:275-287: 選んだ置き場が印は合うが書けず、今日の組が無く、既定が上限だと、失敗は Default に数える(:228)ので waits(Chosen) は偽、done も無く :287 で false。毎分 survey が全目録を読み、試し書きもする(:191-192)。複製の観測用試験で 05:00〜06:00 に survey 60 回、pg_basebackup は 3 回のまま。D43 の「その日の上限のあいだは読まない」に反する。
- 判定: ADDRESSED（re-review 3 @ac003ad9af4b1252603816b5241fc80e5c7935b5）

## R25. Updates and install re-runs now fail for users whose Windows account name cannot be written in the ANSI code page. `configure_backup_database` always calls `temporary_ident_bytes`, which previously only `repair` needed. In an update this runs after the program swap and the migration, so a working machine goes through a full rollback. Fix: check it before anything is stopped or swapped, and skip the temporary-DB steps when the role, password and setting already exist, or treat the failure as 'no backup' with a warning.
- 成果物: crates/installer/src/main.rs:818
- 根拠: A user named with characters outside code page 1252 on an English Windows runs the new installer. The migration succeeds, then `repair_ident_bytes` returns an error and the update rolls back. Every later update fails the same way, so the machine can no longer be updated.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: escalated — deep.md 第 4 回 Q15 で本人に返した（別の席が D56 を否とした。`provisional-review.md`）。それまでの処置: D56 の形に直した
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）

## R26. A hung backup tool stops all later backups and the nightly rewrite with no error recorded. `succeeds` waits on `command.status()` with no time limit, and `Schedule.review` holds the shared maintenance lock for the whole run. `purge_compaction::run_once` then loops on `try_lock` indefinitely. Fix: add an upper time limit that kills the child and records `db_copy_failed`, so the lock is released.
- 成果物: crates/server/src/backup/run.rs:1280
- 根拠: pg_basebackup or pg_verifybackup stalls on a half-dead external USB drive or a stuck replication connection. The review loop never returns and status.json shows no failure. The VACUUM FULL that physically removes erased records does not run again until the server is restarted.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D55 仮
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R27. A refused `backup-dir` leaves a folder that the next attempt trusts, even with another user's files in it. `write_place_mark` checks for emptiness only when this run created `sets`. After a refusal, `cleanup_steps` cannot remove a non-empty folder, and `Replace` has already made Administrators its owner. The server then adopts any `<set name>.part` inside it (`clean_leftovers`/`prepare_part`). Fix: accept an existing `sets` only if it is empty or holds a regular `place.json`, and do not adopt leftovers (or follow a linked `media`/`archive-copy`) that the server did not create. Already recorded as R21.
- 成果物: crates/installer/src/main.rs:3401
- 根拠: Another local user drops `20260101T000000Z-full.part` with their own ACL into the new folder before its ACL is tightened. The first `backup-dir` refuses and the second succeeds. The next full backup is written into that user's `.part`, so they can read the DB copy and originals. If `media` inside it is a link, `prune` can delete files outside the place.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D54 仮
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）

## R28. A half-written set in the place not currently being written to is never removed. `take` cleans leftovers only from `scan_place(target)`, and `retention` deletes only sets that have a manifest. Fix: also clean leftovers in the other readable place (the default place whenever writing to the chosen one), and adopt only from the target. Already recorded as R22.
- 成果物: crates/server/src/backup/run.rs:904
- 根拠: A run to the default place fails after the DB copy and leaves a `.part` with the whole DB. The user then selects an external folder with `backup-dir`. All later runs go to the chosen place, so the full DB copy stays on C: indefinitely. It takes up space and keeps records that were later erased, past the 30-day retention.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D57 仮
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R29. If the installer stops between creating the default sets folder and running `takeown`, the folder stays owned by the installing user permanently. `ensure_backup_sets` runs `acl.own` only when this call created the folder, so a re-run sees AlreadyExists and skips it. Fix: run the ownership step every time (it is idempotent), or check the owner when the folder already exists.
- 成果物: crates/installer/src/main.rs:799
- 根拠: The installer is killed, or `takeown` fails, right after `create_dir`. The re-run reports success, but the user still owns `backups\sets`. An owner can rewrite the DACL, so the user's programs can give themselves write access and alter or delete backups. The intended state is that only the service can write.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D19
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）

## R30. `backup-dir` can leave the server stopped after it has already saved the new folder. `temporary.finish(trace)?` runs after the server is stopped and the settings are written, and an error there returns before `ensure_running`. The restart-on-error branch covers only the earlier steps. Fix: always try `ensure_running` first, then report the `finish` error.
- 成果物: crates/installer/src/main.rs:3510
- 根拠: Removing the temporary write ACE fails because an icacls or PowerShell command returns an error. The command exits with an error, the new folder is in effect, and `ashiato-server` stays stopped, so no records are received until someone starts it by hand.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D47
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）

## R31. Each `GET /backup-status` request walks every file of every retained set and parses every manifest. `count_place` calls `scan_place` and then `tree_bytes` for each set, with no caching and no limit on concurrent requests. Fix: record each set's size in its manifest or in status.json when it is taken, and sum those values.
- 成果物: crates/server/src/backup/status.rs:157
- 根拠: With 35 sets and tens of thousands of originals in the full sets, one request stats hundreds of thousands of files on a slow external disk and takes tens of seconds. A page that polls or reloads stacks these walks on the blocking thread pool.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D44
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）

## R32. The new wall-clock check prints OK even when it inspected no backup source files. It only tests that the directory exists, and both greps end in `|| true`, so an unmatched `*.rs` glob counts as 'no hits'. Fix: fail when no `.rs` file is found under `$BACKUP_DIR` (and search recursively), and fail on grep exit code 2.
- 成果物: tools/check-scheduled-clock.sh:37
- 根拠: The backup modules move into a subdirectory while `crates/server/src/backup` still exists. The check scans nothing and passes, so a direct `Utc::now()` in the schedule is no longer caught by CI.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @28bae373765d11ce28db4761bf2901ea2d4ef981）

## settle_review（re-review 1 @28bae37）: 処置の直しが新しく壊したもの

## R33. place_of が一時的に目録を読めないと place: None が控えに入り、目録の時刻と大きさが変わらない限り読み直さないので、サーバを起こし直すまでその組が sets.count / sets.bytes から抜ける（ログも出ない）。None は控えないのがよい。
- 成果物: crates/server/src/backup/status.rs
- 根拠: crates/server/src/backup/status.rs:190（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed D44
- 判定: ADDRESSED（re-review 2 @691d3b488dcbb3e8c28f5d8902a8d80f281860ec）
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）

## final review（4de6689..2abca0a）

見た: superpowers の code-reviewer（whole-branch）。重い 2 件（R34・R35）は捨てる worktree の観測用の試験で実測、R36 以降はコードを読んで確かめた。`st30_tests.rs` と `backup-install.sh` は全行でなく抜き取り。Windows では走らせていない。R1〜R33 に、直っていないものは見つからなかった。申し送り `docs/handoff/ST30.md` に開始時以降の追加は無い

## R34. 選んだ置き場の印を回の始めにしか見ないので、回の途中で置き場が替わると、印の無いフォルダに DB 全体と原本の写しを書く（Important）
- 成果物: crates/server/src/backup/run.rs（`probe_chosen`・`run_to`・`take`）
- 根拠: 印を読むのは `probe_chosen`（run.rs:329・350）だけで、`take`（run.rs:934）は `scan_place(target)` から書き終わりまで読み直さない。観測用の試験で、印を見た後に空きを測る差し込みで選んだ置き場を印の無い空の `ashiato-backups/sets` に替えると `PROBE ok=true mark=false names=["20261129T170000Z-full"]`（回は成功し、印の無い方に組がある）。spec.md:579・Scenario「選んだ置き場の印が合わなければ、そこに書かない」に反する。守った権限は `sets` だけで親はドライブの権限を継ぐので、C: でない NTFS ではほかの利用者が `ashiato-backups` を替えられる（R21 と同じ人・同じ失われ方の別の道。Windows の名前替えの動きは確かめていない）。回の途中の外付けの差し替えでも起きる。試験は crates/server/src/st30_tests.rs に足す
- kind: technical
- loss: exported
- 提案: `place.json` を開いて印を確かめ、その handle を回の終わりまで持つ（NTFS では開いた子孫が親の名前替えを止める見込み。要確認）。どの OS でも、`.part` を作った後・DB を写す前・原本を写す前・終える前に印を読み直し、合わなければ回を失敗にして `.part` を消す。上の形を試験にする。R37 と一緒に直す
- 処置: fixed D58 仮
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R35. 「戻した」印を、`extend_floor` を状態の記録に書き終える前に消すので、記録を書けない・その間に落ちると、戻す前の鎖に増分を積みうる（Important）
- 成果物: crates/server/src/backup/run.rs（`run_to`）
- 根拠: run.rs:687 の `fs::remove_file(config.restored_mark())` が、保持と `write_status`（失敗はログだけ）より前にある。観測用の試験: 選んだ置き場に完全を取る → 外す → 戻した印を置く → 既定の置き場の回で状態の記録を書けなくする → 戻して増分を取ると `PROBE kind=Incremental depends=Some("20261129T170000Z-full") mark=false`（依る組は戻す前の鎖）。premises P14 のとおり PostgreSQL も `pg_combinebackup` も気づかず通すので、壊れた組に気づけない。spec.md:10 の「『戻した』の印がある THEN 完全で取り、取れたら印を消す」の意図に反する。既存の `st30_place_restored_database_never_builds_on_an_older_chain`（crates/server/src/st30_tests.rs）は記録を書ける場合だけを見る
- kind: technical
- 提案: `write_status` が成功した後にだけ印を消し、失敗したら残す（代償は完全が 1 回増えるだけ）。上の形を試験にする
- 処置: fixed D46
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R36. 目録が一時的に「無い」と読めた取れた組を、同じ回で書きかけとして消す（Minor）
- 成果物: crates/server/src/backup/run.rs（`scan_sets`・`clean_leftovers`）
- 根拠: run.rs:454 は目録の NotFound をそのまま `leftovers` に入れ、`clean_leftovers`（run.rs:1328）は見直さずに `remove_tree` する。外付けが `read_dir` の後に外れて、消す前に戻ると、その置き場の取れた組が全部消える。コードを読んだだけで走らせていない。起きる条件は稀だが、失うのは置き場の組の全部。試験は crates/server/src/st30_tests.rs
- kind: technical
- 提案: `.part` の付かないフォルダを消す直前に、置き場の印が読めて、目録がまだ無いことを確かめ直す。確かめられなければ消さない
- 処置: fixed D46
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R37. `backup-dir` は設定にリンクを解く前の場所を書く。権限と印を付けた場所と違い、Windows では別のドライブの空きを測る（Minor。Task 12 F1 の持ち越し）
- 成果物: crates/installer/src/main.rs・crates/installer/src/backup_dir.rs
- 根拠: main.rs:3508 は `selected.folder()` を設定に書き、権限と印は `selected.resolved()`（main.rs:3326）。`measure_drive`（crates/server/src/backup/run.rs:94）は Windows では canonicalize しないので、ジャンクション `D:\link` → `E:\x` を選ぶと D: の空きで余白（D22）を判定する。理由の無い `no_space` か、E: を埋めることになる。D47「作る・権限を付けるのはリンクを解いた場所」とも食い違う
- kind: technical
- 提案: 設定と出力に `resolved()` を書くか、渡した場所と違えば断る
- 処置: fixed D47
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）

## R38. Scenario の印がある試験 2 本が、その主張を確かめていない（Minor。Task 4 F1・Task 11 F2 の持ち越し）
- 成果物: crates/server/src/st30_tests.rs
- 根拠: `st30_keep_latest_chain_survives_a_long_stop` は状態の記録が無いので時計の守り（`clock_ahead`）で保持が走らず、D5 を壊しても通る。`st30_place_retention_applies_to_each_place` は選んだ置き場に 9 日前からの組しか置かず、`assert_present(&chosen)` は保持が当たらなくても通る。規則そのものは crates/server/src/backup/plan.rs の試験が見ている
- kind: technical
- 提案: 前者は `last_attempt` が昨日の記録を置いて保持を走らせ、spec の GIVEN どおり鎖を 1 つにする。後者は選んだ置き場にも期限の切れた鎖を置き、消えることを見る
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R39. 手で戻す手順の 5 が、台本が途中で止まった後に戻した印を手で作るよう読め、「手順 1 と同じ組」が鎖の全部に読める（Minor。Task 7 F1・F3 の持ち越し）
- 成果物: docs/backup-restore.md
- 根拠: docs/backup-restore.md:111「`True` でなければ作ります」は、組み直しが目録と合わずに止まった場合にも印を作って先へ進める。:88「手順 1 と同じ組を渡します」は、台本に渡すのが戻す組の 1 つだけであることを書かない
- kind: technical
- 提案: 台本が成功を出していなければ手順 5 をやり直す、と書く。渡すのは戻す組のフォルダ 1 つ、と書く
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）

## R40. 「合言葉を引数に出さない」試験の、合言葉を見る assert は落ちようがない（Minor。Task 9 F1 の持ち越し）
- 成果物: crates/installer/src/backup_setup.rs
- 根拠: `st30_setup_password_is_passed_by_environment_not_arguments` が組む `role_command(layout, port)`（backup_setup.rs:53）は合言葉を受け取らないので、`!command.line().contains(password)` は常に真。合言葉を実際に渡す呼び出し（crates/installer/src/main.rs）を見ていない
- kind: technical
- 提案: 合言葉を渡して実行する命令まで組む純粋な関数にして、その引数と環境を見る
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）

## R41. `missing_archive_copies` は写しが 1 つ見つかっても残りのパスを見続け、後のパスが読めないだけで数の全体が空になる（Minor。Task 6 F3 の持ち越し）
- 成果物: crates/server/src/backup/status.rs
- 根拠: status.rs:249-254 の `found |= PathBuf::from(path).try_exists()?`。1 件の後ろのパスで I/O の誤りが出ると、写しが在ると分かっていても `?` で全体が `None` になる
- kind: technical
- 提案: 見つかったらそこで次の件へ進む
- 処置: fixed 6.1

前の席の Minor のうち、ここに挙げないもの（Task 4 F3〜F5・Task 5 F1・F4・Task 6 F1・Task 8 F1・F2・Task 9 F2・F4・Task 10 F1〜F4・Task 11 F3〜F5・Task 12 F2・F3・Task 13 F3・F4・Task 14 F1）は、この merge では残してよいと判断した。Task 4 F2・Task 7 F2 の可否は final reviewer の返答に無い。⚠️ のうち `place.json` の形の一致・サーバが選んだフォルダを作らないこと・`pg_waldump` の同梱・osv の 2 行の `Ruling:` は確かめた。残りは Windows の CI 待ち
- 判定: ADDRESSED（re-review 4 @ff0ae0304b2f51963d9c352f9dad4a860f66a44a）

## final review（4de6689..26f2f3c）

見た: superpowers の code-reviewer（whole-branch。2 回目）。捨てる worktree に HEAD と今の origin/main を merge した木（衝突は `crates/server/src/lib.rs` と `docs/testing.md` の 2 つ。手で解いた）で、`st30_` の試験 241 本（観測用 1 本を含む）・`ashiato-setup` の試験・Windows 向け clippy・`tools/backup-roundtrip.sh`（本物の PostgreSQL 17）などが通った。R1〜R41 に、直っていないものは見つからなかった。申し送り `docs/handoff/ST30.md` に開始時以降の追加は無い。
`st30_tests.rs` は 2abca0a..ff0ae03 の差分と関係する試験だけ、`backup-install.sh` は更新・`backup-dir`・lifecycle の段だけを読んだ。本物の Windows では走らせていない（`install-windows` はまだ一度も走っていない）。`check-licenses`・`check-vulns` の本体、`check-artifacts --self-test`、shellcheck は走らせていない

前の席の Minor: Task 4 F2 は残してよい（記録から時計を判定する道と記録を失う道は Task 13 の `st30_ahead_*` が見ている）。Task 7 F2 は解消している（`backup-roundtrip.sh` がサーバの書いた本物の目録で組み直す）。Task 10 F2 は 1 回目の final で残してよいとしたが、main が変わったので R42 に挙げる。ほかの可否は 1 回目のまま

## R42. 更新の後の版を `0.5.0` と直書きしているので、今の main を取り込むと CI の `install-windows` が落ちる（Important。Task 10 F2 に新しい根拠）
- 成果物: tools/release/backup-install.sh
- 根拠: backup-install.sh:575・:906 が `ashiato-server.exe --version | grep -Fq '0.5.0' || die`。origin/main の .github/workflows/ci.yml:676 は、ST61 で更新の試験の zip を `0.0.2:old 0.0.3:new …` で組むように変わった（この枝では `0.4.0:old 0.5.0:new`）。衝突は出ない。Scenario「ST30 より前のインストールを更新すると、設定と役割が足される」「更新しても、選んだ置き場の設定は変わらない」の印を出した直後、それぞれの確かめに入る前に die する。merge した木の読みで確かめた（Windows では走らせていない）。`--self-test` は rc=0 のままで、この食い違いを捕まえない
- kind: technical
- 提案: 版を直書きしない。渡された新しい zip を展開した `ashiato-server.exe --version` を読み、入った版がそれと同じで、旧 zip の版とは違うことを見る。自己試験に「版が違えば落ちる」を足す
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 9 @1b6517e59985ab7e3a940ed209e7d54ce9a3f565）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）
- 判定: ADDRESSED（re-review 11 @5bfe457065ad0d77c89a778c971af729f66fff91）

## R43. 戻した後に状態の記録を失うか壊すと `extend_floor` も消え、戻す前の鎖に増分を積みうる（Minor。R35 と同じ壊れ方の別の道）
- 成果物: crates/server/src/backup/run.rs（`read_status`・`run_to`・`write_set`）・crates/server/src/st30_tests.rs・openspec/changes/st30-daily-weekly-backup/design.md（D46（仮））
- 根拠: run.rs:749 で書く `extend_floor` は `status.json` にしか無く、run.rs:1060 が積む組をそれで選ぶ。merge した木の観測用の試験: 選んだ置き場に完全 → 外す → 戻した印 → 既定の置き場の回（印が消える）→ `status.json` を消す → 選んだ置き場を戻して増分を取ると `PROBE lost=true kind=Incremental dep=Some("20261129T170000Z-full")`（依る組は戻す前の完全）。壊した場合も、間に既定の置き場の完全が 1 回入って `full_required` が落ちた後に同じ結果。premises P14 のとおり PostgreSQL も `pg_combinebackup` も気づかない。「戻した」「その間ずっと選んだ置き場が外れていた」「記録を失った」の 3 つが重なる必要があり、次の日曜の完全で切れる（最長 6 日分）
- kind: technical
- 提案: 記録が無い・壊れている回で、読める置き場に組があるか置き場を選んでいるなら、その回を完全にし、`extend_floor` をその組の番号にする（番号は読める組の最大より大きくする）。代償は記録を失ったときに置き場ごとに完全が 1 回増えること。上の 2 つの形を試験にする。openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md:10 の「完全で取る」条件には、記録を失った回が無い（Scenario にこれと逆を決めるものは見つからない）ので、直すなら spec の文と合わせる必要があるかを settle が決める
- 処置: fixed D46
- 判定: ADDRESSED（re-review 5 @37fe2edf1aa9b7b96d8b0b2a7ba165521db9460e）
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

# code-verify 3 回目 — st30-daily-weekly-backup（2026-12-03。Task 15・16（Q14・Q15 の答え）の後）

HEAD `2496bb2e3`。作業ツリーの `git status --porcelain` と `git diff` は始めと終わりで同じ（どちらも空。途中で `check-artifacts.sh --self-test` が自分で `lib.rs` に足す `// self-test dirty` は、台本の終わりに消えたことを確かめた）。
壊す試しは全部 `$TMPDIR/cv3/mut`（rsync の複製・別の target・`ASHIATO_DB_PORT=55530`）で行い、本体のコードには触れていない。R1〜R43 と処置は書き換えていない。

## 申告と実測（3 回目）

申告: 16/16 Task が `[x]`。検証コマンドは tasks.md の `検証:` の行から字面のまま抜き出して全部走らせた（45 個。同じ字面は 1 回だけで、31 個）。

| Task | 検証コマンド（要点） | 申告 | 実測 |
|---|---|---|---|
| 1.1 | `st30_plan_`・≥ 30 | rc=0 | rc=0 一致 |
| 2.1 | `st30_media_`・≥ 8 | rc=0 | rc=0 一致 |
| 3.1 | `st30_run_`・≥ 10 / `check-artifacts.sh --self-test` | rc=0 | rc=0 / rc=0（808 秒）一致 |
| 4.1 | `st30_keep_`・≥ 16 / `check-licenses.sh` / `check-vulns.sh` | rc=0 | rc=0 / rc=0 / **rc=1（2 回とも）不一致**（R44） |
| 5.1 | `st30_sched_`・≥ 15 / `purge_compaction`・≥ 1 / `check-scheduled-clock.sh` | rc=0 | rc=0 / rc=0 / rc=0 一致 |
| 6.1 | `st30_status_`・≥ 6 / openapi / log-private | rc=0 | rc=0 / rc=0 / rc=0 一致 |
| 7.1 | `check-st30-handoff.sh` / grep の束 | rc=0 | rc=0 / rc=0 一致 |
| 8.1 | `backup-roundtrip.sh` / `--list` ≥ 9 | rc=0 | rc=0（120 秒。本物の `postgres:17`）/ rc=0 一致 |
| 9.1 | `st30_setup_`・≥ 10 / Windows 向け clippy / self-test | rc=0 | rc=0 / rc=0 / （3.1 と同じ字面）一致 |
| 10.1 | `backup-install.sh --self-test` / ng-observations | rc=0 | rc=0 / rc=0 一致 |
| 11.1 | `st30_place_`・≥ 25 / openapi / log-private | rc=0 | rc=0 一致 |
| 12.1 | `st30_backupdir_`・≥ 12 / clippy / self-test / grep / scenarios | rc=0 | 全部 rc=0（`scenarios: OK`）一致 |
| 13.1 | `st30_ahead_`・≥ 21 / `st30_`・≥ 199 / openapi / log-private / scenarios | rc=0 | 全部 rc=0 一致 |
| 14.1 | `check-st30-handoff.sh` / `--self-test` の `OK: 6/6` | rc=0 | rc=0 / rc=0 一致 |
| 15.1 | `st30_ahead_`・≥ 37 / `st30_`・≥ 248 / openapi | rc=0 | rc=0（37 本）/ rc=0（248 本、`247 passed`＋1、44.9 秒）/ rc=0 一致 |
| 16.1 | `st30_setup_`・≥ 15 / clippy / self-test / ng-observations / scenarios | rc=0 | rc=0（16 本）/ 他は同じ字面で rc=0 一致。CI `install-windows` は未実行（下の手 5） |

`cargo test --test <名前>` の形は無い。`st30_` 全体は 13.1 と 15.1 で 2 回走り、2 回とも通った（R18 の揺れは今回は出ていない。繰り返しは 2 回だけ）。

## 手ごとの結果（3 回目）

- **手 1**: Task 15 の試験に直に書いた日付を Python の `datetime` で計算し直した。`st30_ahead_plan_another_jump_counts_as_one_day`（12-10 から、12-11→2027-01-20 の 40 日のうち 39 日ずらす）= 2027-01-18、`…recount_counts_a_jump_between_jumps_as_one_day` = 2027-01-19、`…ten_jumps_in_a_row_advance_the_count_one_day_each`（3 日の飛びを 10 回、1 回 2 日ずつずれる）= 12-10＋20 日 = 2026-12-30。3 つとも試験の期待値と一致した。実装の出力を写した値ではない。Task 15 で変わったもう 1 つの期待値（st30_tests.rs の place の `plus(jumped, 10 + 39)`）は再計算していない
- **手 2**: `backup-install.sh` の新しい守り `assert_ansi_code_page_not_utf8`（コード頁 65001 で落ちる）の頭に `return 0` を足すと、`--self-test` は `NG: 壊れた入力で通った: assert_ansi_code_page_not_utf8` で rc=1（守りは自己試験で固定されている）。`check-artifacts.sh` の `ASHIATO_SETUP_TEST_` の検査は壊していない（`test_hook!` は `cfg(ashiato_test_build)` の中で、配る組み立てに文字列が入らない形だけを読んだ）
- **手 3**: `check_scenarios.py` は `scenarios: OK`。Task 15 の Scenario 2 本（st30_tests.rs:2384・:2398）を読み、主張（29 回目まで残る・30 回目で消える）を `assert_present` / `assert_absent` で観測していると見た。Task 16 の Scenario は `backup-install.sh` だけにあり、spec の THEN の「表せない理由」を見る行が無い（R46）
- **手 4**: Q14（1 日と数える）は両側で固定されている。複製で `KEPT_JUMP_SPAN` を 2 日にすると `st30_ahead_plan_` の 3 本と、29 回目の Scenario の試験が落ちた（30 回目の試験は通る）。0 日にすると同じ純粋な関数の 3 本と、30 回目の Scenario の試験が落ちた（29 回目の試験は通る）。Q15（警告を出して続ける）は固定されていない（R45）
- **手 5**: 名指しされた試験とコマンドは全部実在し、本数は下限以上（`st30_ahead_` 37・`st30_` 248・`st30_setup_` 16）。食い違いは 4.1 の R44。ほかに 2 つ:
  - 15.1 の本文は「直す前に、2 日の数え方で 29 回目の試験が落ちることを `scripts/verify-run 15.1 --focused` で記録する」と求めるが、evidence.jsonl と verify-attempts.jsonl の 15.1 は PASS だけで、`--focused` の FAIL の記録は無い（Task 15 の review F2 と同じ）。落ちることは上の手 4 で、2 日の変異を走らせて確かめたので、R にはしない
  - 16.1 の「終わりの条件（CI 待ち）」は満たされていない。PR #392 は draft で、head は `a03d6f02c`（今の HEAD `2496bb2e3` は push されていない）。`statusCheckRollup` は空で、`install-windows` はまだ一度も走っていない。R5 の処置（merge gate が見る）のとおりなので、新しい R にはしない
- **手 6**: Q15 の飛ばす判定を、更新（main.rs:1921）と走らせ直し・入れ直し（main.rs:2947 の `!init_database`）の両方が通ることを読んだ。更新は人が `ashiato-setup.exe` を走らせる形と読める（docs/install.md:36-48 の更新係は `update-check` の確かめで、インストーラを走らせる呼び出しを crates の中に見つけていない。走らせてはいない）。警告は stderr に出て、`run_setup` は `2>&1` で拾う。準備を飛ばした PC では、`ashiato_backup` も合言葉も無いので毎日の回が DB の写しで失敗し、`status.json` の `last_failure` に `db_copy_failed` が残ると読める（run.rs:1509-1522 は合言葉が無ければ `PGPASSWORD` を置かずに `--no-password` で呼ぶ。`db_copy_failed` を見る既存の試験 `st30_run_failed_copy_is_recorded_and_the_set_is_not_counted` は偽の道具を失敗させる形で、役割の無い DB では走らせていない）。その失敗が名前を表せないためだと示す道は無い。失敗を見せる道は R6 で ST32 に申し送ってあり、選んだ案の代償（uncaptured）は Q15 に書いてあるので、R にはしない。Q14 の代償（1 日に何度も飛ぶと早く消える）は design D52 に書いてある
- **手 7: 該当なし**（確かめた範囲: `plan_fix.py pending` は `[]`、`plan_fix.py check` は `[OK]` で rc=0。`correction-review.md` には触れていない）

## R44. 4.1 の検証 `tools/check-vulns.sh` が rc=1 になる。web の npm の依存 2 つに新しい勧告が出ている（main でも同じく落ちる）
- 成果物: tasks.md 4.1 / web/package-lock.json / tools/check-vulns.sh / .github/workflows/ci.yml:123
- 根拠: 本体の HEAD で 2 回走らせて、2 回とも rc=1。出力は `npm cross-spawn 7.0.6 GHSA-ghv9-86vm-4v8m … severity=9.2` と `npm minimatch 10.2.6 GHSA-c859-jr93-m5j4 … severity=5.4` の 2 行。この枝は `web/package-lock.json` と `osv-scanner.toml` を変えていない（`git diff --quiet origin/main HEAD -- …` rc=0）。`git clone --local` で origin/main（`caec66689`）を取り出して同じ台本を走らせても、同じ 2 行で rc=1。CI の job（ci.yml:123 `tools/check-vulns.sh --base "$BASE_SHA"`）も、PR の head を push すれば落ちると読める（CI では走らせていない）。4.1 の最後の証跡（evidence.jsonl 2026-11-29T07:14:55Z）と 2 回目の code-verify（11-30）では rc=0 だったので、その後に出た勧告と読める
  持ち主: cross-spawn は CH27（`gh pr list --search cross-spawn` で PR #398 `feat/ch27-cross-spawn-upgrade` が OPEN。変えるのは `web/package-lock.json` だけ。issue #393）。minimatch は issue #399（OPEN）だけで、どの change も持っていない —— CH27 の review/code.md R3（PR #398 の差分）は「minimatch は依頼の範囲外。扱う issue か change があるかを確かめ、無ければ起こす」と書き、CH27 の 1.2 の証跡も minimatch の 1 行で rc=1 のまま。`docs/changes/` に minimatch・GHSA-c859 を含むファイルは無い（grep 0 件）
- kind: defer
- 提案: ST30 の差分の外で、全部の枝に効く。cross-spawn は CH27 の merge を取り込む。minimatch は AGENTS.md の「依存の脆弱性」のとおり互換の範囲で上げるか例外の表に書く change を、issue #399 から立てる（`hx change`）。両方が main に入るまで、この枝の merge gate は CI のこの job で止まる
- 処置: rejected: ST30 の差分の外で、ST30 では直さない。再現: この枝の HEAD で `tools/check-vulns.sh` が `npm cross-spawn 7.0.6 GHSA-ghv9-86vm-4v8m` と `npm minimatch 10.2.6 GHSA-c859-jr93-m5j4` の 2 行で落ち、`git diff --quiet origin/main HEAD -- web/package-lock.json osv-scanner.toml` は rc=0（この枝は依存も例外の表も変えていない。main でも同じく落ちる）。直すのは `web/package-lock.json` で、cross-spawn は CH27（PR #398、OPEN。変えるのは同じ `web/package-lock.json`）が持つので、ここで上げると CH27 と同じ行を取り合う。minimatch は issue #399（ラベル 脆弱性、OPEN）が受け皿。両方が main に入れば、グラフが head を main に追従させた後の CI の job（ci.yml:123）で 4.1 の検査は通る。merge gate がその CI を見るので、落ちたまま merge されることはない
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 11 @5bfe457065ad0d77c89a778c971af729f66fff91）

## R45. 本人の Q15（名前を表せないときは警告を出して続け、前の版へ戻さない）を、手元の試験は何も固定していない。飛ばす枝を「失敗にして戻す」にも「止まらずに段へ進む」にも変えて、走らせた 16.1 の検証（`st30_setup_`・clippy・`--self-test`）は通る
- 成果物: crates/installer/src/main.rs:832-839（`configure_backup_database` の `Skip` の枝）/ crates/installer/src/backup_setup.rs:139・:158 / tools/release/backup-install.sh:588-619 / tasks.md 16.1
- 根拠: 複製で main.rs:837 の `return Ok(());` を 2 通りに壊した。
  - `return Err(notice);`（警告の後、更新を失敗にして前の版へ戻す = Q15 で本人が選ばなかった案）: `cargo test -p ashiato-setup` は `174 passed`・`25 passed`・0 failed、`st30_setup_` は 16 passed、`cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0、`backup-install.sh --self-test` rc=0
  - `Vec::new()`（警告だけ出して、空の対応表で段の列へ進む = 一時の接続の規則・DB の設定・役割・`server.json` に触る）: `cargo test -p ashiato-setup` は同じく全部通り、clippy も rc=0
  どちらも元に戻し、本体と同じであることを `cmp` で確かめた。16.1 の検証のうち `check-ng-observations.sh` と `check_scenarios.py` は、壊した状態では走らせていない（どちらも Rust のコードを読まない台本の形と印の検査）。
  試験 `st30_setup_unrepresentable_account_plans_skip_and_warns` が見るのは、純粋な関数 `preparation` が `Err` から `Skip(警告)` を返すことだけ。`…skip_decision_lives_in_one_place…` は `main.rs` の字面の数（`preparation(` が 1・`configure_backup_database(` が 3）を数えるので、枝の中身を変えても落ちない。16.1 の本文は試験に「名前を表せないと分かった時点で、…に触る命令を 1 つも組まないこと」を求めるが、それを見ていた `Preparation::steps` は ddb5d0364 で「本番が呼ばない」として消え（Task 16 の review F1）、主張が「Skip と警告の文」に狭まった。
  この決定を守るのは、`backup-install.sh` の Windows の Scenario（:588-619）だけで、`install-windows` はまだ一度も走っていない（PR #392 は draft・checks なし。上の手 5）
- kind: technical
- 提案: 枝を純粋な関数に寄せる（例: `preparation` が `Skip` のとき `configure_backup_database` が返す値と、組む段の列を返す関数を本番が使い、試験で「`Ok(())` を返し、段は 0」を見る）。寄せないなら、16.1 の試験の文を「担保は `install-windows` の Scenario」と書き直し、merge gate でその記録を見る
- 処置: fixed 16.1
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 9 @1b6517e59985ab7e3a940ed209e7d54ce9a3f565）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）
- 判定: ADDRESSED（re-review 11 @5bfe457065ad0d77c89a778c971af729f66fff91）

## R46. Windows の Scenario「利用者名を表せない管理者で…続ける」は、spec の THEN の「表せない理由」を見ていない。警告の後半の文しか照らさない
- 成果物: tools/release/backup-install.sh:604 / openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md:76 / crates/installer/src/backup_setup.rs:103-107
- 根拠: spec:76 の THEN は「出力に表せない理由と『この PC のバックアップは取れません』の警告があり」。`check_update_unrepresentable`（:588-619）で出力を照らすのは :604 の `assert_contains … 'この PC のバックアップは取れません'` の 1 行だけで、関数の中を `grep -n '表せない\|理由'` で探すと当たるのは見出しと `must_setup` の説明の語だけ。警告の文（backup_setup.rs:103-107）は理由を括弧の中に埋めるので、理由が空でも、別の理由（例: 名前と関係の無い失敗）でもこの行は通る。Windows では走らせていない（読んだだけ。`--self-test` はこの関数を通らない）
- kind: technical
- 提案: 更新の出力に、差し込んだ名前と `で表せない`（`console::repair_ident_bytes` の文の形）があることも `assert_contains` で見る
- 処置: fixed 16.1
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 9 @1b6517e59985ab7e3a940ed209e7d54ce9a3f565）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）
- 判定: ADDRESSED（re-review 11 @5bfe457065ad0d77c89a778c971af729f66fff91）

## code-verify の結論
- 結論: 申告と実測が一致しない（3 件。R44〜R46）。検証コマンドは 4.1 の `check-vulns.sh`（rc=1。main でも同じ）の他は全部 rc=0 で、本数も下限以上。Q14 の「1 日と数える」は両側（2 日・0 日）で試験が落ち、固定されている。Q15 の「続ける」は手元の試験では固定されておらず（R45）、守るのはまだ走っていない `install-windows` だけ
- 確かめた範囲: 16 Task の検証コマンド 31 個を字面のまま（本物の `postgres:17` の往復・`check-artifacts --self-test`・Windows 向け clippy・依存の検査を含む）。`check-vulns.sh` は origin/main の clone でも走らせた。Task 15 の期待値 3 つを Python で再計算。複製で `KEPT_JUMP_SPAN` を 2 日・0 日、Q15 の枝を 2 通り、`assert_ansi_code_page_not_utf8` を 1 通り壊して走らせた。Task 15 の Scenario 2 本と Task 16 の Windows の Scenario を読んだ。更新と走らせ直し・入れ直しの道が飛ばす判定を通ることを読んだ。`plan_fix.py pending` / `check`
- 見ていない範囲: Windows の本物（`install-windows` は一度も走っていない。絵文字の名前が Git Bash の `env` を通ってインストーラへ壊れずに届くか・ランナーの ANSI のコード頁が 65001 でないか・ACL・サービス・exFAT・同梱の `pg_*.exe`）。PR の CI（head が push されていない）。`st30_` の繰り返しは 2 回だけ（R18 の揺れの再発は見ていない）。Task 1〜14 の変異は 1・2 回目のものを信じ、今回やり直していない。2 回目（`10ae3f74b`）の後の R15〜R43 の直しと、そこで足された試験（213→248 本）も、この席では壊しておらず、re-review・final review の判定に依っている。`check-artifacts.sh` の `ASHIATO_SETUP_TEST_` の検査を壊す試し。本物の `pg_basebackup` の `db/` の中身。外付けの抜き差しの実機

## security review（56fffa8..d3bb8b4）

見た経路:
- `GET /backup-status`（`/api/backup-status` も `strip_api_prefix` で同じ道）→ `api_router` の `route_layer(access_log::middleware)`（`lib.rs:4652`）→ 許可の一覧（`access_log.rs:223-228`）に無いので `decided` の判定 → 未ログインは 401・収集アプリの token は `collector_allows` で 403 → `backup::status::get`。応答は時刻・数・大きさ・閉じた語だけ（`status.rs:41-55`。場所・ファイル名・誤りの本文の欄が無い）（4）
- 予定の仕事 → `copy_database`（`run.rs:1506-1527`）→ `pg_basebackup`。役割の合言葉は `PGPASSWORD` の環境変数だけで渡し、引数に出さない。道具の stdout/stderr は `Stdio::null()`（`run.rs:1543-1546`）で、ログは `kind`・`reason` の決まった語だけ（`grep tracing:: backup/*.rs`）（3）
- 原本と書庫の写しの段 → `files.rs:304-345` の `walk` はリンクを辿らず飛ばし、`remove_entry`（`files.rs:347-356`）もリンクの先を消さない。`.part` と組の置き場は Unix で 0700（`run.rs:1659-1673`）（2）
- 手で戻す台本 `tools/backup-restore-files.sh` → `read_manifest` が目録の `path`・`removed` の `..`・空・区切り・ドライブ付きを断り、`depends_on` も名前 1 つに限る → 出力は空のフォルダだけ（3）
- `ashiato-setup.exe backup-dir <フォルダ>` → 昇格前は `powershell_quote(windows_arg_quote(..))`（`commands.rs:388-397`。本人の権限のまま走るので境界を越えない）→ 昇格後は `check_folder`（ネットワーク・相対・状態とプログラムの置き場の中を断る）・`canonicalize`・`quoted`（曲がった単一引用符も重ねる。`backup_dir.rs:81-91`）→ `Replace` はリンクを開かず、開いた先と持ち主（管理者・SYSTEM・この回の作成者）を見てから同じハンドルで DACL を替える（`commands.rs` の `CheckDirectory`）。設定から読む本人の SID は `is_sid` で形を見る（3）
- インストーラの役割 → `role_sql` は `\getenv backup_pw BACKUP_PW` で環境変数から読み、`LOGIN REPLICATION` だけ（`backup_setup.rs:46-65`）。DB のログは `log_statement='none'`・`log_min_error_statement='panic'`（`db.rs:33`）なので `ALTER ROLE … PASSWORD` の文はログに残らない。合言葉は既存の秘密と同じ `server.json`（3）
- 本人が組を読めること → 組の置き場の ACL はサーバのサービスの書きと本人の読み（`backup_dir.rs:181-194`）。DB の置き場 `state\db` も前から本人に RX（`commands.rs:461-486` の `acl_targets`・`acl_commands`）なので、本人の利用者で走るものに新しく DB の中身が届くわけではない（3）
- 試験の組み立てだけの口 `ashiato-server backup run` → `#[cfg(ashiato_test_build)]`（`main.rs`）で、配る zip は `check-artifacts.sh` が `backup run [--full]` の文字列で落とす（自己試験で単独に落ちることも見ている）（2）
- 足した依存 `sysinfo 0.37.2`（crates.io・checksum 付き・`default-features = false, features = ["disk"]`）（2）

安全の決め手: 新しい HTTP の口は `/backup-status` の 1 つだけで、`access_log::middleware` は許可の一覧に無い道を、ログインした画面（`WebSession`）だけ通す —— 確かさ 4。`scripts/quiet-run st30sec -- cargo test -p ashiato-server st30_status_`（`--lib` の `--list` で 9 本）で `st30_tests::status::st30_status_requires_the_web_login ... ok` を含む 9 passed（未ログイン 401・収集アプリの Bearer 403・どちらも本文に `last_success` が無い）。
見ていない範囲: Windows の本物（ACL の読み返し・`Replace` のリンク検査・exFAT の拒否は `install-windows` に依り、ここでは走らせていない）。外付けを別の PC で読める・消した本文が組から戻る（D17）は、spec・`docs/install.md`・`docs/backup-restore.md` に書いた受け入れ済みの残りとして扱い、指摘にしていない。CI の `backup-install.sh`（使い捨ての runner で一時的に `pg_hba.conf` へ `trust` を足す）の中は流し読みだけ。

指摘なし

## /code-review（56fffa8..26a2d53）

見た: Claude Code の組み込みの `/code-review`（5 件）。写しは scripts/code_review_record.py

## R47. Several slow or drive-touching file operations run directly on a tokio worker thread, not through `blocking()`. A hung or very slow chosen external drive can therefore stall the async runtime while the maintenance lock is held. Affected calls: `finish()` (writes the manifest, fsyncs and renames on the chosen drive) at 1218, `remove_tree(&part.join(DB_SUBDIR))` (deletes a full DB copy that can be gigabytes) at 1114, `fs::rename` at 1134, `retention()` (scans both places and every manifest) at 768, `write_status` at 777, `extendable()` and `latest_files_elsewhere()`. The module says drive I/O goes to another thread so an unresponsive drive does not block (code.md R23), and TOOL_LIMIT only covers the external tools. Fix: wrap these calls in `blocking(...)` the same way `hold_mark`, `clean_leftovers` and `copy_files` are wrapped.
- 成果物: crates/server/src/backup/run.rs:1218
- 根拠: The chosen USB drive stops responding after the DB copy, during `finish()` or the retention scan → a runtime worker blocks with no time limit. HTTP handlers on that worker stall, the `MaintenanceLock` is never released so the nightly rewrite (purge_compaction) never runs, and TOOL_LIMIT never fires because no tool is running.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R48. On the incremental-to-full fallback, `writing.json` is changed to point at `full_part` before the `.part` folder is renamed. If the rename fails, the record points at a folder that does not exist while the real `.part` (holding the adopted media copy) stays on disk. The next round no longer adopts that `.part`, so `clean_leftovers` deletes it and all media is copied again. Fix: rename first and call `record_writing` after it succeeds, or put the old path back in the record if the rename fails.
- 成果物: crates/server/src/backup/run.rs:1133
- 根拠: The incremental DB copy is refused, then `fs::rename(part, full_part)` fails (for example antivirus has a file open, or a sharing violation on Windows) → DbCopyFailed. `writing.json` now names `...-full.part`, which does not exist. Next round: `last_written` does not match the leftover `...-incr.part`, so the leftover is deleted and every original file is copied from scratch.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R49. `free_name` reuses a name whenever its path is in `leftovers`, assuming `clean_leftovers` already removed that folder. `clean_leftovers` only logs when it cannot remove a leftover (`unfinished` is false because `read_dir` failed, `remove_tree` failed, or the mark check failed), so the folder can still exist. The round then copies and verifies the whole DB and media and fails only at `finish()`, when the rename onto the existing folder fails with ManifestUnwritable. Fix: in `free_name`, treat a leftover as free only if it no longer exists (for example check `!path.exists()` alone after cleanup).
- 成果物: crates/server/src/backup/run.rs:1381
- 根拠: An earlier round left a folder `20261201T170000Z-full` with no manifest, and it cannot be removed (permission or read error). A later round with the same start second picks that name, writes everything, and fails at `fs::rename(part, at.dir.join(name))` → ManifestUnwritable, which counts against the daily attempt limit.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R50. `can_write` ignores the result of removing a leftover `write-test.tmp` and then uses `create_new`. If something that cannot be deleted with `remove_file` sits at that name (a directory, or a read-only file), every write test fails and the chosen place is treated as unwritable for good, with no log saying why. Fix: remove a leftover directory too, or log a distinct kind when the leftover cannot be removed.
- 成果物: crates/server/src/backup/run.rs:421
- 根拠: A `write-test.tmp` directory ends up in the chosen sets folder (for example after a restore or copy by hand) → `remove_file` fails silently, `create_new` fails, `destination(true)` always returns Default with `chosen_unavailable`, and backups never go to the chosen drive again.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 11.1
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R51. When `ASHIATO_BACKUP_CHOSEN_DIR` is set but `ASHIATO_BACKUP_CHOSEN_ID` is missing or empty, `chosen` is still built with `id: None`. Then `ChosenProbe::readable()` is always false, so every round records `chosen_unavailable` and logs a warning, and nothing reports this as a settings error. Fix: in `from_values`, reject a chosen dir without an ID (or treat it as not chosen) and log a distinct `backup_config` kind.
- 成果物: crates/server/src/backup/run.rs:264
- 根拠: A settings file has CHOSEN_DIR but lost CHOSEN_ID (manual edit, or a partial write by the installer) → backups go only to the default place, and `/backup-status` shows `chosen_unavailable` every day as if the drive were unplugged, hiding the real cause.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 11.1
- 判定: ADDRESSED（re-review 6 @083887d15e194c430b88328510ff9a6cf04d7d3a）
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## final review（56fffa8..6870fbc）

見た: superpowers の code-reviewer（whole-branch。3 回目）。重点は 26f2f3c 以降（Task 15・16 と、R44〜R51 の処置）で、それより前は 1・2 回目の final と re-review の判定に依る。一時の worktree（6870fbcad）で `cargo test -p ashiato-server st30_`（254 本・0 failed）、`cargo test -p ashiato-setup st30_setup_`（17 passed）、`check_scenarios.py`（OK）、`backup-install.sh --self-test`（OK）が通った。clippy・`check-artifacts.sh --self-test`・`backup-roundtrip.sh`・本物の Windows（`install-windows`）は走らせていない。R1〜R51 に、直っていないものは見つからなかった。
申し送り `docs/handoff/ST30.md` は、origin/main で 8c7368875（CH28 の上流）が 1 項を足した（下の R58）。この枝の `docs/handoff/ST30.md` にはまだ無い。

前の席の持ち越し: Task 15 F2（`verify-run 15.1 --focused` の RED の記録が無い）は残してよい（code-verify 3 回目が `KEPT_JUMP_SPAN` を 2 日・0 日に壊して Scenario の試験が落ちることを確かめている）。Task 16 の ⚠️「走らせ直し・入れ直しの道が `configure_backup_database` を通るか」は読んで解消した（更新は main.rs:1920、走らせ直しと記録を残した入れ直しは main.rs:2946-2947 で `init_database` が偽）。Task 16 の ⚠️「Windows の本物」は未解消で、merge gate の CI（`install-windows`）に依る。Task 16 F1 は R45 の処置で解消している

## R52. R47 の残り: `free_name` が選んだ置き場の stat を tokio の worker で直に行う（Minor）
- 成果物: crates/server/src/backup/run.rs
- 根拠: run.rs:1148・:1190 の `free_name(sets_dir, …)` の呼び出しは `blocking` を通らず、run.rs:1463 の `free_name` は置き場（外付けでありうる）の `symlink_metadata` を見る。R47 の処置は「回の中で置き場に触る読み書きを `blocking` へ」だが、ここが残っている。直前の `still_holds` は `blocking` を通るので当たる窓は狭い
- kind: technical
- 提案: `free_name` の呼び出しを `blocking(...)` で包む
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R53. `free_name` は `<name>.part` の衝突を見ない（Minor。R49 と同じ種類）
- 成果物: crates/server/src/backup/run.rs（`free_name`・`part_dir`）・crates/server/src/st30_tests.rs
- 根拠: run.rs:1463 の `free_name` は組の名前のフォルダだけを見る。片付けられなかった同じ秒の `.part` が残っていると、`prepare_part` の作成か、完全への切り替えの rename（run.rs:1190 付近）で落ちる。Linux では空のフォルダへの rename が成功してしまう。落ちるのは写す前なので代償は R49 より小さく、同じ秒の衝突は稀
- kind: technical
- 提案: `free_name` で `<name>.part` も「ある」と数える。そうするなら、R48 の試験（`-full.part` を塞いで rename を落とす作り）の塞ぎ方を替える
- 処置: fixed D41
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R54. R48 の裏側: 完全への切り替えの rename の後で `record_writing` が落ちる（またはその間で落ちる）と、`writing.json` が消えた `-incr.part` を指したまま残る（Minor）
- 成果物: crates/server/src/backup/run.rs
- 根拠: run.rs:1190-1203 は rename の後に `record_writing(config, &part)` を呼ぶ。そこで落ちると次の回は `-full.part` を引き継がずに消し、原本を写し直す。データは失わず、写し直しの時間だけ。書くのは状態の置き場（C:）なので起きにくい
- kind: technical
- 提案: 直さないなら design（R48 の処置の D）に残る窓として書く。直すなら、次の回の引き継ぎで記録の `-incr.part` が無く同じ名前の `-full.part` があればそれを引き継ぐ
- 処置: fixed D41
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R55. R47 の FIFO の試験は、回が目録を読まない形に変わると落ちずに止まり続ける（Minor）
- 成果物: crates/server/src/st30_tests.rs
- 根拠: st30_tests.rs:1256-1262 の救出のスレッドは FIFO を blocking で開く。読み手が来ないとそのまま止まり、試験は失敗でなく停止になる
- kind: technical
- 提案: 救出の側も `O_NONBLOCK` で開いて再試行し、期限までに読まれなければ失敗にする
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R56. （持ち越し）補助の関数 `ten_jumps_then_daily` の名前・説明・引数がずれている（Minor。Task 15 F1）
- 成果物: crates/server/src/st30_tests.rs
- 根拠: st30_tests.rs:2505。名前に `then_daily` とあるが毎日の回は呼び出し側の `daily_rounds` が回す。説明は無い引数 `days` に触れ、`kind` は常に Full、戻り値の 10 は固定
- kind: technical
- 提案: 名前を `ten_jumps` などにし、説明を「最後に飛んだ回の日と、飛んだ回の数」に直し、`kind` を消すか固定にする
- 処置: fixed 15.1
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R57. （持ち越し）`st30_setup_skip_decision_lives_in_one_place_reached_by_every_path` が `main.rs` の字面の数を数える（Minor。Task 16 F2）
- 成果物: crates/installer/src/backup_setup.rs
- 根拠: backup_setup.rs:211 の試験は `include_str!("main.rs")` の中の `configure_backup_database(` が 3 などを数える。コメントや名前の変更で落ち、呼ぶ道の意味は見ない。R45 の処置で本当の担保は `prepare_with` の試験に移った
- kind: technical
- 提案: 補助として残すなら、何を守る試験かをコメントに書く。数える対象をコメントを除いた呼び出しに絞るか、消してよい
- 処置: fixed 16.1
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）

## R58. 申し送り「ch28-bundle-vcruntime140-1 D11 — 配布物の検査の偽の exe は、読み込みの表を持つ PE にする」への合わせ
- 成果物: tools/release/check-artifacts.sh（`win_fixture`）・tools/release/pgsql.lock
- 根拠: docs/handoff/ST30.md（origin/main 8c7368875 が足した節）。ST30 は check-artifacts.sh:459 の `win_fixture` で空の `pg_basebackup.exe`・`pg_combinebackup.exe` などを作る。CH28 は zip の中の全部の exe・dll の読み込みの表を見る検査（`tools/release/check-dll-imports.sh`）を足し、空のファイルは落ちる。今の origin/main には CH28 の上流（#401）だけが入り、`fake-pe.py`・`check-dll-imports.sh` はまだ無い（`git ls-tree origin/main tools/release/` で 0 件）
- kind: defer
- 提案: 申し送りのとおり「後から merge する側が合わせる」。CH28 の実装が先に main に入ったら、ST30 は足す exe を `tools/release/fake-pe.py` で作り（`VCRUNTIME140.dll`・`KERNEL32.dll` を読む形）、`pgsql.lock` の注記を CH28 の形に合わせる。ST30 が先なら ST30 では何もしない（CH28 が合わせる）。settle の時点の origin/main で判断する
- 処置: rejected: ST30 で今変えるものが無い（指摘の提案どおり「ST30 が先なら ST30 では何もしない」の場合に当たる）。再現: settle の時点（2026-12-03）で `git fetch origin main && git ls-tree origin/main tools/release/ | grep -E "fake-pe|check-dll"` が 0 件で、CH28 の実装（読み込みの表の検査と偽の PE を作る道具）は main に無い。CH28 の側は `git show origin/main:openspec/changes/ch28-bundle-vcruntime140-1/design.md` の D11（118〜121 行）で「CH28 が後なら、pgsql.lock の注記を ST30 の形の上で直す」と自分で持っている。`docs/changes/CH28.md` はこの枝に無いので followup の先にできず、CH28 への新しい申し送りも要らない（決めたことは CH28 の design にある）。CH28 の実装が ST30 より先に main に入れば、グラフが head を main に追従させた後の CI の `check-artifacts.sh --self-test` が空の exe で落ち、merge gate がその CI を見るので、合わせないまま merge されることはない
- 判定: ADDRESSED（re-review 7 @48fd14ba9b63595aed187a6022daa789a751cb58）
- 判定: ADDRESSED（re-review 11 @5bfe457065ad0d77c89a778c971af729f66fff91）

## final review（56fffa8..c2a984c）

見た: superpowers の code-reviewer（whole-branch。4 回目）。重点は 6870fbc 以降（R52〜R58 の処置 48fd14ba9）で、それより前は 1〜3 回目の final と re-review の判定に依る。一時の worktree（c2a984c14）で `cargo test -p ashiato-server --lib st30_`（255 passed・0 failed）、`cargo test -p ashiato-setup st30_setup_`（17 passed）、`cargo clippy -p ashiato-server -p ashiato-setup --all-targets -- -D warnings`、`cargo fmt --check` が通った。わざと壊して、`free_name` の `.part` の確かめを外すと `st30_run_unremovable_leftover_part_name_is_not_reused` が、R54 を旧い順に戻すと `st30_run_unrecorded_switch_to_full_puts_the_part_back` が落ちることを確かめた。`backup-roundtrip.sh`・`check-artifacts.sh --self-test`・`backup-install.sh --self-test`・Windows 向けの clippy・本物の Windows（`install-windows`）は走らせていない。R1〜R58 に、直っていないものは見つからなかった。
申し送り `docs/handoff/ST30.md` は、3 回目の final（R58）の後に増えた項目が無い（origin/main 688a759c7 で 4 節。`fake-pe.py`・`check-dll-imports.sh` はまだ origin/main に無い）。

## R59. R47・R52 の残り: `copy_database` の終わりの目録の確かめが、選んだ置き場の stat を tokio の worker で直に行う（Minor）
- 成果物: crates/server/src/backup/run.rs
- 根拠: run.rs:1623 の `Tool::Done if !db_manifest_path(part).is_file() => Tool::Failed` は `blocking` を通らない。`part` は選んだ置き場（外付けでありうる）の中。R47 の処置は「回の中で置き場に触る読み書きを `blocking` へ」。直前まで道具が同じドライブに書いていたので、ここで初めて応答が止まる窓は狭い
- kind: technical
- 提案: 判定を `blocking(move || path.is_file()).await.unwrap_or(false)` にする。直さないなら R47 の処置の範囲として design に残す
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）

## R60. D41 の「残る窓」の説明が、記録も名前の戻しも落ちた二重の失敗を書いていない（Minor。nit）
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D41）・crates/server/src/backup/run.rs
- 根拠: run.rs:1203-1209 は `record_writing` が落ち、さらに名前を戻す rename も落ちると `*written = Some(full_part)` にして終える。このとき `writing.json` は無い `-incr.part` を指したままなので、次の回は `-full.part` を引き継がずに消し、原本を写し直す（データは失わず、写し直しの時間だけ）。D41 とコメントは「替えた直後にサーバが落ちた窓だけは残る」としか書いていない
- kind: technical
- 提案: D41（とコメント）に、二重の失敗のときも写し直しになることを一言足す
- 処置: fixed D41
- 判定: ADDRESSED（re-review 8 @e26ad08f6f7b257fc8b0a5588c4dfd19f90b990b）
- 判定: ADDRESSED（re-review 10 @6c594586291cc28ba66a8d3b0b158da1d1d7214e）
