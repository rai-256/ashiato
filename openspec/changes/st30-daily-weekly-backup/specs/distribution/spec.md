## ADDED Requirements

### Requirement: インストールと更新は、毎日の増分に要る DB の設定と写しを取る役割を整える

WHEN インストーラが DB を初めて作る、更新の手順を進める、または同じ版で走らせ直す THE SYSTEM SHALL DB の設定に変更の要約を取る設定（`summarize_wal = on`）が無ければ、今の配布の設定の塊とは別の印（`# ashiato backup settings`）の塊で足す。
THE SYSTEM SHALL 写しを取るだけの役割 `ashiato_backup`（`REPLICATION` と `LOGIN` を持ち、管理者でなく、役割を作れず、どの役割も継がず、記録の表の権限を持たない）が無ければ作る。
THE SYSTEM SHALL `ashiato_backup` の合言葉を OS の暗号の乱数で作り、状態の置き場の `settings\server.json` に書き終えてから、DB の役割を作るか合言葉を替える（途中で落ちても「合言葉はあるのに役割が無い」側に倒れ、走らせ直しで揃う）。
IF `ashiato_backup` があり、`settings\server.json` にその合言葉が無い THEN THE SYSTEM SHALL 新しい合言葉を作って設定に書いてから、役割の合言葉をそれに替える。
THE SYSTEM SHALL 既に `ashiato_backup` と設定の合言葉が揃っていれば、作り直さず上書きしない。
THE SYSTEM SHALL 実行時の役割 `ashiato_app` に `REPLICATION` を与えない。
WHEN 更新の手順か走らせ直しで、管理者として DB に繋ぐために一時の接続の規則で DB を起こした THE SYSTEM SHALL 終わる前に一時の接続の規則のファイルを消し、DB をいつもの接続の規則と待ち受けで起こし直す。
THE SYSTEM SHALL 自分の系統の組の置き場（状態の置き場の `backups\sets`、開発版は `backups\sets-dev`）を、状態の置き場の権限で作る。
IF 更新の手順・同じ版の走らせ直し・記録を残したまま消した後の入れ直しで、インストーラを走らせた（管理者に上がった）利用者の名前を、一時の DB に管理者として入る対応表の文字（Windows の ANSI のコード頁）で表せない THEN THE SYSTEM SHALL DB の設定・写しを取る役割・設定の合言葉に触らず、一時の接続の規則も作らず、理由と「前に整っていなければ、この PC のバックアップは取れない」ことを警告として示して、更新・走らせ直し・入れ直しをそのまま続ける（前の版へ戻さない。前に整っていた設定と役割はそのまま使う）。

導出元: FR-66・FR-109・FR-110。ST30 deep.md Q2（推奨）・Q15（本人の選択: 警告を出して続け、仕様にこの場合を書き足す）。premises P2・P10・P13（変更の要約は既定で切れていて、今のインストーラは設定の塊を 1 回しか足さない。管理者の合言葉は保存しないので、サーバは自分で設定も役割も作れない。`replication` の接続の規則は `initdb` の既定にある）。
物理の写しは全部の表を読めるので、表の権限を絞った実行時の役割と分ける。
名前を表せない利用者の IF は FR-66・FR-67 の ★ 2026-12-02 の例外（その PC では、表せる名前の管理者で走らせ直すまでバックアップが取れない）。DB を作る初めてのインストールは対応表を通らないので当たらない。`repair` は同じ理由で止まる（正典 distribution）。design D56。

#### Scenario: 初めてのインストールで、変更の要約が有効になる

- **WHEN** 配る zip から初めてインストールし、DB の `summarize_wal` を読む
- **THEN** `on` である

#### Scenario: 写しを取る役割は複製だけを持ち、表の権限を持たない

- **WHEN** 初めてインストールした後に、`ashiato_backup` の属性と、記録の表への権限を読む
- **THEN** `ashiato_backup` は `REPLICATION` と `LOGIN` を持ち、管理者でなく役割を作れず、どの役割も継がず、記録の表に権限を持たない

#### Scenario: 写しを取る役割の合言葉は設定にあり、それで複製の接続が通る

- **WHEN** 初めてインストールした後に、`settings\server.json` の `ashiato_backup` の合言葉で DB の複製の接続を求める
- **THEN** 接続は通る

#### Scenario: 実行時の役割は複製の権限を持たない

- **WHEN** インストールした後に、`ashiato_app` の属性を読む
- **THEN** `ashiato_app` は `REPLICATION` を持たない

#### Scenario: 写しを取る役割の合言葉は、インストールごとに違う

- **WHEN** 写しを取る役割の合言葉を作る関数を 2 回呼ぶ
- **THEN** 2 つの合言葉は違い、どちらも 32 文字以上である

#### Scenario: ST30 より前のインストールを更新すると、設定と役割が足される

- **GIVEN** 変更の要約の設定と `ashiato_backup` の無い、前の版のインストール
- **WHEN** ST30 を含む版のインストーラで更新する
- **THEN** DB の `summarize_wal` は `on` で、`ashiato_backup` があり、`server.json` の合言葉で複製の接続が通る

#### Scenario: ST30 より前のインストールを更新しても、記録は変わらない

- **GIVEN** 記録の件数と中身の指紋を控えた、前の版のインストール
- **WHEN** ST30 を含む版のインストーラで更新する
- **THEN** 記録の件数と中身の指紋は控えと同じである

#### Scenario: 役割はあるのに合言葉が無いと、新しい合言葉で揃え直す

