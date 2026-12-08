# CH33 実装タスク — 携帯の未送信を期限では捨てず、端末の空きが本当に足りないときだけ捨てる

読む順: `docs/changes/CH33.md`（依頼の逐語・壊してはいけないもの・完了の判定）→ `deep.md`（Q1〜Q9）→ このファイル → `specs/device-collection/spec.md` → `specs/collection-coverage/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。gradle の検証は、試験を走らせた後に結果の XML の `<testcase ` の数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。
一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `// Scenario: <名前>` の印を置く。** `scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change で新しく印を置く Scenario は 47 本**（`python3 scripts/check_scenarios.py . ch33-outbox-keep-until-storage-low` の「担保の無い Scenario」と同じ 47 本）。全部このファイルのどこかの Task が名指しする。
  名前を変えずに ADDED・MODIFIED に移した Scenario（`生存信号は上限を超えても捨てられない`・`常駐の通知に未送信の日数が出る`・`上限で捨てると範囲と件数と理由の報告が積まれる`・`測定記録も保持の上限で捨てられ破棄として報告される`・
  `原本の欠けの報告は上限を超えても捨てられない`・`記録が未送信から破棄されると原本も欠けになる`・`原本の送り待ちは 90 日を過ぎても捨てない`・ST50 と ST56 の知らせ・送り先の保留の Scenario など）は、**名前を変えず印を残し**、確かめる中身を spec の今の文に合わせる
- **印を消す Scenario（正典から消える）は 15 本**: `端末に積んでから 90 日を超えた記録は捨てられる`・`90 日に届かない記録は捨てられない`・`2 GB を超えると積んだ順の古いものから捨てられる`・`到達できても断られ続ける未送信にも上限がかかる`・`出来事の時刻が古くても積んだばかりの記録は捨てられない`・`時計が先へ飛んでも 90 日の側では捨てない`・`再起動をまたぐ長い空白は 90 日に数えない`・`再起動をまたぐ 30 日以内の空白は 90 日に数える`・`再起動をまたいで時計が戻っても経過は減らない`・`上限の 7 日前に音の鳴る通知が出る`・`83 日を過ぎても同じ通知は鳴り直さない`・`送り切った後の次の長い圏外ではまた鳴る`・`契約の版で止まっている間の 7 日前の知らせは更新を促す`・`読めない 200 の答えが続いて止まっている間の 7 日前の知らせは網の確認を添える`・`契約の版で残した記録も 90 日を超えると捨てられ、破棄として報告される`。
  `ElapsedClockTest.kt` の時計の 4 本は `AgeClock` の試験として残してよい（印だけを消す。時計の扱いは Task 4 の常駐の通知の 4 本が spec で固定する）
- **本人の決定（下流は変えない）**: 90 日の期限では捨てない / 空きが本当に足りないときだけ古い順に捨てる / 届いていないことを早く・繰り返し知らせる / 破棄の報告（どの端末が・なぜ・1 時間ごとの件数）は残す（CH33 の依頼）。
  深掘りの答え: Q1〜Q9 は `deep.md`（Q1〜Q8 は推奨のまま。Q9 は第 2 回の本人の答えで、空き容量は 2 つの読み方の大きい方＝D1。仮ではない）。仮: D2〜D11・D14（反転条件は `design.md`）。仮の反転条件のうち spec を破るもの（D11 の「新しい記録を先に送る」）は人間に返す
