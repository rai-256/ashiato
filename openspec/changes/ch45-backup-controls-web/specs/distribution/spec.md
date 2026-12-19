## ADDED Requirements

### Requirement: 画面で変えたバックアップの設定と、インストーラのサブコマンドは、同じ設定を読み書きし、互いの値を消さない

THE SYSTEM SHALL インストーラのサブコマンド `backup-dir`・`backup-encrypt`・`offsite-dest` と、画面のバックアップの設定を変える口（`PUT /backup/settings/local`・`PUT /backup/settings/offsite`）に、拠点内の置き場・拠点内の暗号化・拠点外の保管先と rest-server のパスワードを、同じ設定のファイル（`settings\server.json`）の同じ項目で読み書きさせる。
THE SYSTEM SHALL どちらにも、書く直前に設定のファイルを読み直させ、自分の書く項目だけを置き換えさせ、ほかの項目と値を変えさせない。
WHEN インストーラのサブコマンドが値を書いてサーバのサービスを起こし直す THE SYSTEM SHALL 画面のバックアップの節に、起こし直した後はその値を出す。
THE SYSTEM SHALL 画面で変えた値を、インストーラの走らせ直しと更新で変えない。
THE SYSTEM SHALL インストーラのサブコマンドは今のまま使えるものとし、画面に同じ操作があることを理由に外さない。

導出元: CH45 依頼（今ある PC の命令（`backup-dir` など）は残す）。深掘り Q3・Q6。ST31 design D15（`server.json` はサーバも書くので、ほかの項目を読み直してから自分の項目だけを書く）。CH45 design D8。

#### Scenario: 画面で予定と送り先を変えた後に backup-encrypt を走らせても、画面の値は消えない

- **GIVEN** 画面で保管先の URL を変え、始まりの時刻を 4:00 にした
- **WHEN** `ashiato-setup.exe backup-encrypt on` を走らせ、サーバが起き直した後に `GET /backup/settings` を読む
- **THEN** 拠点内の暗号化は入っていて、保管先の URL は画面で変えた値で、始まりの時刻は 4:00 のままである

#### Scenario: backup-dir で選んだ後に、画面で暗号化を入れても置き場は変わらない

- **GIVEN** `ashiato-setup.exe backup-dir E:\keep` で置き場を選び、サーバに暗号化の鍵がある
- **WHEN** 画面で拠点内の暗号化を入れて保存し、設定のファイルを読む
- **THEN** 選んだ置き場と印の項目は `backup-dir` が書いた値のままで、拠点内の暗号化の印が入っている

#### Scenario: 画面で変えた値は、更新と走らせ直しで変わらない

- **GIVEN** 画面で置き場に `E:` を選び、保管先の URL を設定した
- **WHEN** 更新の手順で新しい版を入れ、続けてインストーラを走らせ直す
- **THEN** `settings\server.json` の選んだ置き場と印と保管先の URL は、画面で保存した値のままである

### Requirement: 走らせ直し・更新・repair・記録を残した消しと入れ直しで、バックアップの予定と入切は変わらない

THE SYSTEM SHALL バックアップの予定（増分の頻度・始まりの時刻・完全の曜日）と、拠点内と拠点外の入切と切った時刻と、残っている写しの一覧を、設定のファイルでなく、状態の置き場のバックアップの置き場（`backups\controls.json`、開発版は `backups\controls-dev.json`。状態の置き場と同じ権限で、サーバのサービスのアカウントだけが書け、それとインストールした本人だけが読める）に持つ。
THE SYSTEM SHALL インストーラ（インストール・走らせ直し・更新・`repair`・記録を残す消し）に、このファイルを書かせず、消させない。
WHEN `repair` が設定を作り直す THE SYSTEM SHALL 予定と入切を変えず、出力の案内（置き場・暗号化・保管先の選び直し）に、画面の設定のバックアップの節からも選び直せることを足す。
IF このファイルが無い THEN THE SYSTEM SHALL 既定の予定（毎日・2:00・日曜）と、拠点内も拠点外も入れている、として動く。
IF このファイルがあるのに読めない THEN THE SYSTEM SHALL 予定の組も保持だけの回も走らせず（切っているかどうかが分からないので、取る側にも取らない側にも決めない）、異常 `backup_unreadable` を返し、画面で保存し直せば読める形に書き直す。

