<!-- 処置の判定: re-review -->

# CH33 code-verify（2026-12-08）

検証した木: `11eecb69b`（作業ツリーは clean。base = `origin/main` との merge-base `8c7580e18`）。
壊す検査は、`collector-android` を `$TMPDIR/ch33-mut/` へ写した**複製**の中だけで行った（作業ツリーの `src` には触れていない。始める前の `git status --porcelain` は空、終えた後はこのファイル 1 行だけ）。

## 申告と実測

申告: `[x]` 12/13（11.1 は人間の確認待ちで `[ ]`）・CI 相当の全体は Task 10。

| 項目 | 検証コマンド（tasks.md のもの。2.1〜7.1 の gradle は、10.1 の全体の実行 1 回で代え、結果の XML の本数を tasks の下限と比べた） | 実測 | 一致 |
|---|---|---|---|
| 1.1 | `scripts/quiet-run emu -- env ONLY=…Ch33StorageSpaceInstrumentedTest tools/android-emulator.sh` | rc=0（139 秒） | 一致 |
| 1.1 | `grep … premises.md \| grep -q "\| 4 \|"` | rc=0 | 一致 |
| 2.1 | `gradlew … --tests *RetentionTest* *St50SenderTest* *LocationServiceTest*` ＋ 本数 ≥18・≥23 | 全体の実行に含めて rc=0。RetentionTest 20 本・St50SenderTest 23 本 | 一致 |
| 2.1 | `! grep -rnE "maxAgeMs\|alertAgeMs" … && ! grep "90 \* AgeClock" main` | rc=0 | 一致 |
| 3.1 | `--tests *DropReport* …` ＋ DropReport の本数 ≥25 / `*DropReportContractTest*` | 全体の実行に含めて rc=0。DropReport* 25 本 | 一致 |
| 4.1 | `--tests *Ch33UndeliveredNotifierTest* …` ＋ ≥15・≥11 | 全体の実行に含めて rc=0。17 本・11 本 | 一致 |
| 5.1 | `--tests *Ch33StorageNoticeTest*` ＋ ≥8 | 全体の実行に含めて rc=0。8 本 | 一致 |
| 6.1 | `--tests *St50ContractNoticeTest* …` ＋ ≥15 ＋ 印の grep / `! grep "あと .* 日で…\|RETENTION_CHANNEL" main` | rc=0（15 本）/ rc=0 / rc=0 | 一致 |
| 7.1 | `--tests *OriginalUploaderTest* *OriginalLedgerTest*` ＋ ≥32 | 全体の実行に含めて rc=0。32 本 | 一致 |
| 8.1 | `collector-contract.md` と `network.md` の grep | rc=0 | 一致 |
| 8.2 | `grep -c "^→ CH33（2026-12-05）で" = 4 && check_chain.py .` | rc=0（chain: OK、warn は FR-109 の 1 件で CH33 と無関係） | 一致 |
| 9.1 | `scripts/quiet-run emu -- env ONLY=…Ch33LargeBacklogInstrumentedTest …` / premises の grep | rc=0（1433 秒）/ rc=0 | 一致 |
| 10.1 | `check_scenarios.py . ch33-…` | rc=0（scenarios: OK、担保あり 4013/4014、wait 1 件は CH33 の外） | 一致 |
| 10.1 | 消える印 15 本の grep | rc=0（残っていない） | 一致 |
| 10.1 | `gradlew detekt :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest` | rc=0（163 秒、testcase 1074 本・failure 0） | 一致 |
| 10.1 | `! git diff --name-only <base> -- crates migrations web \| grep -q .` | rc=0 | 一致 |
| 10.1 | `cargo test -p ashiato-server drops` ＋ `--list` ≥15 | rc=0（53 passed）、`--list` は 53 本 | 一致 |
| 10.2 | `scripts/quiet-run emu -- env ONLY=…RetentionInstrumentedTest …` | rc=0（1418 秒。結果の XML は tests=3 failures=0） | 一致 |
| 追加 | `openspec validate ch33-… --strict` | rc=0（valid） | — |
| 追加 | `python3 scripts/check_agreed_tests.py . --change ch33-…` | rc=0（NOTE 5 件は agreed-test-changes.md のとおり） | — |

`[x]` のコマンドはどれも実在し、rc=0。ただし、テストの階層が主張の階層に届いていないところで、実装と spec の間に不一致が出た（R1〜R8）。

---

