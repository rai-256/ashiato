# CH51 — 携帯を再起動した後、アプリを開かなくても収集を再開する

> 軽い路（`lane.json` の `reason: small`）。深掘りと合意は省いてある。何を・なぜ・どこまでは本人の決定（受け皿 #574）。
> 先行の ST27 の実装を待つため、この版は proposal だけ。specs・design・tasks は後の回で書く。

## Why

携帯を再起動すると、本人がアプリを開くまで収集が全部止まる。`BOOT_COMPLETED` を受けるのは気分の通知の予約（`FeelingReminderBootReceiver`）だけで、
収集のサービス（`LocationService`）を起こすのは `MainActivity` と、更新で入れ替わった後の `PackageReplacedReceiver` だけだからである。
その間の位置は後から取り直せず、OS の自動更新のように本人が気付かない再起動でも起きる。

## What Changes

- 携帯の起動が終わったとき（Android が `BOOT_COMPLETED` を届けたとき）、送り先が設定してあれば、アプリを開かなくても収集のサービスを起こす
- 起こし方は、更新の後の再開（正典 `distribution`「携帯の収集アプリは、更新で入れ替わった後、開かなくても収集を再開する」。ST58 D10）に揃える:

  | 権限 | 起動の後の動き |
  |---|---|
  | 裏の位置の権限がある | 位置を含めて全部の収集を再開する |
  | 位置の権限はあるが、裏の位置の権限が無い | 位置以外を再開し、位置の収集が止まっていることと、アプリを開くことを通知で 1 回知らせる。開くと位置も再開し、通知を消す |
  | 位置の権限が無い | 位置以外を再開する。この通知は出さない |

- この通知の文は再起動に合わせて別に用意する（いまの「更新の後、位置の収集が止まっています。開いてください」は再起動に合わない）。
  文言は design の仮の決定にする。通知の権限が無い端末では通知は出ないが、位置以外の収集は再開する
- 知らせが届く前に本人がアプリを開いて収集が始まっていれば、その収集をそのまま続ける

変えないもの:

- 集める種類・間隔・送り方
- 更新の後の再開と、アプリを開いたときの始め方。更新の後の通知の文も今のまま
- 毎日の気分の通知の、再起動の後の予約のし直し
- 送り先が未設定の端末では始めない。設定を「後で」で飛ばして収集だけしている端末も、再起動の後は今までどおり開くまで止まる

## Capabilities

### New Capabilities

なし

### Modified Capabilities

- `device-collection`: 「再起動の後、開かなくても収集を再開する」要求を ADDED で足す。いまある要求は変えない。
  更新の後の再開は `distribution` にあるが、それは更新の振る舞いの一部で、再起動は更新と関係なく起きるので、携帯の収集の正典に置く。
  `distribution` の要求は変えない。capability の前倒しは無い（依頼の割り当てどおり）

## Impact

- 製品のコード（`collector-android/app/src/main`）: `AndroidManifest.xml`・起動の完了を受ける受け手（新規 `BootCompletedReceiver.kt`）・
  `LocationService.kt`（起動の後に起こされたことの見分けと通知）。更新の側と印を共有するなら `PackageReplacedReceiver.kt`・`UpdateInstall.kt` も触れる
- 試験: 単体（`app/src/test`）、計測テスト（`app/src/androidTest`）、エミュレータを実際に再起動するスクリプト（新規 `tools/android-ch51-boot.sh`）と、
  それを呼ぶ `tools/android-emulator.sh`・`.github/workflows/ci.yml`。予定のパスの全部は `lane.json`
- 権限は足さない（`RECEIVE_BOOT_COMPLETED` は ST17 で宣言済み）。サーバ・API・送信の契約・移行・依存には触れない
- ST27 とは振る舞いの依存が無い（ST27 の delta は `ai-access`・`data-sensitivity`・`satellite-platform`）。ST27 の後にするのは本人が了承した着手の順。
  CH46 も `tools/android-emulator.sh` と `ci.yml` に触れる予定なので、同じ箇所の編集が重なりうる

### 確かめていないこと

- `BOOT_COMPLETED` から起こしたサービスが実際に再開するか（`activity.json` の U1）。コードを読んだだけで、エミュレータでも実機でも走らせていない。
  裏の位置の権限がある端末・無い端末の両方を、再起動を伴う試験で確かめる

### 残る限界

- 画面ロックのある端末では、`BOOT_COMPLETED` は再起動の後に一度解錠してから届く。解錠するまでの間は収集が止まったままになる。
  設定と未送信の置き場が、解錠するまで読めない領域にあるため、この change では縮めない
- 設定アプリで「強制停止」したアプリには `BOOT_COMPLETED` が届かないので、本人が開くまで再開しない