- **GIVEN** `ashiato_backup` を作った直後に止まる差し込み（試験の組み立ての差し込み）で、合言葉が設定に無い形にしたインストール
- **WHEN** インストーラを走らせ直す
- **THEN** `server.json` に `ashiato_backup` の合言葉があり、それで複製の接続が通る

#### Scenario: 走らせ直しても、写しの役割の合言葉と設定の塊は増えも変わりもしない

- **WHEN** インストールした後に `server.json` の `ashiato_backup` の合言葉と `postgresql.conf` の印の数を控え、インストーラをもう一度走らせる
- **THEN** 合言葉は控えと同じで、`# ashiato backup settings` の印は 1 つだけである

#### Scenario: 更新と走らせ直しの後に、合言葉なしの入口と一時の番号が残らない

- **WHEN** 前の版から更新した後と、もう一度走らせ直した後に、DB の接続の規則と待ち受けの番号を読む
- **THEN** どちらの後も、接続の規則に `scram-sha-256` でない行（`sspi`・`trust`）が無く、一時の接続の規則のファイルが無く、DB の待ち受けは `127.0.0.1:55400` だけである

#### Scenario: 利用者名を表せない管理者で前の版から更新すると、警告を出して写しの役割を整えずに続ける

- **GIVEN** 変更の要約の設定と `ashiato_backup` の無い、前の版のインストールで、走らせた利用者の名前を対応表の文字で表せない（試験の組み立ての差し込みで、その名前と見せる）
- **WHEN** ST30 を含む版のインストーラで更新する
- **THEN** 更新は終了コード 0 で終わり、出力に表せない理由と「この PC のバックアップは取れません」の警告があり、サーバのサービスは新しい版で動き、`ashiato_backup` は無く、`postgresql.conf` に `# ashiato backup settings` の印は無く、`server.json` に `ashiato_backup` の合言葉は無く、一時の接続の規則のファイルは無い

#### Scenario: 写しの役割の合言葉は出力とログに出ない

- **WHEN** インストーラの端末の出力と状態の置き場のログを全部読み、`ashiato_backup` の合言葉の値を探す
- **THEN** 見つからない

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
外付けを別の PC に挿すと、その PC の管理者は所有権を取って読める（状態の置き場と同じ形で、ほかの管理者からは守れない。拠点内の組は暗号化しない）。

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

## MODIFIED Requirements

### Requirement: インストーラは DB の 3 つの役割を作り、インストールのときだけ移行を当てる

WHEN インストーラが DB を初めて作る THE SYSTEM SHALL 管理者・表の所有者・実行時の 3 つの役割を作り、表の所有を表の所有者へ移し、実行時の役割から管理者と所有者の権限を外す（開発の DB の役割と同じ形）。
WHEN インストーラが走る THE SYSTEM SHALL サーバの移行（`ashiato-server migrate`）を表の所有者で当て、移行の前の退避を状態の置き場の `backups\pre-migrate` に、同梱の `pg_dump` で取る（更新の手順では、その下のこの回のための空の置き場に取る）。
IF 初めてのインストール（前の版の無いインストール）で移行が失敗する THEN THE SYSTEM SHALL サーバのサービスを開始せず、移行の失敗とログの場所を示して止まる。
IF 更新の手順で移行が失敗する THEN THE SYSTEM SHALL 「更新の移行が落ち、この回の退避があれば…」と「この回の退避が無いとき…」に従って前の版で起こし直す。
THE SYSTEM SHALL サーバのサービスが起きるたびには移行を当てない（移行を当てるのはインストールと更新のときだけ）。
THE SYSTEM SHALL 移行の前の退避の置き場と `pg_dump` を、作業の場所や PATH に頼らず、絶対の場所で渡す。

導出元: FR-108・FR-109。C7 / C11 / review/deep.md R7。申し送り K1（`migrate_backup.rs` の既定は作業の場所からの相対で、サービスの作業の場所は `C:\Windows\System32`）。
版の食い違いは、サーバが起動の時に止める（ST48。正典 distribution）。
★ ST30: 写しを取るだけの 4 つ目の役割 `ashiato_backup` は、この 3 つとは別に「インストールと更新は、毎日の増分に要る DB の設定と写しを取る役割を整える」が作る。3 つの役割の形は変えない。
★ ST58: 更新の手順でも移行を当て、退避はこの回のための置き場に取る。移行の失敗で止まるのは初めてのインストールだけで、更新では前の版へ戻す（FR-119。design D1・D2）。

#### Scenario: 配る形に移行を当ててサーバが起きる

- **WHEN** 配る zip からインストールする
- **THEN** 記録の DB の版の記録に、サーバが知っている全部の移行の版が並び、サーバは実行時の役割の検査を通って起き、`/healthz` に 200 で答える

#### Scenario: 実行時の役割は管理者でも表の所有者でもない

- **WHEN** インストールした後に、実行時の役割 `ashiato_app` の属性と、記録の表の所有者を読む
- **THEN** `ashiato_app` は管理者でなく、どの役割も継がず、記録の表の所有者は `ashiato_owner` である

#### Scenario: 移行の前の退避は状態の置き場に、同梱の pg_dump で取られる

- **WHEN** 移行の前の退避の置き場の指定と PATH の `pg_dump` を持たない環境でインストールする
- **THEN** 退避のファイルが `C:\ProgramData\ashiato\backups\pre-migrate` の下にでき、`C:\Windows\System32` の下には何もできない

#### Scenario: 移行が失敗すると、サーバのサービスを開始せずに止まる