## R1. 本番の配線を 5 本外しても全単体 1074 本が通る。外すと原本を失う配線（D10）も含まれる
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt` / `LocationServiceTest.kt` / `OriginalUploaderTest.kt` / `Ch33UndeliveredNotifierTest.kt` / `Ch33StorageNoticeTest.kt`
- 根拠: 複製の `LocationService.kt` から 1 行ずつ外して `gradlew :app:testDebugUnitTest`（全体）を走らせた結果（各回 testcase 1074 本）:
  - `unsentMediaHashes = { unsentMediaHashes(outbox) },`（:1324）を外す → **rc=0・failure 0**。既定の `{ emptySet() }` に戻り、記録が未送信に残っていても最初の 409 から 7 日で原本の送り待ちを打ち切る（CH33 より前の振る舞い。Requirement「記録が未送信に残っている間は、原本の送り待ちを打ち切らない」が本番で効かなくなる。打ち切った送り待ちは戻らない）
  - `onDelivered = { deliveryMark.record(ageClock.now()) },`（:1361）を外す → rc=0。「最後に届いた時」が書かれず、Q6 の「最後に届いた時より前は数えない」が本番で効かない
  - `rejectedCountOf = { … sender.rejectedCount(…) }`（:1286）を外す → rc=0。「サーバが受け取らない記録が N 件あります」が本番で一度も出ない
  - `onDroppedCount = spaceNotifier::dropped`（:935）を外す → rc=0。「N 件捨てました」が本番で一度も出ない
  - `maintain` の `spaceNotifier.update()`（:1003）を `Unit` にする → rc=0。「端末の空きが少なくなっています」が本番で一度も出ない
  - 対照: `undeliveredNotifier.update()` を外す・`contractWaiting` を `{ false }` にする・`retention-alerted` の削除を外す → どれも rc=1（`LocationServiceTest` の 2 本が落ちた）。この 3 本は配線まで固定されている
  - 部品の試験は口を差し替えて渡すので通る。`OriginalUploaderTest.kt:519` は本物の `unsentMediaHashes(st.records)` を自分で組み立てて渡している（関数の中身を壊すと rc=1 で落ちた。D10-hashkey）が、`LocationService` が同じ口を渡しているかは単体のどのテストも見ていない。計測テスト（`src/androidTest`）も `grep -rln "last-delivered\|unsentMediaHashes\|サーバに届いていません\|record_missing" collector-android/app/src/androidTest` → 0 件で、この配線に触れていない（計測テストを壊して走らせてはいない）
- kind: technical
- 提案: `LocationServiceTest` に本番の配線を通す試験を足す（`start()` の後に、未送信に写真の記録がある間の 409 で欠けにならない / 記録の受理で `last-delivered` が書かれる / 1 件ごとの断りが「受け取らない記録」の知らせになる / 空きを差し替えて「近づいた」「N 件捨てた」が出る）。`newStorageSpace()` はすでに差し替えられる
- 処置: fixed 10.1 —— 本物の `LocationService` を通す Robolectric の試験 `Ch33LocationServiceTest.kt`（7 本）を足した。指摘の 5 本の配線（`unsentMediaHashes`・`onDelivered`・`rejectedCountOf`・`onDroppedCount`・`spaceNotifier.update`）と、R10 の `forgetDropped`・R11 の `held` を 1 本ずつ外すと、どれも落ちる（report の M1〜M7）。D10 の配線は `originalEnvironmentForTest`（送り手に渡した環境）が未送信の写真の記録の内容ハッシュを返すことで見る
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 2 @fab9e505e791202fed8a1b6c9526d7102783aeef）
- 判定: ADDRESSED（re-review 3 @376ece589bccdbca057918f980a3c2ae78ab4aa6）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R2. 収集アプリのプロセスが立て直されると、「サーバが受け取らない記録」の知らせが消え、同じ日に音つきでもう一度出る
- 成果物: `UndeliveredNotifier.kt` / `Sender.kt` / `Ch33UndeliveredNotifierTest.kt`
- 根拠: 複製に使い捨ての試験 `Ch33ProbeTest` を置いて走らせた（`gradlew --tests *Ch33ProbeTest*` → **rc=1**）。手順: 断られ続ける 3 件（積んでから 30 時間・1 時間前に別の記録が届いた）→ `sender.flush()` → `notifier.update()` で 1 回出る → 送り手を作り直す（プロセスの立て直しの代わり）→ 同じ日の契機で送る前に `update()` → `flush()` → `update()`。
  出力: `PROBE posts1=1 afterRestartShown=false notifiedOnKept=false posts2=2` /「同じ日に 2 回出た expected:<1> but was:<2>」。
  原因: 件数の元 `rejectedEnq` がメモリだけ（`Sender.kt:208`）で、立て直しの直後は 0 になる（走らせて確かめた経路）。全部が断られて読み直す回（`Sender.kt:346-348` で `rejectedEnq.clear()`）の後に送信が届かなかった契機でも 0 になるように読めるが、こちらは**読んだだけで走らせていない**。0 だと `clear()`（`UndeliveredNotifier.kt:112-117`）が出ている知らせを消し、**出した日付のファイルまで消す**ので、次に断られた契機で同じ日に音つきで出直す。
  spec の「この 2 つの知らせを…2 つを合わせて地方時の 1 日に 1 回とする」に反する。Android はサービスのプロセスをよく立て直すので、断られ続ける記録がある端末では毎日の回数が読めなくなる（Q2 の代償「本人が通知ごと切る」に近づく）。記録は失われない
- kind: technical
- 提案: `clear()` で出した日付を消すのは「記録が届いた」「未送信が無くなった」ときだけにする（件数が分からないだけのときは消さない）か、受理されなかった記録の印をファイルに持つ。再起動をまたぐ試験を 1 本足す
- 処置: fixed D5 —— `UndeliveredNotifier.clear()` は知らせを消しても出した日付を忘れない（同じ日に 2 回鳴らさない。次の日は出る）。送り手を作り直す（立て直し）試験と、知らせの部品を作り直す試験を足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 2 @fab9e505e791202fed8a1b6c9526d7102783aeef）
- 判定: ADDRESSED（re-review 3 @376ece589bccdbca057918f980a3c2ae78ab4aa6）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R3. 未送信を読めない区切りがあると、写真の記録の集合から黙って欠け、原本の 7 日の打ち切りが始まる
- 成果物: `OriginalLedger.kt:454`（`unsentMediaHashes`）/ `SegmentStore.kt:410-418`（`scan`）/ `OriginalUploader.kt`（`recordMissing`）
- 根拠: 複製に使い捨ての試験 `Ch33Probe2Test` を置いて走らせた（rc=1）。写真の記録を 1 件積み、その区切りの `.acked` を読めない状態（ディレクトリ）にして置き場を開き直した。
  出力: `PROBE2 before=true after=false presentOf=null`。同じ状態で、CH34 の `presentOf` は「読み切れなかった」を null で返す（CH34 review/code.md R14 の「読めなかった行を『無い』と取り違えない」）。`unsentMediaHashes` は `scan` を使っていて、`Read.FAILED` の区切りを飛ばして先へ進む（`SegmentStore.kt:416` は STOPPED だけで止まる）ので、欠けた集合を「全部読んだ」として返す。
  その写真の 409 は「記録が未送信に無い」と扱われ、`missingSince` が付き、読めない状態が 7 日続くと原本の送り待ちを打ち切って欠けにする（打ち切りの先は既存の試験 `record_missing_is_retried_and_becomes_a_missing_original_after_seven_days` のとおり、送り待ちの行が消える）。打ち切った送り待ちは戻らない。読めない状態が 7 日続くのはまれ
- kind: technical
- 提案: `unsentMediaHashes` を `presentOf` と同じく「読み切れなかったら null」にし、null の巡では 409 を数えない（`missingSince` を付けない）
- 処置: fixed D10 —— `unsentMediaHashes` は読めない区切りがあると null を返す（`Outbox`/`SegmentStore.forEachItemComplete`）。null の間の 409 は数え始めも打ち切りも `missingSince` の消去もしない。`.acked` を読めなくした置き場で 8 日 409 を受けても欠けにならない試験を足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R4. 原本の打ち切りの「7 日」を 3 日に変えても、OriginalUploaderTest の 32 本が全部通る
- 成果物: `OriginalUploader.kt:13`（`GIVE_UP_DAYS = 7L`）/ `OriginalUploaderTest.kt:499,560`
- 根拠: 複製で `GIVE_UP_DAYS = 3L` にして `--tests *OriginalUploaderTest*` → **rc=0**（32 本、failure 0）。試験は `RECORD_MISSING_GIVE_UP.toMillis() - minute` のように定数から相対で進めるので、値が何でも通る。
  CH33 の ADDED Requirement（spec.md:327-328）と Scenario「記録が届いた後に 409 が続く原本は今のとおり欠けになる」は「7 日」を主張している。7 日の値そのものは ST09 の D9（仮）で CH33 は変えていないが、CH33 の Scenario が名指している
- kind: technical
- 提案: `RECORD_MISSING_GIVE_UP == Duration.ofDays(7)` を 1 本で固定する（`RetentionTest` の「本番の値は…」と同じ形）
- 処置: fixed 7.1 —— `RECORD_MISSING_GIVE_UP == Duration.ofDays(7)` を固定する試験 `the_record_missing_give_up_is_seven_days` を足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）

## R5. 「捨てた知らせの音はその日の最初の 1 回だけ」を、試験は通知の旗でしか見ていない。閉じた後の出し直しは見ていない
- 成果物: `SpaceNotifier.kt:118-119` / `Ch33StorageNoticeTest.kt:165-183`
- 根拠: 試験は 14 時の知らせの `FLAG_ONLY_ALERT_ONCE` の有無だけを見る（`.setOnlyAlertOnce(quiet)` を `false` にすると rc=1 で落ちたので、旗は固定されている）。
  一方、知らせは `setAutoCancel(true)` で、タップや閉じる操作で欄から消える。Android の `setOnlyAlertOnce` は「その通知が**まだ出ている**とき」だけ音を抑える旗（API の説明）。10 時の知らせを本人が閉じた後の 14 時の出し直しは新しい通知として鳴る見込み。
  ここは Robolectric では観測できず、実機でも確かめていない（「見ていない範囲」）。主張（音の回数）と試験（旗）の階層が違う
- kind: technical
- 提案: その日にすでに鳴らした（`alerted`）ときは `setSilent(true)`（または音なしの出し方）で出す。11.1 の確認バッチで、閉じた後の 2 回目が鳴らないことも見る
- 処置: fixed D9 —— その日 2 回目からの捨てた知らせを `setSilent(true)` でも出す（閉じた後の出し直しも音を出さない形）。1 回目を閉じた後の 2 回目が `GROUP_ALERT_SUMMARY`（音を出さない形）になる試験を足した。実機の音は 11.1 の確認で見る
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R6. 共有の時計 `AgeClock` の意味が変わったのに、spec は「前と同じ」と書いている。試験の期待値の書き換えは合意の記録に載らない
- 成果物: `AgeClock.kt:79,89` / `specs/device-collection/spec.md:139` / `ElapsedClockTest.kt:43,115` / `agreed-test-changes.md`
- 根拠: CH33 は、再起動をまたぐ 30 日を超える空白を「30 日まで数える（頭打ち）」から「**丸ごと数えない**」へ変えた。複製で `AgeClock` を前の式（`coerceIn(0, maxGapMs)`）に戻すと rc=1。落ちたのは `RetentionNotifierTest.再起動をまたぐ 30 日を超える空白は常駐の通知の日数に数えない` と `ElapsedClockTest` の 3 本で、新しい Scenario（40 日の空白で日数は 2 日）が求める変更ではある。
  ただし:
  (1) spec.md:139 は「（前の『90 日』の数え方と同じ）」と書くが、前の正典は「再起動をまたぐ時計の前進を、**30 日までは** 90 日の経過に数え、30 日を超える分は数えない」（`openspec/specs/device-collection/spec.md:320`）で、同じではない
  (2) `AgeClock` は未送信の全部の置き場の積んだ時刻（`LocationService.kt:440,483`）と、アプリ利用の窓の「数えなかった前進」（`:741-742`、`discardedMs` は 60 日の空白で 30 日 → 60 日）も使う。後者の試験 `UsageWindowClockTest` は通る
  (3) `ElapsedClockTest` の期待値（`10*day+30*day` → `10*day`、`30*day` → `60*day`、`5*day+30*day` → `5*day`）の書き換えは、Scenario の印を同じ commit で外したので、`check_agreed_tests.py`（rc=0）にも `agreed-test-changes.md` にも出ない
- kind: conflict
- 提案: spec.md:139 の括弧を「前の 90 日の数え方と違い、30 日を超える空白は丸ごと数えない」に直すか、前の頭打ちに戻すかを決める。`ElapsedClockTest` の期待値の変更を `agreed-test-changes.md` に 1 行足す
- 処置: fixed D15 仮 —— 振る舞い（30 日を超える空白は丸ごと数えない）は新しい Scenario が求めるので残し、spec.md の括弧を「前の 90 日の数え方と違い…丸ごと数えない」に直した。D15（仮）に反転条件、`ElapsedClockTest` の期待値の書き換えを `agreed-test-changes.md` に 2 行足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）
- 判定: ADDRESSED（re-review 7 @eb33188033b50c1a63b0074b60f889647a9de16f）

## R7. detekt の緑は、CH33 が足した違反を baseline に入れて得ている
- 成果物: `collector-android/config/detekt-baseline.xml` / `UndeliveredNotifier.kt` / `SpaceNotifier.kt` / `TestStorage.kt` / `Ch33UndeliveredNotifierTest.kt`
- 根拠: `git diff <base> HEAD -- collector-android/config/detekt-baseline.xml | grep '^+ *<ID>'` → 足した ID 46 件（消した ID 209 件）。そのうち CH33 が新しく作ったファイルの ID が 10 件
  （`LongParameterList:UndeliveredNotifier.kt$UndeliveredNotifier$(…)`・`LongParameterList:SpaceNotifier.kt$SpaceNotifier$(…)`・`MagicNumber:SpaceNotifier.kt$SpaceNotifier$3`・`MatchingDeclarationName:TestStorage.kt$FakeSpace : StorageSpace`・`MaxLineLength:Ch33UndeliveredNotifierTest.kt…` など）。
  10.1 の `detekt` rc=0 は、この 10 件を検査の外へ出したうえでの緑。記録は失われない
- kind: technical
- 提案: 新しいファイルの違反は baseline に入れずに直す（引数を組にまとめる・`f[3]` を名前のある定数か分解宣言にする・`FakeSpace` のファイル名を合わせる）
- 処置: fixed 10.1 —— CH33 が新しく作ったファイル（`UndeliveredNotifier.kt`・`SpaceNotifier.kt`・`TestStorage.kt`→`FakeSpace.kt`・`Ch33UndeliveredNotifierTest.kt`・androidTest の `OutboxTestSupport.kt`）の baseline の 15 件を外し、違反を直した（引数を `UndeliveredSources`・`SpaceNoticeFiles`・`NoticeClock` にまとめる・`f[3]` を欄の数の定数と分解に・ファイル名を `FakeSpace.kt` に・長い行を折る・偽サーバの `handle` を分ける・使わない `attempt` を `repeat` に）。`detekt` rc=0。既存のファイルの ID は、型の変わった `OriginalExchange` の 1 件だけ書き換えた
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 2 @fab9e505e791202fed8a1b6c9526d7102783aeef）
- 判定: ADDRESSED（re-review 3 @376ece589bccdbca057918f980a3c2ae78ab4aa6）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R8. 申し送りの 3.（「受け取らない記録」の N に送れない記録の台帳を入れる）は、受け持つ change も Story も無い
- 成果物: `docs/handoff/CH33.md` の 3.
- 根拠: `grep -rln "受け取らない記録" docs/changes docs/stories docs/handoff` → `docs/changes/CH33.md` と `docs/handoff/CH33.md` だけ。申し送りは「未実施・持ち越し。人間が決めるまで開いたまま」と書くが、受け取る先が無い。
  その間、413 で断られ続ける記録は期限で捨てられなくなった（CH33）うえに、毎日の音つきの知らせにも数えられない（常駐の通知の「送れない大きな記録 n 件」だけが数える）。記録は失われない
- kind: defer
- 提案: `hx change` で「入れる / 入れない」を問う change を立てるか、確認バッチで人間に返す
- 処置: followup CH35 —— 受け持つ先として `docs/handoff/CH35.md` に申し送った（CH35 は PC で 413 を理由つきで知らせ、本人の決定は「携帯の未送信の知らせと重ねずに揃える」。入れるかは同じ問い）。`docs/handoff/CH33.md` の 3. にも行き先を書いた。CH35 の文書を枝に入れるため main を取り込んだ（docs と openspec だけの差分、衝突なし）

---

## 手ごとの記録

### 手 1: 固定値を独立に再計算する
該当なし（確かめた範囲: 実装の出力を写したハッシュなどの期待値は無い。設計の数値を python で再計算して一致: 90 日ぶん 129,600 件・180 日ぶん 259,200 件・1 年で約 381 MB・2 % の下限は 128 GB で 2.56 GB / 64 GB で 1.28 GB で比 2.0）。

### 手 2: ガードを壊す（複製の中。`gradlew :app:testDebugUnitTest --continue` を絞って）
| 壊したもの | 落ちたか（落ちた試験） |
|---|---|
| 空き = 2 つの**小さい方**（`maxOrNull`→`minOrNull`） | 落ちた（RetentionTest「2 つの読み方が食い違うときは、大きい方」） |
| 片方が null なら空きを null にする | 落ちた（「片方の読み方だけ読めないときは、読めた方」） |
| 両方読めない回に空き 0 として捨てる | 落ちた（「空き容量を読めない回は 1 件も捨てず…」） |
| `if (live < shortfall) return 0` を消す（Q4） | 落ちた（「未送信を全部捨てても…」「写真の原本は未送信のバイトに数えない」） |
| D10 の分岐を `false &&` で殺す | 落ちた（OriginalUploaderTest「10 日未送信に残った写真の原本は…」） |
| `unsentMediaHashes` が読む鍵を `sha256X` に | 落ちた（同上） |
| 通知チャネルの重要度を `IMPORTANCE_LOW` に（3 か所それぞれ） | 3 つとも落ちた |
| 捨てた知らせの `setOnlyAlertOnce(false)` | 落ちた |
| `LocationService` の配線 8 本を 1 本ずつ外す | 3 本は落ちた・**5 本は落ちなかった（R1）** |

### 手 3: Scenario と test
`check_scenarios.py` は rc=0。印の先を開いて読んだのは `RetentionTest`（全部）・`Ch33UndeliveredNotifierTest`（全部）・`Ch33StorageNoticeTest` の 165〜190 行・`OriginalUploaderTest` の 490〜570 行・`LocationServiceTest` の 657〜700 行。読んだ範囲で主張の階層とずれたものは R1（部品は見るが本番の配線を見ない）・R4（7 日を相対で進める）・R5（音の回数を旗で見る）。
`写真の原本は未送信のバイトに数えない` は原本の送り待ち 5 件を実際に置き（`OriginalHarness` の写真 5 枚）、捨てないことと送り待ちが 5 件のまま残ることを見ている。
読んでいないもの（`Ch33StorageNoticeTest` の残り・`RetentionNotifierTest` の時計の 4 本・中身を直した MODIFIED の試験 `DropReportTest`・`UnreadableLineTest`・`OriginalLedgerTest`・`St50*`）は、手 2・手 4 で壊したときに落ちたかどうかだけで見た。
`空きが足りずに捨てるときは、出来事の時刻でなく積んだ順…` は写真の記録でなく位置の記録で組んでいるが、捨てる順は種類を見ないので主張は観測できている。

### 手 4: 本人の決定・仮の値が test で固定されているか（複製で値を変えて走らせた）
| 値 | 変えた値 | 振る舞いの試験で落ちたか |
|---|---|---|
| 時間帯の始まり 8 時（Q5） | 7 | 落ちた（「夜に 24 時間を超えたら次の朝 8 時に出る」「夜に捨てた件数は次の朝に知らせる」） |
| 時間帯の終わり 21 時（Q5） | 22 | 落ちた（「21 時を過ぎて…次の朝に回る」） |
| 届いていない 24 時間（D5） | 48 時間 | 落ちた（13 本） |
| 近づいた線 2 倍（D9） | 3 倍 | 落ちた（「下限の 2 倍を下回ると 1 回知らせる」ほか） |
| 下限 2 %（D2） | 3 % | 落ちた（「写真が空きの大半を…」） |
| 空き = 大きい方（Q9） | 小さい方 | 落ちた |
| 原本の打ち切り 7 日（CH33 の Scenario が名指す） | 3 日 | **落ちなかった（R4）** |
| 再起動をまたぐ 30 日（spec.md:139） | 前の頭打ちの式 | 落ちた（R6 の意味の変更は固定されている） |
上の「落ちた」には `RetentionTest.本番の値は…`（定数の写し）も毎回落ちたが、それとは別に振る舞いの試験が落ちたものだけを「落ちた」と書いた。

### 手 5: `[x]` と実体
冒頭の表のとおり、12 項目の検証コマンドはどれも実在し rc=0。名指したテストのファイル（`Ch33UndeliveredNotifierTest.kt`・`Ch33StorageNoticeTest.kt`・`Ch33StorageSpaceInstrumentedTest.kt`・`Ch33LargeBacklogInstrumentedTest.kt` ほか）は実在し、本数の下限を満たす。

### 手 6: 隙間
R2（プロセスの立て直し）・R3（読めない区切り → 戻らない打ち切り）・R8（defer）。
ほかに見たもの: 要件の置き換えの 1 行 4 つは、どれも FR-8（187 行）・FR-9（205 行）・FR-125（1160 行）・NFR-7（1416 行）の箇条の直前に空行で挟んで置かれている（`grep -n -B1 -A3 '^→ CH33' docs/requirements.md`）・「最後に届いた時」を書けないときは「届いていない」の側に倒れる（`DeliveryMark.record`）・CH34 の台帳の記録は空きの規則では捨てる（spec のとおり）・通知の番号 2・16・17 はほかの知らせ（1・3〜15・1701）と被らない・前の版へ戻すと 90 日で捨て直す（design D13 に記載済み）。

### 手 7: 機械が承認した検証コマンドの訂正
該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/ch33-outbox-keep-until-storage-low` → `[]`、rc=0）。

