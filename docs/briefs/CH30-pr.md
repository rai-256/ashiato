# CH30 —— 動画の原本も自宅の原本の置き場に保存し、量を見張る

change: `openspec/changes/ch30-store-video-originals/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D3（仮）. 記録を作った動画は、この版で初めての全部の突き合わせで一度だけ送り待ちに足す（消えていたものは欠けにする）
- D5（仮）. 原本の受け取りの下限は、原本の置き場のドライブの空き 10 GiB。本文を読む前に `HEAD` と `PUT` で確かめる
- D6（仮）. バックアップの余白を 20 GiB の固定にする
- D7（仮）. 空きの記録は状態の置き場の `storage\free-history.json` に 1 日 1 行・60 日
- D8（仮）. しきい値・減り方・レベルの決め方
- D9（仮）. 携帯の通知は、途切れの問い合わせと同じタイミングで読み、レベルが重くなったときだけ鳴らす
- D10（仮）. 稼働状況の画面に「原本の置き場」の欄を、ソースごとの格子の後ろに足す
- D11（仮）. 空きの読み出しのエンドポイントは `GET /media/storage?user_id=`、携帯と画面の両方の資格情報で読める
- D13（仮）. 動画を受け取らない前のサーバには、携帯が 24 時間送らずに待つ
- D18（仮）. 収集アプリの資格情報には、送れない動画の 1 件ごとの値とソースごとの量を返さない
- D19（仮）. 手元の件数は、サーバが最後に返した件数に、まだサーバの件数で読めていない手元の本数を足す

全 Task の ledger の `Ruling:`（逐語）:
- Ruling: 原本の置き場の欄は格子の後ろに置く（D10（仮）の「書庫の欄の下」でなく） — 上に置くと one-scroll / archive-one-scroll の予算（collection-coverage の正典、箱 160 px 以外は緩めない）が落ちる。正典が仮に勝つ — 間違っていたときの費用は App.tsx 1 か所の移動だけ（ただし予算の文を直す判断になる）

## Task

13 Task のうち、埋めた Task は 13 本。

残した項目:
- 13.1（人間の確認待ち（確認バッチが持つ））: 13.1 本番に入れた後、本人の携帯で撮った動画の原本が、モバイル通信のときも自宅の原本の置き場（撮影の年/月のフォルダ）に届き、端末のファイルと大きさが同じ。記録だけ送っていた過去の動画（実測 17 本）も Wi-Fi のときに届いている。稼働状況の画面の「原本の置き場」の欄に C: の空き・残り日数・動画の量が出る（依頼の完了のレベル「提供完了まで」。design の Migration Plan）
- 13.2（人間の確認待ち（確認バッチが持つ））: 13.2 入れてから 1 か月後に、稼働状況の画面の減り方（測った値）と年あたりの増え方を読み、年 100 GB の目安と比べる。本人が携帯から動画を消しても、自宅の置き場に原本が残っている（依頼の「価値の確認」）

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_video_ && test "$(cargo test -p ashiato-server ch30_video_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` → rc=0（PASS・head 8a4079c）
- 1.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server media_ && test "$(cargo test -p ashiato-server media_ -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` → rc=0（PASS・head 8a4079c）
- 1.1 `./tools/check-openapi.sh` → rc=0（PASS・head 8a4079c）
- 2.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_floor_ && test "$(cargo test -p ashiato-server ch30_floor_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` → rc=0（PASS・head 8a4079c）
- 2.1 `tools/check-log-private.sh` → rc=0（PASS・head 8a4079c）
- 2.1 `tools/release/check-artifacts.sh --self-test` → rc=0（PASS・head 8a4079c）
- 3.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_keep_ && test "$(cargo test -p ashiato-server st30_keep_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` → rc=0（PASS・head 8a4079c）
- 3.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server --lib st30_plan_ && test "$(cargo test -p ashiato-server --lib st30_plan_ -- --list 2>/dev/null | grep -c ": test$")" -ge 30'` → rc=0（PASS・head 8a4079c）
- 3.1 `bash -c '! grep -rn "MARGIN_DRIVE_DIVISOR\|10 % の余白" crates/server/src docs/backup-restore.md'` → rc=0（PASS・head 8a4079c）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_watch_ && test "$(cargo test -p ashiato-server ch30_watch_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'` → rc=0（PASS・head 8a4079c）
- 4.1 `tools/check-scheduled-clock.sh` → rc=0（PASS・head 8a4079c）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_storage_api_ && test "$(cargo test -p ashiato-server ch30_storage_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` → rc=0（PASS・head 8a4079c）
- 5.1 `./tools/check-openapi.sh` → rc=0（PASS・head 8a4079c）
- 5.1 `tools/check-contract-version.sh` → rc=0（PASS・head 8a4079c）
- 6.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30VideoOriginalTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30VideoOriginalTest*.xml | grep -c "<testcase ")" -ge 13'` → rc=0（PASS・head 8a4079c）
- 6.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*OriginalUploaderTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*OriginalUploaderTest*.xml | grep -c "<testcase ")" -ge 1'` → rc=0（PASS・head 8a4079c）
- 7.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30VideoBackfillTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30VideoBackfillTest*.xml | grep -c "<testcase ")" -ge 4'` → rc=0（PASS・head 8a4079c）
- 8.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30StorageNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30StorageNoticeTest*.xml | grep -c "<testcase ")" -ge 11'` → rc=0（PASS・head 2ff4dfb）
- 8.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Outage*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Outage*.xml | grep -c "<testcase ")" -ge 1'` → rc=0（PASS・head 2ff4dfb）
- 8.2 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30UnsavedVideoNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30UnsavedVideoNoticeTest*.xml | grep -c "<testcase ")" -ge 12'` → rc=0（PASS・head 8a4079c）
- 8.2 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30StorageNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30StorageNoticeTest*.xml | grep -c "<testcase ")" -ge 11'` → rc=0（PASS・head 8a4079c）
- 9.1 `scripts/quiet-run emu -- env ONLY=dev.ashiato.collector.MediaCaptureInstrumentedTest tools/android-emulator.sh` → rc=0（PASS・head 2d6ab34）
- 9.1 `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest` → rc=0（PASS・head 2d6ab34）
- 10.1 `bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/mediaStorage.test.ts'` → rc=0（PASS・head 8a4079c）
- 10.1 `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- ch30-media-storage.spec.ts'` → rc=0（PASS・head 8a4079c）
- 10.1 `bash -c 'cd web && npx vitest run'` → rc=0（PASS・head 8a4079c）
- 11.1 `scripts/quiet-run smoke -- tools/smoke.sh` → rc=0（PASS・head 8a4079c）
- 11.1 `bash -c 'grep -q "ASHIATO_MEDIA_DIR" docs/storage.md && grep -q "backup-dir" docs/storage.md && grep -q "robocopy" docs/storage.md && grep -q "icacls" docs/storage.md && grep -q "storage_low" docs/collector-contract.md'` → rc=0（PASS・head 8a4079c）
- 11.1 `tools/check-shared-appends.sh` → rc=0（PASS・head 8a4079c）
- 12.1 `python3 scripts/check_scenarios.py . ch30-store-video-originals` → rc=0（PASS・head 8a4079c）
- 12.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server'` → rc=0（PASS・head 8a4079c）
- 12.1 `cargo clippy -p ashiato-server --all-targets -- -D warnings` → rc=0（PASS・head 8a4079c）
- 12.1 `bash -c '! grep -rn "動画の原本は受け取られない\|動画を撮るとメタだけが入り原本は送られない\|大きいドライブでは 10 % の余白が効く" crates collector-android/app/src tools web/src web/e2e'` → rc=0（PASS・head 8a4079c）
- 14.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30UnsavedVideoNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30UnsavedVideoNoticeTest*.xml | grep -c "<testcase ")" -ge 18'` → rc=0（PASS・head 8a4079c）
- 14.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30VideoOriginalTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30VideoOriginalTest*.xml | grep -c "<testcase ")" -ge 14'` → rc=0（PASS・head 8a4079c）
- 14.1 `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest` → rc=0（PASS・head 8a4079c）
- 14.1 `python3 scripts/check_scenarios.py . ch30-store-video-originals` → rc=0（PASS・head 8a4079c）

## レビュー（`review/code.md`）

- 指摘 37 件（escalated 1・fixed 35・rejected 1）
- 処置の re-review: 3 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
