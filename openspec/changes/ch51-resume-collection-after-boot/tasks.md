# CH51 実装タスク — 携帯を再起動した後、アプリを開かなくても収集を再開する

読む順: `proposal.md` → このファイル → `design.md` → `specs/device-collection/spec.md` → `docs/changes/CH51.md`。

## Global Constraints

- 触ってよいのは `lane.json` の `paths` と、この change のフォルダだけ。`MainActivity.kt`・`FeelingReminderReceiver.kt`・`openspec/specs/**` には触れない
- 更新の後の再開（印のファイル・通知の文・通知 ID 12・種別の選び方）と、画面から開いたときの始め方を変えない。`St58PackageReplacedTest` を書き換えずに通す
- 集める種類・間隔・送り方を変えない。権限を足さない
- 通知の文は「再起動の後、位置の収集が止まっています。開いてください」と、起こすことを断られたときの「再起動の後、収集が止まっています。開いてください」の 2 つ。一字一句合わせる
- ログに出すのは種類と例外の型名だけ。送り先・位置・識別子の値を出さない
- Scenario の印は `// Scenario: <名前>`（Kotlin）か `echo "== Scenario: <名前>"`（bash）で、名前を `specs/device-collection/spec.md` と一字一句合わせる
- `BOOT_COMPLETED` から `location` か `specialUse` で始められないと分かったら、別の振る舞いに変えずに止め、ログを添えて報告する

## Task 1: 起動の知らせを受けて収集のサービスを起こす

- [ ] 1.1 `Ch51BootTest.kt`（Robolectric）を先に書き、落ちることを見てから実装する。
  `BootCompletedReceiver`（`AndroidManifest.xml` に `BOOT_COMPLETED` で登録）と、`LocationService` の印の読み取り・種別・通知・通知を消すところを、design の D1〜D4 のとおり足す。試験が持つ Scenario は 12（再起動の試験が持つ残り 4 つは Task 2。「送り先の無い携帯は…」は両方で見る）:
  「携帯は再起動の後に位置を取れないとき、開くよう 1 回通知する」
  「通知の権限が無い携帯も、再起動の後に位置以外の収集を再開する」
  「「収集の再開」の通知を切った携帯では、再起動の後の通知を出さずに収集を再開する」
  「再起動の後の通知を押すと収集アプリが開く」（通知の `contentIntent` の行き先を見る）
  「更新の後の再開と重なったときは、更新の後の通知だけを出す」
  「再起動の後の通知から開き、その場で裏の位置を許しても、位置の種別に上がる」
  「起動の知らせより先にアプリを開いていれば、その収集を続ける」
  「起動の知らせを受けた後の立て直しを、再起動の後の再開と取り違えない」
  「再起動の後に位置の種別を断られたら、位置を除いた種別で収集を続ける」（`startForeground` が `location` のときだけ投げる試験用のサービス）
  「再起動の後にサービスを起こすことを断られたら、異常終了せずに開くよう通知する」（`startForegroundService` が投げる `ContextWrapper` を渡す。印が残らないことも見る）
  「再起動の後に収集を再開しても、気分の通知は同じ日に 1 回だけ出る」（`FeelingReminderWiring` の差し替え口を使い、受け手が先・収集の再開が先の両方の順で見る）
  「送り先の無い携帯は、再起動の後に収集を起こさない」（受け手がサービスを起こさず、印も置かないこと）。
  ほかに、`BOOT_COMPLETED` 以外の Intent では何もしないこと、断られたときの通知が画面から開くと消えること、サービスが入れ替わった後に画面から開いても再起動の後の通知が消えることも試験にする（計 15 本以上）。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch51BootTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch51BootTest.xml | grep -c "<testcase")" -ge 15'` rc=0
- [ ] 1.2 収集アプリの lint と単体試験が全部通ることを確かめる（更新の後の再開・気分の通知・画面からの起動が今のまま）。
  検証: `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android detekt :app:testDebugUnitTest` rc=0
  絞った検証: `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch51BootTest*" --tests "*St58PackageReplacedTest*" --tests "*FeelingReminder*" --tests "*LocationServiceTest*"` rc=0

## Task 2: エミュレータを本当に再起動して確かめる

