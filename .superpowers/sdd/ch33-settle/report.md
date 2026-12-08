# CH33 settle の fix report（1 回目・2026-12-08）

確かめていない申告として読むこと。走らせたコマンドと結果は各項の末尾。

## 共通
- main（55 commit、docs と openspec だけ）を取り込んだ（R8 の申し送り先 `docs/changes/CH35.md` を枝に入れるため。`git merge-tree` で衝突なしを確かめてから merge）
- 単体（絞り）: `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*Ch33*' --tests '*RetentionTest*' --tests '*RetentionNotifierTest*' --tests '*OriginalUploaderTest*' --tests '*St50ContractNoticeTest*' --tests '*LocationServiceTest*' --tests '*St50SenderTest*'`
  → 1 回目 202 本中 5 本落ち（新しい試験の組み方の誤り。サービスが起動時に積む記録・送る契機の頭の見回りで先に「届いていません」が出て 1 日 1 回で抑えられた・印のファイルの塞ぎ方）。試験を直して `Ch33LocationServiceTest`・`Ch33StorageNoticeTest` は rc=0
- 全体: `./collector-android/gradlew -p collector-android detekt :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest` → 末尾の「全体の結果」

## R1（配線）
- `Ch33LocationServiceTest.kt` を新しく置いた（7 本）。`LocationService` に `originalEnvironmentForTest`（送り手に渡した環境）を足し、`TestableLocationService` に空きの読み取りの差し替え `spaceReading` を足した
- ミューテーション（`LocationService.kt` を 1 行ずつ外して `--tests '*Ch33LocationServiceTest*'`、毎回元に戻した。`cmp` で一致）:
  - M1 `unsentMediaHashes = …` を外す → rc=1（内容ハッシュを読む試験）
  - M2 `onDelivered = …` を外す → rc=1（最後に届いた時・受け取らない記録の 2 本）
  - M3 `rejectedCountOf = …` を外す → rc=1（受け取らない記録）
  - M4 `onDroppedCount = spaceNotifier::dropped` を外す → rc=1（捨てた件数）
  - M5 `spaceNotifier.update()` を `Unit` に → rc=1（空きの知らせ）
  - M6 `forgetDropped` を `forgetTooLarge` に戻す → rc=1（R10 の配線）
  - M7 `held = tooLargeLedger::ids` を外す → 最初は rc=0（守られていなかった）。試験「送れない記録だけが残っても届いていませんは出ない」を足して rc=1
- D10 の配線は送り手を通す HTTP の偽物が無いので、送り手に渡した環境の口を呼んで見る（打ち切りの振る舞いそのものは `OriginalUploaderTest` が本物の `unsentMediaHashes` で見る）

## R2・R12（同じ日に 2 回鳴る）
- `UndeliveredNotifier.clear()` は通知を消すだけで、出した日付のファイルを消さない。出した日付はメモリ（`postedOn`）にも持つ
- 試験: 送り手を作り直して件数が 0 に見えた後に同じ日に 1 回のまま・次の日に 2 回目／知らせの部品を作り直しても同じ日に出ない
- 副作用: 立て直しの直後は「受け取らない記録」の知らせが消える（件数がメモリだけ）。次の日に条件が続けば出る。件数をファイルに持つ形にはしていない

## R3（読めない区切り）
- `SegmentStore.forEachItemComplete` / `Outbox.forEachItemComplete`（読み切れたかを返す）を足し、`unsentMediaHashes` は読み切れなければ null。送り手は null のとき 409 を数え始めず、`missingSince` も消さない
- 試験 `a_409_is_not_counted_while_the_unsent_records_cannot_be_read_completely`（`.acked` をディレクトリにして開き直し、8 日 409）

## R4
- 試験 `the_record_missing_give_up_is_seven_days`

## R5
- 2 回目以降は `setSilent(quiet)` も付ける。試験は 1 回目を閉じた後の 2 回目が `GROUP_ALERT_SUMMARY`（compat の音を出さない形）であることを見る。実機の音は見ていない（11.1）

## R6
- spec.md:139 の括弧を直した（`openspec validate --strict` rc=0）。design D15（仮）。`agreed-test-changes.md` に ElapsedClockTest の 2 行
- Ruling: AgeClock の再起動をまたぐ 30 日を超える空白は丸ごと数えない（新しい Scenario が求める振る舞いを残し、spec の誤った括弧を直す） — 前の頭打ちに戻すと新しい Scenario（40 日の空白で 2 日）と食い違う — 間違っていたら式を戻し Scenario の日数を直すだけ（期限の破棄が無いので記録は失われない）