導出元: CH45 深掘りの問いの前に決めた既定（間隔と入切は `repair` で消えない所に置く。消える項目は今の `backup-dir` と同じく `repair` の出力で選び直しを案内する）。design D1（仮）・D18（仮）。
入切を設定のファイルに置くと、`repair` で切っていたことを忘れて黙って入る、または入れていたのに既定が切りになるので、状態の置き場に置く。

#### Scenario: repair の後も、予定と入切は変わらず、案内に画面が出る

- **GIVEN** 画面で拠点外を切り、増分を 12 時間ごとにした後に、設定のファイルを退けて止まっている
- **WHEN** `ashiato-setup.exe repair` を走らせる
- **THEN** `backups\controls.json` は走らせる前と同じ中身で、出力に画面の設定のバックアップの節から選び直せる案内があり、サーバが起きた後の `GET /backup/settings` は拠点外を切り、増分を 12 時間ごとと返す

#### Scenario: 記録を残して消して入れ直しても、予定と入切は変わらない

- **GIVEN** 画面で拠点内を切り、完全の曜日を土曜にした
- **WHEN** 記録を残してサーバを消し、同じ版を入れ直した後に `GET /backup/settings` を読む
- **THEN** 拠点内は切ったままで、切った時刻も同じで、完全の曜日は土曜である

#### Scenario: 予定と入切のファイルは、サーバだけが書ける

- **WHEN** インストールした後に、`backups\controls.json` を画面で保存してから、その権限を読む
- **THEN** 書きを持つのはサーバのサービスのアカウントだけで、インストールした本人は読めて書けず、`Users`・`Authenticated Users`・`Everyone` の項目が無い

#### Scenario: 予定と入切のファイルが読めなければ、取らずに状態を読めないと返す

- **GIVEN** `backups\controls.json` が JSON として読めない中身に壊れていて、サーバが起きて 2 時間を過ぎた
- **WHEN** 予定の時刻を過ぎた後に `GET /server-alerts` を引く
- **THEN** 新しい組は無く、領域 `backup` の 1 件は種類 `backup_unreadable` である

## MODIFIED Requirements

### Requirement: 本人はインストーラのサブコマンドで、拠点内のバックアップの置き場を別のドライブ・外付けに選べる

WHEN 本人がインストーラのサブコマンド `ashiato-setup.exe backup-dir <フォルダ>` を開く THE SYSTEM SHALL 管理者の確認（UAC）を 1 回出し、そのフォルダの下に自分の系統の組の置き場（`ashiato-backups\sets`、開発版は `ashiato-backups\sets-dev`）を、無ければ作り、既定の置き場（`backups\sets`）と同じ権限を付け、新しい印（`place.json`。選ぶたびに新しく作る）を置き、置き場と印を設定（`settings\server.json`）に書いて、サーバのサービスを起こし直す。
WHEN 本人が `ashiato-setup.exe backup-dir default` を開く THE SYSTEM SHALL 設定から選んだ置き場を外し、既定の置き場（状態の置き場の `backups\sets`）に戻して、サーバのサービスを起こし直す。
IF 選ぼうとしたフォルダが、ドライブの文字で始まる絶対の場所でない・ネットワークの場所（`\\` で始まる・ネットワークのドライブ）・状態の置き場かプログラムの置き場の中にある THEN THE SYSTEM SHALL 何も作らず設定も変えずに、理由を示して rc≠0 で止まる。
IF 組の置き場に権限を付けて読み返し、既定の置き場（`backups\sets`）と同じ権限になっていない（権限を持たないファイルシステムなど） THEN THE SYSTEM SHALL この回に作ったフォルダと印だけを消し（前からあったフォルダと組は消さない）、設定を変えずに、「この置き場には権限を付けられない」と示して rc≠0 で止まる。
WHEN 置き場を選び終える THE SYSTEM SHALL 新しい置き場の場所と、前に選んでいた置き場があればその場所と「前の置き場の組は消さず、サーバはもう触らない」ことを示す。選んだフォルダが状態の置き場と同じドライブにあれば、「同じドライブです。ドライブの故障は守りません」と示す。
IF 組の置き場が前からある THEN THE SYSTEM SHALL その持ち主が管理者・SYSTEM・サーバのサービスのアカウント（画面から選んだときにサーバが作った置き場）のどれかで、権限が既定の置き場と同じ項目を持つときだけ使い、ほかの持ち主の置き場は、何も変えずに理由を示して rc≠0 で止まる。
THE SYSTEM SHALL 画面から選んだ置き場の設定（同じ `settings\server.json` の同じ鍵）を、このサブコマンドで選び直せる・既定に戻せるものとして読む。
THE SYSTEM SHALL 置き場を選ぶ口で、組を写さず・動かさず・消さない。
THE SYSTEM SHALL 走らせ直しと更新で、選んだ置き場の設定を変えない。
WHEN `repair` が設定を作り直す THE SYSTEM SHALL 選んだ置き場の設定を持たない設定を作り、「バックアップの置き場を選んでいた場合は、`backup-dir` か、画面の設定のバックアップの節で選び直してください」と示す（`repair` は設定のファイルが無いときに走るので、前に選んでいた置き場を知らない）。