- [ ] 2.1 `tools/android-ch51-boot.sh` を置く。エミュレータの起動と待ちは `tools/emulator-start.sh` を使い、動いている端末（`ANDROID_SERIAL`、既定 `emulator-5554`）があればそれを使う。
    `emu_wait_device`・`emu_wait_boot` は自分で起こしたエミュレータにしか使えないので、`adb reboot` の後の待ちはこの台本の中に上限つきで持つ
  - 送り先ありの APK は `-Pashiato.baseUrl=http://127.0.0.1 -Pashiato.apiToken=test -Pashiato.userId=test`、送り先なしの APK は同じ 3 つを空の値で渡して組む（手元の `~/.gradle/gradle.properties` の値を混ぜない）。APK は `mktemp -d` の置き場に置く
  - 回ごとに、アプリを入れ直して権限を整え、一度開いてから `adb reboot` する。`am force-stop` は再起動の前に使わない（強制停止したアプリには知らせが届かない）
  - 再起動したことは `/proc/sys/kernel/random/boot_id` が前と変わったことで確かめ、その後の `sys.boot_completed=1` から 180 秒まで見る（再起動の前の `1` を読まない）。アプリは開かない。サービスの種別は `dumpsys activity services` で、未送信は `run-as dev.ashiato.collector` で `files/` の中を読む。再起動の前に積まれた行を数えない（再起動の前の行の数か、作られた時刻と比べる）
  - 4 回の再起動で、次の 5 つの Scenario を見る。見る前に `echo "== Scenario: <名前>"` を出す:
    - 1 回目（位置・裏の位置・通知あり。`adb emu geo fix` を再起動の後も 20 秒ごとに流し続ける。2 回目で開いた後も同じ）: 「携帯は再起動の後、開かなくても収集を再開する」
    - 2 回目（裏の位置だけなし）: 「携帯は裏の位置の権限が無くても、再起動の後に位置以外の収集を再開する」（位置とアプリ利用の両方のソースの生存信号を見る）。続けてアプリを開き、権限の問いは戻るキーで閉じて「再起動の後に位置を除いた種別で動いていても、開くと位置の収集を再開する」。開く前に通知が出ていること、開いた前後でプロセスの番号が同じことも見る
    - 3 回目（位置なし）: 「位置の権限が無い携帯は、再起動の後に位置以外の収集を再開し、開くよう通知しない」（アプリ利用のソースの生存信号も見る）
    - 4 回目（送り先なし・権限は全部あり）: 「送り先の無い携帯は、再起動の後に収集を起こさない」。180 秒待ってサービスが無いことと、端末がこのアプリに `BOOT_COMPLETED` を届けたこと（気分の通知の受け手のログなど）を見る。届いていなければ失敗にする
  - 終わりにアプリを消す。自分で起こしたエミュレータだけを止める
  - `--self-test` は端末を使わず、判定の関数に合う出力と合わない出力（種別が違う・再起動の前の行しか無い・通知が残っている・サービスが動いている）を渡して、通ると落ちるの両方を見る
  検証: `tools/android-ch51-boot.sh --self-test` rc=0
- [ ] 2.2 再起動の試験をエミュレータで通す（`activity.json` の U1 を閉じる証跡になる）。
  検証: `scripts/quiet-run boot -- tools/android-ch51-boot.sh` rc=0
- [ ] 2.3 `tools/android-emulator.sh` の全体の実行の最後（`android-st58-replace.sh` の後）と、`.github/workflows/ci.yml` の `android-instrumented` の最後（`android-st64-reinstall.sh` の後。再起動すると `adb reverse` が消えるので前に置かない）から呼ぶ。
  `ci.yml` で `tools/test-android-emulator.sh` を走らせる job に `./tools/android-ch51-boot.sh --self-test` を足す。`tools/test-android-emulator.sh` の偽物に `android-ch51-boot.sh` を足し、全体の実行では 1 回呼ばれ、`ONLY` の実行では呼ばれないことを見る。
  検証: `bash -c 'tools/test-android-emulator.sh && tools/test-android-emulator.sh --self-test && test "$(grep -c "android-ch51-boot.sh" .github/workflows/ci.yml)" -eq 2 && grep -q "^./tools/android-ch51-boot.sh" tools/android-emulator.sh'` rc=0

## Task 3: 文書と全体の確かめ

- [ ] 3.1 `docs/testing.md` の Android の節に、再起動の試験の走らせ方（`tools/android-ch51-boot.sh`）と何を見るかを足す。
  `tools/recording/scenarios.d/<YYYYMMDDHHMM>_ch51.json` に `waive` を置く（理由: 端末を再起動すると録画の試験のプロセスが終わる。代わりに `Ch51BootTest` と `tools/android-ch51-boot.sh` が見る）。
  検証: `bash -c 'grep -q "android-ch51-boot.sh" docs/testing.md && python3 -c "import glob,json; f=glob.glob(\"tools/recording/scenarios.d/*_ch51.json\"); assert len(f)==1; assert json.load(open(f[0],encoding=\"utf-8\"))[\"waive\"][\"CH51\"]"'` rc=0
- [ ] 3.2 この change の Scenario の全部に試験の印があることを確かめる。
  検証: `python3 scripts/check_scenarios.py . ch51-resume-collection-after-boot` rc=0
- [ ] 3.3 計測テストの全体（更新の後の入れ替えの試験と再起動の試験を含む）を通す。
  検証: `scripts/quiet-run emu -- tools/android-emulator.sh` rc=0
  絞った検証: `scripts/quiet-run boot -- tools/android-ch51-boot.sh` rc=0

## 人間の確認待ち（確認バッチ）

物理の理由の付いたものだけ。人間には聞かず、本番に入れた後に AI が確かめる。

- [ ] 4.1 この change の入った版を本人の携帯に入れた後の、最初の再起動の後に、アプリを開かなくても収集が続いている。AI が本番の DB の読み取りで確かめる。済みの条件:
  時計のずれの測定記録（位置の記録も）が持つ起動の識別が変わった所を再起動として 1 回見つけ、新しい起動の識別を持つ最初の記録の後 1 時間に、携帯の生存信号が続けて届いている（位置を「常に許可」にしているなら位置の記録も 1 件以上）。
  本人がアプリを開いたかどうかは記録に残らないので、「開かずに続いた」とは言い切らず、再起動の後に届いた記録の時刻だけを書く。
  > 物理: deploy —— 本人の携帯の再起動は、版を入れた後にしか起きない