- **WHEN** 当たらない移行を差し込んだ配布物（試験の組み立ての差し込み）で、前の版の無い PC に初めてインストールする
- **THEN** インストーラは rc≠0 で移行の失敗とログの場所を示して止まり、`ashiato-server` は実行中でない

#### Scenario: サービスの起動では移行を当てない

- **WHEN** インストールした後に、版の記録の行の数を数え、`ashiato-server` を止めて開始し、もう一度数える
- **THEN** 2 つの数は同じである

### Requirement: インストールを走らせ直すと足りないものだけを足し、既にある DB・秘密・設定を上書きしない

WHEN 入っている版と同じ版のインストーラをもう一度走らせる THE SYSTEM SHALL 既にある DB・秘密・設定・画面の合言葉を上書きせず、足りないもの（サービス・置き場・権限・プログラム・毎日の増分に要る DB の設定の塊と、写しを取る役割とその合言葉）だけを足す。
WHEN 入っている版と違う版のインストーラを走らせる THE SYSTEM SHALL 何も替えずに止まるのではなく、更新の手順（「サーバのインストーラは、入っている版と違う版で走らせると…」）に入る。
WHEN 「更新の途中」の印が残ったインストールの上で走らせる THE SYSTEM SHALL 走らせ直しの段より先に、印の段に従って片づける（待ち受けを確かめる前の段なら前の版へ戻し終え、待ち受けを確かめた後の段なら戻さずに更新の残りを進める。「更新や戻しが途中で止まっても…」）。
WHEN 更新係の無い前のインストールの上で走らせ直す THE SYSTEM SHALL 更新係のサービスと置き場と権限を足し、更新の確認を有効にする。
THE SYSTEM SHALL 走らせ直しで、更新係の切った印（`enabled: false`）と確かめた記録を上書きせず、切ってある確認を入れ直さない。
THE SYSTEM SHALL 秘密を設定に書き終えてから DB を作る（途中で落ちても「秘密はあるのに DB が無い」側に倒れ、走らせ直しで DB を作れる）。
IF DB はあるのに秘密が無い THEN THE SYSTEM SHALL 何も書き換えず、DB と秘密が食い違っていることと状態の置き場の場所と、出口のインストーラの `repair` の口を示して止まる。
WHEN 前のインストールが画面の合言葉を決める前に終わっていた THE SYSTEM SHALL 走らせ直しで、画面の合言葉を決める段からやり直す。

導出元: FR-108・FR-110・FR-111。C10 / review/deep.md R5。
★ ST30: 走らせ直しで、毎日の増分の設定の塊（印 `# ashiato backup settings`）と `ashiato_backup` とその合言葉が無ければ足す。あるものは上書きしない（「インストールと更新は、毎日の増分に要る…」）。
★ ST57: 更新係を足す・切った確認を戻さない（聞かない既定 C7）。
★ ST58: 違う版のインストーラは更新の手順に入る（今までは別の版のファイルがあれば何も替えずに止まった。premises P10）。同じ版の走らせ直しは変えない。
上書きすると DB に繋げなくなり、収集アプリの資格情報も切れる。DB があるのに秘密が無いまま止まっている間、携帯の未送信は上限（90 日・2 GB。FR-9）に向かって溜まるので、記録を残したまま戻る出口を `repair` の口に置く（design D10・D27。深掘り Q8）。

#### Scenario: 走らせ直しても秘密と DB は変わらない

- **WHEN** インストールした後に、設定のファイルの指紋と記録の件数を控え、インストーラをもう一度走らせる
- **THEN** 設定のファイルの指紋と記録の件数は控えと同じで、2 つのサービスは実行中である

#### Scenario: DB を作る途中で落ちても、走らせ直しで DB ができる

- **WHEN** DB を作る段で止まる差し込み（試験の組み立ての差し込み）でインストーラを走らせ、差し込みを外してもう一度走らせる
- **THEN** 2 回目で DB ができ、1 回目に作った秘密でサーバが起きる

#### Scenario: DB はあるのに秘密が無いと、何も書き換えずに止まる

- **WHEN** インストールした後に設定のファイルを退け、インストーラをもう一度走らせる
- **THEN** インストーラは rc≠0 で DB と秘密の食い違いと状態の置き場の場所と `repair` の口を示して止まり、DB の置き場の中身と記録の件数は変わらない

#### Scenario: 合言葉を決める前に閉じたら、走らせ直しで合言葉の段からやり直す

- **WHEN** 画面の合言葉を決める段でインストーラを閉じ、もう一度走らせる
- **THEN** 2 回目は DB と秘密を作り直さずに、画面の合言葉を決める段を出す

#### Scenario: 更新係の無いインストールを走らせ直すと、更新係が足される

- **GIVEN** 更新係のサービスと置き場の無い、前の版のインストール（試験の組み立ての差し込みで更新係を消した形）
- **WHEN** インストーラをもう一度走らせる
- **THEN** サービス `ashiato-updater` が開始の種類「自動」で登録され、更新係の置き場ができ、DB と設定のファイルの指紋は控えと同じである

#### Scenario: 切った更新の確認は、走らせ直しでも切ったまま

- **GIVEN** `update-check off` で切ったインストール
- **WHEN** インストーラをもう一度走らせる
- **THEN** 切った印は `enabled: false` のままで、サービス `ashiato-updater` の開始の種類は「無効」のままである

### Requirement: DB はあるのに秘密が無くて止まったら、インストーラの `repair` の口で記録を残したまま動かし直せる

