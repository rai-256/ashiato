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

## R2. 書き換え禁止の検査は、新しい 2 列（`unsent_records`・`unsent_oldest_enqueued_at`）を見ていない
- 成果物: `tools/check-immutable.sh:178` / `migrations/202612081200_heartbeat_unsent.sql`
- 根拠: 列ごとに書き換えを投げる繰り返し（`for col in raw content_hash received_at emitted_at capturable blockers attempts successes device_id user_id id`）に、新しい 2 列が無い。
  - 壊して走らせた: 作業ツリーで一時的に、CH35 の移行の末尾へ `CREATE TRIGGER heartbeat_immutable BEFORE UPDATE OF <上の 11 列> OR DELETE …` を足した（新しい 2 列の書き換えだけ素通しにする）。`scripts/quiet-run immutable -- tools/check-immutable.sh` → **rc=0**（193 秒・`書き換え禁止 OK`）。そのあと元に戻した（前後の `git status --porcelain` と `git diff` は同じ）
  - 壊しが効いていた: 使い捨ての database `cvprobe` に同じ移行の並びを当てた。`UPDATE core.heartbeat SET unsent_records=0, unsent_oldest_enqueued_at=NULL` が通り、`0|` に書き換わった（`raw` の書き換えは拒まれた）
  - 比べた: 元の移行では、同じ `UPDATE` が `生存信号は書き換えられない（FR-78 …）` で拒まれる

  いまの保護は効いているが、それを守る検査が無い。この 2 列は not_sending の判定の材料で、design D2 は「書き換えを拒む表に入り、後から直せない」を前提に Q6 を本人へ返している
- kind: technical
- 提案: `tools/check-immutable.d/<YYYYMMDDHHMM>_ch35-heartbeat-unsent.sh` に、2 列の `UPDATE` が拒まれることを見る節を足す（共有の台本の末尾には書き足さない。AGENTS.md）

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
