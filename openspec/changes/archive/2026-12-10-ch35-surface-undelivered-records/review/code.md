<!-- 処置の判定: re-review -->
# CH35 code-verify（HEAD b44865e1f）

## 申告と実測

申告: tasks.md の `- [x]` は 26/31 項（`[ ]` は 1.2・9.3（本物の Windows）と 13.1〜13.3（確認バッチ））。`[x]` の検証コマンドは 49 本。
実測: 49 本を tasks.md から抜き出して、この worktree で 1 本ずつ走らせた（`.superpowers/sdd/tmp/a/cv/runall.sh`・結果は同じ所の `results.tsv`）。

| 項 | 検証コマンド（要点） | 実測 |
|---|---|---|
| 1.1 | `cargo test … --lib ch35_watch_cmd_` + `--list ≥4` | 一致（rc=0） |
| 2.1 | `ch35_hb_ ≥8` / `check-migrations.sh` / `check-immutable.sh` / `check-contract-version.sh` | 一致（4 本 rc=0） |
| 2.2 | `ch35_export_ ≥1` / `export_view_columns_ ≥2` | 一致（※） |
| 3.1 | `ch35_judge_ ≥7` | 一致 |
| 3.2 | `ch35_inputs_ ≥3` / 絞った実行 | 一致（※） |
| 3.3 | `st14_judge_ ≥24` / `st14_inputs_ ≥24` | 一致（※） |
| 4.1 | `ch35_api_ ≥5` / `check-openapi.sh` | 一致（※） |
| 4.2 | `ch35_api_fixture_ ≥3` | 一致（※） |
| 4.3 | `st14_api_ ≥11` / `st14_ledger_ ≥9` | 一致（※） |
| 5.1 | `ch35_log_hourly_ ≥2` / `check-scheduled-clock.sh` / `check-log-private.sh` | 一致（※） |
| 5.2 | `ch35_log_body_ ≥3` / `st09_up_put_ ≥24` / `check-log-private.sh` | 一致（※） |
| 6.1 | `ch35_pc_hb_ ≥7` / `heartbeat ≥29` | 一致 |
| 7.1 | `ch35_unsent_decide_ ≥7` | 一致 |
| 7.2 | `ch35_unsent_runtime_ ≥13` | 一致 |
| 7.3 | `st56_gate_ ≥16` / `st50_ ≥36` | 一致 |
| 8.1 / 8.2 | `ch35_notice_ ≥5 / ≥13` / `outage_ ≥20` | 一致 |
| 9.1 / 9.2 | `ch35_watch_run_ ≥13` / `ch35_watch_install_ ≥2` | 一致 |
| 10.1 / 10.2 | gradle `*Ch35HeartbeatUnsentTest* ≥10` / `*Ch35OutageReasonTest* ≥10` / `*OutageNotice* ≥5` | 一致（3 本 rc=0。131 秒・13 秒・9 秒） |
| 11.1 / 11.2 | vitest `outage-band.test.tsx` / playwright `ch35-outage-band.spec.ts ≥9` | 一致（e2e は `9 passed`） |
| 12.1 | `tools/smoke.sh` | 一致（rc=0） |
| 12.2 | `grep` 2 本 | 一致 |
| 12.3 | `check_scenarios.py` / clippy `-D warnings` / 契約 / openapi / log-private / `st14_ ≥103` / `st56_ ≥68` | 一致（※ は `st14_`） |

※ 1 回目は rc=101 だった。原因は試験ではなく走らせた順にある。`check-immutable.sh`（2.1）と `smoke.sh`（12.1）は、終わりに `docker compose down -v` で DB を止める。
その後の DB を使う試験は、`テスト用 DB へ所有者で接続できない: … Connection refused (os error 111)` で落ちていた（`.superpowers/sdd/logs/20261209-050345-ct.log`）。`tools/db.sh up -d --wait db && tools/db-roles.sh` で起こし直し、該当の 12 本を 1 本ずつ走らせ直した。12 本とも rc=0 だった（`.superpowers/sdd/tmp/a/cv/rerun.tsv`）。

**検証コマンドは申告どおり**: `[x]` の 49 本は全部 rc=0 で、名指しのテストもターゲット（`crates/collector-windows/tests/runtime_windows.rs` を含む）も実在した。
ただし、検証が振る舞いを守っていない所が R1〜R5 の 5 件あった（結論は「不一致」とする）。

## 手ごとの実測

- **手 1（固定値の再計算）**: 携帯の試験 `Ch35HeartbeatUnsentTest` が直書きしている 4 つの時刻を、python の `datetime` で発信時刻 `2026-12-05T12:00:00Z` から計算し直した。4 つとも一致した。
  - 20 時間前: `2026-12-04T16:00:00Z`
  - 40 日前: `2026-10-26T12:00:00Z`
  - 30 日で切る: `2026-11-05T12:00:00Z`
  - 未来なら作った時刻: `2026-12-05T12:00:00Z`

  サーバの試験 `ch35_hb_` は、router 越しに生存信号を送り、`core.heartbeat` の 2 列を SQL で直に読んでいる（`ch35_heartbeat_tests.rs:51-60`）。主張の階層（行に残る）と試験の階層は合っている
- **手 2（ガードを壊す）**: R2。`check-immutable.sh` は、新しい 2 列の書き換えを素通しにしたトリガでも rc=0 になった。
  `check-log-private.sh` は、足した欄 `route`・`content_length` を、理由つきで許可の一覧に載せていた（`tools/check-log-private.sh:38-44`）。値は `MatchedPath` と数だけで組んでいる（`ingest_tally.rs:105-139`）。この検査そのものは壊していない
- **手 3（Scenario と test）**: `python3 scripts/check_scenarios.py . ch35-surface-undelivered-records` は rc=0（`scenarios: OK`）。人間の確認待ちは 2 件で、CH35 のものは `見張りのタスクの登録は管理者の確認を求めない`。
  spec の Scenario は collection-coverage 99・desktop-collection 48・device-collection 10 の計 157 本で、新しい 112 本と元からの 45 本の和に合う。
  偽物を通る試験を 2 本読んだ。主張と観測の階層は合っていた。
  - 「見張りは記録を送らない」（`watch.rs:436-447`）: 置き場の 5 行が残ることと、問い合わせが 1 回であることを見る
  - 413 のログの試験（`ch35_log_tests.rs:203-213`）: router 越しに、本文の印と資格情報が無いことを見る

  ただし R1（本番の配線は試験の外）・R4（印の先が走ったことのない試験）・R5（依頼の主な Scenario が本番の送る間隔では成り立たない）がある
