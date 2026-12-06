# CH30 実装タスク — 動画の原本も自宅の原本の置き場に保存し、量を監視する

読む順: `docs/changes/CH30.md`（依頼と完了の判定）→ `deep.md`（**本人の答え Q1〜Q7**）→ `defaults.md`（聞かない既定 C1〜C12）→ このファイル → `specs/device-collection/spec.md` → `specs/data-durability/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

**前提**: CH29（原本の既定の置き場を作る）は `requires`。原本の受け口の試験は一時の置き場を明示して渡すので、CH29 の実装が無くても走る。ST09（原本）・ST14（途切れの通知）・ST30（バックアップ）は archive 済みで main にある。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list`（携帯は試験の結果の XML の `<testcase ` の数）の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust / Kotlin / TypeScript はコメント（`// Scenario: 空きが下限を割ると、原本の本文を書かずに送り直せる失敗を返す`）、bash は `echo "== Scenario: …"` か `#`。
  `scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change が新しく印を置く Scenario**: `device-collection` の 27 本（動画の送り 12・空きの下限 11・「動画を撮ると、原本が D-02 に入る」・「動画の原本は受け取られ、撮影の年/月のフォルダに置かれる」・量の読み出しの 2）と `data-durability` の 61 本（空きの記録 5・見込みとレベル 12・`GET /media/storage` 7・画面 8・携帯の空きの通知 11・携帯の送れない大きい動画の通知 17・「大きいドライブでも余白は 20 GB」）。全部このファイルのどこかの Task が名指しする。
  名前を変えて ADDED に移した Requirement（「画像と動画の原本は…」「S-01 は写真と動画の原本を…」「取った後に 20 GB の余白が…」）の、名前も本文も同じ Scenario は、今の印のまま通す。**今の印を消さない**
- **外した Scenario の印は、新しい Scenario に付け替える**（`check_scenarios.py` は正典に無い名前の印を落とす）:
  「動画の原本は受け取られない」（`crates/server/src/media_tests.rs`）→「動画の原本は受け取られ、撮影の年/月のフォルダに置かれる」（Task 1）、
  「動画を撮るとメタだけが入り原本は送られない」（`OriginalUploaderTest.kt`・`MediaCaptureInstrumentedTest.kt`・`tools/smoke.d/202610200900_st09-media-capture.sh`）→「動画を撮ると、原本が D-02 に入る」（Task 6・9・11）、
  「大きいドライブでは 10 % の余白が効く」（`crates/server/src/st30_tests.rs`）→「大きいドライブでも余白は 20 GB」（Task 3）
- **本人の決定（下流は変えない）**: Q1 A —— 原本を受け取り続け、DB とサーバを守る下限でだけ断る。断っている間も記録は受け取る。断られた原本は携帯に残し、今の送り直しで届ける。収集停止とバックアップ停止の**十分前**に、画面を見に行かなくても気づける形（携帯の通知）で知らせる。しきい値の値は AI が決める。最新のバックアップの組は消さない。大規模なストレージ管理にしない /
  Q2 減り方は実際の空きの直近 30 日（30 日たまるまでは原本の量から見積もる）。/ Q3 新しく撮った動画は写真と同じくどの通信でも送る（過去ぶんの動画は Wi-Fi のときだけ。モバイル通信が月 0.5 GB 前後増えてよい）。/ Q4 1 GiB を超える動画は欠けにして画面に一覧を出し、携帯にも「自宅に保存されていない動画がある」と知らせる（区切って送る仕組みは作らない）。/ Q5 送れない大きい動画の通知は、送れないと分かった直後（欠けの報告が受け取られた直後）に件数を読み直してすぐ出し、6 時間ごとの問い合わせでも読む。/ Q6 CH30 が先に入る（requires に CH33 を持たない。同じ Requirement への CH33 の変更は CH33 の側で後から合わせる）。/ Q7 携帯が送り待ちの大きさから自分で数え、自宅に届かない間もすぐ知らせる（サーバの件数が読めたら合わせる。サーバと画面は変えない）。依頼の決定済み: 動画の原本を全部保存する・容量の目安を理由に保存を制限しない。
  聞かない既定・仮: design D1〜D19（（仮）は反転条件つき。D16・D17 は第 3 回の本人の答え、D16 は第 4 回 Q7 でも直した）
- **名前は統一する**: サーバのモジュール `crates/server/src/storage_watch.rs`、試験 `crates/server/src/ch30_tests.rs`（名前の接頭辞 `ch30_`）、口 `GET /media/storage`、空き不足の語 `storage_low`、ログの `kind` `media_storage_low`、
  空きの記録 `<状態の置き場>\storage\free-history.json`（開発版 `free-history-dev.json`）、レベル `ok` / `soon` / `backup_stopped` / `refusing`、
  携帯 `StoragePoller.kt`・`StorageNotice.kt`・`StorageNotifier.kt`（通知チャネル `storage`）、携帯の試験の名前は `Ch30…Test`、画面 `web/src/MediaStoragePanel.tsx`・`web/src/mediaStorage.ts`、e2e `web/e2e/ch30-media-storage.spec.ts`、縦串 `tools/smoke.d/202612061200_ch30-video-originals.sh`、手順 `docs/storage.md`
- **空きは差し込める形で測る**（試験の組み立て `cfg(ashiato_test_build)` でだけ読む差し込み `ASHIATO_SERVER_TEST_FREE_BYTES`。配る組み立てに持たせない。`tools/release/check-artifacts.sh` の差し込みの名前の一覧に足す）。時刻はバックアップと同じ差し込んだ時計から読む
- **移行を足さない・表を足さない。新しい依存を足さない**（空きは ST30 の `sysinfo` の `disk`）。送信の封筒・送信契約の版・記録の取り込み口を変えない（`tools/check-contract-version.sh` が落ちない）
- **ログとエンドポイントの応答に記録の値を出さない**（位置・ファイル名・原文・内容ハッシュ・置き場のフォルダの場所）。`GET /media/storage` はドライブの名前だけ
- **長いコマンドは `scripts/quiet-run`**（cargo test・gradle・エミュレータ・smoke・e2e）
- 縦串は新しいファイル（`tools/smoke.d/202612061200_ch30-video-originals.sh`）に置き、共有のスクリプトの本体に書き足さない。ST09 の縦串のファイルは、動画を拒否することを確かめていた行（印を含む）を外すだけにする

## Task 1: サーバが動画の原本と動画の欠けを受け、量に動画を数える

- [x] 1.1 `crates/server/src/media.rs`・`media_missing.rs`・`media_summary.rs` で、原本を持つソースを画像の 3 つと `c01-video` にする（design D1・D4）: `put_inner` の動画の断り（`Failure::VideoNotAccepted`）を外し、`find_record`・`on_disk`・`media_missing` の `validate`・`media_summary` の置いた原本と待ちを `c01-video` にも当てる。
  量の読み出しの待ちは今どおり欠けのある記録を数えず、欠けの件数は同じ内容ハッシュの原本が `core.media_original` にあるものを数えない（欠けの行は消さない）。`docs/openapi.json` を作り直す。
  `crates/server/src/media_tests.rs` の `/// Scenario: 動画の原本は受け取られない` の試験を、`// Scenario: 動画の原本は受け取られ、撮影の年/月のフォルダに置かれる`（撮影時刻 `2026-12-06T10:15:00+09:00`・元の名前 `PXL_20261206_011500000.mp4` → `2026/12/20261206-101500_PXL_20261206_011500000.mp4`）に書き直す。
  動画の欠けが断られることを前提にした `crates/server/src/media_missing_tests.rs` の `st09_miss_bad_items_are_refused_one_by_one`（`c01-video` の欠けを断る assert）を、`c01-video` を受ける形に直す（`review/spec.md` R12）。
  試験（`crates/server/src/ch30_tests.rs`・名前は `ch30_video_`・テスト用 DB・一時の置き場）: `// Scenario: 動画の置いた原本と待っている原本の件数が読める`・`// Scenario: 欠けにした後で届いた原本は、欠けに数えない`、ほかに `c01-video` の欠け（理由 `vanished` と `too_large`）の報告が受理されて 1 件残ることを 1 本ずつ
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_video_ && test "$(cargo test -p ashiato-server ch30_video_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server media_ && test "$(cargo test -p ashiato-server media_ -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` rc=0 / `./tools/check-openapi.sh` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo test -p ashiato-server ch30_video_'` rc=0

## Task 2: 原本の置き場の空きが下限を割る間は、原本の受け取りだけを断る

- [x] 2.1 `crates/server/src/media.rs` に空きの下限（10 GiB。design D5（仮））を置く: `HEAD` は受け取り済みでファイルもあれば空きに依らず 200、そうでなければ空きを測って 10 GiB を割れば 503 `{"error":"storage_low"}`。
  `PUT` は資格情報と契約の版の後、`.incoming` を作る前に、空きから `Content-Length`（無ければ 1 GiB）を引いた残りが 10 GiB を割れば 503 `storage_low`（何も書かない）。空きは `sysinfo` の `disk` で原本の置き場の載るドライブを測り、60 秒使い回す（試験では差し込む）。
  断り始めと戻りにログを 1 行ずつ（`kind=media_storage_low`・空きの GiB だけ）、断り始めた時刻と断った回数を実行中だけ持つ。記録・生存信号・欠け・破棄の報告の取り込み口は空きを見ない。
  試験（`ch30_tests.rs`・名前は `ch30_floor_`・空きを差し込む）: `// Scenario: 空きが下限を割ると、原本の本文を書かずに送り直せる失敗を返す`（`.incoming` にも何も無い）・`// Scenario: 空きが下限を割ると、受け取り済みかの問い合わせで断る`・`// Scenario: 空きが下限を割っても、受け取り済みの原本の問い合わせには済みと返す`・
  `// Scenario: 空きが下限を割っても、記録と生存信号は受け取られる`（原本の欠けの報告も）・`// Scenario: 空きが下限より上なら、原本は受け取られる`・`// Scenario: 断り始めと戻りがログに 1 行ずつ残り、断った回数が読める`（ログの行に置き場の場所と内容ハッシュが無いことも見る）、`// Scenario: 大きさが示されない本文は 1 GiB とみなして空きを確かめる`・`// Scenario: 増え方が年の目安を越えていても、空きが下限より上なら原本は受け取られる`、ほかに 10 GiB ちょうどの境と、断った後に問い合わせでまだと返すと断っている状態が終わることを 1 本ずつ
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_floor_ && test "$(cargo test -p ashiato-server ch30_floor_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 / `tools/check-log-private.sh` rc=0 / `tools/release/check-artifacts.sh --self-test` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo test -p ashiato-server ch30_floor_'` rc=0

## Task 3: バックアップの余白を 20 GiB の固定にする

- [x] 3.1 `crates/server/src/backup/plan.rs` の `has_room` から `MARGIN_DRIVE_DIVISOR` を外し、余白を `MIN_MARGIN_BYTES`（20 GiB）だけにする（design D6（仮））。`plan.rs` の `#[cfg(test)]` の「10 % と 20 GB のどちらが効くか」の試験を、931 GiB のドライブでも 20 GiB の余白で取れる形に直す。
  `crates/server/src/st30_tests.rs` の `// Scenario: 大きいドライブでは 10 % の余白が効く` の試験を、`// Scenario: 大きいドライブでも余白は 20 GB`（ドライブ 931 GB・写す見込みを足した後の空き 25 GB → 組が取れる）に書き直す。`docs/backup-restore.md` に余白の数があれば直す
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_keep_ && test "$(cargo test -p ashiato-server st30_keep_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server --lib st30_plan_ && test "$(cargo test -p ashiato-server --lib st30_plan_ -- --list 2>/dev/null | grep -c ": test$")" -ge 30'` rc=0 / `bash -c '! grep -rn "MARGIN_DRIVE_DIVISOR\|10 % の余白" crates/server/src docs/backup-restore.md'` rc=0
  絞った検証: `bash -c 'cargo test -p ashiato-server --lib st30_plan_'` rc=0

## Task 4: 空きの記録・減り方・しきい値・レベル

- [x] 4.1 `crates/server/src/storage_watch.rs` に、壁時計も置き場も読まない純粋な関数（design D8（仮））: 空きの記録と今の空き・監視するドライブの役割・次に取る組の見込み・直近 30 日の原本の受け取りの量から、ドライブごとのしきい値とそこまでの残り日数・減り方と見積もりかどうか・年あたりの増え方・レベルを決める関数。
  空きの記録のファイル（`storage\free-history.json`・開発版 `free-history-dev.json`。D7（仮））を読み書きする関数（1 日 1 行・60 日・一時の名前に書いて入れ替える・読めなければ空から）と、起動時と 1 日 1 回測る監視（バックアップの予定の 60 秒の見直しと同じ差し込んだ時計。`ASHIATO_BACKUP=off` ならバックアップのドライブを外す）を `lib.rs` で起こす。
  試験（`#[cfg(test)]` と `ch30_tests.rs`・名前は `ch30_watch_`）: `// Scenario: 起動すると空きが 1 つ測られて残る`・`// Scenario: 原本とバックアップの置き場が別のドライブなら 2 つ測る`・`// Scenario: 同じ日に 2 度測ると後の値だけが残る`・`// Scenario: 60 日より前の空きの記録は消える`・`// Scenario: 空きの記録が壊れていても S-01 は止まらない`・
  `// Scenario: 30 日分の空きの記録から減り方と残り日数が出る`・`// Scenario: 30 日分たまっていなければ、置いた原本の量から見積もる`・`// Scenario: 29 日前までの記録しか無ければ見積もりになる`・`// Scenario: 空きが減っていなければ残り日数は出ない`・`// Scenario: しきい値まで 30 日を切るとレベルは soon になる`・`// Scenario: 減り方が遅くても、しきい値から上 10 GiB 以内ならレベルは soon になる`・
  `// Scenario: しきい値まで 30 日を超えて 10 GiB より上ならレベルは ok`・`// Scenario: 空きがバックアップが止まるしきい値を割るとレベルは backup_stopped になる`・`// Scenario: 原本を断っているとレベルは refusing になる`・`// Scenario: 空きが下限より上でも、大きい本文を断った後はレベルは refusing になる`・`// Scenario: 別のドライブのバックアップは、そのドライブのしきい値で決まる`・`// Scenario: 年あたりの増え方が目安と並んで出る`、
  ほかに 10 GiB ちょうどの境・日本時間の日の変わり目を 1 本ずつ（19 本以上）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_watch_ && test "$(cargo test -p ashiato-server ch30_watch_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'` rc=0 / `tools/check-scheduled-clock.sh` rc=0
  絞った検証: `bash -c 'cargo test -p ashiato-server --lib ch30_watch_'` rc=0

## Task 5: 空きの読み出しのエンドポイント `GET /media/storage` を足す

- [x] 5.1 `storage_watch.rs` と `lib.rs` の routerに `GET /media/storage?user_id=` を足す（design D11（仮））: `authorize`（収集アプリの資格情報と画面のログイン。衛星は断る）で、ドライブごとの行・レベル・断っている状態・送れない大きい動画（`too_large` の `c01-video` の欠けのうち原本が届いていないもの。撮影日時・大きさ・長さは記録から引く）・ソースごとの量（`/media/summary` と同じ計算を共有）を返す。
  ドライブの名前だけを載せ、置き場のフォルダの場所・位置・ファイル名・原文・内容ハッシュを載せない。`docs/openapi.json` を作り直す。
  試験（`ch30_tests.rs`・名前は `ch30_storage_api_`）: `// Scenario: 監視するドライブごとに空きと見込みとレベルが読める`・`// Scenario: 断っている間は、断り始めた時刻と回数が読める`・`// Scenario: 1 GiB を超えて送れない動画の一覧が読める`・`// Scenario: 後で届いた大きい動画は、送れない一覧から外れる`・
  `// Scenario: GET /media/storage に記録の値と置き場の場所が出ない`（置き場 `D:\ashiato-media` を差し込み、応答の文字列に `ashiato-media`・内容ハッシュ・ファイル名が無い）・`// Scenario: 資格情報の無い GET /media/storage は断られる`・`// Scenario: 衛星の資格情報では空きを読めない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_storage_api_ && test "$(cargo test -p ashiato-server ch30_storage_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` rc=0 / `./tools/check-openapi.sh` rc=0 / `tools/check-contract-version.sh` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo test -p ashiato-server ch30_storage_api_'` rc=0

## Task 6: 携帯が動画の原本を写真と同じ通信の規則で、写真の後に送る

- [x] 6.1 `collector-android` の `MediaScanner.kt`（`queueOriginal` で動画も積む）・`OriginalLedger.kt`（`imageSha` を原本を持つ記録の内容ハッシュにし、動画も含める）・`OriginalUploader.kt`（design D1・D2・D13（仮））:
  `next()` の通信の絞り込みは今の写真の規則のまま当てる（`backlog` の行だけ従量制の通信では送らない。動画だけの条件を足さない。新しく撮った動画はモバイル通信でも送る）、`ORDER` を「新しい画像 → 新しい動画 → 過去ぶんの画像 → 過去ぶんの動画」にする、`PUT` の 422 の本文に `video_not_accepted` があれば行を消さず欠けにもせず、24 時間は動画の行を飛ばす（画像は送る）。
  1 GiB を超える動画は今の `hashFirst` の処理で欠け `too_large` になる。`OriginalUploaderTest.kt` の `// Scenario: 動画を撮るとメタだけが入り原本は送られない` の試験を、`// Scenario: 動画を撮ると、原本が D-02 に入る`（偽の受け口に動画のバイトがそのまま届く）に書き直す。
  動画の行を台帳に触らせないことを前提にした `OriginalLedgerTest.kt` の動画の試験（`a_video_…_leave_the_ledger_alone`）を、動画も送り待ちに積む形に直す（`review/spec.md` R12）。
  試験（`app/src/test/.../Ch30VideoOriginalTest.kt`。偽の受け口・偽の通信の種類・差し込んだ時計）: `// Scenario: 新しく撮った動画の原本はモバイル通信でも送られる`・`// Scenario: 過去ぶんの動画の原本はモバイル通信では送られない`・`// Scenario: 保存から 24 時間以上たって見つけた動画の原本はモバイル通信では送られない`・`// Scenario: 送り待ちは新しい写真・新しい動画・過去ぶんの写真・過去ぶんの動画の順に送られる`・`// Scenario: 動画の原本は形式を変えずに送られる`・`// Scenario: 送る前に端末から消えた動画の原本は欠けとして残る`・
  `// Scenario: 1 GiB を超える動画の原本は送らずに欠けにする`・`// Scenario: 動画を受け取らない前の S-01 には、24 時間送らずに待つ`（1 時間後は読まない・25 時間後に送る・その間も写真は送る）、`// Scenario: 空き不足で問い合わせを断られると、端末は原本を読まずに送り待ちを残す`・`// Scenario: 空き不足で 8 日断られ続けても、送り待ちの印は消えず欠けにもならない`・`// Scenario: 起動し直すと、前の S-01 への待ちを忘れて 1 回試し直す`・`// Scenario: 空きが戻ると、断られた原本が送り直されて届く`（偽の受け口が空き不足の 503 を返す間は写真を読まずに行が残り、201 を返すようになった次の送り直しで届いて行が消える）、（13 本以上）
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30VideoOriginalTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30VideoOriginalTest*.xml | grep -c "<testcase ")" -ge 13'` rc=0 / `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*OriginalUploaderTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*OriginalUploaderTest*.xml | grep -c "<testcase ")" -ge 1'` rc=0