## R7（detekt）
- baseline から新しいファイルの 15 件を外し、違反を直した。`UndeliveredNotifier` / `SpaceNotifier` の引数を `UndeliveredSources`・`SpaceNoticeFiles`・`NoticeClock` にまとめた（呼び手の試験 4 ファイルを書き換え。期待は同じ）。`TestStorage.kt` → `FakeSpace.kt`。`OutboxTestSupport.kt` の偽サーバの `handle` を分けた（計測テストは走らせていない。組み立て `assembleDebugAndroidTest` だけ）
- 既存のファイルの baseline は `OriginalExchange` の 1 件（型と KDoc が変わった）を書き換えた
- `detekt` rc=0

## R8
- `docs/handoff/CH35.md` を作り、`docs/handoff/CH33.md` の 3. に行き先を書いた

## R9
- 不足分から `Outbox.pendingFreeBytes()`（`.acked` に印を付けたが区切りが残るバイト）を引く。試験: 不足 1,000 バイトで区切りの途中まで捨てた後、空きが変わらない契機を 3 回迎えても捨て直さない

## R10
- `Sender.forgetDropped`（`forgetTooLarge` ＋ `rejectedEnq` から外す）。`skipped` は送信の糸だけが触る集合なので触らない。部品の試験と配線の試験（M6）

## R11
- `UndeliveredSources.held = tooLargeLedger::ids`。最も古い未送信は台帳の識別子を飛ばし、件数は `size − 台帳の件数`（下限 1）。部品の試験と配線の試験（M7）

## R13
- 読んだ集合を 1 時間使い回す（`UNSENT_MEDIA_REUSE`）。試験: 10 分ずつ 5 回 409 を受けて読むのは 1 回、1 時間後に 2 回目

## R14
- `delivery.read()` がいまの経過より大きければ使わない。試験: 印を 200 日先にして 25 時間で出る

## R15
- `StorageSpace.reserve`（既定は何もしない。本物は `StorageManager.allocateBytes(uuid, 1 MiB)` を例外を握って呼ぶ）を捨てる前に 1 回呼ぶ。試験は呼ぶ順と回数だけ。**実機・エミュレータで allocateBytes の効き目は確かめていない**

## R16
- `SpaceNotifier` に `nearPosted`・`dropMemo`、`UndeliveredNotifier` に `postedOn`。試験 3 本（印・状態・日付の書き込みを塞いで契機 5 回で 1 回）

## 全体の結果
- 1 回目の全体: `DropReportTest`「送ろうとした後に次に古い記録を捨てると、2 本目の始まりは…」が落ちた（R9 の直しで、偽の空きが戻り待ちのバイトを含まない不足を返していた）。
  偽の空きを `bytes() + pendingFreeBytes()` にした（期待の行は変えていない）。`TestableLocationService.shortOfSpace` も同じにした
- 最終: `scripts/quiet-run full -- ./collector-android/gradlew -p collector-android detekt :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest` → rc=0（113 秒、testcase 1095 本・failure 0・skipped 1）
- baseline の使われなくなった 2 行（`MultiLineIfElse:LocationServiceTest`）を外して `detekt` → rc=0
- `python3 scripts/check_agreed_tests.py . --change ch33-outbox-keep-until-storage-low` → OK（NOTE は agreed-test-changes.md のとおり）・`check_scenarios.py` → OK・`openspec validate --strict` → valid
- 計測テスト（エミュレータ）は走らせていない

## settle（2026-12-08・「fixed だが成果物に触れる commit が無い」R2〜R6）

成果物の直しは e5296e789（R1〜R16 の処置）に入っている。差し戻しの原因はハーネスの照合で、成果物の欄のファイル名だけの名前
（`Sender.kt` など）と change の中からの `specs/<cap>/spec.md` を repo の根からの名前としてだけ探していた。
`scripts/review_triage.py` の `pathspecs` が、根から辿れない名前をどの階層でも合う glob にするよう直っている（harness2 側）。
今回は成果物も処置の行も変えていない。

- `git show --stat e5296e789` の中身: R2 `UndeliveredNotifier.kt` `Sender.kt` `Ch33UndeliveredNotifierTest.kt` / R3 `OriginalLedger.kt` `SegmentStore.kt` `OriginalUploader.kt` /
  R4 `OriginalUploader.kt` `OriginalUploaderTest.kt` / R5 `SpaceNotifier.kt` `Ch33StorageNoticeTest.kt` / R6 `specs/device-collection/spec.md`・`agreed-test-changes.md`（`AgeClock.kt` `ElapsedClockTest.kt` は R6 で振る舞いを残すので変えていない）