- **手 4（本人の決定が試験で固定されているか）**: HEAD の複製（`git archive HEAD`。作業ツリーの外の一時フォルダ）で、値と振る舞いを 1 つずつ壊した。次の 16 の壊し方は、どれも名指しの試験が落ちた（rc=101 か gradle の rc=1。ビルドの失敗ではない）。
  - Q2 の 6 時間を定数で壊した → 4 本落ちた。定数を残して比較だけ 5 時間にした → 3 本落ちた（`ch35_unsent_runtime_413_notifies_once_after_six_hours` ほか）
  - 見張りの 10 分 → `ch35_watch_run_alive_window_is_ten_minutes` が落ちた
  - 見張りの 24 時間 → `ch35_watch_run_unreachable_for_24_hours_notifies_once` が落ちた
  - 出し直しの 24 時間 → 2 本落ちた
  - `/SC HOURLY` → `ch35_watch_cmd_register_literal` が落ちた
  - Q4（PC は自分のソースの not_sending を外す）→ 4 本落ちた
  - Q7（送れていない → 止まっている で鳴らし直す）: PC は 6 本、携帯は `Ch35OutageReasonTest` の 4 本が落ちた
  - Q6（送らない印を時刻から外す）: PC の `outbox.rs` は 7 本、`withheld.json` を使わない形は `ch35_unsent_runtime_marked_413_record_stays_out_after_restart`、携帯の台帳は 2 本が落ちた
  - サーバ: not_sending の閾値を 2 倍にした → 5 本落ちた。止まっているが先 → 3 本落ちた。発信時刻で切る SQL → `ch35_inputs_enqueued_after_emitted_is_clamped` が落ちた。最新の 1 件 → 3 本落ちた

  **値を変えても全部通る、という定数は見つからなかった。**
- **手 5（`[x]` と実体）**: 上の表のとおり。`[x]` の 26 項は全部、名指しのテストが実在し、rc=0 で、`--list` の下限も満たした
- **手 6（隙間）**: R3（積んだ時刻の控えが書けないと、何日詰まっても知らせが出ない）と R5。
  隙間でなかったものも 2 つ確かめた。
  - 応答が読めない 2xx: `rejected=true`（`sender.rs:520-529`）から理由「サーバに断られています」になる
  - 控えの書き直し（`rewrite_enqueued`）: `atomic_write` で、途中で落ちても全行の時刻を失う形ではない
- **手 7**: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/ch35-surface-undelivered-records` は `[]`。確かめた範囲: 機械が承認した訂正の有無）

## R1. 送れない通知と携帯の未送信は、本番の配線を外しても試験が通る
- 成果物: `crates/collector-windows/src/main.rs:263-266` / `collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt:1369` / `crates/collector-windows/src/runtime.rs:1787-1789`（試験の `ch35_attach`）
- 根拠: 依頼の主な試験（「413 が続き…6 時間を超えると通知が 1 回出る」ほか 7.2 の 13 本）は、試験の土台 `ch35_attach` が `rt.set_unsent_notice(...)` を自分で付けてから回している。
  本番でこれを付けるのは `main.rs:263` の 1 か所で、`#[cfg(windows)]` の中にある。
  - (a) PC: 複製で `main.rs:263-266` の `rt.set_unsent_notice(...)` を消し、`cargo test -p ashiato-collector-windows ch35_` → rc=0（`67 passed; 0 failed`）。
    `crates/collector-windows/tests/runtime_windows.rs` に `unsent` と「記録を送れていません」の字は 0 件（`grep`）なので、CI の Windows の job でも落ちない
  - (b) 携帯: 複製で `LocationService.kt:1369` を `unsent = null,` にした。gradle `--tests "*Ch35*" --tests "*Heartbeat*" --tests "*LocationService*"` → rc=0（`BUILD SUCCESSFUL`、testcase 100 本）。絞らずに `:app:testDebugUnitTest` を全部走らせても rc=0（`BUILD SUCCESSFUL`、testcase 1059 本・失敗 0）。
    携帯の生存信号に未送信を載せる配線はここ 1 か所だけで（`grep "HeartbeatEmitter("`）、`androidTest` に Ch35 の試験は無い

  どちらの配線が抜けても、依頼の本体（PC の札 `unsent`・携帯の `unsent_oldest_enqueued_at`）は本番で無言のまま消え、上の検査は緑のまま残る。ST01 の「Fake で素通り」と同じ型
- kind: technical
- 提案: 携帯は、計測テストか Robolectric で、`LocationService` が積む生存信号の原文に `unsent_records` があることを 1 本見る。
  PC は、`runtime_windows.rs` で本物の組み立て（`main` の経路）が札 `unsent` を出すことを 1 本見る。または組み立てを `main.rs` から試験できる関数へ移し、Linux で見る
- 処置: fixed 7.2 —— PC: 通知の係の配線を `main.rs` から `Runtime::attach_notices`（`runtime.rs`）へ移し、`main` はそれを呼ぶだけにした。試験 `ch35_unsent_runtime_production_wiring_shows_unsent` が全部の札を受ける偽の差出人で同じ経路を通る（`attach_notices` から送れない通知の 1 行を外すと落ちることを確かめた）。携帯: `Ch35LocationServiceUnsentTest` が本物の `LocationService` を起こし、位置の生存信号の原文に `unsent_records`・`unsent_oldest_enqueued_at` があることを見る（`LocationService.kt` の配線を `unsent = null` にすると落ちることを確かめた）
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）
- 判定: ADDRESSED（re-review 2 @86ccea1bd7495b5af714a80dc6f23b44f33e8bc7）

## R2. 書き換え禁止の検査は、新しい 2 列（`unsent_records`・`unsent_oldest_enqueued_at`）を見ていない
- 成果物: `tools/check-immutable.sh:178` / `migrations/202612081200_heartbeat_unsent.sql`
- 根拠: 列ごとに書き換えを投げる繰り返し（`for col in raw content_hash received_at emitted_at capturable blockers attempts successes device_id user_id id`）に、新しい 2 列が無い。
  - 壊して走らせた: 作業ツリーで一時的に、CH35 の移行の末尾へ `CREATE TRIGGER heartbeat_immutable BEFORE UPDATE OF <上の 11 列> OR DELETE …` を足した（新しい 2 列の書き換えだけ素通しにする）。`scripts/quiet-run immutable -- tools/check-immutable.sh` → **rc=0**（193 秒・`書き換え禁止 OK`）。そのあと元に戻した（前後の `git status --porcelain` と `git diff` は同じ）
  - 壊しが効いていた: 使い捨ての database `cvprobe` に同じ移行の並びを当てた。`UPDATE core.heartbeat SET unsent_records=0, unsent_oldest_enqueued_at=NULL` が通り、`0|` に書き換わった（`raw` の書き換えは拒まれた）
  - 比べた: 元の移行では、同じ `UPDATE` が `生存信号は書き換えられない（FR-78 …）` で拒まれる

  いまの保護は効いているが、それを守る検査が無い。この 2 列は not_sending の判定の材料で、design D2 は「書き換えを拒む表に入り、後から直せない」を前提に Q6 を本人へ返している
- kind: technical
- 提案: `tools/check-immutable.d/<YYYYMMDDHHMM>_ch35-heartbeat-unsent.sh` に、2 列の `UPDATE` が拒まれることを見る節を足す（共有の台本の末尾には書き足さない。AGENTS.md）
- 処置: fixed 2.1 —— `tools/check-immutable.sh` の生存信号の節の列ごとの繰り返し（既存の節の中身）に `unsent_records`・`unsent_oldest_enqueued_at` を足した（再実行で「OK 生存信号の unsent_records の書き換えは拒まれた」「… unsent_oldest_enqueued_at …」、`書き換え禁止 OK`。`tools/check-shared-appends.sh` → 共有の本体 OK）。加えて `tools/check-immutable.d/202612091200_ch35-heartbeat-unsent.sh` を足した。未送信の 2 列を持つ生存信号を置き、2 列の `UPDATE` 4 通りを所有者とアプリの役割の両方から撃って拒まれること、値が変わっていないことを見る（共有の台本には書き足していない）。`tools/check-immutable.sh` は rc=0（`書き換え禁止 OK`、新しい 8 行が OK）
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）