## Task 7: 記録だけ送った動画を、一度だけ原本の送り待ちに足す

- [x] 7.1 `MediaScanner.kt` の一覧の全部と突き合わせる走査に、一度きりの流し込みを足す（design D3）: 一覧の項目と台帳（`LedgerEntry`）が変わらない動画のうち、原本の送り待ちに無いものを、一覧の項目から行を作って足す（`backlog = true`・`state = ready`・`record_id` は空・`contract_version = 1`）。済んだ印をカーソル（`cursor.json`）に持ち、2 度目からは足さない。台帳にあって一覧に無い動画（端末から消えた）は、送り待ちに足さず、原本の欠け `vanished` を一度だけ報告する（defaults.md C3。`review/spec.md` R8）。記録をまだ送っていない動画も足す（spec の「記録を作った動画」）。
  試験（`app/src/test/.../Ch30VideoBackfillTest.kt`。偽の一覧と台帳）: `// Scenario: 記録だけ送った動画は、一度だけ原本の送り待ちに足される`・`// Scenario: 記録だけ送った動画が端末から消えていれば、送り待ちに足さず欠けにする`、ほかに写真の項目は足されないこと・カーソルが読めなくても台帳の行を壊さないことを 1 本ずつ
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30VideoBackfillTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30VideoBackfillTest*.xml | grep -c "<testcase ")" -ge 4'` rc=0