### 10.2 の結果
`scripts/quiet-run emu-RetentionInstrumentedTest -- env ONLY=dev.ashiato.collector.RetentionInstrumentedTest tools/android-emulator.sh` → rc=0（1418 秒、tests=3 failures=0）。1 時間の圏外・90 日ぶんの溜まり・1.9 GB で起動の 3 本は、期限で捨てない形でも通る。

## code-verify の結論
- 結論: 不一致（8 件。R1〜R8）。`[x]` 12 項目の検証コマンドはどれも実在し rc=0 だが、テストが主張の階層まで届かず、本番の配線 5 本が無防備（R1）・同じ日に 2 回鳴る（R2）・読めない区切りで原本の送り待ちを打ち切りうる（R3）。失うと戻らないものに当たるのは R1（D10 の配線）と R3
- 確かめた範囲: Task 1〜10 の検証コマンド（全単体 1074 本・detekt・組み立て・サーバの drops 53 本・エミュレータの 1.1・9.1・10.2 はどれも rc=0）・`openspec validate --strict`・`check_agreed_tests`・detekt の baseline の差分。手 2・手 4 では複製で守りと値を 25 通り壊して走らせ、使い捨ての試験 2 本で R2・R3 を再現した。手 7 は pending が空
- 見ていない範囲: 実機での通知の音（R5 の「閉じた後の 2 回目」と 11.1）・カメラやほかのアプリが書き込みに失敗し始める空き（design D1 の注記のとおり未測）・180 日ぶんを超える溜まり・R2 の「読み直しの後に届かない契機」の経路（読んだだけ）・計測テストを壊して走らせること・`Ch33StorageNoticeTest` の残りと MODIFIED の試験の本文（壊して落ちるかだけで見た）

