# CH34 — PC の収集アプリの送信を、サーバの本文の上限に収まる束で送る

> 軽い路の申告は「当たらない」（`lane-verdict.json` の `entry`）で、通常の路（深掘りから）を通る。依頼（`docs/changes/CH34.md` の逐語）の何を・なぜ・どこまでは本人の依頼として扱う。
> 第 1 回の深掘り（Q1）は推奨の答えで先に書き、本人の答え（推奨と違う「保持の上限から外して、ずっと残す」）を写した（`deep.md`・design D10）。問わなかった細部は `defaults.md` の C1〜C9。

## Why

2026-12-01T12:23Z から、本番の PC の収集アプリの送信が 5 分ごとに失敗し続けている（`unreachable` と 413。通ったのは 200 件の束が 2 回だけ）。
PC の未送信（`outbox.jsonl`）には 7,013 行・14.5 MB が残っている。原因は、送信が件数（200 件）だけで束を切り、本文のバイト数で切っていないこと。
ブラウザ履歴の「消えた」記録は 1000 件を 1 行（約 340 KB）にまとめるので、それが 7 行並ぶと束の本文が 2.5 MB になり、サーバの `/ingest` の本文の上限 2 MiB を超える。
413 を受けても何も取り除かず、飛ばす印も付けないので、同じ束を永久に送り直す（先頭の束が後ろ全部を止める）。
携帯の収集アプリも件数だけで束を切り、413 を一時的な失敗として同じ束を送り直すので、同じ形の詰まりが起こりうる（今の携帯では詰まったまま 90 日経つと、後ろの記録まで保持の上限で捨てられる）。

## What Changes

- **PC の送信**（`crates/collector-windows/src/sender.rs`）: 束を「200 件まで、かつ本文のバイト数が束の上限（サーバの上限の半分 = 1 MiB）以下」で切る。先頭の 1 件だけで束の上限を超える（サーバの上限以下の）ときは、その 1 件だけで送る（design D2）
- **PC の 413**: 何も取り除かず、次の送信の契機で半分の件数の束を送る（同じ契機の中で送り直さない。見回りを止めないため）。1 件だけの束が 413 になった記録と、1 件でサーバの上限を超える記録は、捨てずに未送信に残したまま「送らない」印を付けて後ろを流す（design D5・D6）
- **PC の知らせ**: 送らずに残している大きな記録の件数を、ログ（件数・バイト数・種別だけ）と、件数が増えたときだけ 1 回の通知で知らせる（design D7）
- **PC の「消えた」記録**（`crates/collector-windows/src/history/fetch.rs`・`collect.rs`）: 1 行に入れる消えた訪問の件数を、1 行が 256 KiB 以下になる件数に下げる。版をまたいだやり直しで、未送信にすでにある「消えた」記録に入っている訪問を 2 行目に積まない（design D4）
- **上限の値の共有**: サーバの `/ingest` の本文の上限 2,097,152 バイトを、サーバのコードに定数として明示し（`crates/server/src/ingest.rs`・`lib.rs` の `/ingest` の経路）、PC と携帯の収集アプリが同じ値を持つ。3 つの値は共有の材料 `docs/contracts/ingest-limits.json` と突き合わせる試験で固定する（design D3）。上限の値そのものは変えない
- **携帯の送信**（`collector-android/.../Sender.kt`）: PC と同じ規則（バイトでも切る・413 で次の契機に半分・1 件で送れない記録に送らない印）を入れ、413 を「一時的な失敗として同じ束を送り直す」扱いから外す（design D9）。1 件だけで送れない記録は、未送信に残し、送れない記録の台帳（端末のファイル）に載せて、積んでからの日数（90 日の側）では捨てない。起動し直しても同じ。端末の空きを守る規則（2 GB の側）だけが掛かる（Q1 の本人の答え。design D10）。件数は常駐の通知の文言とログに出し、上限が近い知らせと常駐の未送信の日数の数えから台帳の記録を外す。毎日の音つきの知らせは CH33 に申し送る（design D13（仮））
- **縦串**（`tools/smoke.d/` の新しいファイル）: 本物のサーバに、2.5 MB ぶんの記録を積んだ PC の未送信を送り、全部が受け付けられることを確かめる
- **文書**: `docs/collector-contract.md` の送る形に、束のバイトの上限と 413 の扱いを書く。`docs/changes/CH34.md` の価値・壊してはいけないもの・完了の判定

**変えないもの**: サーバの `/ingest` の上限の値（2 MiB）と、ほかの経路の上限・`/contract` の応答の本文・送信の封筒と送信契約の版・1 回の束の件数の上限（200 件）・送る間隔（5 分）・受理された分だけを取り除く規則・426 / 401 / 読めない応答で何も取り除かない規則・版で断られた行の待ち方・携帯の続けて送る規則と保持の上限（90 日・2 GB。90 日の側は送れない記録の台帳に載った記録を除く —— Q1）・PC の未送信に上限を置かないこと・今積まれている「消えた」記録（区切り直さない）。