## R3. PC の積んだ時刻の控えが書けないと、何日詰まっても送れない通知も「送れていない」も出ない（失敗はログにも残らない）
- 成果物: `crates/collector-windows/src/outbox.rs:205-220`（`note_enqueued`）/ `outbox.rs:126-148`（`oldest_enqueued_at`）/ design D7（仮）
- 根拠: 控えの追記は `let _best_effort = …append(true)…write_all(...)`（`outbox.rs:215`）で、同期もせず、失敗してもログを出さない。コメントは「控えは日数の表示だけに使い」のままである（`outbox.rs:202-204`）。
  CH35 でこの控えは、PC の札 `unsent` とサーバの not_sending の**ただ 1 つの根拠**になった（控えの無い行は時刻に入らない。D7）。
  - 確かめ方: 複製の `outbox.rs` の試験に一時的な 1 本を足した。控えの置き場（`outbox.enq.jsonl`）に directory を置いて追記を失敗させ（権限の拒否・ディスクの失敗の代わり）、3 件積む → `count=3 oldest=Some(…)`（メモリにはある）。開き直して 30 日後の時刻で読む → `count=3 oldest=None`
  - 起きること: 再起動の後は、この 3 件が何日残っても、PC の送れない通知は出ない（`oldest` が無いので。`unsent_notice.rs:149`）。生存信号は件数だけを載せ、サーバは時刻が無いので not_sending にしない（`outage.rs:187-190`）
  - D7 の反転条件「控えの無い行が多いと分かったら本人に返す」は、失敗がログに出ないので、誰も気づけず発動しない

  記録そのものは消えないが、知らせが出ない。加えて、生存信号に載った「件数だけ」の値は書き換えを拒む表に残り、後から時刻を足せない
- kind: technical
- 提案: 追記の失敗を `telemetry::line("enqueued_ledger_unwritable", …)` で 1 回ログに残す。控えの追記も、行と同じく `sync_data` する
- 処置: fixed D7 —— 控えの追記を行と同じく `sync_data` し、書けなくなったら `Outbox::take_enqueued_failure` が 1 回だけ知らせ、送る契機が `kind=enqueued_ledger_unwritable error=io` をログに出す（`outbox.rs`・`runtime.rs`）。design D7（仮）に書き、反転条件の気づき方にこのログを足した。試験 `ch35_unsent_runtime_unwritable_enqueued_ledger_is_logged_once`（控えの置き場を directory にして、2 回の契機で 1 行だけ）
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）
- 判定: ADDRESSED（re-review 2 @86ccea1bd7495b5af714a80dc6f23b44f33e8bc7）

## R4. 見張りの通しの試験（9.3）は一度も走っておらず、4 本の Scenario の印の先はその試験だけ
- 成果物: `crates/collector-windows/tests/runtime_windows.rs:2017`（`ch35_watch_probe_`）・`:2454-2612`（`ch35_watch_win_`）/ tasks.md 1.2・9.3 / design D8（仮）
- 根拠:
  - 証跡: `grep -c '"item": "1.2"\|"item": "9.3"' evidence.jsonl` → 0。`gh run list --branch feat/ch35-surface-undelivered-records` → 0 件。`git ls-remote origin feat/ch35-surface-undelivered-records` → 無し（push 前）
  - 1.2: 実装の報告（`.superpowers/sdd/ch35-task-1/task-1-report.md:4,10`）に「手元の Windows（C:\dev\ashiato2-rt）で PASS（1 passed）。`--headless` を外すと落ちる」とある。ただし証跡の台帳には無く、この席でも再現していない。
    同じ報告の 11 行目は、CI（windows-latest）で走るかを「final review が CI の run で確かめる」としている
  - 9.3: 実装の報告（`.superpowers/sdd/ch35-task-9/task-9-report.md:6,8`）が「9.3 は手元で実行できていない」「CI の job で走らせる」と書いている
  - `runtime_windows.rs` にしか印が無い Scenario は 4 本で、どれも `ch35_watch_win_` の中にある（`grep -rlF` で、ほかの試験のファイルの印は 0）:
    - `自動起動を仕込むと見張りのタスクが登録される`
    - `見張りは窓を出さずに走る`
    - `見張りは自動起動のスクリプトと同じ置き場と端末識別子を使う`
    - `設定し直すと見張りのタスクが置き換わる`

  `check_scenarios.py` は印があれば OK にするので緑だが、この 4 本の試験は CI の `collector-windows-runtime` で初めて走る。
  中でも「タスクから通知が出る」は premises.md の前提 (1) で、まだどこでも走っていない
- kind: premise
- 提案: PR の CI（windows-latest）で `ch35_watch_probe_`・`ch35_watch_win_` が rc=0 になるまで、1.2・9.3 を開けたままにし、merge の前に結果を見る。
  落ちたら tasks.md 1.2 の指示どおり、`escalated` で本人に返す
- 処置: rejected: 指摘の事実（1.2・9.3 は CI の Windows の job でしか走っておらず、まだ走っていない）はそのとおりだが、成果物に直す所が無く、提案の「CI で通るまで 1.2・9.3 を開けたままにし、merge の前に結果を見る」は既に仕組みが持っている。`python3 scripts/tasks_phase.py openspec/changes/ch35-surface-undelivered-records/tasks.md` → `CI の担当 済 0 / 未 2 未: 1.2 9.3`、`--unwaited` → `1.2` `9.3`。`scripts/merge_gate.sh:129-135` はこの `--unwaited` が空でなければ merge を止める（`archive.sh:131-137` も同じ）。1.2・9.3 は `[ ]` のまま開いていて、CI の run の結果を見ずに `[x]` にする経路は無い。落ちたときの扱い（D8 の反転条件に当たれば本人へ）は tasks.md 1.2 に書いてある
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）
- 判定: ADDRESSED（re-review 4 @38ab72ad27e0d7fb6ef62243b3d311f9fbac3e67）
- 判定: ADDRESSED（re-review 6 @a26283c880a7708adf0c78fe47419308071abe49）