導出元: FR-109（★ 2026-11-28）・FR-66・FR-67。deep.md Q8（本人の選択: 別のドライブ・外付けを選べるようにする）。design D19・D34（仮）・D36（仮）・D37（仮）。CH45 深掘り Q6・design D7。
選ぶサブコマンドをインストーラに置いたのは、設定（`settings\server.json`）はサービスだけが書け、選んだ置き場に権限を付けるのは管理者だけができると見たため（ST30 D34（仮））。★ CH45: サービスのアカウントも管理者に上がらずに置き場を作り同じ権限を付けられる（CH45 premises P1。確かさ 5）ので、画面からも選べる（data-durability「画面で拠点内の置き場をドライブから選ぶと、サーバが置き場を作り、既定の置き場と同じ権限を付けて読み返す」）。このサブコマンドはフォルダまで選ぶときと PC の前での操作のために残す（CH45 依頼）。サーバが作った置き場の持ち主はサーバのサービスのアカウントになるので、このサブコマンドはその持ち主も受ける（CH45 design D7）。
権限を付けられるかは、ファイルシステムの名前でなく、付けて読み返して決める（premises P15。FAT32 / exFAT が権限を持たないことは確かめていない）。
外付けを別の PC に挿すと、その PC の管理者は所有権を取って読める（状態の置き場と同じ形で、ほかの管理者からは守れない）。
★ ST31: 拠点内の組の暗号化を入れていれば（`backup-encrypt on`）、所有権を取って読めても、組の中身は暗号化の鍵が無ければ解けない。既定は切る（ST31 の deep.md Q1・design D6）。

#### Scenario: 別のドライブのフォルダを選ぶと、組の置き場と印ができ、サーバが起き直す

- **WHEN** 管理者の確認を通して `ashiato-setup.exe backup-dir E:\keep` を走らせる
- **THEN** `E:\keep\ashiato-backups\sets` と、その下の印 `place.json` があり、`settings\server.json` に選んだ置き場と同じ印があり、サービス `ashiato-server` は起き直して `/healthz` に 200 で答える

#### Scenario: 選んだ置き場の権限は既定の置き場と同じになる

- **WHEN** `ashiato-setup.exe backup-dir E:\keep` の後に、`E:\keep\ashiato-backups\sets` の権限を読む
- **THEN** 親から受け継がず、書きを持つのはサーバのサービスのアカウントだけで、インストールした本人は読めて書けず、`Users`・`Authenticated Users`・`Everyone` の項目が無い

#### Scenario: 権限を付けられない置き場は選ばせない

- **WHEN** 権限を読み返すと既定の置き場（`backups\sets`）と違う置き場（試験の組み立ての差し込みで読み返しを食い違わせる）で `backup-dir` を走らせる
- **THEN** rc≠0 で「この置き場には権限を付けられない」が示され、そのフォルダの下に `ashiato-backups` は無く、`settings\server.json` は走らせる前と同じである

#### Scenario: ネットワークの場所と、状態の置き場の中は選ばせない

- **WHEN** `backup-dir \\nas\keep`・`backup-dir keep`・`backup-dir C:\ProgramData\ashiato\keep`・`backup-dir "C:\Program Files\ashiato\keep"`・ネットワークのドライブ（試験の組み立ての差し込みでドライブの種類をネットワークと見せる）の `backup-dir Z:\keep` をそれぞれ走らせる
- **THEN** どれも rc≠0 で理由が示され、何も作られず、`settings\server.json` は走らせる前と同じである

#### Scenario: 選び直すと前の置き場の場所を示し、前の組は残る

- **GIVEN** `E:\keep` を選んで組が 1 つ取れている
- **WHEN** `ashiato-setup.exe backup-dir F:\keep` を走らせる
- **THEN** 出力に `F:\keep\ashiato-backups\sets` と `E:\keep\ashiato-backups\sets` の場所と、前の置き場の組は消さないことがあり、`E:\keep\ashiato-backups\sets` の組は残っている

