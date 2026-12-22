# CH53 実装タスク — メッセージの文字（Discord・LINE・X）を記録として取り込む

読む順: `deep.md`（Q1・Q2。2026-12-23 本人の答え）→ このファイル → `specs/*/spec.md` → `design.md` → `premises.md` → `docs/changes/CH53.md` → `CLAUDE.md`。

検証は各項目に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `.env` の接続先が前提（`docs/testing.md`）。
Windows の実行時テスト（`tests/runtime_windows.rs`）は CI の `collector-windows-runtime` か、手元の Windows（`docs/testing.md` §5）で走る。

## Global Constraints

- **テストには `// Scenario: <名前>` の印を置く**（bash は `echo "== Scenario: …"`）。名前は spec の `#### Scenario:` と一字一句合わせる。MODIFIED に元からある Scenario の名前と印を変えない
- **対象の外の通知を残さない。** 記録・未送信・生存信号・ログ・件数のどこにも。実物を調べるときも、欄の名前・有無・長さ・件数だけを出し、題名と本文を出力・保存・commit しない
- **発言の文字をログ・エラー・`Debug` 出力に出さない**（design D20）
- **読むたびに変わる値を原文に入れない**（design D4・D5）
- 試験の材料は架空の文だけを使う
- **送信契約の版・生存信号の最上位の欄を変えない。** 移行は 1 対だけ
- **新しい crate を足さない**（`windows` crate の機能を足すだけ）
- 壊してはいけないものは `docs/changes/CH53.md`
- 試験の接頭辞: サーバ・PC `ch53_`、携帯 `Ch53`。長いコマンドは `scripts/quiet-run`

## Task 1: 前提を実物で確かめる（premises.md の P1・P2・P4・P10・P11）

**ほかの Task より先に終える。** 結果は `premises.md` の表に書く。

- [ ] 1.1 `crates/collector-windows/examples/ch53_probe.rs` を書く: 許可の状態・通知の件数・差出人（対象のアプリと既知のブラウザだけ名前を出し、ほかは「その他」）・欄の数と長さ・Discord の題名がチャンネルの形に合うか・ブラウザの通知に差出人の欄があるか、だけを出す。対象のアプリごとの件数が 20 を超えるかも見る（P10）。最後に `ch53_probe: ほかのアプリの通知 <N> 件` の 1 行を出す。Scenario の印はこのファイルに置く。題名と本文は出さない。
  検証: `scripts/quiet-run clippywin -- cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
- [ ] 1.2 本人の PC で 1.1 の実行ファイルを走らせ、結果を `premises.md` に書く。**ほかのアプリの通知が 1 件以上返ること**を確かめる。空しか返らなければここで止め、本人への問いにする（design D8）。
  Scenario: `PC の収集アプリの実行ファイルから、ほかのアプリの通知を読める`
  検証: `grep -Eq "ch53_probe: ほかのアプリの通知 [1-9][0-9]* 件" openspec/changes/ch53-chat-message-text/premises.md` rc=0
- [ ] 1.3 携帯の実物は、端末がつながっていれば `adb shell dumpsys notification` の欄の名前・型・長さだけを見る（出力を保存しない）。同じ会話に 2 件目が来た前後で、会話の名前と発言者の欄の値が「同じ／違う」か、shortcut id があるかも見る。つながらなければ「未確認」と書き、人間の確認待ちの項目で見る。design D3・D4 と違えば、design を直してから先へ進む。
  検証: `grep -q "ch53-android" openspec/changes/ch53-chat-message-text/premises.md` rc=0（結果か「未確認」の行に `ch53-android` の印を付ける）

## Task 2: サーバ — 種類と論理ソースを足す（design D1・D2・D15・D16・D18）

- [ ] 2.1 移行 1 対 `migrations/<YYYYMMDDHHMM>_message_sources.sql` と `.down.sql`、`migrations/ORDER` の末尾へ 1 行。
  検証: `tools/check-migrations.sh` rc=0
  検証: `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0