- **値は `RetentionPolicy` にだけ置く**（D12）: 空きの下限の比率 0.02・近づいた線の倍率 2・届いていない判定 24 時間・時間帯 8 時〜21 時。90 日・2 GiB・83 日の値と、`LocationService.kt` の「あと N 日」の計算は消す
- **空き容量は差し替えられる口の後ろに置く**（`FixSource` と同じ形）。単体の試験は本物の端末の空きに依らない。本物の読み方は D1（2 つの読み方の大きい方。深掘り Q9 の本人の答えなので下流は変えない）と Task 1 の実測
- **サーバ（`crates/`）・`migrations/`・`web/`・PC の収集アプリ（`crates/collector-windows`）に触れない**（Q1 の推奨）。破棄の報告の送る形（`docs/collector-contract.md` の §破棄の報告の欄と値）を変えない。理由の値は `bytes` を使い、`DropReason.AGE` は消さない（D4（仮））
- **ログに位置の値・原文・空き容量の具体の値を出さない。** 出すのは件数・種別・理由の値だけ（製造準備 A-2）
- **新しい依存を足さない。** 通知は `NotificationManager`、空きは `StorageManager` / `StatFs`（Android の標準）
- **長いコマンドは `scripts/quiet-run`**（gradle・エミュレータ）。直している途中は `--tests '*<クラス>*'` に絞り、通ったら Task 10 の全体を走らせる
- **各 Task の終わりに単体の試験の置き場全体が組み立てられること**（gradle は試験の置き場を丸ごと組み立てるので、後の Task が中身を直す試験も、欄を消した Task のうちに参照を直す）

## Task 1: 空き容量の読み方をエミュレータで実測する（D1・D2（仮）。値を決める Task より前）

- [x] 1.1 `collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/Ch33StorageSpaceInstrumentedTest.kt` を足す（印なし。測るだけの試験）。
  アプリの `cacheDir` に 200 MB のファイルを書いた前後と、`filesDir` に 500 MB のファイルを書いた前後で、`StorageManager.getAllocatableBytes(getUuidForPath(filesDir))`・`StatFs(filesDir).availableBytes`・`StatFs(filesDir).totalBytes` を読み、
  値を `Log.i` に件数と同じ扱いで出す（試験の端末の値で、本人の値ではない）。確かめる: 500 MB を書くと 2 つの読み方の空きがどちらも 400 MB 以上減る / キャッシュを書いた前後で `getAllocatableBytes` が `availableBytes` より小さく出たかを記録する（小さく出ても試験は落とさない。D1 は大きい方を取る）/ 書いたファイルは試験の終わりに消す。
  結果を `premises.md` の「`StatFs.availableBytes` は OS が消せるキャッシュを空きに数えない」の行に写し、確かさを 4 にし、A が B より小さく出たかと、D1 の反転条件（大きい方が空きを示すのに書き込みが失敗する。当たれば人間に返す）に当たるかを `design.md` の D1 の下に 1 行で書く
  検証: `scripts/quiet-run emu -- env ONLY=dev.ashiato.collector.Ch33StorageSpaceInstrumentedTest tools/android-emulator.sh` rc=0 /
  `bash -c 'grep -E "getAllocatableBytes|availableBytes" openspec/changes/ch33-outbox-keep-until-storage-low/premises.md | grep -q "| 4 |"'` rc=0

## Task 2: 期限で捨てず、空きが足りないときだけ要る分を捨てる（D1・D2（仮）・D3（仮）・D12）