WHEN 利用者がインストーラを `repair` の口で開く THE SYSTEM SHALL 管理者の確認を 1 回出す。
WHILE DB の置き場に DB があり、設定のファイルが無い THE SYSTEM SHALL `repair` の口で、2 つのサービスを止め、秘密（DB の 3 つの役割の合言葉・写しを取る役割 `ashiato_backup` の合言葉・API の合言葉・ログインの印の鍵）を作り直し、DB の 3 つの役割と `ashiato_backup` の合言葉を新しい秘密に替えてから設定に書き（`ashiato_backup` が無ければ作り）、2 つのサービスを開始し、インストールの最後と同じ検査で画面の合言葉を決めさせる。
THE SYSTEM SHALL `repair` の口で、記録の行・移行の記録・原本・書き出しを書き換えない。
WHEN `repair` の口が終わる THE SYSTEM SHALL API の合言葉が変わったので収集アプリの繋ぎ直しが要ることと、その手順の場所（`docs/install.md`）を、秘密の値を出さずに示す。
IF `repair` の口を開いたときに設定のファイルがあるか DB が無い THEN THE SYSTEM SHALL 何も書き換えずに rc≠0 で終わり、走らせ直しか `password` の口を示す。
THE SYSTEM SHALL 管理者の確認を通らない利用者に、`repair` をさせない。
THE SYSTEM SHALL `repair` で、前のインストールの本人を変えない（設定のファイルが無いので、本人は状態の置き場の権限から読む）。

導出元: FR-108・FR-110・FR-111。深掘り Q8（本人の選択: この Story で出口を作る）。design D27。
★ ST30: 作り直す秘密に `ashiato_backup` の合言葉を足した。バックアップの組から DB を戻した後も、設定のファイルを退けてから `repair` で役割の合言葉と設定を揃え直す（`docs/backup-restore.md`）。
出口が無いと、元に戻す手は DB の置き場を消して入れ直すこと（記録を全部捨てる）しかない。役割の合言葉を替え終えてから設定を置くので、途中で落ちても「DB はあるのに秘密が無い」のまま、もう一度 `repair` できる。

#### Scenario: 設定を退けて止まった後に repair すると、記録を残したままログインできる

- **WHEN** インストールして記録を 1 件入れ、記録の件数と中身の指紋を控え、設定のファイルを退けて走らせ直しが止まった後に、インストーラを `repair` の口で開いて新しい画面の合言葉を決める
- **THEN** 2 つのサービスは実行中で、新しい合言葉で画面にログインでき、記録の件数と中身の指紋は控えと同じで、前の記録が読み出しに出る

#### Scenario: repair の後は前の API の合言葉では送れず、繋ぎ直しの案内が出る

- **WHEN** `repair` の前の API の合言葉を控え、`repair` を終えてから、控えた合言葉と新しい設定の合言葉でそれぞれ記録の送信を求める
- **THEN** 控えた合言葉の求めは 401 で断られ、新しい合言葉の求めは通り、`repair` の出力に収集アプリの繋ぎ直しが要ることと `docs/install.md` があり、秘密の値は無い

#### Scenario: 止まった状態でなければ repair は何も変えずに終わる

- **WHEN** インストールを最後まで終えた後に（設定のファイルがある）、インストーラを `repair` の口で開く
- **THEN** インストーラは rc≠0 で `repair` が要らないことと走らせ直しか `password` の口を示して終わり、設定のファイルの指紋と記録の件数は変わらず、前の合言葉でログインできる

#### Scenario: repair の後に合言葉なしの入口と一時の番号が残らない

- **WHEN** 設定のファイルを退けて `repair` を終えた後に、DB の接続の規則と待ち受けの番号を読む
- **THEN** 接続の規則に `scram-sha-256` でない行（`sspi`・`trust`）が無く、一時の接続の規則のファイルが無く、DB の待ち受けは `127.0.0.1:55400` だけである

#### Scenario: 別の管理者が repair しても、本人は変わらない

- **WHEN** 利用者 A を本人にしてインストールし、設定のファイルを退けた後に、別の管理者 B が `repair` を走らせる
- **THEN** 状態の置き場の読みを持つのは A のままで B の項目は無く、作り直した設定の本人は A である

#### Scenario: repair の途中で落ちても、もう一度 repair できる

- **WHEN** 設定のファイルを退けた後に、役割の合言葉を替える段で止まる差し込み（試験の組み立ての差し込み）で `repair` を走らせ、差し込みを外してもう一度 `repair` を走らせる
- **THEN** 1 回目の後の走らせ直しは DB と秘密の食い違いを示して止まり、2 回目の `repair` の後は 2 つのサービスが実行中で、記録の件数は変わらない

#### Scenario: repair の後に、写しを取る役割の合言葉が設定にあり、それで繋げる

- **WHEN** 設定のファイルを退けて `repair` を終えた後に、設定のファイルの `ashiato_backup` の合言葉で DB の複製の接続を求める
- **THEN** 接続は通り、その合言葉は `repair` の前の合言葉と違う

### Requirement: サーバの Windows の配布物は、インストーラと、版と指紋を固定した PostgreSQL の要るものだけを持つ

