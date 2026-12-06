# CH34 settle の fix report

## 回 1（R1〜R10。2026-12-06〜07）

試験の走らせ方: PC は `cargo test -p ashiato-collector-windows`、携帯は `./collector-android/gradlew -p collector-android :app:testDebugUnitTest`、
Windows の実物は WSL から Windows 側の cargo（`C:\dev\ashiato2-rt` へ rsync → `cargo test -p ashiato-collector-windows --test runtime_windows -- --test-threads=1 too_large_toast`）。
「壊すと落ちる」は、作業ツリーのファイルを一時に書き換えて走らせ、走らせた後に元へ戻した（戻したことは `git diff` で確かめた）。

### R1（fixed 8.2）
- 足した: `collector-android/app/src/test/kotlin/dev/ashiato/collector/Ch34LocationServiceTest.kt`（Robolectric・`TestableLocationService`）。
  1) 送り先が `big`（1,500,000 バイト）を載せた要求にだけ 413 → `scheduler.fire()` 2 回 → `maintainForTest()` で常駐の文言に「送れない大きな記録 1 件」→ 起動し直し（`start()`）→ 対照の `plain` を積み 120 日進めて `maintainForTest()` → `plain` は捨てられ `big` は残り、文言に件数が出る。
  2) 同じく印を付けた後、`RetentionPolicy.overrideForTest(maxBytes = 0)` で見回り → `big` が捨てられ文言から件数が消える → 起動し直しても戻らない。
- 壊すと落ちる: A1（`Retention` の `held`）→ 1) が落ちる。A2（`heldLedger = tooLargeLedger`）→ 1)・2) が落ちる。A7（`RetentionNotifier` の `held`）→ 1)・2) が落ちる。
  `onRecordsDropped` の `tooLargeLedger.release(ids)` だけを外すと通る（送り手の `forgetTooLarge` も台帳を外す二重の経路）。両方を外すと 2) が落ちる。
- `Ch34RetentionTest.kt:218` の helper の試験はそのまま残した（部品の層の試験として）。本番の `onRecordsDropped` は 2) が通す。

### R2（fixed 3.1）
- PC `sender.rs` tests: `ch34_too_large_next_batch_halves_the_count_on_its_own`（500 B × 150 → 5,000 B × 50）、`ch34_too_large_next_batch_halves_the_bytes_on_its_own`（20,000 B × 2 → 1,000 B × 10）。
- 携帯 `Ch34SenderTest.kt`: 同じ並び（小さい行は 600 B）の 2 本。
- 壊すと落ちる: P5（`(n / 2).max(1)` → `n.max(1)`）→ 件数の試験だけ落ちる。P4（`b / 2` → `b`）→ バイトの試験だけ落ちる。A8（`maxOf(1, batch.size / 2)` → `batch.size`）→ 件数の試験だけ、A9（`bodyBytes / 2` → `bodyBytes`）→ バイトの試験だけ落ちる。

### R3（fixed D14 仮）
- spec に揃えた: `specs/desktop-collection/spec.md`・`specs/device-collection/spec.md` の 413 の Requirement に「ただし、束の先頭の 1 件だけで断られた束の本文のバイト数の半分を超えるときは、その 1 件だけの束にする」を足し、Scenario を 1 本ずつ足した。design D14（仮）・`provisional.jsonl` に載せた。
- 実装は変えず注記だけ（`sender.rs` の先頭単独の分岐、`Sender.kt` の `cutToBytes`）。飛ばす側を取らない理由は D14（半分に収まる行が無いと束が空になり、半分の規則が解けない）。
- 試験: PC `ch34_too_large_halved_batch_sends_an_oversize_head_alone`、携帯 `413の次の束で先頭の1件が半分を超えるときは…`（2 件 413 → 次は 900,002 バイトの 1 件 → それも 413 で印 → 次は 100,000 の 1 件）。携帯でも同じ形であることを試験で確かめた（code-verify は読んだだけだった）。

### R4（fixed 4.1）
- `crates/collector-windows/tests/runtime_windows.rs` に `outage_toast::ch34_too_large_toast_coexists_with_outage`。
- Windows 側で `test outage_toast::ch34_too_large_toast_coexists_with_outage ... ok`（1 passed）。`toast.rs` の `show_too_large` の札を `TAG` にすると `FAILED`（`runtime_windows.rs:1597` の待ちで panic）。Windows の複製だけを書き換え、戻した。