- [x] 2.1 空き容量の口（例 `StorageSpace`: 2 つの読み方の空き容量と全容量を返す。読めなかった読み方は null）と、その Android の実装（D1: `getAllocatableBytes` と `StatFs.availableBytes`）を足す。空き容量は 2 つの大きい方、片方が null なら読めた方、両方 null なら読めない回とする（D1・深掘り Q9）。`RetentionPolicy` を D12 の値に替える（`maxAgeMs`・`maxBytes`・`alertAgeMs` を消す）。
  `Retention.enforce` を、期限で捨てず、空き < 下限 かつ 未送信の記録のバイト ≥ 不足分 のときだけ `dropUntilBytes(未送信のバイト − 不足分)` で捨てる形にする（D3（仮））。空きが読めない回は捨てずに、ログに種別を 1 回だけ残す。
  捨てた理由は `DropReason.BYTES`（D4（仮））。`Retention` の頭の注記と `RetentionPolicy` の注記を新しい規則に書き直す。
  **消した欄を使う箇所を同じ Task で直す**（試験の置き場が組み立てられるように）: main の `LocationService.kt` の「あと N 日」の計算と `Retention.kt` の `RetentionNotifier` の 83 日の判定は消すだけにする（新しい知らせは Task 4・6 で足す）。
  test の `DropReportTest.kt`・`UnreadableLineTest.kt`・`OriginalLedgerTest.kt`（`原本の送り待ちは 90 日を過ぎても捨てない`・`記録が未送信から破棄されると原本も欠けになる`・`原本の欠けの報告は上限を超えても捨てられない` の試験）・`RetentionNotifierTest.kt`・`St50ContractNoticeTest.kt` の欄の参照は、空き容量の口と新しい欄に替える（中身の直しは Task 3・4・6・7）
  テスト（`RetentionTest.kt` を書き直す。空き容量の口は偽物）: `端末に積んでから 90 日を超えた記録も捨てられない`・`断られ続ける未送信も期限では捨てられない`・`空きが下限を切り未送信が不足分以上あると、不足分だけ捨てられる`・
  `空きが足りずに捨てるときは、出来事の時刻でなく積んだ順の古いものから捨てられる`（出来事の時刻と積んだ順が逆の材料で）・`写真が空きの大半を占めていても、未送信を捨てれば下限に戻るなら不足分だけ捨てる`・
  `未送信を全部捨てても空きが下限に戻らないときは 1 件も捨てない`・`空きが下限以上なら未送信が多くても捨てない`・`空き容量の 2 つの読み方が食い違うときは、大きい方で判定する`・`空き容量の片方の読み方だけ読めないときは、読めた方で判定する`・`空き容量を読めない回は 1 件も捨てない`・`空きの下限は端末の全容量に比例する`・
  `写真の原本は未送信のバイトに数えない`・`空きが足りずに捨てた記録は理由「容量の上限で捨てた」で報告される`・`生存信号は上限を超えても捨てられない`・`破棄の報告は上限を超えても捨てられない`・`破棄の範囲は別のソースの記録で閉じない`（今の印のまま、空きが足りずに捨てる形に直す）。
  `St50SenderTest.kt` の `契約の版で残した記録も 90 日を超えると捨てられ、破棄として報告される` の試験を、`契約の版で残した記録も期限では捨てられない` と `契約の版で残した記録も、空きが足りないときは捨てられ破棄として報告される` の 2 本に替える。
  `LocationServiceTest.kt` の `到達できても断られ続ける未送信にも上限がかかる` の印と試験を消す（期限で捨てないことは RetentionTest が持つ）。消える印のうち `RetentionTest.kt` の 5 本も消す
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*RetentionTest*" --tests "*St50SenderTest*" --tests "*LocationServiceTest*" && test "$(grep -c "<testcase " collector-android/app/build/test-results/testDebugUnitTest/TEST-dev.ashiato.collector.RetentionTest.xml)" -ge 18 && test "$(grep -c "<testcase " collector-android/app/build/test-results/testDebugUnitTest/TEST-dev.ashiato.collector.St50SenderTest.xml)" -ge 23'` rc=0 /
  `bash -c '! grep -rnE "maxAgeMs|alertAgeMs" collector-android/app/src && ! grep -rnE "90 \* AgeClock" collector-android/app/src/main'` rc=0（試験は 90 日を超えて時計を進めてよい）
  絞った検証: `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*RetentionTest*"` rc=0

## Task 3: 破棄の報告の理由と、言い直した Scenario（MODIFIED）