## Task 8: 携帯が空きのレベルと、自宅に保存されていない大きい動画を OS の通知で知らせる

- [x] 8.1 `collector-android` に `StorageNotice.kt`（レベルと保存した状態から、音つき・音なしの差し替え・黙って消す・変えないを決める純粋な関数と、`SharedPreferences` に保存する状態）・`StorageNotifier.kt`（通知チャネル `storage`「自宅への保存」・レベルごとの決まった文面に空きの GB と残り日数）・`StoragePoller.kt`（`GET /media/storage` を引く）を足し、
  `LocationService.kt` で途切れの問い合わせ（`OutagePoller`）と同じ契機・同じ単一スレッドの executor で 1 回だけ引く（design D9（仮））。届かない・失敗のときは変えない。通知を出せなければログに残して続ける。
  試験（`app/src/test/.../Ch30StorageNoticeTest.kt`。Robolectric・偽の問い合わせ）: `// Scenario: レベルが soon になると音つきの通知が 1 通出る`・`// Scenario: 同じレベルが続く間は音を鳴らさずに通知が残る`・`// Scenario: レベルが重くなるとまた音が鳴る`・`// Scenario: レベルが軽くなると音を鳴らさずに差し替わる`・`// Scenario: レベルが ok に戻ると通知が黙って消える`・
  `// Scenario: サーバに届かない間は空きの通知が変わらない`・`// Scenario: 収集アプリを起動し直しても同じレベルでは鳴らない`・`// Scenario: 空きの通知に記録の値が載らない`・`// Scenario: 空きの通知は専用のチャネルで出る`・`// Scenario: GET /media/storage は途切れの問い合わせの契機で 1 回`・`// Scenario: 空きの通知を出せなくても収集は止まらない`
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30StorageNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30StorageNoticeTest*.xml | grep -c "<testcase ")" -ge 11'` rc=0 / `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Outage*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Outage*.xml | grep -c "<testcase ")" -ge 1'` rc=0

