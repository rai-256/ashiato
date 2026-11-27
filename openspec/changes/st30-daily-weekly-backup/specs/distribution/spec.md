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

導出元: FR-66・FR-109・FR-110。ST30 deep.md Q2（推奨）。premises P2・P10・P13（変更の要約は既定で切れていて、今のインストーラは設定の塊を 1 回しか足さない。管理者の合言葉は保存しないので、サーバは自分で設定も役割も作れない。`replication` の接続の規則は `initdb` の既定にある）。
物理の写しは全部の表を読めるので、表の権限を絞った実行時の役割と分ける。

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

#### Scenario: 写しの役割の合言葉は出力とログに出ない

- **WHEN** インストーラの端末の出力と状態の置き場のログを全部読み、`ashiato_backup` の合言葉の値を探す
- **THEN** 見つからない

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