## R5. 依頼の主な Scenario（413 が続くと 6 時間で札 `unsent`）は、本番の送る間隔では詰まりが小さいと成り立たない
- 成果物: `openspec/changes/ch35-surface-undelivered-records/specs/desktop-collection/spec.md:27-31` / `crates/collector-windows/src/runtime.rs:1838-1870`（`ch35_unsent_runtime_413_notifies_once_after_six_hours`）/ `sender.rs:33`（`SINGLE_413_LIMIT = 3`）/ `runtime.rs:58`（`SEND_INTERVAL_SEC = 300`）/ `docs/changes/CH35.md:44`（完了の判定の「依頼の試験」）
- 根拠: 試験は、送る契機を 5 時間 59 分・6 時間 1 分・7 時間の 3 回しか回さない（Scenario の WHEN のとおり）。本番は 5 分ごとに送り、1 件だけの束が 3 回 413 になると送らない印が付き、印の行は Q6 の答えで「最も古い未送信」から外れる。
  複製の `runtime.rs` に一時的な試験を足して確かめた。同じ偽の送り先（`ch35_413`）で、`send_at` を 5 分ごとに 7 時間回した。
  - Scenario と同じ 3 件: 60 分で `marked=3`。6 時間 5 分でも 7 時間でも `toasts=0`（札 `unsent` は一度も出ない）
  - 300 件: 6 時間 5 分で `toasts=1`（`marked=7`）

  つまり、どの要求にも 413 を返す送り先では、詰まりが少ないと PC の札 `unsent` は出ない。サーバの not_sending にもならない（同じ外し方をした時刻を載せるので）。
  残る知らせは CH34 の送らない記録の通知だけになる（この席では、その通知が出ることまでは確かめていない）。
  試験が見ている 3 回の契機は、依頼の「413 を返し続け…N 時間後に通知が 1 回出る」を本番の間隔では観測していない。結果は本人の答え Q6（送らない印は時刻から外す）と依頼の試験の文の間で決まる
- kind: conflict
- 提案: 本番の間隔（5 分ごと）で回したときにどの通知が出るか（札 `unsent` か、CH34 の通知か）を固定する試験を 1 本足す。
  CH35.md の完了の判定の「依頼の試験」に、少ない詰まりでは CH34 の通知が知らせることを書き足すかを、本人に確かめる
- 処置: fixed D6 仮 —— 本番の間隔（5 分ごと）で 7 時間回す試験 `ch35_unsent_runtime_few_413_rows_at_production_interval_tell_by_too_large` を足した（本番の組み立て `attach_notices` で、少ない詰まりの 413 では札 `unsent` は 0 回・CH34 の札 `too-large` が出て最後は「3 件」）。spec の desktop-collection 11 行目（印の記録は最も古い未送信に数えず CH34 の通知が知らせる）と本人の答え Q6 のとおりの結果で、新しい決定ではない。design D6（仮）に、少ない詰まりは CH34 の通知が知らせることと、依頼の試験が成り立つ条件（印の付く前に 6 時間を超える詰まり）と、反転条件（本人が CH34 の通知だけでは気づけないと返したら本人に返す。Q6 と逆向きなので仮では変えない）を書いた
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）

## code-verify の結論
- 結論: 不一致（5 件。R1〜R5）。`[x]` 26 項の検証コマンド 49 本は全部 rc=0（DB を止める検査の後の 12 本は、起こし直して rc=0）で、ずれは検証の外側にある（R1 本番の配線が試験の外 / R2 書き換え禁止の検査が新しい 2 列を見ない / R3 控えが書けないと無言で知らせが出ない / R4 見張りの通しが未実行 / R5 413 の Scenario が本番の間隔で成り立たない）
- 確かめた範囲: tasks の `[x]` の検証 49 本の実行、携帯の固定値 4 つの python での再計算、HEAD の複製で本人の決定の値と振る舞いを 16 通り壊した試験（PC・サーバ・携帯）、本番の配線 2 か所を外した試験、`check-immutable.sh` をトリガを狭めた移行で走らせた実行と使い捨ての DB での確かめ、控えが書けないときと 5 分ごとの 413 の一時的な probe、`check_scenarios.py` と偽物を通る試験 2 本の読み、手 7 の pending（`[]`）
- 見ていない範囲: 本物の Windows（`ch35_watch_probe_`・`ch35_watch_win_`。本人の PC にタスクを登録するので手元の Windows では走らせなかった）・携帯の計測テスト（エミュレータ）・確認バッチ 13.1〜13.3（実機）・電源断で同期していない控えの追記が消える経路（R3 は書き込みの失敗だけを再現した）・R5 で CH34 の通知が実際に出るか・壊していない検査（`check-contract-version.sh`・`check-scheduled-clock.sh`・`check-openapi.sh`・`check-log-private.sh` は rc=0 を見ただけ）

## security review（a485101..0dbfa5f）

見た経路:
- 携帯・PC の生存信号の原文 `unsent_records`・`unsent_oldest_enqueued_at` → `POST /heartbeat`（既存の token）→ `heartbeat::unsent_from_raw`（JSON の値として読み、i32・非負・RFC 3339 だけ。SQL はバインド）→ `core.heartbeat` の 2 列（`crates/server/src/heartbeat.rs:111-129`・`lib.rs:3829-3851`）（3）
- `core.heartbeat` の 2 列 → `outage_store::inputs` の副問い合わせ（同じ `user_id` の行だけ・発信時刻で切る）→ `GET /outages` の `reason`（既存の口。足したのは列挙の 2 値だけ）（3）
- 本文の上限で断った要求 → `ingest_tally::log_body_too_large`（`route_layer`。`MatchedPath` と数として読めた `Content-Length` だけ）→ ログ（`ingest_tally.rs:106-137`）（3）
- 認証なし・誤った token の `POST /heartbeat`・`GET /outages`・上限超えの `POST /ingest` → 401、件数の箱は 0、行は入らない（4）
- 画面 `OutageBand` → `fetch("/api/outages")`（端末識別子なし）→ `display_name` を React の文字列として描く（`dangerouslySetInnerHTML` なし。`web/src/OutageBand.tsx:46-82`）（3）
- PC の `--install-autostart` → `schtasks.exe /Create /F /SC HOURLY /TN <固定名> /TR "conhost.exe --headless \"<current_exe>\" watch"`（`/RU`・`/RP`・`/RL` なし、命令に資格情報なし。`watch_task.rs:38-41`・`autostart.rs:126-145`）（3）
- PC の `watch` → `GET /outages` だけ（既存の `HttpOutageQuery`）→ トースト（文面は `escape_xml` を通る。`outage_notice.rs:245-256`・`unsent_notice.rs:175-190`）、覚えは `watch-state.json`（時刻と真偽だけ）（3）
- ログの私的データの検査 `tools/check-log-private.sh` の ALLOWED に足した 6 つの名前 → 検査の抽出部分を本物のまま呼んだ（4）

安全の決め手: CH35 はサーバに新しい経路を足していない（`git diff` の `lib.rs` に `.route(` が無い）。触った 4 つの口（`/heartbeat`・`/ingest`・`/drops`・`/outages`）は既存の認証の内側のままで、新しい層 `log_body_too_large` は答えを変えない —— 確かさ 4。
一時的な試験（`crates/server/src/ch35_secprobe_tests.rs`。走らせた後に消し、`lib.rs` も戻した。`git status --porcelain` は空）を `cargo test -p ashiato-server ch35_secprobe` で走らせた:
`POST /heartbeat auth=None -> 401` / `GET /outages auth=None -> 401` / `POST /ingest oversize auth=None -> 401 tally=Snapshot { records: 0, heartbeats: 0, drops: 0, body_too_large: 0 }`、誤った token でも同じ 3 つが 401、`stored heartbeats = 0`（1 passed）
見ていない範囲: 本物の Windows での `schtasks` の登録とタスクの ACL（ほかの利用者がタスクを書き換えられるか）、携帯の通知のロック画面での見え方（文面は理由の語と表示名だけで、可視性の設定は差分の外）、依存の追加は無し（Cargo.toml・package.json・gradle に差分なし）