- [x] 8.2 `collector-android` に `UnsavedVideoNotice.kt`（送れない大きい動画の件数と保存した状態（最後に音を鳴らした件数・出ているか）から、音つき・音なしの差し替え・黙って消す・変えないを決める純粋な関数と、`SharedPreferences` に保存する状態）を足し、
  `StorageNotifier.kt` に、同じチャネル `storage` で空きの通知とは別の id の通知（題「自宅に保存されていない動画が N 本あります」・本文「1 GiB を超えて送れませんでした。PC へ写すまで携帯から消さないでください。一覧は稼働状況の画面にあります」）を足す。
  件数は 8.1 の `StoragePoller` が引いた応答の `too_large_videos.count` から取る。読む契機は 2 つ（design D16。深掘り第 3 回 Q5）: 8.1 の途切れの問い合わせの契機と、`c01-video` の欠け `too_large` の報告（`POST /media/missing`）が受け取られた送信の回の直後（`Retention.kt` の送信の回で `missing` の flush が受け取らせた報告に `too_large` の `c01-video` があれば、同じ単一スレッドの executor に `GET /media/storage` を 1 回積む。同じ回の報告が何本でも 1 回。報告が届かない間は読まない。この読みでは空きのレベルは決めない）。どちらの契機でも送れない大きい動画の通知は同じ決め方を通す。届かない・失敗のときは変えない。通知を出せなければログに残して続ける（design D4・D16）。
  試験（`app/src/test/.../Ch30UnsavedVideoNoticeTest.kt`。Robolectric・偽の問い合わせ）: `// Scenario: 送れない大きい動画が増えると音つきの通知が 1 通出る`・`// Scenario: 送れない大きい動画の欠けの報告が受け取られると、途切れの問い合わせを待たずに通知が出る`・`// Scenario: 送れない大きい動画の欠けの報告が届かない間は読み直さない`・`// Scenario: 同じ送信の回で送れない大きい動画の欠けの報告が 2 本受け取られても、読み直しは 1 回`・`// Scenario: 送れない大きい動画の件数が変わらない間は音を鳴らさずに通知が残る`・`// Scenario: 送れない大きい動画がさらに増えるとまた音が鳴る`・
  `// Scenario: 送れない大きい動画が 0 本になると通知が黙って消える`・`// Scenario: サーバに届かない間は送れない大きい動画の通知が変わらない`・`// Scenario: 送れない大きい動画の通知に記録の値が載らない`・`// Scenario: 収集アプリを起動し直しても同じ件数では鳴らない`・`// Scenario: 送れない大きい動画の通知を出せなくても収集は止まらない`・`// Scenario: 送れない大きい動画の通知と空きの通知は別々に出る`（12 本以上。「欠けの報告が受け取られると…」（GET が報告の受け取りの後に 1 回送られ、6 時間ごとの契機を起こしていないことと、音つきの通知）・「0 本になると…」・「別々に出る」は、Scenario の THEN の 2 つの主張をどちらも assert する。「欠けの報告が受け取られると…」の試験は、偽の応答がレベル `soon` を返しても空きの通知が出ず音も鳴らないことも assert する（直後の読みでは空きのレベルを決めない。design D16））
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30UnsavedVideoNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30UnsavedVideoNoticeTest*.xml | grep -c "<testcase ")" -ge 12'` rc=0 / `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30StorageNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30StorageNoticeTest*.xml | grep -c "<testcase ")" -ge 11'` rc=0

