# CH30 — 動画の原本も自宅の原本の置き場に保存し、量を監視する

## Why

携帯の動画は、記録（撮影日時・長さ・内容ハッシュ）だけが届き、原本は携帯にしか無い。携帯から消すと動画の中身は何も残らない。
本人の言葉（2026-12-05）:「容量の目安を守ろうとしすぎて動画を保存しないのは、一番大事な『データをまとめて管理する』から外れている」。
動画の原本を写真と同じく自宅の原本の置き場に置き、量が増えても本人が先に気づいてドライブを足せるように、空きと増え方を監視して知らせる。
空きが本当に足りないときも、記録の収集と DB・サーバは止めず、原本は携帯に残して送り直す（深掘り Q1）。

## What Changes

- 携帯の収集アプリが動画の原本も送る。バイトのまま・写真と同じ通信の規則（新しく撮ったものはどの通信でも、過去ぶんは Wi-Fi のときだけ）・新しい写真 → 新しい動画 → 過去ぶんの写真 → 過去ぶんの動画の順（design D1・D2。深掘り第 2 回 Q3）
- これまでに記録だけ送った動画（実測 17 本）を、一度だけ原本の送り待ちに足す（D3）
- サーバが動画の原本を受け取り、写真と同じ置き場の並びに置き、動画の原本の欠け（端末から消えた・1 GiB を超えた など）も受ける（D1・D4）
- 原本の置き場のドライブの空きが 10 GiB を割る間は、原本の受け取りだけを「送り直せる失敗」で断る。記録・生存信号・欠けの報告の受け取りは止めない。断られた原本は携帯に残り、空きが戻れば今の送り直しの仕組みで届く（D5（仮））
- 原本とバックアップの置き場のドライブの空きを 1 日 1 回測って 60 日残し、直近 30 日の減り方でしきい値（原本を断るしきい値・バックアップが止まるしきい値）に届く日を見込み、4 つのレベル（`ok` / `soon` / `backup_stopped` / `refusing`）に分ける（D7（仮）・D8（仮））
- 読み出しのエンドポイント `GET /media/storage` を足す。稼働状況の画面に「原本の置き場」の欄を足し、空き・残り日数・年あたりの増え方と年 100 GB の目安・原本の量・送れない大きい動画の一覧を出す（D10（仮）・D11（仮））
- 携帯の収集アプリが、途切れの問い合わせと同じ契機でレベルを読み、レベルが重くなったときに OS の通知で知らせる（D9（仮）。defaults.md C8 を覆した）。1 GiB を超えて送れない動画は、携帯が見つけた走査の直後に手元で数えて（自宅に届かない間も）、送れないと分かった直後（欠けの報告が受け取られた直後）と同じ 6 時間ごとの問い合わせでもサーバの件数を読み、増えたら「自宅に保存されていない動画がある」と知らせる（D4・D16・D19（仮）。深掘り第 2 回 Q4・第 3 回 Q5・第 4 回 Q7）
- バックアップの余白を「ドライブの 10 % と 20 GB の大きい方」から 20 GB に下げる（D6（仮）。ST30 D22（仮）の反転条件）
- 置き場を別のドライブへ移す手順と、バックアップの置き場を選ぶ手順を `docs/storage.md` に書く（D14）
- 要件の FR-5（★ の動画はメタだけ）・FR-6・NFR-6 の動画の一文・§範囲外「動画の原本の保存」に、この change の spec で置き換えたことを示す 1 行を足す（D15）

## Capabilities

### New Capabilities

なし

### Modified Capabilities

- `device-collection`: 動画の原本の送りと受け取り（ADDED 2・REMOVED 2 を名前を変えて ADDED に移す・MODIFIED 2）。
  OpenSpec は MODIFIED で既存の Scenario を落とせないので、「動画の原本を送らない／受け取らない」の Scenario を持つ 2 つの Requirement は、名前を変えて書き直した（ST21・ST51 の前例）