- [ ] 2.2 `export/excluded.rs`・`coverage.rs`・`outage.rs` の一覧に足し、数を固定している試験（`st38_registry_tests.rs`・`st38_export_tests.rs`・`st38_approve_tests.rs`・`outage.rs` の `st14_inputs_nonobs_registry`）を 18 種類・29 本に直す。`approvals.rs` の「種類は 17 個」の注記も直す。印の名前を新しい Scenario に合わせる。
  Scenario: `移行の後、本体の種類が会話を含めて名前と表示名で並ぶ` / `会話の種類が足された後も、2 つの AI の会話は承認していない状態で始まる`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_ && test "$(cargo test -p ashiato-server st38_ -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` rc=0
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch53_registry_ && test "$(cargo test -p ashiato-server ch53_registry_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0
- [ ] 2.3 途切れと格子の試験 `ch53_coverage_`。
  Scenario: `メッセージが何日も来なくても、読めていれば途切れにならない` / `通知を読めない状態が続くと、メッセージのソースは途切れになる` / `メッセージの取りこぼした可能性のある期間と除外の件数は、生きていた時刻に数えない` / `メッセージの取りこぼした可能性のある期間が重なるだけの日は、動いていた・記録なしになる`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch53_coverage_ && test "$(cargo test -p ashiato-server ch53_coverage_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0

## Task 3: サーバ — 格納と衛星の読み出し（design D1・D5・D16）

- [ ] 3.1 `crates/server/src/ch53_message_tests.rs`: 取り込み口への格納と、同じ記録の再送。`ch53_ingest_`。
  Scenario: `携帯のメッセージの記録は外部サービスの識別子が無くても格納される` / `PC のメッセージの記録は外部サービスの識別子が無くても格納される`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch53_ingest_ && test "$(cargo test -p ashiato-server ch53_ingest_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0
- [ ] 3.2 承認と「出さない」の印。`ch53_export_`。
  Scenario: `会話を承認していない AI にはメッセージが渡らない` / `会話を承認した衛星は、携帯と PC のメッセージを読める` / `「出さない」の印を付けたメッセージは、会話を承認した衛星にも渡らない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch53_export_ && test "$(cargo test -p ashiato-server ch53_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0
- [ ] 3.3 消した滞在の時間。`ch53_erased_`。
  Scenario: `消した滞在の時間のメッセージは、座標の無い本文を渡す` / `消した滞在の時間のメッセージは、地図の URL を含む本文を渡さない` / `消した滞在の時間の前のメッセージは、次の発言が後でも巻き込まれない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch53_erased_ && test "$(cargo test -p ashiato-server ch53_erased_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0

## Task 4: 画面 — 会話の承認の注記（design D1）

- [ ] 4.1 `messages.ts` と `SatelliteApprovals.tsx` に注記を足し、`web/e2e/ch53-conversation-approval.spec.ts` を書く。`web/e2e/st38-approvals.spec.ts` の種類の並び（2 か所）に「会話」を足し、18 種類で大きさと幅の試験を通す。
  Scenario: `会話の種類を開くと、含まれる記録の説明が出る` / `会話の承認の確認にも、含まれる記録の説明が出る` / `ほかの種類の承認の確認に会話の説明は出ない`
  検証: `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch53-conversation-approval.spec.ts 2>&1 | tee "$TMPDIR/ch53-et.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/ch53-et.log" | tail -1 | cut -d" " -f1)" -ge 3'` rc=0
  検証: `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/st38-approvals.spec.ts 2>&1 | tee "$TMPDIR/ch53-st38.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/ch53-st38.log" | tail -1 | cut -d" " -f1)" -ge 1'` rc=0
  検証: `bash -o pipefail -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/SatelliteApprovals.test.tsx 2>&1 | tee "$TMPDIR/ch53-vt.log" && grep -Eq "Tests +[1-9][0-9]* passed" "$TMPDIR/ch53-vt.log"'` rc=0