## Task 9: 携帯の計測テストの印を動画の原本に付け替える

- [x] 9.1 `collector-android/app/src/androidTest/.../MediaCaptureInstrumentedTest.kt` の `// Scenario: 動画を撮るとメタだけが入り原本は送られない` の試験を、`// Scenario: 動画を撮ると、原本が D-02 に入る` に書き直す（エミュレータの端末に動画を置き、偽の受け口に記録と原本のバイトが届き、送り待ちの印が消える）。
  携帯の単体の試験の全体が通ることも見る
  検証: `scripts/quiet-run emu -- env ONLY=dev.ashiato.collector.MediaCaptureInstrumentedTest tools/android-emulator.sh` rc=0（`/dev/kvm` が要る。Codex の sandbox の中では `BLOCKED_INFRA` になり、外での実行を申請する —— `AGENTS.md`）/ `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest` rc=0

## Task 10: 稼働状況の画面に「原本の置き場」の欄を出す

- [x] 10.1 `web/src/mediaStorage.ts`（`GET /media/storage` の型・レベルの文言・GB の書き方）と `web/src/MediaStoragePanel.tsx` を足し、`App.tsx` で最新の書庫の欄の下に、格子と別々に読み込んで出す（design D10（仮））。レベルが `ok` でないときは手順の文書の名前 `docs/storage.md` を出す。
  vitest（`web/src/__tests__/mediaStorage.test.ts`）で GB と日数の書き方・レベルの文言・見積もりの印を確かめる。
  e2e（`web/e2e/ch30-media-storage.spec.ts`。本物の Chromium。口の応答を差し替えて値を決める）: `// Scenario: 稼働状況の画面に原本の置き場の空きと残り日数が出る`・`// Scenario: 見積もりの残り日数は見積もりと示される`・`// Scenario: 原本の量がソースごとに出る`・`// Scenario: 原本の欠けの件数が理由ごとに出る`・`// Scenario: 断っている間は、断っていることと携帯に残ることが出る`・
  `// Scenario: 1 GiB を超えて送れない動画の一覧が出る`・`// Scenario: レベルが ok でなければ手順の文書の名前が出る`・`// Scenario: GET /media/storage が落ちても格子は出る`。アサートは文字と数値と可視だけ（スクリーンショットを比べない）
  検証: `bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/mediaStorage.test.ts'` rc=0 / `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- ch30-media-storage.spec.ts'` rc=0 / `bash -c 'cd web && npx vitest run'` rc=0