- [x] 3.1 破棄の報告・読めない行・時計のずれの測定記録の試験を、空きが足りずに捨てる形に直す（送る形は変えない）。
  テスト（今の印のまま中身を直す）: `DropReportTest.kt` の `上限で捨てると範囲と件数と理由の報告が積まれる`（理由 `bytes`）・`理由が違う破棄は別の報告になる`（空きで捨てた `bytes` と置き場に書けなかった `write_failed` の 2 本）、
  `UnreadableLineTest.kt` の `退避した行は上限を超えても消されない`、`LocationServiceClockTest.kt` の `測定記録も保持の上限で捨てられ破棄として報告される`。
  新しい印: `更新の前に積んだ理由 age の破棄の報告は、更新の後もそのまま送られる`（`DropReportSendTest.kt`。D4（仮）・D13）
  90 日の経過で破棄を作っている試験を、空きが足りずに捨てる形で破棄を作るように直す: `LocationServiceTest.kt` の `送信の契機で 90 日を超えた記録を捨て、破棄の報告を drops へ送る`（印なし）と
  `本番の配線で断られた破棄の報告も未送信に残る`（印 `断られた破棄の報告も未送信から取り除かれない`）、`LocationServiceClockTest.kt` の `破棄の報告の受け口の応答の日付を次の測定が使う`（印なし）
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*DropReport*" --tests "*UnreadableLineTest*" --tests "*LocationServiceClockTest*" --tests "*LocationServiceTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*DropReport*.xml | grep -c "<testcase ")" -ge 25'` rc=0 /
  `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*DropReportContractTest*"'` rc=0（送る形が契約の文書のまま）

## Task 4: 最後に届いた時と「サーバに届いていません」の知らせ（D5（仮）・D7（仮）・D8（仮））

- [x] 4.1 `Drainer` の記録の送信が 200 で 1 件以上を取り除いたときに、`AgeClock` の経過を小さなファイルに書く（D5（仮））。
  知らせを決める部品（例 `UndeliveredNotifier`。`RetentionNotifier` を置き換えるか分けるかは下流が決める）を足し、spec「サーバに届いていないことを、1 日を過ぎたら毎日知らせる」のとおりに、
  「サーバに届いていません（N 日・未送信 M 件）」と「サーバが受け取らない記録が N 件あります」を出し分ける。「受け取らない記録」は S-01 が 1 件ごとの結果で受理しなかった記録だけを数える（今の「飛ばす」扱いの記録。D5（仮））。
  時間帯と 1 日 1 回は地方時（D7（仮）。地方時と今の時刻は差し替えられる口から読む）、出した日付と最後に届いた時はファイルに持つ（再起動をまたぐ）。ST50 の更新を待っている状態・ST56 の断られている状態・届かない状態のどれかが続いている間は出さず、出ていれば消す（D8（仮）。それぞれの今の状態を読む口を渡す）。
  通知の許可が無い・通知チャネルが切られているときは出したことにしない。常駐の通知の「未送信 N 日」は今のまま
  テスト（新しいファイル `Ch33UndeliveredNotifierTest.kt`。Robolectric の本物の `NotificationManager`）: `届いていない時間が 24 時間を超えると「サーバに届いていません」が音つきで出る`・`長く届いていなくても、積んでから 24 時間までの記録だけなら鳴らない`・
  `一度も届いていない端末は最も古い未送信を積んだ時から数える`・`届かないあいだは 1 日に 1 回だけ出る`・`毎日出し直しても通知の欄には 1 通だけが残る`・`閉じても次の日にまた出る`・`夜に 24 時間を超えたら次の朝 8 時に出る`・
  `21 時を過ぎて 24 時間を超えたら次の朝に回る`・`届けば知らせが消える`・`最後に届いた時は再起動をまたいで持つ`・`時計が先へ飛んでも「サーバに届いていません」は出ない`・`断られ続ける記録は別の文言で件数を出す`・
  `溜まりを送り切る途中では「サーバが受け取らない記録」を出さない`・`原因を名指す知らせが出ている間は「サーバに届いていません」を出さない`・`通知の許可が無い間は出したことにしない`。
  `RetentionNotifierTest.kt` の `常駐の通知に未送信の日数が出る`・`1 日に満たない未送信では日数が出ない`・`生存信号だけが古くても鳴らない`（「サーバに届いていません」も出ないことを見る）を残し、
  常駐の通知の日数の 4 本 `時計が先へ飛んでも常駐の通知の日数は増えない`・`再起動をまたぐ 30 日を超える空白は常駐の通知の日数に数えない`・`再起動をまたぐ 30 日以内の空白は常駐の通知の日数に数える`・`再起動をまたいで時計が戻っても常駐の通知の日数は減らない` を足す。
  消える印のうち `RetentionNotifierTest.kt` の 3 本と `ElapsedClockTest.kt` の 4 本を消す
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch33UndeliveredNotifierTest*" --tests "*RetentionNotifierTest*" --tests "*ElapsedClockTest*" && test "$(grep -c "<testcase " collector-android/app/build/test-results/testDebugUnitTest/TEST-dev.ashiato.collector.Ch33UndeliveredNotifierTest.xml)" -ge 15 && test "$(grep -c "<testcase " collector-android/app/build/test-results/testDebugUnitTest/TEST-dev.ashiato.collector.RetentionNotifierTest.xml)" -ge 11'` rc=0
  絞った検証: `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch33UndeliveredNotifierTest*"` rc=0