## Task 5: PC — 通知から記録を作る（OS を呼ばない部分。design D3〜D7・D20）

`crates/collector-windows/src/messages/`（新規）。入力は「差出人・サイト・受け取った時刻・文字の欄」の素の値。

- [ ] 5.1 対象の判定・題名の分解・印・記録の形。`ch53_msg_`。
  Scenario: `PC で Discord のチャンネルの通知が、発言者と会話の名前と本文に分かれて残る` / `PC で題名から発言者を分けられない通知は、題名のまま残る` / `PC の記録の時刻は、通知を受け取った時刻であることが分かる` / `PC で差出人が X と分かるブラウザの通知は保存される` / `PC で対象のサイトの下位ドメインの通知は保存される` / `PC で対象のサイトに似た名前のサイトの通知は残らない` / `PC の記録に画像は入らない` / `PC で差出人のサイトが分からないブラウザの通知は残らない` / `PC で Discord のチャンネルの通知の印は「メッセージ」` / `PC で形の分からない通知は「分からない」の印で残る`
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch53_msg_ && test "$(cargo test -p ashiato-collector-windows --lib ch53_msg_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0
- [ ] 5.2 控えと何件目か。控えを消して読み直した原文が前と 1 バイトも違わないことと、見本 `tools/fixtures/ch53-pc-message-records.json` と同じ記録になることも見る。`ch53_seen_`。
  Scenario: `PC で残っている通知を読み続けても増えない` / `PC で受け取った時刻の違う同じ文の通知は 2 件残る` / `PC で全部の欄が同じ通知が 2 件あれば 2 件残る` / `PC で通知が消えても、保存した記録は残る`
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch53_seen_ && test "$(cargo test -p ashiato-collector-windows --lib ch53_seen_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0

## Task 6: PC — 除外を通知に当てる（design D10）

- [ ] 6.1 `exclusion.rs` に通知の当て方を足す。窓と履歴の当て方は変えない。`ch53_excl_`。
  Scenario: `PC で題名の登録に当たる通知は本文を残さない` / `PC で本文にだけ登録の語がある通知は除外されない` / `PC でアプリのプロセス名の登録に当たる通知は残らない` / `PC でブラウザを除外すると、そのブラウザの X の通知も残らない` / `PC で実行ファイルのパスの登録は、ファイルの名前で通知に当たる` / `PC でブラウザとプロファイルの組の登録は通知に当たらない` / `PC で実行ファイルの名前が分からないブラウザの通知は、関係の無い登録があっても保存される` / `PC で URL の登録は差出人のサイトに当たる` / `PC で除外した通知の件数が残る` / `PC で除外の記録は時刻と件数だけを持つ` / `PC で除外の登録を外すと、残っている通知が保存される` / `PC で除外の登録を足しても、保存済みの記録は残る`
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch53_excl_ && test "$(cargo test -p ashiato-collector-windows --lib ch53_excl_ -- --list 2>/dev/null | grep -c ": test$")" -ge 12'` rc=0

## Task 7: PC — 読み手のスレッド・生存信号・取りこぼした期間（design D8・D9（仮）・D11・D14）