## Task 11: 縦串と、置き場を移す手順

- [x] 11.1 `tools/smoke.d/202612061200_ch30-video-originals.sh` を足す（本物のサーバ・DB。`tools/smoke.sh` が読む）: 動画の記録を取り込み、その動画のバイトを `PUT /media/originals/<sha>` へ送って 201 と置き場の撮影の年/月のフォルダのファイルを確かめ（`# Scenario: 動画を撮ると、原本が D-02 に入る`）、`GET /media/storage` がレベルとドライブの行を返し応答に置き場の場所が無いことを確かめる。
  `tools/smoke.d/202610200900_st09-media-capture.sh` の動画の断り（`video_not_accepted`）を確かめていた行と、その `# Scenario: 動画を撮るとメタだけが入り原本は送られない` の印を外す（ほかの行は変えない）。
  `docs/collector-contract.md` の原本の節を、動画も送る・受け口が `HEAD` と `PUT` で 503 `storage_low` を返す・`video_not_accepted` は前のサーバだけが返す（design D13（仮））形に書き直し、`crates/server/src/media_missing.rs` の欠けのソースの doc コメントを動画込みに直す（`docs/audit/2026-12-06-ch30-consistency.md` C3）。
  `docs/storage.md` を書く（design D14）: 稼働状況の画面の欄とレベルの読み方、原本の置き場を別のドライブへ移す手順（サービスを止める → フォルダを作る → `robocopy` → `icacls` でサービスのアカウントに変更の権限 → `settings\server.json` の `ASHIATO_MEDIA_DIR` → 開始 → 画面で確かめる → 古い `media` は確かめてから消す）、
  バックアップの置き場を別のドライブにする手順（`ashiato-setup.exe backup-dir <フォルダ>`）、空きが足りないときに何が止まり何が止まらないか（記録は止まらない・原本は携帯に残る・最新のバックアップの組は消えない）
  検証: `scripts/quiet-run smoke -- tools/smoke.sh` rc=0 / `bash -c 'grep -q "ASHIATO_MEDIA_DIR" docs/storage.md && grep -q "backup-dir" docs/storage.md && grep -q "robocopy" docs/storage.md && grep -q "icacls" docs/storage.md && grep -q "storage_low" docs/collector-contract.md'` rc=0 / `tools/check-shared-appends.sh` rc=0