## Task 5: 空きの知らせと捨てた知らせ（D9（仮））

- [ ] 5.1 空きが下限の 2 倍を下回り未送信の記録があるときに 1 回出す知らせと、捨てた件数を地方時の 1 日ごとに合計して出す知らせを足す（D9（仮）。出したことはファイルに記録する。時間帯は Task 4 と同じ口）。
  `Retention.enforce` が捨てた件数を知らせへ渡す（置き場から消えた後）。通知の許可が無い・通知チャネルが切られているときは出したことにしない
  テスト（新しいファイル `Ch33StorageNoticeTest.kt`）: `空きが下限の 2 倍を下回ると 1 回知らせる`・`空きが戻った後にまた近づくと再び知らせる`・`未送信の記録が無ければ空きが近づいても知らせない`・`空きが足りずに捨てると件数を知らせる`・
  `同じ日に続けて捨てると件数が合計される`・`同じ日に続けて捨てても音は最初の 1 回だけ鳴る`・`夜に捨てた件数は次の朝に知らせる`・`通知の許可が無い間は空きの知らせを出したことにしない`
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch33StorageNoticeTest*" && test "$(grep -c "<testcase " collector-android/app/build/test-results/testDebugUnitTest/TEST-dev.ashiato.collector.Ch33StorageNoticeTest.xml)" -ge 8'` rc=0

## Task 6: 通知チャネル・組み立て・前の版からの移り方（D6（仮）・D13）と、契約の版の知らせの直し

- [ ] 6.1 `LocationService.kt` の知らせの出し先を、新しい通知チャネル「サーバに届いていない記録」（`IMPORTANCE_DEFAULT`）1 つと通知の番号 3 つにする（D6（仮））。起動時に前の `retention` の通知チャネルと 83 日の知らせを出したことを記録したファイルを消す（D13）。
  「あと N 日で古いものから捨てます」の文と計算を消す。Task 4・5 の部品を組み立てに繋ぐ（送信の契機ごとに、送る前に保持の処理をする今の `maintenance` の場所）。`ContractNotifier` の 7 日前の知らせに添えていた文の口を消す
  テスト: `St50ContractNoticeTest.kt` の消える印 2 本と試験を消し、`更新を待っている間は「サーバに届いていません」を出さない` を足す。
  `更新すると前の版の「上限が近い」知らせの通知チャネルが無くなる`（`LocationServiceTest.kt` か新しいファイル。通知チャネルの重要度が `IMPORTANCE_DEFAULT` であることも見る）を足す。起動すると 83 日の知らせのファイルが無くなる試験を 1 本（印なし）
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*St50ContractNoticeTest*" --tests "*St56SetupNotifierTest*" --tests "*LocationServiceTest*" && test "$(grep -c "<testcase " collector-android/app/build/test-results/testDebugUnitTest/TEST-dev.ashiato.collector.St50ContractNoticeTest.xml)" -ge 15 && grep -rq "Scenario: 更新すると前の版の「上限が近い」知らせの通知チャネルが無くなる" collector-android/app/src/test'` rc=0 /
  `bash -c '! grep -rnE "あと .* 日で古いものから捨てます|RETENTION_CHANNEL" collector-android/app/src/main'` rc=0

## Task 7: 記録が未送信に残っている間は原本の送り待ちを打ち切らない（D10（仮））