- [ ] 7.1 読み手を差し替えられる形にして `runtime.rs` に組み込む。`ch53_run_`。
  Scenario: `PC の収集アプリを起こした時に残っていた通知も保存される` / `PC で通知の読み取りに時間がかかっても、ウィンドウの記録は止まらない` / `PC で通知の読み取りに失敗しても、ログに発言は出ない`
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch53_run_ && test "$(cargo test -p ashiato-collector-windows --lib ch53_run_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0
  検証: `scripts/quiet-run clippywin -- cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
- [ ] 7.2 生存信号（6 時間ごとに送ることも時計を差し替えて見る）。`ch53_hb_`。
  Scenario: `PC で通知の読み取りが許されていないことが生存信号に載る` / `PC で許可があるのに一覧が空のままなら、取得できないとして報告される` / `PC で通知が 1 件も無くても、自分の通知が見えれば取得できる状態である` / `PC で対象の外の通知だけがあれば、確かめの通知を出さずに取得できる状態になる` / `PC で通知の読み取りが失敗していることが生存信号に載る` / `PC で除外の登録が壊れている間は通知を保存しない` / `PC で除外の登録が壊れていることが生存信号に載る` / `PC で対象の外のアプリの通知はどこにも残らない` / `PC で通知を読めなくてもウィンドウの記録は続く`
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch53_hb_ && test "$(cargo test -p ashiato-collector-windows --lib ch53_hb_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` rc=0
- [ ] 7.3 取りこぼした可能性のある期間。`ch53_gap_`。
  Scenario: `PC を止めていた期間が 1 件残る` / `PC で 5 分以内の再起動では期間を残さない` / `PC で通知が上限まで溜まっていた期間が残る` / `PC で止まっていた間に上限まで溜まっていたら、期間は 1 件だけ残る` / `PC で対象の外のアプリの通知が溜まっていても、期間を残さない` / `PC で初めて読んだときは期間を残さない`
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch53_gap_ && test "$(cargo test -p ashiato-collector-windows --lib ch53_gap_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0
- [ ] 7.4 本物の Windows の試験 `ch53_rt_`（自分の通知を出して一覧に見える・消した後に残らない）と、手元の Windows での CPU の増分の実測。実測は `premises.md` に `ch53-cpu` の印の行で書き、1 コアの 1% を超えたら D9 の間隔を延ばす。許可の無い CI では、試験は許可の状態を確かめて `notification-access` の報告を見る（黙って飛ばさない）。
  Scenario: `PC で確かめに出した通知は残らない`
  検証: `bash -c 'grep -q "fn ch53_rt_" crates/collector-windows/tests/runtime_windows.rs && grep -q "ch53-cpu" openspec/changes/ch53-chat-message-text/premises.md'` rc=0（実行は CI の `collector-windows-runtime`）

## Task 8: 携帯 — 通知から記録を作る（OS とのつながりを含まない部分。design D3〜D7・D14・D20）

- [ ] 8.1 `MessageRecord.kt`・`MessageTargets.kt` と `Ch53MessageRecordTest`。
  Scenario: `携帯で会話の形の通知の発言が、発言者と会話の名前と本文に分かれて残る` / `携帯で 1 つの通知に入った 3 件の発言は 3 件の記録になる` / `携帯で会話の形でない通知は、文字の欄を全部持つ 1 件になる` / `携帯で通知から返信した自分の発言には自分の印が付く` / `携帯の記録に画像の中身は入らない` / `携帯で本文に対象のサイトの名前があるだけのブラウザの通知は残らない` / `携帯で差出人が X と分かるブラウザの通知は保存される` / `携帯で対象のサイトに似た名前のサイトの通知は残らない` / `携帯で会話の形の通知の発言の印は「メッセージ」` / `携帯で着信の通知も「違う」の印で残る` / `携帯で決められない通知は「分からない」の印で残る`
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch53MessageRecord*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch53MessageRecord*.xml | grep -c "<testcase ")" -ge 11'` rc=0
- [ ] 8.2 `MessageLedger.kt`（控え・何件目か・取りこぼした期間）と `Ch53MessageLedgerTest`。「サーバの件数」を言う Scenario は、ここでは控えを消して読み直した原文と時刻が 1 バイトも違わないことを見る。作った記録を固定の見本 `tools/fixtures/ch53-message-records.json`（架空の文。携帯の分）と突き合わせる試験も置く。
  Scenario: `携帯で通話中の常駐の通知が出し直されても増えない` / `携帯でまとめの通知が出し直されても増えない` / `携帯で残っている通知を全部読み直しても増えない` / `携帯で会話の名前が変わっても、前の発言は増えない` / `携帯で通知が発言を足して出し直されると、足された発言だけが増える` / `携帯で同じ時刻の同じ文の連投は件数のまま残る` / `携帯で取り消された発言の記録は残る` / `携帯で編集された発言は別の記録になる` / `携帯で読めなかった期間が 1 件残る` / `携帯で 5 分以内の途切れでは期間を残さない` / `携帯で一覧があふれた会話の期間が残る` / `携帯で初めて許可したときは期間を残さない` / `携帯の取りこぼした可能性のある期間の記録は会話の中身を持たない`
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch53MessageLedger*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch53MessageLedger*.xml | grep -c "<testcase ")" -ge 13'` rc=0

