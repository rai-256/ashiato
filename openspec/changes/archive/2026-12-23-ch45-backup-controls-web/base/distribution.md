# distribution の書いた時点の正典（spec_merge.py snapshot。archive の 3-way の base。手で直さない）

### Requirement: 本人はインストーラのサブコマンドで、拠点内のバックアップの置き場を別のドライブ・外付けに選べる

WHEN 本人がインストーラのサブコマンド `ashiato-setup.exe backup-dir <フォルダ>` を開く THE SYSTEM SHALL 管理者の確認（UAC）を 1 回出し、そのフォルダの下に自分の系統の組の置き場（`ashiato-backups\sets`、開発版は `ashiato-backups\sets-dev`）を、無ければ作り、既定の置き場（`backups\sets`）と同じ権限を付け、新しい印（`place.json`。選ぶたびに新しく作る）を置き、置き場と印を設定（`settings\server.json`）に書いて、サーバのサービスを起こし直す。
WHEN 本人が `ashiato-setup.exe backup-dir default` を開く THE SYSTEM SHALL 設定から選んだ置き場を外し、既定の置き場（状態の置き場の `backups\sets`）に戻して、サーバのサービスを起こし直す。
IF 選ぼうとしたフォルダが、ドライブの文字で始まる絶対の場所でない・ネットワークの場所（`\\` で始まる・ネットワークのドライブ）・状態の置き場かプログラムの置き場の中にある THEN THE SYSTEM SHALL 何も作らず設定も変えずに、理由を示して rc≠0 で止まる。
IF 組の置き場に権限を付けて読み返し、既定の置き場（`backups\sets`）と同じ権限になっていない（権限を持たないファイルシステムなど） THEN THE SYSTEM SHALL この回に作ったフォルダと印だけを消し（前からあったフォルダと組は消さない）、設定を変えずに、「この置き場には権限を付けられない」と示して rc≠0 で止まる。
WHEN 置き場を選び終える THE SYSTEM SHALL 新しい置き場の場所と、前に選んでいた置き場があればその場所と「前の置き場の組は消さず、サーバはもう触らない」ことを示す。選んだフォルダが状態の置き場と同じドライブにあれば、「同じドライブです。ドライブの故障は守りません」と示す。
THE SYSTEM SHALL 置き場を選ぶ口で、組を写さず・動かさず・消さない。
THE SYSTEM SHALL 走らせ直しと更新で、選んだ置き場の設定を変えない。
WHEN `repair` が設定を作り直す THE SYSTEM SHALL 選んだ置き場の設定を持たない設定を作り、「バックアップの置き場を選んでいた場合は、`backup-dir` で選び直してください」と示す（`repair` は設定のファイルが無いときに走るので、前に選んでいた置き場を知らない）。

導出元: FR-109（★ 2026-11-28）・FR-66・FR-67。deep.md Q8（本人の選択: 別のドライブ・外付けを選べるようにする）。design D19・D34（仮）・D36（仮）・D37（仮）。
選ぶサブコマンドをインストーラに置くのは、設定（`settings\server.json`）はサービスだけが書け、選んだ置き場に権限を付けるのは管理者だけができるため（D34（仮））。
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