- [ ] 7.1 `OriginalUploader` の `409 record_missing` で、その巡で 1 度だけ未送信の記録を流し読みして写真の記録の内容ハッシュの集合を作り（全件をメモリに載せない。`Outbox` の今の読み方）、
  原本の内容ハッシュが集合にあれば `missingSince` を消して試し直す。無ければ今のとおり最初の 409 から 7 日を数える（D10（仮））。`ORIGINAL` の注記（`RECORD_MISSING_GIVE_UP`）を新しい規則に書き直す
  テスト（`OriginalUploaderTest.kt`）: `記録が 10 日未送信に残った写真の原本は、記録が届いた後に送られる`・`記録が届いた後に 409 が続く原本は今のとおり欠けになる`。
  `OriginalLedgerTest.kt` の `原本の送り待ちは 90 日を過ぎても捨てない`・`原本の欠けの報告は上限を超えても捨てられない`・`記録が未送信から破棄されると原本も欠けになる` を、空きが足りずに捨てる形に直す（印のまま）
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*OriginalUploaderTest*" --tests "*OriginalLedgerTest*" && test "$(grep -c "<testcase " collector-android/app/build/test-results/testDebugUnitTest/TEST-dev.ashiato.collector.OriginalUploaderTest.xml)" -ge 32'` rc=0

## Task 8: 文書と要件の置き換えの 1 行（D14（仮））

- [ ] 8.1 `docs/collector-contract.md` を直す: 原本の受け口の `409` の表（612 行。「最初の `409` から 7 日続いたら」→ 記録が端末の未送信に無いまま最初の `409` から 7 日続いたら）、
  原本の欠けの理由の表の `record_dropped`（「90 日・2 GB の上限で捨てられた」→ 端末の空きが足りずに捨てられた）と `record_missing`（「記録が 7 日届かなかった」→ 記録が端末の未送信に無いまま 7 日届かなかった）、
  原本の欠けの報告を「90 日・2 GB の上限で捨てない」→ 空きが足りないときの破棄で捨てない、破棄の報告の理由の表の `age`（CH33 より前の版の収集アプリだけが送る）と `bytes`（容量の上限で捨てた。CH33 より前は 2 GB）。受け付ける値と欄は変えない。
  `docs/network.md` 43 行の「90 日・2 GB を越えた分は捨てる」を「端末の空きが足りなくなれば古い分から捨てる」に直す
  検証: `bash -c 'f=docs/collector-contract.md; ! grep -nE "90 日・2 GB|記録が 7 日届かなかった|（2 GB）|積んでから 90 日）|最初の .409. から 7 日続いたら原本" "$f" && grep -q "容量の上限で捨てた" "$f" && grep -qE "\`age\`.*CH33" "$f" && ! grep -n "90 日・2 GB" docs/network.md'` rc=0
- [ ] 8.2 `docs/requirements.md` の FR-8・FR-9・NFR-7・FR-125 の箇条（`- **FR-8**: …` の行）の直前に、前後を空行で挟んで字下げしない 1 行「→ CH33（2026-12-05）で <ID> の保持の上限（90 日・2 GB）と 7 日前の知らせは `openspec/specs/device-collection/spec.md` に置き換え。以後は spec を正とする。」を足す（★ は付けない。D14（仮））。
  要件の本文と Story の逐語は変わらない（`scripts/reqparse.py` は箇条の外の行を読まない）
  検証: `bash -c 'test "$(grep -c "^→ CH33（2026-12-05）で" docs/requirements.md)" -eq 4 && python3 scripts/check_chain.py .'` rc=0

## Task 9: 180 日ぶんの溜まりで新しい記録が 1 時間以内に届くかを測る（D11（仮））