## security review（8c7580e..ac31328）

見た経路:
- 空き容量の読み取り `AndroidStorageSpace.read`（`StorageSpace.kt:31-41`）→ `Retention.enforce`（`Retention.kt:70-91`）→ 未送信の置き場から古い順に削除 → 破棄の報告（理由 `bytes`、件数と 1 時間ごとの数だけ）。外への新しい送信は無い（3）
- 送信の結果 `Drainer.tick` → `onDelivered` → `DeliveryMark.record`（`filesDir/outbox/last-delivered` に経過のミリ秒の数だけ）（3）
- `UndeliveredNotifier.update` / `SpaceNotifier.update`・`dropped` → 通知（チャネル `undelivered`）。本文は `undeliveredText(days,count)`・`rejectedText(count)`・`NEAR_TEXT`・`droppedText(count)` の 4 つの決め打ち＋数だけ。状態のファイル（`undelivered-on`・`space-near-notified`・`space-dropped-state`）は日付と数だけ（4）
- `Sender.rejectedEnq`（識別子 → 積んだ経過。メモリだけ）→ `rejectedCount` は件数だけを返す（`Sender.kt:208-211`）（3）
- `unsentMediaHashes(outbox)`（`OriginalLedger.kt:452-462`）→ 未送信を流し読みして内容ハッシュの集合をメモリに持つだけ → `OriginalExchange.recordMissing` の判定に使う。ログ・送信には出ない（3）
- 新しいログの行（`git diff 8c7580e..ac31328 -- collector-android/app/src/main | grep '^+.*\(Log\.\|log(\)'`）は全部 `Telemetry.line`（種別・件数・例外のクラス名の型付きの欄だけ。`Telemetry.kt:29-38`）を通る。空き容量の値もログに出さない（3）
- 古くなった記録の送り直し → サーバの取り込み: 期限で捨てなくなり、削除した後に端末から遅れて届く記録が増える。削除済みの内容は `event_dedup_hash` が削除済みの行も含めて弾き、外部識別子で畳む記録は `needs_deleted_check`（`crates/server/src/ingest.rs:105-111`）が塞ぐ —— 削除した記録が戻らない（2。サーバは差分で触れていない）
- 依存・権限・待ち受け: `build.gradle.kts`・`AndroidManifest.xml`・gradle の版・サーバ・web は差分に無い（`git diff --stat`）。新しい接続先・listen・依存は無い（3）
安全の決め手: この差分が新しく外へ出す値（通知の本文・ログ・状態のファイル）は**件数・日数・日付・種別だけで、記録の item（位置・題名・URL・本文）を 1 つも通さない** —— 確かさ 4。`scripts/quiet-run ch33sec -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*Ch33UndeliveredNotifierTest*' --tests '*Ch33StorageNoticeTest*'` → rc=0（17 本 + 8 本、failures=0）。通知の本文を `assertEquals` で文字列ごと固定している（`Ch33UndeliveredNotifierTest.kt:128,326`・`Ch33StorageNoticeTest.kt:103,147,162,197,213`）。ログの側は `Telemetry.line` の型で 3
見ていない範囲: 実機のロック画面での通知の見え方（件数・日数だけなので中身は出ないが、可視性は設定していない）・計測テスト（`Ch33*InstrumentedTest`）は走らせていない

指摘なし

範囲外: `filesDir/outbox`（記録の未送信。平文の JSONL）は `health_data_extraction_rules.xml`・`health_full_backup_content.xml` で除外されておらず、クラウドのバックアップ・端末の移行に乗る（既存。CH33 で 90 日・2 GB の上限が外れたので、端末の移行で写る量の上限も無くなる）

## /code-review（8c7580e..d22adc5）

見た: Claude Code の組み込みの `/code-review`（8 件）。写しは scripts/code_review_record.py