### R5（fixed D15 仮）・R6（fixed D15 仮）
- PC `sender.rs` の 413 の 1 件の束: `if body.len() > BATCH_BODY_FLOOR_BYTES` のときだけ `too_large` に入れる。携帯 `Sender.kt` の `tooLargeVerdict`: `if (bodyBytes > MIN_BATCH_BYTES) hold(...)`。上限は縮めず、次の契機の半分の規則も当てない（1 件の束の今の扱いのまま）。
- 再現: 直しを外した形（`if true`＝前の振る舞い）で、新しい試験（1 KB × 3 件・どの要求にも 413）が「小さな行に送らない印を付けた」で落ちる＝前は小さな行に印が付いていた。
- 試験: PC `ch34_too_large_small_single_refusal_is_not_marked`、携帯 `どの要求にも413を返す送り先で 1件まで落ちても…`（台帳の件数 0 も見る）。
- spec の 2 つの Requirement の文を「本文が 65,536 バイトを超える 1 件だけの束」に直し、以下のときの文と Scenario を足した。design D15（仮）・台帳。
- 既存の `Ch34RetentionTest` の 4 本（小さな行の 1 件の束の 413 で台帳に載せていた）が落ちたので、行の原文を 100,000 バイト（`bigRaw`）にした。

### R7（fixed 8.2）
- `ContractNotifier.kt` の `oldestUnsentDays(records, age, held = emptySet())`。`LocationService.kt` から `tooLargeLedger.ids()` を渡す。
- 試験: `Ch34RetentionTest` の `契約の版の通知の日数は 台帳に載った記録を数えず…`（台帳の 123 日の記録と 3 日の記録 → 3。台帳を渡さなければ 123。台帳の記録だけなら 0）。関数の中を前の形に戻すと落ちる。
- `LocationService` の渡し方（1 行）は試験で固定していない（関数の層だけ）。

### R8（fixed 7.1）
- `Sender.kt` の `readCandidates`: `versionRejected.firstOrNull { it !in tooLarge }`。
- 試験: `版で断られた行が当たり直しで413になって送らない印が付いても 版の待ちは続く`。前の形（`firstOrNull()`）に戻すと落ちる＝前は待つ理由から外れていた。spec に文と Scenario を足した。

### R9（fixed 4.1）
- `runtime.rs`: 送信の後に `self.beat_sender.too_large()` を読み、件数が 1 以上なら `too_large_notice::heartbeat_held_line`（`kind=heartbeat_too_large_held`・件数・バイト数・種別）をログに出す。通知は出さない（生存信号は記録ではない）。
- 試験: `ch34_notice_runtime_logs_withheld_heartbeats`（上限を超える生存信号を積み 2 契機 → 2 行・中身が出ない・通知は記録の分の 1 回だけ）。ログを出す行を止めると落ちる。

### R10（fixed 4.1）
- `too_large_notice.rs`: ファイルの覚え（`stored`）を持ち、`remember` は `stored == Some(next)` なら書かない。
- 試験: `ch34_notice_unchanged_memory_is_not_rewritten`（同じ中身を別の書き方で置いておき、変わらない契機の後も書き方が残る。変われば書く）。比べる行を外すと落ちる。

### 全体
- `cargo test -p ashiato-collector-windows`: lib `490 passed; 0 failed; 1 ignored`、ほかの test target も ok。`cargo clippy -p ashiato-collector-windows --all-targets -- -D warnings`: 警告 0。`cargo fmt --check`: 差分なし。
- 携帯 `:app:testDebugUnitTest` 全体: `BUILD SUCCESSFUL`、XML の合計 tests=955 failures=0。
- 携帯 `detekt`: HEAD（変更前）でも 78 weighted issues で落ちる（この branch の既存の違反）。この回の変更の後も 78 で、増えた違反は 0（足した試験の行の長さと import の順を直した）。
- `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit`: `scenarios: OK`。`review_triage.py --no-verdict`: `triage: OK`。
- `provisional.py check` は D14・D15 の確かめの節が無いと言う（グラフの provisional_review が書く。自分では書かない）。

## 回 2（R11・R12。2026-12-07）

