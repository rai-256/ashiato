# CH34 —— PC の収集アプリの送信を、サーバの本文の上限に収まる束で送る

change: `openspec/changes/ch34-collector-send-byte-limit/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D2（仮）. 束の上限は、サーバの上限の半分。送る本文をそのまま測る（C2）
- D3（仮）. 上限の値は共有の材料で固定し、サーバはコードに明示する（R8）
- D4（仮）. 「消えた」記録は件数で区切り、その件数を 1 件の最大の大きさから決める（C3）
- D5（仮）. 413 は、割った束を次の契機で送る（C4）
- D6（仮）. PC で 1 件でも送れない行は、未送信に残して送らない印を付ける（C5）
- D7（仮）. PC の知らせ方: ログは毎回、通知は新しい行に印が付いたときだけ（C6）
- D13（仮）. 携帯の送れない記録の件数は、この change では常駐の通知とログで知らせ、毎日の音つきの知らせは CH33 に申し送る
- D14（仮）. 413 の次の半分の束でも、先頭の 1 件が半分を超えるときはその 1 件だけを送る（review/code.md R3）
- D15（仮）. 1 件だけの束の 413 で送らない印を付けるのは、本文が束の下限（65,536 バイト）を超えるときだけ（review/code.md R5・R6）

全 Task の ledger に `Ruling:` の行は無い。

## Task

9 Task のうち、埋めた Task は 9 本。

残した項目:
- 10.1（人間の確認待ち（確認バッチが持つ））: 10.1 **本番の PC に正式版を入れて、溜まった記録が流れる**（D11）: CH34 の入った main で組んだ PC の収集アプリの**正式版**（本番のサーバと同じ系統）を本番の PC に入れ、

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server ch34_ && test "$(cargo test -p ashiato-server ch34_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head a5dc40c）
- 1.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server st54_'` → rc=0（PASS・head a5dc40c）
- 2.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_batch_ && test "$(cargo test -p ashiato-collector-windows ch34_batch_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` → rc=0（PASS・head 80e73a6）
- 2.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows sender::'` → rc=0（PASS・head 80e73a6）
- 3.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_too_large_ && test "$(cargo test -p ashiato-collector-windows ch34_too_large_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` → rc=0（PASS・head 4c33e24）
- 3.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows sender::'` → rc=0（PASS・head 4c33e24）
- 4.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_notice_ && test "$(cargo test -p ashiato-collector-windows ch34_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` → rc=0（PASS・head 8043013）
- 4.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows contract_notice'` → rc=0（PASS・head 8043013）
- 5.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_vanished_ && test "$(cargo test -p ashiato-collector-windows ch34_vanished_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` → rc=0（PASS・head b0dd857）
- 5.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows history::'` → rc=0（PASS・head b0dd857）
- 6.1 `scripts/quiet-run smoke -- tools/smoke.sh` → rc=0（PASS・head b85b6b0）
- 6.1 `bash -c 'grep -Fq "== Scenario: 2.5 MB ぶん溜まった未送信が、本物の取り込み口に全部受け付けられる" tools/smoke.d/202612051300_ch34-send-byte-limit.sh && cargo build -q -p ashiato-collector-windows --example send_byte_limit_smoke'` → rc=0（PASS・head b85b6b0）
- 7.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch34SenderTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch34SenderTest*.xml | grep -c "<testcase ")" -ge 14'` → rc=0（PASS・head 6f53120）
- 7.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest'` → rc=0（PASS・head 6f53120）
- 8.1 `bash -c '! grep -rqF "サーバが受け取らない記録" collector-android/app/src/main'` → rc=0（PASS・head 4151a8c）
- 8.2 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch34RetentionTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch34RetentionTest*.xml | grep -c "<testcase ")" -ge 14'` → rc=0（PASS・head 4151a8c）
- 8.2 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Retention*" --tests "*SegmentStore*" --tests "*Outbox*"'` → rc=0（PASS・head 4151a8c）
- 9.1 `bash -c 'grep -Fq "ingest-limits.json" docs/collector-contract.md && grep -Fq "1,048,576" docs/collector-contract.md && grep -Fq "413" docs/collector-contract.md'` → rc=0（PASS・head 6a725bd）
- 9.1 `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit` → rc=0（PASS・head 6a725bd）

## レビュー（`review/code.md`）

- 指摘 22 件（fixed 21・rejected 1）
- 処置の re-review: 5 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