## R6. ログの検査の許可名に一般的な `route`・`records` を足したので、URI 全体や記録の中身を `%` で出しても検査が通る
- 成果物: `tools/check-log-private.sh:38-42`
- 根拠: ALLOWED は名前だけで判定し、全 crate（`crates/*/src`）に効く（`check-log-private.sh:160-166`）。値の式は見ず、`%`（Display）は止めない。
  検査の Python を本物のまま読み込み（`self_test` より前の定義だけを `exec`）、`check_rust` に次の断片を渡した:
  `tracing::info!(kind = "x", route = %req.uri(), "a");` / `tracing::info!(kind = "x", records = %serde_json::to_string(items).unwrap(), "b");` / `tracing::info!(kind = "x", content_length = %req.uri(), "c");`
  → `violations: []`。比べた: 同じ形の `url = %u` は `許可していないフィールド url` で落ちる。
  `req.uri()` は問い合わせの文字列（日付・端末識別子・`/v1/...` の経路の値）を含み、`records` は記録の配列を指すのに自然な名前である。
  いまのコードに漏れる呼び出しは無い（`ingest_tally.rs` は `MatchedPath` と数だけ）。CH35 の前は `route`・`records` のどちらの名前も落ちていた（確かさ 4）
- kind: technical
- 提案: 足した名前を値の意味が付く名前に変える（例: `matched_route`・`records_accepted`・`body_content_length`）か、
  ALLOWED を「この名前はこのファイルだけ」の対に狭める。検査の `--self-test` に `route = %req.uri()` が落ちる断片を足す
- 処置: fixed D10 —— 欄の名前を値の意味が付くもの（`records_accepted`・`heartbeats_accepted`・`drops_accepted`・`matched_route`・`body_content_length`）に変え、`tools/check-log-private.sh` の ALLOWED から一般の名前 `route`・`records`・`content_length`（と `heartbeats`・`drops`）を外した。`--self-test` に `route = %req.uri()`・`records = %…`・`content_length = %req.uri()` が落ちる 3 本を足した（self-test: OK・本体 OK）。`ch35_log_tests.rs` の期待と design D10（仮）も合わせた
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）

## /code-review（a485101..4e89943）

見た: Claude Code の組み込みの `/code-review`（10 件）。写しは scripts/code_review_record.py

## R7. The 'サーバに届いていません' toast can stay on screen after the collector starts running again. When the watch sees the collector alive, it resets watch-state.json to default without calling dismiss_unreachable, so it forgets that the toast is showing and never removes it later. Fix: if state.notified is set, call toaster.dismiss_unreachable() before clearing the state in the collector-alive branch, and keep notified=true when the dismiss fails.
- 成果物: crates/collector-windows/src/watch.rs:131
- 根拠: The collector stops and the server is unreachable for more than 24h, so the watch shows the toast (notified=true). The user then restarts the collector. The next hourly watch sees the marker as alive, saves WatchState::default() and returns CollectorAlive. notified is now false, so no later run tries to dismiss, and the stale 'unreachable' toast stays in Action Center indefinitely.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 —— 見張りが収集アプリが動いているのを見た回も、出していた札 `watch-unreachable` を黙って消す（消せなければ `notified` を残して次の回に消し直す）。`watch.rs` の `dismiss_unreachable` に寄せた。試験 `ch35_watch_run_collector_alive_dismisses_unreachable_notice`・`ch35_watch_run_failed_dismiss_keeps_notified_and_logs_dismiss_failure`。design D8・D13 の表と spec の見張りの Requirement（「収集アプリが動いているのを見たときも…その通知を音を鳴らさずに消す」）を合わせた
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）
- 判定: ADDRESSED（re-review 2 @86ccea1bd7495b5af714a80dc6f23b44f33e8bc7）
- 判定: ADDRESSED（re-review 3 @09989ceec5f32d7f47be9f06a01544a774f77361）

## R8. The hourly watch task is registered but nothing in production ever removes it. watch_task::delete_command is called only from tests/runtime_windows.rs. Deleting the startup script (which docs and the script itself describe as the way to stop autostart) leaves `schtasks` running `<exe> watch` every hour. Fix: unregister the task on every path that removes or disables autostart, or make the watch check that the startup script exists and stay Idle when it does not.
- 成果物: crates/collector-windows/src/autostart.rs:152
- 根拠: The user deletes the Startup .cmd to stop collecting. Every hour the task runs `ashiato-collector-windows.exe watch`, finds no fresh marker, queries /outages, and shows a sounded outage toast for c02-window, plus 'サーバに届いていません' after 24h. If the exe is later deleted, the task keeps failing every hour.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 —— 見張りは自動起動のスクリプト（スタートアップの `autostart::entry_name`）が無ければ何もしない（`run_once` の引数 `autostart_present`。スクリプトの有無は `autostart.rs` の `script_present(channel)` が見て、`main.rs` が渡す。置き場が分からなければあるとみなす）。タスクは消さない（設定し直しと更新はスクリプトがあるときだけ登録し直す）。試験 `ch35_watch_run_without_autostart_script_does_nothing`（対照つき）。design D8（仮）に理由と反転条件、spec に SHALL と Scenario「自動起動を外した PC では見張りは何もしない」を足した。Windows の通しの試験 `ch35_watch_win_` は本物の APPDATA に台本を置いてからタスクを走らせる（`runtime_windows.rs` の `WatchRig`）ので食い違わない
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）
- 判定: ADDRESSED（re-review 4 @38ab72ad27e0d7fb6ef62243b3d311f9fbac3e67）
- 判定: ADDRESSED（re-review 5 @1a5c8fa2342bf54db5b9b2e02c849fd3eca9226a）

## R9. Each service instance creates a new single-thread executor, startupBeatThread, and onDestroy never shuts it down (collectorThread and originalThread are shut down at about lines 1517-1518). The thread leaks on every service recreation, and a queued startup beat can run emit() against an outbox that is already closed. Fix: call startupBeatThread.shutdownNow() in onDestroy next to the other executors.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt:317
- 根拠: Under START_STICKY the OS kills and recreates LocationService repeatedly. Each instance leaves one non-daemon thread alive. If onDestroy runs while the startup beat is still scanning the records outbox, emit() runs after teardown and either writes a heartbeat after shutdown or logs heartbeat_crashed.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 10.1 —— `onDestroy` で `startupBeatThread.shutdownNow()` を呼ぶ。試験 `Ch35LocationServiceUnsentTest` の「サービスを畳むと起動時の生存信号の糸も畳まれる」（外すと落ちることを確かめた）
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）