### R11（fixed 8.2）
- 足した: `Ch34LocationServiceTest.kt` の `本番の配線で契約の版の通知の日数は 台帳に載った送れない記録を数えない`。`holdBig()`（`big` が 413 で台帳に載る）→ 時計を 30 日進めて `plain` を積み → 2 日進める → `contractReply = 404` → `scheduler.fire()` → `ContractWaitStore.notice.days == 2`。
- 壊すと落ちる: `LocationService.kt` の `oldestUnsentDays(outbox, ageClock::now, tooLargeLedger.ids())` から第 3 引数を外すと `台帳の記録（32 日）を数えた: ContractNotice(... days=32 ...) expected:<2> but was:<32>` で落ちた。`git checkout` で戻し、`git diff` で戻ったことを確かめた。
- `LocationService.kt` は渡しの行の上に試験の名の注記だけを足した（振る舞いは変えない）。
- 走らせた: `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*Ch34LocationServiceTest*'` → `BUILD SUCCESSFUL`（3 本）。`detekt` は 78 weighted issues のまま（前の回と同じ。足した行に違反なし）。

### R12（rejected）
- D15（仮）の「失うもの」に書いた代償そのもの。循環は有界で記録を捨てず、止める側は R5・R6 の壊れ（小さな記録に印）を戻す。反転条件は D15 にあり、確かめは provisional_review の席。コードと D15 は変えない。

## 回 3（final review の R13〜R18。2026-12-07）

### R13（fixed 9.1）
- `docs/collector-contract.md` の「413 を受けたときの扱い」: 半分の規則（2 件以上の束の 413 の次の 1 回・応答が来るまで持つ）、先頭の 1 件が半分を超えるときの例外（D14）、束の上限を起動し直すまで下げる（下限 65,536。D5）、65,536 バイト以下の 1 件の 413 には印を付けない（D15）、起動し直した後の扱い（D6）を書いた。

### R14（fixed 8.2）
- `SegmentStore.presentOf` / `Outbox.presentOf`: 識別子の集合のうち未送信に残るものを 1 件ずつ読んで返す。区切りの一覧を取れない・読めない区切りがあれば null。
- `TooLargeLedger.releaseMissing`: 台帳の識別子のうち未送信に無いものを外す。null なら何も外さず `too_large_ledger_reconcile_skipped` をログに出す。
- `LocationService.reconcileHeldLedger`: 起動（`onStartCommand` の `reconcileDestination` の後）に `runCollection`（主糸の外）で 1 度呼ぶ。
- `CollectionThreadTest` の「主糸の外へ預けた本数」を +1（台帳の見直しも `runCollection` を通る）。
- 試験: `Ch34RetentionTest` の `起動の見直しで、もう未送信に無い識別子だけが台帳から外れ、通知の件数が下がる`・`未送信を読み切れなかったときは、起動の見直しで台帳から何も外さない`、`Ch34LocationServiceTest` の `本番の配線で台帳を通らずに未送信から無くなった記録は 起動し直すと台帳と常駐の通知から外れる`。
- 壊すと落ちる: `reconcileHeldLedger()` の呼び出しを外すと、配線の試験が `4 tests completed, 1 failed` で落ちた（戻した）。

### R15（fixed 3.1）
- `sender.rs`: `self.refused = None` を POST の前から `transport.post` の `Ok` の枝へ移した（網の失敗では半分の規則を持ち続ける。携帯と同じ）。
- 試験: `ch34_too_large_halving_survives_a_network_failure`（100 件・約 100 KB の束が 413 → 半分の束が網の失敗 → 次の束も半分以下 → 応答の後は覚えた上限で 50 件を超える）。
- 壊すと落ちる: POST の前で消す形に戻すと `sender.rs:1523` の `assert_eq!(f.sent, halved)` で panicked（戻した）。

### R16（fixed 4.1）
- `sender.rs`: `too_large` を `HashMap<Uuid, (HeldReason, usize)>` にし、`Withheld.over_limit` は理由で数える。413 の行のバイト数は `body.len()`（その 1 件だけの束の本文）。上限を超える行は今どおり `len + 2`（本文）。携帯の台帳（413 は `bodyBytes`、上限超えは `2 + bytes`）と同じ定義。
- `mixed` は PC の契機ごとの 1 行に要るので残し、design D7 に種別の意味（`413` / `over_limit` / `mixed`）とバイト数の定義を書いた。
- 試験: `ch34_too_large_single_refusal_does_not_stop_the_rest` に `(w.bytes, w.over_limit) == (t.last().len(), 0)` を足した。