- 中身の確認: R4 の試験 `the_record_missing_give_up_is_seven_days`（OriginalUploaderTest.kt）・R5 の `.setSilent(quiet)`（SpaceNotifier.kt:132）・
  R3 の `forEachItemComplete`（Outbox.kt:169 / SegmentStore.kt:280）・R6 の spec.md:139 の括弧と agreed-test-changes.md の 2 行・design の D5/D9/D10/D15
- `python3 scripts/review_triage.py . ch33-outbox-keep-until-storage-low --no-verdict` → `triage: OK`（rc=0。指摘 46 件 / 仮決め 7 件）
- 試験は走らせ直していない（コードを変えていないため）

## settle（2026-12-08・R17）

- `UndeliveredNotifier`: `withdrawn`（部品が自分で消した）を持ち、その日に出した後で条件が戻れば `post(quiet = true)`（`setOnlyAlertOnce` + `setSilent`）で出し直す。
  出した回（`undelivered_notice`）には数えず、ログは `undelivered_notice_reshown`。本人が閉じた知らせは `clear()` を通らないので同じ日には戻らない
- 試験 `Ch33UndeliveredNotifierTest`「立て直しで消えた受け取らない記録の知らせは、同じ日に音を出さない形で戻る」を足し、R2 の試験に「0 件に見える間は出ていない」を足した
- 直す前の `UndeliveredNotifier.kt`（HEAD）に戻して走らせると新しい試験が FAILED（rc=1）、戻すと rc=0
- `scripts/quiet-run full -- ./collector-android/gradlew -p collector-android detekt :app:testDebugUnitTest` → rc=0
- design D5 に追記。計測テストは走らせていない

## settle（2026-12-08・R18）

- 再現: 直す前の `UndeliveredNotifier.kt`（HEAD）で、知らせを出す → 本人が閉じる（`manager.cancel`）→ 送り手の立て直しで件数が 0 に見える（`clear()` が `withdrawn=true`）→ 同じ記録が断られ直す、で閉じた知らせが音なしで戻った
  （新しい試験が `本人が閉じた知らせが同じ日に戻った expected null` で FAILED。25 本中 1 本）
- 直し: `clear()` で消す前に `manager.activeNotifications` に `NOTIFICATION_ID` があるかを見て、あったときだけ `withdrawn` を立てる（minSdk 30 なので呼べる）。R17 の場合（部品が消す時に欄に出ている）は変わらない
- 試験 `Ch33UndeliveredNotifierTest`「本人が閉じた後に件数が一時 0 件に見えても、閉じた知らせは同じ日に戻らない」（次の日には出ることも見る）
- 直した版で `--tests '*Ch33UndeliveredNotifierTest*'` → BUILD SUCCESSFUL（25 本）
- `scripts/quiet-run full -- ./collector-android/gradlew -p collector-android detekt :app:testDebugUnitTest` → rc=0
- design D5 に追記。計測テストは走らせていない

## final review の処置（R19〜R26。2026-12-09）