## R10. A source can stay marked not_sending after its records have arrived. NotSending is judged only from the newest heartbeat's snapshot (latest_unsent_oldest_at), and nothing checks whether records reached the server after that heartbeat was emitted. Fix: ignore the unsent snapshot when the source's last record ingest_time is later than that heartbeat's emitted_at, or check whether the backlog has drained.
- 成果物: crates/server/src/outage.rs:187
- 根拠: The phone's location heartbeat, emitted every 6h, reports a 20h-old oldest unsent record. Ten minutes later the backlog drains. Until the next heartbeat about 6h later, /outages, the web band and phone notifications all keep saying '… から送れていません'. For c02-browser-history, whose heartbeat is daily, this lasts up to 24h.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 指摘の筋書き（詰まりが解けても、次の生存信号まで「送れていない」が残る）は design D4（仮）の「代償」に書いた振る舞いそのもので、反転条件（戻りの遅れで本人が困ると分かったら）も D4 が持つ。提案の「そのソースの最後の記録の受信時刻が生存信号の発信時刻より新しければ外す」は、本当の詰まりを隠す: PC は本文が大きすぎて断られると束を小さくして後ろを流す（正典 desktop-collection「…束を小さくして後ろを流す」、`sender.rs` の `SINGLE_413_LIMIT = 3` まで先頭は送らない印が付かず未送信の先頭に残る）ので、先頭が詰まったまま後ろの記録が届く。その記録の受信時刻で外すと、詰まっている間「送れていない」が消える。この change の目的は「生存信号で隠さない」で、遅れて消える側（音は鳴らない）は失わず、早く消える側は知らせを失う。D4 の反転条件は本人の確認（確認バッチ）で見る
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）
- 判定: ADDRESSED（re-review 3 @09989ceec5f32d7f47be9f06a01544a774f77361）

## R11. The 'unsent' toast can give a long-past failure as the current reason. observe() only overwrites self.failure when a new failure arrives, and only woke() clears it, so the reason never resets after sends start succeeding. Fix: record when each failure happened and drop or age out a failure once a later post succeeds, or show the toast only when the failure is newer than the oldest unsent record.
- 成果物: crates/collector-windows/src/unsent_notice.rs:247
- 根拠: The PC is offline for days, so failure=Unreachable and the toast is shown. The network returns and the large backlog drains successfully one batch per cycle, but the oldest row is still more than 6h old after 24h. RENOTIFY then shows 'サーバに届きません' again, even though every request in the last day succeeded.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D6 —— 出し直しは、最後に出した後に記録の送信が失敗した答えがあったときだけにした（`unsent_notice.rs` の `Input::failed_since_notice`。`observe` で失敗を受けると立ち、出せたら戻り、起こした後は戻る）。まだ出していないときは今のまま前の失敗の理由で出す。試験 `ch35_unsent_decide_does_not_renotify_without_a_failure_since_the_notice`・`ch35_unsent_decide_notice_does_not_repeat_a_past_failure_while_sends_succeed`（届かずに出した後 25 時間送れ続けても出し直さず、また失敗したら出し直す。条件を外すと 2 本とも落ちることを確かめた）。design D6（仮）の表と spec の「24 時間ごとに出し直す」に条件を足した
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）

## R12. When the server's channel differs from the PC's, send_at returns early, before observe and before unsent_check. Any 'unsent' toast already showing is then never re-evaluated or dismissed while the mismatch lasts, unlike the destination-hold path, which explicitly dismisses. Fix: call self.unsent_check(now, true, &mut log) before that return, the same way the destination-hold branch does.
- 成果物: crates/collector-windows/src/runtime.rs:1095
- 根拠: The unsent toast is showing. The server is then switched to the dev channel, so every cycle hits the channel-mismatch return. The channel notice appears alongside the stale '記録を送れていません … サーバに届きません' toast, which stays until the channels match again.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D6 —— 系統が違って早く戻る前に `unsent_check(now, true, …)` を呼び、出ていた札 `unsent` を黙って消す（送り先の確認待ちと同じ）。試験 `ch35_unsent_runtime_channel_mismatch_dismisses_the_notice`（試験の送り先に `Ashiato-Channel` を載せられるようにした。直しを外すと落ちることを確かめた）。design D6（仮）・D13 と spec の「出さず、出ていれば消す」状態の並びに系統の違いを足した
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）

## R13. One unparseable time value can crash every page. parseOutages checks only that last_alive_at is a string, and tokyoMinute then calls Intl.DateTimeFormat.formatToParts(new Date(iso)), which throws RangeError for an invalid date during render. OutageBand is mounted in Bands on every page, so the throw takes the whole page down. Fix: in parseOutages, reject or skip items where Number.isNaN(Date.parse(...)) is true.
- 成果物: web/src/OutageBand.tsx:31
- 根拠: A proxy, an older server, or a malformed response sends last_alive_at: "" or another non-ISO string. Rendering the band throws 'RangeError: Invalid time value', and with no error boundary every page goes blank.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 11.1 —— `parseOutages` が `Date.parse` で読めない時刻の 1 件を飛ばす（頁ごと落とさない）。vitest「日時として読めない時刻の行は飛ばす」
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）

## R14. If any single item in the outages array is malformed, parseOutages returns null and the band shows none of the valid outages. Fix: skip invalid items and continue, and return null only when no valid item is left.
- 成果物: web/src/OutageBand.tsx:21
- 根拠: A response with one valid not_sending item and one item missing display_name shows no band at all, so the user is not told that a source has stopped sending.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 11.1 —— `parseOutages` は読めない 1 件を飛ばして残りを返し、読める件が 0 のときだけ `null`。vitest「読めない行は飛ばし、読める行は出す」と「読める行が無ければ帯を出さない」
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）

## R15. When dismiss_unreachable fails, the watch logs the error kind as the literal string "unreachable" instead of the real error, so a failed dismiss looks like a network problem in the logs. Fix: keep the Err from dismiss_unreachable and log telemetry::error_kind(&e), as the show branch does.
- 成果物: crates/collector-windows/src/watch.rs:167
- 根拠: Windows refuses the toast dismiss because notifications are disabled. The log reads 'watch_unreachable_notice_skipped error=unreachable', which sends whoever is debugging toward network problems.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 9.1 —— 消す口の失敗は別の種別 `kind=watch_unreachable_dismiss_failed error=toast` で出す（`telemetry::error_kind` は時間切れ以外を全部 `unreachable` と呼ぶので、提案のとおりに使うと同じ取り違えが残る）。試験 `ch35_watch_run_failed_dismiss_keeps_notified_and_logs_dismiss_failure` が `error=unreachable` の行が無いことも見る
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）
- 判定: ADDRESSED（re-review 2 @86ccea1bd7495b5af714a80dc6f23b44f33e8bc7）
- 判定: ADDRESSED（re-review 3 @09989ceec5f32d7f47be9f06a01544a774f77361）