THE SYSTEM SHALL サーバの Windows の配布物（`ashiato-server-<版番号>-windows-x86_64.zip`）に、サーバ・更新係（`ashiato-updater.exe`）・インストーラ（`ashiato-setup.exe`）・同梱の PostgreSQL 17 を入れ、インストーラと更新係とサーバの組み立ての印の版番号をそろえる。
THE SYSTEM SHALL 同梱の PostgreSQL を、版と内容の指紋（SHA-256）を固定した公式の Windows 向けの zip から取り、指紋が違えば配布物を組まない。
THE SYSTEM SHALL 同梱の PostgreSQL から、動かすのに要るもの（サーバ・`initdb`・`pg_ctl`・`psql`・`pg_dump`・`pg_restore`・`pg_isready`・`pg_basebackup`・`pg_combinebackup`・`pg_verifybackup` と、その DLL・`lib`・`share`）と許諾の文だけを入れ、管理画面（pgAdmin）・StackBuilder・開発用の見出しと文書を入れない。
THE SYSTEM SHALL Linux の配布物の中身を変えない。
THE SYSTEM SHALL 試験のための差し込みと、起こした命令の記録を、試験の組み立てでだけ読み、配る組み立てのインストーラと更新係とサーバには持たせない。

導出元: FR-108（同梱するのは要るものだけ・版が配布物で固定される）・FR-132。C12 / C13。premises P5（EDB の zip は展開で 889 MB、うち 706 MB が pgAdmin）。
★ ST30: 毎日の増分と組み直しの道具 `pg_basebackup`・`pg_combinebackup`・`pg_verifybackup` を足した（同じ EDB の zip にある）。一覧に、既に入れていた `pg_restore`・`pg_isready`（ST58・ST55）も書き足して実物に合わせた（`tools/release/pgsql.lock`）。
★ ST57: 更新係の実行ファイルを足した（FR-112）。Linux の配布物は変えない（聞かない既定 C10）。
許諾の一覧（FR-127）への統合は ST53（`docs/handoff/ST53.md`）。

#### Scenario: Windows の配布物にインストーラと PostgreSQL が入り、管理画面は入らない

- **WHEN** 配る形でサーバの Windows の配布物を組み、zip の目録を読む
- **THEN** `ashiato-server.exe`・`ashiato-updater.exe`・`ashiato-setup.exe`・`pgsql\bin\postgres.exe`・`pgsql\bin\initdb.exe`・`pgsql\bin\pg_ctl.exe`・`pgsql\bin\psql.exe`・`pgsql\bin\pg_dump.exe`・`pgsql\bin\pg_basebackup.exe`・`pgsql\bin\pg_combinebackup.exe`・`pgsql\bin\pg_verifybackup.exe` と PostgreSQL の許諾の文があり、`pgAdmin 4`・`StackBuilder`・`include`・`doc` の下のものと PC の収集アプリ（`ashiato-collector`）は無い

#### Scenario: インストーラとサーバの版番号はそろう

- **WHEN** 版番号 `0.4.0-beta.1` を渡して Windows の配布物を組み、`ashiato-setup.exe` と `ashiato-updater.exe` と `ashiato-server.exe` の組み立ての印を読む
- **THEN** どの印も `0.4.0-beta.1+` で始まる

#### Scenario: 同梱する PostgreSQL の指紋が違えば組まない

- **WHEN** 固定した指紋と違う中身の PostgreSQL の zip（試験の組み立ての差し込み）で Windows の配布物を組む
- **THEN** 組み立ては rc≠0 で指紋が違うことを示して落ち、配布物はできない

#### Scenario: 配る組み立ては試験の差し込みを持たない

- **WHEN** 配る形でサーバの Windows の配布物を組み、`ashiato-setup.exe` と `ashiato-updater.exe` と `ashiato-server.exe` の中の文字列を読む
- **THEN** 試験の差し込みの名前（`ASHIATO_SETUP_TEST_`・`ASHIATO_SERVICE_TEST_`・`ASHIATO_UPDATER_TEST_`）が無い

#### Scenario: Linux の配布物は PostgreSQL を持たない

- **WHEN** 配る形でサーバの Linux の配布物を組み、目録を読む
- **THEN** `pgsql` も `ashiato-setup` も `ashiato-updater` も無い

### Requirement: サーバのインストールは、管理者の確認を 1 回だけ出し、同梱の PostgreSQL とサーバを自動で起きるサービスにする

WHEN 利用者がサーバの Windows の配布物を展開してインストーラ（`ashiato-setup.exe`）を開く THE SYSTEM SHALL 管理者の確認（UAC）を 1 回だけ出し、それ以上の確認を出さずにインストールを終える。
THE SYSTEM SHALL プログラム（サーバ・更新係・インストーラ・同梱の PostgreSQL）をプログラムの置き場（`C:\Program Files\ashiato`）に、状態をすべて状態の置き場（`C:\ProgramData\ashiato`）に置く。ただし拠点内のバックアップの組は、本人がサブコマンド `backup-dir` で選べば選んだ置き場に置く。
THE SYSTEM SHALL 同梱の PostgreSQL 17 を DB のサービス（`ashiato-db`）として、サーバをサーバのサービス（`ashiato-server`）として登録し、どちらの開始の種類も「自動」にする。
THE SYSTEM SHALL 更新係（`ashiato-updater.exe`）を更新係のサービス（`ashiato-updater`）として、サービス専用のアカウント（`NT SERVICE\ashiato-updater`）で、開始の種類を「自動」にして登録する（DB とサーバのサービスには依らせない）。
THE SYSTEM SHALL 2 つのサービスを、利用者でなく、合言葉を持たないサービス専用のアカウント（`NT SERVICE\ashiato-db`・`NT SERVICE\ashiato-server`）で動かし、利用者がログオンしていなくても動かす。
IF サービス専用のアカウントでサービス（更新係を含む）を登録できない THEN THE SYSTEM SHALL ほかのサービスと共有のアカウント（`LocalSystem`・`NetworkService`・`LocalService`）へ倒さず、登録できなかったことを示して止まる。
THE SYSTEM SHALL サーバのサービスを DB のサービスに依らせ（DB が起きてから起きる）、どちらも異常に終わったときは Windows のサービスの回復で起こし直す。
THE SYSTEM SHALL インストールで PC の収集アプリを入れず、Docker Desktop・WSL・ほかの実行環境を求めない。
THE SYSTEM SHALL インストーラの段（インストーラが起こす命令と、更新係のサービスを開始する前までのサーバと DB）は、ネットワークに出ない。開始した後の更新係の問い合わせは、この範囲の外とする。
WHEN インストールが最後に達する THE SYSTEM SHALL 「更新の確認: 有効（切るには `ashiato-setup.exe update-check off`）」を示し、その後に更新係のサービスを開始する（更新係の最初の問い合わせは、示した後にだけ出る）。
THE SYSTEM SHALL 更新係のサービスが開始できない・配布元に届かないことで、インストールを失敗にしない。

