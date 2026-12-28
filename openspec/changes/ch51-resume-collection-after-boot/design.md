# CH51 設計

## Context

- `LocationService` を起こすのは `MainActivity` と `PackageReplacedReceiver`（更新の後）だけ。`BOOT_COMPLETED` は `FeelingReminderBootReceiver` が受けるが、気分の通知しか扱わない
- 更新の後の再開（ST58 D10）は、受け手が `noBackupFilesDir/update/replaced-start` に印のファイルを置き、`LocationService.onCreate` が読んで消す。印があり裏の位置の権限が無ければ `specialUse` で起こし、`MainActivity` から開かれたら `location` に上げる
- 更新の後と再起動の後の違い: 更新では古いプロセスが必ず終わっているが、再起動の後は `BOOT_COMPLETED` より先に本人がアプリを開いていることがある（このとき `onCreate` は走らない）
- Android の公式文書（2026-12-23 に確認）: `BOOT_COMPLETED` の受信は、裏から前景サービスを始めてよい例外に入る
  （https://developer.android.com/develop/background-work/services/fgs/restrictions-bg-start ）。`BOOT_COMPLETED` から始められない種別は dataSync・camera・mediaPlayback・phoneCall・mediaProjection・microphone で、
  `location` と `specialUse` は入っていない（https://developer.android.com/about/versions/15/behavior-changes-15 ）。裏からの `location` には `ACCESS_BACKGROUND_LOCATION` が要る
  （https://developer.android.com/develop/background-work/services/fgs/service-types ）。`location` と `specialUse` を始めてよいと明記した文は無く、Android 16 の文書は読んでいない。実際に始まることは未確認で、Task 2 の再起動の試験で確かめる

## Goals / Non-Goals

**Goals:** 再起動の後、送り先が設定してあれば、開かなくても収集を再開する。

**Non-Goals:** 集める種類・間隔・送り方の変更。更新の後の再開と、画面から開いたときの始め方の変更。解錠前の収集。OS がサービスを立て直すとき（`START_STICKY`）の種別の選び方の変更。

## Decisions

### D1. 収集の再開は、気分の通知とは別の受け手 `BootCompletedReceiver` に置く

`BOOT_COMPLETED` を受ける `BootCompletedReceiver` を足し、`Config.initialize` の後に `Config.isComplete` のときだけ `LocationService` を起こす。`FeelingReminderBootReceiver` は変えない（こちらはサーバへの問い合わせを待つ）。
気分の通知が重ならないことは、既存の仕組み（`FeelingReminderWiring` のロックと `lastNotified`）で足りる見込みで、試験で固定する。

- 出所: 正典 `subjective-log`「携帯の収集アプリが 1 日 1 回、書いていない日だけ通知する」（通知の仕組みが収集を止めない）、依頼の「どこまで」
- 選ばなかった側: 既存の受け手に足す。気分の通知の失敗や待ちが収集の再開に影響する

### D2. 再起動の後に起こしたことは専用の印のファイルで渡し、`onStartCommand` でも消す

- 受け手は起こす前に `noBackupFilesDir/boot-start` を置く。更新の印とは別のファイルにし、`update/` の掃除の対象にもしない
- `onCreate` は読んで消し、`bootStart` として持つ。種別の選び方と位置の取得できる状態には `replacedStart || bootStart` を渡す（判定の関数は変えない）。両方の印があるときは更新の後として扱う（通知は spec のとおり）
- サービスが既に動いていれば `onCreate` は走らないので、`onStartCommand` の初めに残った印を消す。消さないと、後の立て直しを再起動の後と取り違える
- 起こした時の種別を持ち、`bootStart` で `specialUse` で起こしたサービスが画面から開かれ、位置の権限があれば `location` に上げる。今の `onStartCommand` のように今の権限から種別を計算し直すと、開いたその場で裏の位置を許したときに「もう `location`」と読み違えて上がらない
- 更新の後の側（`replacedStart`）にも同じ読み違いがあるが、依頼は更新の後の再開を変えないので、この change では直さない
- 画面から開かれたら、再起動の後の通知（ID 19）を常に消す（プロセスが入れ替わった後に開いた場合も消える）
- 出所: ST58 design D10（本人の答え ST58 Q8）、依頼の「利用者から見て」