## Task 12: 全体の確かめ

- [x] 12.1 この change の全 Scenario の印と、外した Scenario の印が残っていないことを確かめる。サーバの全体の試験と lint を通す
  検証: `python3 scripts/check_scenarios.py . ch30-store-video-originals` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server'` rc=0 / `cargo clippy -p ashiato-server --all-targets -- -D warnings` rc=0 / `bash -c '! grep -rn "動画の原本は受け取られない\|動画を撮るとメタだけが入り原本は送られない\|大きいドライブでは 10 % の余白が効く" crates collector-android/app/src tools web/src web/e2e'` rc=0

## 人間の確認待ち（確認バッチ）

- [ ] 13.1 本番に入れた後、本人の携帯で撮った動画の原本が、モバイル通信のときも自宅の原本の置き場（撮影の年/月のフォルダ）に届き、端末のファイルと大きさが同じ。記録だけ送っていた過去の動画（実測 17 本）も Wi-Fi のときに届いている。稼働状況の画面の「原本の置き場」の欄に C: の空き・残り日数・動画の量が出る（依頼の完了のレベル「提供完了まで」。design の Migration Plan）
  > 物理: device（本人の携帯と、本番の PC のサーバの間で、本物の動画とモバイル通信・Wi-Fi の切り替わりを通す。エミュレータの動画と偽の受け口では、本人の端末の置き場と本番の空きを再現できない）
- [ ] 13.2 入れてから 1 か月後に、稼働状況の画面の減り方（測った値）と年あたりの増え方を読み、年 100 GB の目安と比べる。本人が携帯から動画を消しても、自宅の置き場に原本が残っている（依頼の「価値の確認」）
  > 物理: realdata（本人の 1 か月分の撮影と本番のドライブの空きの実測で、試験の材料では作れない）

## Task 14: 自宅に届かない間に撮った 1 GiB 超えの動画も、携帯が手元で数えてすぐ知らせる

深掘り第 4 回 Q7（本人の答え 2026-12-07）と `review/code.md` R2 の直し。済んだ Task 6.1・8.2 の行は書き換えず、ここで足す。サーバと画面は変えない。