## R9. When space runs low, Retention can drop far more records than the shortfall. Dropping only appends `.acked` marks, so disk space comes back only once a whole 1 MB segment is acked and deleted. The next `enforce()` reads `free` again, which does not yet include the partly-acked segment, so it finds the same shortfall and drops another slice. Fix: count bytes already dropped but not yet freed (`.acked` bytes in segments that still exist) against the shortfall, or measure the shortfall against `liveBytes` instead of re-reading free space each time.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Retention.kt:83
- 根拠: Free space is 100 KB under the floor and the head segment is 1 MB of about 300 B location rows. Tick 1 acks 100 KB but deletes nothing, so free space does not change. Tick 2 drops another 100 KB, and this repeats until the whole segment is acked and deleted. About 1 MB (around 3,000 records) is lost instead of 100 KB.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D3 —— 不足分から、取り除いたが区切りが消えず空きに戻っていないバイト（`Outbox.pendingFreeBytes`）を引く。空きが戻らない次の契機で捨て直さない試験を足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R10. "サーバが受け取らない記録が N 件あります" keeps counting records that Retention has already dropped for low space. `onRecordsDropped` calls `forgetTooLarge` but never removes the dropped ids from `Sender.rejectedEnq` (or `skipped`). Those entries leave only through the version-probe path, `clearSkipped`, or the all-rejected retry. Fix: add a Sender method that removes the dropped ids from `rejectedEnq` and `skipped`, and call it from `onRecordsDropped`.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt:965
- 根拠: 5 records are rejected per item (not permanently) and stay in `rejectedEnq`. Space runs low and Retention drops them. New records keep arriving and being accepted, so the all-rejected retry never runs. The daily notice keeps saying 5 records are not accepted, even though they are gone from the device.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5 —— `Sender.forgetDropped`（送らない印・台帳に加えて `rejectedEnq` から外す）を足し、`onRecordsDropped` から呼ぶ。部品の試験と、本番の配線で bad 1 件だけを捨てると「受け取らない記録」が出ない試験を足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R11. "サーバに届いていません" can fire for a record the app will never send. `update()` uses `records.oldest()` and `records.size()`, and both include records in the too-large ledger (`tooLargeLedger`). `RetentionNotifier` leaves those records out of its oldest-record count, but this notifier does not. Fix: pass `held = tooLargeLedger::ids` and use `headStored(1, skip = held)` for the oldest record, then subtract held records from the count, or leave them out of the undelivered check.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt:88
- 根拠: Only one 413-held record is left in the outbox (everything else was delivered), and collection is paused, so the delivery mark is not refreshed. After 24 h a sounding notice says "サーバに届いていません（N 日・未送信 1 件）" every day. Yet the server is reachable and nothing sendable is waiting.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5 —— `UndeliveredSources.held`（`tooLargeLedger::ids`）を渡し、最も古い未送信は台帳の識別子を飛ばして読み、件数から台帳の件数を引く（`RetentionNotifier` と同じ形）。台帳の記録だけが残っても出ず、件数にも数えない試験を足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 2 @fab9e505e791202fed8a1b6c9526d7102783aeef）
- 判定: ADDRESSED（re-review 3 @376ece589bccdbca057918f980a3c2ae78ab4aa6）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R12. The "受け取らない記録" notice can sound more than once a day. `rejectedEnq` is memory-only and is cleared whenever the all-rejected retry runs (`Sender.readCandidates`) or the process restarts. In that window the count is 0, so `clear()` cancels the notice and deletes `notifiedOn`, and the next rejection posts it again on the same day. Fix: have `clear()` keep the `notifiedOn` date and only cancel the notification, or persist or debounce the rejected count.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt:93
- 根拠: The outbox holds only rejected records. The retry clears `rejectedEnq`, and the resend fails transiently, or the service restarts. The next `maintain` sees 0, cancels the notice, and deletes the date file. The next tick gets item rejections again and posts the notice with sound, so the user is alerted several times in one day.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5 —— R2 と同じ直し（`clear()` は出した日付を消さない）。全部が断られて読み直す回も、プロセスの立て直しも、件数が一時 0 に見えるだけで同じ日に鳴り直さない
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 2 @fab9e505e791202fed8a1b6c9526d7102783aeef）
- 判定: ADDRESSED（re-review 3 @376ece589bccdbca057918f980a3c2ae78ab4aa6）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R13. Every original-upload pass that hits a 409 reads the whole records outbox while holding the Outbox lock. It goes through `unsentMediaHashes` → `Outbox.forEachItem`, which is `@Synchronized`. Now that the 2 GB cap is gone the backlog has no size limit, and while it drains, each pass blocks `Outbox.add` (location collection) and the Sender for the whole decode. Fix: scan without holding the lock (snapshot the segment list), cache the set across passes, or record delivery in the original ledger (the design's fallback).
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/OriginalUploader.kt:156
- 根拠: After weeks offline (several GB queued), the server comes back. Photos get 409 because their records have not arrived yet. On every tick the uploader decodes the full outbox under the lock, and location `add` and the record sender stall for seconds at a time throughout the drain.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D10 —— 読んだ集合を 1 時間（`UNSENT_MEDIA_REUSE`）使い回し、409 のたびに錠を持って全部を読まない。古い集合のずれは数え始めが最大 1 時間遅れるか、`missingSince` が次に読んだときに消えるだけ（7 日より十分短い）。1 時間に 1 回だけ読む試験を足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）

## R14. If the AgeClock file is lost or unreadable, the undelivered notice goes silent for a long time. AgeClock starts again from 0, but `DeliveryMark` still holds the old, larger age. `since = max(delivery, oldest.enqAgeMs)` is then greater than `nowAge`, so `undeliveredMs` is negative. Fix: when `delivery.read()` is greater than `age()`, treat the mark as invalid (ignore it or rewrite it).
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt:90
- 根拠: The device has run for 200 days, and `age-clock.txt` gets corrupted and resets to 0. The server then becomes unreachable. The notice cannot fire until the age counter passes 200 days again, so the user gets no warning for months.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5 —— 最後に届いた時がいまの経過より後なら、その印を使わない（一度も届いていない扱い）。印を 200 日先にしても 25 時間で知らせが出る試験を足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 2 @fab9e505e791202fed8a1b6c9526d7102783aeef）
- 判定: ADDRESSED（re-review 3 @376ece589bccdbca057918f980a3c2ae78ab4aa6）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R15. Low-space dropping can fail exactly when it is needed most. Dropping has to write to disk (the `DropLedger` draft, then the `.acked` append), and it now starts only when space is already low. `freeBytes` takes the larger of `allocatable` and `available`, so real `available` can be near 0 even when the floor check passes. Then the ledger or ack write fails, the drop rolls back, and nothing is freed. Fix: check before choosing the allocatable reading whether the drop path can write with `available` near 0. Also consider keeping a small reserve or dropping whole segments without the ack write.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Retention.kt:87
- 根拠: `available` is 0 and `allocatable` is just under the floor (or cache cannot be reclaimed). `enforce` computes a shortfall, the ledger save or `.acked` append throws IOException, and the drop rolls back. Every tick repeats this, and new records pile up in `unwritten` until `MAX_UNWRITTEN` and are lost.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D3 —— 捨てる前に `StorageSpace.reserve(DROP_RESERVE_BYTES)`（本物は `StorageManager.allocateBytes` で消せるキャッシュを消させる。できなくても進む）を呼ぶ。空きの読み方（大きい方。本人の決定 Q9）は変えない。捨てる前に 1 回だけ頼み、足りているときは頼まない試験を足した。実機での効き目は未確認（report に書いた）
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R16. If writing the "空きが少ない" mark file fails, the near-space notice sounds on every maintenance tick. `writeText` only logs the failure, and the next `checkNear` sees `nearMark` missing and posts again. The same gap affects `UndeliveredNotifier`: if `writeNotifiedOn` fails, it re-posts every tick, and `clear()` never cancels a notice whose date file was never written. Fix: keep an in-memory "posted" flag as a fallback when the mark file cannot be written.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/SpaceNotifier.kt:125
- 根拠: Space is low, which is when file writes are most likely to fail. The rename of the mark file fails, so a sounding notification is posted about once a minute.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D9 —— 空きの知らせの印と捨てた知らせの状態はメモリにも持ち（`nearPosted`・`dropMemo`）、届いていない知らせの日付もメモリに持つ（`postedOn`）。それぞれ書き込みを塞いで契機を 5 回迎えても 1 回しか出ない試験を足した
- 判定: ADDRESSED（re-review 1 @e5296e789c0c58028328c6aa02010c1b10725ef3）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## settle_review（re-review 1 @e5296e7）: 処置の直しが新しく壊したもの

## R17. 「受け取らない記録」の件数がメモリだけにあるため、プロセスの立て直し直後はその知らせが消える。次の日に条件が続けば出る。鳴り直さないことを優先した許容できる副作用で、report にも明記されている。
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt:112（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed D5 —— 部品が自分で消した知らせ（`withdrawn`）は、同じ日に条件が戻れば `setSilent` で音を出さずに出し直す。本人が閉じた知らせは戻さない。試験 `立て直しで消えた受け取らない記録の知らせは、同じ日に音を出さない形で戻る`（直す前の版で落ちることを確かめた）
- 判定: ADDRESSED（re-review 2 @fab9e505e791202fed8a1b6c9526d7102783aeef）
- 判定: ADDRESSED（re-review 3 @376ece589bccdbca057918f980a3c2ae78ab4aa6）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## settle_review（re-review 2 @fab9e50）: 処置の直しが新しく壊したもの

## R18. 本人が知らせを閉じても maybeShown は真のまま残る。その後に条件が一時なくなって clear() が withdrawn=true を立てると、同じ日に条件が戻ったとき、閉じた知らせが音なしで出し直される。音は出ないので実害は小さい。
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt:211（re-review 2 の New Breakage。Minor）
- kind: technical
- 処置: fixed D5 —— `clear()` が出し直しの印（`withdrawn`）を立てるのは、消す時に `NotificationManager.activeNotifications` に知らせが本当に出ていたときだけにした（本人が閉じた後なら立てない）。試験 `本人が閉じた後に件数が一時 0 件に見えても、閉じた知らせは同じ日に戻らない`（直す前の版で落ちることを確かめた）
- 判定: ADDRESSED（re-review 3 @376ece589bccdbca057918f980a3c2ae78ab4aa6）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## final review（a485101..fc66c27）

見た: SDD の final reviewer（`requesting-code-review/code-reviewer.md`）がブランチ全体を読んだ（gradle・エミュレータは走らせていない。R1〜R18 と重なるものは除いた）。この席で開いて確かめたのは R19（`SegmentStore` の `pendingFreeBytes`・`ack()`・`remove`）・R20（`update()` の分岐）・R21（文言と spec）・R22（正典と試験と main の grep）・R23（`NamedCauses` の 3 口と組み立て）。R24〜R26 は reviewer の読みのまま。申し送りの CH35 D12（`not_sending` がまだコードに無い）と CH35 D2（数える置き場は記録の `outbox` だけで、生存信号・破棄の報告・原本の欠けは別の置き場。測り方の違いは本人の決定 Q6）は、CH33 では直せないので R にしない。

## R19. R9 の直しの `pendingFreeBytes` は、送らない行が残って消えない区切りの受理済みのバイトまで「空きに戻る分」に数える。空きが下限を切っても捨てない
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/SegmentStore.kt:420` / `Retention.kt:91` / `RetentionTest.kt`
- 根拠: `pendingFreeBytes = segments.values.sumOf { it.ackedBytes }` は全部の区切りを足す。`ackedBytes` は Retention が捨てた分だけでなく送信の受理（`SegmentStore.remove` → `ack()`）でも増える。区切りが消えるのは全行が取り除かれたとき（`ack()` の `acked.size >= lines`）だけなので、送らない行（1 件ごとに断られて飛ばす行・413 の台帳の行・契約の版が先の行）が 1 行でも残る区切りは、受理済みの残りが pending に残り続ける。design D3 の追記の「ずれは区切り 1 本（1 MB）ぶん」は成り立たず、上限が無い。
  場面: アプリを先に更新して、あるソースの行だけが新しい版で送られずに残り、ほかは受理され続ける。どの区切りにも残る行があり、受理済みの数百 MB が pending に積み上がる。空きが下限を切っても `shortfall = floor − free − pending ≤ 0` で 1 件も捨てず、空きは下限を下回ったままになる。今の試験（`RetentionTest.kt:351` 付近）は先頭の区切りだけを見ている
- kind: technical
- 提案: 引くのを「Retention が途中まで取り除いた先頭の区切りの `ackedBytes`」だけにする（または前の契機で Retention が捨てた分をメモリで覚えて引く）。区切りの途中に送らない行が残る置き場で、空きが下限を切ったら捨てる試験を足す
- 処置: fixed D3 —— 戻り待ちに数えるのを先頭の区切りの `.acked` だけにした（`SegmentStore.pendingFreeBytes`）。保持の処理は先頭から捨てるので途中で止まった区切りは先頭になり、ずれは区切り 1 本に収まる。試験 `送らない行が残って消えない区切りの受理済みの分は、空きに戻る分に数えない`（5 件に 4 件を受理した区切りが 3 本以上・不足分は区切り 2 本ぶん。直す前の版で落ちることを確かめた）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R20. 届いていない知らせを出した日に記録が届いても、受け取らない記録がその時点であると、古い文言が欄に残る（逆向きも同じ）
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt:124-147` / `Ch33UndeliveredNotifierTest.kt`
- 根拠: 届いた後の `noticeText()` は `rejectedText` を返して null にならないので `clear()` が呼ばれない。その日は出し済み（`postedToday`）で `withdrawn` も偽なので出し直しもされず、欄には「サーバに届いていません（N 日・未送信 M 件）」が翌日まで残る。spec の「条件を満たさなくなる（記録が届く）… 知らせを消す」と「2 つを同時には出さず」に反する。受け取らない記録の知らせが出た後に届かなくなったときも、文言が「受け取らない」のまま残る。
  場面: 1 件ごとに断られた記録が `rejectedEnq` にある状態でサーバが 2 日止まり、10 時に「届いていません」が出る。11 時にサーバが戻って受理されても、本人は「届いていません」を見続ける。記録は失われない。今の試験 `届けば知らせが消える` は受け取らない記録が無い場合だけを見ている
- kind: technical
- 提案: 出している文言の種類（届いていない／受け取らない）を覚え、種類が変わったら同じ番号で `setSilent(true)` で置き換える。1 日の中で種類が切り替わる試験を足す
- 処置: fixed D5 —— 欄に出ている知らせの種類（`activeNotifications` の本文）といまの種類が違えば、時間帯に依らず同じ番号を音を出さない形（`setSilent`）で置き換える。鳴らした回には数えない。欄に無い（本人が閉じた）ときは置き換えない。試験は両向き 2 本（直す前の版で落ちることを確かめた）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R21. 空きの知らせの文言が spec より短い
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/SpaceNotifier.kt:173` / `Ch33StorageNoticeTest.kt:102,212` / `Ch33LocationServiceTest.kt:172`
- 根拠: `NEAR_TEXT = "端末の空きが少なくなっています"`。spec（`specs/device-collection/spec.md:274`）は「端末の空きが少なくなっています。空きが足りなくなると、サーバに届いていない記録を古いものから捨てます」を出すと書く。後ろの文は、本人が空きを作る理由を伝える部分。Scenario（:289・:293・:299・:324）は前の文しか名指さないので、試験は短いままでも通る
- kind: technical
- 提案: 文言を spec の Requirement に合わせ、試験で文全体を固定する
- 処置: fixed D9 —— `NEAR_TEXT` を spec の 2 文にし、`BigTextStyle` で畳んでも開けば全文が読めるようにした。試験 2 か所で文全体を固定した（直す前の版で落ちることを確かめた）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R22. 正典 `distribution` に、出なくなった「上限の 7 日前の知らせ」の Scenario が残り、試験が使われていない文言で緑を保つ
- 成果物: `openspec/specs/distribution/spec.md:812,933`（CH33 の delta に `distribution` が無い）/ `collector-android/app/src/test/kotlin/dev/ashiato/collector/ChannelGateTest.kt:199-204`
- 根拠: CH33 は 7 日前の知らせと `contractHeadlineFor` を消した（`grep -rn "contractHeadlineFor\|7 日前" collector-android/app/src/main` → 0 件）。正典の Requirement（:812「携帯の上限の 7 日前の知らせにも同じ文を添える」）と Scenario（:933「携帯の上限の 7 日前の知らせに、系統の違いの案内を添える」）は残る。試験 `retention headline includes both messages` は `ContractNotice(false, 83, channelMismatch = true).line` を見るだけで、WHEN（上限の 7 日前の知らせが出る）は今のアプリでは起こりえない。archive の後も正典が存在しない振る舞いを主張し続ける（Task 6 の ⚠️ が R に入らないまま残った）
- kind: conflict
- 提案: `openspec/changes/ch33-…/specs/distribution/spec.md` の delta で、:812 の 1 文を MODIFIED、:933 の Scenario を REMOVED にし、試験の印を外す（試験は消すか、残すなら印なしの部品の試験にする）
- 処置: fixed D16 仮 —— CH33 の delta に `specs/distribution/spec.md` を足し、`openspec archive` が MODIFIED で Scenario を落とすのを断るので、REMOVED と ADDED（名前「…だけ送り、系統が違えば知らせる」）で 7 日前の知らせの 1 文と Scenario を外した。`ChannelGateTest` の印を外し、部品の試験 `contract line includes both messages` として残した。`openspec validate --strict` は valid、`check_agreed_tests.py` は OK
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）

## R23. 系統の違いの通知は名指しの原因に入らず、開発版を正式版のサーバへ向けた端末では同じ原因で毎日 2 回鳴る
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt`（`causes` / `NamedCauses`）/ `openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md`（「毎日の知らせ」の名指す 3 つの原因）/ `design.md` D8
- 根拠: `ChannelMismatchNotifier`（24 時間ごとに音つき）は `NamedCauses` に入っていない。系統の違いでは送らないので、24 時間後に「サーバに届いていません」も出る。D8 の理由「同じ原因で 1 日に 2 回鳴らさない」に反する。spec が名指す原因に系統の違いが無いので、実装は spec のとおりで、spec と design の見落とし。記録は失われない（音が増えるだけ）
- kind: conflict
- 提案: 系統の違いを名指しの原因に入れるか（spec の 1 文と Scenario を足す）、入れないまま残すかを決める。入れないなら D8 にその旨と理由を書く
- 処置: fixed D17 仮 —— `NamedCauses.channelMismatch` を足し、本番の配線で `ContractWaitStore.channelMismatch`（再起動をまたぐ写し）を渡す。spec の本文に系統の違いの知らせを足し、Scenario「系統の違いで送らずにいる間は「サーバに届いていません」を出さない」を `Ch33LocationServiceTest`（本番の配線）の試験で担保した（直す前の版で落ちることを確かめた）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R24. 経過のファイルを失うと、最も古い未送信の積んだ経過もいまの経過より先になり、届いていない知らせが黙る（R14 の直しの残り）
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt:162-163` / `Ch33UndeliveredNotifierTest.kt:549`
- 根拠: R14 の直しは「最後に届いた時」の印だけを外した。経過のファイルが 0 に戻る前に積んだ記録の `enqAgeMs` も大きいので、`maxOf(delivered, oldest.enqAgeMs) > nowAge` で `undeliveredMs` が負になり、溜まりがある間にファイルを失うと何か月も知らせが出ない。R14 の試験はリセットの後に積んだ記録で見ているので捉えない。書いてから差し替える保存なので、起きるのはまれ
- kind: technical
- 提案: `oldest.enqAgeMs > nowAge` のときは、その記録を「いま積んだ」扱い（0 から数える）にする。リセット前に積んだ記録が残る置き場で 25 時間後に知らせが出る試験を足す
- 処置: fixed D5 —— 最も古い未送信を積んだ経過がいまの経過より後なら、数え直した時（経過 0）に積んだものとして数える。試験 `経過を 0 から数え直す前に積んだ記録が残っていても、届いていない知らせは黙らない`（200 日で積んだ記録が残るまま経過を 0 に戻し、23 時間で出ず 25 時間で出る。直す前の版で落ちることを確かめた）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R25. 夜に捨てた分を朝に知らせた日に、昼にまた捨てると、その日に 2 回鳴る
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/SpaceNotifier.kt:66-73,100-106` / `Ch33StorageNoticeTest.kt`
- 根拠: 23 時に 200 件捨てると状態は `day=昨日, posted=false`。8:01 の `postDropped` で鳴り `day=昨日, posted=true, alerted=true`。10 時に 300 件捨てると `old.day != today && old.posted` で `alerted=false` から作り直され、また音つきで出る。spec の「音はその日の最初の 1 回だけ」に反する。記録は失われない
- kind: technical
- 提案: 出した時点で状態の `day` を出した日にするか、`alerted` を出した日の日付で持つ。夜に捨て → 朝に知らせ → 昼に捨てる流れの試験を足す
- 処置: fixed D9 —— 捨てた知らせの状態の「音を鳴らしたか」を「音を鳴らした日付」（`alertedOn`）に替え、音はその日付が今日でないときだけ鳴らす（前の形の `1`・`0` も読む）。試験 `夜に捨てた分を朝に知らせた日に昼にまた捨てても、音はその日の 1 回だけ`（翌日の 1 回目は鳴る対照つき。直す前の版で落ちることを確かめた）
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R26. 期限で捨てなくなった後の、古い注釈と本番から呼ばれない関数
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/AgeClock.kt:37,41,136` / `Outbox.kt:31,213,225,233` / `SegmentStore.kt:99,374,413` / `Retention.kt:184,220`
- 根拠: 「90 日の側では捨てない」「2 GB の上限はこの時計と無関係に」「2 GB の勘定」「90 日まで止まらない」が残る。`Retention.kt:184` の「台帳に載った記録は…空きが足りないときも最後まで残る」は、新しい spec の「空きが足りないときだけほかと同じに捨てる」と逆。`Outbox.dropHead` / `SegmentStore.dropHead` は本番のコードから呼ばれなくなった（Minor）
- kind: technical
- 提案: 注釈を CH33 の規則に合わせる。`dropHead` は消すか、試験のための関数と明記する
- 処置: fixed D3 —— `AgeClock`・`Outbox`・`SegmentStore`・`Retention`（`RetentionNotifier.update` と `Drainer` の注釈）の 90 日・2 GB の注釈を CH33 の規則に直した。本番から呼ばれない `Outbox.dropHead`・`SegmentStore.dropHead` は消し、それだけを見ていた試験 1 本（`Ch34RetentionTest`）を消し、`SegmentStoreTest` の 2 本は `dropUntilBytes` で同じ規律（読めない区切りで止まる・証拠を書けなければ消さない）を見る形にした
- 判定: ADDRESSED（re-review 4 @6cb8e4a686c2d5fbe6a212b961e45ea66c7a6187）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## settle_review（re-review 4 @6cb8e4a）: 処置の直しが新しく壊したもの

## R27. 前日に出した知らせを本人が閉じずに残したまま、翌日に知らせの種類が変わり、時間帯の中だと、kindChanged の音なしの置き換えの直後に、同じ update() の中で !postedToday の通常の出し直しも走る。本文を作る text()（全区切りの読み）が 2 回走り、undelivered_notice_replaced と undelivered_notice のログが両方出る。その日 1 回目の音は正当に鳴るので害は小さい。
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/UndeliveredNotifier.kt:838（re-review 4 の New Breakage。Minor）
- kind: technical
- 処置: fixed D5 —— `update()` で時間帯と「今日出したか」を先に決め、この契機でその日 1 回目の音つきの知らせを出すときは、音なしの置き換えを重ねない（音つきの出し直しが置き換える）。本文は `by lazy` で 1 回だけ作る。試験 `前日の知らせが残ったまま翌日の時間帯の中で種類が変われば、音つきの出し直し 1 回だけで置き換える`（直す前の版で「音なしの置き換えも重ねた」で落ちることを確かめた）
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R28. 消した SegmentStore.dropHead の ID が baseline に残っている。detekt は通るが、使われない行が残る。
- 成果物: collector-android/config/detekt-baseline.xml
- 根拠: collector-android/config/detekt-baseline.xml:515（re-review 4 の New Breakage。Minor）
- kind: technical
- 処置: fixed D3 —— baseline から `SegmentStore$fun dropHead(` の `ReturnCount` 2 行を消した。`gradlew detekt` は通る
- 判定: ADDRESSED（re-review 5 @4c7788052ae28b8f037a8ecfec04786545a24197）

## final review（a485101..fd4e94e）

見た: 2 回目の final review。SDD の final reviewer（`requesting-code-review/code-reviewer.md`）が `cefe6e1..fd4e94e` を全部と、ブランチ全体の Task の Minor・⚠️ の残りを読んだ（gradle・エミュレータは走らせていない）。R19〜R28 の直しに新しく壊したものは見つからなかった。この席で開いて確かめたのは R29（progress.md と provisional.jsonl の grep）・R31（`Sender.rejectedCount`・`RetentionNotifier.update`）・R32（注釈 5 か所の grep）。ほかは reviewer の読みのまま。申し送りの CH35 D12・D2 は 1 回目と同じ理由で R にしない。

## R29. 仮の決定 D16・D17 が台帳（`Ruling:` の行）に載っておらず、PR 本文と確認バッチで本人の目に触れない
- 成果物: `.superpowers/sdd/ch33-task-10/progress.md` / `openspec/changes/ch33-outbox-keep-until-storage-low/design.md`（D16・D17）
- 根拠: D15（仮）は progress.md:2 に `Ruling:` で載る。D16（distribution の Requirement を REMOVED＋ADDED で書き換え、7 日前の知らせの 1 文と Scenario を外した。R22）と D17（系統の違いを名指しの原因に足し、device-collection に本文 1 文と Scenario を足した。R23）は spec を変えた仮の決定なのに、progress.md にも `provisional.jsonl` にも 0 件。PR 本文は `Ruling:` の行から組まれる（`scripts/pr_body.py`）ので、本人が反転条件を判断する機会が無い
- kind: technical
- 提案: progress.md に D16・D17 の `Ruling:` を 1 行ずつ足す（決定・理由・間違っていたときの戻し方）
- 処置: fixed D16 —— Task 10 の ledger（`.superpowers/sdd/ch33-task-10/progress.md`）に D16・D17・D18 の `Ruling:` を 1 行ずつ足した（決定・理由・間違っていたときの戻し方）。ledger は gitignore なので、design D16 に「台帳: D16・D17・D18 は Task 10 の ledger の `Ruling:` に載せ、PR 本文に写す」を足した
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R30. 系統の違いの写しが残ったまま送り先に届かずプロセスが立て直されると、系統の違いの知らせも「サーバに届いていません」も出ない（R23 の直しの残り）
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt:944` / `Retention.kt:313-316` / `design.md` D17
- 根拠: `channelMismatch = { contractStore.channelMismatch }` は再起動をまたぐ写しを読む。写しを消すのは `Version` の答えだけ（`ContractGate.kt:279`）、`ChannelMismatchNotifier.update` は `gate.decided` が真のときだけ呼ばれる。場面: 系統の違いの状態で送り先のサーバが落ち、プロセスが立て直されると、`Transient` しか返らず `decided` は偽のまま。系統の違いの 24 時間ごとの知らせは出ず、名指しの原因に入っているので「サーバに届いていません」も抑えられ、何日たっても何も出ない（R23 の前は後者が出ていた）。送り先を変えた場合は `neverResponded` が拾うので、黙るのは送り先を変えていないときだけ。`contractWaiting` にも同じ型があるので Minor
- kind: technical
- 提案: 名指しの原因に入れるのを `gate.decided && store.channelMismatch` に限るか、D17 に「decided でない間も抑える」とその理由を書く
- 処置: fixed D17 —— 名指しの原因に入れるのを `contractGate.decided && contractStore.channelMismatch` に限った（系統の違いの知らせが出るのと同じ条件）。写しだけが残り送り先に届かないまま立て直されたときは抑えず「サーバに届いていません」を出す。D17 にその旨と理由を足した。試験 `系統の違いの写しだけが残り送り先に届かないときは「サーバに届いていません」を出す`（直す前の版で落ちることを確かめた）。R23 の Scenario の試験は、写しを直に立てる形から、系統の違う版の答えを実際に受ける形（decided になる）に直した
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R31. 経過を 0 から数え直した後の扱いが、受け取らない記録の件数と常駐の通知の日数には入っていない（R24 の直しの残り）
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:211` / `Retention.kt:185-189`
- 根拠: `rejectedCount` は `ageNow - it >= olderThanMs` で、数え直す前に断られた記録（積んだ経過が大きい）は、いまの経過がそれを越えるまで数えられない。ほかの記録が届いていると「受け取らない記録」の知らせが何か月も黙る。`RetentionNotifier.update` の `elapsed = age() - it.enqAgeMs` も負になり、常駐の通知の「未送信 N 日」が消える。起きるのは経過のファイルを失ったときだけでまれ
- kind: technical
- 提案: R24 と同じく、積んだ経過がいまの経過より後なら 0 に積んだものとして数える式を 2 か所にそろえる。数え直す前に積んだ記録が残る置き場の試験を足す
- 処置: fixed D5 —— R24 の式を `AgeClock.sinceEnqueued(nowAge, enqAgeMs)` に出し、届いていない時間・`Sender.rejectedCount`・`RetentionNotifier.update` の 3 か所で使う。試験 2 本（`経過を 0 から数え直す前に断られた記録も、数え直してから 1 日で受け取らない記録に数える`・`経過を 0 から数え直す前に積んだ記録が残っていても常駐の通知の日数は消えない`。どちらも直す前の版で落ちることを確かめた）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R32. 期限・2 GB で捨てていた頃の注釈が 5 か所残っている（R26 の残り。Task 10 F2 も同じ）
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/ContractGate.kt:302` / `ContractNotifier.kt:52` / `LocationService.kt:119,410,980`
- 根拠: 「促されないまま 90 日で捨てる」「90 日で捨てないので」「90 日の側と知らせの数えが飛ばす」「90 日の数え。design D2」「2 GB の側で捨てられたら」。CH33 の後は 90 日でも 2 GB でも捨てない（空きが足りないときだけ古い順）
- kind: technical
- 提案: CH33 の規則に合わせて言い直す
- 処置: fixed D3 —— 5 か所を CH33 の規則に言い直した。同じ型の注釈が `TooLargeLedger`（4 か所）・`CollectionSource`・`OriginalLedger`（2 か所）・`LocationService.onRecordsDropped` にも残っていたので合わせて直した
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R33. 正典 `collection-coverage` の理由の文が、無くなった「上限の 7 日前の知らせ」を前提にしている
- 成果物: `openspec/specs/collection-coverage/spec.md:1305` / `openspec/changes/ch33-outbox-keep-until-storage-low/proposal.md`（直さない説明の一覧）
- 根拠: 「破棄の報告で鳴らさないのは、端末が上限の 7 日前に自分で知らせるから」。7 日前の知らせは CH33 で消えた（R22）。結論（端末が「N 件捨てました」で自分で知らせる）は今も成り立つが根拠が古く、proposal の直さない説明の一覧にもこの行は無い
- kind: conflict
- 提案: collection-coverage の delta で理由を言い直すか、proposal の一覧に足して理由を書く
- 処置: fixed D18 仮 —— proposal の「直さない説明」に collection-coverage の理由の文を足し、結論が今も成り立つ理由（端末は捨てたときに自分で「…N 件捨てました」を出す）を書いた。design D18（仮）に反転条件（本人が直すと選べば delta に MODIFIED で足す）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R34. Task ごとの Minor でまだ残っているもの（R1〜R33 と重ならないもの）
- 成果物: `openspec/changes/ch33-outbox-keep-until-storage-low/premises.md:8,14` / `collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/RetentionInstrumentedTest.kt:87` / `collector-android/app/src/test/kotlin/dev/ashiato/collector/RetentionTest.kt:133` / `St50SenderTest.kt:373-386` / `Ch33StorageNoticeTest.kt` / `collector-android/app/src/main/kotlin/dev/ashiato/collector/SpaceNotifier.kt`（`readDropped`）/ `OriginalLedger.kt:386,459-460` / `collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/Ch33LargeBacklogInstrumentedTest.kt:71`
- 根拠（`.superpowers/sdd/ch33-task-*/task-*-findings.md` の Minor）:
  - Task 1 F1: premises.md:8・:14 に「未実測」が残り、同じ行の確かさ 4 と食い違う
  - Task 2 F1: `RetentionInstrumentedTest` が本物の `AndroidStorageSpace` を使い、エミュレータの空きが 2 % を切ると「破棄の報告は出ない」が落ちる
  - Task 2 F3: `assertEquals(first.size, 10)` が何も確かめていない
  - Task 2 F4: `St50SenderTest` が件数だけを見て、古い順に捨てたか（残るのが後ろの記録か）を見ていない
  - Task 2 F5: `allocatable` が読めて `available` が null の側の試験が無い
  - Task 2 F6: `afterAdd → maintain(force=false)` の間引きの試験が無い
  - Task 5 F1: `SpaceNotifier.dropped` の繰り越しの枝（`!old.posted`。夜に捨て、朝 8 時前にまた捨てる）を通る試験が無い
  - Task 5 F2: 捨てた知らせの側の「許可が無ければ出したことにしない」試験が無い
  - Task 5 F3: `readDropped` が読めない状態のファイルを `getOrNull()` で黙って捨て、出せていない合計を失う。ログも出ない
  - Task 7 F2: 内容ハッシュの取り出しが `unsentMediaHashes` と private の `imageSha` に 2 重に書かれている
  - Task 9 F4: 「送り始めの前から」の注釈は事実と違う（`injectedAt` は `launchMain` の後に取る）
- kind: technical
- 提案: 試験の穴（F3〜F6・Task 5 F1/F2）を埋め、F3 にログを足し、注釈と premises を直す。Task 2 F1 は空きを差し替えるか前提を確かめる
- 処置: fixed D3 —— Task 1 F1: premises の「未実測」を実測の行を指す形に。Task 2 F1: `RetentionInstrumentedTest` の空きを十分な値に差し替えた（本物の読み方は `Ch33StorageSpaceInstrumentedTest`）。F3: 意味の無い assert を消した。F4: 残るのが後ろの記録であることを見る。F5: `キャッシュを数える方だけ読めるときも、読めた方で判定する`。F6: `積む契機の見回りは 1 分に 1 度に間引く`。Task 5 F1: `夜に捨て、朝 8 時前にまた捨てると、2 回の合計を朝に知らせる`。F2: `通知の許可が無い間は捨てた知らせを出したことにしない`。F3: `readDropped` が読めない状態をプロセスで 1 回ログに出す（`dropped_notice_state_unreadable`）＋試験。Task 7 F2: 取り出しを `mediaSha` 1 つにした。Task 9 F4: 注釈を事実（画面を開いた後に入れ始めた時刻から測る）に直した
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R35. 枝の先頭（HEAD）で全体の検証の証跡が無い
- 成果物: `openspec/changes/ch33-outbox-keep-until-storage-low/evidence.jsonl` / `tasks.md` 10.1
- 根拠: evidence.jsonl の最後は `c30a2567f` で取ったもの。settle の報告では R19〜R26 の後に全体（1103 本）を走らせ、R27・R28 の後は `Ch33UndeliveredNotifierTest`・`Ch33LocationServiceTest`・`St50ContractNoticeTest` と detekt だけ。`UndeliveredNotifier` はほかの試験からも通る
- kind: technical
- 提案: 直し終えた先頭で `scripts/verify-run` の 10.1（detekt・assemble・`testDebugUnitTest`）を取り直す
- 処置: fixed 10.1 —— 直しを commit した後の先頭 `a9fdb80d3` で `scripts/verify-run 10.1` を取り直し（5 本すべて PASS。detekt・assembleDebug・assembleDebugAndroidTest・testDebugUnitTest を含む）、evidence.jsonl に足して commit した（`2d02c5ca7` の回は detekt の行の長さで FAIL し、`a9fdb80d3` で直した）
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）

## R36. 空きが足りないときに捨てる処理が、置き場の大きさに比例して重くなり、Outbox の錠を持ったまま続く（前からの形が、CH33 で上限が外れて重くなる）
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/SegmentStore.kt:342`（`dropUntilBytes`）
- 根拠: 1 行ごとに `liveBytes()` を呼び、`liveBytes()` は全区切りの `File.length()` を足す。区切り 1 本（約 3,000 行）を捨てるだけで「区切りの本数 × 3,000」回の stat が走る。2 GB の上限が外れたので、溜まりが年単位になると、空きが足りない場面で位置の収集（`Outbox.add`）を秒の単位で待たせうる
- kind: technical
- 提案: `liveBytes()` を始めに 1 回だけ読み、捨てた行のバイトを差し引いて数える
- 処置: fixed D3 —— `dropUntilBytes` は始めに `liveBytes()` を 1 回だけ読み、区切りを捨てるごとに捨てた行のバイトを引く（stat は区切りの本数 1 回ぶん）。振る舞いは既存の `RetentionTest`・`SegmentStoreTest`（全件）で確かめた
- 判定: ADDRESSED（re-review 6 @967717d9e0b8aee30d83511ef8bf0687d6a6a014）