### R17（fixed 6.1）
- (1) `runtime.rs` `ch34_notice_runtime_restart_does_not_notify_again` に `rt2.ingest.too_large().count == 1`。
- (2) `collect.rs` `ch34_vanished_per_record_count_at_the_largest_size_fits` の下限を `n > 262_144 / 2` に直し、注記を「少なすぎない」にした。今の定数（600）で通る。
- (3) `examples/send_byte_limit_smoke.rs`: 「消えた」記録 1 件ずつが 300,000〜400,000 バイトであること、送った本文の合計が `INGEST_BODY_LIMIT_BYTES` を超えることを確かめ、外れたら rc=1。
- `scripts/verify-run 6.1` → 2 本とも PASS（`bytes=2500988 posted=2501029 rounds=3 statuses={200: 3} left=0`）。evidence.jsonl に記録された。

### R18（fixed D6）
- design D6 に「失うもの」（起動し直した後に束の上限が下がり、次に起動し直すまで戻らない。何も捨てない。携帯も同じ）と反転条件を足した。

### 走らせたもの
- `cargo test -p ashiato-collector-windows ch34` → `50 passed; 0 failed`。`cargo clippy -p ashiato-collector-windows --all-targets -- -D warnings` → 警告 0。`cargo fmt` 済み。
- 携帯 `:app:testDebugUnitTest --tests '*Ch34*' --tests '*SegmentStore*' --tests '*Outbox*'` → `BUILD SUCCESSFUL`（Ch34LocationServiceTest 4・Ch34RetentionTest 18・Ch34SenderTest 21・SegmentStoreTest 11 ほか、失敗 0）。
- 携帯 `detekt`: 78 weighted issues（前の回と同じ。足した行の違反は 0）。
- 全体: `cargo test -p ashiato-collector-windows` → lib `491 passed; 0 failed; 1 ignored`、ほかの target も ok。携帯 `:app:testDebugUnitTest` 全体 → rc=0、XML の合計 tests=959 failures=0（`CollectionThreadTest` の本数を直した後）。
- `review_triage.py --no-verdict`: `triage: OK`。

## settle（re-review 3 の後）: R19

- 変えたもの: `collector-android/app/src/main/kotlin/dev/ashiato/collector/Outbox.kt` の `presentOf` の KDoc に 3 行。
  錠を持つ間 `add` が待たされる代償（`span` と同じ型）、台帳が空なら呼ばれない（`TooLargeLedger.releaseMissing` の `held.isEmpty()`）ので
  待たされるのは 413 の行を覚えている起動だけ、錠を外すと読む間の `remove`・区切りの削除で行を「無い」と取り違えるので錠を残す、を書いた。振る舞いは変えない。
- 走らせたもの: `scripts/quiet-run compile -- ./collector-android/gradlew -p collector-android :app:compileDebugKotlin` → `BUILD SUCCESSFUL in 28s`（KDoc のみの変更）

## 回（R20・R21・R22。2026-12-07）

- R20: `LocationService.reconcileHeldLedger` が外した件数 > 0 のとき `refreshOngoingNotice()`（`maintenanceLock` の中で `notifier.update()` だけ）を呼ぶ。試験 `Ch34LocationServiceTest`「本番の配線で見直しが起動の見回りより後に済んでも 外した直後に常駐の通知から件数が消える」を追加（主糸の外の仕事を預かる `ParkingLocationService` で、起動の見回りが先に走り前の件数「1 件」が出ることをまず確かめ、預かった仕事を回した後に件数が消えることを見る）。
  - `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*Ch34*'`: rc=0（Ch34LocationServiceTest 5 本・ほか 18・21 本、failures=0）
  - 呼び出しを `Unit` に置き換えると、この試験だけ FAILED（rc=1）。戻して PASS
  - `detekt`: 78 weighted issues（変更前と同じ。増えた違反 0）
- R21: `ch34_too_large_halving_survives_a_network_failure` の最後を、`ok.last().len() > first.len() / 2`（規則が消えた）・`g.sent == 100 - f.sent`・`o.len() == 0` に置き換えた。
  - `scripts/quiet-run unit -- cargo test -p ashiato-collector-windows ch34_too_large`: 17 passed。`cargo fmt --check` OK
- R22: design D7 のログの行を「送り手まで進んだ送信の契機ごと」にし、出さない契機（送り先が無効・系統の不一致）と理由を書いた。`too_large_notice.rs` の頭の注記も揃えた（コメントだけ）。