- [ ] 14.1 `collector-android` の `OriginalUploader.kt`・`UnsavedVideoNotice.kt`・`StoragePoller.kt`・`MediaScanner.kt`（と組み立ての `LocationService.kt`）を直す（design D16・D19（仮））:
  原本の送りの回（`OriginalExchange.send`）で、一覧の大きさ（`row.size`）が上限（`bodyLimit`）を超える行は `HEAD` の前に欠け `too_large` にして行を消す（`HEAD` も `PUT` も送らない。今の `hashFirst` の 1 行目の判定を `headStep` の前へ移す）。
  送れない大きい動画の件数を「サーバが最後に返した件数」＋「手元でまだサーバの件数で読めていない本数」（原本の送り待ちの台帳にある一覧の大きさが上限を超える `c01-video` の行の本数＋未送信の欠けの置き場 `media-missing` にある `too_large` の `c01-video` の報告の本数＋受け取られた後まだサーバの件数を読めていない同じ報告の本数）にする。サーバが最後に返した件数と、受け取られた後に読めていない本数は `UnsavedVideoNotice` の `SharedPreferences` に足して保存する。後者は `TooLargeVideoReportListener` が受け取られた `too_large` の `c01-video` の本数を足し、`GET /media/storage` が読めてサーバの件数を書き換えるときに、その問い合わせを送る時点で控えた本数だけを引く（送った後に受け取られた分は残す。`review/spec.md` R26）（届かない・失敗のときはどちらも書き換えず、通知も変えない）。
  決める契機に「手元」を足す: 収集アプリの写真と動画の一覧の走査（`MediaScanner.scan`）が一覧の大きさが上限を超える `c01-video` の行を原本の送り待ちに積んだら（新しく撮った動画も、Task 7.1 の過去ぶんの流し込みも）、走査の後に 1 回、`GET /media/storage` を引かずに手元の件数で `UnsavedVideoNotice.decide` を通す（`StoragePoller` と同じ単一スレッドの executor に積む。1 回の走査で何本積んでも 1 回）。読み出しの 2 つの契機（欠けの報告が受け取られた直後・6 時間ごと）も、件数は同じ和で決める。決め方（`decide`）・チャネル・文面・音の条件・通知を出せなければログに残して続けることは 8.2 のまま。
  試験: `app/src/test/.../Ch30VideoOriginalTest.kt` に `// Scenario: 1 GiB を超える動画は、受け取り済みかを問い合わせずに欠けにする`（偽の受け口が受けた `HEAD` と `PUT` が 0 回・欠けの置き場に `too_large` の `c01-video` が 1 件・送り待ちの行が無い、を assert。偽の受け口が届かないを返す状態でも同じになることも assert する）。
  `app/src/test/.../Ch30UnsavedVideoNoticeTest.kt`（Robolectric・偽の問い合わせ。手元の契機の試験は、1 GiB 超えの動画の行を返す偽の一覧で `MediaScanner.scan` を走らせ、組み立て（`LocationService` と同じつなぎ方）を通って通知が決まることを assert する。`decide` を直に呼ぶだけの試験にしない）に `// Scenario: 自宅のサーバに届かない間に 1 GiB を超える動画を撮ると、届くのを待たずに知らせる`（偽の問い合わせが 0 回で、音つきの通知が 1 通）・`// Scenario: サーバにすでに送れない動画がある端末でも、届かない間に撮った分で鳴る`（保存したサーバの件数 2・最後に鳴らした件数 2 から、3 本の文面と音）・`// Scenario: 届かない間に手元で数えて鳴らした動画は、サーバの件数を読んでも二度鳴らない`（手元で 1 本鳴らした後、欠けの報告が受け取られて偽の応答が 1 本を返すと、1 本の文面のまま音が鳴らない）・`// Scenario: 欠けの報告が受け取られた後にサーバの件数を読めないまま、届かない間に撮った分でも鳴る`（直後の偽の問い合わせを失敗にした後、もう 1 本を走査で積むと 2 本の文面と音）・`// Scenario: 収集アプリを起動し直した後でも、届かない間に撮った分で鳴る`（保存した状態を残して組み立てを作り直してから、3 本の文面と音）。加えて、Scenario の印を持たない試験を 1 本: 偽の問い合わせが送られた後・応答を返す前に `too_large` の `c01-video` の報告が受け取られ、応答がその報告を含まない件数を返したとき、受け取られた後に読めていない本数が 1 のまま残る（数えから落ちない）ことを assert する（design D19（仮）。R26・R29）。8.2 の試験 12 本は書き換えずに通す
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30UnsavedVideoNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30UnsavedVideoNoticeTest*.xml | grep -c "<testcase ")" -ge 18'` rc=0 / `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30VideoOriginalTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30VideoOriginalTest*.xml | grep -c "<testcase ")" -ge 14'` rc=0 / `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest` rc=0 / `python3 scripts/check_scenarios.py . ch30-store-video-originals` rc=0