## R16. OUTAGE_WARMUP_SEC=0 is set for the shared e2e server, so every spec now gets live /outages judgments, and the new OutageBand (role=status, on every page) can appear above the header in specs unrelated to CH35. Fix: set warmup 0 only for the CH35 spec's own server, or confirm that seeded data in other specs never produces an outage.
- 成果物: web/playwright.config.ts:61
- 根拠: A spec seeds a source whose last record is older than 3× its expected gap. The band now appears at the top of every page, which shifts the layout and adds another role=status element. Any test that relies on position, or on a page-level getByRole("status"), becomes flaky or hits Playwright's strict-mode error for multiple matches.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 11.2 —— 共有の e2e サーバ（`playwright.config.ts`）から `OUTAGE_WARMUP_SEC=0` を外し、判定の待ちを既定に戻した。`ch35-outage-band.spec.ts` は待ち 0 の自分のサーバ（同じ DB・`tools/settings-server.sh`）を describe の beforeAll で起こし、そこへログインして確かめる。既定の対象の位置は共有の DB で途切れに当たる（この spec の「途切れの帯は稼働状況の頁にも出る」が何も足さずに位置の帯を出す）ので、待ち 0 のままだとほかの spec の全頁に帯が出うる
- 判定: ADDRESSED（re-review 1 @eac0995d67f4e4fd79ee4ceaacc466a5fb8cf2b7）
- 判定: ADDRESSED（re-review 2 @86ccea1bd7495b5af714a80dc6f23b44f33e8bc7）

## final review（a485101..184a4fd）

## R17. 見張りの「届かない」通知（札 `watch-unreachable`）の題と本文が spec の SHALL と違い、最初に届かなかった日時が本文に無い
- 成果物: crates/collector-windows/src/watch.rs:37
- 根拠: `specs/desktop-collection/spec.md:262` と design D11 の表（design.md:169）は題「サーバに届きません」・本文「<最初に届かなかった日時> から届いていません。記録が止まっていないか確かめてください」を求める。実装は `UNREACHABLE_TITLE = "サーバに届いていません"`・`UNREACHABLE_BODY = "収集アプリが止まっていて、24 時間以上サーバにも届いていません。送り先とネットワークを確かめてください"` で、`unreachable_xml()`（:48）は日時を受け取らない。文面を変える決定は spec・design に無い。文面を見る試験 `ch35_watch_run_unreachable_xml_has_no_secrets` は定数を含むことしか見ないので、ずれに気づけない。本人が見る通知が合意した仕様と違い、確認バッチで食い違いとして出る（確かさ 3）
- kind: technical
- 提案: `unreachable_xml(since, offset_min)` にして `state.unreachable_since` を端末の時刻帯の `MM/DD HH:mm` で入れる（`unsent_notice::message` と同じ書き方）。題を「サーバに届きません」にする。Scenario「見張りはサーバに 24 時間届かないと 1 回知らせる」（watch.rs:447）の試験で、出た XML の題と本文の字面（日時を含む）を固定する
- 処置: fixed 9.1 —— 題を「サーバに届きません」に、本文を `unreachable_body(since, offset_min)`（「<最初に届かなかった日時> から届いていません。記録が止まっていないか確かめてください」。日時は端末の時刻帯の `MM/DD HH:mm`、`unsent_notice::message` と同じ書き方）にした。`run_once` が端末の時刻帯の差（分）を受け取り、`main.rs` が `chrono::Local` から渡す。Scenario「見張りはサーバに 24 時間届かないと 1 回知らせる」の試験 `ch35_watch_run_unreachable_for_24_hours_notifies_once` が、出た XML の題と本文の字面（最初に届かなかった時刻を含む）を固定する
- 判定: ADDRESSED（re-review 2 @86ccea1bd7495b5af714a80dc6f23b44f33e8bc7）
- 判定: ADDRESSED（re-review 3 @09989ceec5f32d7f47be9f06a01544a774f77361）

## R18. 呼び出し元の無い公開関数 `Outbox::oldest_enqueued`（中で `Utc::now()` を呼ぶ版）が残っている
- 成果物: crates/collector-windows/src/outbox.rs:123
- 根拠: `crates/` に `oldest_enqueued(` の呼び出しは 0 件で、本番はすべて `oldest_enqueued_at` を使う。時刻を差し替えられない入口が残ると、後で誰かが使って試験で時刻を固定できなくなる（Task 6 の ⚠️ の後半。確かさ 3）
- kind: technical
- 提案: 消すか `#[cfg(test)]` にする
- 処置: fixed 6.1 —— `Outbox::oldest_enqueued`（中で `Utc::now()` を呼ぶ版）を消し、説明を `oldest_enqueued_at` に移した。呼び出し元は試験を含めて 0 件だった
- 判定: ADDRESSED（re-review 2 @86ccea1bd7495b5af714a80dc6f23b44f33e8bc7）

## R19. CH35 の縦串の 1 段目が `c02-window` に絞っておらず、冒頭の注釈が実際（サーバを起こし直す）と違う
- 成果物: tools/smoke.d/202612091200_ch35-unsent.sh:27
- 根拠: :27 の jq は `not_sending` が 1 件以上あることしか見ないので、他の節が残した別のソースの `not_sending` でも通る。:3 の注釈は「前の節（ST14）が起こしたサーバに送る」と書くが、:7-9 で待ち 0 のサーバを起こし直している（Task 12 の F1・F2 が今も残る。確かさ 3）
- kind: technical
- 提案: 1 段目を `select(.reason == "not_sending" and .logical_source == "c02-window")`（返る欄の名に合わせる）に絞る。:3 の注釈を「待ち 0 で起こし直したサーバに送る」に直す
- 処置: fixed 12.1 —— 1 段目と 2 段目の jq を `select(.reason == "not_sending" and .logical_source == "c02-window")` に絞り（応答の欄は `OutageItem.logical_source`）、冒頭の注釈を「判定の待ちを 0 にして起こし直したサーバに」に直した
- 判定: ADDRESSED（re-review 2 @86ccea1bd7495b5af714a80dc6f23b44f33e8bc7）

## R20. 共有の e2e サーバは判定の待ち（既定 30 分）に戻ったが、e2e 全体が待ちを超えると後半の spec の全頁に途切れの帯が出うる
- 成果物: web/e2e/ch35-outage-band.spec.ts
- 根拠: R16 の処置で共有のサーバは既定の待ちに戻った。ただし待ちはサーバの起動から数え、既定の対象の位置は共有の DB で途切れに当たり、この spec は書き換えられない `c02-window` の生存信号（未送信 2 日前）を共有の DB に残す。いまは他の spec の `getByRole("status")` がすべて section の中に絞られているのですぐには壊れない（確かさ 1）
- kind: technical
- 提案: CI の e2e 全体の所要時間が待ちより十分短いことを確かめ、足りなければ共有のサーバの待ちを長く取る。または spec の注釈にこの前提を書く
- 処置: fixed 11.2 —— 共有の e2e サーバの判定の待ちを 1 日（`OUTAGE_WARMUP_SEC=86400`）にして、e2e の間は判定させない。手元の e2e 全体は 356 本で 10.1 分（既定の 30 分には収まるが、CI の混み具合で伸びる余地を残さない）。`ch35-outage-band.spec.ts` は判定させる試験を待ち 0 の自分のサーバで、「判定を待っている間」を既定の待ちの別のサーバで確かめるので影響しない。両ファイルの注釈に前提を書いた
- 判定: ADDRESSED（re-review 2 @86ccea1bd7495b5af714a80dc6f23b44f33e8bc7）