導出元: FR-108。深掘り Q1（推奨: サーバとデータベースだけ）・Q2（推奨: `ashiato-setup.exe` をサーバの zip に入れる）/ C2 / C11 / C12 / review/deep.md R8。
サービスの名前と置き場の並びは更新係（ST57）と更新（ST58）が乗る（design D14）。
★ ST57: 3 つめのサービス（更新係）を足した（FR-112・深掘り Q1・Q3・聞かない既定 C5・C6）。更新係の置き場と権限は「サーバの更新係は、DB にも状態の置き場にも触れない…」が持つ。共有のアカウントへ倒すと、同じアカウントで動くほかのサービスが状態の置き場を読める（FR-109 が崩れる。design D3（仮））。
★ ST30: 拠点内のバックアップの組だけは、本人が選んだ別のドライブ・外付けに置ける（FR-109 ★ 2026-11-28・ST30 の深掘り Q8。選ぶサブコマンドは「本人はインストーラのサブコマンドで、拠点内のバックアップの置き場を…」）。

#### Scenario: 配る zip からのインストールで、2 つのサービスが自動で起きる形で入る

- **WHEN** サーバの Windows の配布物を展開してインストーラを管理者の権限で走らせ、最後に画面の合言葉を決める
- **THEN** サービス `ashiato-db` と `ashiato-server` が登録され、どちらも開始の種類が「自動」で実行中であり、`ashiato-server` は `ashiato-db` に依る。サービス `ashiato-updater` も開始の種類が「自動」で登録されている

#### Scenario: インストールは Docker も WSL も使わない

- **WHEN** インストーラが起こした命令の一覧（試験の組み立ての記録）を、インストールの始めから終わりまで読む
- **THEN** 一覧に `docker`・`wsl`・`wsl.exe` の命令が無い

#### Scenario: 上がっていない状態から開くと、管理者に上がる起こし直しは 1 回だけ

- **WHEN** 管理者に上がっていない状態のインストーラが、インストールのために組む命令を読む
- **THEN** 自分を管理者として起こし直す命令はちょうど 1 つで、上がった後の段は起こし直しの命令を組まない

#### Scenario: サービスは利用者でなくサービス専用のアカウントで動く

- **WHEN** インストールした後に、2 つのサービスが動いているアカウントを読む
- **THEN** `ashiato-db` は `NT SERVICE\ashiato-db`、`ashiato-server` は `NT SERVICE\ashiato-server` で動き、インストールした利用者のアカウントでも `LocalSystem` でもない

#### Scenario: サービス専用のアカウントで登録できなければ、共有のアカウントへ倒さず止まる

- **WHEN** サービス専用のアカウントでの登録が断られる状態（試験の組み立ての差し込みで登録を失敗させる）でインストーラを走らせる
- **THEN** インストーラは rc≠0 で登録できなかったことを示して止まり、`LocalSystem`・`NetworkService`・`LocalService` で動くサービスは 1 つも登録されていない

#### Scenario: サービスを止めて起こし直すと、サーバは DB の後に起きて答える

- **WHEN** インストールした後に、2 つのサービスを止め、`ashiato-server` だけを開始する
- **THEN** `ashiato-db` が先に起き、`ashiato-server` が起きて `127.0.0.1:18700` の `/healthz` に 200 で答える

#### Scenario: サーバのサービスが異常に終わると起こし直される

- **WHEN** 動いている `ashiato-server` のプロセスを外から終わらせる
- **THEN** 1 分以内に `ashiato-server` がもう一度実行中になり、`/healthz` に 200 で答える

#### Scenario: DB のサービスが異常に終わると起こし直される

- **WHEN** 動いている `ashiato-db` の PostgreSQL の主のプロセスを外から終わらせる
- **THEN** 1 分以内に `ashiato-db` がもう一度実行中になり、`127.0.0.1:55400` が接続を受ける

#### Scenario: インストールの間、ネットワークに出ない

- **WHEN** 外への接続を拒む設定（試験の網の制限）でインストーラを走らせる
- **THEN** インストールは最後まで終わり、2 つのサービスが実行中である

#### Scenario: インストールの最後に更新の確認が有効なことと切り方を示し、その後に更新係が起きる

- **WHEN** インストールを終え、出力と、インストーラが起こした命令の一覧（試験の組み立ての記録）を読む
- **THEN** 出力に「更新の確認: 有効」と `ashiato-setup.exe update-check off` があり、命令の一覧で更新係のサービスを開始する命令は、その表示より後にある

#### Scenario: 配布元に届かなくてもインストールは終わる