## Task 9: 携帯 — 受信の部品・一時の置き場・生存信号（design D11・D12）

- [ ] 9.1 `MessageListenerService.kt`（`AndroidManifest.xml` に宣言）・`MessageHandoff.kt`・ソースの追加と `Ch53MessageServiceTest`。
  Scenario: `携帯で読み始めた時に残っていた通知も保存される` / `携帯で対象の外のアプリの通知はどこにも残らない` / `携帯で読み取りに失敗しても、ログに発言は出ない` / `携帯で収集のサービスが止まっている間の通知も失われない` / `携帯の通知へのアクセスが無いことが生存信号に載る` / `携帯で許可があるのに通知が渡されない状態は、許可が無い状態と区別される` / `携帯はつながりが切れるとつなぎ直しを求める` / `携帯でメッセージが 0 件でも、読めていれば取得できる状態のまま`
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch53MessageService*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch53MessageService*.xml | grep -c "<testcase ")" -ge 8'` rc=0

## Task 10: 携帯 — 許可の案内（design D13）

- [ ] 10.1 `MainActivity`・常駐の通知と `Ch53NotificationAccessTest`。
  Scenario: `更新で入った本人にも、開いたときに 1 度だけ説明が出る` / `説明には許可のスイッチが押せないときの手順が出る` / `2 度目に開いたときは通知へのアクセスの説明は自動で出ない` / `答える前に画面が作り直されたら、通知へのアクセスの説明がもう一度出る` / `ほかの案内が出ている間は、通知へのアクセスの説明を重ねない` / `常駐の通知から開いた説明は、答えるまで閉じない` / `利用状況へのアクセスを求めた起動では、通知へのアクセスの説明を重ねない` / `許可が無い間は常駐の通知に「メッセージの保存を許可」が出る` / `許可すると常駐の通知の操作が外れる` / `通知へのアクセスを断っても位置とアプリ利用は集まる`
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch53NotificationAccess*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch53NotificationAccess*.xml | grep -c "<testcase ")" -ge 10'` rc=0

## Task 11: 携帯 — エミュレータで本物の通知を通す

- [ ] 11.1 `Ch53MessageInstrumentedTest`: `cmd notification allow_listener` で許可し、試験用の対象の一覧（試験のパッケージを足せる形）で本物の `MessagingStyle` の通知を受け、一時の置き場に発言ごとの記録があることを見る。既存の計測テストの全体も通す。
  検証: `scripts/quiet-run emu -- tools/android-emulator.sh` rc=0
  絞った検証: `scripts/quiet-run emu -- env ONLY=dev.ashiato.collector.Ch53MessageInstrumentedTest tools/android-emulator.sh`

## Task 12: 縦串・文書・全体の検査