**この change に入れないもの**（依頼の調査が別に挙げたもの。`defaults.md` C1）: 記録が届かない状態をサーバ側で知らせること・異常終了の後の起動・サーバの 413 のログ。

## Capabilities

### New Capabilities

なし。

### Modified Capabilities

- `desktop-collection`: PC の収集アプリの送信の束の切り方・413 の扱い・送らずに残す大きな記録の知らせ・「消えた」記録 1 行の大きさ（ADDED）。
  MODIFIED は 3 つ: 「PC 側の収集は到達できない間の記録を保持する」（送らない印の記録は届くようになっても送らずに保持する）・
  「PC は契約の版で記録を手元に残している間、通知で…知らせる」（日数の数えから送らない印の行を外す）・
  「一度取った訪問がブラウザから消えていたら、消えた事実が残る」（区切りの件数の違う版をまたぎ、前の版の記録を送り終えた後に止まった場合を、やり直しで 2 件目を残さない規則から除く。design D4）
- `device-collection`: 携帯の収集アプリの送信の束の切り方・413 の扱い・1 件でも送れない記録の扱い（Q1）・知らせ（ADDED）。
  MODIFIED は 1 つ: 「到達できるとき未送信の記録をまとめて送る」（「1 回の送信に載る件数」は件数の上限 200 件を指す・413 は一時的な失敗の枝から外す）
- `record-envelope`: 取り込み口の本文の上限 2 MiB（ADDED。値は変えず、ちょうどは通り +1 バイトは 413）

`docs/changes/CH34.md` の front matter の `capability` にも同じ 3 つを書く。

## Impact

- **コード**: `crates/collector-windows/src/sender.rs`（束の切り方・413・送らない印）・`runtime.rs`（知らせの組み込み）・`toast.rs`（通知の札）・新しい `too_large_notice.rs`（知らせた件数の状態のファイル）・`history/fetch.rs` と `history/collect.rs`（「消えた」記録の区切りとやり直しの手当て）・`examples/`（縦串の道具）・
  `crates/server/src/ingest.rs`（上限の定数）・`crates/server/src/lib.rs`（`/ingest` の経路に上限を明示）・新しい `crates/server/src/ch34_tests.rs`・
  `collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt`・`LocationFix.kt`（定数）・`Retention.kt`（90 日の側から台帳の記録を外す・知らせの数え）・`SegmentStore.kt` と `Outbox.kt`（飛ばす識別子を受ける `dropHead`）・新しい `TooLargeLedger.kt`（送れない記録の台帳）・常駐の通知の文言の組み立て・`app/src/test` の新しい試験・`docs/handoff/CH33.md`（申し送り）・
  `docs/contracts/ingest-limits.json`（新しい）・`docs/collector-contract.md`・`tools/smoke.d/<時刻>_ch34-send-byte-limit.sh`（新しい）・`tools/smoke.d/README.md`（名前の形に change の行）
- **API**: 変えない。`/ingest` の上限の値は今の axum の既定と同じ 2,097,152 バイトで、明示するだけ。`/contract` の応答も変えない（逐語の試験 `st54_tests.rs` がそのまま通る）
- **データ**: 移行なし。PC と携帯の未送信の行の形も変えない（旧版で読めずに退避される心配が無い）。送る側の「送らない」印はメモリだけに持つ。PC に知らせた件数の状態のファイルが 1 つ、携帯に送れない記録の台帳のファイル `too-large-held.json` が 1 つ増える
- **運用**: 今の詰まりは、正式版の系統で本番のサーバと同じ系統の PC の収集アプリを入れれば、同じ `outbox.jsonl` を読んで流れる（design D11）。溜まった 7,013 行は件数の上限と 5 分の間隔で少なくとも 36 回（約 3 時間）かかる
- **走っている change との重なり**:
  - `st45-satellite-read-gate`: `crates/server/src/lib.rs` の router に衛星の読む経路を足す。この change は `/ingest` の 1 行に上限の層を付けるだけで、同じ行には触れない見込み。後から merge する側が合わせる
  - `ch29-create-default-dirs`: サーバの `service.rs`・`media.rs`。重ならない
  - `ch21-trial-use-before-verify`: ハーネスと道具。重ならない
  - `ch33-outbox-keep-until-storage-low`（`origin/docs/ch33-upstream`。仕様は合意済み・main に未着）: 携帯の保持の上限と上限の知らせを置き換える（正典の 2 つの Requirement を REMOVED）。この change はそれを MODIFIED にせず ADDED の例外として書き、どちらが先に archive しても成り立たせる。コード（`Retention.kt`・常駐の通知）は後から merge する側が合わせ、CH33 へは台帳と件数の知らせを申し送る（design D10・D12・D13（仮））
- **携帯の変更が大きく PC の直しの提供を遅らせると分かったら、携帯を別の change に分ける**（design D9 の反転条件。PC が今も止まっているので、tasks は PC を先に並べる）