- **WHEN** 更新係から外への接続を拒む設定（試験の網の制限）でインストーラを走らせる
- **THEN** インストールは最後まで終わり、サービス `ashiato-db` と `ashiato-server` は実行中で、更新係の確かめた記録に「配布元に届かない」の行がある

### Requirement: 状態の置き場は、2 つのサービスのアカウントだけが書け、それとインストールした本人だけが読める

THE SYSTEM SHALL サーバが持ち続ける状態のすべて（DB・写真の原本・移行の前の退避・バックアップ・書き出し・書庫の写し・ログ・設定と秘密）を状態の置き場（`C:\ProgramData\ashiato`）の下に置く。ただし拠点内のバックアップの組は、本人が選べば選んだ置き場に置き、そこにも同じ権限を付ける。
THE SYSTEM SHALL 状態の置き場の権限を、親のフォルダから受け継がず、2 つのサービスのアカウントに読み書き、インストールした本人に読みだけを付け、`Users`・`Authenticated Users`・`Everyone` に何も付けない（表の所有者の設定 `settings\owner.json` だけは、サービスのアカウントにも本人にも付けず、管理者と SYSTEM だけにする）。
THE SYSTEM SHALL DB の置き場（`db`）と DB のログの置き場（`logs\db`）には DB のサービスのアカウントだけが書け、ほかの置き場にはサーバのサービスのアカウントだけが書けるようにする。
THE SYSTEM SHALL 「インストールした本人」を、管理者に上がる前のインストーラを開いた利用者とし、別の管理者の資格情報で上がっても、その管理者を本人にしない。
WHEN インストール・合言葉の決め直し・`repair`・バックアップの置き場の選び直し・消すが終わる THE SYSTEM SHALL その間だけ足した書きの権限を外す。
THE SYSTEM SHALL 走らせ直しで、前のインストールの本人を変えない。

導出元: FR-109。C3 / C14 / review/deep.md R8・R10。
`ProgramData` の下に作ったフォルダは、既定で同じ PC のどの利用者にも読みを受け継ぐ（premises P6。実物で確かめた）。設定のファイルには DB の合言葉も入るので、受け継ぎを切る。
管理者は所有権を取れば読める（ほかの管理者からは守れない）。本人も書けないので、記録を手で消すには管理者として所有権を取る（design D3（仮）・`docs/install.md`）。
★ ST30: 拠点内のバックアップの組は、本人が選んだ別のドライブ・外付けにも置ける（FR-109 ★ 2026-11-28・ST30 の深掘り Q8）。選んだ置き場の権限の Scenario は「本人はインストーラのサブコマンドで、拠点内のバックアップの置き場を…」が持つ。

#### Scenario: 状態の置き場はほかのアカウントから読めない

- **WHEN** インストールした後に、状態の置き場とその下の全部のフォルダ・ファイルの権限（ACL）を読む
- **THEN** どれも親から受け継がず、読みを持つのは 2 つのサービスのアカウントとインストールした本人だけ（表の所有者の設定 `settings\owner.json` は管理者と SYSTEM だけ）で、`Users`・`Authenticated Users`・`Everyone` の項目が無い

#### Scenario: 本人は状態の置き場を読めるが書けない

- **WHEN** インストールした本人が、管理者に上がらずに書き出しの置き場のファイルを開き、状態の置き場にファイルを作ろうとする
- **THEN** ファイルは読めて、ファイルを作ることは断られる

#### Scenario: 別の利用者は状態の置き場を読めない

- **WHEN** 同じ PC の、管理者でない別の利用者が、状態の置き場の設定のファイルを開く
- **THEN** 開くことは断られる

#### Scenario: DB の置き場にはサーバのアカウントが書けない

- **WHEN** インストールした後に、DB の置き場（`db`）の権限を読む
- **THEN** 書きを持つのは `NT SERVICE\ashiato-db` だけで、`NT SERVICE\ashiato-server` は書きを持たない

#### Scenario: 上がった方が別の管理者でも、本人は上がる前に控えた利用者になる

- **WHEN** 上がる前の段が控えた利用者 A を渡し、上がった方を別の管理者 B で動かしてインストールする
- **THEN** 状態の置き場の読みを持つのは A で、B の項目は無い

#### Scenario: 上がる前の段は、開いた利用者を本人として控える

- **WHEN** 管理者に上がっていない利用者 A がインストーラを開き、上がった方へ渡す引数を読む
- **THEN** 渡す本人は A の SID である

#### Scenario: 別の利用者が走らせ直しても、本人は変わらない

- **WHEN** 利用者 A を本人にしてインストールした後に、別の管理者 B がインストーラを走らせ直す
- **THEN** 状態の置き場の読みを持つのは A のままで、B の項目は無い

#### Scenario: インストールが終わると、インストールの間の書きの権限が残らない

- **WHEN** インストールを最後まで終えた後に、状態の置き場の権限を読む
- **THEN** 2 つのサービスのアカウントのほかに書きを持つ項目が無い

### Requirement: サーバは Windows の「アプリと機能」から消せ、消しても記録の置き場は残る

WHEN インストールが終わる THE SYSTEM SHALL Windows の「アプリと機能」にサーバを、版番号と一緒に載せる。
WHEN 利用者が「アプリと機能」かインストーラの `uninstall` の口からサーバを消す THE SYSTEM SHALL 管理者の確認を 1 回出し、DB とサーバの 2 つのサービスと更新係のサービスを止めて登録から消し、プログラムの置き場と「アプリと機能」の項目と、ダウンロードと取り込み待ちに足した権限を消す。
THE SYSTEM SHALL サーバを消しても、状態の置き場（記録・原本・退避・書き出し・設定）と更新係の置き場と取り込み待ちの中身と、選んだバックアップの置き場の組を消さず、状態の置き場と更新係の置き場の場所と、選んだバックアップの置き場があればその場所と、手で消すときの手順の場所（`docs/install.md`）を示す。
WHEN 消した後にもう一度インストールする THE SYSTEM SHALL 残った状態の置き場の DB と秘密の上で、走らせ直しと同じに続ける。