起こし方ごとの動き（太字がこの change で足す行）:

| 起こし方 | 位置の権限 | 裏の位置の権限 | 種別 | 通知 |
|---|---|---|---|---|
| 画面から | あり | 問わない | `location` | 出さない |
| 更新の後 | あり | なし | `specialUse` | 更新の後の文（今のまま） |
| **再起動の後** | あり | あり | `location` | 出さない |
| **再起動の後** | あり | なし | `specialUse` | 再起動の後の文 |
| **再起動の後** | なし | 問わない | `specialUse` | 出さない |
| **再起動の後、既に動いている** | 問わない | 問わない | 変えない | 出さない |

### D3（仮）. 再起動の後の通知の文と、通知のチャンネル。起こすことを断られたときも知らせる

- 文は「再起動の後、位置の収集が止まっています。開いてください」。題は今の通知と同じ「あしあと。」。押すと `MainActivity` を開く
- サービスを裏から起こすこと自体を断られたときは「再起動の後、収集が止まっています。開いてください」を、同じ題・チャンネル・通知 ID で受け手が出す。黙っていると、本人が開くまで全部止まっていることに気付けず、依頼の「なぜ」が残る
- チャンネルは新しく `boot-waiting`（端末の設定に出る名前は「収集の再開」）。今の「更新」のチャンネルを使うと、更新の知らせを切った端末でこの通知も出なくなる
- 通知 ID は 19（今の 1〜18 と 1701 に重ならない）
- 反転条件: 本人が文・チャンネルの分け方・断られたときに知らせることに違和感を返したら直す。文とチャンネルと出す条件を替えるだけで戻せる

### D4. 断られる 2 つの場所をそれぞれ扱い、異常終了させない

- 受け手の `startForegroundService` が投げたとき: 印を消し、`Telemetry.line("boot_start_failed", …)` に例外の型名だけを残し、D3 の通知を出す
- `onCreate` の `startForeground` が `location` で投げたとき（`bootStart` のときだけ捕まえる）: 型名を残し、`specialUse` で呼び直して続ける。起こした時の種別は `specialUse` として持つので、開けば `location` に上がる
- サービスを畳む形にはしない。`startForegroundService` で起こしたサービスが `startForeground` を呼ばずに終わると、Android がアプリを落とす。`specialUse` も断られたときは防げないので、そのまま落とす（Task 2 の再起動の試験で、起きないことを確かめる）

同じプロセスで気分の通知の受け手も動くので、投げたままにすると通知の判断まで止める。


- 出所: 本人の答え ST58 Q8（位置を除いた種別で起こして、位置以外を取り続ける）、正典 `subjective-log`（再起動の後の予約）、製造準備 A-2（ログに値を出さない）

### D5. 再起動は、エミュレータを本当に再起動して確かめる

計測テストのプロセスは再起動で終わるので、`tools/android-ch51-boot.sh` が `adb reboot` をまたいで外から見る。通知の文・動作中に届いた知らせ・断られた場合・気分の通知は Robolectric で見る。
`BOOT_COMPLETED` を手で送る形は使わない（保護された broadcast で、起動直後の制限も再現しない）。

- 出所: `docs/testing.md`（携帯の振る舞いはエミュレータで見る）、`activity.json` の U1

## Risks / Trade-offs

- [`BOOT_COMPLETED` から `location` か `specialUse` で始められない] → Task 2 の試験で分かる。始められなければ、通知だけの形などに黙って変えず、上流へ返す
- [裏の位置の権限が無い端末で、再起動の後にサービスが OS に終わらされて立て直されると、印が無いので `location` で起こそうとし、位置以外の収集も開くまで止まりうる（コードを読んだだけで、起こして確かめてはいない）] → 更新の後の再開にもある限界（ST58 D10）。この change では変えない
- [CI の `android-instrumented` が再起動 4 回ぶん長くなる] → 1 回の再起動で見られることは同じ回にまとめる