## final review（a485101..86ffd86）

R17〜R20 の直し（184a4fd..86ffd86）は正しく、呼び手の取り残しや新しい欠陥は無い（`cargo test -p ashiato-collector-windows --lib -- watch outbox` 38 passed、Windows の clippy・smoke・e2e 全体は緑のログあり）。残りは次の 4 件。

## R21. 見張りが「届いた」で札を消すのに失敗すると `notified=true` のまま残り、次に 24 時間届かなくなっても新しい通知を出さない
- 成果物: crates/collector-windows/src/watch.rs:218
- 根拠: 届いた側の枝（watch.rs:218-223）は消す口が失敗すると `WatchState { unreachable_since: None, notified: true }` を残す。次の不達の期間で `unreachable_since` が新しく入っても `!state.notified` が偽なので、24 時間を超えても `show_unreachable` を呼ばない。前の札が残っていれば古い日時の本文のまま。Task 9 の F2 の後半（`.superpowers/sdd/ch35-task-9/task-9-findings.md`）で、R15 の処置はログの種別だけを扱った。消す口だけが失敗し出す口は通る状況は稀（確かさ 2）
- kind: technical
- 提案: 不達の期間を新しく始める（`unreachable_since` を入れる）ときに、`notified` が立っていれば消し直しを 1 回試してから下ろす。その筋を試験で固定する
- 処置: fixed 9.1 —— `run_once` の届かない側の枝で、不達の期間を新しく始めるとき（`unreachable_since` が無い）に `notified` が立っていれば、消し直しを 1 回試して（失敗はログの `watch_unreachable_dismiss_failed`）成否に依らず覚えを下ろす。消せずに残った札は、知らせるときに同じ札 `watch-unreachable` を出し直して置き換わる。試験 `ch35_watch_run_failed_dismiss_does_not_silence_next_unreachable_period` が、届いた回に消せず覚えが残った後の 2 回目の期間で、23 時間後は出ず・24 時間を超えたら新しい日時（12/12 00:00）で知らせ直すことを固定する（直しを外すと FAILED）
- 判定: ADDRESSED（re-review 3 @09989ceec5f32d7f47be9f06a01544a774f77361）

## R22. Scenario「件数があって時刻の無い生存信号は今までどおりに判定する」の試験が、隣の試験と一字一句同じで、件数 7・時刻 NULL の入力を一度も作らない
- 成果物: crates/server/src/outage.rs:298
- 根拠: `ch35_judge_count_without_time_judges_as_before`（outage.rs:298-308）は `ch35_judge_empty_unsent_trusts_heartbeat`（:285-295）と中身が同じ。挙動は材料の SQL の `CASE WHEN … IS NOT NULL` で守られているが、DB の試験の `put_hb` は時刻 NULL なら件数 0 にするので、「件数あり・時刻 NULL」の行はどの試験にも現れず、SQL の分岐を消しても落ちない。Task 3 の F1（`.superpowers/sdd/ch35-task-3/task-3-findings.md`）が未処置（確かさ 3）
- kind: technical
- 提案: DB の試験で件数 7・`unsent_oldest_enqueued_at` NULL の生存信号を入れ、`/outages`（または材料の読み出し）が今までどおりの判定になることを見る。Scenario の印をその試験へ移す
- 処置: fixed 3.2 —— outage.rs の重複していた純粋な試験 `ch35_judge_count_without_time_judges_as_before` を消し（`ch35_judge_` は 7 本で 3.1 の下限を満たす）、Scenario の印を DB の試験 `ch35_inputs_count_without_time_judges_as_before`（ch35_outage_tests.rs）へ移した。件数 7・時刻 NULL・19 時間前の生存信号を INSERT で置き（`put_hb_counted`。生存信号は書き換え不可なので UPDATE でなく）、材料の `latest_unsent_oldest_at` が None・判定が途切れなしであることを見る。材料の SQL の `CASE WHEN … IS NOT NULL` を外すと FAILED
- 判定: ADDRESSED（re-review 3 @09989ceec5f32d7f47be9f06a01544a774f77361）

## R23. `/drops` の件数をログに足す経路を見る試験が無い
- 成果物: crates/server/src/drops.rs:271
- 根拠: drops.rs:271 付近の `add_drops` の呼び出しを消しても、どの試験も落ちない。Task 5 の F2（`.superpowers/sdd/ch35-task-5/task-5-findings.md`）。Scenario が求める範囲の外（確かさ 2）
- kind: technical
- 提案: 既存の drops の試験に、報告の後でログに件数が載ることの assert を 1 つ足す
- 処置: fixed 5.1 —— `ch35_log_hourly_row_shows_accepted_counts` で `/drops` に受け付ける 1 件と断る 1 件（登録簿に無いソース）を送り、1 時間の行に `drops_accepted=1`・次の行で 0 に戻ることを見る。drops.rs の `add_drops` の呼び出しに、この試験が見ていることを注記した。`add_drops` の呼び出しを外すと FAILED
- 判定: ADDRESSED（re-review 3 @09989ceec5f32d7f47be9f06a01544a774f77361）

## R24. R17〜R20 の直しの後、HEAD で verify-run の証跡を取り直していない
- 成果物: openspec/changes/ch35-surface-undelivered-records/evidence.jsonl
- 根拠: evidence.jsonl の最後の行は d91b3fb50 のもので、86ccea1bd の直しの後は quiet-run のログだけ。そのうち unit は `-- watch outbox` に絞った実行で、AGENTS.md「長いコマンド」は絞った実行を完了の証跡にしないと決めている。直しが触れた項目は 9.1（watch.rs）・6.1（outbox.rs）・11.2（e2e）・12.1（smoke）（確かさ 3）
- kind: technical
- 提案: HEAD のまま `scripts/verify-run` で 6.1・9.1・11.2・12.1 を取り直す
- 処置: fixed 12.1 —— 562ead646（R21〜R23 の直しを含む HEAD）で `scripts/verify-run` を 3.1・3.2・5.1・6.1・9.1・11.2・12.1 の全体の検証で走らせ、すべて PASS を evidence.jsonl に記録した（3.2 は先に `--focused` を通してから全体）
- 判定: ADDRESSED（re-review 3 @09989ceec5f32d7f47be9f06a01544a774f77361）

## settle_review（re-review 4 @38ab72a）: 処置の直しが新しく壊したもの

## R25. 新しい試験 schtasks_is_pinned_to_system32_not_searched_on_path が `use std::path::Path;` の手前に挟まっている（並びの乱れ）。動作に影響しない。
- 成果物: crates/collector-windows/src/autostart.rs (tests mod, diff 99-109)
- 根拠: crates/collector-windows/src/autostart.rs (tests mod, diff 99-109)（re-review 4 の New Breakage。Minor）
- kind: technical
- 処置: fixed 1.1 —— `use std::path::Path;` を試験 mod の先頭の `use super::*;` の直後へ移し、試験関数の間に挟まった並びを戻した（crates/collector-windows/src/autostart.rs）
- 判定: ADDRESSED（re-review 5 @1a5c8fa2342bf54db5b9b2e02c849fd3eca9226a）