- `data-durability`: 置き場の空きの監視と知らせ（ADDED 5）、バックアップの余白（REMOVED 1 を名前を変えて ADDED に移す）

capability の照合: 空きの監視は「原本とバックアップの置き場を守る」性質なので `data-durability`（バックアップの空きの守りと状態を返すエンドポイントがある）に置いた。稼働状況の画面と携帯の通知は、
`collection-coverage`（途切れの格子と通知）の割当だが、監視する中身は収集の途切れではないので `data-durability` の Requirement が画面と携帯の振る舞いまで持つ（前倒しの capability の作成は無い）。

## Impact

- サーバ: `crates/server/src/media.rs`（動画の受け取り・空きの下限）・`media_missing.rs`・`media_summary.rs`・新しい `storage_watch.rs`（空きの記録・見込み・レベル・口）・`backup/plan.rs`（余白）・`lib.rs`（router と監視の起動）・`docs/openapi.json`
- 携帯: `MediaScanner.kt`（動画を積む・一度きりの流し込み）・`OriginalLedger.kt`・`OriginalUploader.kt`（順・前のサーバの待ち）・新しい `StoragePoller.kt` / `StorageNotice.kt` / `UnsavedVideoNotice.kt` / `StorageNotifier.kt`・`LocationService.kt`（途切れの問い合わせと同じタイミングで空きも読む）
- 画面: `web/src/App.tsx`・新しい `MediaStoragePanel.tsx` / `mediaStorage.ts`・`web/e2e` の新しい spec
- 文書: `docs/storage.md`（新）・`docs/requirements.md`（置き換えの 1 行）・`docs/handoff/ST10.md`・`docs/handoff/ST31.md`・`docs/changes/CH30.md`
- 移行・表は足さない。送信の封筒・送信契約の版・記録の取り込み口は変えない。新しい依存は無い（空きの測り方は ST30 が入れた `sysinfo` の `disk` を使う）
- 書き換える既存の試験の印: `media_tests.rs` の「動画の原本は受け取られない」、`OriginalUploaderTest.kt`・`MediaCaptureInstrumentedTest.kt`・`tools/smoke.d/202610200900_st09-media-capture.sh` の
  「動画を撮るとメタだけが入り原本は送られない」、`st30_tests.rs`・`backup/plan.rs` の「大きいドライブでは 10 % の余白が効く」と 10 % の境の試験
- 先行: `requires: [CH29]`（原本の既定の置き場を作る）。CH29 の spec は gate 済みの a308252 から読んだ（`deps.json`）。CH29 は正典を変えない（`skip_specs`）ので、この change は正典の Requirement を直接書き換える
- 走っている change との重なり:
  - `st31-offsite-encrypted-copy`（上流で作成中。`origin/docs/st31-upstream`）: `data-durability` を ADDED で足し、余白の語を使う Scenario を持つ（「余白の分」。値には依らない）。拠点外の写しに動画の原本が載る量は `docs/handoff/ST31.md` へ申し送る（差し戻さない）
  - `st45-satellite-read-gate`: `lib.rs` の routerに触れる。衛星は`GET /media/storage` を読めない（`authorize` が衛星を断る）ので、衛星の門の対象を増やさない。`data-durability` は変えない
  - `ch21-trial-use-before-verify`: 道具の change で、重なるファイルは無い
  - `ch33-outbox-keep-until-storage-low`（上流。`origin/docs/ch33-upstream`）: `device-collection` の「画像の原本は写しを作らず、送るときに端末から読んで D-02 へ送る」を MODIFIED にする（未送信の置き場の 2 文）。この change は同じ Requirement を REMOVED にして改名した ADDED へ写す。**CH30 が先に入り、CH33 が後から合わせる**（深掘り第 3 回 Q6・design D17）: CH30 は CH33 を requires に持たず、正典の文のまま写す。CH33 は既に `requires: [CH30]` を持ち、CH30 の archive の後に MODIFIED の先を改名後の名前へ向け直す（CH33 の `review/spec.md` R18）。CH33 へ差し戻さない