- **R19**（`SegmentStore.pendingFreeBytes`）: 先頭の区切りの `ackedBytes` だけを返す。試験 `RetentionTest` の `送らない行が残って消えない区切りの受理済みの分は、空きに戻る分に数えない` を足した。直す前の `SegmentStore.kt` に戻して走らせ、`受理済みの分を戻るものと数えて、空きが下限を切っても捨てなかった` で落ちることを確かめた。
- **R20**（`UndeliveredNotifier`）: `Notice(kind, text)` にし、`kindChanged` が欄の本文の種類と比べ、違えば `post(quiet = true)` で置き換える（時間帯に依らない・鳴らした回に数えない・欄に無ければ置き換えない）。試験 2 本（届いていない → 受け取らない／受け取らない → 届いていない）。直す前の版で両方が「古い文言が残る」で落ちた。
- **R21**（`SpaceNotifier.NEAR_TEXT`）: spec の 2 文に。`BigTextStyle` を足した。`Ch33StorageNoticeTest` の 2 か所の期待を文全体に。直す前の版で 2 本が落ちた。
- **R22**: `openspec/changes/ch33-…/specs/distribution/spec.md` を新しく置いた（REMOVED「収集アプリは、自分と同じ系統のサーバにだけ送る」＋ ADDED「…だけ送り、系統が違えば知らせる」。MODIFIED は `openspec validate` が「Scenario を落とす」で断った）。`ChannelGateTest` の印を外し、名前を `contract line includes both messages` に。design D16（仮）。
- **R23**: `NamedCauses.channelMismatch` を足し、`LocationService` で `contractStore.channelMismatch` を渡す。spec の本文と Scenario を足し、`Ch33LocationServiceTest` に本番の配線の試験（印つき・系統が合えば出る対照つき）、`Ch33UndeliveredNotifierTest` に部品の試験。直す前の `LocationService.kt`・`UndeliveredNotifier.kt` で本番の配線の試験が「系統の違いの間に届いていませんが出た」で落ちた。design D17（仮）・D8 に追記。
- **R24**: 積んだ経過がいまの経過より後なら 0 として数える（最初は `coerceAtMost(nowAge)` と書いたが、それだと毎回いまに丸めて永久に 0 時間になるので 0 にした）。試験 1 本。直す前の版で `null` で落ちた。
- **R25**: `Dropped.alerted` を `alertedOn: LocalDate?` に。状態のファイルの 4 つ目の欄は日付か `-`（前の `1`/`0` も読む）。試験 1 本（翌日の対照つき）。直す前の版で「朝に鳴らした日の 2 回目が音を出す形」で落ちた。
- **R26**: 注釈を直し、`Outbox.dropHead`・`SegmentStore.dropHead` を消した。`Ch34RetentionTest` の dropHead だけの試験 1 本を消し、`SegmentStoreTest` の 2 本は `dropUntilBytes` で同じ規律を見る形に（印の無い試験）。`DropReport.kt` の注釈の参照も直した。

走らせたもの:
- `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android detekt :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest` → BUILD SUCCESSFUL、testcase 1103 本・failure 0
- `openspec validate ch33-outbox-keep-until-storage-low --strict` → valid
- `python3 scripts/check_scenarios.py . ch33-outbox-keep-until-storage-low` → scenarios: OK
- `python3 scripts/check_agreed_tests.py . --change ch33-outbox-keep-until-storage-low` → OK（NOTE は前からの 3 件）
- エミュレータの計測テストは走らせていない（変えたのは通知の文言・状態の欄・空きの勘定で、単体の試験の範囲）

## settle（R27・R28）

### R27
- 変えたもの: `UndeliveredNotifier.update()` —— 時間帯と「今日出したか」を先に求め、`inWindow && !postedToday`（この契機で音つきの知らせを出す）なら `kindChanged` の音なしの置き換えをしない。本文は `val text by lazy { notice.text() }` で 1 回だけ作る
- 試験を足した: `Ch33UndeliveredNotifierTest` の `前日の知らせが残ったまま翌日の時間帯の中で種類が変われば、音つきの出し直し 1 回だけで置き換える`
  - 直す前: `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*Ch33UndeliveredNotifierTest*'` → rc=1、30 本中 1 本落ち（Ch33UndeliveredNotifierTest.kt:663「音なしの置き換えも重ねた」）
  - 直した後: `--tests '*Ch33UndeliveredNotifierTest*' --tests '*Ch33LocationServiceTest*' --tests '*St50ContractNoticeTest*'` → BUILD SUCCESSFUL

### R28
- 変えたもの: `collector-android/config/detekt-baseline.xml` から `ReturnCount:SegmentStore.kt$SegmentStore$fun dropHead(` の 2 行を消した
- `scripts/quiet-run lint -- ./collector-android/gradlew -p collector-android detekt` → rc=0（BUILD SUCCESSFUL）

## settle（R35 の成果物の commit）

- 前の回で `scripts/verify-run 10.1` を先頭 `a9fdb80d3` で取り直していたが、evidence.jsonl の追記を commit していなかった（merge gate の「成果物に触れる commit が無い」）
- evidence.jsonl の `a9fdb80d3` の 5 行はすべて `status: PASS`（exit_code 0）。`:app:detekt :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest` は BUILD SUCCESSFUL in 2m 14s
- `2d02c5ca7` の回の FAIL（detekt の ArgumentListWrapping）は `a9fdb80d3` で直したもので、その後にコードの変更は無い（`git status` は evidence.jsonl だけ）
- 変えたもの: evidence.jsonl の追記を commit・code.md の R35 の処置の文に先頭の commit と結果を書いた