- [ ] 9.1 `collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/Ch33LargeBacklogInstrumentedTest.kt` を足す（印なし。測るだけ）。`RetentionInstrumentedTest` の 90 日ぶんの試験と同じ形で、位置の記録 259,200 件（180 日ぶん）を未送信に置き、
  送り始めた直後に生まれた記録が届くまでの時間を測り、1 時間未満を確かめる。結果を `premises.md` の「溜まりが 90 日分（129,600 件・約 94 MB）を超えても、新しい記録は 1 時間以内に届く」の行に写して確かさを 4 にする。
  1 時間を超えたら試験を落とし、D11（仮）の反転条件として人間に返す（spec を破るので下流で直さない）
  検証: `scripts/quiet-run emu -- env ONLY=dev.ashiato.collector.Ch33LargeBacklogInstrumentedTest tools/android-emulator.sh` rc=0 /
  `bash -c 'grep -F "溜まりが 90 日分" openspec/changes/ch33-outbox-keep-until-storage-low/premises.md | grep -q "| 4 |"'` rc=0

## Task 10: 全体と壊してはいけないもの

- [ ] 10.1 全体を走らせる。新しい印 47 本がそろうことを `check_scenarios.py` で、消える印 15 本が `collector-android` に残っていないことを grep で見る（`check_scenarios.py` は spec に無い名前の印を warn にしか出さない）
  検証: `python3 scripts/check_scenarios.py . ch33-outbox-keep-until-storage-low` rc=0 /
  `bash -c '! grep -rnE "Scenario: (端末に積んでから 90 日を超えた記録は捨てられる|90 日に届かない記録は捨てられない|2 GB を超えると積んだ順の古いものから捨てられる|到達できても断られ続ける未送信にも上限がかかる|出来事の時刻が古くても積んだばかりの記録は捨てられない|時計が先へ飛んでも 90 日の側では捨てない|再起動をまたぐ長い空白は 90 日に数えない|再起動をまたぐ 30 日以内の空白は 90 日に数える|再起動をまたいで時計が戻っても経過は減らない|上限の 7 日前に音の鳴る通知が出る|83 日を過ぎても同じ通知は鳴り直さない|送り切った後の次の長い圏外ではまた鳴る|契約の版で止まっている間の 7 日前の知らせは更新を促す|読めない 200 の答えが続いて止まっている間の 7 日前の知らせは網の確認を添える|契約の版で残した記録も 90 日を超えると捨てられ、破棄として報告される)$" collector-android/app/src'` rc=0 /
  `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android detekt :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest` rc=0 /
  `bash -c '! git diff --name-only "$(git merge-base HEAD origin/main)" -- crates migrations web | grep -q .'` rc=0（サーバ・移行・画面に差分が無い）/
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run drops -- cargo test -p ashiato-server drops && test "$(cargo test -p ashiato-server drops -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` rc=0（サーバの破棄の受け口の試験が今のまま通る）
- [ ] 10.2 エミュレータで保持の計測テストを走らせる（1 時間の圏外・90 日ぶんの溜まり・1.9 GB で起動。期限で捨てない形でも今のまま通ること）
  検証: `scripts/quiet-run emu -- env ONLY=dev.ashiato.collector.RetentionInstrumentedTest tools/android-emulator.sh` rc=0

## 人間の確認待ち

**機械で確かめられないのは、本人の携帯の通知の設定で知らせが本当に出て鳴るかだけ**（Q3 の推奨）。期限で捨てないこと・空きの規則・知らせの出し分けは Task 2〜7 の試験が持つ（経過の時計を差し替えて 120 日を確かめる）。

- [ ] 11.1 この change を含む組み立ての携帯の収集アプリを本人の携帯に入れる。サーバの PC のサービスを止めるか、携帯を送り先に届かない状態にして（設定を変えずに）、
  25 時間後の 8〜21 時に「サーバに届いていません」の知らせが音つきで出ること、それを閉じて、次の日の 8 時以降にまた出ることを見る。戻した後、次の送信の契機で知らせが消えることを見る
  > 物理: device —— 本人の携帯の通知の設定（通知の種類ごとの音・おやすみモード）と、本物の端末で知らせが出るかは、エミュレータでは再現できない
- 確認バッチ（`/verify`）の手順書が、この change について「触ってみて違和感は無かったか」を 1 問だけ聞く（見るもの: 「サーバに届いていません」の文言・出る時刻・音）