#### Scenario: 既定の置き場に戻せる

- **GIVEN** `E:\keep` を選んでいる
- **WHEN** `ashiato-setup.exe backup-dir default` を走らせる
- **THEN** `settings\server.json` に選んだ置き場の鍵が無く、出力に既定の置き場の場所と `E:\keep\ashiato-backups\sets` の場所がある

#### Scenario: 状態の置き場と同じドライブのフォルダを選ぶと、故障を守らないことを示す

- **WHEN** 状態の置き場と同じドライブの `C:\keep` で `backup-dir` を走らせる
- **THEN** 置き場は選ばれ、出力に「同じドライブです。ドライブの故障は守りません」がある

#### Scenario: 既定の置き場から選ぶと、既定の置き場の組は残り、選んだ置き場は空で始まる

- **GIVEN** 既定の置き場に組が 2 つある
- **WHEN** `ashiato-setup.exe backup-dir E:\keep` を走らせる
- **THEN** 既定の置き場の 2 つの組は中身ごと残り、`E:\keep\ashiato-backups\sets` には印 `place.json` のほかに何も無い

#### Scenario: backup-dir の管理者に上がる起こし直しは 1 回だけ

- **WHEN** 管理者に上がっていない状態の `backup-dir E:\keep` が組む命令を読む
- **THEN** 自分を管理者として起こし直す命令はちょうど 1 つで、上がった後の段は起こし直しの命令を組まない

#### Scenario: 前に使ったフォルダを選び直すと、印は新しくなり、前の組は残る

- **GIVEN** `E:\keep` を選んで組が 1 つ取れた後に、`F:\keep` に替えた
- **WHEN** もう一度 `ashiato-setup.exe backup-dir E:\keep` を走らせる
- **THEN** `E:\keep\ashiato-backups\sets\place.json` の印は前と違い、前の組は残っている

#### Scenario: 前からある置き場で権限の読み返しが食い違っても、前の組は消さない

- **GIVEN** `E:\keep\ashiato-backups\sets` に前の組がある
- **WHEN** 権限の読み返しを食い違わせる差し込みで `backup-dir E:\keep` を走らせる
- **THEN** rc≠0 で止まり、前の組は残り、`settings\server.json` は走らせる前と同じである

#### Scenario: 更新しても、選んだ置き場の設定は変わらない

- **GIVEN** `E:\keep` を選んでいる
- **WHEN** 更新の手順で新しい版を入れる
- **THEN** `settings\server.json` の選んだ置き場と印は更新の前と同じである

#### Scenario: repair で設定を作り直すと、置き場の選び直しを示す

- **GIVEN** `E:\keep` を選んでいたが、設定のファイルを退けて止まっている
- **WHEN** `ashiato-setup.exe repair` を走らせる
- **THEN** 作り直した `settings\server.json` に選んだ置き場の鍵は無く、出力に `backup-dir` で選び直す案内がある

#### Scenario: 置き場を選んだ後に、書きの権限が残らない

- **WHEN** `backup-dir` を終えた後に、状態の置き場の権限を読む
- **THEN** 2 つのサービスのアカウントのほかに書きを持つ項目が無い

#### Scenario: 走らせ直しても、選んだ置き場の設定は変わらない

- **GIVEN** `E:\keep` を選んでいる
- **WHEN** インストーラを走らせ直す
- **THEN** `settings\server.json` の選んだ置き場と印は走らせる前と同じである

#### Scenario: 画面で選んだ置き場を、backup-dir で選び直せる

- **GIVEN** 画面で `E:` を選び、サーバが作った `E:\ashiato-backups\sets` の持ち主はサーバのサービスのアカウントで、組は無く印だけがある
- **WHEN** 既定の置き場へ戻してから、`ashiato-setup.exe backup-dir E:\` を走らせる
- **THEN** rc=0 で、`place.json` の印は新しくなり、`settings\server.json` の印と合う

#### Scenario: ほかの利用者が持ち主の置き場は、backup-dir で選ばない

- **GIVEN** `E:\keep\ashiato-backups\sets` の持ち主が、管理者でも SYSTEM でもサーバのサービスのアカウントでもない利用者である
- **WHEN** `ashiato-setup.exe backup-dir E:\keep` を走らせる
- **THEN** rc≠0 で理由が示され、その置き場の権限と中身と `settings\server.json` は走らせる前と同じである