- [ ] 12.1 `tools/smoke.d/<YYYYMMDDHHMM>_ch53-messages.sh`: 8.2 の見本（携帯の分）と、`ch53_seen_`・`ch53_excl_` が同じやり方で突き合わせる見本 `tools/fixtures/ch53-pc-message-records.json`（PC の分）を、本物のサーバに 2 回ずつ送り、件数が増えないことを見る。収集アプリの側は単体の試験が見本と同じ原文を作ることを、サーバの側はこの台本が見る（縦串で gradle は走らせない）。
  Scenario: `携帯の収集アプリを再起動して読み直しても増えない` / `携帯で読んだ発言の控えが失われても、格納される記録は増えない` / `PC の収集アプリを再起動して読み直しても増えない` / `PC で読んだ通知の控えが失われても、格納される記録は増えない` / `PC で除外した通知を読み直しても件数は増えない`
  検証: `scripts/quiet-run smoke -- tools/smoke.sh` rc=0
- [ ] 12.2 `docs/collector-contract.md` に 2 つのソースの記録の形（`message`・`gap`・`excluded`）と `blockers` の語、`crates/collector-windows/README.md` に除外の効き方（携帯には効かないことも）を書く。proposal の表の「未確認」を Task 1 の結果で直す。
  検証: `bash -c 'grep -q "c01-message" docs/collector-contract.md && grep -q "c02-message" docs/collector-contract.md && grep -q "通知" crates/collector-windows/README.md'` rc=0
- [ ] 12.3 続きの change（書き出しファイルの取り込みと、同じ発言のまとめ）の番号を `docs/changes/CH53.md` の「完了の判定」に `続きの change: CH<番号>` の形で書く。登録は、Q1 の答えを写す段が依頼 #572 と Q1 の答えを出所に行う。まだ無ければ、この項目を閉じず、無いことを報告する。
  検証: `grep -Eq "続きの change: CH[0-9]+" docs/changes/CH53.md` rc=0
- [ ] 12.4 全体の検査。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test --workspace'` rc=0
  検証: `scripts/quiet-run clippywin -- cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
  検証: `scripts/quiet-run clippy -- cargo clippy --workspace --all-targets -- -D warnings` rc=0
  検証: `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest` rc=0
  検証: `tools/check-log-private.sh` rc=0
  検証: `tools/check-contract-version.sh` rc=0
  検証: `./tools/check-openapi.sh` rc=0
  検証: `python3 scripts/check_scenarios.py . ch53-chat-message-text` rc=0

## 人間の確認待ち（確認バッチ）

- [ ] 13.1 本人の携帯で: 収集アプリを更新して開き、説明に従って通知へのアクセスを許可する。押せなければ「制限付き設定を許可」の手順で許可できる。携帯を再起動し、収集アプリを開かずに Discord か LINE のメッセージを 1 件受け取り、その後、設定画面の稼働状況で「携帯のメッセージの通知」に記録が増えている。続けて、**許可した後にもう一度**収集アプリを上書きで更新し、収集アプリを開かずにもう 1 件受け取ると、記録がまた増えている（自分を入れ替える試験は、計測テストの中では走らせられない）。
  > 物理: device
- Scenario: 携帯の再起動の後、画面を開かなくても通知が保存される
  > 物理: device
- Scenario: 携帯の収集アプリの更新の後、許可し直さなくても通知が保存される
  > 物理: device
- [ ] 13.2 本人の PC で: Discord の DM とチャンネルのメッセージを 1 件ずつ受け取り、稼働状況で「PC のメッセージの通知」に記録が増えている。
  > 物理: realdata
- [ ] 13.3 設定画面で「会話」の説明を読んで衛星 1 つに承認し、その衛星の資格情報でその日の `conversation` を読むと、保存したメッセージが返る（読む手順は確認バッチの手順書に書く）。Discord・LINE に届いた認証番号や公式アカウントの通知も残っていることを一緒に見て、1 件ずつ消す操作が要るかを決める（design D17）。
  > 物理: realdata

AI に「今日、誰と何を話した？」と聞いて答えが返ることは、AI の衛星（ST27）が入った後に確かめる。この change の完了の条件にしない。