導出元: FR-108・FR-109。深掘り Q4（推奨: 作る。記録の置き場は残し、場所を示す）。
★ ST57: 更新係のサービスも消し、更新係の置き場は残す（聞かない既定 C7）。`repair` は更新係に触れない。
記録を消す口は作らない —— 状態の置き場は本人も書けない（FR-109）ので、消すには管理者として所有権を取ってから消す（review/deep.md R10）。
★ ST30: 選んだバックアップの置き場（別のドライブ・外付け）も同じ権限なので、消すには同じく所有権を取る。その場所も示す（ST30 の深掘り Q8・整合の確認 `docs/audit/2026-11-28-st30-fr109-consistency.md` の C3）。

#### Scenario: インストールすると「アプリと機能」に載る

- **WHEN** インストールした後に、Windows のアンインストールの登録簿（`HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\ashiato`）を読む
- **THEN** 表示名と版番号と、インストーラの `uninstall` の口を指す消す命令がある

#### Scenario: 消すとサービスとプログラムと登録が消える

- **WHEN** インストールした後に、インストーラの `uninstall` の口で消す
- **THEN** サービス `ashiato-db` と `ashiato-server` と `ashiato-updater`、プログラムの置き場、アンインストールの登録簿の項目は無い

#### Scenario: 消しても記録の置き場は残り、その場所を示す

- **WHEN** インストールして記録を 1 件入れた後に、インストーラの `uninstall` の口で消す
- **THEN** 状態の置き場の DB と設定と取り込み待ちの中身と、更新係の置き場の確かめた記録は残り、出力に状態の置き場と更新係の置き場の場所と手で消す手順の場所がある

#### Scenario: 消した後に入れ直すと、前の記録の上で続く

- **WHEN** 記録を 1 件入れてから消し、同じ版でもう一度インストールする
- **THEN** 入れ直しは画面の合言葉を聞かずに終わり、前の合言葉でログインでき、前の記録が読み出しに出る

#### Scenario: 消すとダウンロードと取り込み待ちに足した権限が外れる

- **WHEN** インストールした後に消し、本人の「ダウンロード」と取り込み待ちの権限を読む
- **THEN** どちらにもサーバのサービスのアカウントの項目が無い

#### Scenario: 消すと、選んだバックアップの置き場の場所も示し、その組は残る

- **GIVEN** `backup-dir E:\keep` で置き場を選び、組が 1 つ取れている
- **WHEN** インストーラの `uninstall` の口で消す
- **THEN** 出力に `E:\keep\ashiato-backups\sets` の場所があり、その下の組は残っている

### Requirement: インストールの最後に、携帯から届く経路と置き場の空きを知らせる

WHEN インストールが最後に達する THE SYSTEM SHALL Tailscale の設定を書き換えず、ログオンしていない間も携帯から届くための設定（「無人で動かす」）の入れ方と、`tailscale serve` の転送先を `http://127.0.0.1:18700` にするコマンドを示す。
WHEN インストールが始まる THE SYSTEM SHALL 状態の置き場のドライブの空きを見て、初年度の見積もり（40 GB）より少なければ、空きと見積もりを示して知らせ、インストールは止めない。
THE SYSTEM SHALL 状態の置き場を `C:\ProgramData\ashiato` に固定し、インストールのときに別の場所を選ばせない。拠点内のバックアップの組の置き場だけは、インストールの後にサブコマンド `backup-dir` で選べる。

導出元: FR-108・FR-109。深掘り Q6（推奨: Tailscale に触らず示す）・Q7（推奨: `C:\ProgramData\ashiato` に固定し、空きを知らせる）/ review/deep.md R3・R6。
Tailscale の設定を書き換えると、本人の網の設定に ashiato が手を入れる（要件の範囲の外）。空きが尽きると DB が書けなくなり、携帯は上限（90 日・2 GB。FR-9）を越えた分を捨てる。
★ ST30: 選べるのは拠点内のバックアップの組だけで、状態の置き場は固定のまま（FR-109 ★ 2026-11-28「ほかの状態の置き場は変えない」・ST30 の深掘り Q8）。

#### Scenario: 最後に Tailscale の転送先を示し、Tailscale の設定は変えない

- **WHEN** インストールを終え、出力と、インストーラが起こした命令の一覧（試験の組み立ての記録）を読む
- **THEN** 出力に「無人で動かす」の入れ方と `tailscale serve` の転送先 `http://127.0.0.1:18700` のコマンドがあり、命令の一覧に `tailscale` の命令が無い

#### Scenario: インストーラは状態の置き場を選ぶ口を持たない

- **WHEN** インストーラに状態の置き場を選ぶ引数（`--state-dir D:\ashiato`）を渡して走らせる
- **THEN** インストーラは知らない引数として rc≠0 で止まり、何も作らない

#### Scenario: 空きが見積もりより少なければ知らせ、インストールは続ける

- **WHEN** 状態の置き場のドライブの空きを 10 GB と見せる差し込み（試験の組み立ての差し込み）でインストールする
- **THEN** 出力に空き 10 GB と見積もり 40 GB が示され、インストールは最後まで終わる
