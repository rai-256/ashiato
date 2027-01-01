# distribution Specification

## Purpose
配布と更新。リリースと 3 つのチャンネルへの配布、インストール、更新の確認と適用と戻し、DB の版の守り、更新の履歴、許諾の同梱を持つ。
版が前後しても本人の DB と記録が失われず、古い版が新しい DB を書き換えないことを守る。

## Requirements

### Requirement: DB に当てた移行の版を、DB の中に記録する

THE SYSTEM SHALL D-01 に当てた移行の版を、版ごとに 1 行ずつ D-01 の中に記録する。1 行は、版の名前・中身の指紋（sha256）・当てた時刻・当てた組み立ての版番号と commit・
「版の記録より前から当たっていた」の印を持つ。
THE SYSTEM SHALL 版の記録を記録の schema（`core`）の外に置き、S-01 の実行時の役割には読むことだけを許す。
THE SYSTEM SHALL 移行を当てる経路（`ashiato-server migrate` と試験の足場）のどれで当てても、同じ記録を書く。
WHEN 移行が途中で落ちる THE SYSTEM SHALL 当て終えた版だけを記録に残し、落ちた版とその後の版を記録しない。
WHEN 版の記録の無い D-01（記録の schema `core` はある。版の記録を持たない組み立てで当ててきた）に移行を当てる THE SYSTEM SHALL 自分の知る全部の版を当て、
全部を「版の記録より前から当たっていた」の印を付けて記録する。
THE SYSTEM SHALL 版の記録を次の置き場と列の形で持ち、版をまたいで変えない。形を変えるときは記録の中の「形の版」を上げ、置き場を消さない・移さない。

| 置き場 | 列（名前・型・NULL の可否） |
|---|---|
| schema `migration_ledger`、表 `form`（1 行だけ） | `only_row` boolean NOT NULL（主キー）/ `form` integer NOT NULL（形の版。いまは 1） |
| schema `migration_ledger`、表 `applied`（版ごとに 1 行） | `name` text NOT NULL（主キー）/ `sha256` text NOT NULL / `applied_at` timestamp with time zone NOT NULL / `build_version` text NOT NULL / `build_commit` text NOT NULL / `before_ledger` boolean NOT NULL |

THE SYSTEM SHALL 「当てた組み立ての版番号」を、その組み立ての印と同じ版番号（「3 つの部品の版番号は、1 つの出所から決まる」）にする。
導出元: FR-118。ST52: FR-104（版の出所は 1 つ）・review/spec.md R1。

#### Scenario: 版の記録の置き場と列の形は、決めた形のまま変わらない
- **WHEN** 空の DB に版の記録の置き場を作る
- **THEN** 版の記録の schema・表の名前と、各列の名前・型・NULL の可否はこの Requirement の表と一字一句同じで、形の版は 1

#### Scenario: 空の DB に移行を当てると、当てた版がすべて記録される
- **GIVEN** 何も当たっていない空の DB
- **WHEN** `ashiato-server migrate` を走らせる
- **THEN** 版の記録の行の名前の集合は `migrations/ORDER` の版の名前の集合と一致する
- **AND** どの行も「版の記録より前から当たっていた」の印を持たない

#### Scenario: 版の記録の 1 行は、名前・指紋・時刻・組み立ての版番号と commit を持つ
- **WHEN** 空の DB に `ashiato-server migrate` を走らせる
- **THEN** どの行も、指紋がその版のファイルの中身の sha256 の 16 進と一致し、当てた時刻が空でなく、組み立ての版番号がその組み立ての版番号（組み立ての時に渡した版番号。渡さなければ出所の版。「3 つの部品の版番号は、1 つの出所から決まる」）と一致し、commit が組み立てに渡した `ASHIATO_BUILD_COMMIT` の値と一致する

#### Scenario: 版の記録の無い古い DB には一度だけ全部を当て、印を付けて記録する
- **GIVEN** 版の記録を持たない組み立てで全部の版を当て、本人の記録（`core.event` の行）を 1 件入れた DB（版の記録の schema が無い）
- **WHEN** `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 0 で、本人の記録の 1 件はそのまま残る
- **AND** 版の記録の行の名前の集合は `migrations/ORDER` と一致し、どの行も「版の記録より前から当たっていた」の印を持つ

#### Scenario: 移行が途中で落ちたら、当て終えた版だけが記録される
- **GIVEN** 3 つの版を並べ、2 つ目の中身が必ず落ちる試験用の並び
- **WHEN** その並びを空の DB に当てる
- **THEN** 当てる処理は失敗を返し、版の記録には 1 つ目の版だけがある

#### Scenario: S-01 の実行時の役割は版の記録を読めるが、書き換えられない
- **GIVEN** 移行を当てた DB
- **WHEN** S-01 の実行時の役割で、版の記録を読み、行を足し、行を書き換え、行を消す
- **THEN** 読むことだけが通り、足す・書き換える・消すはどれも権限が無いとして断られる

#### Scenario: 試験の足場が当てた DB にも、同じ版の記録がある
- **WHEN** 試験の足場の DB に繋ぐ
- **THEN** 版の記録の行の名前の集合は `migrations/ORDER` と一致する

#### Scenario: 版の記録があっても、全記録の書き出しは始まる
- **GIVEN** 移行を当てた DB（版の記録の表がある）
- **WHEN** 全記録の書き出しを始める
- **THEN** 書き出しは「分類の無い表がある」で断られずに始まり、書き出したファイルの一覧に版の記録は無い

### Requirement: migrate はまだ当たっていない版だけを当てる

THE SYSTEM SHALL `ashiato-server migrate` で、自分の知る版のうち版の記録に無いものだけを `migrations/ORDER` の順に当て、当てた版を記録する。
版の記録にある版は当て直さない。並びの位置ではなく、版の名前の集合で比べる。
WHEN 版の記録にある版の指紋が、自分の持つその版の中身の指紋と違う THE SYSTEM SHALL その版を当て直さず、版の名前を警告として示して続ける。
THE SYSTEM SHALL 当てる版が 1 つも無い回にも、当てる前の退避を今までどおり取り、アプリの役割への付与を当てる。
WHILE 1 つの `ashiato-server migrate` が当てている THE SYSTEM SHALL 同じ DB への別の migrate と試験の足場の当て込みを、その終わりまで待たせる。
導出元: FR-118

#### Scenario: 同じ版で当て直しても、何も変わらずに通る
- **GIVEN** `ashiato-server migrate` を一度走らせた DB
- **WHEN** 同じ組み立てで `ashiato-server migrate` をもう一度走らせる
- **THEN** 終了コードは 0 で、版の記録の行の数・名前・当てた時刻は 1 回目と同じ
- **AND** 門の関数 `core.reject_collected_rewrite` の定義は 1 回目と同じ

#### Scenario: 記録にある版は、中身をもう一度走らせない
- **GIVEN** 中身が試験用の表に 1 行を足す版を含む試験用の並びを、一度当てた DB
- **WHEN** 同じ並びでもう一度当てる処理を走らせる
- **THEN** 試験用の表の行は 1 行のまま

#### Scenario: 並びの前にある未適用の版も当たる
- **GIVEN** 試験用の 3 つの版の並びのうち、1 つ目と 3 つ目だけが当たって記録された DB
- **WHEN** 3 つの版の並びを渡して当てる処理を走らせる
- **THEN** 2 つ目の版が当たって記録され、3 つ目の版の記録の当てた時刻は変わらない

#### Scenario: 指紋の違う版は当て直さず、名前を示して続ける
- **GIVEN** 版の記録の 1 行の指紋を別の値に書き換えた DB
- **WHEN** `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 0 で、その版の名前を含む警告が出力され、その行の当てた時刻は変わらない

#### Scenario: 当てる版が無い回にも、当てる前の退避を取る
- **GIVEN** 全部の版が当たった DB と、退避の置き場
- **WHEN** 退避を有効にして `ashiato-server migrate` を走らせる
- **THEN** 退避の置き場に `pre-migrate-` で始まる空でないファイルが 1 つ増える

#### Scenario: 当てる版が無い回にも、アプリの役割への付与を当てる
- **GIVEN** 全部の版が当たった DB で、アプリの役割から `core.event` の SELECT の権限を外したもの
- **WHEN** `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 0 で、アプリの役割は `core.event` を読める

#### Scenario: 2 つの migrate が同時に走っても、版は 1 回ずつ当たる
- **GIVEN** 空の DB
- **WHEN** 当てる処理を 2 つ同時に走らせる
- **THEN** どちらも成功し、版の記録の行は版ごとに 1 行だけある

### Requirement: 知らない版が当たった DB には、migrate が 1 つも当てずに止まる

IF `ashiato-server migrate` が、自分の知らない版の記録を持つ D-01 に当たる THEN THE SYSTEM SHALL 退避を取らず、移行も付与も 1 つも当てず、D-01 に何も書かずに、終了コード 3 で終わる。
THE SYSTEM SHALL そのとき、標準エラーの 1 行目に `error: kind=db_ahead` を、続く行に D-01 にあって自分の知らない版を 1 つにつき `  db: <版の名前> (<版番号> <commit>)` の形で 20 件まで（超えた分は件数だけを 1 行）、
最後に `  self: <自分の版番号> <自分の commit>` を示す。この行の頭の形（`error: kind=`・`  db: `・`  self: `）は、版をまたいで変えない。
IF 版の記録が読めない（知らない形の版の記録・列が欠けた記録）THEN THE SYSTEM SHALL 同じく何も書かずに終了コード 3 で終わり、`error: kind=ledger_unreadable` を示す。
THE SYSTEM SHALL 移行の失敗（版の中身が当たらない・退避に失敗した）を終了コード 1 で終え、終了コード 3 と区別する。退避に失敗したときは版を 1 つも当てない。
THE SYSTEM SHALL 版の食い違いで止める振る舞いを外す設定を持たない（退避の設定 `MIGRATE_BACKUP`・`MIGRATE_BACKUP_DIR`・`PG_DUMP` のどの値でも止まる）。
導出元: FR-129

#### Scenario: 新しい版で当てた DB に古い版の migrate を走らせると、1 つも当てずに止まる
- **GIVEN** 全部の版が当たり、版の記録に自分の知らない版の行が 1 つある DB（新しい版で当てた DB を、自分の知らない版の行で作る）
- **WHEN** `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 3 で、標準エラーの 1 行目は `error: kind=db_ahead`、続く行に `  db: <その版の名前> (<その行の版番号> <その行の commit>)` と `  self: <自分の版番号> <自分の commit>` がある
- **AND** 版の記録の行と門の関数の定義は走らせる前と同じ

#### Scenario: 止まるときは退避を取らない
- **GIVEN** 自分の知らない版の記録を持つ DB と、空の退避の置き場
- **WHEN** 退避を有効にして `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 3 で、退避の置き場は空のまま

#### Scenario: 版の記録が読めない DB では、何も書かずに止まる
- **GIVEN** 版の記録の形の版を自分の知らない値に書き換えた DB
- **WHEN** `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 3 で、標準エラーに `error: kind=ledger_unreadable` があり、版の記録の行は走らせる前と同じ

#### Scenario: 退避に失敗すると、終了コード 1 で何も当てない
- **GIVEN** 版の記録から 1 行を消した DB と、退避の道具が失敗する設定
- **WHEN** 退避を有効にして `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 1 で、標準エラーに `kind=db_ahead` も `kind=ledger_unreadable` も無い
- **AND** 消した 1 行は記録に戻っていない（その版は当たっていない）

#### Scenario: 版の中身が当たらないと、終了コード 1 で終わる
- **GIVEN** 版の記録から 1 行を消し、その版の中身が当たらないように DB の中の物を書き換えた DB
- **WHEN** `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 1 で、標準エラーに `kind=db_ahead` も `kind=ledger_unreadable` も無く、その版の記録の行は無い

#### Scenario: 退避の設定を変えても、知らない版の当たった DB には当たらない
- **GIVEN** 自分の知らない版の記録を持つ DB
- **WHEN** `MIGRATE_BACKUP=off` を付けて、また別の回に `MIGRATE_BACKUP_DIR` と `PG_DUMP` を変えて `ashiato-server migrate` を走らせる
- **THEN** どの回も終了コードは 3 で、版の記録の行は走らせる前と同じ

### Requirement: サーバは DB と版が食い違えば起動しない

IF S-01 が、自分の知らない版の記録を持つ D-01 に繋がる THEN THE SYSTEM SHALL 起動せず、終了コード 3 で終わり、migrate と同じ形（`error: kind=db_ahead`・`  db: …`・`  self: …`）で示す。
IF S-01 が、自分の知る版のうち記録に無いものがある D-01（版の記録が無い D-01 を含む）に繋がる THEN THE SYSTEM SHALL 起動せず、終了コード 3 で終わり、標準エラーに `error: kind=db_behind` と、まだ当たっていない版の数と「先に `ashiato-server migrate` を」の案内を示す。
IF 版の記録が読めない THEN THE SYSTEM SHALL 起動せず、終了コード 3 で終わり、`error: kind=ledger_unreadable` を示す。
WHEN 記録にある版の指紋が自分の持つ中身の指紋と違う THE SYSTEM SHALL 起動し、その版の名前を警告として示す。
THE SYSTEM SHALL 版の検査を、待ち受けを開く前に行う。
導出元: FR-117

#### Scenario: 新しい版で当てた DB に古い版のサーバを起動すると、起動しない
- **GIVEN** 全部の版が当たり、版の記録に自分の知らない版の行が 1 つある DB
- **WHEN** S-01 の実行時の役割でサーバを起動する
- **THEN** 待ち受けを開かずに終了コード 3 で終わり、標準エラーの 1 行目は `error: kind=db_ahead`、続く行に `  db: <その版の名前> (<その行の版番号> <その行の commit>)` と `  self: <自分の版番号> <自分の commit>` がある

#### Scenario: まだ当たっていない版のある DB では、サーバは起動しない
- **GIVEN** 全部の版を当てた後、版の記録から 2 行を消した DB
- **WHEN** サーバを起動する
- **THEN** 待ち受けを開かずに終了コード 3 で終わり、標準エラーに `error: kind=db_behind` と、まだ当たっていない版の数 2 と、`ashiato-server migrate` の案内がある

#### Scenario: 版の記録の無い DB では、サーバは起動しない
- **GIVEN** 版の記録を持たない組み立てで全部の版を当てた DB（版の記録の schema が無い）
- **WHEN** サーバを起動する
- **THEN** 終了コードは 3 で、標準エラーに `error: kind=db_behind` がある

#### Scenario: 版が揃っていれば、サーバは起動する
- **GIVEN** 同じ組み立てで `ashiato-server migrate` を走らせた DB
- **WHEN** サーバを起動する
- **THEN** `/healthz` が 200 を返す

#### Scenario: 指紋の違う版があっても、サーバは警告を出して起動する
- **GIVEN** 同じ組み立てで migrate を走らせた後、版の記録の 1 行の指紋を別の値に書き換えた DB
- **WHEN** サーバを起動する
- **THEN** `/healthz` が 200 を返し、出力にその版の名前を含む警告がある

#### Scenario: 版の記録が読めない DB では、サーバは起動しない
- **GIVEN** 版の記録の形の版を自分の知らない値に書き換えた DB
- **WHEN** サーバを起動する
- **THEN** 終了コードは 3 で、標準エラーに `error: kind=ledger_unreadable` がある

### Requirement: 配った移行は、名前も中身も変えられない

THE SYSTEM SHALL 配った印（リリースのタグ）の付いた版にある移行について、その名前を `migrations/ORDER` から消すこと・名前を変えること・中身（前進側の `.sql`）を変えることを、CI の検査で落とす。
THE SYSTEM SHALL 配った印の後に足した移行と、戻し手順（`.down.sql`）の変更は落とさない。
THE SYSTEM SHALL 検査する配った印を、印 `v[0-9]*` のうち今の木の HEAD の祖先にあるものに限る（緊急の修正の枝の印は、その枝を merge していない main の検査では数えない。開発版の印 `nightly` は数えない）。
WHILE 数える配った印が 1 つも無い THE SYSTEM SHALL 何も凍結せず、検査を通す。
IF 配った印の版を読めない（印はあるが、その版の中身を取り出せない）THEN THE SYSTEM SHALL 検査を通さない。
IF 検査する木が浅い（履歴が途中で切れていて、どの印が祖先かを決められない）THEN THE SYSTEM SHALL 印を数える前に検査を通さず、履歴が浅いことを示す（配った印が 0 個に見えても通さない）。
導出元: FR-129。ST52: FR-105（緊急の修正の枝）・D1。深掘り Q12（祖先の印だけを数え、CI はその job を完全な履歴で取る）。

#### Scenario: 配った版にある移行の中身を変えると、検査が落ちる
- **GIVEN** 印 `v0.1.0` の付いた版と、その版にある移行の中身を 1 行変えた今の木
- **WHEN** 配った移行の検査を走らせる
- **THEN** 終了コードは 0 でなく、変えた移行の名前と印の名前が示される

#### Scenario: 配った版にある移行を消すと、検査が落ちる
- **GIVEN** 印 `v0.1.0` の付いた版と、その版にある移行の 1 つをファイルごと `migrations/ORDER` から消した今の木
- **WHEN** 配った移行の検査を走らせる
- **THEN** 終了コードは 0 でなく、消えた名前が示される

#### Scenario: 配った版にある移行の名前を変えると、検査が落ちる
- **GIVEN** 印 `v0.1.0` の付いた版と、その版にある移行の 1 つの名前を（ファイルと `migrations/ORDER` の行の両方で）変えた今の木
- **WHEN** 配った移行の検査を走らせる
- **THEN** 終了コードは 0 でなく、元の名前が示される

#### Scenario: 配った印が無ければ、検査は通る
- **GIVEN** 配った印の型のタグが 1 つも無い木
- **WHEN** 配った移行の検査を走らせる
- **THEN** 終了コードは 0 で、印が 0 個だったことが示される

#### Scenario: 配った印の後に足した移行は、変えても通る
- **GIVEN** 印 `v0.1.0` の後に足した移行の中身だけを変えた今の木
- **WHEN** 配った移行の検査を走らせる
- **THEN** 終了コードは 0

#### Scenario: 配った版にある移行の戻し手順は、変えても通る
- **GIVEN** 印 `v0.1.0` の版にある移行の `.down.sql` だけを変えた今の木
- **WHEN** 配った移行の検査を走らせる
- **THEN** 終了コードは 0

#### Scenario: 配った印の版を読めなければ、検査は通らない
- **GIVEN** 印の名前はあるが、その commit を取り出せない木
- **WHEN** 配った移行の検査を走らせる
- **THEN** 終了コードは 0 でない

#### Scenario: 今の木の祖先でない印は、配った移行の検査で数えない
- **GIVEN** main の上の印 `v0.3.0` と、`v0.3.0` から切った枝の上の印 `v0.3.1`（その枝にだけある移行の中身を、main では別の中身で持つ）
- **WHEN** main の HEAD で配った移行の検査を走らせる
- **THEN** 終了コードは 0 で、数えた印は `v0.3.0` だけ

#### Scenario: 修正の枝の上では、枝の祖先の印を数える
- **GIVEN** main の上の印 `v0.3.0` と、その後に main で打った印 `v0.4.0-beta.1`（`v0.3.0` に無い移行を持つ）と、`v0.3.0` から切った枝 `release/0.3`
- **WHEN** 枝 `release/0.3` の HEAD で配った移行の検査を走らせる
- **THEN** 終了コードは 0 で、`v0.4.0-beta.1` の移行が今の木に無いことで落ちない

#### Scenario: 浅い木では、配った移行の検査は通らない
- **GIVEN** 印 `v0.1.0` を HEAD の 1 つ前の commit に持つ木を、深さ 1 で clone し、印だけを取り寄せた木（印は見えるが、祖先かどうかを辿れない）
- **WHEN** 配った移行の検査を走らせる
- **THEN** 終了コードは 0 でなく、出力に「履歴が浅い」を含む（印が 0 個として通らない）

### Requirement: これから足す移行は、版の記録と一緒に当たり、一緒に戻る

THE SYSTEM SHALL 名前の時刻が `202610250000` 以後の移行について、前進側の `.sql` が自分で取引を始める・終える文（`BEGIN` / `START TRANSACTION` / `COMMIT` / `ROLLBACK` / `END`）を持つことを、CI の検査で落とす。
THE SYSTEM SHALL 同じ移行の `.down.sql` が、その版の名前の版の記録の行を消す文を持たないことを、CI の検査で落とす。
THE SYSTEM SHALL 名前の時刻が `202610250000` より前の移行には、この 2 つを求めない。
導出元: FR-118

#### Scenario: 新しい版が自分で取引を持つと、検査が落ちる
- **GIVEN** 名前の時刻が `202610250000` 以後で、前進側に `COMMIT;` を持つ移行
- **WHEN** 移行の検査を走らせる
- **THEN** 終了コードは 0 でなく、その移行の名前が示される

#### Scenario: 新しい版の戻し手順が版の記録の行を消さないと、検査が落ちる
- **GIVEN** 名前の時刻が `202610250000` 以後で、`.down.sql` に版の記録の行を消す文が無い移行
- **WHEN** 移行の検査を走らせる
- **THEN** 終了コードは 0 でなく、その移行の名前が示される

#### Scenario: 前からある版には、この規則を求めない
- **WHEN** 今の `migrations/` に移行の検査を走らせる
- **THEN** 終了コードは 0（`202609082001_immutable_collected` と `202609112113_source_lifecycle` は自分の `BEGIN` / `COMMIT` を持つまま通る）

### Requirement: 開発と確認の DB が版の食い違いで止まっても、DB を捨てずに立て直せる

THE SYSTEM SHALL 確認バッチの起動（`dist/verify-<tag>/run.sh`）を、回ごとに別の DB（docker compose の project。DB の置き場の volume も project ごとに分かれる）に立て、前の回の DB を消さずに残す。
WHEN `tools/stack.sh` が、同じ待ち受けの port を別の project の DB が持っているのに当たる THE SYSTEM SHALL その DB を止める（消さない）だけにし、置き場を残す。
THE SYSTEM SHALL `tools/stack.sh down` を、DB の容器を止めるだけにする（容器を消さない。DB の置き場は容器に付いた無名の volume なので、容器を消すと置き場が孤立する）。
WHEN `tools/stack.sh` の移行が版の食い違い（終了コード 3）で止まる THE SYSTEM SHALL DB を作り直さずに止まり、使い捨ての DB なら作り直す手順（`STACK_RESET=1`）と、
残す DB なら別の project で立てる手順（`COMPOSE_PROJECT_NAME=<名前>`）を示す。
THE SYSTEM SHALL `STACK_RESET=1` で作り直した DB（縦串・e2e・確認の試験）には、今までどおり退避を取らずに全部の版を当てて立てる。
導出元: FR-129

#### Scenario: 確認バッチの起動は、回ごとの project に立つ
- **WHEN** 確認バッチの準備が `dist/verify-<tag>/run.sh` を書く
- **THEN** その `run.sh` は、回の名前を含む project の名前を `COMPOSE_PROJECT_NAME` として `tools/stack.sh` に渡し、回の名前が違えば project の名前も違う

#### Scenario: 別の project で立てると、前の DB は残る
- **GIVEN** project A で立てて記録を 1 件入れ、`tools/stack.sh down` で止めた DB
- **WHEN** `COMPOSE_PROJECT_NAME` に別の名前 B を渡して `tools/stack.sh up --check-only` を走らせる
- **THEN** B の DB に全部の版が当たってサーバが `/healthz` に答える
- **AND** project A の DB をもう一度起こすと、記録の 1 件はそのまま残っている

#### Scenario: 版の食い違いで止まると、作り直さずに手順を示す
- **GIVEN** 記録を 1 件入れ、版の記録に自分の知らない版の行を 1 つ足した DB
- **WHEN** その DB の project で `tools/stack.sh up --check-only` を走らせる
- **THEN** 終了コードは 0 でなく、出力に `STACK_RESET=1` と `COMPOSE_PROJECT_NAME` の手順があり、その DB の記録の 1 件と版の記録の行はそのまま残る

#### Scenario: 作り直した DB には、今までどおり全部が当たる
- **WHEN** `STACK_RESET=1` を付けて `tools/stack.sh up --check-only` を走らせる
- **THEN** 終了コードは 0 で、版の記録の行の名前の集合は `migrations/ORDER` と一致し、退避の置き場に新しいファイルは無い

### Requirement: S-01 の版が変わると、更新の履歴に 1 行残る

WHEN `ashiato-server migrate` が版の検査（知らない版・読めない版の記録で止まる検査）を通った THE SYSTEM SHALL 当てる前の退避を取る前に、自分の組み立ての印が更新の履歴の直前の**通った**行の今の版と違えば、移行の結果 `attempted`（試み）の 1 行を書き、退避を取る前に commit する（退避に入るので、退避から D-01 を戻しても残る）。
WHEN `ashiato-server migrate` が終わる（当てた・当てる版が無かった・版の中身が当たらずに落ちた・退避に失敗した）THE SYSTEM SHALL 試みの行を書いた回は比べ直さずに必ず、試みの行を書けなかった回（表がまだ無かった）は自分の組み立ての印が更新の履歴の直前の**通った**行の今の版と違えば、更新の履歴に結果の 1 行を書く。表があって試みの行を書かなかった回（直前の通った行と同じ組み立て）は、結果の行も書かない。
THE SYSTEM SHALL 試みと結果の行を当てる処理の錠を持つ接続で書き、結果の行を錠を外す前に書く。
THE SYSTEM SHALL 起動の行を比べて書く取引では、当てる処理の錠を待たずに取ろうとし、取れなければ（migrate が走っている）起動の行を書かずに種別 `update_history_unwritten` の警告を示して起動を続け、取れたらその中で版の記録をもう一度読み、自分の知らない版があれば起動の行を書かない（試みと結果の間に通った行がほかの書き手から入らず、結果の行の前の版は試みの行の前の版と同じになる。版の検査の後に当たった版の上に、古い組み立ての起動の行を書かない）。
WHEN S-01 が起動し、版の検査（「サーバは DB と版が食い違えば起動しない」）を通った THE SYSTEM SHALL 待ち受けを開く前に、自分の組み立ての印が直前の通った行の今の版と違えば、更新の履歴に 1 行を書く。
THE SYSTEM SHALL 1 行に、書いた時刻（S-01 の時計）・部品（`S-01`）・きっかけ（`migrate` か `startup`）・前の版・今の版・移行の結果を持たせる。
移行の結果は `attempted`（版の検査を通り、退避を取る前に書いた試み。当てた版・落ちた版・SQLSTATE は空）・`applied`（この回に当てた版の名前を `migrations/ORDER` の順に持つ）・`nothing_to_apply`（当てる版が無かった。起動の行はいつもこれ）・`failed`（落ちた版の名前と SQLSTATE を持つ。落ちる前に当て終えた版の名前も持つ）・
`backup_failed`（当てる前の退避に失敗した。版は 1 つも当てていない）のどれかにする。
THE SYSTEM SHALL 「前の版」を、更新の履歴の中で書いた順に最後の、移行の結果が `applied` か `nothing_to_apply` の行の今の版にする（試みの行と落ちた行の今の版は D-01 を動かしていないので数えない）。そういう行が無ければ前の版を空（記録の始まり）にする。
THE SYSTEM SHALL migrate が版の中身の失敗でなく落ちた（当てた後の付与・錠・版の記録の読み書きの失敗。終了コード 1）ときも、表を書けるなら移行の結果 `failed` で 1 行を書き、落ちた版の名前を空、SQLSTATE を取れればその符号にする（D-01 が新しい版へ動いた後に落ちた回を `applied` に見せない）。
THE SYSTEM SHALL 自分の組み立ての印を、`<版番号>+unknown…` の印も含めて、そのまま今の版に書く。
WHILE 2 つの書き手（migrate と起動、2 つの起動、または 2 つの migrate）が同時に比べて書く THE SYSTEM SHALL 同じ版の変化を、migrate なら試みと結果の 1 組、起動なら 1 行だけ書く（題の「1 行」は、版の変化 1 回につき結果の行が 1 つ残ること。migrate はその前に試みの行を 1 つ持つ）。
THE SYSTEM SHALL DB の誤りの本文（行の値を含みうる）を、更新の履歴にも、S-01 のログにも、migrate の標準出力・標準エラーにも残さない。migrate が落ちたときに示すのは、種別・落ちた版の名前・SQLSTATE だけにする。
IF migrate が終了コード 3 で止まる（`db_ahead`・`ledger_unreadable`）、または起動が版の検査で断られる THEN THE SYSTEM SHALL 更新の履歴に何も書かない。
THE SYSTEM SHALL 試みの行の後に、同じ migrate の結果の行（`via` が `migrate` で移行の結果が `attempted` でも `rolled_back` でもない行）が、次の試みの行より前に無いことで、その回が結果を書く前に終わった（退避から D-01 を戻した・途中で止まった）と読めるようにする。
THE SYSTEM SHALL 試みの行の結果の行を、書いた順（`seq`）でその試みの行の後の最初の結果の行 1 つに限る。その後に続く `failed` で、すぐ後に `rolled_back` があるもの（状態の置き場の控えから後で写した行）は、その試みの結果に数えず、`rolled_back` と 2 行で 1 つの戻した回と読む。
THE SYSTEM SHALL 試みの行の後の `rolled_back` の行（更新の手順が退避から D-01 を戻した後に書く「戻した」の行）を結果の行に数えず、その直前に同じ回の `failed` があれば移行が落ちて戻した回、無ければ移行は通ったが新しい版が待ち受けを開かずに戻した回（当てた版の名前はその `rolled_back` の行が持つ）と読めるようにする。
IF 更新の履歴の表がまだ無い D-01（ST51 の移行より前で落ちた・退避の失敗・ST51 の移行を当てる前の試み）THEN THE SYSTEM SHALL 行を書かずに、種別 `update_history_unwritten` の警告を示し、migrate の終了コードを変えない。
THE SYSTEM SHALL 更新の履歴を書けなかったことで、migrate の終了コードも起動の成否も変えない。

導出元: FR-121。扉 #33。深掘り（ST51）Q1・Q6。premises の C2・C4・C5（design D1（仮）・D2（仮）・D3（仮）・D7・D8・D9・D16（仮））。review/spec.md R2・R6・R9。
試みの行は、退避から D-01 を戻すと消える結果の行の代わりに、通らなかった回を戻しの後にも 1 行残すため（FR-121 ★ 2026-10-29「退避からの戻しで消えない置き場に書く」・Q6）。落ちた版の名前と SQLSTATE は結果の行にだけあり、戻すと消える —— 戻した後に書き直すのは ST58（Q2）。
起動の行は版の検査の後に書く —— 前に書くと、古い S-01 が新しい D-01 に書くことになる（FR-117）。起動できた S-01 は自分の知る版が全部当たっている（ST48）ので、起動の行の移行の結果は `nothing_to_apply` になる。
★ ST58: 試みの行の後の `rolled_back` の行の読み方を足した（深掘り（ST58）Q6・Q9。待ち受けを開かずに戻した回は、試みの後に `rolled_back` の 1 行だけが続く）。
誤りの本文を残さないのは、制約に反した誤りが行の値（`Key (x)=(値) already exists`）を含み、追記のみの行と書き出しから消す口が無いから（Q1）。SQLSTATE（5 文字の符号）は値を含まない。

#### Scenario: 新しい組み立ての migrate が版を当てると、当てた版の名前を持つ 1 行が残る

- **GIVEN** 印 `0.1.0+<commit A>` の組み立てで migrate を走らせた後、試験用の版を 1 つ並びの末尾に足した D-01
- **WHEN** 印 `0.1.0+<commit B>` の組み立てで migrate を走らせる
- **THEN** 終了コードは 0 で、更新の履歴の最後の行は部品 `S-01`・きっかけ `migrate`・前の版 `0.1.0+<commit A>`・今の版 `0.1.0+<commit B>`・移行の結果 `applied`・当てた版の名前は足した版の 1 つだけ
- **AND** その 1 つ前の行は、きっかけ `migrate`・前の版 `0.1.0+<commit A>`・今の版 `0.1.0+<commit B>`・移行の結果 `attempted`・当てた版の名前と落ちた版の名前と SQLSTATE は空

#### Scenario: 当てる版が無い入れ替えの migrate も 1 行残る

- **GIVEN** 印 `0.1.0+<commit A>` の組み立てで migrate を走らせた D-01
- **WHEN** 同じ版の並びを持つ印 `0.1.0+<commit B>` の組み立てで migrate を走らせる
- **THEN** 更新の履歴の最後の行は前の版 `0.1.0+<commit A>`・今の版 `0.1.0+<commit B>`・移行の結果 `nothing_to_apply`・当てた版の名前は空
- **AND** その 1 つ前の行は今の版 `0.1.0+<commit B>`・移行の結果 `attempted` の行

#### Scenario: 同じ組み立てで migrate を走らせ直しても、行は増えない

- **GIVEN** 印 `0.1.0+<commit A>` の組み立てで migrate を走らせた D-01
- **WHEN** 同じ組み立てで migrate をもう一度走らせる
- **THEN** 更新の履歴の行の数は走らせる前と同じ

#### Scenario: migrate を走らせずに入れ替えた S-01 は、起動のときに 1 行を書く

- **GIVEN** 印 `0.1.0+<commit A>` の組み立てで migrate を走らせた D-01
- **WHEN** 同じ版の並びを持つ印 `0.1.0+<commit B>` の組み立ての S-01 を、migrate を走らせずに起動する
- **THEN** `/healthz` が 200 を返し、更新の履歴の最後の行はきっかけ `startup`・前の版 `0.1.0+<commit A>`・今の版 `0.1.0+<commit B>`・移行の結果 `nothing_to_apply`

#### Scenario: migrate の後に同じ組み立ての S-01 を起動しても、行は増えない

- **GIVEN** 印 `0.1.0+<commit B>` の組み立てで migrate を走らせた D-01
- **WHEN** 同じ組み立ての S-01 を起動し、止めて、もう一度起動する
- **THEN** 更新の履歴の行の数は migrate の後と同じ

#### Scenario: 移行が落ちた回は、落ちた版と SQLSTATE を持つ 1 行が残り、誤りの本文は残らない

- **GIVEN** 印 `0.1.0+<commit A>` で当てた後、試験用の表の text の列に値 `st51-secret-value` の行を入れ、その列を integer に変えて必ず落ちる試験用の版を並びの末尾に足した D-01
- **WHEN** 印 `0.1.0+<commit B>` を渡して、その並びを当てる処理を走らせる
- **THEN** 当てる処理は失敗を返し、更新の履歴の最後の行は移行の結果 `failed`・落ちた版の名前はその版・SQLSTATE は `22P02`・前の版 `0.1.0+<commit A>`・今の版 `0.1.0+<commit B>`
- **AND** 更新の履歴のどの列にも `st51-secret-value` の文字列が無い

#### Scenario: 移行が落ちた migrate は終了コード 1 で終わり、標準エラーに行の値を出さない

- **GIVEN** 版の記録から 1 行を消し、その版を当て直すと、誤りの本文に行の値 `st51-secret-value` を含む誤り（型の入力の誤りなど）で落ちるように DB の中の物を書き換えた D-01
- **WHEN** `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 1 で、標準出力と標準エラーのどこにも `st51-secret-value` が無く、更新の履歴の最後の行は移行の結果 `failed` で落ちた版の名前はその版

#### Scenario: 落ちた回の後の行の前の版は、最後に通った版になる

- **GIVEN** 印 `0.1.0+<commit A>` で通った後、印 `0.1.0+<commit B>` の migrate が落ちた D-01
- **WHEN** 落ちる版を取り除いた印 `0.1.0+<commit C>` の組み立てで migrate を走らせる
- **THEN** 更新の履歴の最後の行は前の版 `0.1.0+<commit A>`・今の版 `0.1.0+<commit C>`・移行の結果 `nothing_to_apply`

#### Scenario: 退避に失敗した回は、版を当てていない行が残る

- **GIVEN** 別の印 `0.1.0+<commit A>` の通った行を置いた D-01 と、退避の道具が失敗する設定
- **WHEN** 退避を有効にして `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 1 で、更新の履歴の最後の行は移行の結果 `backup_failed`・当てた版の名前は空・落ちた版の名前と SQLSTATE は空
- **AND** その 1 つ前の行は今の版が同じ印の、移行の結果 `attempted` の行

#### Scenario: 退避を取るときには、試みの行がもう D-01 に入っている

- **GIVEN** 別の印 `0.1.0+<commit A>` の通った行を置いた D-01
- **WHEN** 印 `0.1.0+<commit B>` を渡して当てる処理を走らせ、退避を取る所で、別の接続から更新の履歴を読む
- **THEN** 別の接続から、今の版 `0.1.0+<commit B>`・移行の結果 `attempted` の行が読める

#### Scenario: 当てる処理の途中で同じ組み立ての S-01 が起動しても、試みと結果の組は崩れない

- **GIVEN** 別の印 `0.1.0+<commit A>` の通った行を置いた D-01
- **WHEN** 印 `0.1.0+<commit B>` を渡して当てる処理を走らせ、退避を取る所で、印 `0.1.0+<commit B>` の起動の書き込みを別の接続から走らせる
- **THEN** 起動の書き込みは待たずに終わって種別 `update_history_unwritten` の警告を示し、更新の履歴の行は書いた順に、試み（前の版 `0.1.0+<commit A>`・今の版 `0.1.0+<commit B>`）・結果（前の版 `0.1.0+<commit A>`・今の版 `0.1.0+<commit B>`・移行の結果 `nothing_to_apply`）の 2 行で、起動の行は無い

#### Scenario: 版の検査の後に知らない版が当たった D-01 には、起動の行を書かない

- **GIVEN** 別の印 `0.1.0+<commit A>` の通った行を置き、版の記録に自分の知らない版の行が 1 つある D-01
- **WHEN** 印 `0.1.0+<commit C>` の起動の書き込みを、版の検査を通さずに直接走らせる
- **THEN** 更新の履歴の行は走らせる前と同じ

#### Scenario: 同じ組み立ての当てる処理を 2 つ同時に走らせても、試みと結果は 1 組だけ

- **GIVEN** 別の印 `0.1.0+<commit A>` の通った行を置いた D-01
- **WHEN** 印 `0.1.0+<commit B>` を渡して当てる処理を 2 つ同時に走らせる
- **THEN** 今の版 `0.1.0+<commit B>` の行は、試みと結果が続けて 1 組だけ

#### Scenario: 更新の履歴の表が無い D-01 に初めて当てて通った migrate は、警告を出し、結果の 1 行だけを残す

- **GIVEN** 何も当たっていない空の DB
- **WHEN** 印 `0.1.0+<commit A>` を渡して全部の版を当てる処理を走らせる
- **THEN** 当てる処理は通り、種別 `update_history_unwritten` の警告が出て、更新の履歴の行は前の版が空・今の版 `0.1.0+<commit A>`・移行の結果 `applied` の 1 行だけ

#### Scenario: 移行が落ちて退避から D-01 を戻しても、通らなかった回の試みの行が残る

- **GIVEN** 印 `0.1.0+<commit A>` で migrate を走らせた後、必ず落ちる試験用の版を並びの末尾に足した D-01
- **WHEN** 印 `0.1.0+<commit B>` の組み立てで退避を有効にして migrate を走らせ（終了コード 1）、そのとき取った退避のファイルを空の別の DB に戻す
- **THEN** 戻した DB の更新の履歴の最後の行は、前の版 `0.1.0+<commit A>`・今の版 `0.1.0+<commit B>`・移行の結果 `attempted` で、その後に結果の行は無い
- **AND** 戻した DB の版の記録に、落ちた版は無い

#### Scenario: 知らない版の当たった DB で止まった migrate は、何も書かない

- **GIVEN** 版の記録に自分の知らない版の行が 1 つある D-01
- **WHEN** 別の組み立ての印で migrate を走らせる
- **THEN** 終了コードは 3 で、更新の履歴の行は走らせる前と同じ

#### Scenario: 版の検査で断られた起動は、何も書かない

- **GIVEN** 版の記録に自分の知らない版の行が 1 つある D-01
- **WHEN** 別の組み立ての印の S-01 を起動する
- **THEN** 終了コードは 3 で、更新の履歴の行は起動する前と同じ

#### Scenario: 更新の履歴の初めの行は、前の版を空にする

- **GIVEN** 更新の履歴の表が空の D-01
- **WHEN** 印 `0.1.0+<commit A>` の組み立てで migrate を走らせる
- **THEN** 更新の履歴の行は 2 行で、どちらも前の版は空・今の版は `0.1.0+<commit A>`、移行の結果は書いた順に `attempted`・`applied`

#### Scenario: 更新の履歴の表が無い D-01 で落ちても、当てる処理は落ちた版の失敗を返し、書けなかったことを警告する

- **GIVEN** 更新の履歴の表を作る版より前の版で必ず落ちる、試験用の並び
- **WHEN** その並びを空の DB に当てる
- **THEN** 当てる処理は落ちた版の失敗を返し、種別 `update_history_unwritten` の警告が出て、DB に更新の履歴の表は無い

#### Scenario: 付与で落ちた migrate は、落ちた版の名前を持たない failed の行を残す

- **GIVEN** 別の印 `0.1.0+<commit A>` の通った行を置き、付与が必ず落ちるようにした D-01
- **WHEN** 印 `0.1.0+<commit B>` を渡して当てる処理を走らせる
- **THEN** 当てる処理は失敗を返し、更新の履歴の最後の行は移行の結果 `failed`・落ちた版の名前は空・今の版 `0.1.0+<commit B>`

#### Scenario: 同じ版の変化を 2 つ同時に書いても、行は 1 つ

- **GIVEN** 別の印 `0.1.0+<commit A>` の通った行を置いた D-01
- **WHEN** 印 `0.1.0+<commit B>` の起動の書き込みを 2 つ同時に走らせる
- **THEN** 今の版 `0.1.0+<commit B>` の行は 1 行だけ

#### Scenario: commit の取れない組み立ての印も、そのまま今の版に書く

- **GIVEN** 別の印 `0.1.0+<commit A>` の通った行を置いた D-01
- **WHEN** 印 `0.1.0+unknown.debug` を渡して起動の書き込みを走らせる
- **THEN** 更新の履歴の最後の行の今の版は `0.1.0+unknown.debug`

### Requirement: 更新の履歴は、決めた置き場と列の形で持つ

THE SYSTEM SHALL 更新の履歴を次の置き場と列の形で持ち、版をまたいで変えない。形を変えるときは列を足すか、決めた値の一覧に値を足すだけにし、今の列の名前・型・NULL の可否と今の値の意味を変えない。

| 置き場 | 列（名前・型・NULL の可否） |
|---|---|
| schema `core`、表 `update_history`（1 回の版の変化につき 1 行） | `seq` bigint NOT NULL（主キー。書いた順）/ `at` timestamp with time zone NOT NULL / `component` text NOT NULL / `via` text NOT NULL / `from_version` text NULL / `to_version` text NOT NULL / `outcome` text NOT NULL / `applied_versions` text[] NOT NULL / `failed_version` text NULL / `sqlstate` text NULL |

THE SYSTEM SHALL `component` を `S-01`、`via` を `migrate` か `startup`、`outcome` を `attempted`・`applied`・`nothing_to_apply`・`failed`・`backup_failed`・`rolled_back` のどれかに限る（`rolled_back` は、更新の手順が退避から D-01 を戻した回の「戻した」の行で、移行が落ちた回は当てた版が空、移行は通ったが新しい版が待ち受けを開かずに戻した回は当てた版にこの回に当てた版の名前を持つ。「戻したことを、更新の履歴に…」）。
THE SYSTEM SHALL 「書いた順」を `seq` で決め、時刻で決めない（S-01 の時計は戻りうる）。

導出元: FR-121。扉 #33。premises の C6（design D4（仮））。review/deep.md R11。
凍結する行の形は後から書き直せないので、ST48 の版の記録と同じく Requirement の表で固定する。
★ ST58: 決めた値の一覧に `rolled_back` を足した（深掘り（ST58）Q6。今の列と値の意味は変えない）。待ち受けを開かずに戻した回の `rolled_back` は当てた版の名前を `applied_versions` に持つ（深掘り（ST58）Q9。列は足さない）。

#### Scenario: 更新の履歴の置き場と列の形は、決めた形のまま変わらない

- **WHEN** 空の DB に全部の版を当てる
- **THEN** 更新の履歴の schema・表の名前と、各列の名前・型・NULL の可否はこの Requirement の表と一字一句同じ

#### Scenario: 決めていない値の行は入らない

- **WHEN** 所有者の接続で、`via` が `upgrade` の行を更新の履歴に足す
- **THEN** 足すことは制約に反するとして断られる

#### Scenario: 時計が戻っても、前の版は書いた順で決まる

- **GIVEN** 印 `0.1.0+<commit A>` の行の後に、それより前の時刻を持つ印 `0.1.0+<commit B>` の通った行を書いた D-01
- **WHEN** 印 `0.1.0+<commit C>` の組み立てで migrate を走らせる
- **THEN** 更新の履歴の最後の行の前の版は `0.1.0+<commit B>`

#### Scenario: 戻したの値の行は入る

- **WHEN** 所有者の接続で、`via` が `migrate`・`outcome` が `rolled_back` の行を更新の履歴に足す
- **THEN** 足すことは通る

### Requirement: 更新の履歴は書き換えられず、S-01 の実行時の役割は足すことだけができる

THE SYSTEM SHALL 更新の履歴の行を、どの役割からも書き換えさせず、消させない（所有者でも、書き換えの門で断る）。
THE SYSTEM SHALL S-01 の実行時の役割に、更新の履歴を読むことと足すことだけを許す。
THE SYSTEM SHALL 落ちた回の行を、落ちた版の取引を戻した後の別の取引で書く（落ちた版と一緒に戻らない）。
THE SYSTEM SHALL 試みの行を、版を当てる取引とは別の取引で、退避を取る前に commit する（当てた版と一緒に戻らず、退避に入る）。

導出元: FR-121。扉 #33（追記のみ）。深掘り（ST51）Q6。premises の C5（design D3（仮）・D10・D16（仮））。
ST48 の版の記録（実行時の役割は読むだけ）と向きが違うのは、起動の行を実行時の役割が書くから（C2）。

#### Scenario: 更新の履歴の行は書き換えられない

- **GIVEN** 更新の履歴に 1 行ある D-01
- **WHEN** 所有者の接続と S-01 の実行時の役割の接続のそれぞれで、その行の今の版を書き換え、その行を消す
- **THEN** どれも断られ、行は書き換える前と同じ

#### Scenario: S-01 の実行時の役割は、更新の履歴を読み、足せる

- **WHEN** S-01 の実行時の役割で、更新の履歴を読み、行を 1 つ足す
- **THEN** どちらも通る

#### Scenario: 落ちた回の行は、落ちた版と一緒に戻らない

- **GIVEN** 印 `0.1.0+<commit A>` で migrate を走らせた後、必ず落ちる試験用の版を並びの末尾に足した D-01
- **WHEN** 印 `0.1.0+<commit B>` の組み立てで migrate を走らせる
- **THEN** 落ちた版は版の記録に無く、更新の履歴には移行の結果 `failed` の行がある

### Requirement: 配る組み立ては、綺麗な木の release で、携帯の APK は接続先と資格情報を持たない

THE SYSTEM SHALL 公開する配布物のどれかの組み立ての印が `.dirty` か `.debug` を持てば、そのリリースを公開しない。
THE SYSTEM SHALL 公開する携帯の APK に焼き込んだ接続先・資格情報・本人の識別子（`BASE_URL`・`API_TOKEN`・`USER_ID`）のどれかが空でなければ、そのリリースを公開しない。
THE SYSTEM SHALL 公開しなかったときに、どの配布物のどの検査に当たったかを示し、資格情報の値そのものは示さない。

導出元: FR-104。premises の C1・C8・P15。review/deep.md R1・R12。
空にする側だけが、公開のリリースから資格情報を外へ出さない（一度公開した配布物は、取り下げても写しが残りうる）。

#### Scenario: .dirty の印を持つ配布物があれば公開しない
- **GIVEN** 4 つの配布物のうち 1 つの組み立ての印が `.dirty` を持つ置き場
- **WHEN** 配布物の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、その配布物の名前と `.dirty` が示される

#### Scenario: .debug の印を持つ配布物があれば公開しない
- **GIVEN** debug で組み立てた携帯の APK を含む置き場
- **WHEN** 配布物の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる

#### Scenario: 資格情報を焼き込んだ APK があれば公開せず、値を示さない
- **GIVEN** 資格情報 `secret-token-for-test` を焼き込んで組み立てた携帯の APK を含む置き場
- **WHEN** 配布物の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、空でない項目の名前（`API_TOKEN`）が示され、出力のどこにも `secret-token-for-test` が無い

#### Scenario: 綺麗な release で資格情報の無い配布物は、検査を通る
- **GIVEN** 版番号を渡して綺麗な木から release で組み立てた 4 つの配布物
- **WHEN** 配布物の検査を走らせる
- **THEN** 検査の終了コードは 0

### Requirement: 手で起こした確かめの組み立ては、下書きのリリースにだけ置き、印を作らない

THE SYSTEM SHALL 本人が手で起こした確かめの組み立て（PR の組み立ての配布物を使う）を、下書き（draft）のリリースにだけ置く。下書きは公開せず、印を作らない。
THE SYSTEM SHALL 下書きのリリースに、本物のリリースと同じ 4 つの配布物と同じリリースの種類（正式版・先行公開）を置く。
THE SYSTEM SHALL 下書きのリリースを作った前と後で、配布元の印 `v*` の数を変えない。
THE SYSTEM SHALL 確かめの下書きを、番号の印 `build-*` の名前で作らない（番号の記録に混ぜない）。
THE SYSTEM SHALL 開発版の確かめの組み立て（手で起こした開発版の作り直しの、公開しない run の配布物を使う）では、携帯の APK を、渡された使い捨ての開発版の鍵で署名してから開発版の配布物の検査を通し、説明文に開発版の決まった文を使った先行公開の下書きにする。印 `nightly` を作らず、動かさない。

導出元: FR-104, FR-105, FR-106。ST52 の深掘り Q5（推奨: ST52 は下書きで確かめ、最初の本物の印は ST53 の後）・premises P16・review/deep.md R7。ST54 の深掘り Q9（推奨: 下書きのリリースと使い捨ての鍵で確かめる）・D10。
★ ST61: PR の組み立ての版が `0.0.1` になった（deep.md Q4・D6）ので、確かめの版を `0.0.1-beta.1` にし、番号の記録と混ぜない一文を足した（D7）。

#### Scenario: 確かめの組み立ては、印を作らずに下書きのリリースになる
- **GIVEN** PR の組み立てでできた 4 つの配布物
- **WHEN** 確かめの組み立ての手順を、偽の配布元に向けて版番号 `0.0.1-beta.1` で走らせる
- **THEN** 手順は下書きで先行公開のリリースを 1 つ作る要求だけを出し、印を作る要求も公開する要求も出さない
- **AND** 下書きの印の名前は `build-` で始まらない

#### Scenario: 確かめの組み立ても、配布物が欠ければ下書きを作らない
- **GIVEN** 4 つの配布物のうち携帯の APK が無い置き場
- **WHEN** 確かめの組み立ての手順を、偽の配布元に向けて走らせる
- **THEN** 手順は 0 でない終了コードで終わり、配布元への要求を 1 つも出さない

#### Scenario: 開発版の確かめの組み立ては、開発版の鍵で署名した下書きになり、印を作らない
- **GIVEN** 手で起こした開発版の作り直しでできた、署名していない携帯の APK を含む 4 つの配布物と、使い捨ての開発版の鍵
- **WHEN** 開発版の確かめの組み立ての手順を、偽の配布元に向けて版番号 `0.4.0-dev.20261102` で走らせる
- **THEN** 手順は、署名の証明書の指紋が使い捨ての開発版の鍵のものの `ashiato-collector-dev-0.4.0-dev.20261102.apk` を含む 4 つで、説明文に開発版の決まった文を使う先行公開の下書きを 1 つ作る要求だけを出し、印を作る要求も動かす要求も公開する要求も出さない

### Requirement: サーバは、組み込んだ画面を同じ番号で配る

THE SYSTEM SHALL 配るサーバの実行ファイルに、画面の組み立て済みのファイルを組み込み、サーバが待ち受ける同じ番号で、`/` に画面の入口、画面の組み立て済みのファイルをその道に配る。
THE SYSTEM SHALL `/api/<道>` を、今の API の `/<道>` と同じ認可・同じ応答で受ける（画面が今使う道のまま）。収集アプリの送り先の道（`/ingest`・`/heartbeat` など）は変えない。
THE SYSTEM SHALL 画面のファイルの応答に `Content-Security-Policy: default-src 'self'; frame-ancestors 'none'` と `Cache-Control: no-store` を付ける（今の `vite preview` と同じ）。
THE SYSTEM SHALL 画面を組み込まずに組み立てたサーバ（開発と試験の組み立て）では、`/` に画面が無いことを示す 404 を返し、API は今のまま動く。
THE SYSTEM SHALL 配る組み立てでは、画面を組み込まずにサーバを組み立てたら失敗させる。
THE SYSTEM SHALL 開発の起動と画面の e2e が使う `vite preview` の画面の配り方を変えない。

導出元: FR-104（★ 2026-10-25。V-01 は S-01 が配る。配るのに Node の実行環境を求めない）。深掘り Q8（推奨）。

#### Scenario: 配ったサーバだけで、Node を入れずに画面が開く
- **GIVEN** 画面を組み込んで組み立てたサーバを DB に繋いで起動した（画面を配る Node のプロセス `vite preview` を介さない。サーバの実行ファイルは画面のファイルを外から読まない）
- **WHEN** 本物のブラウザでサーバの番号の `/` を開き、合言葉でログインする
- **THEN** 画面の入口が開き、ログインの後に画面が `/api/…` から読んだ稼働状況を表示する

#### Scenario: 画面のファイルには、今と同じ守りの見出しが付く
- **GIVEN** 画面を組み込んで組み立てたサーバ
- **WHEN** `/` と、画面の組み立て済みのファイルの 1 つを取る
- **THEN** どちらの応答も `Content-Security-Policy: default-src 'self'; frame-ancestors 'none'` と `Cache-Control: no-store` を持つ

#### Scenario: /api の道は、今の API と同じ応答と認可になる
- **GIVEN** 画面を組み込んで組み立てたサーバ
- **WHEN** `/api/healthz` と `/healthz`、資格情報の無い `/api/events` と `/events` を取る
- **THEN** `/api/healthz` と `/healthz` は同じ本文で、資格情報の無い 2 つはどちらも 401

#### Scenario: /api の道で読んだ画面の読み出しも、今と同じ読み出しの記録が残る
- **GIVEN** 画面を組み込んで組み立てたサーバと、ログインした画面の印
- **WHEN** その印で `/api/events` を読み、続けて `/events` を読む
- **THEN** 読み出しの記録には、2 回とも同じ形の 1 行ずつが残る

#### Scenario: 収集アプリの送り先の道は、今のまま受ける
- **GIVEN** 画面を組み込んで組み立てたサーバ
- **WHEN** 収集アプリの資格情報で `/heartbeat` に生存信号を 1 件送る
- **THEN** 今と同じく受け付けられる

#### Scenario: 画面を組み込まない組み立てでは、/ は 404 で API は動く
- **GIVEN** 画面を組み込まずに組み立てたサーバ
- **WHEN** `/` と `/healthz` を取る
- **THEN** `/` は 404、`/healthz` は今と同じ本文

#### Scenario: 配る組み立てで画面が無ければ、サーバの組み立てが失敗する
- **WHEN** 画面の組み立て済みのファイルの置き場を渡さずに、配る形でサーバを組み立てる
- **THEN** 組み立ては 0 でない終了コードで終わる

### Requirement: コードを触った PR ごとに、配る形の 3 部品を公開せずに組む

WHEN コード（`docs/`・`openspec/`・`*.md` 以外）を触った PR が CI を走らせる THE SYSTEM SHALL サーバ（画面を組み込む。Windows 向けと Linux 向け）・携帯の APK・PC の収集アプリを、配るときと同じ手順で、出所の版を版番号にして組み立てる。ただし Windows 向けの配布物は、組み立ての入力（鍵）が同じ前の組み立ての配布物が CI のキャッシュにあれば、組み直さずにそれを使う（Requirement「PR の CI は、組み立ての入力が同じ Windows の配布物を使い回し、インストールの試験は全部走らせる」）。
THE SYSTEM SHALL その組み立てで、配布物が 1 つでも組めない・配布物の版番号が食い違う・配る組み立ての検査に当たるときに CI を落とす。ただし携帯の APK は debug の鍵で署名し、`.debug` の印でない release の組み立てにし、`.dirty` の検査は綺麗な checkout の上で行う。
THE SYSTEM SHALL その組み立ての配布物をどこにも公開しない（CI の実行の成果物と、使い回しのための CI のキャッシュに置く。どちらも公開しない）。
WHEN PR が `docs/`・`openspec/`・`*.md` だけを触る THE SYSTEM SHALL この組み立てを飛ばす。

導出元: Story の価値（配れる形を壊した Story が、その PR の時点で落ちる）。深掘り Q9（推奨）。premises P6・P9。
★ CH17: Windows 向けの使い回しを認めた（CH17 の深掘り第 1 回 Q1。本人の答え）。使い回しても 3 つの Scenario は成り立つ —— 組み立ての job は走り、配る形を壊す変更は鍵を変えてビルドし直すので、その PR の CI で落ちる。

#### Scenario: コードを触った PR では、配る形の組み立てが走る
- **WHEN** `crates/server/src/lib.rs` を触った PR の CI の出し分けを判定する
- **THEN** 配る形の組み立ての job は走る

#### Scenario: 文書だけの PR では、配る形の組み立てを飛ばす
- **WHEN** `docs/` と `openspec/` だけを触った PR の CI の出し分けを判定する
- **THEN** 配る形の組み立ての job は飛ばされる

#### Scenario: 配る形を壊した PR は、その PR の CI で落ちる
- **WHEN** 配布物の 1 つの組み立てが失敗する木で、配る形の組み立ての手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わる

### Requirement: 配った印 v* は、消せず、動かせない

THE SYSTEM SHALL 配布元に、Git タグ `v*`（ラベルを付けた番号の記録のタグ）と番号の `build-*` の削除・指す commit の付け替え・作成を拒む規則を持たせる。規則は 2 つに分ける: 作成だけを拒む規則は、例外（bypass）を書き込み用のデプロイ鍵だけにする。削除と付け替えを拒む規則には例外を付けない。開発版のタグ `nightly` は毎回付け替えるので、この規則の対象にしない。
THE SYSTEM SHALL ラベルの操作で配布元へ書く前に、workflow の token で読める範囲（規則の種類と対象）で、その規則が有効になっていることを確かめ、有効でなければ何も書かない。
THE SYSTEM SHALL 規則の例外の一覧は管理者にしか読めないので、本人が自分の資格情報で走らせる確かめ（`check-guards.sh owner`）で見る。作成の規則の例外にデプロイ鍵以外がいる・削除か付け替えの規則に例外がある・作成とほかの規則を合わせた規則に例外がある・作成の規則にデプロイ鍵の例外が無い、のどれかなら、確かめは 0 でない終了コードで終わる。
THE SYSTEM SHALL 書き込みできるデプロイ鍵を 1 本だけにし（規則の例外はデプロイ鍵の全部に効く）、その秘密鍵を、枝 `main` からしか使えない Environment `number` の Secret `ASHIATO_TAG_KEY` だけに置く。リポジトリ全体の Secret と別の Environment には置かない。枝のルールの例外にもデプロイ鍵を入れない。本人の確かめ（`check-guards.sh owner`）は、この 3 つも見る。
THE SYSTEM SHALL デプロイ鍵を、印を 1 つ作るだけの job（番号の印は `number.yml` の `tag`、記録のタグは `label.yml` の `record`）にだけ渡す。製品のコードを組む・試験する job と、署名の鍵を持つ job には渡さない。この 2 つの job は、workflow の定義と同じ main の commit の台本だけを走らせ、番号の commit のコードを走らせない。
IF デプロイ鍵が無い・空・鍵として読めない・配布元に断られる THEN THE SYSTEM SHALL ほかの資格情報に替えずに止まり、鍵の中身を出力に出さず、鍵のファイルを残さない。
THE SYSTEM SHALL 印を push する相手を、GitHub の公式の文書にあるホスト鍵に固定する。
THE SYSTEM SHALL Git タグの push か作成で起きる workflow を持たない（デプロイ鍵の push は workflow を起こす）。
THE SYSTEM SHALL 壊れた版を出したときは、印を消さずに main で直し、次の番号へラベルを動かして直す手順を、配る手順の文書に持つ。

導出元: FR-105。FR-124（配った契約の版は受け付け続ける）・FR-129（配った移行は変えない）を印の側で守る。D2（仮）。review/deep.md R10。
印を消すと、配った移行の凍結と送信契約の版の比べが、その版について黙って外れる。
★ 2026-12-29: 作成の例外を、GitHub Actions からデプロイ鍵に替えた。鍵を main からしか使えない Environment に置く・印を作るだけの job に渡す・例外は作成だけ、は本人の決定。書き込みできる鍵を 1 本にする確かめ・台本の commit・ホスト鍵の固定・job の分け方は AI が決めた。
★ ST62: 守る Git タグに `build-*` と作成を足し、例外を本人が確かめる形にした（ST61 の申し送り R3。深掘り Q7。ST62 の premises の C4・P10・P11・P14・P16。review/spec.md R1・R2・R4・R13）。公開した配布物の固定（immutable releases）は求めない —— 開発版の作り直し（`tools/release/publish-nightly.sh:36-47`）は、公開済みの先行公開のリリース `nightly` の配布物を置き換え、タグ `nightly` を強制で動かすので、固定を入れると開発版が作り直せない。確かめる時点を、タグ `v*` の公開からラベルの操作の書く前へ移した（D13（仮））。直し方を「次の版」から「main で直して次の番号」にした（深掘り Q3。D9（仮））。旧い本文は「印 `v*` の削除と、印 `v*` が指す commit の付け替えを拒む規則」。

#### Scenario: 印の規則が入っていなければ、公開しない
- **GIVEN** 印 `v*` の削除と付け替えを拒む規則を持たない偽の配布元
- **WHEN** 公開の前の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、規則が無いことが示される

#### Scenario: 印の規則が入っていれば、公開の前の確かめを通る
- **GIVEN** `refs/tags/v*` と `refs/tags/build-*` の削除・付け替え・作成を拒む規則が有効な偽の配布元
- **WHEN** 公開の前の確かめを走らせる
- **THEN** 確かめの終了コードは 0

#### Scenario: 番号の印 build-* を守る規則が無ければ、公開しない
- **GIVEN** 印 `v*` の削除・付け替え・作成は拒むが、`build-*` を含まない規則だけを持つ偽の配布元
- **WHEN** 公開の前の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、`build-*` を守る規則が無いことが示される

#### Scenario: 印の作成を拒まない規則では、公開しない
- **GIVEN** `v*` と `build-*` の削除と付け替えは拒むが、作成を拒む規則を持たない偽の配布元
- **WHEN** 公開の前の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、作成を拒む規則が無いことが示される

#### Scenario: 作成の例外にデプロイ鍵以外がいる規則では、本人の確かめが落ちる
- **GIVEN** 作成を拒む規則の例外に、デプロイ鍵と管理者の役割がいる・GitHub Actions だけがいる・何もいない、のどれかの偽の配布元
- **WHEN** `check-guards.sh owner` を走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、その例外か、デプロイ鍵の例外が無いことが示される

#### Scenario: 削除か付け替えの規則に例外があれば、本人の確かめが落ちる
- **GIVEN** 削除と付け替えを拒む規則に例外がある、または作成と削除・付け替えを 1 つに合わせた規則にデプロイ鍵の例外がある偽の配布元
- **WHEN** `check-guards.sh owner` を走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、その規則が示される

#### Scenario: 書き込みできるデプロイ鍵が 1 本でなければ、本人の確かめが落ちる
- **GIVEN** 書き込みできるデプロイ鍵が 0 本か 2 本の偽の配布元
- **WHEN** `check-guards.sh owner` を走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、本数が示される

#### Scenario: 印を作る鍵が Environment number だけに無ければ、本人の確かめが落ちる
- **GIVEN** `ASHIATO_TAG_KEY` がリポジトリ全体の Secret か別の Environment にもある、または Environment `number` に無い偽の配布元
- **WHEN** `check-guards.sh owner` を走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、その置き場が示される

#### Scenario: 作成の例外がデプロイ鍵だけで、削除と付け替えに例外が無ければ、本人の確かめを通る
- **GIVEN** 作成だけを拒みデプロイ鍵だけを例外にした規則と、削除・付け替えを拒み例外の無い規則があり、書き込みできるデプロイ鍵が 1 本で、鍵が Environment `number` だけにある偽の配布元
- **WHEN** `check-guards.sh owner` を走らせる
- **THEN** 確かめの終了コードは 0

#### Scenario: 印を作る鍵は、印を 1 つ作るだけの job にだけ渡る
- **GIVEN** 印を作る job に手順を足す・取り出す commit を替える・権限を広げる・Environment を替えるか、ほかの job か workflow から鍵か Environment `number` を参照する偽の木
- **WHEN** 守りの確かめの台本の workflow の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる。手を加えない木では通る

#### Scenario: デプロイ鍵が無い・空・読めない・登録されていないときは、印を作らずに止まる
- **WHEN** その鍵で、番号の印を作る手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、印はできず、出力に鍵の中身は無く、鍵のファイルは残らない

#### Scenario: 印を作る手順は、番号の形・commit の形・main に直に並ぶ commit かを見る
- **WHEN** 形の違う番号か、40 桁でない commit か、main に直に並ばない commit を渡して印を作る手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、印を作る要求を出さない

### Requirement: 開発版かどうかは、組み立てのときの版番号で決まる

THE SYSTEM SHALL 3 部品（サーバ・携帯の収集アプリ・PC の収集アプリ）のそれぞれが、自分が開発版か正式版か（以下「系統」）を、組み立てのときの版番号だけから決める。版番号が `-dev.` を含めば開発版、含まなければ正式版（ベータ版を含む）とする。
THE SYSTEM SHALL 版番号を渡さずに手で組んだ部品（版番号は出所の版のまま）を正式版として振る舞わせる。
THE SYSTEM SHALL 系統を、実行時の設定（環境変数・設定のファイル）で変える口を持たない。

導出元: FR-106。深掘り Q1（推奨: 組み立てのときの版番号で決める）。D1。

#### Scenario: 版番号に -dev. を持つ組み立ては開発版になる
- **WHEN** 版番号 `0.4.0-dev.20261102`・`0.4.0`・`0.4.0-beta.2` の系統を決める
- **THEN** 1 つ目は開発版、2 つ目と 3 つ目は正式版

#### Scenario: 版番号を渡さずに組んだ部品は正式版として振る舞う
- **GIVEN** 版番号を渡さずに組んだ PC の収集アプリ
- **WHEN** 自動起動の項目の名前と通知の差出人を読む
- **THEN** 自動起動の項目は `ashiato-collector.cmd`、通知の差出人は `dev.ashiato.collector`

#### Scenario: 系統の名前の環境変数を渡しても、系統は変わらない
- **GIVEN** 版番号 `0.4.0-dev.20261102` で組んだ PC の収集アプリとサーバ
- **WHEN** 環境変数 `ASHIATO_CHANNEL=official` を渡して、自動起動の項目の名前と、サーバの契約の問い合わせの見出し `Ashiato-Channel` を読む
- **THEN** 自動起動の項目は `ashiato-collector-dev.cmd`、見出しは `dev`

### Requirement: 携帯の開発版は、正式版と別のアプリとして並べて入り、名前で見分けられる

THE SYSTEM SHALL 携帯の収集アプリの開発版を、正式版と同じ端末に並べて入れられるようにし、開発版を入れても正式版のアプリと端末内の記録（未送信を含む）をそのまま残す。
THE SYSTEM SHALL 開発版のアプリの名前を「あしあと。開発版」にし、正式版の名前「あしあと。」を変えない。
THE SYSTEM SHALL 開発版に、正式版と同じ収集を全部持たせる（動かす収集を開発版だけ減らさない）。

導出元: FR-106・扉 34。深掘り Q7（推奨: 名前に「開発版」を付ける）・Q10（推奨: 全部を動かす）。premises の P1・P2・P3・C1。

#### Scenario: 開発版を入れても、正式版の端末内の記録は残る
- **GIVEN** 正式版の携帯の収集アプリが入り、端末内に未送信の記録を 1 件以上持つエミュレータ
- **WHEN** 同じエミュレータに開発版の携帯の収集アプリを入れる
- **THEN** 両方のアプリ（`dev.ashiato.collector` と `dev.ashiato.collector.dev`）が入っていて、正式版の未送信の件数は入れる前と同じ

#### Scenario: 開発版のアプリの名前は「あしあと。開発版」で、正式版は「あしあと。」のまま
- **WHEN** 版番号 `0.4.0-dev.20261102` と `0.4.0` で組み立てた携帯の APK のアプリの名前を読む
- **THEN** 開発版は「あしあと。開発版」、正式版は「あしあと。」

#### Scenario: 開発版の携帯の収集アプリは、正式版と同じ権限と常駐の口を持つ
- **WHEN** 版番号 `0.4.0-dev.20261102` と `0.4.0` で組み立てた携帯の APK の、求める権限・前景サービス・受け手の一覧を比べる
- **THEN** アプリ識別子から作られる名前を除いて、2 つの一覧は同じ

### Requirement: PC の収集アプリの開発版は、自動起動の項目・通知の差出人・実行ファイルの名前を正式版と分ける

WHERE PC の収集アプリが開発版である THE SYSTEM SHALL 自動起動の項目を `ashiato-collector-dev.cmd`、通知の差出人を `dev.ashiato.collector.dev`（表示名「ashiato 開発版」）にする。
WHERE PC の収集アプリが正式版である THE SYSTEM SHALL 今の名前（自動起動の項目 `ashiato-collector.cmd`、通知の差出人 `dev.ashiato.collector`、表示名「ashiato」）を変えない。
THE SYSTEM SHALL 開発版の PC の収集アプリの配布物の中の実行ファイルを `ashiato-collector-windows-dev.exe` にし、正式版の `ashiato-collector-windows.exe` と同じフォルダに置いても上書きしない。
THE SYSTEM SHALL 開発版の自動起動を仕込む操作で、正式版の自動起動の項目と通知の差出人の登録を書き換えない（逆も同じ）。

導出元: FR-106。深掘り Q1（推奨）・Q7（推奨）。premises の P4・C6。review/deep.md R10。深掘り第 2 回 Q14（本人の答え: 系統で選び、値はこのまま）。D1・D8。

#### Scenario: 開発版の PC の収集アプリは、開発版の自動起動の項目と差出人を使う
- **GIVEN** 版番号 `0.4.0-dev.20261102` で組んだ PC の収集アプリ
- **WHEN** 自動起動の項目の名前と、通知の差出人とその表示名を読む
- **THEN** 自動起動の項目は `ashiato-collector-dev.cmd`、通知の差出人は `dev.ashiato.collector.dev`、表示名は「ashiato 開発版」

#### Scenario: 同じ PC に並べると、正式版と開発版の自動起動の項目と差出人が両方残る
- **GIVEN** Windows の上で、正式版の自動起動を仕込み、正式版の差出人を登録した使い捨ての利用者の置き場
- **WHEN** 開発版の自動起動を仕込み、開発版の差出人を登録し、続けて正式版の自動起動をもう一度仕込む
- **THEN** スタートアップに `ashiato-collector.cmd` と `ashiato-collector-dev.cmd` が両方あり、開発版を仕込んだ後の `ashiato-collector.cmd` の中身は仕込む前と同じで、正式版を仕込み直した後の `ashiato-collector-dev.cmd` の中身も前と同じで、登録簿に `dev.ashiato.collector`（表示名「ashiato」）と `dev.ashiato.collector.dev`（表示名「ashiato 開発版」）が両方ある

#### Scenario: 開発版の PC の収集アプリの配布物の実行ファイルは、-dev の名前を持つ
- **WHEN** 版番号 `0.4.0-dev.20261102` と `0.4.0` で PC の収集アプリの配布物を組み、zip の中身を読む
- **THEN** 開発版の zip の実行ファイルは `ashiato-collector-windows-dev.exe`、正式版の zip の実行ファイルは `ashiato-collector-windows.exe`

### Requirement: PC の収集アプリの開発版は、置き場と端末識別子を自分で分け、除外の登録は渡された置き場のものを読む

WHERE PC の収集アプリが開発版である THE SYSTEM SHALL 渡された置き場（`ASHIATO_STATE_DIR`）の下の `dev` を自分の置き場（未送信・送った印・履歴の取得の印・二重起動の印）にし、端末識別子を、渡された値（`ASHIATO_DEVICE_ID`）の末尾に `-dev` を付けた値にする（渡された値がすでに `-dev` で終わるなら付け足さない）。
WHERE PC の収集アプリが開発版である THE SYSTEM SHALL 自動起動の項目に、渡された置き場と端末識別子を（`dev` を掘る前・`-dev` を付ける前の値のまま）書く（次のログオンで同じ規則がもう一度当たり、二重に掘らない）。
WHERE PC の収集アプリが開発版である THE SYSTEM SHALL 除外の登録を、前景の窓の記録でもブラウザの履歴の取り込みでも、自分の置き場ではなく渡された置き場の `exclusions.json` から読む（正式版と同じ置き場を渡せば、正式版で登録した除外がそのまま効く）。
THE SYSTEM SHALL 正式版の PC の収集アプリの置き場・端末識別子・除外の読み方を変えない。
THE SYSTEM SHALL 正式版と開発版に同じ置き場を渡しても、両方が起動して収集する（二重起動の止めで片方が黙って終わらない）。

導出元: FR-106・FR-83（除外）。深掘り Q2（推奨）。premises の P5。ST51 premises 9 の申し送り。review/deep.md R2・R3。D2。影響の判断 IMP-01（第 1 回の合意で「仕様を直す」。ブラウザの履歴の取り込みも同じ置き場から読む）。

#### Scenario: 開発版は、渡された置き場の下の dev を置き場にする
- **GIVEN** 版番号 `0.4.0-dev.20261102` の PC の収集アプリに、置き場 `<使い捨ての置き場>` と端末識別子 `pc-01` を渡す
- **WHEN** 設定を読む
- **THEN** 自分の置き場は `<使い捨ての置き場>/dev`、端末識別子は `pc-01-dev`

#### Scenario: 開発版の自動起動の項目は、渡された置き場と端末識別子をそのまま書く
- **GIVEN** 版番号 `0.4.0-dev.20261102` の PC の収集アプリに、置き場 `<使い捨ての置き場>` と端末識別子 `pc-01` を渡す
- **WHEN** 自動起動の項目の中身を作る
- **THEN** `ashiato-collector-dev.cmd` の中の置き場は `<使い捨ての置き場>`、端末識別子は `pc-01`（`dev` も `-dev` も付いていない）

#### Scenario: すでに -dev で終わる端末識別子には、重ねて付けない
- **GIVEN** 版番号 `0.4.0-dev.20261102` の PC の収集アプリに、端末識別子 `pc-01-dev` を渡す
- **WHEN** 設定を読む
- **THEN** 端末識別子は `pc-01-dev`

#### Scenario: 正式版は、渡された置き場と端末識別子をそのまま使う
- **GIVEN** 版番号 `0.4.0` の PC の収集アプリに、置き場 `<使い捨ての置き場>` と端末識別子 `pc-01` を渡す
- **WHEN** 設定を読む
- **THEN** 自分の置き場は `<使い捨ての置き場>`、端末識別子は `pc-01`

#### Scenario: 開発版は、渡された置き場の除外の登録を読む
- **GIVEN** 渡された置き場の `exclusions.json` に題名 `パスワード管理` の除外があり、`<置き場>/dev` には除外の登録が無い
- **WHEN** 開発版の PC の収集アプリが、題名 `パスワード管理` の前景の窓を記録する
- **THEN** その窓の本文（題名）は記録されない

#### Scenario: 開発版は、ブラウザの履歴の取り込みでも渡された置き場の除外の登録を読む
- **GIVEN** 渡された置き場の `exclusions.json` に URL `example.test/1` を含む訪問を除く登録があり、`<置き場>/dev` には除外の登録が無く、ブラウザの履歴に `example.test/1` と `example.test/2` の訪問がある
- **WHEN** 開発版の PC の収集アプリが、初めてブラウザの履歴を取り込んで送る
- **THEN** 送る本文に `example.test/1` の訪問は無く、`example.test/2` の訪問はある

#### Scenario: 正式版と同じ置き場を渡しても、開発版と正式版は両方起動する
- **GIVEN** 同じ置き場と端末識別子を渡した正式版と開発版の PC の収集アプリ
- **WHEN** 正式版を起動したまま開発版を起動する
- **THEN** 開発版は二重起動の止めに当たらず、二重起動の印は `<置き場>` と `<置き場>/dev` に 1 つずつあり、2 つの未送信の道は別

### Requirement: DB は最初に移行を当てた系統のもので、違う系統のサーバと migrate は何も書かずに止まる

THE SYSTEM SHALL D-01 の系統を、版の記録のうち最初に当てた行（当てた時刻が最も古い行。同じ時刻なら名前の順で最初）の組み立ての版番号で決める（`-dev.` を含めば開発版の DB、含まなければ正式版の DB）。
THE SYSTEM SHALL 版の記録の schema が無い D-01 のうち、ashiato の schema（`core`）を持つもの（版の記録より前の D-01）を正式版の D-01 とみなし、`core` を持たない空の D-01 と、版の記録の行が 1 つも無い D-01（最初の移行が落ちた D-01）を系統の無い D-01 とする。
IF サーバか `migrate` が、自分と違う系統の D-01 に繋がる THEN THE SYSTEM SHALL 退避も版の適用も付与も更新の履歴の行も書かずに、終了コード 4 で終わり、標準エラーの 1 行目に `error: kind=channel_mismatch`、続く行に D-01 の系統と自分の系統を示す。
THE SYSTEM SHALL 系統の検査を、版の食い違いの検査（知らない版・まだ当たっていない版）より先に、サーバでは待ち受けを開く前に行う。
WHEN 系統の無い D-01 に `migrate` が版を当てる THE SYSTEM SHALL その D-01 を、当てた組み立ての系統の D-01 にする（版の記録の行が当てた組み立ての版番号を持つことによる。別の印の表を足さない）。
THE SYSTEM SHALL 系統の検査を外す設定を持たない。

導出元: FR-106（開発版のサーバは正式版と別の D-01 に繋ぐ）・FR-117。深掘り Q3（推奨: DB に系統の印を残し、違う側は何も書かずに止まる）。premises の P6・P13。review/deep.md R12。D3。

#### Scenario: 開発版の migrate は、正式版の DB に 1 つも当てずに止まる
- **GIVEN** 正式版の組み立てで全部の版を当てた DB
- **WHEN** 開発版の組み立てで `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 4 で、標準エラーの 1 行目は `error: kind=channel_mismatch`、続く行に DB の系統 `official` と自分の系統 `dev` があり、版の記録・更新の履歴の行の数は走らせる前と同じで、退避の置き場にファイルは増えない

#### Scenario: 開発版のサーバは、正式版の DB では起動しない
- **GIVEN** 正式版の組み立てで全部の版を当てた DB
- **WHEN** 開発版の組み立てでサーバを起動する
- **THEN** 待ち受けを開かずに終了コード 4 で終わり、標準エラーの 1 行目は `error: kind=channel_mismatch`

#### Scenario: 正式版の migrate とサーバは、開発版の DB では止まる
- **GIVEN** 空の DB に開発版の組み立てで全部の版を当てた DB
- **WHEN** 正式版の組み立てで `ashiato-server migrate` を走らせ、別の回にサーバを起動する
- **THEN** どちらも終了コード 4 で終わり、標準エラーの 1 行目は `error: kind=channel_mismatch`、版の記録の行の数は変わらない

#### Scenario: 空の DB に開発版の migrate を当てると、開発版の DB になる
- **GIVEN** 表を 1 つも持たない空の DB
- **WHEN** 開発版の組み立てで `ashiato-server migrate` を走らせ、続けて開発版の組み立てでサーバを起動する
- **THEN** migrate は終了コード 0 で、版の記録の全部の行の組み立ての版番号が `-dev.` を含み、サーバの `/healthz` が 200 を返す

#### Scenario: 版の記録の無い古い DB には、開発版の migrate は当てずに止まる
- **GIVEN** 版の記録を持たない組み立てで全部の版を当てた DB（版の記録の schema が無く、ashiato の表はある）
- **WHEN** 開発版の組み立てで `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 4 で、標準エラーの 1 行目は `error: kind=channel_mismatch`、版の記録の schema は作られない

#### Scenario: 版の記録の行が 1 つも無い DB には、どちらの系統の migrate も当てる
- **GIVEN** 版の記録の schema はあるが行が 1 つも無い DB
- **WHEN** 開発版の組み立てで `ashiato-server migrate` を走らせる
- **THEN** 系統の食い違いで止まらず（終了コードは 4 でない）、当てた版の行の組み立ての版番号は `-dev.` を含む

#### Scenario: 系統が同じなら、今どおり当てて起動する
- **GIVEN** 正式版の組み立てで全部の版を当てた DB
- **WHEN** 同じ版の正式版の組み立てで `ashiato-server migrate` を走らせ、サーバを起動する
- **THEN** migrate は終了コード 0、サーバの `/healthz` は 200

#### Scenario: 系統が違い、知らない版もある DB では、系統の食い違いを示す
- **GIVEN** 正式版の組み立てで全部の版を当て、版の記録に開発版の知らない版の行を 1 つ足した DB
- **WHEN** 開発版の組み立てでサーバを起動する
- **THEN** 終了コードは 4（3 でない）で、標準エラーの 1 行目は `error: kind=channel_mismatch`

### Requirement: 移行の名前を変えた・消したときは、旧名の対応を残せば、旧名で当てた DB でもサーバが動く

THE SYSTEM SHALL 移行の旧名の対応を `migrations/LINEAGE` に置き、1 行に `renamed <旧名> <今の名前>`・`removed <旧名>`・`rewritten <名前> <直しの移行の名前>` のどれか 1 つを書く（`#` で始まる行と空の行は読まない）。
THE SYSTEM SHALL サーバと `migrate` が版の記録と自分の知る版を比べるときに、`renamed` の旧名の行を今の名前の版が当たっているものとして読み（今の名前の版をもう一度当てない）、`removed` の旧名の行を知っている版として読む（知らない版として止まらない）。
THE SYSTEM SHALL 旧名の対応が無い名前は今どおり知らない版として扱い、止まるときにその名前と、その行を当てた組み立ての版番号と commit を示す（今の `error: kind=db_ahead` の形）。
THE SYSTEM SHALL `migrations/LINEAGE` の形が決めた形でない行・`renamed` の今の名前と `rewritten` の 2 つの名前が `migrations/ORDER` に無い行・`rewritten` の直しの移行が `ORDER` で直す移行より前にある行を、移行の形の検査で落とす。
THE SYSTEM SHALL 旧名の対応を読むことで、版の記録の行を書き換えない・消さない。

導出元: FR-106・FR-117。深掘り Q4（推奨: 止まったら原因を示し、DB は書き換えない。main 側で直す）。premises の P6・P7・P8。ST52 review/deep.md R11 の申し送り。D4。

#### Scenario: 名前を変えた移行は、旧名の対応があれば、旧名で当てた DB でも起動し、当て直さない
- **GIVEN** 版 `A` を当てた DB と、`A` を `B` へ名前だけ変え、`migrations/LINEAGE` に `renamed A B` を書いた組み立て
- **WHEN** その組み立てで `ashiato-server migrate` を走らせ、サーバを起動する
- **THEN** migrate は `B` を当てずに終了コード 0 で終わり、版の記録の行の数は変わらず（`A` の行はそのまま）、サーバの `/healthz` は 200

#### Scenario: 消した移行は、消したことの対応があれば、それを当てた DB でも起動する
- **GIVEN** 版 `A` を当てた DB と、`A` を `migrations/ORDER` から消し、`migrations/LINEAGE` に `removed A` を書いた組み立て
- **WHEN** その組み立てでサーバを起動する
- **THEN** `/healthz` は 200 で、版の記録の `A` の行は残っている

#### Scenario: 旧名の対応が無ければ、今どおり知らない版で止まり、その名前と当てた組み立てを示す
- **GIVEN** 版 `A` を当てた DB と、`A` を `B` へ名前を変え、`migrations/LINEAGE` に何も書かない組み立て
- **WHEN** その組み立てでサーバを起動する
- **THEN** 終了コードは 3 で、標準エラーの 1 行目は `error: kind=db_ahead`、続く行に `  db: A (<その行の版番号> <その行の commit>)` がある

#### Scenario: 旧名の対応の形が違えば、移行の形の検査が落ちる
- **GIVEN** `migrations/LINEAGE` に `moved A B`・`renamed A`・`renamed A <ORDER に無い名前>`・`rewritten C D`（`D` が `ORDER` で `C` より前）のどれか 1 行を書いた木
- **WHEN** 移行の形の検査を走らせる
- **THEN** どの場合も検査は 0 でない終了コードで終わり、その行が示される

### Requirement: 開発版に載った移行を、旧名の対応なしに変えた変更は CI で落ちる

THE SYSTEM SHALL 印 `nightly` の版にある移行について、`migrations/ORDER` から消すこと・名前を変えることを、`migrations/LINEAGE` に `removed` か `renamed` の対応が無ければ、CI の検査で落とす。
THE SYSTEM SHALL `renamed <旧名> <今の名前>` で名前を変えた移行は、今の名前の中身を印 `nightly` の版の旧名の中身と比べる（名前を変えて中身も変えたなら `rewritten` も求める）。
IF 検査する木が浅い（履歴が途中で切れている）THEN THE SYSTEM SHALL 印を見る前に検査を通さず、履歴が浅いことを示す。
THE SYSTEM SHALL 印 `nightly` の版にある移行の中身（前進側の `.sql`）を変えることを、`migrations/LINEAGE` に、その移行を直す `rewritten <名前> <直しの移行の名前>` が無ければ、CI の検査で落とす。
THE SYSTEM SHALL 印 `nightly` の後に足した移行と、戻し手順（`.down.sql`）の変更は落とさない。
WHILE 印 `nightly` が無い THE SYSTEM SHALL 何も見ずに検査を通す。
IF 印 `nightly` はあるが、その版の移行を取り出せない THEN THE SYSTEM SHALL 検査を通さない。
THE SYSTEM SHALL この検査を、配った印 `v*` の凍結（「配った移行は、名前も中身も変えられない」）と別に持ち、配った印の検査が数える印に `nightly` を足さない。

導出元: FR-106。深掘り Q4（推奨: main 側で直す）。深掘り第 2 回 Q11（本人の答え: 動く印 nightly 1 つを基準に比べる。Q5 の答えに乗る）。premises の P7・P8・P9。ST52 Q10（本人の答え: 開発版の印は配った印に数えない）。D5。

#### Scenario: 開発版に載った移行の名前を変えて旧名の対応が無ければ、検査が落ちる
- **GIVEN** 印 `nightly` の版に移行 `A` があり、今の木で `A` を `B` へ名前を変え、`migrations/LINEAGE` に何も書かない木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、`A` の名前が示される

#### Scenario: 開発版に載った移行の名前を変えても、旧名の対応があれば通る
- **GIVEN** 上の木の `migrations/LINEAGE` に `renamed A B` を書いた木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査の終了コードは 0

#### Scenario: 名前を変えて中身も変えた移行は、旧名の対応だけでは落ちる
- **GIVEN** 印 `nightly` の版に移行 `A` があり、今の木で `A` を `B` へ名前を変えて中身も変え、`migrations/LINEAGE` に `renamed A B` だけを書いた木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、`B` の名前と、直しの移行を足して `rewritten` を書くことが示される

#### Scenario: 浅い木では、開発版に載った移行の検査は通らない
- **GIVEN** 印 `nightly` のある木を深さ 1 で clone した木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、出力に「履歴が浅い」を含む

#### Scenario: 開発版に載った移行の中身を変えて直しの対応が無ければ、検査が落ちる
- **GIVEN** 印 `nightly` の版に移行 `A` があり、今の木で `A` の中身を変え、`migrations/LINEAGE` に何も書かない木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、`A` の名前と、直しの移行を足して `rewritten` を書くことが示される

#### Scenario: 開発版に載った移行の中身を変えても、直しの移行の対応があれば通る
- **GIVEN** 上の木に直しの移行 `C` を `ORDER` の末尾に足し、`migrations/LINEAGE` に `rewritten A C` を書いた木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査の終了コードは 0

#### Scenario: 印 nightly が無ければ、開発版に載った移行の検査は通る
- **GIVEN** 印 `nightly` が無い木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査の終了コードは 0

#### Scenario: 印 nightly の後に足した移行は、変えても通る
- **GIVEN** 印 `nightly` の後に移行 `N` を足し、さらに `N` の中身を変えた木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査の終了コードは 0

#### Scenario: 開発版に載った移行の戻し手順は、変えても通る
- **GIVEN** 印 `nightly` の版にある移行 `A` の `.down.sql` だけを変えた木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査の終了コードは 0

#### Scenario: 印 nightly の版の移行を取り出せなければ、検査は通らない
- **GIVEN** 印 `nightly` が、`migrations/ORDER` を持たない commit を指す木
- **WHEN** 開発版に載った移行の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる

### Requirement: 開発版のサーバは、正式版と取り合わない既定の待ち受け・ログインの名前・退避の置き場を持つ

WHERE サーバが開発版である THE SYSTEM SHALL 既定の待ち受けを `127.0.0.1:18788`、画面のログインのクッキーの名前を `ashiato_session_dev`、移行の前の退避の既定の置き場を `backups/pre-migrate-dev` にする。
WHERE サーバが正式版である THE SYSTEM SHALL 今の既定（待ち受け `127.0.0.1:18787`・クッキー `ashiato_session`・退避 `backups/pre-migrate`）を変えない。
THE SYSTEM SHALL 待ち受けと退避の置き場を明示の設定（`BIND`・`MIGRATE_BACKUP_DIR`）で渡したときは、系統に依らずその値を使う。

導出元: FR-106。深掘り第 2 回 Q14（本人の答え: 系統（D1 の組み立てのときの版番号）で選び、値はこのまま）。premises の C2・C6・C7・C8・P12・P17。review/deep.md R10。D8。

#### Scenario: 開発版のサーバの既定は、正式版と別の待ち受け・クッキー・退避の置き場
- **WHEN** 開発版として振る舞うサーバの、既定の待ち受け・画面のログインで返すクッキーの名前・移行の前の退避の既定の置き場を読む
- **THEN** 待ち受けは `127.0.0.1:18788`、クッキーは `ashiato_session_dev`、退避の置き場は `backups/pre-migrate-dev`

#### Scenario: 正式版のサーバの既定は、今のまま
- **WHEN** 正式版として振る舞うサーバの、既定の待ち受け・画面のログインで返すクッキーの名前・移行の前の退避の既定の置き場を読む
- **THEN** 待ち受けは `127.0.0.1:18787`、クッキーは `ashiato_session`、退避の置き場は `backups/pre-migrate`

#### Scenario: 開発版のサーバの画面のログインは、開発版の名前のクッキーだけを使う
- **GIVEN** 開発版として振る舞うサーバに画面のログインをして得た値
- **WHEN** その値を `ashiato_session_dev` の名前で付けて、また別の回に `ashiato_session` の名前で付けて、ログインの要る画面の API を引く
- **THEN** `ashiato_session_dev` では 200、`ashiato_session` では 401。ログインの応答の `Set-Cookie` は `ashiato_session_dev` だけを書き、`ashiato_session` を書かない

#### Scenario: 待ち受けと退避の置き場を明示で渡せば、開発版でもその値を使う
- **GIVEN** 開発版として振る舞うサーバに、`BIND=127.0.0.1:19999` と `MIGRATE_BACKUP_DIR=<使い捨ての置き場>` を渡す
- **WHEN** 待ち受けと移行の前の退避の置き場を読む
- **THEN** 待ち受けは `127.0.0.1:19999`、退避の置き場は `<使い捨ての置き場>`

### Requirement: 開発版のリリースには、サポートしないことを説明文の先頭に書く

THE SYSTEM SHALL 開発版を公開するたびに、開発版のリリースの説明文を、リポジトリに置いた決まった文で書き直す。決まった文の 1 行目は「この開発版はサポートしません。」で始まる（2 行目以降は文書として直してよい）。
IF 書き直した後に読んだ説明文の 1 行目が「この開発版はサポートしません。」で始まらない THEN THE SYSTEM SHALL 公開の手順を 0 でない終了コードで終える。
THE SYSTEM SHALL 印 `nightly` を動かす手順を、説明文を書き直して確かめた後に置く。

導出元: FR-106（サポートしないことを配布元に明記する）。深掘り Q8（推奨: 説明文の先頭に書き、公開のたびに書き直す）。premises の P11。D9。

#### Scenario: 開発版を公開するたびに、説明文は決まった文で書き直される
- **GIVEN** 説明文が「開発版（main の毎日の組み立て）。携帯の APK は ST54 まで含まない」の開発版のリリースがある配布元を模した偽の `gh`
- **WHEN** 開発版の公開の手順を走らせる
- **THEN** リリースの説明文を決まった文のファイルで書き直す要求が出て、書き直した後の説明文の 1 行目は「この開発版はサポートしません。」で始まる

#### Scenario: 説明文の先頭にサポートしない旨が無ければ、公開の手順は落ちる
- **GIVEN** 説明文を書き直す要求を受けても、説明文を前のまま返す偽の `gh`
- **WHEN** 開発版の公開の手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、印 `nightly` を動かす要求は出ない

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

### Requirement: サーバは Windows のサービスとして動き、設定と秘密を状態の置き場のファイルから読む

THE SYSTEM SHALL サーバの実行ファイルに、Windows のサービスとして動く口（`ashiato-server service`）を持たせ、サービスの開始と停止の知らせを受ける。
WHEN サービスの停止を知らされる THE SYSTEM SHALL 新しい求めの受け付けを止め、今の取り込みと書き出しを書き終えるか打ち切りの印を残してから終わる。
WHILE サービスとして動く THE SYSTEM SHALL 設定と秘密を、状態の置き場の設定のファイル（`settings\server.json`）から読み、サービスの登録簿（環境変数）から秘密を読まない。
THE SYSTEM SHALL 表の所有者（移行を当て、削除の門のトリガを外せる役割）の合言葉を `settings\server.json` に置かず、親から受け継がず管理者と SYSTEM だけが読み書きできる `settings\owner.json` に置き、サーバのサービスのプロセスに渡さない。移行の段・`repair` はそこから読む。
THE SYSTEM SHALL インストーラが、サービスの登録簿（サービスの環境変数と起動の引数）に秘密を書かない。
IF 設定のファイルが無い・読めない・形が違う THEN THE SYSTEM SHALL サーバを起動せず、どれに当たるかを理由にログに書いて終わり、秘密の値をログに出さない。
WHILE サービスとして起動する THE SYSTEM SHALL DB が接続を受けるまで 120 秒まで待ってから起動の検査（DB の版・役割・合言葉）に入り、待つ間は起動を失敗にしない。
IF 120 秒待っても DB に繋げない THEN THE SYSTEM SHALL DB に繋げないことを理由にログに書いて終わる（サービスの回復が起こし直す）。
THE SYSTEM SHALL サービスとして動かない（開発の台本で起こす）ときの、環境変数から設定を読む今の振る舞いを変えない。

導出元: FR-108・FR-109・FR-110。C2 / C4 / C11 / review/deep.md R8・deep.md Q11（review/code.md R48）。
サービスの登録簿は同じ PC のほかのアカウントが読める（premises P7）ので、秘密を置かない。サーバは起動の時に DB へ 1 度だけ繋いで繋げなければ終わる（`lib.rs`）ので、サービスでは DB の起動を待つ。

#### Scenario: サービスの登録簿に秘密が無い

- **WHEN** インストールした後に、2 つのサービスの登録簿の鍵（`HKLM\SYSTEM\CurrentControlSet\Services\ashiato-*`）の値をすべて読む
- **THEN** どの値にも、DB の合言葉・API の合言葉・ログインの印の鍵・画面の合言葉の照らすための値が含まれない

#### Scenario: 表の所有者の合言葉は、サーバのサービスが読めないファイルにだけある

- **WHEN** インストールした後に、`settings\server.json` の鍵と、`settings\owner.json` の中身と権限（ACL）を読み、別の利用者として `owner.json` を開く
- **THEN** `server.json` に表の所有者の接続（`DATABASE_OWNER_URL`）が無く、`owner.json` にだけあり、`owner.json` は親から受け継がず、権限の主体は `Administrators` と `SYSTEM` だけで、別の利用者は開けない

#### Scenario: 設定のファイルが無いと、理由を書いて起動しない

- **WHEN** 設定のファイルを退けて `ashiato-server` を開始する
- **THEN** サービスは実行中にならず、状態の置き場のサーバのログに設定のファイルが無いことが書かれ、ログのどこにも秘密の値が無い

#### Scenario: DB の起動が遅れても、サーバのサービスは待ってから起きる

- **WHEN** DB が接続を受け始めるまでの間（試験の組み立ての差し込みで 20 秒遅らせる）に `ashiato-server` を開始する
- **THEN** サーバは異常に終わらず、DB が接続を受けた後に `/healthz` に 200 で答える

#### Scenario: DB が 120 秒開かなければ、理由を書いて終わる

- **WHEN** DB が接続を受けない状態（試験の組み立ての差し込みで、DB の番号を開かない）で `ashiato-server` を開始する
- **THEN** 120 秒を過ぎた後にサーバは終わり、`logs\server` の今日のファイルに DB に繋げないことが書かれている

#### Scenario: サービスの停止を受けると、書き途中の書き出しを残さずに終わる

- **WHEN** 書き出しが走っている間に `ashiato-server` を止める
- **THEN** サービスは停止し、書き出しの置き場に `.` で始まる書き途中のファイルが残らず、次に起きたときに書き出しの状態が「走っていない」である

#### Scenario: 開発の台本で起こすサーバは、今までどおり環境変数を読む

- **WHEN** 設定のファイルを置かずに、`.env` の環境変数で `ashiato-server` を（サービスでなく）起こす
- **THEN** サーバは環境変数の設定で起き、`/healthz` に 200 で答える

### Requirement: 配る DB は、OS に依らない文字の並べ方と合言葉の認証で作り、手元でだけ待ち受ける

WHEN インストーラが DB を初めて作る THE SYSTEM SHALL 同梱の PostgreSQL 17 で、文字の並べ方を OS に依らない形（`builtin` の `C.UTF-8`）、符号化を `UTF8` にし、データのチェックサムを付けて作る。
THE SYSTEM SHALL DB のデータを、PostgreSQL のメジャー版ごとに分けた状態の置き場の中の場所（`db\17`）に置く。
THE SYSTEM SHALL 配る DB のどの接続（手元の接続を含む）にも合言葉の認証（`scram-sha-256`）を求め、合言葉なしで通す設定（`trust`）を残さない。
THE SYSTEM SHALL 配る DB を `127.0.0.1` の 55400 番だけで待ち受けさせる。
WHILE インストーラの `repair` の口が DB の役割の合言葉を替えている THE SYSTEM SHALL 例外として、上がった利用者の Windows のアカウントだけが合言葉なしで入れる一時の入口を `127.0.0.1` に開き、`repair` の終わりに閉じる（一時の接続の規則と番号を残さない）。
THE SYSTEM SHALL 配る DB を製造準備の既定値で動かす: 文の記録をしない（`log_statement=none`）・遅い文の記録をしない（`log_min_duration_statement=-1`）・エラーの詳しさを短くする（`log_error_verbosity=terse`）・エラーになった文の字面を書かない（`log_min_error_statement=panic`）。
THE SYSTEM SHALL 配る DB の PostgreSQL のメジャー版を、開発と試験の DB と同じ 17 にする。

導出元: FR-108・FR-132。C1 / C5 / C6 / review/deep.md R9。
文字の並べ方は DB を作るときに決まり、変えるには全部を書き出して入れ直すことになる。OS の地域の設定に任せると、開発の DB（符号の順）と並びが変わり、Windows の更新で並べ方の表が変わると文字の索引が黙って壊れうる（design D1）。
版ごとの置き場は、メジャー版を上げるときの移し方（FR-132 の未決）の扉を開けておく。

#### Scenario: 配る DB は OS に依らない並べ方で作られ、符号の順に並ぶ

- **WHEN** 地域の設定が日本語の Windows でインストールし、記録を 1 件も入れる前に DB の設定を読む
- **THEN** 記録の DB の `datlocprovider` は `b`、`datlocale` は `C.UTF-8`、符号化は `UTF8` で、`select 'a' < 'B'` は偽を返し、データのチェックサムが有効である

#### Scenario: 配る DB は合言葉なしの接続を通さない

- **WHEN** インストールした後に、DB の接続の規則（`pg_hba.conf`）を読み、合言葉を付けずに `127.0.0.1:55400` へ接続する
- **THEN** 接続の規則に `trust` の行が無く、合言葉の無い接続は断られる

#### Scenario: 配る DB は手元の 55400 番だけで待ち受ける

- **WHEN** インストールした後に、DB の待ち受けの設定と、PC の待ち受けの一覧を読む
- **THEN** `listen_addresses` は `127.0.0.1`、`port` は `55400` で、DB の待ち受けは `127.0.0.1:55400` だけにある

#### Scenario: 配る DB はログに文と値を書かない

- **WHEN** インストールした後に、DB に `SHOW log_statement`・`SHOW log_min_duration_statement`・`SHOW log_error_verbosity`・`SHOW log_min_error_statement` を問い、目印の文字の並びを含む構文の誤った文を 1 つ送る
- **THEN** 答えは `none`・`-1`・`terse`・`panic` で、`logs\db` のどのファイルにも目印の文字の並びが無い

#### Scenario: 配る DB と開発の DB は同じメジャー版

- **WHEN** 同梱の PostgreSQL の `postgres --version` と、開発と試験の DB の像の版を読む
- **THEN** どちらもメジャー版が 17 である

### Requirement: 状態の置き場は、2 つのサービスのアカウントだけが書け、それとインストールした本人だけが読める

THE SYSTEM SHALL サーバが持ち続ける状態のすべて（DB・写真の原本・移行の前の退避・バックアップ・書き出し・書庫の写し・ログ・設定と秘密）を状態の置き場（`C:\ProgramData\ashiato`）の下に置く。ただし拠点内のバックアップの組は、本人が選べば選んだ置き場に置き、そこにも、既定の組の置き場と同じ権限（下の、記録の中身が入るフォルダの権限）を付ける。
THE SYSTEM SHALL 状態の置き場の権限を、親のフォルダから受け継がず、2 つのサービスのアカウントに読み書き、インストールした本人に読みだけを付け、`Users`・`Authenticated Users`・`Everyone` に何も付けない（設定のフォルダと、記録の中身が入るフォルダは次からの文、`status-reader` は「本番の様子は、件数・日時・種別の集計だけを読める DB の役割で見る」のとおり）。
THE SYSTEM SHALL 設定のフォルダ（`settings`）の権限を、状態の置き場から受け継がず、サーバのサービスのアカウントの読み書きと管理者・SYSTEM だけにし、本人の普段の権限（管理者に上がらない）では開けないようにする。表の所有者の設定 `settings\owner.json` は、サービスのアカウントにも付けず、管理者と SYSTEM だけにする。前の版から入れ替えたときと走らせ直したときも、同じ形にする。インストーラが書く秘密のファイルは、作る時から持ち主を管理者にする（持ち主は、権限の項目が無くても権限を書き換えられる）。
THE SYSTEM SHALL DB の置き場（`db`）と DB のログの置き場（`logs\db`）には DB のサービスのアカウントだけが書け、ほかの置き場（設定のフォルダと `status-reader` を除く）にはサーバのサービスのアカウントだけが書けるようにする。記録の中身が入るフォルダでは、管理者と SYSTEM も書ける。
THE SYSTEM SHALL 「インストールした本人」を、管理者に上がる前のインストーラを開いた利用者とし、別の管理者の資格情報で上がっても、その管理者を本人にしない。
THE SYSTEM SHALL 記録の中身が入るフォルダ（DB の `db`、写真の原本の `media`、書庫の写しの `archive-copies`、移行の前の退避とバックアップの組の `backups`、拠点外へ送る前と試しの一時の写しの `offsite`）の権限を、状態の置き場から受け継がず、そこに書くサービスのアカウントの読み書きと管理者・SYSTEM だけにし、本人の普段の権限（管理者に上がらない）では開けないようにする。中の既存のファイルとフォルダの権限も同じ形にし、持ち主が管理者・SYSTEM・そのサービスのどれでもない物は、持ち主を管理者に替える。インストール・前の版からの更新・更新が落ちて前の版へ戻したとき・走らせ直し・`repair`・消した後の入れ直しのどれでも、同じ形にする。
THE SYSTEM SHALL 状態の置き場の外にある置き場（選んでいるバックアップの置き場、「残っている写し」の一覧にある前に選んだ置き場、設定で移した原本と書庫の写しの置き場）を、インストール・更新・走らせ直し・`repair` では替えず、その場所にも触らない。終わりに、記録されている場所ごとに、本人が 1 回だけ打つ命令 `ashiato-setup.exe close-folder '<場所>'` を示す。場所の形が違うか、名前に引用符か制御文字があるときは、命令も打ち方も出さず、その名前を命令に貼らないことと、フォルダの名前を変えることを示して続ける。
WHEN 本人が `close-folder <場所>` を打つ THE SYSTEM SHALL 管理者の確認を 1 回出し、場所の形とドライブの種類を触る前に確かめ、フォルダそのものを見て、次のどれも満たすときだけ中のファイルまで同じ形にし、閉じた場所を示す。満たさなければ何も替えずに、理由を示して rc≠0 で終わる。中の物は動かさず、設定も変えない。
- 場所がドライブの文字で始まり（ネットワークの場所でない）、途中のどのフォルダも別の場所を指すリンクでない
- バックアップの置き場は、持ち主が管理者・SYSTEM・サーバのサービスで、権限が受け継がず、サーバのサービスの書きがあり、ほかの項目が管理者・SYSTEM と、個別のアカウント（`Users` などの広い群でない物）の読みと実行だけである（今の形・前の版が作った形・エクスプローラーの「続行」で利用者の読みが足された形）
- 設定で移した置き場は、サーバのサービスに変更の権限が付けてあり、中が全部サーバの置く名前（原本は `<年>\<月>\<年月日>-<時分秒>_<名前>`、写しは `<ハッシュの頭 2 文字>\<ハッシュ>`）の物で、持ち主がインストールした本人・走らせた利用者・管理者・SYSTEM・サーバのサービスのどれかで、空でない
IF この形にする途中で止まる、または一部の物を替えられない THEN THE SYSTEM SHALL 替え終えた物を閉じたまま残し（DB の設定を書く間だけ `db` に足す、走らせた利用者の書きは除く。その間に電源が切れると、次に走らせるまで残る。更新が移行の前の退避を取り始めてから、移行を当て終わって置き場を閉じ直すまでの間に止まると、その退避も、項目は閉じた形で、持ち主は次に走らせるまで走らせた管理者のまま残る）、次に走らせた回で、根がもう閉じていても中の全部を見て残りを替える。
THE SYSTEM SHALL 前の版へ戻す間は、替えられない物があってもサービスを起こし、替えられなかったことを示す。
WHEN インストール・合言葉の決め直し・`repair`・バックアップの置き場の選び直し・消すが終わる THE SYSTEM SHALL その間だけ足した書きの権限を外す。
THE SYSTEM SHALL 設定のフォルダには、書いている間もインストーラを走らせた利用者の項目を足さない（途中で止まると、外す段が走らずに残る）。管理者の権限を落として動く一時の DB が読む接続規則とログは、秘密を置かない `settings\temporary-db`（その利用者は読みだけ。書けるのはログのファイルだけ）に分け、使い終わったら消す。DB を初めて作る間の一時の合言葉のファイルは、同じ理由でその利用者が読める専用のフォルダに置き、作り終えたら消す（途中で止まって残っても、次に走るインストールか `repair` が消す。その合言葉は、役割を作る段が置き直すので使えなくなる）。
WHILE 画面の合言葉が打たれるのを待つ THE SYSTEM SHALL その間だけ足した書きの権限を外しておく（窓を閉じられると、外す段が走らない）。
THE SYSTEM SHALL 走らせ直しで、前のインストールの本人を変えない。

導出元: FR-109。C3 / C14 / review/deep.md R8・R10。
`ProgramData` の下に作ったフォルダは、既定で同じ PC のどの利用者にも読みを受け継ぐ（premises P6。実物で確かめた）。設定のファイルには DB の合言葉も入るので、受け継ぎを切る。
★ issue #620（2026-12-27 本人の承認）: 本人の普段の権限で動くプログラム（AI の道具を含む）から、記録の読み書きができる DB の合言葉を離し、設定のファイルからは DB の合言葉も API の合言葉も読めないようにする。同じ PC の収集アプリが送るために持つ API の合言葉の控えは対象外（本人の権限で動くので、同じ権限のプログラムからは守れない）。サーバは同じフォルダに設定を書き直すので、ファイルでなくフォルダの権限で絞る。
★ issue #627（2026-12-28 本人の承認）: 記録の中身が入るフォルダも、本人の普段の権限から離す。本人が原本やバックアップを手で開くときは、管理者の確認を通す。ログ・書き出し・本番の様子の台本は、本人の普段の権限で今のまま使える（ここと、書庫の写しと一時の写しも閉じる物に含めた事は AI の判断。本人の言葉は「DB・写真・バックアップ」の案への承認）。リンクの先と、閉じるフォルダの外にも名前があるファイル（ハードリンク）の権限は替えず、数を示す（外の場所の権限まで変わる）。組どうしが共有する原本は、名前が全部組の置き場の中にあるので替える。DB の設定を書く間だけは、管理者の権限を落として動く DB の道具のために、走らせた利用者の書きを `db` に足す（2026-12-28 に本人が認めたのは「更新中の停電の隙」と、手順に「もう一度走らせる」と書く事まで。その隙に、この `db` の書きと、移行の前の退避の持ち主が残る場合を含めたのは AI の読み）。別のドライブの置き場は、2026-12-28 に本人が「場所を見て 1 か所につき 1 回だけ命令を打って閉じる」と決めた。
管理者は所有権を取れば読める（ほかの管理者からは守れない）。本人も書けないので、記録を手で消すには管理者として所有権を取る（design D3（仮）・`docs/install.md`）。
★ ST30: 拠点内のバックアップの組は、本人が選んだ別のドライブ・外付けにも置ける（FR-109 ★ 2026-11-28・ST30 の深掘り Q8）。選んだ置き場の権限の Scenario は「本人はインストーラのサブコマンドで、拠点内のバックアップの置き場を…」が持つ。

#### Scenario: 状態の置き場はほかのアカウントから読めない

- **WHEN** インストールした後に、状態の置き場とその下の全部のフォルダ・ファイルの権限（ACL）を読む
- **THEN** どれも親から受け継がず、読みを持つのは 2 つのサービスのアカウントとインストールした本人だけ（設定のフォルダはサーバのサービスと管理者と SYSTEM だけ、その中の表の所有者の設定 `settings\owner.json` は管理者と SYSTEM だけ、様子を読む接続のフォルダは本人の読みと管理者と SYSTEM だけ、記録の中身が入るフォルダは書くサービスと管理者と SYSTEM だけ）で、`Users`・`Authenticated Users`・`Everyone` の項目が無い

#### Scenario: 本人は状態の置き場を読めるが書けない

- **WHEN** インストールした本人が、管理者に上がらずに書き出しの置き場のファイルを開き、状態の置き場にファイルを作ろうとする
- **THEN** ファイルは読めて、ファイルを作ることは断られる

#### Scenario: サーバの設定のフォルダは、本人の普段の権限では開けない

- **WHEN** インストールした本人が、管理者に上がらずに `settings` のフォルダと `settings\server.json` を開く
- **THEN** どちらも断られる。前の版からの更新・走らせ直し・`repair`・消した後の入れ直し・サーバが設定を書き直した後・更新が落ちて前の版へ戻った後も同じ

#### Scenario: 記録と原本とバックアップのファイルは、本人の普段の権限では開けない

- **WHEN** インストールした本人が、管理者に上がらずに `db`・`media`・`backups` の中のファイルを場所を指して開き、そのフォルダを並べる
- **THEN** どれも断られ、`logs\server` は開ける。前の版からの更新・走らせ直し・`repair`・消した後の入れ直し・更新が落ちて前の版へ戻った後も、中の全部のファイルとフォルダは、書くサービスと管理者と SYSTEM の項目だけを持つ

#### Scenario: 閉じる途中で止まっても、走らせ直すと中身のフォルダが全部閉じる

- **GIVEN** 前の版の形（本人が中身のフォルダを読める）で、更新が `db` だけを閉じた所で止まった
- **WHEN** 更新を走らせ直す
- **THEN** 止まっている間も前の版のサーバは動き、走らせ直した後は中身のフォルダの全部のファイルとフォルダが閉じている

#### Scenario: 別のドライブの置き場は自動では替えず、本人が打つ命令で閉じる

- **GIVEN** 前の版の形の、選んでいる置き場 `E:\keep` と、前に選んでいた `F:` の置き場と、設定で移した原本の置き場があり、書庫の写しの置き場はほかの物も入ったフォルダである
- **WHEN** DB の設定を書く間に止まった後にインストーラを走らせ直し、出力に出た命令を場所ごとに 1 回打つ
- **THEN** 走らせ直しでは 4 つの権限は変わらず、場所ごとの命令が出力に出る。命令を打つと、前の 3 つは中のファイルまで閉じ、ほかの物も入ったフォルダとネットワークの場所は断られて権限は変わらない

#### Scenario: 別の利用者は状態の置き場を読めない

- **WHEN** 同じ PC の、管理者でない別の利用者が、状態の置き場の設定のファイルを開く
- **THEN** 開くことは断られる

#### Scenario: DB の置き場にはサーバのアカウントが書けない

- **WHEN** インストールした後に、DB の置き場（`db`）の権限を読む
- **THEN** 書きを持つのは `NT SERVICE\ashiato-db` と管理者と SYSTEM だけで、`NT SERVICE\ashiato-server` は書きを持たない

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
- **THEN** 2 つのサービスのアカウントのほかに書きを持つ項目が無い（設定のフォルダ・`status-reader`・記録の中身が入るフォルダの、管理者と SYSTEM の項目を除く）

### Requirement: 本番の様子は、件数・日時・種別の集計だけを読める DB の役割で見る

THE SYSTEM SHALL 本番の様子を見る集計（ソースごとの最後の時刻と件数・生存信号・途切れの知らせ・書庫の台帳と見回り・版の履歴・DB の大きさ）を schema `status` の view として持ち、記録の本文・位置・ファイル名・端末の番号の欄を出さない。
WHEN インストール・走らせ直し・前の版からの更新・`repair` で DB の役割を整える THE SYSTEM SHALL この集計だけを読める役割 `ashiato_status` を同じ形に揃え、合言葉を作り直し、接続を本人が普段の権限で読めるファイル（`status-reader\reader.json`。ほかに開けるのは管理者と SYSTEM だけ）に置く。合言葉は出力とログに出さない。
THE SYSTEM SHALL この役割による記録の表の読み・書き込み・表や一時表や大きなオブジェクトの作成・ほかの役割への成り代わり・記録の無い DB（`postgres`・`template1`）への接続を、DB の権限で断る。
IF インストーラを走らせた利用者の名前を表せず、写しを取る役割の整えを飛ばす THEN THE SYSTEM SHALL この役割の整えも飛ばして続ける。

導出元: issue #620（2026-12-27 本人の承認）。集計の欄を足すのは、本人に聞く（`docs/running.md`「本番の様子を見る」）。
役割は自分の合言葉と既定値を自分で変えられる（PostgreSQL に止める口が無い）。読める物は増えず、次に整える回で戻る。
更新が落ちて退避から DB を戻した後は、一時表と大きなオブジェクトの断りだけが、次に整える回まで外れる。

#### Scenario: 読むだけの役割は集計だけを読め、記録と書き込みは DB が断る

- **WHEN** インストールした後（走らせ直し・前の版からの更新・`repair`・消した後の入れ直しの後も）に、`status-reader\reader.json` の接続で、集計・記録の表・書き込み・表の作成・成り代わりを試す
- **THEN** 集計は全部読めて、ほかは読むだけの取引を外していても権限の不足で断られる

#### Scenario: 様子を見る view は、件数・日時・種別の欄だけを出す

- **WHEN** schema `status` の view の欄を一覧する
- **THEN** 決めた欄だけがある

#### Scenario: 名指しの権限を持たない役割に読めるのは、様子を見る view だけ

- **WHEN** 全員（PUBLIC）に渡っている読みと書きの権限を一覧する
- **THEN** 読みは schema `status` の view だけで、書きは無い

### Requirement: 秘密はインストーラが自動で作り、状態の置き場の設定にだけ置き、人に見せない

WHEN インストーラが DB を初めて作る THE SYSTEM SHALL DB の 3 つの役割（管理者・表の所有者 `ashiato_owner`・実行時 `ashiato_app`）の合言葉と、API の合言葉と、ログインの印の鍵を、OS の暗号の乱数で作る。
THE SYSTEM SHALL 作った秘密を状態の置き場の設定（件数・日時・種別だけを読む役割の合言葉は `status-reader\reader.json`）にだけ置き、画面・端末の出力・ログ・記録・状態の置き場の外のファイルに出さない。ただし収集アプリと共有する値（API の合言葉）は、ログインして画面の合言葉を入れ直した本人の画面にだけ出す。
THE SYSTEM SHALL 秘密に固定の値（配布物に入った値・前のインストールと同じ値）を使わない。
THE SYSTEM SHALL 作った秘密が、それぞれの検査（API の合言葉・ログインの印の鍵は 16 文字以上で互いに違う）を通る長さと形を持つようにする。

導出元: FR-110・FR-109。C4 / C7。ST28 design D19（固定値を持たない）・ST44 design D8（仮）（ログインの印の鍵）。
DB の合言葉は人が覚える必要が無い。

#### Scenario: インストールごとに秘密が違う

- **WHEN** インストールして設定のファイルの秘密を控え、消して状態の置き場も消してから、もう一度インストールして比べる
- **THEN** DB の 3 つの合言葉・API の合言葉・ログインの印の鍵は、どれも 2 つの間で違う

#### Scenario: インストーラの出力とログに秘密が出ない

- **WHEN** インストーラの端末の出力と、状態の置き場のログを全部読み、設定のファイルの秘密の値を探す
- **THEN** どの秘密の値も見つからない

#### Scenario: DB を作るときの一時の合言葉のファイルが残らない

- **WHEN** インストールした後に、状態の置き場と一時の置き場（`%TEMP%`）の下のファイルを、DB の管理者の合言葉の文字の並びで探す
- **THEN** 見つかるのは設定のファイルだけである

#### Scenario: 作った秘密でサーバの起動の検査が通る

- **WHEN** インストールした後に、サーバのサービスが起きたかを見る
- **THEN** サーバは実行時の役割で DB に繋いで起き、API の合言葉とログインの印の鍵の検査で止まっていない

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

WHEN 入っている版と同じ版のインストーラをもう一度走らせる THE SYSTEM SHALL 既にある DB・秘密（集計だけを読む役割 `ashiato_status` の合言葉を除く）・設定・画面の合言葉を上書きせず、足りないもの（サービス・置き場・権限・プログラム・毎日の増分に要る DB の設定の塊と、写しを取る役割とその合言葉）だけを足す。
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

### Requirement: インストールの最後に、端末で画面の合言葉を決め、そのままログインできる

WHEN インストールが最後に達する THE SYSTEM SHALL インストーラの端末で画面の合言葉を 2 回入れさせ、2 回が一致したときだけ決める。
THE SYSTEM SHALL 画面の合言葉を、16 文字より短い・`change-me` で始まる・API の合言葉と同じ・ログインの印の鍵と同じ・2 回が一致しない、のどれかなら受け付けず、理由を示して入れ直させる。
THE SYSTEM SHALL 入れた合言葉を端末に表示せず、元の値を設定にもログにも残さない。
WHEN 画面の合言葉を決め終える THE SYSTEM SHALL サーバのサービスを（起こし直して）その合言葉で動かし、既定のブラウザで画面（`http://127.0.0.1:18700/`）を開く。
WHILE 端末でない（標準入力が端末につながっていない）THE SYSTEM SHALL 標準入力の 2 行を、2 回入れた合言葉として読む。
THE SYSTEM SHALL 合言葉を聞くとき（インストールの最後・`password` の口・`repair` の口のどれも）、最初の問いの前に 1 回だけ、受け付ける条件（16 文字以上・`change-me` で始めない・API の合言葉とログインの印の鍵と同じにしない）を示し、断るたびには示し直さない。端末でないときも示す。
WHILE 標準入力が端末につながっている THE SYSTEM SHALL 条件に、入れた文字は表示されないことを添える。
THE SYSTEM SHALL 短い・雛形の理由で断るときは、理由に条件を添える（「短い（16 文字以上）」「雛形（change-me で始めない）」）。
WHILE 標準入力が端末（Windows の窓）につながっている THE SYSTEM SHALL 合言葉の問いの文と条件を、窓のコード頁に依らず読める文字で、標準出力・標準エラーの向け替えに依らず窓へ出す。

導出元: FR-111。深掘り Q3（推奨: インストーラの端末で 2 回打たせて決める）/ C8 / C10。CH14（深掘り Q1・Q3・Q4・Q5。design D1〜D6）。
画面の側に「最初に合言葉を決める頁」を出すと、決めるまでの間、同じ PC のほかのプログラムが先に決めて全部の記録を読める（Q3 の案 3）。端末でないときの読み方は、Windows の CI でインストールを試すため（design D23）。
日本語の Windows（コード頁 932）の窓では、問いの文を UTF-8 のバイトのまま窓へ書くと化けて読めない（CH14。2026-11-09 本人の実地）。条件を先に示すのは、「短い」とだけ断られても何文字要るか分からなかったため。

#### Scenario: 決めた合言葉で、そのまま画面にログインできる

- **WHEN** インストールの最後に、20 文字の合言葉を 2 回入れる
- **THEN** 画面 `http://127.0.0.1:18700/` のログインの口にその合言葉で求めると、ログインの印が発行され、記録の読み出しが通る

#### Scenario: 短い・既定の雛形・一致しない合言葉は受け付けない

- **WHEN** インストールの最後に、15 文字の値・`change-me` で始まる 20 文字の値・1 回目と違う 2 回目を、それぞれ入れる
- **THEN** どれも受け付けられず、短い・雛形・一致しない、をそれぞれ理由に示し、合言葉を入れ直す段に戻る

#### Scenario: API の合言葉やログインの印の鍵と同じ値は受け付けない

- **WHEN** インストールの最後に、設定のファイルの API の合言葉と同じ値と、ログインの印の鍵と同じ値を、それぞれ 2 回入れる（試験は設定から読んだ値を渡す）
- **THEN** どちらも受け付けられず、API の合言葉と同じ・ログインの印の鍵と同じ、をそれぞれ理由に示す

#### Scenario: 合言葉を決め終えると、既定のブラウザで画面を開く

- **WHEN** インストールの最後に合言葉を決め、インストーラが起こした命令の一覧（試験の組み立ての記録）を読む
- **THEN** 一覧の最後に、既定のブラウザで `http://127.0.0.1:18700/` を開く命令がある

#### Scenario: 合言葉の元の値は、どこにも残らない

- **WHEN** 合言葉を決めた後に、状態の置き場の全部のファイルと、インストーラの端末の出力と、サービスの登録簿を、決めた合言葉の文字の並びで探す
- **THEN** どこにも見つからない

#### Scenario: 端末でないときも、断りより前に合言葉の条件を 1 回だけ示す

- **WHEN** 標準入力に合言葉の行を流して（端末でない）、インストールの最後・`password` の口・`repair` の口のそれぞれで合言葉を決め（`password` の口では、断られる値を 3 組入れてから受け付けられる値を入れる）、出力を読む
- **THEN** どの口の出力にも、16 文字以上・change-me で始めない・API の合言葉・ログインの印の鍵、の語を含む条件の行がちょうど 1 つあり、断りの行があれば条件の行はその最初より前にあり、「表示されません」の語は無い

#### Scenario: 短い・雛形で断るときは、理由に条件を添える

- **WHEN** 15 文字の値と、`change-me` で始まる 20 文字の値を、それぞれ 2 回入れる
- **THEN** 断りの行に「短い（16 文字以上）」と「雛形（change-me で始めない）」がある

#### Scenario: コード頁が UTF-8 でない窓でも、合言葉の問いと条件が読める

- **WHEN** コード頁が UTF-8（65001）でない窓（疑似コンソール）でインストーラを `password` の口で開き、20 文字の合言葉を 2 回打ち、制御の並びを除いた窓の文字を読む
- **THEN** 窓の文字に「画面の合言葉: 」「画面の合言葉（もう一度）: 」と、16 文字以上・change-me で始めない・API の合言葉・ログインの印の鍵・表示されません、の語を含む条件の行があり、条件の行は最初の「画面の合言葉: 」より前にある

#### Scenario: 窓で打った合言葉で決め直せる

- **WHEN** 窓（疑似コンソール）でインストーラを `password` の口で開き、20 文字の合言葉を 2 回打つ
- **THEN** インストーラは rc=0 で終わり、サーバが答えるようになった後に、その合言葉で画面にログインできる

#### Scenario: 窓で打った合言葉は、窓に出ない

- **WHEN** 窓（疑似コンソール）でインストーラを `password` の口で開き、合言葉を 2 回打って、窓に出た文字を読む
- **THEN** 打った合言葉の文字の並びが、窓に出た文字のどこにも無い

#### Scenario: 標準出力と標準エラーを向け替えても、合言葉の問いは窓に出る

- **WHEN** 窓（疑似コンソール）で、標準出力と標準エラーをファイルへ向け替えてインストーラを `password` の口で開き、合言葉を 2 回打つ
- **THEN** 窓に出た文字に「画面の合言葉: 」と条件の行があり、向け替えたファイルに「画面の合言葉: 」が無い

### Requirement: 画面の合言葉を忘れたら、インストーラで管理者として決め直せる

WHEN 利用者がインストーラを `password` の口で開く THE SYSTEM SHALL 管理者の確認を 1 回出し、インストールの最後と同じ検査で新しい画面の合言葉を決めさせる。
WHEN 新しい画面の合言葉を決める THE SYSTEM SHALL サーバのサービスを起こし直し、それまでのログインの印をすべて無効にする。
THE SYSTEM SHALL 合言葉を決め直しても、DB・記録・ほかの秘密（DB の合言葉・API の合言葉・ログインの印の鍵）を変えない。
THE SYSTEM SHALL 管理者の確認を通らない利用者に、合言葉を決め直させない。

導出元: FR-111。深掘り Q3（推奨: `ashiato-setup.exe password` で決め直す）。
覚えている合言葉を画面から変える口は ST59（FR-133）。忘れたときは画面にログインできず、設定はサービスだけが書ける置き場にある（FR-109）ので、本人が手でファイルを直せない。

#### Scenario: 決め直した合言葉でログインでき、前の合言葉ではできない

- **WHEN** インストールした後に、インストーラを `password` の口で開いて新しい合言葉を決める
- **THEN** 新しい合言葉でのログインは通り、前の合言葉でのログインは 401 で断られる

#### Scenario: 決め直すと、それまでのログインは切れる

- **WHEN** 前の合言葉でログインした印を控えてから合言葉を決め直し、控えた印で記録の読み出しを求める
- **THEN** 求めは 401 で断られる

#### Scenario: 決め直しても、ほかの秘密と記録は変わらない

- **WHEN** 合言葉を決め直す前と後で、記録の件数と、DB の合言葉・API の合言葉・ログインの印の鍵を比べる
- **THEN** どれも同じである

#### Scenario: 管理者に上がらなければ決め直せない

- **WHEN** 管理者でない利用者が `password` の口を開き、管理者の確認を断る（試験の組み立ての差し込みで、確認を断ったときと同じ戻り値を返す）
- **THEN** インストーラは rc≠0 で終わり、設定のファイルは変わらず、前の合言葉でログインできる

### Requirement: インストールした形でも、Takeout をダウンロードするだけで取り込まれる

WHEN インストーラが走る THE SYSTEM SHALL インストールした本人の「ダウンロード」（`shell:Downloads` の実の場所）にサーバのサービスのアカウントの読みを足し、本人のプロファイルの直下の取り込み待ち（`%USERPROFILE%\ashiato\取り込み待ち`）を作って読み書きを足す。
THE SYSTEM SHALL 2 つの場所と書庫の写しの置き場（状態の置き場の `archive-copies`）を、絶対の場所でサーバに渡す。
THE SYSTEM SHALL 取り込みの利用者に、収集アプリと画面と同じ既定の利用者を渡し、インストールごとに作り直さない。
THE SYSTEM SHALL 取り込み待ちを、同期されるフォルダ（「ドキュメント」・「デスクトップ」・OneDrive の下）に作らない。
THE SYSTEM SHALL 取り込み待ちの親（`%USERPROFILE%\ashiato`）にサーバのサービスのアカウントのフォルダを作る権限（そのフォルダだけ）を足し、取り込み待ちが消されてもサーバが作り直せるようにする。
THE SYSTEM SHALL ダウンロードと取り込み待ちとその親のほかの、本人のフォルダに権限を足さない。

導出元: FR-108 の ★ 2026-11-03 補足（`req-native-postgres-r3.html` の Q1）。C9 / C16 / review/deep.md R1。申し送り C5 / K3。
サービスのアカウントで動くと、取り込み待ちとダウンロードの既定は本人のフォルダでなくサービスのプロファイルを指す（premises P11）。取り込みの利用者を渡し忘れると Takeout が黙って入らず、別の値だと記録が画面に出ないまま書き換えられない（design D16（仮））。

#### Scenario: ダウンロードに置いた Takeout が、インストールした形で取り込まれる

- **WHEN** インストールした後に、形の確認の印を置き、本人の「ダウンロード」に `takeout-20261103T000000Z-001.zip` を置いて 10 分待つ
- **THEN** その書庫の記録が、画面にログインして読む既定の利用者の読み出しに出て、サーバのログに取り込み器が止まっている旨（`archive_disabled`）が無い

#### Scenario: 取り込み待ちは本人のプロファイルの直下にでき、サーバが読み書きできる

- **WHEN** インストールした後に、`%USERPROFILE%\ashiato\取り込み待ち` の有無と権限を読む
- **THEN** フォルダがあり、`NT SERVICE\ashiato-server` が読み書きを持ち、場所は「ドキュメント」・「デスクトップ」・OneDrive の下でない

#### Scenario: 取り込み待ちを消しても、サーバが作り直す

- **WHEN** インストールした後に本人が取り込み待ちのフォルダを消し、`ashiato-server` を止めて開始する
- **THEN** 取り込み待ちのフォルダがもう一度あり、`NT SERVICE\ashiato-server` が読み書きを持つ

#### Scenario: ダウンロードにはサーバのアカウントの読みだけが足される

- **WHEN** インストールした後に、本人の「ダウンロード」の権限を読む
- **THEN** `NT SERVICE\ashiato-server` の項目は読みだけで、書きを持たない

### Requirement: 配るサーバと DB は、開発の台本と被らない固定の番号で待ち受け、塞がっていたら止まる

THE SYSTEM SHALL 配る正式版とベータ版のサーバを `127.0.0.1:18700`、DB を `127.0.0.1:55400` で待ち受けさせる。
THE SYSTEM SHALL 2 つの番号を、PostgreSQL の既定（5432）と開発の台本が使う番号の割り当てのどれとも被らないものにする。
IF インストールのときに 2 つの番号のどちらかが別のプログラムに塞がれている THEN THE SYSTEM SHALL サービスを登録せず、塞がっている番号と塞いでいるプログラムを示して止まる。

導出元: FR-108。C5。本人の PC では 5432 が別のプロジェクトの DB に塞がっている（premises P8）。被らない割り当てで防ぐ。
開発版の番号（DB 55401・サーバ 18701）と名前は ST54（FR-106）が確かめる（design D14）。

#### Scenario: 配る番号は開発の台本の割り当てと被らない

- **WHEN** 開発の台本が使う番号の割り当ての範囲と既定の番号を全部挙げ、18700 と 55400 と比べる
- **THEN** どちらも割り当ての範囲にも 5432 にも入らない

#### Scenario: 番号が塞がっていると、登録せずに止まる

- **WHEN** 別のプログラムが `127.0.0.1:55400` で待ち受けている状態でインストーラを走らせる
- **THEN** インストーラは rc≠0 で 55400 が塞がっていることと塞いでいるプログラムを示して止まり、サービス `ashiato-db` も `ashiato-server` も登録されていない

### Requirement: サービスにしたサーバと DB のログは状態の置き場のファイルに書き、送った文と秘密はイベントログに出さない

THE SYSTEM SHALL DB のログを状態の置き場の `logs\db` のファイルに書き、DB のサービスのアカウントにそのフォルダの書きを付ける。
THE SYSTEM SHALL 送った文の字面と秘密の値を Windows のイベントログに書かない（DB がログのファイルへ切り替わる前の起動の知らせと、サービスの制御の知らせは出てよい）。
THE SYSTEM SHALL サービスとして動くサーバのログ（起動を拒んだ理由を含む）を、状態の置き場の `logs\server` のファイルに書く。
THE SYSTEM SHALL ログのファイルを日ごとに分け、DB は 7 日分、サーバは 30 日分を残して古いものを消す。
THE SYSTEM SHALL ログのファイルの権限を状態の置き場の権限の Requirement に従わせる（`logs\db` は DB のサービスのアカウントが、`logs\server` はサーバのサービスのアカウントが書き、ほかのアカウントからは読めない）。

導出元: FR-109。C17 / review/deep.md R2。製造準備は「一度出たログは消せない」とする（`docs/production-prep.md`）。イベントログの読み手は確かめていないので、文の字面と秘密は出さない。
サービスとして動く PostgreSQL は、ログのファイルへ切り替わる前の出力と `pg_ctl` の知らせをイベントログへ書く。これは受け入れる（深掘り Q9。本人の選択）。
サービスの標準出力はどこにも残らないので、ファイルに書かないと起動の拒否が本人に見えない（design D17・D3）。

#### Scenario: 起動を拒んだ理由が、サーバのログのファイルに残る

- **WHEN** インストールした後に、設定のファイルのログインの印の鍵を 15 文字の値に差し替えて（試験の組み立ての差し込み）`ashiato-server` を開始する
- **THEN** サービスは実行中にならず、`logs\server` の今日のファイルに鍵が短いことが書かれている

#### Scenario: DB のサービスは logs の db に書け、DB のログのファイルができる

- **WHEN** インストールした後に、`logs\db` の権限を読み、`ashiato-db` を止めて開始する
- **THEN** `logs\db` の書きを持つのは `NT SERVICE\ashiato-db` だけで、`ashiato-db` は実行中になり、`logs\db` に今日の曜日の名前のファイルがある

#### Scenario: 送った文と秘密はイベントログに出ない

- **WHEN** インストールして、DB に構文の誤った文を 1 つ送り、2 つのサービスを止めて開始した後に、Windows のアプリケーションのイベントログの項目を全部読む
- **THEN** どの項目にも、送った文の文字の並びと、設定のファイルの秘密の値が無い

#### Scenario: ログは DB が 7 日分、サーバが 30 日分残る

- **WHEN** 日付をずらしたサーバのログのファイル（31 日前と 29 日前）を置いて `ashiato-server` を開始し、DB のログの設定を読む
- **THEN** 31 日前のファイルは消え、29 日前のファイルは残り、DB のログのファイルの名前は曜日で、日が替わると前の週の同じ曜日のファイルを上書きする

#### Scenario: ログのファイルはほかのアカウントから読めない

- **WHEN** インストールした後に、`logs` の下のフォルダとファイルの権限を読む
- **THEN** 読みを持つのは 2 つのサービスのアカウントとインストールした本人だけである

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

### Requirement: 本体の許諾に、名指しした Google Play 開発者サービスのライブラリと組み合わせて配る追加の許可を付ける

THE SYSTEM SHALL 本体の許諾を、GNU AGPL 第 3 版に第 7 条の追加の許可を 1 つ足したものにする。許可の文の正本は英文で、`LICENSES/AdditionRef-ashiato-play-services.txt` の 1 ファイルに置く。
THE SYSTEM SHALL 正本の `Listed libraries:` より前の行を、次の英文と 1 字も違わないものにする（段落の間は空行 1 つ）。

```
Additional permission under GNU AGPL version 3 section 7

If you modify this Program, or any covered work, by linking or combining it with the Google Play services libraries listed below (any version of them, but not a modified version), containing parts covered by the terms of the Android Software Development Kit License, the licensors of this Program grant you additional permission to convey the resulting work. Corresponding Source for a non-source form of such a combination shall not include the source code for the parts of those libraries used.
```

THE SYSTEM SHALL 正本の `Listed libraries:` の節に、名指しのライブラリを `- <group>:<name>` の形で 1 行ずつ書く。中身は `com.google.android.gms:play-services-location`・`com.google.android.gms:play-services-base`・`com.google.android.gms:play-services-basement`・`com.google.android.gms:play-services-tasks` の 4 つ。
THE SYSTEM SHALL `LICENSE` の先頭に正本のファイルの中身をそのまま置き、その後に AGPL-3.0 の全文を変えずに置く。
IF `LICENSE` の先頭が正本のファイルと 1 字でも違う、または AGPL-3.0 の全文が今の `LICENSE` の全文と違う THEN THE SYSTEM SHALL 許諾の文の検査を落とし、CI を落とす。
THE SYSTEM SHALL `README.md` のライセンスの節に、追加の許可が付いていること・正本は英文であること・日本語の参考訳を置く。`CONTRIBUTING.md` には、貢献も同じ許諾（追加の許可を含む）の下で配ることを書き足し、CLA の受け入れ条件は変えない。

導出元: FR-127, NFR-26, 扉 35。深掘り Q1・Q2（第 1 回の推奨）。premises P1・P10。review/deep.md R2・R3。review/spec.md R7・R8。§5「配布の方針」（許可の範囲は Google Play 開発者サービスのライブラリに限る）。
許可の文は配った版に付いたまま出回り、取り消せない（扉 35）。名指しを狭く持てば、必要になったときに次の版で広げられる。

#### Scenario: 追加の許可の正本は、深掘りで決めた英文と同じ
- **WHEN** 許諾の文の検査を今の木に当てる
- **THEN** 正本の `Listed libraries:` より前の行は、この Requirement の英文と 1 字も違わない

#### Scenario: LICENSE の先頭は追加の許可の正本と同じ
- **WHEN** 許諾の文の検査を今の木に当てる
- **THEN** `LICENSE` の先頭の行は `LICENSES/AdditionRef-ashiato-play-services.txt` の全行と同じで、検査の終了コードは 0

#### Scenario: LICENSE の許可の文を正本と変えると、許諾の文の検査が落ちる
- **GIVEN** `LICENSE` の追加の許可の文から `but not a modified version` を消した使い捨ての木
- **WHEN** 許諾の文の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`LICENSE` と正本が違うことが示される

#### Scenario: LICENSE の AGPL の全文を変えると、許諾の文の検査が落ちる
- **GIVEN** `LICENSE` の AGPL-3.0 の全文の 1 行を書き換えた使い捨ての木
- **WHEN** 許諾の文の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、AGPL の全文が違うことが示される

#### Scenario: 許可の文の名指しは、位置のライブラリとそれが引く 3 つだけ
- **WHEN** 正本のファイルの `Listed libraries:` の節を読む
- **THEN** 名指しは `play-services-location`・`play-services-base`・`play-services-basement`・`play-services-tasks` の 4 つ（どれも `com.google.android.gms`）で、`play-services-ads` も `play-services-measurement` も無い

#### Scenario: README のライセンスの節は、追加の許可と正本の言葉を示す
- **WHEN** 許諾の文の検査を今の木に当てる
- **THEN** `README.md` のライセンスの節は `AdditionRef-ashiato-play-services` と、正本が英文で日本語は参考訳であることを持つ。持たなければ検査は 0 でない終了コードで終わる

### Requirement: ソースと部品の許諾の表示は、追加の許可を含む 1 つの式にそろえる

THE SYSTEM SHALL 本体のソースの先頭の許諾の表示と、部品の許諾の欄（根の `Cargo.toml` の workspace の `license`・`web/package.json` の `license`・`web/package-lock.json` の根の `license`）を、`AGPL-3.0-only WITH AdditionRef-ashiato-play-services` にする。
API の契約の写し（`docs/openapi.json`）の許諾の欄も同じ式にする。
THE SYSTEM SHALL 次の 2 種類は、表示を書き換えない。
- 移行のファイル（`migrations/` の 3 つ。中身の指紋を DB に記録しているため）は `AGPL-3.0-only` のまま。最初の印から後は、前進側の 2 つ（`.sql`）の表示を直せない（配った移行の凍結の検査が中身の差を落とす）
- 第三者のファイル（gradle の wrapper の `collector-android/gradlew`・`gradlew.bat`。Apache-2.0）はそのまま
THE SYSTEM SHALL ソースの許諾の表示の検査を持つ。検査は、追跡しているファイル（symlink は辿らない）の先頭 25 行にある `SPDX-License-Identifier:` を読む。決めた式でもなく、上の例外の一覧（パスと許す値の組）にも合わない表示があれば、CI を落とす。

導出元: FR-127 ★ 2026-10-25（追加の許可を足す Story は、ソースの SPDX を一緒に直す）。深掘り Q5（第 1 回の推奨）。premises P4・P5・P6。review/deep.md R8・R11。review/spec.md R3・R16。深掘り Q10・Q11（第 2 回）。D4・D5。§5 ★ 2026-11-03。
§5 の「他人の GPL / AGPL のコードを取り込むと、その部分に許可が及ばない」について。repo に写したコードは依存の検査に現れない。写したコードが先頭 25 行に自分の許諾の表示を持っていれば、この検査が止める（表示を持たないものは止められない。D5・Q11）。

#### Scenario: 決めた許諾の表示でないソースがあれば、表示の検査が落ちる
- **GIVEN** 先頭に `// SPDX-License-Identifier: GPL-3.0-only` を持つ Rust のファイルを 1 つ足した使い捨ての木
- **WHEN** ソースの許諾の表示の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、そのファイルの名前が示される

#### Scenario: 例外の一覧のファイルは、元の表示のままで表示の検査を通る
- **WHEN** ソースの許諾の表示の検査を今の木に当てる
- **THEN** 検査の終了コードは 0 で、例外として通したものに `collector-android/gradlew`・`collector-android/gradlew.bat`（`Apache-2.0`）と移行の 3 つのファイル（`AGPL-3.0-only`）の 5 つが示される

#### Scenario: 例外の一覧のファイルでも、許す値と違う表示なら表示の検査が落ちる
- **GIVEN** 移行の例外のファイルの表示を `GPL-3.0-only` に書き換えた使い捨ての木
- **WHEN** ソースの許諾の表示の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、そのファイルの名前が示される

#### Scenario: 表示の検査は symlink の先を読まない
- **GIVEN** 木の外の `GPL-3.0-only` の表示を持つファイルを指す symlink を 1 つ足した使い捨ての木
- **WHEN** ソースの許諾の表示の検査を当てる
- **THEN** 検査の終了コードは 0 で、symlink の先のファイルは読まれない

#### Scenario: API の契約の写しは、部品と同じ許諾の式を持つ
- **WHEN** API の契約を作り直して、checked-in の写しと比べる
- **THEN** 写しの `info.license.identifier` は `AGPL-3.0-only WITH AdditionRef-ashiato-play-services` で、作り直したものとの差は無い

### Requirement: 配布物に入る依存の許諾を、携帯の依存も含めて検査する

THE SYSTEM SHALL 依存の許諾の検査に、Rust・画面（Node）・携帯（gradle / maven）の 3 つの節を持たせる。携帯の節は、配る携帯の APK に入る依存（`releaseRuntimeClasspath`）の部品ごとに POM の許諾を読む。
POM が許諾を持たなければ、親の POM を辿って読む。読んだ許諾の名前は、対応表で SPDX の名前に直す。1 つの部品が許諾の名前を 2 つ以上持てば、全部の名前が許可されているか名指しに当たるときだけ通す（1 つでも許可の外なら落とす）。
IF 依存の POM を取り寄せられない（ネットワークにも gradle の cache にも無い） THEN THE SYSTEM SHALL その部品を飛ばさず、検査を落とす。
THE SYSTEM SHALL オープンソースの許諾でない部品のうち、追加の許可の正本の `Listed libraries:` に名指しされた部品だけを通す。名指しの一覧は正本のファイルから読み、検査の中に写しを持たない。
IF 携帯の依存に、名指しの外のオープンソースでない部品・許諾を読めない部品・対応表に無い許諾の名前の部品のどれかがある THEN THE SYSTEM SHALL 検査を落とし、その部品の座標と許諾の名前を示す。
THE SYSTEM SHALL 許可の一覧から `AGPL-3.0-only` を外す。自分の部品（workspace の crate と画面の根）は、名前と決めた許諾の式の組で通す。他人の部品の GPL / AGPL の許諾は、どれも検査が落とす。
THE SYSTEM SHALL ほかの許可の一覧は減らさない。一覧は `MIT`・`MIT-0`・`Apache-2.0`・`BSD-2-Clause`・`BSD-3-Clause`・`ISC`・`Unicode-3.0`・`Unicode-DFS-2016`・`Zlib`・`CC0-1.0`・`MPL-2.0`・`0BSD`・`Apache-2.0 WITH LLVM-exception`・`CDLA-Permissive-2.0`・`BlueOak-1.0.0`・`CC-BY-4.0`・`Python-2.0`・`bzip2-1.0.6` の 18 の値。
IF ある節の検査する対象が見つからない（`web/node_modules` が無い・gradle が依存を解決できない） THEN THE SYSTEM SHALL その節を通さず、対象が無いことを示して検査を落とす。

導出元: NFR-26 ★ 2026-10-25（C-01 を含めて機械で確かめる。許可の外のプロプライエタリな依存が入ったら止める）。FR-127。深掘り Q2（第 1 回の推奨）。premises P1・P2・P3。review/deep.md R8 の C。review/spec.md R6・R7・R11・R16。D6（仮）・D7。深掘り Q12（第 2 回）。CH24 の深掘り Q-G1（本人の答え 2026-11-20: zip 9 の既定の features のまま、許可の一覧に `bzip2-1.0.6` を足す）。
壊してはいけないもの: 依存の許諾の検査の既存の許可一覧（`AGPL-3.0-only` を外すのは、自分の部品を名前で通す形に替えるためで、今の依存は 1 つも落ちない。P3）。

#### Scenario: 今の携帯の依存は、許諾の検査を通る
- **WHEN** 依存の許諾の検査の携帯の節を今の木に当てる
- **THEN** 検査の終了コードは 0

#### Scenario: 今の携帯の依存で、オープンソースでないとして通すのは名指しの 4 つだけ
- **WHEN** 依存の許諾の検査の携帯の節を今の木に当てる
- **THEN** オープンソースでない部品として通したと示されるものは、名指しの 4 つの座標だけ

#### Scenario: 名指しの外の Google のライブラリを足すと、許諾の検査が落ちる
- **GIVEN** 今の携帯の依存の一覧に、許諾が `Android Software Development Kit License` の `com.google.android.gms:play-services-ads` を 1 行足した偽の依存の一覧
- **WHEN** 依存の許諾の検査の携帯の節を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`com.google.android.gms:play-services-ads` と許諾の名前が示される

#### Scenario: 対応表に無い許諾の名前の部品があれば、許諾の検査が落ちる
- **GIVEN** POM の許諾の名前が対応表に無い部品を 1 つ持つ、偽の依存の一覧
- **WHEN** 依存の許諾の検査の携帯の節を当てる
- **THEN** 検査は 0 でない終了コードで終わり、その部品の座標と許諾の名前が示される

#### Scenario: 許諾の名前を 2 つ持つ部品は、片方でも許可の外なら許諾の検査が落ちる
- **GIVEN** 許諾の名前が `The Apache Software License, Version 2.0` と `Android Software Development Kit License` の 2 つを持つ、名指しの外の部品の偽の依存の一覧
- **WHEN** 依存の許諾の検査の携帯の節を当てる
- **THEN** 検査は 0 でない終了コードで終わり、その部品の座標と `Android Software Development Kit License` が示される

#### Scenario: 許諾の名前を 2 つ持つ部品は、両方が許可されていれば通る
- **GIVEN** 許諾の名前が `The Apache Software License, Version 2.0` と `The MIT License` の 2 つを持つ部品の、偽の依存の一覧
- **WHEN** 依存の許諾の検査の携帯の節を当てる
- **THEN** 検査の終了コードは 0

#### Scenario: POM が許諾を持たない部品は、親の POM の許諾で判定する
- **GIVEN** 許諾を持たない POM と、Apache-2.0 の許諾を持つその親の POM を置いた、使い捨ての maven の置き場から解決する依存
- **WHEN** 携帯の依存の POM を書き出し、依存の許諾の検査の携帯の節を当てる
- **THEN** その部品は親から読んだ許諾として示され、Apache-2.0 として通る

#### Scenario: 名指しの一覧を正本から消すと、その部品で許諾の検査が落ちる
- **GIVEN** 正本のファイルの `Listed libraries:` から `play-services-tasks` の行を消した使い捨ての正本と、`play-services-tasks` を持つ偽の依存の一覧
- **WHEN** 依存の許諾の検査の携帯の節を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`com.google.android.gms:play-services-tasks` が示される

#### Scenario: 他人の部品の AGPL の許諾は、許諾の検査が落とす
- **GIVEN** 許諾が `AGPL-3.0-only` の他人の crate を 1 つ持つ、偽の Rust の依存の一覧
- **WHEN** 依存の許諾の検査の Rust の節を当てる
- **THEN** 検査は 0 でない終了コードで終わり、その crate の名前が示される

#### Scenario: 自分の部品は、決めた許諾の式で許諾の検査を通る
- **WHEN** 依存の許諾の検査の Rust と画面の節を今の木に当てる
- **THEN** 検査の終了コードは 0 で、workspace の crate と画面の根は `AGPL-3.0-only WITH AdditionRef-ashiato-play-services` として通る

#### Scenario: 許可の一覧は、AGPL-3.0-only を外したほかは前と同じ
- **WHEN** 依存の許諾の検査の許可の一覧を読む
- **THEN** 一覧はこの Requirement に並べた 18 の値とちょうど同じで、`AGPL-3.0-only` を持たない

#### Scenario: POM を取り寄せられない部品があれば、許諾の検査が落ちる
- **GIVEN** 使い捨ての maven の置き場に、`.module` と jar はあるが `.pom` が無い部品を 1 つ足した依存（依存の解決は通る）を、ネットワークを使わずに解決する環境
- **WHEN** 携帯の依存の POM を書き出し、依存の許諾の検査の携帯の節を当てる
- **THEN** 検査は 0 でない終了コードで終わり、その部品の座標と、POM を取れないことが示される（依存の解決の失敗ではない）

#### Scenario: 検査する対象が無い節は、通さずに落ちる
- **GIVEN** gradle が依存を解決できない（携帯の組み立ての道具が無い）環境
- **WHEN** 依存の許諾の検査の携帯の節を当てる
- **THEN** 検査は 0 でない終了コードで終わり、対象が無いことが示される

#### Scenario: node_modules が無ければ、画面の節は通さずに落ちる
- **GIVEN** `web/node_modules` が無い木
- **WHEN** 依存の許諾の検査の画面の節を当てる
- **THEN** 検査は 0 でない終了コードで終わり、対象が無いことが示される

### Requirement: インストーラは、子の命令の出力を窓のコード頁で読み、Windows の文字コードで表せる名前なら英字でなくても止まらない

WHEN インストーラが子の命令（`sc.exe`・`icacls`・`whoami`・`reg.exe`・`tasklist`・`netstat`・PowerShell・同梱の `psql`・`ashiato-server migrate` など）の出力を読む THE SYSTEM SHALL 出力を、子が書いた文字として読む（日本語の Windows の窓のコード頁 932 で書かれた出力も、UTF-8 で書く子の出力も、化けさせない）。
THE SYSTEM SHALL 子の命令が失敗したときに添える出力の末尾を、子が書いた文のまま示す。
THE SYSTEM SHALL 実行した利用者の名前（`repair` が DB の認証の対応表に使う）と、ダウンロードの場所（指定が無いときにレジストリから読む）を、英字でない文字を含んでも、Windows が持つ名前と同じ文字として読む。
THE SYSTEM SHALL 英字だけの出力は、いまと同じ値として読む。
THE SYSTEM SHALL `repair` の DB の認証の対応表の利用者名の行を、英字でない文字を含むときは Windows の文字コード（ANSI のコード頁）のバイト列で、文字どおりに（正規表現でなく）書く。英字だけの名前の行はいまと同じに書く。
IF 利用者名が Windows の文字コードで表せない THEN THE SYSTEM SHALL 合わない行を書かずに、表せないことを理由に示して `repair` を止める。
THE SYSTEM SHALL UTF-8 としても窓のコード頁としても読めない並びは置換の文字にして読み、それを理由に止まらない（いまと同じ）。

導出元: CH14（深掘り Q2。design D2・D8・D9）。
2026-11-09、本人の PC（コード頁 932）で、`sc.exe`・`icacls`・`tasklist`・`reg.exe`・`whoami` の管の出力が cp932 のバイト列で、UTF-8 として読むと化けることを確かめた（`premises.md`）。利用者名やフォルダ名に日本語があると、`repair` が DB に入れず、インストールがダウンロードの場所を読めずに止まる見込みだった。

#### Scenario: 窓のコード頁で書いた子の命令の失敗の理由が、化けずに読める

- **WHEN** 失敗した子の命令の出力が、コード頁 932 の窓で書いた「指定されたサービスはインストールされたサービスとして存在しません。」のバイト列で、インストーラの窓のコード頁が 932 である
- **THEN** 失敗の行に添える出力の末尾に、その文が同じ文字のまま入り、置換の文字（U+FFFD）が無い

#### Scenario: UTF-8 で書く子の出力は、窓のコード頁が 932 でもそのまま読める

- **WHEN** 子の命令（`ashiato-server migrate` など）が日本語を含む失敗の行を UTF-8 で書き、それをコード頁 932 を指して読む
- **THEN** 失敗の行に添える出力の末尾に、その行が同じ文字のまま入る

#### Scenario: どのコード頁でも読めない並びは、置換の文字にして止まらない

- **WHEN** 子の命令の失敗の出力が、後ろが欠けた cp932 の並び（2 バイトの文字の 1 バイト目 `0x82` で終わる）で、それをコード頁 932 を指して読む
- **THEN** 読みは止まらずに文字列を返し、欠けた所は置換の文字（U+FFFD）になり、その前の文字はそのまま残る

#### Scenario: 英字だけの子の出力は、いまと同じ値として読む

- **WHEN** 英字だけの `whoami` の利用者名（`pc\owner`）・`reg.exe` のダウンロードの場所・`sc.exe` の出力を、コード頁 932 と 437 のそれぞれで読む
- **THEN** 読んだ値は、UTF-8 として読んだいまの値と同じ

#### Scenario: コード頁 932 で書いた日本語の利用者名を、同じ文字として読む

- **WHEN** `whoami` の出力がコード頁 932 で書いた `pc\足跡太郎` で、それをコード頁 932 で読む
- **THEN** 利用者名は `pc\足跡太郎` として読まれ、`repair` の DB の認証の対応表の行は `足跡太郎` の文字を持つ

#### Scenario: コード頁 932 で書いた日本語のダウンロードの場所を、同じ文字として読む

- **WHEN** `reg.exe query` の出力がコード頁 932 で書いた `%USERPROFILE%\ダウンロード` の値で、それをコード頁 932 で読む
- **THEN** ダウンロードの場所は本人のプロファイルの下の `ダウンロード` として読まれる

#### Scenario: 英字でない利用者名の対応表の行は、Windows の文字コードのバイト列で、文字どおりに書く

- **WHEN** 利用者名 `pc\足跡表ソ`（`表`・`ソ` は cp932 の 2 バイト目が `\`）の対応表の行を、Windows の文字コード 932 で組む
- **THEN** 行は `repair "足跡表ソ@pc" ashiato` を cp932 で符号化したバイト列そのもので、正規表現の行（`/(?i)`）ではない

#### Scenario: Windows の文字コードで表せない利用者名なら、repair は理由を示して止まる

- **WHEN** 利用者名 `pc\足跡` の対応表の行を、Windows の文字コード 1252 で組む
- **THEN** 行は組まれず、表せないことと文字コードの番号 1252 を理由に示して止まる

#### Scenario: 英字でない名前の管理者でも repair でき、決めた合言葉でログインできる

- **WHEN** 名前に英字でない文字を含む管理者が、設定を退けて止まったインストールに `repair` を走らせ、合言葉を決める
- **THEN** `repair` は rc=0 で終わり、決めた合言葉で画面にログインできる

### Requirement: サーバの更新係・携帯・PC の収集アプリが、それぞれ配布元に直に新しい版を確かめる

WHILE その部品の更新の確認が有効である THE SYSTEM SHALL サーバの更新係・携帯の収集アプリ・PC の収集アプリのそれぞれに、自分の版の新しい版があるかを配布元（`api.github.com` のリポジトリ `rai-256/ashiato` のリリース）へ自分で問い合わせさせる。
THE SYSTEM SHALL 携帯と PC の収集アプリに、新しい版があるかをサーバに問い合わせさせない（サーバが止まっていても、収集アプリは自分の新しい版を知る）。
THE SYSTEM SHALL 1 つの部品の確認を切っても、ほかの部品の確認を止めない。

導出元: FR-112・FR-115。深掘り Q1（推奨: 要件どおり、3 つがそれぞれ直に聞く）。
配布元からは、問い合わせの元の IP と時刻が見える（携帯の IP は繋いでいる網で変わる）。中身は版の一覧の取得だけで、記録は出ない（下の「更新を確かめる問い合わせは…」）。

#### Scenario: PC の収集アプリは新しい版をサーバに問い合わせない

- **GIVEN** サーバが止まっていて、手元の受け手（試験の配布元）が新しい版 `0.5.0` のリリースを返す
- **WHEN** 版 `0.4.0` の PC の収集アプリが確かめる時を迎える
- **THEN** 受け手に 1 回問い合わせて「更新あり 0.5.0」を出し、サーバの宛先への問い合わせは 0 件である

#### Scenario: 携帯の収集アプリは新しい版をサーバに問い合わせない

- **GIVEN** サーバが止まっていて、手元の受け手（試験の配布元）が新しい版 `0.5.0` のリリースを返す
- **WHEN** 版 `0.4.0` の携帯の収集アプリが確かめる時を迎える
- **THEN** 受け手に 1 回問い合わせて「更新あり 0.5.0」を出し、サーバの宛先への問い合わせは 0 件である

#### Scenario: サーバの確認を切っても、収集アプリは確かめる

- **GIVEN** サーバの更新の確認を切ってある
- **WHEN** PC の収集アプリが確かめる時を迎える
- **THEN** PC の収集アプリは受け手に 1 回問い合わせる

### Requirement: 更新を確かめる問い合わせは、版の一覧を取る決まった形だけを配布元へ送る

THE SYSTEM SHALL 3 つの部品の更新の問い合わせを、方法 `GET`・本文なしにし、道を次の 2 つに限る: 開発版でない部品は `/repos/rai-256/ashiato/releases?per_page=20`、開発版の部品は `/repos/rai-256/ashiato/releases/tags/nightly`。
THE SYSTEM SHALL 問い合わせの見出しを、`Host`・`User-Agent`・`Accept`・`Accept-Encoding`・`Connection` の 5 つの名前の内側に限り、`User-Agent` の値を `ashiato-update-check` に、`Accept` の値を `application/vnd.github+json` に固定する。
THE SYSTEM SHALL 問い合わせのどこ（道・見出し・本文）にも、自分の版番号・端末の機種・OS の版・端末や利用者の識別子・資格情報・記録を入れない。
THE SYSTEM SHALL 転送（3xx）は同じ `api.github.com` の中のものだけを追い、ほかの宛先への転送は「確かめられない」として扱う。
THE SYSTEM SHALL 暗号化した接続の証明書を OS の持つ根で確かめ、更新係と PC の収集アプリに根の一覧の部品を同梱しない。
THE SYSTEM SHALL 宛先を組み立てのときの定数にし、配る組み立て（サーバの更新係・PC の収集アプリの配る zip、携帯の配る APK）には宛先を実行時に変える口を持たせない。
THE SYSTEM SHALL 宛先を差し替える口を試験の組み立てにだけ持たせ、試験の組み立ては差し替えの宛先が無ければ確かめない。
THE SYSTEM SHALL 自動の試験が本物の配布元（`api.github.com`）へ繋ぐのを、次の 3 つに限る: (1) CI の PC の収集アプリの実行時の job が走らせる握手の試験 `tls_online_*`（試験の組み立ての HTTPS の係が OS の根で証明書を確かめて握手を終える。更新係のものは版の一覧の道へ、PC の収集アプリのものは根 `/` へ、それぞれ 1 回）、(2) CI の Windows のインストールの試験の job の最後の置く段（配る形のサーバと PC の収集アプリを、更新係の外向きを塞がずに入れて置く。Requirement「PR の CI は、インストールと更新の試験の後に、配る形を外につながる状態で初めから入れて 5 分置く」）、(3) 使ってみる席の PC の相手（`tools/tsukau/env-hook.sh` が Windows Sandbox に入れる配る形のサーバの更新係と PC の収集アプリ。確認バッチの準備から呼ぶときも手で呼ぶときも、Sandbox の中で外を GitHub の番地だけに限り、私設網と手元の網を塞いで確かめた後にだけ外へつなぐ。差し込み口が通す番地を組むために GitHub の番地の表（`api.github.com/meta`）を立てるたびに 1 回取る問い合わせを含む。Requirement「PC の相手は、私設網と手元の網を塞いで外にはつないだまっさらな Windows Sandbox に配る形を入れて立て、自分が起こした Sandbox だけを、中のログを写してから片付ける」）。ほかの自動の試験は本物の配布元に問い合わせず、配る組み立てを動かす CI は、置く段より前の全部の段を、更新係の外への接続を塞いで走らせる（塞ぐのは更新係の外向きだけで、ST57 D18 の今の塞ぎと同じ。置く段より前の段で CI が動かす配る組み立てのうち、配布元に問い合わせるのは更新係だけである）。

導出元: FR-116（機械の検査で固定する。要件の Q7）。聞かない既定 C2・C8。premises P1〜P3・P10。
CH22 で、自動の試験が本物の配布元へ繋ぐのを名指しの 2 つに限る形に改めた（受け皿の依頼 #332 の本人の決定「正典の『自動の試験は本物の配布元に問い合わせない』を、置く段と握手の試験 `tls_online_*` に合わせて改める」。design D10）。2 つとも共有の runner の IP から 1 回の run で数回だけ聞く（認証の無い問い合わせの上限は IP ごとに 1 時間 60 回。CH22 premises P6）。
CH21 で (3) を足した（深掘り Q8 の本人の答え「外にはつなぎ、私設網と手元の網を塞ぐ」。#329 のように外とつないで初めて出る不具合を、確認バッチの前の使ってみる席でも見る。PC を変えた回の確認バッチのたびに、この PC の網の IP から数回聞く。2026-12-02 の本人の答えで、Sandbox から外へは GitHub の番地だけにした。CH21 design D6・D29（仮）。review/real-sandbox.md）。
GitHub の API は `User-Agent` の無い問い合わせを断る（P3）ので、見出しを 1 つは送る。`Connection` は Android の通信の部品が自分で足すことがある（design D13（仮）。聞かない既定 C2 の 4 つに足した）。
自分の版は送らず、取った一覧を手元で選ぶ。配布元から見分けられるのは開発版かどうか（道の違い）だけで、開発版の印 `nightly` は公開されている。

#### Scenario: 更新係の問い合わせは版の一覧の取得だけである

- **GIVEN** 宛先を手元の受け手に差し替えた試験の組み立ての更新係（版 `0.4.0`）
- **WHEN** 更新係が 1 回確かめ、受け手が受けた問い合わせを全部読む
- **THEN** 問い合わせは 1 件で、方法は `GET`、道は `/repos/rai-256/ashiato/releases?per_page=20`、本文は 0 バイト、見出しの名前は許した 5 つの内側、`User-Agent` は `ashiato-update-check`、`Accept` は `application/vnd.github+json` で、どの見出しの値にも `0.4.0` が無い

#### Scenario: PC の収集アプリの問い合わせは版の一覧の取得だけである

- **GIVEN** 宛先を手元の受け手に差し替えた試験の組み立ての PC の収集アプリ（版 `0.4.0`・端末の識別子 `pc-0123456789ab`）
- **WHEN** PC の収集アプリが 1 回確かめ、受け手が受けた問い合わせを全部読む
- **THEN** 問い合わせは 1 件で、方法・道・本文・見出しの名前と値は更新係と同じ決まりのとおりで、どの見出しの値にも `0.4.0` と `pc-0123456789ab` と資格情報が無い

#### Scenario: 携帯の問い合わせは版の一覧の取得だけである

- **GIVEN** 宛先を端末の中の受け手に差し替えた試験の組み立ての携帯の収集アプリ（本物の Android の上）
- **WHEN** 携帯の収集アプリが 1 回確かめ、受け手が受けた問い合わせを全部読む
- **THEN** 問い合わせは 1 件で、方法・道・本文・見出しの名前と値は更新係と同じ決まりのとおりで、どの見出しの値にも端末の機種名（`Build.MODEL`）・OS の版（`Build.VERSION.RELEASE`）・アプリの版・資格情報が無い

#### Scenario: 更新係と PC の収集アプリは根の一覧を同梱しない

- **WHEN** 更新係と PC の収集アプリを組み立てる部品の一覧を、同梱の根の一覧の部品（一覧は検査の側が持つ）と突き合わせる
- **THEN** 一致する部品は 0 件である

#### Scenario: 開発版の部品は印 nightly の 1 件だけを取る

- **GIVEN** 宛先を手元の受け手に差し替えた、版 `0.4.0-dev.20261102` の更新係
- **WHEN** 更新係が 1 回確かめる
- **THEN** 受け手が受けた道は `/repos/rai-256/ashiato/releases/tags/nightly` だけである

#### Scenario: 別の宛先への転送は追わない

- **GIVEN** 手元の受け手が `301` で `api.github.com` でない宛先へ転送を返す
- **WHEN** 更新係が確かめる
- **THEN** 更新係は転送先へ問い合わせず、その回を「確かめられない」（理由: 読めない答え）として記録する

#### Scenario: 配る組み立ては宛先を変える口を持たない

- **WHEN** 配る形でサーバの Windows の配布物と PC の収集アプリの配布物を組み、`ashiato-updater.exe` と `ashiato-collector-windows.exe` の中の文字列を読む
- **THEN** 宛先を差し替える口の名前（`ASHIATO_UPDATER_TEST_`・`ASHIATO_COLLECTOR_TEST_UPDATE_URL`）が無く、宛先 `https://api.github.com/repos/rai-256/ashiato/releases` がある

#### Scenario: 携帯の配る APK の宛先は配布元である

- **WHEN** 配る形で携帯の APK を組み、組み立ての定数の更新の宛先を読む
- **THEN** 宛先は `https://api.github.com/repos/rai-256/ashiato/releases` で、配る組み立てに宛先の差し替え（`-P`）を渡すと組み立ては 0 でない終了コードで落ちる

#### Scenario: 試験の組み立ては差し替えの宛先が無ければ確かめない

- **GIVEN** 宛先を差し替えていない試験の組み立ての PC の収集アプリ
- **WHEN** 確かめる時を迎える
- **THEN** 外への問い合わせは 0 件で、確かめた記録に「宛先なし」が 1 行ある

#### Scenario: 網に出る試験を走らせる手順は、握手の試験の 1 つだけである

- **GIVEN** この repo の CI の定義（`.github/workflows/` の全部の定義）
- **WHEN** 手順の命令（注記の行を除く）を読む
- **THEN** 網に出る試験（`--ignored`・`--include-ignored`）を走らせる手順は、PC の収集アプリの実行時の job の `tls_` に絞った 1 つだけである
- **AND** `tls_` に絞らない `--ignored` の手順を足した写しでは、検査が 0 でない終了コードで落ちる

#### Scenario: 更新係の外向きの塞ぎを外す手順は、置く段の 1 つだけである

- **GIVEN** この repo の CI の定義（`.github/workflows/` の全部の定義）
- **WHEN** 手順の命令（注記の行を除く）を読む
- **THEN** 更新係の外向きの塞ぎを外す手順（置く段の台本を走らせる・塞ぎの規則を消す）は、Windows のインストールの試験の job の置く段の 1 つだけである
- **AND** 別の手順に塞ぎの規則を消す命令を足した写しでは、検査が 0 でない終了コードで落ちる

### Requirement: 新しい版かどうかは、入っている版のチャンネルで決める

THE SYSTEM SHALL 配布元の一覧から、次の規則で「見つけた最新の版」を選ぶ:
正式版（`<MAJOR>.<MINOR>.<PATCH>`）の部品は、印が `v<MAJOR>.<MINOR>.<PATCH>` のリリースだけを数える。
ベータ版（`<X.Y.Z>-beta.<N>`）の部品は、土台の版によらず、印が `v<A.B.C>` か `v<A.B.C>-beta.<M>` の形のリリースを数える。
開発版（`<版>-dev.<日付>`）の部品は、印 `nightly` のリリースだけを数える。
THE SYSTEM SHALL ベータ版を、先行公開の旗でなく印の形 `v<版>-beta.<N>` で見分ける（開発版のリリースも先行公開で作られる）。
THE SYSTEM SHALL 下書きのリリース（`draft: true`）を数えない。
THE SYSTEM SHALL 版を、自分の部品の配布物の名前（`ashiato-server-<版>-windows-x86_64.zip`・`ashiato-collector-windows-<版>-x86_64.zip`・`ashiato-collector-<版>.apk`、開発版の携帯は `ashiato-collector-dev-<版>.apk`）から読み、自分の部品の配布物が無いリリースを数えない。
THE SYSTEM SHALL 数えたリリースのうち版番号の決まり（SemVer。開発版も土台の版から比べる）で最も新しい版を「見つけた最新の版」とし、それが自分の版より新しいときだけ「更新あり」にする（自分の版が一覧のどれより新しければ「更新なし」）。
THE SYSTEM SHALL 空の一覧と、数えるリリースが 1 つも無い一覧を「確かめた。新しい版なし」として扱う。

導出元: FR-112（「利用者のチャンネル」）。深掘り Q2（推奨: 入っている版のチャンネルで決める）。premises P4〜P7。
ベータ版の人が正式版を入れると、以後はベータ版を知らせない。開発版は配布物を入れ替える途中で 2 つの版の配布物が並ぶことがある（`tools/release/publish-nightly.sh`）ので、自分の配布物の名前の版だけを読み、並んでいれば新しい方を取る。
選び方は 3 つの部品で同じで、共有の材料（`docs/contracts/update-check-vectors.json`）で試す（design D3）。

#### Scenario: 正式版の部品は、より新しい正式版だけを更新ありにする

- **GIVEN** 一覧に `v0.5.0-beta.1`（先行公開）と `v0.4.1`（正式版）があり、どちらも 4 つの配布物を持つ
- **WHEN** 版 `0.4.0` の部品が一覧から選ぶ
- **THEN** 見つけた最新の版は `0.4.1` で、「更新あり 0.4.1」になる

#### Scenario: ベータ版の部品は、より新しいベータ版と正式版を更新ありにする

- **GIVEN** 一覧に `v0.4.0-beta.3` と `v0.4.0` がある
- **WHEN** 版 `0.4.0-beta.2` の部品が一覧から選ぶ
- **THEN** 見つけた最新の版は `0.4.0` で、「更新あり 0.4.0」になる

#### Scenario: ベータ版の部品は、土台の版の上がったベータ版も更新ありにする

- **GIVEN** 一覧で最も新しいのが `v0.5.0-beta.1` で、ほかは `v0.4.0` 以下
- **WHEN** 版 `0.4.0-beta.2` の部品が一覧から選ぶ
- **THEN** 見つけた最新の版は `0.5.0-beta.1` で、「更新あり 0.5.0-beta.1」になる

#### Scenario: 正式版を入れた後は、ベータ版を知らせない

- **GIVEN** 一覧に `v0.5.0-beta.1` だけが新しい
- **WHEN** 版 `0.4.0` の部品が一覧から選ぶ
- **THEN** 「更新なし」になる

#### Scenario: 開発版の部品は、印 nightly の配布物の版だけを見る

- **GIVEN** 印 `nightly` のリリースが配布物 `ashiato-server-0.4.0-dev.20261110-windows-x86_64.zip` を持ち、一覧に正式版 `v0.5.0` もある
- **WHEN** 版 `0.4.0-dev.20261102` の更新係が選ぶ
- **THEN** 見つけた最新の版は `0.4.0-dev.20261110` で、正式版 `0.5.0` を数えない

#### Scenario: 開発版は土台の版が上がった版を新しいとみなす

- **GIVEN** 印 `nightly` のリリースが `ashiato-server-0.5.0-dev.20261101-windows-x86_64.zip` を持つ
- **WHEN** 版 `0.4.0-dev.20261110` の更新係が選ぶ
- **THEN** 見つけた最新の版は `0.5.0-dev.20261101` で、「更新あり」になる

#### Scenario: 開発版の入れ替えの途中で 2 つの版が並べば、新しい方を取る

- **GIVEN** 印 `nightly` のリリースが `ashiato-collector-dev-0.4.0-dev.20261102.apk` と `ashiato-collector-dev-0.4.0-dev.20261110.apk` を持つ
- **WHEN** 版 `0.4.0-dev.20261102` の携帯の収集アプリが選ぶ
- **THEN** 見つけた最新の版は `0.4.0-dev.20261110` である

#### Scenario: 下書きのリリースは数えない

- **GIVEN** 一覧に `draft: true` の `v0.5.0` がある
- **WHEN** 版 `0.4.0` の部品が一覧から選ぶ
- **THEN** 「更新なし」になる

#### Scenario: 開発版の先行公開をベータ版に数えない

- **GIVEN** 一覧に先行公開の印 `nightly` のリリース（配布物の版 `0.5.0-dev.20261110`）だけがある
- **WHEN** 版 `0.4.0-beta.2` の部品が一覧から選ぶ
- **THEN** 「更新なし」になる

#### Scenario: 自分の部品の配布物が無いリリースは数えない

- **GIVEN** 一覧の `v0.5.0` が PC の収集アプリの配布物を持たない
- **WHEN** 版 `0.4.0` の PC の収集アプリが一覧から選ぶ
- **THEN** 「更新なし」になる

#### Scenario: 自分の版が一覧より新しければ更新なし

- **GIVEN** 一覧で最も新しい正式版が `v0.4.0`
- **WHEN** 手で組んだ版 `0.5.0` の部品が一覧から選ぶ
- **THEN** 「更新なし」になる

#### Scenario: 空の一覧は確かめた・新しい版なしになる

- **GIVEN** 配布元が `200` で `[]` を返す
- **WHEN** 部品が確かめる
- **THEN** その回は「確かめた」として記録され、「更新なし」になる

#### Scenario: 3 つの部品は同じ材料で同じ版を選ぶ

- **WHEN** 共有の材料の全件（選び方と時期の判定）を、更新係と PC の収集アプリの選び方と、携帯の収集アプリの選び方に通す
- **THEN** どの件も、材料に書いた「見つけた最新の版」と「更新あり／なし」に一致する

### Requirement: 確かめるのは最後に確かめてから 24 時間が過ぎた後の最初の機会で、最初の問い合わせは切る口に触れた後にする

THE SYSTEM SHALL 各部品に、最後に確かめた時（成功でも失敗でも）から 24 時間が過ぎた後の最初の機会（起動した時か、部品の定期の時）に 1 回だけ確かめさせる。
IF 最後に確かめた時刻が今より未来である THEN THE SYSTEM SHALL 期限が来たとみなして確かめる。
THE SYSTEM SHALL 失敗した回も「確かめた」に数え、同じ 24 時間の中で問い合わせを繰り返さない。
THE SYSTEM SHALL 最初の問い合わせを、その部品の確認を切る口に本人が触れられるようになった後にだけ出す: サーバの更新係はインストールの最後に「更新の確認: 有効」と切り方を示した後、携帯と PC の収集アプリは送り先の設定（設定の文字列）を保存した後（組み立ての時に送り先を渡した試験の組み立ても、設定済みに数える）。
WHEN 送り先を設定済みの収集アプリが、更新の確認を持たない前の版から入れ替わって初めて起きる THE SYSTEM SHALL 「更新の確認: 有効」と切り方を本人に 1 回示し、示した印を立て、最初の問い合わせを示した後の機会にする。
THE SYSTEM SHALL 入れ替えた収集アプリが「示した」とみなすのを次の時だけにする: 携帯は、チャンネル `update` に通知を出せた時（通知の許可があり、アプリの通知が切られておらず、チャンネル `update` の重要度が「なし」でない。切り方の通知は、後の「新しい版」の通知で置き換えずに残す）か、本人がアプリの画面を開いて「更新の確認: 有効」と切り方が画面に出た時（最初の画面がその行をほかの行より上に組んで画面に出した時か、設定の画面が「新しい版を確かめる」のスイッチを送り先の入力欄より上に組んで画面に出した時。権限を求めている途中で画面を組まない間や、同じ回に別の画面を前に出した間や、確認の窓（前の回から残っている窓も含む）が出ている間に組み直した時は数えず、確認の窓が出ているときは、その窓が設定を前に出さずに閉じた時に数える）。PC は、トーストを出して成功が返った時。
WHILE 入れ替えた携帯がまだ示していない THE SYSTEM SHALL 最初の画面を、ランチャー以外から開かれた時（通知を押した時など）でも、入れ替えの行を出す間は閉じずに出す。THE SYSTEM SHALL 入れ替えの行を、示した印が無いか、その画面が開いている間に既に行を出したときに出し、示した後に新しく開いた最初の画面には出さない。
WHILE 入れ替えた収集アプリがまだ示していない THE SYSTEM SHALL 配布元に問い合わせず、PC は次の起動の時と、起動し直さなくても定期の時に示し直す。ただし定期の時は、画面がロックされておらず、最後のキーボード・マウスの入力からの経過が 5 分（300 秒）以内と読めた時だけ試み、それ以外の定期の時はトーストを試みない。携帯は通知を出せるようになった後の機会（収集のサービスの起動か定期の時）か、画面を開いた時に示す。どれでも示せない間は確認が止まったままになる（1 日 1 回の例外）。

導出元: FR-112（1 日 1 回。認証なしの問い合わせは IP ごとに 1 時間 60 回まで。premises P2）。聞かない既定 C5。review/deep.md R2・R4。review/spec.md R16（入れ替えの族）。深掘り Q11（本人の答え: 示す口を広げ、どれでも示せない間は問い合わせない。FR-112 ★ 2026-11-11。design D23）。深掘り Q12（本人の答え: 行を組んで画面に出した時だけ印を立てる。行は一番上、閉じずに出す。design D24）。別の画面や窓が前に出ているとき（design D29（仮）。はじめの D27 は別の席が否とした）。深掘り Q13（本人の答え: 定期の時は、ロックしておらず直前 5 分以内に入力があった時だけ出し直す。design D25）。入力の経過を読めない定期の時（design D28（仮））。深掘り Q14（本人の答え: 切り方の通知を更新ありと並べて残す。design D30）。
収集アプリは時刻サーバに合わせない（`tools/check-no-time-server.sh`）ので、端末の時計は戻りうる。戻ったときに何年も確かめない形にしない。進みすぎても 1 日に数回聞くだけで上限に遠い。

#### Scenario: 24 時間たたないうちは確かめない

- **GIVEN** 最後に確かめたのが 23 時間前の部品
- **WHEN** 起動するか、定期の時を迎える
- **THEN** 問い合わせは 0 件である

#### Scenario: 24 時間が過ぎた後の最初の機会に 1 回確かめる

- **GIVEN** 最後に確かめたのが 25 時間前の部品
- **WHEN** 定期の時を 2 回続けて迎える
- **THEN** 問い合わせは 1 件だけである

#### Scenario: 失敗した回も 24 時間の数えに入る

- **GIVEN** 1 時間前に確かめて配布元に届かなかった部品
- **WHEN** 定期の時を迎える
- **THEN** 問い合わせは 0 件である

#### Scenario: 最後に確かめた時刻が未来なら確かめる

- **GIVEN** 最後に確かめた時刻が今より 3 年先に記録された部品（時計が戻った）
- **WHEN** 定期の時を迎える
- **THEN** 問い合わせが 1 件出て、最後に確かめた時刻が今に書き直される

#### Scenario: PC の収集アプリは送り先を設定するまで確かめない

- **GIVEN** 送り先の設定を保存していない、入れたての PC の収集アプリ
- **WHEN** 起動し、定期の時を迎える
- **THEN** 外への問い合わせは 0 件で、設定を保存した後の最初の機会に 1 件出る

#### Scenario: 携帯の収集アプリは送り先を設定するまで確かめない

- **GIVEN** 送り先の設定を保存しておらず、組み立ての時にも送り先を渡していない、入れたての携帯の収集アプリ
- **WHEN** 起動し、定期の時を迎える
- **THEN** 外への問い合わせは 0 件で、設定を保存した後の最初の機会に 1 件出る

#### Scenario: 確認の無い前の版から入れ替えた収集アプリは、切り方を示してから確かめる

- **GIVEN** 送り先を設定済みで、更新の確認を持たない前の版から入れ替えた PC の収集アプリ
- **WHEN** 入れ替えた後に起動し、定期の時を 2 回迎える
- **THEN** 起動の時に「更新の確認: 有効」と切り方（`update-check off`）の通知が 1 回出て、その起動の時には問い合わせが出ず、その後の最初の機会に 1 件出る

#### Scenario: 確認の無い前の版から入れ替えた携帯は、切り方を示してから確かめる

- **GIVEN** 送り先を設定済みで、更新の確認を持たない前の版から入れ替えた携帯の収集アプリ
- **WHEN** 入れ替えた後に収集のサービスが起き、定期の時を 2 回迎える
- **THEN** 起きた時に「更新の確認: 有効」と切り方（設定の画面のスイッチ）の通知が 1 回出て、その時には問い合わせが出ず、その後の最初の機会に 1 件出る

#### Scenario: 切り方の通知を出した後に更新ありの通知が出ても、切り方の通知は残る

- **GIVEN** 切り方を示した通知を出した、入れ替えた携帯の収集アプリ
- **WHEN** その後の最初の確認で新しい版を見つける
- **THEN** 通知の欄には「更新の確認: 有効」と切り方の通知と「新しい版 <版> が出ています」の通知がどちらも残る

#### Scenario: 入れ替えた PC の収集アプリは、トーストを出せない間は問い合わせない

- **GIVEN** 送り先を設定済みで、更新の確認を持たない前の版から入れ替えた PC の収集アプリで、トーストの出し手が失敗を返す
- **WHEN** 起動し、定期の時を 3 回迎え（24 時間ずつ時計を進める）、起動し直す
- **THEN** 外への問い合わせは 0 件で、示した印は立っておらず、起動し直した時にもう一度切り方のトーストを試みる

#### Scenario: 入れ替えた PC の収集アプリは、トーストを出せた後の機会に確かめる

- **GIVEN** 切り方のトーストを出せずに止まっている、入れ替えた PC の収集アプリ
- **WHEN** トーストの出し手が成功を返すようになってから起動し、定期の時を迎える
- **THEN** 起動の時に札 `update-intro` のトーストが 1 回出て、その時には問い合わせが出ず、その後の最初の機会に 1 件出る

#### Scenario: 入れ替えた PC の収集アプリは、起動し直さなくても定期の時に切り方のトーストを試み直す

- **GIVEN** 起動の時に切り方のトーストを出せなかった（出し手が失敗を返した）、入れ替えた PC の収集アプリ
- **WHEN** 起動し直さずに、出し手が成功を返すようになってから、画面がロックされておらず最後の入力から 60 秒の定期の時を 2 回迎える
- **THEN** 1 回目の定期の時に札 `update-intro` のトーストが 1 回出て、その時には問い合わせが出ず、2 回目の定期の時に 1 件出る

#### Scenario: 入れ替えた携帯は、通知を出せず画面も開かなければ問い合わせない

- **GIVEN** 送り先を設定済みで、更新の確認を持たない前の版から入れ替えた携帯の収集アプリで、通知の許可が無い
- **WHEN** 収集のサービスが起き、定期の時を 3 回迎える（24 時間ずつ時計を進める）
- **THEN** 外への問い合わせは 0 件で、示した印は立っていない

#### Scenario: 入れ替えた携帯は、チャンネル update だけを切ってあっても示したとみなさない

- **GIVEN** 送り先を設定済みで、更新の確認を持たない前の版から入れ替えた携帯の収集アプリで、通知の許可はあり、チャンネル `update` の重要度だけが「なし」
- **WHEN** 収集のサービスが起き、定期の時を 2 回迎える
- **THEN** 外への問い合わせは 0 件で、示した印は立っていない

#### Scenario: 入れ替えた携帯は、画面に切り方を出した後の機会に確かめる

- **GIVEN** 通知を出せずに止まっている、入れ替えた携帯の収集アプリ
- **WHEN** 本人がアプリの最初の画面を開き、その後に定期の時を迎える
- **THEN** 最初の画面の一番上の行に「更新の確認: 有効」と切り方（設定の画面の「新しい版を確かめる」）が出て、示した印が立ち、その時には問い合わせが出ず、その後の最初の機会に 1 件出る

#### Scenario: 入れ替えた携帯は、設定の画面を開くと示したとみなす

- **GIVEN** 通知を出せずに止まっている、入れ替えた携帯の収集アプリ
- **WHEN** 本人が設定の画面を開き、その後に定期の時を迎える
- **THEN** 設定の画面の「新しい版を確かめる」のスイッチが送り先の入力欄より上に並び、示した印が立ち、その後の最初の機会に問い合わせが 1 件出る

#### Scenario: 入れ替えた携帯は、通知を後から許すと次の機会に切り方を通知してから確かめる

- **GIVEN** 通知の許可が無いまま止まっている、入れ替えた携帯の収集アプリ
- **WHEN** 通知を許し、定期の時を 2 回迎える
- **THEN** 1 回目の定期の時にチャンネル `update` に「更新の確認: 有効」と切り方の通知が 1 回出て、その時には問い合わせが出ず、2 回目の定期の時に 1 件出る

#### Scenario: 入れ替えた携帯は、権限を求めている途中は画面に出したとみなさない

- **GIVEN** 通知を出せずに止まっている、入れ替えた携帯の収集アプリで、まだ求めていない権限が残っている
- **WHEN** 本人が最初の画面を開き、権限を求める窓が出たまま定期の時を迎える
- **THEN** 示した印は立っておらず、外への問い合わせは 0 件である

#### Scenario: 入れ替えた携帯は、ランチャー以外から開かれて他の行が無くても入れ替えの行を閉じずに出す

- **GIVEN** 通知を出せずに止まっている、入れ替えた携帯の収集アプリで、最初の画面に出す行が入れ替えの行のほかに無い
- **WHEN** 最初の画面が、ランチャーの入口（`ACTION_MAIN`）でない Intent で開かれる
- **THEN** 最初の画面は閉じず、入れ替えの行が出ている
- **AND** 示した印が立つ

#### Scenario: 入れ替えた携帯は、同じ回に確認の窓を重ねたときは窓が閉じた時に画面に出したとみなす

- **GIVEN** 通知を出せずに止まっている、入れ替えた携帯の収集アプリで、未使用のアプリの制限の対象になっていて確認の窓をまだ出していない
- **WHEN** 本人が最初の画面を開き、確認の窓が出て、その窓を「あとで」で閉じる
- **THEN** 窓が出ている間は示した印が無く、窓を閉じた時に立つ

#### Scenario: 入れ替えた携帯は、示した後に新しく開いた最初の画面には入れ替えの行を出さない

- **GIVEN** 最初の画面に入れ替えの行を出して示した印が立った、入れ替えた携帯の収集アプリ
- **WHEN** その画面を閉じ、本人がもう一度ランチャーから最初の画面を開く
- **THEN** 新しく開いた最初の画面に入れ替えの行は無い

#### Scenario: 入れ替えた携帯は、確認の窓を「設定を開く」で閉じた回は画面に出したとみなさない

- **GIVEN** 通知を出せずに止まっている、入れ替えた携帯の収集アプリで、未使用のアプリの制限の対象になっていて確認の窓をまだ出していない
- **WHEN** 本人が最初の画面を開き、確認の窓が出て、その窓を「設定を開く」で閉じ、設定から最初の画面に戻る
- **THEN** 窓を閉じた時には示した印が無く、戻って画面を組み直した時に立つ

#### Scenario: 入れ替えた携帯は、前の回の確認の窓が出たまま画面を組み直しても画面に出したとみなさない

- **GIVEN** 通知を出せずに止まっている、入れ替えた携帯の収集アプリで、使用状況のアクセスの設定にまだ送っておらず、未使用のアプリの制限の対象になっていて確認の窓をまだ出していない
- **WHEN** 本人が最初の画面を開き、使用状況のアクセスの設定と確認の窓が同じ回に前に出て、設定から最初の画面に戻る（窓は出たまま）
- **THEN** 戻って画面を組み直した時には示した印が無い
- **AND** 窓を「あとで」で閉じた時に示した印が立つ

#### Scenario: 入れ替えた携帯は、同じ画面を組み直しても入れ替えの行を残す

- **GIVEN** 最初の画面に入れ替えの行を出して示した印が立ち、その画面が開いたままの、入れ替えた携帯の収集アプリ
- **WHEN** 同じ画面が権限の結果を受けて組み直される（続けて画面が前に出る）
- **THEN** 組み直した画面にも入れ替えの行が出ている

#### Scenario: 入れ替えた携帯は、同じ回に別の画面を前に出したときは画面に出したとみなさない

- **GIVEN** 通知を出せずに止まっている、入れ替えた携帯の収集アプリで、使用状況のアクセスの設定へまだ送っていない
- **WHEN** 本人が最初の画面を開き、同じ回に使用状況のアクセスの設定が前に出る
- **THEN** その回には示した印が立たず、設定から最初の画面に戻って画面を組み直した時に立つ

#### Scenario: 入れ替えた PC の収集アプリは、画面のロック中の定期の時には切り方のトーストを試みない

- **GIVEN** 起動の時に切り方のトーストを出せなかった、入れ替えた PC の収集アプリで、トーストの出し手は成功を返すようになっている
- **WHEN** 画面がロックされたまま、最後の入力からの経過が 60 秒と読める定期の時を 3 回迎える（24 時間ずつ時計を進める）
- **THEN** トーストの出し手が呼ばれた回数は 0 で、示した印は立っておらず、外への問い合わせは 0 件である

#### Scenario: 入れ替えた PC の収集アプリは、最後の入力から 5 分を過ぎた定期の時には切り方のトーストを試みない

- **GIVEN** 起動の時に切り方のトーストを出せなかった、入れ替えた PC の収集アプリで、トーストの出し手は成功を返すようになっている
- **WHEN** 画面はロックされておらず、最後の入力からの経過が 301 秒の定期の時を迎え、次に 300 秒の定期の時を迎える
- **THEN** 301 秒の時にはトーストの出し手が呼ばれず、300 秒の時に札 `update-intro` のトーストが 1 回出て、どちらの時にも問い合わせは出ない

#### Scenario: 入れ替えた PC の収集アプリは、入力の経過を読めない定期の時には切り方のトーストを試みない

- **GIVEN** 起動の時に切り方のトーストを出せなかった、入れ替えた PC の収集アプリで、トーストの出し手は成功を返すようになっている
- **WHEN** 画面はロックされておらず、最後の入力からの経過を読めない定期の時を 2 回迎える
- **THEN** トーストの出し手が呼ばれた回数は 0 で、示した印は立っておらず、外への問い合わせは 0 件である

### Requirement: サーバの更新係は、DB にも状態の置き場にも触れない別のプログラム・別のサービスとして動く

THE SYSTEM SHALL サーバの版を確かめる役を、サーバ（`ashiato-server`）と別の実行ファイル（`ashiato-updater.exe`）・別のサービス（`ashiato-updater`。開発版は `ashiato-updater-dev`）にし、合言葉を持たないサービス専用のアカウント（`NT SERVICE\ashiato-updater`。開発版は `NT SERVICE\ashiato-updater-dev`）で、開始の種類を「自動」にして動かす。
THE SYSTEM SHALL 更新係の実行ファイルに、DB に繋ぐ部品（一覧は検査の側が持ち、1 つ以上の名前を持つ）を持たせない。
THE SYSTEM SHALL サーバを組み立てる部品に更新係の実行ファイルの crate を含めない（サーバが外へ送る部品を持たない守り（`tools/check-offsite.sh`）を変えない）。
THE SYSTEM SHALL 更新係の置き場（`C:\ProgramData\ashiato-updater`。開発版は `C:\ProgramData\ashiato-updater-dev`）を状態の置き場（`C:\ProgramData\ashiato`）の外に作り、親のフォルダから受け継がず、更新係のアカウントに読み書き、サーバのサービスのアカウントとインストールした本人に読みだけを付け、`Users`・`Authenticated Users`・`Everyone` に何も付けない。切った印のファイル（`settings\check.json`）は管理者と SYSTEM だけが書け、更新係とサーバのアカウントと本人は読みだけにする。
THE SYSTEM SHALL 更新係のアカウントに、状態の置き場の読み書きを付けない。
WHEN サーバのインストーラが、更新（入っている版と違う版で走らせる）か同じ版の走らせ直しを行い、更新係のサービスが登録されている THE SYSTEM SHALL 状態の置き場の下の更新の置き場（`<状態の置き場>\update`）から、更新係のアカウントの項目を消す（前の版のインストーラが付けた読みを含む）。サーバと DB のサービスのアカウントの読みと、Administrators と SYSTEM の書きは変えない。
IF 更新の置き場が無いか、更新係のサービスが登録されていない THEN THE SYSTEM SHALL 消す命令をかけず、更新の置き場を作らずに、インストールの残りを続ける（登録されていない間はその項目で動くプロセスが無く、走らせ直しで登録し直した回は登録の後に消す）。

導出元: FR-112（★ 2026-10-25・★ 2026-11-03）。聞かない既定 C1・C6・C9。premises P11・P12。申し送り ST55 D14（`docs/handoff/ST57.md`）。
★ CH44: ST58 のインストーラが更新の置き場に更新係の読み（`(OI)(CI)(RX)`）を付けていた（この Requirement に反していた）。付けるのをやめ、既に入っている PC の項目は更新と同じ版の走らせ直しで消す（深掘り Q1）。更新係のプログラムは更新の置き場を開かない（premises.md）。
更新係は記録を持たないので、問い合わせの部品を持っても記録は外へ出せない。サーバは更新係の置き場のファイルを読むだけで、書けない。

#### Scenario: 更新係は DB に繋ぐ部品を持たない

- **WHEN** 更新係の実行ファイルを組み立てる部品の一覧を、DB に繋ぐ部品の一覧と突き合わせる
- **THEN** 一致する部品は 0 件である

#### Scenario: サーバは更新係の部品に依らない

- **WHEN** サーバを組み立てる部品の一覧を読み、外へ送る部品の検査を走らせる
- **THEN** 一覧に更新係の実行ファイルの crate が無く、外へ送る部品の検査は今までどおり通る

#### Scenario: 更新係はサービス専用のアカウントで自動で起きる

- **WHEN** インストールした後に、サービス `ashiato-updater` の開始の種類と、動いているアカウントを読む
- **THEN** 開始の種類は「自動」で、`NT SERVICE\ashiato-updater` で動き、`LocalSystem` でもインストールした利用者でもない

#### Scenario: 更新係のアカウントは状態の置き場を読めない

- **WHEN** インストールした後に、状態の置き場とその下の全部の権限（ACL）を読む
- **THEN** どこにも `NT SERVICE\ashiato-updater` の項目が無い

#### Scenario: 更新係の置き場は、サーバが読めて書けない

- **WHEN** インストールした後に、更新係の置き場とその下の全部の権限を読む
- **THEN** どれも親から受け継がず、書きを持つのは `NT SERVICE\ashiato-updater`（`settings\check.json` は管理者と SYSTEM だけ）で、`NT SERVICE\ashiato-server` とインストールした本人は読みだけを持ち、`Users`・`Authenticated Users`・`Everyone` の項目が無い

#### Scenario: 前の版が付けた更新係の読みは、版を上げる更新で消える

- **GIVEN** 版 `0.0.2` のサーバと更新係を入れ、更新の置き場に `NT SERVICE\ashiato-updater` の読み（`(OI)(CI)(RX)`）を付けたインストール
- **WHEN** 版 `0.0.3` の配る zip のインストーラで更新し、状態の置き場とその下の全部の権限を読む
- **THEN** rc=0 で、状態の置き場とその下の全部に `NT SERVICE\ashiato-updater` の項目が無い

#### Scenario: 前の版が付けた更新係の読みは、同じ版の走らせ直しで消える

- **GIVEN** 版 `0.0.2` のサーバと更新係を入れ、更新の置き場に `NT SERVICE\ashiato-updater` の読み（`(OI)(CI)(RX)`）を付けたインストール
- **WHEN** 同じ版 `0.0.2` のインストーラを走らせ直し、状態の置き場とその下の全部の権限を読む
- **THEN** rc=0 で、状態の置き場とその下の全部に `NT SERVICE\ashiato-updater` の項目が無い

#### Scenario: インストーラが更新の置き場に付ける権限は、更新係を名指さない

- **WHEN** 正式版と開発版のそれぞれについて、インストーラが更新の置き場に付ける権限の命令を組む
- **THEN** 命令に更新係のアカウントの SID（開発版は `ashiato-updater-dev` の SID）が無い

#### Scenario: 更新係の項目を消す命令は、更新の置き場があり更新係が登録されているときだけ組まれる

- **WHEN** 正式版と開発版のそれぞれについて、更新の置き場があるか・更新係のサービスが登録されているかの 4 通りの組で、更新係の項目を消す命令を組む
- **THEN** 両方が真のときだけ命令が 1 本で、その対象は `<状態の置き場>\update` の 1 つ、名指すのは更新係の SID だけで、ほかの 3 通りでは命令が 0 本である

### Requirement: 確かめた結果は「見つけた最新の版」で持ち、確かめた記録を追記で残す

THE SYSTEM SHALL 各部品に、確かめた結果を「見つけた最新の版」（と見つけた時刻）・最後に確かめた時刻・最後に確かめられた時刻で持たせ、「更新あり」かどうかは読む側がそのときの自分の版と比べて決める。
THE SYSTEM SHALL 確かめるたびに、時刻・成否・確かめられない理由・見つけた最新の版を 1 行、追記だけの記録に残す（書き換えず、古い行を消さない。1 MB を超えたら古い半分を別のファイルへ退けてよい）。
THE SYSTEM SHALL 確かめた記録の理由を、次の 6 つで分ける: 配布元に届かない（接続できない）・時間切れ（接続に 10 秒、全体で 30 秒を超えた）・問い合わせの上限（`403`・`429`）・配布元が見つからない（`404`）・読めない答え（`200` でも読めない形・別の宛先への転送・転送が 3 回を超えた・ほかの状態の番号）・宛先なし（試験の組み立てで差し替えの宛先が無い）。
THE SYSTEM SHALL サーバが更新係の結果を読むときに、記録の理由に加えて「更新係が動いていない」（下の 48 時間）を使う。
THE SYSTEM SHALL 携帯の収集アプリの確かめた記録と「知らせた版」の置き場を、クラウドのバックアップと端末の移し替えから外す。

導出元: FR-112・FR-113。聞かない既定 C3・C4。review/deep.md R3・R7。
入れた後に古い結果で「更新あり」が残らない。表示の規則（7 日など）を変えても、過去の記録から計算し直せる。携帯の確かめた記録は、携帯がいつ網に繋がっていたかの記録にもなる。

#### Scenario: 新しい版を入れた後は、古い結果でも更新ありにならない

- **GIVEN** 見つけた最新の版 `0.5.0` を持つ結果
- **WHEN** 版 `0.5.0` に入れ替えた部品がその結果を読む
- **THEN** 「更新なし」になる

#### Scenario: 確かめるたびに記録が 1 行増え、前の行は変わらない

- **GIVEN** 確かめた記録が 3 行ある部品
- **WHEN** 1 回確かめて配布元に届かない
- **THEN** 記録は 4 行になり、前の 3 行は 1 バイトも変わらず、4 行目の理由は「配布元に届かない」である

#### Scenario: 確かめられない理由を状態の番号で分ける

- **WHEN** 受け手が `403`・`429`・`404`・`500`・読めない JSON の `200` を順に返し、部品が 5 回確かめる
- **THEN** 5 行の理由は順に「問い合わせの上限」「問い合わせの上限」「配布元が見つからない」「読めない答え」「読めない答え」である

#### Scenario: 答えない配布元は時間切れになる

- **WHEN** 受け手が接続を受けたまま 31 秒答えず、部品が 1 回確かめる
- **THEN** その回は 29 秒より前に終わらず、40 秒より前に終わり、理由は「時間切れ」である

#### Scenario: 携帯の確かめた記録はバックアップから外れる

- **WHEN** 携帯の収集アプリのバックアップの規則（クラウドのバックアップと端末の移し替えの両方）と、確かめた記録のファイルの置き場を読み、バックアップの規則の検査を走らせる
- **THEN** 更新の確認の結果と知らせた版の置き場を外す行があり、その行を消した写しでは検査が落ちる。確かめた記録のファイルは OS がバックアップしない置き場にある

### Requirement: サーバの更新の確認は、インストーラの命令で切ったり入れたりする

THE SYSTEM SHALL インストーラに `update-check off` と `update-check on` の口を持たせ、管理者の確認を 1 回出して切り替える。
WHEN `update-check off` を走らせる THE SYSTEM SHALL 切った印（`settings\check.json` の `enabled: false`）を書き、更新係のサービスを止めて開始の種類を「無効」にする。
WHEN `update-check on` を走らせる THE SYSTEM SHALL 印を `enabled: true` と入れた時刻にし、更新係のサービスの開始の種類を「自動」にして開始する。
WHILE 切った印が `enabled: false` である THE SYSTEM SHALL 更新係を開始されても配布元に問い合わせさせない。
THE SYSTEM SHALL 切った確認を、インストールの走らせ直しでも新しい版への入れ替えでも入れ直さない。
THE SYSTEM SHALL サーバに、更新係のサービスの状態を問い合わせさせず、切った印と結果の時刻だけで「切ってある」「動いていない」「確かめられていない」を見分けさせる。

導出元: FR-115（部品ごとに設定で無効にできる。既定は有効）。深掘り Q3（推奨: インストーラの命令で切る・入れる）。聞かない既定 C7・C9。
サービスを止めて無効にするので、通信が無いことを OS の上で確かめやすい。画面から切る口は作らない（サーバから更新係へ書ける道を作らない）。

#### Scenario: 切ると更新係のサービスが止まり、問い合わせが無くなる

- **WHEN** インストールした後に `ashiato-setup update-check off` を走らせ、更新係のサービスを読み、更新係の確かめる時を 2 回迎えさせる（試験の組み立ての差し込みで時計を進める）
- **THEN** サービス `ashiato-updater` は停止していて開始の種類は「無効」で、受け手が受けた問い合わせは 0 件である

#### Scenario: 切った印があれば、更新係を開始しても問い合わせない

- **GIVEN** 切った印が `enabled: false` の更新係の置き場
- **WHEN** 更新係を手で開始し、確かめる時を迎えさせる
- **THEN** 受け手が受けた問い合わせは 0 件で、確かめた記録は増えない

#### Scenario: 入れ直すと更新係が起きて確かめる

- **GIVEN** `update-check off` で切った後
- **WHEN** `ashiato-setup update-check on` を走らせる
- **THEN** サービス `ashiato-updater` は開始の種類が「自動」で実行中になり、受け手が問い合わせを 1 件受ける

#### Scenario: 切り替えの口は管理者の確認を 1 回だけ出す

- **WHEN** 管理者に上がっていない状態のインストーラが、`update-check off` のために組む命令を読む
- **THEN** 自分を管理者として起こし直す命令はちょうど 1 つである

### Requirement: 画面は、サーバの「更新あり」と「確かめられていない」をどの画面でも見出しの上の帯に出し、設定に更新の確認の状態を出す

WHEN サーバの更新係が見つけた最新の版がサーバの版より新しい THE SYSTEM SHALL ログインした画面のどの画面でも、見出しの上の帯に 1 行で「更新あり <版>（<月>/<日> に見つけた）」を出す。
WHEN サーバの更新の確認が有効で 7 日以上確かめられていない THE SYSTEM SHALL 同じ帯に「更新を 7 日確かめられていない（最後に確かめた <月>/<日>・<理由>）」を出す（2 つが同時なら 2 行）。
THE SYSTEM SHALL 確認を切ってあるとき・新しい版が無いとき・まだ 7 日たたないときは帯を出さない。
WHEN 本人が「更新あり」の帯を押す THE SYSTEM SHALL 画面の中に「サーバの更新の手順」を開き、見つけた最新の版と、サーバの PC で行う 3 段（配布元のリリースのページから新しい版のサーバの Windows の zip を落とす・zip を開いて `ashiato-setup.exe` を走らせる・管理者の確認を 1 回許す）と、移行が落ちたら自動で前の版に戻ることを示す。
THE SYSTEM SHALL 「確かめられていない」の行と「戻した」「入らなかった」の行を押しても、何もしない（手順を開くのは「更新あり」の行だけ）。
THE SYSTEM SHALL 手順のリンクを、配布元のその版のリリースのページ（`https://github.com/rai-256/ashiato/releases/tag/<印>`。開発版は印 `nightly`）だけにし、本人がリンクを押すまで画面から外の宛先へ要求を出さない。
WHEN 状態の置き場の更新の記録の最後の行が「戻した」か「入らなかった」である THE SYSTEM SHALL 同じ帯に、移行が落ちた戻しでは「更新 <新しい版> は移行が落ちたので、<前の版> に戻しました（<落ちた版>・<理由>）」、待ち受けを開かなかった戻しでは「更新 <新しい版> は待ち受けを開かなかったので、<前の版> に戻しました（<理由>）」、入らなかった回では「更新 <新しい版> は入りませんでした（<理由>）。<前の版> のまま動いています」を出し、次に更新が通って最後の行が「通った」になるまで出し続ける（ほかの行と同時なら行を重ねる）。
THE SYSTEM SHALL 設定の画面の「更新の確認」の節に、同じ「戻した」「入らなかった」の行を出す。
THE SYSTEM SHALL 設定の画面に「更新の確認」の節を置き、状態（下の `state` の画面の語）・入っている版・見つけた最新の版と見つけた日・最後に確かめた日時と、確かめられなかったならその理由を出す。
THE SYSTEM SHALL 帯と節の中身を、サーバが更新係の置き場の結果を読んで返す口（`GET /update-status`）から取り、画面から外の宛先へ要求を出さない。
THE SYSTEM SHALL `GET /update-status` に画面のログインを求め、API の合言葉では答えない。
THE SYSTEM SHALL `GET /update-status` の応答を、`state`・`installed`（サーバの版）・`latest`・`found_at`・`checked_at`・`last_ok_at`・`reason`・`last_update`（状態の置き場の更新の記録の最後の行。欄は `at`・`result`（`applied`・`rolled_back`・`not_applied`）・`to_version`・`from_version`・`reason`（`kind`・`failed_version`・`sqlstate`）。記録が無ければ `null`）の欄で返し、`state` を次の 8 つのどれかにする（画面の語との対応）:
`off`（切ってある）・`not_running`（動いていない。更新係の置き場が無い）・`pending`（まだ確かめていない。一度も確かめられておらず、確認を入れてから 7 日たたない）・`latest`（新しい版なし）・`available`（新しい版あり）・`stale`（7 日確かめられていない）・`available_stale`（新しい版あり・7 日確かめられていない）・`unreadable`（結果を読めない）。
THE SYSTEM SHALL `GET /update-status` の応答に `Cache-Control: no-store` を付ける。
IF 更新係の置き場はあるのに結果のファイル（`status.json`）が無い THEN THE SYSTEM SHALL 確認を入れた時から 7 日たつまでは `pending`、たてば `stale` にする。
IF 更新の記録が 1 MB を超える・最後の行が読めない形・版や時刻や決めた理由の形でない値を持つ THEN THE SYSTEM SHALL その中身を画面に出さず、`last_update` を `null` にする。
IF 結果のファイルが 64 KB を超える・読めない形・版や時刻の形でない値を持つ THEN THE SYSTEM SHALL その中身を画面に出さず、`state` を `unreadable` にして、帯は出さず設定の節にだけ「結果を読めない」と出す。
THE SYSTEM SHALL 帯を出したときも、360 px の幅で横に流さず、帯の文字と地のコントラストを 4.5:1 以上にする。

導出元: FR-113（画面に「更新あり」）。深掘り Q7（推奨の形: どの画面でも見出しの上の帯に 1 行・設定の画面に状態）・Q8（推奨: 何も起きない。版番号と見つけた日を出すだけ）・Q9（推奨: 7 日確かめられなければ出す）。聞かない既定 C9・C10。
画面は外部の資源を読まない（`default-src 'self'`）。帯の中身はサーバが返すので、この守りは変わらない。
★ ST58: 帯を押すとサーバの更新の手順を開く（深掘り Q3 の推奨）。戻した・入らなかった更新を帯と設定に出す（FR-120・深掘り Q4 の推奨。帯は次に更新が通るまで出す）。Linux や開発の形のサーバは更新係を持たない（C10）ので、設定に「動いていない」と出て帯は出ない。

#### Scenario: 更新ありはどの画面でも見出しの上に出る

- **GIVEN** 更新係の結果が見つけた最新の版 `0.5.0`（11/10 に見つけた）で、サーバの版が `0.4.0`
- **WHEN** ログインして稼働状況・1 日を見る・マスタ管理・設定の各画面を開く
- **THEN** どの画面でも、見出しより上に「更新あり 0.5.0（11/10 に見つけた）」の帯が 1 つある

#### Scenario: 6 日確かめられていないだけなら帯は出ない

- **GIVEN** 更新の確認が有効で、最後に確かめられたのが 6 日前で、その後は「配布元に届かない」
- **WHEN** ログインして稼働状況の画面を開く
- **THEN** 帯は無い

#### Scenario: 7 日確かめられなければ帯に出る

- **GIVEN** 更新の確認が有効で、最後に確かめられたのが 8 日前（11/03）で、最後に確かめた（届かなかった）のは 1 時間前で、その理由が「配布元に届かない」
- **WHEN** ログインして稼働状況の画面を開く
- **THEN** 帯に「更新を 7 日確かめられていない（最後に確かめた 11/03・配布元に届かない）」が出る

#### Scenario: 更新ありと確かめられていないが同時なら 2 行出る

- **GIVEN** 見つけた最新の版 `0.5.0` を持ち、その後 8 日確かめられていない結果
- **WHEN** 360 px の幅でログインして稼働状況の画面を開く
- **THEN** 帯が 2 行出て、ページは横に流れない（文書の幅が窓の幅を超えない）

#### Scenario: 帯の文字と地のコントラストは 4.5:1 以上

- **GIVEN** 「更新あり」と「7 日確かめられていない」の帯が 2 行出る結果
- **WHEN** 明るい既定と暗い既定の配色で稼働状況の画面を開き、帯の文字の色と地の色を読む
- **THEN** どの帯でも、文字と地のコントラストは 4.5:1 以上である

#### Scenario: 新しい版が無ければ帯は出ない

- **GIVEN** 見つけた最新の版がサーバの版と同じ `0.4.0` で、最後に確かめたのが 1 時間前
- **WHEN** ログインして稼働状況の画面を開く
- **THEN** 帯は無く、見出しの位置は帯の無い画面と同じである

#### Scenario: 確認を切ってあれば帯は出ず、設定に切ってあると出る

- **GIVEN** 切った印が `enabled: false` で、前の結果に見つけた最新の版 `0.5.0` が残っている
- **WHEN** ログインして稼働状況と設定の画面を開く
- **THEN** 帯は無く、設定の「更新の確認」に「切ってある」と出る

#### Scenario: 帯を押しても何も起きない

- **GIVEN** 「更新を 7 日確かめられていない」の帯だけが出ている（新しい版は無い）
- **WHEN** 帯を押す
- **THEN** URL は変わらず、手順は開かず、ブラウザが出した要求は増えない

#### Scenario: 帯を押すと、サーバの更新の手順が開く

- **GIVEN** 「更新あり 0.5.0」の帯が出ている
- **WHEN** 帯を押す
- **THEN** 画面の中に「サーバの更新の手順」が開き、`0.5.0` と 3 段と「移行が落ちたら自動で前の版に戻ります」が出て、手順のリンクの宛先は `https://github.com/rai-256/ashiato/releases/tag/v0.5.0` で、ブラウザが外の宛先へ出した要求は 0 件である

#### Scenario: 開発版の手順のリンクは印 nightly のページを指す

- **GIVEN** 開発版のサーバの「更新あり」の帯が出ている
- **WHEN** 帯を押す
- **THEN** 手順のリンクの宛先は `https://github.com/rai-256/ashiato/releases/tag/nightly` である

#### Scenario: 戻した更新は、帯と設定に出る

- **GIVEN** 最後の行が「戻した」（新しい版 `0.5.0`・前の版 `0.4.0`・落ちた版の名前・SQLSTATE `23505`）の更新の記録
- **WHEN** ログインして稼働状況と設定の画面を開く
- **THEN** 帯に「更新 0.5.0 は移行が落ちたので、0.4.0 に戻しました」と落ちた版の名前と理由の行が出て、設定の「更新の確認」にも同じ行が出る

#### Scenario: 入らなかった更新は、帯と設定に出る

- **GIVEN** 最後の行が「入らなかった」（新しい版 `0.5.0`・前の版 `0.4.0`・種別 `db_ahead`）の更新の記録
- **WHEN** ログインして稼働状況と設定の画面を開く
- **THEN** 帯に「更新 0.5.0 は入りませんでした」と理由と「0.4.0 のまま動いています」の行が出て、設定の「更新の確認」にも同じ行が出る

#### Scenario: 次に更新が通ると、戻した知らせは帯から消える

- **GIVEN** 「戻した」の行の後に「通った」の行がある更新の記録
- **WHEN** ログインして稼働状況の画面を開く
- **THEN** 帯に「戻しました」の行は無い

#### Scenario: 戻した知らせと更新ありと確かめられていないが同時なら 3 行出る

- **GIVEN** 最後の行が「戻した」の更新の記録と、見つけた最新の版 `0.5.0` を持ち、その後 8 日確かめられていない結果
- **WHEN** 360 px の幅でログインして稼働状況の画面を開く
- **THEN** 帯が 3 行出て、ページは横に流れない（文書の幅が窓の幅を超えない）

#### Scenario: 読めない更新の記録は画面に出さない

- **GIVEN** 最後の行の新しい版が `<script>` という文字列の更新の記録
- **WHEN** `GET /update-status` を求める
- **THEN** `last_update` は `null` で、応答に記録の中身は無い

#### Scenario: 1 MB を超える更新の記録は画面に出さない

- **GIVEN** 最後の行は正しいが、全体が 1 MB を超える更新の記録
- **WHEN** `GET /update-status` を求める
- **THEN** `last_update` は `null` である

#### Scenario: 戻した・入らなかったの行を押しても何も起きない

- **GIVEN** 「戻しました」の行と「入りませんでした」の行が帯に出ている（新しい版は無い）
- **WHEN** それぞれの行を押す
- **THEN** URL は変わらず、手順は開かず、ブラウザが出した要求は増えない

#### Scenario: 設定に更新の確認の状態が出る

- **GIVEN** 更新係の結果が見つけた最新の版 `0.5.0`（11/10 に見つけた）・最後に確かめた 11/10 09:12 で、サーバの版が `0.4.0`
- **WHEN** ログインして設定の画面を開く
- **THEN** 「更新の確認」の節に「有効・新しい版あり」・入っている版 `0.4.0`・見つけた最新の版 `0.5.0` と見つけた日・最後に確かめた日時が出る

#### Scenario: 更新係の無いサーバは設定に動いていないと出し、帯を出さない

- **GIVEN** 更新係の置き場が無いサーバ（開発の形）
- **WHEN** ログインして稼働状況と設定の画面を開く
- **THEN** 帯は無く、設定の「更新の確認」に「動いていない」と出る

#### Scenario: 帯を出しても外部への要求は 0 件である

- **GIVEN** 「更新あり 0.5.0」の帯が出る結果
- **WHEN** ログインして稼働状況・1 日を見る・マスタ管理・設定の各画面を開き、ブラウザが出した要求を数える
- **THEN** 画面を配る側と同じ出所以外への要求は 0 件である

#### Scenario: 更新の状態の口はログインが要り、API の合言葉では答えない

- **WHEN** ログインの印なしで、また API の合言葉だけを付けて `GET /update-status` を求める
- **THEN** ログインの印なしは `401`、API の合言葉だけは `403` で、どちらも版も時刻も返さない

#### Scenario: 読めない結果のファイルは画面に出さない

- **GIVEN** 更新係の置き場の結果のファイルが 65 KB ある、または見つけた最新の版が `<script>` という文字列
- **WHEN** `GET /update-status` を求める
- **THEN** 応答に結果のファイルの中身は無く、`state` は `unreadable` である

#### Scenario: 64 KB より小さい正しい結果のファイルは読む

- **GIVEN** 63 KB の、見つけた最新の版 `0.5.0` を持つ正しい結果のファイル（余白で大きくした）と、サーバの版 `0.4.0`
- **WHEN** `GET /update-status` を求める
- **THEN** `state` は `available` で、`latest` は `0.5.0` である

#### Scenario: 結果を読めないときは帯を出さず、設定にだけ出す

- **GIVEN** 読めない形の結果のファイル
- **WHEN** ログインして稼働状況と設定の画面を開く
- **THEN** 帯は無く、設定の「更新の確認」に「結果を読めない」と出る

#### Scenario: まだ確かめていない更新係は、7 日たつまで帯を出さない

- **GIVEN** 更新係の置き場があり、確認を 2 日前に入れ、結果のファイルがまだ無い
- **WHEN** ログインして稼働状況と設定の画面を開き、`GET /update-status` を求める
- **THEN** 帯は無く、設定に「まだ確かめていない」と出て、`state` は `pending` である

#### Scenario: 新しい版なしは設定にだけ出る

- **GIVEN** 見つけた最新の版がサーバの版と同じ `0.4.0` で、最後に確かめたのが 1 時間前
- **WHEN** ログインして設定の画面を開く
- **THEN** 設定の「更新の確認」に「新しい版なし」と最後に確かめた日時が出る

#### Scenario: 更新の状態の口は応答を残させない

- **WHEN** ログインして `GET /update-status` を求める
- **THEN** 応答の `Cache-Control` は `no-store` で、本文は `state`・`installed`・`latest`・`found_at`・`checked_at`・`last_ok_at`・`reason`・`last_update` の欄を持ち、更新の記録があれば `last_update` は `at`・`result`・`to_version`・`from_version`・`reason` の欄を持つ

### Requirement: 携帯と PC の収集アプリの更新の確認は、端末ごとに切れる

THE SYSTEM SHALL 携帯の収集アプリの設定の画面に「新しい版を確かめる」のスイッチ（既定は入）を置き、その値を携帯の中にだけ持つ。
THE SYSTEM SHALL PC の収集アプリに `update-check off` と `update-check on` の口を持たせ、`setup` で設定を保存した後に「新しい版を確かめますか [Y/n]」を聞き（既定は確かめる）、その値を PC の収集アプリの置き場（`%LOCALAPPDATA%\ashiato\collector` の `settings.json`）にだけ持つ。
THE SYSTEM SHALL 更新の確認の値を設定の文字列に入れない（携帯と PC を別々に切れる）。
WHILE その端末の確認が切ってある THE SYSTEM SHALL その端末から配布元へ問い合わせない。

導出元: FR-115（★ 2026-10-25: C-02 の設定の置き場は FR-128 の設定と同じ所）。深掘り Q4（推奨: 端末ごとに切る）。

#### Scenario: 携帯でスイッチを切ると問い合わせが無くなる

- **GIVEN** 送り先を設定した携帯の収集アプリ
- **WHEN** 設定の画面の「新しい版を確かめる」を切り、確かめる時を 2 回迎えさせる
- **THEN** 受け手が受けた問い合わせは 0 件である

#### Scenario: PC で update-check off にすると問い合わせが無くなる

- **GIVEN** 送り先を設定した PC の収集アプリ
- **WHEN** `ashiato-collector-windows.exe update-check off` を走らせ、確かめる時を 2 回迎えさせる
- **THEN** 受け手が受けた問い合わせは 0 件で、`settings.json` に確認を切った値がある

#### Scenario: PC の setup は確かめるかを聞き、既定は確かめる

- **WHEN** `setup` で設定の文字列を貼って保存し、「新しい版を確かめますか [Y/n]」に空の行で答える
- **THEN** `settings.json` に確かめる値があり、次の機会に問い合わせが 1 件出る

#### Scenario: 携帯で切っても PC は確かめる

- **GIVEN** 同じ設定の文字列を貼った携帯と PC の収集アプリ
- **WHEN** 携帯だけで確認を切り、PC の確かめる時を迎えさせる
- **THEN** PC の問い合わせは 1 件出る

### Requirement: 携帯の収集アプリは、新しい版を画面に出し、新しい版ごとに 1 回だけ通知する

WHEN 携帯の収集アプリが自分の版より新しい版を見つける THE SYSTEM SHALL アプリの最初の画面に「更新あり <版>（<月>/<日> に見つけた）」の行を出す。
WHEN 携帯の収集アプリがまだ知らせていない新しい版を見つける THE SYSTEM SHALL 通知のチャンネル `update` に「新しい版 <版> が出ています」を 1 回出し、同じ版では 2 度出さない。
WHEN 本人が更新の通知を押す THE SYSTEM SHALL アプリの最初の画面を開く。
THE SYSTEM SHALL 携帯と PC の「確かめられていない」の行と通知の文を「更新を 7 日確かめられていません（最後に確かめた <月>/<日>・<理由>）」にする（確かめられたことが無ければ「最後に確かめた —」）。
THE SYSTEM SHALL 携帯の更新の通知を既存のサーバ更新の通知と別のチャンネル・通知 ID で出し、後者を置き換えず文を分ける。

導出元: FR-113（★ 2026-11-11、携帯の画面に「更新あり」）。深掘り Q5（画面に出し、新しい版ごとに 1 回だけ通知する）。
携帯のアプリの画面は設定するときにしか開かないので、画面に出すだけでは気づかないことがある。知らせた版の置き場が消えた（入れ直した）ときは、同じ版をもう 1 回知らせるだけで害は無い。

#### Scenario: 携帯は新しい版を最初の画面に出す

- **GIVEN** 見つけた最新の版 `0.5.0`（11/10 に見つけた）を持つ、版 `0.4.0` の携帯の収集アプリ
- **WHEN** アプリの最初の画面を開く
- **THEN** 「更新あり 0.5.0（11/10 に見つけた）」の行が出る

#### Scenario: 携帯は新しい版ごとに 1 回だけ通知する

- **GIVEN** 版 `0.4.0` の携帯の収集アプリ
- **WHEN** `0.5.0` を見つける確かめを 2 回続け、その後 `0.5.1` を見つける
- **THEN** チャンネル `update` の通知は 2 回（`0.5.0` と `0.5.1`）出る

#### Scenario: 携帯の更新の通知を押すと最初の画面が開く

- **WHEN** 「新しい版 0.5.0 が出ています」の通知を押す
- **THEN** アプリの最初の画面が開き、「更新あり 0.5.0」の行が見える

#### Scenario: 携帯の更新の通知は既存のサーバの更新の知らせを置き換えず、文が違う

- **WHEN** 携帯の更新の通知と既存のサーバ更新の通知を出す
- **THEN** チャンネルと通知 ID は別で、更新の通知だけが「新しい版」を含む

### Requirement: PC の収集アプリは、新しい版ごとに 1 回だけ通知する

WHEN PC の収集アプリがまだ知らせていない新しい版を見つける THE SYSTEM SHALL 「新しい版 <版> が出ています」の通知（札 `update`）を 1 回出し、同じ版では 2 度出さない。
THE SYSTEM SHALL 更新の通知の文を、系統の知らせ（送り先が開発版／正式版のサーバ）や送信契約の版の知らせと分ける。

導出元: FR-113（★ 2026-10-25: C-02 は画面が無く、表に出るのは通知だけ）。深掘り Q6（推奨: 新しい版ごとに 1 回）。
見逃すと次の版まで出ない。画面（ブラウザ）にはサーバの「更新あり」が出続ける。

#### Scenario: PC は新しい版ごとに 1 回だけ通知する

- **GIVEN** 版 `0.4.0` の PC の収集アプリ
- **WHEN** `0.5.0` を見つける確かめを 2 回続け（24 時間ずつ時計を進める）、PC の収集アプリを起こし直してからもう 1 回確かめる
- **THEN** 札 `update` の通知は 1 回だけ出る

#### Scenario: PC の更新の通知はほかの知らせと文が違う

- **WHEN** 更新の通知と、系統の知らせと、送信契約の版の知らせの文を読む
- **THEN** 更新の通知の文は「新しい版」を含み、ほかの 2 つの文と同じでない

### Requirement: 7 日確かめられなければ、「更新を確かめられていない」を知らせる

WHILE その部品の更新の確認が有効である IF 最後に確かめられた時（確かめられたことが無ければ確認を入れた時か送り先を設定した時。確認の無い前の版から入れ替えた収集アプリは切り方を示した時）から 7 日が過ぎた THEN THE SYSTEM SHALL 「確かめられていない」の知らせ（画面の帯は「更新を 7 日確かめられていない（…）」、携帯と PC は「更新を 7 日確かめられていません（…）」）を、「更新あり」と同じ所に、最後に確かめられた日と最後の理由を付けて出す: 画面の帯（サーバ）・携帯の最初の画面の行と通知 1 回・PC の通知 1 回。
THE SYSTEM SHALL 携帯と PC の「確かめられていない」の通知を、確かめられない日が続く 1 回の間に 1 度だけ出し、確かめられたら次に続いたときにまた出せるようにする。
IF 最後に確かめられた時刻が今より未来である THEN THE SYSTEM SHALL 7 日が過ぎたとみなす。
IF サーバの更新係の最後に確かめた時刻（成功でも失敗でも）が 48 時間より古い THEN THE SYSTEM SHALL 最後の理由を「更新係が動いていない」にする。
WHILE その部品の確認が切ってある THE SYSTEM SHALL 「確かめられていない」を出さない。
WHILE 入れ替えた収集アプリがまだ切り方を示していない THE SYSTEM SHALL 「確かめられていない」を出さない（示すまで問い合わせないのは本人の決定で、確かめられないのではない。design D26（仮））。

導出元: FR-113（★ 2026-11-11）。深掘り Q9（7 日確かめられなければ出す）。聞かない既定 C5・C9。review/deep.md R4・R7。 入れ替えた収集アプリの起点: 深掘り Q11・design D26（仮）。
確かめられない間は「更新あり」が出ないので、黙っていると「新しい版が無い」のか「確かめられていない」のかが分からない。配った版の中の確かめ方（宛先・読み方）はその版からは直せないので、壊れたことに気づく口がここになる。

#### Scenario: 7 日確かめられなければ PC が 1 回知らせる

- **GIVEN** 最後に確かめられたのが 8 日前で、その後は配布元に届かない PC の収集アプリ
- **WHEN** 確かめる時を 3 回迎える（24 時間ずつ時計を進め、どれも届かない）
- **THEN** 「更新を 7 日確かめられていません」の通知は 1 回だけ出て、最後に確かめた日と「配布元に届かない」を含む

#### Scenario: 確かめられたら、次に続いたときにまた知らせる

- **GIVEN** 「更新を 7 日確かめられていません」を 1 回知らせた PC の収集アプリ
- **WHEN** 1 回確かめられ、その後また 8 日確かめられない
- **THEN** 「更新を 7 日確かめられていません」の通知がもう 1 回出る

#### Scenario: 携帯は 7 日確かめられなければ画面に出し、1 回通知する

- **GIVEN** 送り先を設定してから 8 日、一度も確かめられていない携帯の収集アプリ
- **WHEN** 確かめる時を 2 回迎え、最初の画面を開く
- **THEN** 「更新を 7 日確かめられていません」の通知は 1 回だけ出て、最初の画面に同じ文の行がある

#### Scenario: 6 日確かめられていないだけなら知らせない

- **GIVEN** 最後に確かめられたのが 6 日前で、その後は配布元に届かない PC の収集アプリ
- **WHEN** 確かめる時を迎える（届かない）
- **THEN** 「更新を確かめられていません」の通知は出ない

#### Scenario: 確認を切った部品は確かめられていないと知らせない

- **GIVEN** 確認を切ってから 30 日たった PC の収集アプリ
- **WHEN** 起動し、定期の時を迎える
- **THEN** 「更新を 7 日確かめられていません」の通知は出ない

#### Scenario: 最後に確かめられた時刻が未来なら、7 日が過ぎたとみなす

- **GIVEN** 最後に確かめられた時刻が今より 1 年先に記録され、今の確かめも届かない PC の収集アプリ
- **WHEN** 確かめる時を迎える
- **THEN** 「更新を 7 日確かめられていません」の通知が出る

#### Scenario: 更新係の時刻が古ければ、理由は更新係が動いていない

- **GIVEN** 更新係の結果の最後に確かめた時刻が 49 時間前で、その回は配布元に届かず、最後に確かめられたのが 9 日前で、確認は有効
- **WHEN** `GET /update-status` を求める
- **THEN** 状態は「7 日確かめられていない」で、理由は「更新係が動いていない」である

#### Scenario: 更新係の時刻が 48 時間たたなければ、理由は最後の回のまま

- **GIVEN** 更新係の結果の最後に確かめた時刻が 47 時間前で、その回は配布元に届かず、最後に確かめられたのが 9 日前で、確認は有効
- **WHEN** `GET /update-status` を求める
- **THEN** 状態は「7 日確かめられていない」で、理由は「配布元に届かない」である

#### Scenario: 入れ替えた収集アプリは、示すまでの間を 7 日に数えない

- **GIVEN** 送り先を 30 日前に設定し、更新の確認を持たない前の版から入れ替えた PC の収集アプリで、トーストの出し手が 3 回続けて失敗を返した後に成功を返す
- **WHEN** 起動と定期の時を重ねて切り方のトーストが出て、その後の機会に確かめて配布元に届かない
- **THEN** 札 `update-stale` の通知は出ない

#### Scenario: 入れ替えた携帯は、切り方を画面に出した時に確かめられていないを並べない

- **GIVEN** 送り先を 30 日前に設定し、更新の確認を持たない前の版から入れ替えて通知を出せない携帯の収集アプリ
- **WHEN** 本人がアプリの最初の画面を開く
- **THEN** 最初の画面に「更新の確認: 有効」と切り方の行が出て、「更新を 7 日確かめられていません」の行は無く、その通知も出ない

### Requirement: 携帯の収集アプリは、繋いでいる網を問わずに確かめる

THE SYSTEM SHALL 携帯の収集アプリに、網に繋がっていれば網の種類（Wi-Fi・携帯の回線）を問わずに確かめさせる。
THE SYSTEM SHALL 携帯の収集アプリの 1 回の問い合わせで、圧縮した応答を受ける（`Accept-Encoding: gzip`）。

導出元: 深掘り Q10（推奨: 網を問わない）。review/deep.md R8（1 回の通信量の見込み: 20 件・gzip で 140 KB より小さい）。

#### Scenario: 携帯は携帯の回線でも確かめる

- **GIVEN** Wi-Fi に繋がらず、携帯の回線だけに繋がっている（と通信の部品が答える）携帯の収集アプリ
- **WHEN** 確かめる時を迎える
- **THEN** 問い合わせが 1 件出る

#### Scenario: 携帯は圧縮した応答を受ける

- **WHEN** 携帯の収集アプリが本物の Android の上で 1 回確かめ、受け手が受けた見出しを読む
- **THEN** `Accept-Encoding` の値は `gzip` を含む

### Requirement: インストーラの `repair` の口は、更新係のサービスと置き場に触れない

THE SYSTEM SHALL `repair` の口で、更新係のサービスの登録・開始の種類・状態と、更新係の置き場（切った印・結果・確かめた記録）を変えない。

導出元: FR-112・FR-115。聞かない既定 C7。review/spec.md R10。
`repair` は DB と秘密の食い違いを直す口で、更新係は DB も秘密も持たない。切った確認を `repair` で入れ直さない。

#### Scenario: repair は更新係に触れない

- **GIVEN** `update-check off` で切ったインストールで、設定のファイルを退けた（DB はあるのに秘密が無い）状態
- **WHEN** `repair` の口が組む命令を読み、`repair` を走らせる
- **THEN** 命令に `ashiato-updater` の名前が出ず、走らせた後もサービス `ashiato-updater` の開始の種類は「無効」で、切った印と確かめた記録の指紋は控えと同じである

### Requirement: PR の CI は、組み立ての入力が同じ Windows の配布物を使い回し、インストールの試験は全部走らせる

WHEN コードを触った PR が CI を走らせ、組み立ての鍵が同じ前の組み立ての Windows の配布物（Windows の配布物の job が上げる配布物の全部。今は配る形と試験の形の 2 つ）が CI のキャッシュに残っている THE SYSTEM SHALL Windows の配布物をビルドせずにそれを使い、インストールと更新の試験を走らせる。
THE SYSTEM SHALL Windows の配布物の job が上げる配布物の全部を、保存し、引く（一部だけを使い回さない）。
THE SYSTEM SHALL 組み立ての鍵を、次に名指しするものだけを除いた、追跡している全部のファイルの中身と、走っている CI の定義と、組み立てに使う道具の版（Rust・Node・runner の image）と、更新の試験の古い側を組んだ前の `pgsql.lock`（PR の差分が lock を変えた run だけ。変えていない run では「無い」という印）から作る。除くのは `tools/release/install-check.sh`・`tools/release/update-check-install.sh`・`tools/release/conpty-run.ps1`・`docs/` と `openspec/` の下・名前が `.md` で終わるファイルだけ。ただし `docs/satellite-api/versions.json`（サーバに埋め込む衛星向けの API の版の一覧）は `docs/` の下でも除かない。名指ししていないファイルが 1 つでも変われば、鍵は変わる。
THE SYSTEM SHALL 前の組み立ては鍵が完全に一致したときだけ使い、鍵の一部が一致するだけの組み立ては使わない。
WHEN Windows の配布物をビルドする THE SYSTEM SHALL Rust の依存のビルドを、Rust の版が同じ前のビルドから戻して使う。
WHEN 鍵を出せない THE SYSTEM SHALL 使い回さずにビルドする。
WHEN 幹（`main`）への push が CI を走らせる THE SYSTEM SHALL 使い回さずにビルドする。
THE SYSTEM SHALL 使い回した run でも、インストールと更新の試験の Scenario を全部走らせ、1 つでも走らなければ CI を落とす。

★ 2026-11-22 CH26 で、木の外から来る入力（更新の試験の古い側を組んだ前の lock）を鍵に足した（本人の決定 R2 = C。design D9。第 2 回の深掘りで本人が決めた）。
★ 2026-11-29 ST42 で、組み立てが読む版の一覧 `docs/satellite-api/versions.json` を除くものから外した（review/code.md R6。design D15（仮））。
導出元: CH17（受け皿の依頼 #308。本人の決定: 試験の台本だけが変わった push では、前に作った Windows の配布物を使い回してインストールの試験だけを走らせる。範囲は CI の Windows の配布物とインストールの試験の job だけ）。
深掘り第 1 回 Q1・Q2（本人の答え）で、Requirement「コードを触った PR ごとに、配る形の 3 部品を公開せずに組む」と「配布物は、本体の許諾・依存の許諾の一覧・対応するソースの場所を持つ」の本文を、使い回しを認め、使い回した配布物は組んだ commit を指すように改めた（下の MODIFIED。FR-127 ★ 2026-11-17）。

#### Scenario: 試験の台本と文書だけが違う 2 つの木は、同じ組み立ての鍵になる
- **GIVEN** `tools/release/install-check.sh`・`tools/release/update-check-install.sh`・`tools/release/conpty-run.ps1`・`docs/` の文書だけが違う 2 つの commit と、同じ道具の版
- **WHEN** それぞれの commit で組み立ての鍵を出す
- **THEN** 2 つの鍵は同じ

#### Scenario: 組み立てが読む衛星向けの API の版の一覧は、`docs/` の下でも鍵に入れる
- **GIVEN** `docs/satellite-api/versions.json` だけが違う 2 つの commit と、同じ道具の版。もう 1 組、`docs/satellite-api/v1/openapi.json` と `docs/satellite-api/v1/README.md` だけが違う 2 つの commit と、同じ道具の版
- **WHEN** それぞれの commit で組み立ての鍵を出す
- **THEN** 版の一覧だけが違う組の 2 つの鍵は違い、契約の写しとページだけが違う組の 2 つの鍵は同じ

#### Scenario: 組み立てに入るファイルが 1 つでも違えば、鍵が変わる
- **GIVEN** `crates/server/src/lib.rs`・`migrations/ORDER`・`web/src/App.tsx`・`tools/release/build.sh`・`tools/release/pgsql.lock`・`tools/licenses/` の 1 ファイル・`LICENSE`・`Cargo.toml`・`collector-android/` の 1 ファイル・`Cargo.lock`・`.github/workflows/ci.yml` のどれか 1 つだけが違う 2 つの commit と、同じ道具の版
- **WHEN** それぞれの commit で組み立ての鍵を出す
- **THEN** どの組でも 2 つの鍵は違う

#### Scenario: 名指ししていないファイルが増えれば、鍵が変わる
- **GIVEN** 一方にだけ `tools/release/` の新しい台本が 1 つ足された 2 つの commit と、同じ道具の版
- **WHEN** それぞれの commit で組み立ての鍵を出す
- **THEN** 2 つの鍵は違う

#### Scenario: 道具の版が違えば、鍵が変わる
- **GIVEN** 同じ commit と、Rust の版の文字列だけが違う 2 つの道具の版
- **WHEN** それぞれで組み立ての鍵を出す
- **THEN** 2 つの鍵は違う

#### Scenario: 鍵を出せない木では、鍵を出さずに落ちる
- **GIVEN** git の木でない置き場（親の置き場の git の木も見ない）
- **WHEN** 組み立ての鍵を出す
- **THEN** 手順は 0 でない終了コードで終わり、標準出力に鍵を出さない

#### Scenario: 前の組み立ては、鍵が空でなく完全に一致した PR の run でだけ引く
- **GIVEN** この repo の CI の定義
- **WHEN** Windows の配布物の job の手順を読む
- **THEN** 前の組み立ての配布物を引く手順は、PR の run で鍵が空でないときだけ走り、鍵の完全な一致で引き、前方一致の引き方を持たない

#### Scenario: 引けたときだけ組み立てを飛ばし、今と同じ名前で上げる
- **GIVEN** この repo の CI の定義
- **WHEN** Windows の配布物の job の手順を読む
- **THEN** インストーラの試験と配布物の組み立ての手順は引けなかったときだけ走り、配布物を上げる手順は引けたかどうかに依らず今と同じ成果物の名前で走る

#### Scenario: 組み立てた配布物は、鍵が空でなく組み立てが成功したときだけ保存する
- **GIVEN** この repo の CI の定義
- **WHEN** Windows の配布物の job の手順を読む
- **THEN** 配布物を保存する手順は、引けず・鍵が空でなく・それまでの手順が成功したときだけ走り、引く手順と同じ鍵と置き場を持つ

#### Scenario: 上げる配布物は全部、保存と引きの置き場に入る
- **GIVEN** この repo の CI の定義
- **WHEN** Windows の配布物の job の手順を読む
- **THEN** その job が成果物として上げる置き場は 1 つ残らず、前の組み立てを引く手順と保存する手順の置き場に入っている

#### Scenario: 鍵を出す手順は、道具の版と走っている CI の定義を鍵に入れる
- **GIVEN** この repo の CI の定義
- **WHEN** Windows の配布物の job の鍵を出す手順を読む
- **THEN** その手順は、Rust の版・Node の版・runner の image の名前と版・走っている run の CI の定義を、鍵の台本に渡す

#### Scenario: 鍵を出す手順は、古い側を組んだ前の lock の指紋を鍵に入れる
- **GIVEN** この repo の CI の定義
- **WHEN** 確かめの台本が、Windows の配布物の job の鍵を出す手順を読む
- **THEN** その手順は、前の lock を取る手順が出した前の lock の指紋（取らなかった run では「無い」という印）を、道具の版と一緒に鍵の台本に渡す

#### Scenario: ビルドするときは、Rust の依存のビルドを戻す
- **GIVEN** この repo の CI の定義
- **WHEN** Windows の配布物の job の手順を読む
- **THEN** 引けなかったときだけ、Rust の依存の置き場と組み立ての置き場を、Rust の版と依存の固定の一覧の hash を持つ鍵で戻し、Rust の版が同じ前の鍵からも戻せる

#### Scenario: 使い回した run でも、インストールと更新の Scenario が 1 つ欠ければ CI が落ちる
- **GIVEN** この repo の CI の定義
- **WHEN** Windows のインストールの試験の job の手順を読む
- **THEN** その job は、配る形と試験の形の 2 つの配布物でインストールと更新の試験を走らせ、走った Scenario を台本の `--list` の全部と突き合わせ、欠けがあれば 0 でない終了コードで終わる手順を、使い回したかどうかで分けずに持つ

### Requirement: 携帯の収集アプリは、「更新あり」を押すと新しい版を落として照らし、Android のインストール画面を開く

WHEN 本人が携帯の収集アプリの最初の画面の「更新あり」の行を押す THE SYSTEM SHALL 見つけた最新の版の携帯の APK を落とし、版の一覧の指紋と照らしてから（「収集アプリは、押したときだけ配布物を落とし…」）、Android のインストール画面を開く。
WHEN 本人が携帯の更新の通知を押す THE SYSTEM SHALL 最初の画面を開き、「更新あり」の行を押したときと同じに落とし始める。
THE SYSTEM SHALL 入れ替えるかどうかを本人に任せる（インストール画面で本人が入れるまで、入っている版のまま動き続ける）。
IF アプリに「提供元不明のアプリ」が許されていない THEN THE SYSTEM SHALL 落とす前にその許可の画面を開き、行に「許可した後に、もう一度押してください」と出す。
THE SYSTEM SHALL 落とした APK をアプリの専用の置き場（バックアップと端末の移し替えから外す置き場）に置き、インストール画面を閉じた後か、次にアプリを開いたときに消す。
IF 落とせない・指紋が無い・指紋が合わない THEN THE SYSTEM SHALL インストール画面を開かず、行に「入れられませんでした（<理由>）」を出す。

導出元: FR-114。深掘り Q2（推奨: アプリが落として、Android のインストール画面を開く）。premises P5・P9。
古い版への入れ直しと、別の鍵で署名した APK は Android 自身が断る（P5）。入れる権限（`REQUEST_INSTALL_PACKAGES`）は、本人が許すまで何も入れられない。

#### Scenario: 携帯の更新ありの行を押すと、指紋の合う APK でインストール画面が開く

- **GIVEN** 「提供元不明のアプリ」が許された、版 `0.4.0` の携帯の収集アプリと、`0.5.0` の APK とその指紋を返す手元の受け手（試験の配布元）
- **WHEN** 最初の画面の「更新あり 0.5.0」の行を押す
- **THEN** 落とした APK の SHA-256 は受け手の指紋と同じで、その APK を入れる Android のインストール画面が開く

#### Scenario: 携帯の更新の通知を押すと、落とし始める

- **GIVEN** 「提供元不明のアプリ」が許された、版 `0.4.0` の携帯の収集アプリ
- **WHEN** 「新しい版 0.5.0 が出ています」の通知を押す
- **THEN** 最初の画面が開き、受け手への APK の要求が 1 回出る

#### Scenario: 携帯は指紋の合わない APK でインストール画面を開かない

- **GIVEN** 版の一覧の指紋と中身の違う APK を返す受け手
- **WHEN** 「更新あり 0.5.0」の行を押す
- **THEN** インストール画面は開かず、行に「入れられませんでした」が出て、落とした APK は置き場に残らない

#### Scenario: 携帯は提供元不明のアプリが許されていなければ、許可の画面を開く

- **GIVEN** 「提供元不明のアプリ」が許されていない携帯の収集アプリ
- **WHEN** 「更新あり 0.5.0」の行を押す
- **THEN** 「提供元不明のアプリ」の許可の画面が開き、受け手への APK の要求は 0 件で、行に「許可した後に、もう一度押してください」が出る

#### Scenario: 携帯でインストール画面を取り消すと、入っている版のまま動き続ける

- **GIVEN** インストール画面が開いている、版 `0.4.0` の携帯の収集アプリ
- **WHEN** インストール画面を取り消す
- **THEN** アプリの版は `0.4.0` のままで、収集のサービスは動き続け、落とした APK は置き場に残らない

#### Scenario: 携帯は入れ終えた後に APK を置き場に残さない

- **WHEN** インストール画面で入れ終え、新しい版のアプリを開く
- **THEN** 落とした APK の置き場は空である

### Requirement: 携帯の収集アプリは、更新で入れ替わった後、開かなくても収集を再開する

WHEN 携帯の収集アプリが更新で入れ替わり、送り先が設定してある THE SYSTEM SHALL 本人がアプリを開かなくても、収集のサービスを起こして収集を再開する。
THE SYSTEM SHALL 更新の後に裏から起こすとき、裏の位置の権限が許されていれば位置の種別で起こし、許されていなければ（位置の権限そのものが無い端末を含む）位置を除いた種別で起こして、位置以外のソース（アプリ利用・生存信号）を取り続ける。
IF 位置の権限は許されているが裏の位置の権限が許されておらず、更新の後に位置を除いた種別で起こしたサービスが動いている THEN THE SYSTEM SHALL 位置のソースを取得条件の欠けたソースとして扱って位置を取らず、生存信号には位置のソースを「取得できない状態」として、満たされていないもの「権限」（裏の位置の権限）を載せる。
IF 位置の権限は許されているが裏の位置の権限が許されておらず、更新の後に位置を除いた種別で起こした THEN THE SYSTEM SHALL 「更新の後、位置の収集が止まっています。開いてください」の通知を 1 回出す（通知の権限が無い端末では出ず、位置は開くまで止まる）。
WHEN 更新の後に位置を除いた種別で起こした収集のサービスを、本人がアプリを開いて起こし直す THE SYSTEM SHALL 位置の権限が許されていれば、位置の種別に上げ直して位置の収集を再開し、「位置の収集が止まっています」の通知を消す。
THE SYSTEM SHALL 送り先が設定されていない端末では、更新の後に収集のサービスを起こさない。

導出元: FR-114（更新を入れる）。申し送り st51-update-history R10（更新の後に自分で起き直さない）。深掘り（ST58）Q8（推奨: 位置を除いた種別で起こして、位置以外を取り続ける。位置は開くまで止まる）。深掘り（ST06）Q7（欠けたソースだけを止め、他は取り続ける）。design D10。review/deep.md R11。premises P6・P7（確かさ 2。計測テストで 4 に上げる）。
更新を入れたのに収集が止まったままだと、開くまで記録も生存信号も無く、取らなかった期間の記録は後から作れない。裏の位置の権限は「あるとよい」権限で、断っても収集は始まる。

#### Scenario: 携帯は更新の後、開かなくても収集を再開する

- **GIVEN** 送り先が設定され、裏の位置の権限が許された携帯の収集アプリ（エミュレータ）
- **WHEN** 同じ鍵で署名した新しい版の APK を `adb install -r` で入れ、アプリを開かずに 30 秒待つ
- **THEN** 収集のサービスが位置の種別で動いていて、新しい版の生存信号が未送信に積まれる

#### Scenario: 携帯は裏の位置の権限が無くても、更新の後に位置以外の収集を再開し、開くよう通知する

- **GIVEN** 送り先が設定され、位置の権限は許されているが裏の位置の権限が許されていない携帯の収集アプリ（エミュレータ）
- **WHEN** 同じ鍵で署名した新しい版の APK を `adb install -r` で入れ、アプリを開かずに 30 秒待つ
- **THEN** 収集のサービスが位置を除いた種別で動いていて、新しい版の生存信号が未送信に積まれ、その生存信号は位置のソースを取得できない状態として、満たされていないもの「権限」を持つ
- **AND** 「更新の後、位置の収集が止まっています。開いてください」の通知が 1 回出る

#### Scenario: 位置の権限が無い携帯は、更新の後に位置以外の収集を再開し、通知を出さない

- **GIVEN** 送り先が設定され、位置の権限が許されていない（アプリ利用だけを取る）携帯の収集アプリ（エミュレータ）
- **WHEN** 同じ鍵で署名した新しい版の APK を `adb install -r` で入れ、アプリを開かずに 30 秒待つ
- **THEN** 収集のサービスが位置を除いた種別で動いていて、新しい版の生存信号が未送信に積まれ、「開いてください」の通知は出ていない

#### Scenario: 通知の権限が無い携帯も、更新の後に位置以外の収集を再開する

- **GIVEN** 送り先が設定され、位置の権限は許されているが裏の位置の権限と通知の権限が許されていない携帯の収集アプリ（エミュレータ）
- **WHEN** 同じ鍵で署名した新しい版の APK を `adb install -r` で入れ、アプリを開かずに 30 秒待つ
- **THEN** 収集のサービスが位置を除いた種別で動いていて、新しい版の生存信号が未送信に積まれる

#### Scenario: 更新の後に位置を除いた種別で動いていても、開くと位置の収集を再開する

- **GIVEN** 更新の後に位置を除いた種別で動いている、位置の権限が許された携帯の収集アプリ（エミュレータ）
- **WHEN** 本人がアプリを開き、端末に位置が届く
- **THEN** 収集のサービスは同じプロセスのまま位置を除いた種別から位置の種別に上がり、位置の記録が未送信に積まれ、「位置の収集が止まっています」の通知は出ていない

#### Scenario: 送り先の無い携帯は、更新の後に収集を起こさない

- **GIVEN** 送り先が設定されていない携帯の収集アプリ
- **WHEN** 新しい版の APK を `adb install -r` で入れる
- **THEN** 収集のサービスは動いていない

### Requirement: PC の収集アプリは、本人が確かめてから自分を新しい版に入れ替え、動き出さなければ前の版に戻す

WHEN 本人が PC の収集アプリの「新しい版」の通知を押す、または `update` の口を使う THE SYSTEM SHALL 窓を開き、入っている版と見つけた最新の版を示して「入れ替えますか [y/N]」と聞く。
WHEN 本人が `y` と答える THE SYSTEM SHALL 配布物を落として指紋を照らし（「収集アプリは、押したときだけ配布物を落とし…」）、前の版の実行ファイルを残したまま、新しい版に入れ替えて起こす。
THE SYSTEM SHALL 入れ替えの間に、前の版と新しい版が同時に収集しない。
THE SYSTEM SHALL 入れ替えた新しい版を、窓を閉じても止まらない形で起こす。
THE SYSTEM SHALL 新しい版に、動き出したと書く前に手元の置き場（未送信・設定・確かめた記録）の形を変えさせない（前の版に戻しても、前の版が未送信を読める）。
THE SYSTEM SHALL 新しい版が動き出した（新しい版が 1 分以内に動き出したことを置き場に書いた）ことを確かめてから、自動起動の台本を新しい版に向ける。
IF 新しい版が 1 分以内に動き出さない THEN THE SYSTEM SHALL 前の版に戻して起こし直し、自動起動の台本を前の版に向けたままにし、「新しい版 <版> が動き出さなかったので、<前の版> に戻しました」を通知する。
IF 本人が `y` 以外で答える、または見つけた最新の版が入っている版より新しくない THEN THE SYSTEM SHALL 何も替えない（後者は窓に「入っている版が最新です」と出す）。
THE SYSTEM SHALL 入れ替えの前に積んだ未送信を消さず、入れ替えた後の版が続きから送る。
THE SYSTEM SHALL 新しい版を起こす子のプロセスを、時刻サーバの検査（`tools/check-no-time-server.sh`）が許す決まった 1 つの形だけにする。

導出元: FR-114（Windows で入れる操作を開き、入れるのは本人）。深掘り Q1（推奨: 収集アプリが自分で落として入れ替える）。FR-114 ★ 2026-10-25（時刻サーバの検査の許可の形）。申し送り ST52 D5・R14（PC の後戻り。自動の戻しは「新しい版の後に前の版を動かす」場面で、未送信は行ごとの送信契約の版で守る）・defaults.md C7。premises P15・P16・P23・P24（design D12（仮）。動いている実行ファイルの名前は変えないので P4 に依らない）。
入れ替えている数秒と、新しい版が動き出さなかったときに前の版へ戻るまでの間は、窓・入力・アドレスバーの記録が取れない（Q1 の不可逆）。未送信は行ごとに焼いた送信契約の版で送るので、古い版へ戻しても古い形で送らない（`contract.rs`・`outbox.rs`）。

#### Scenario: PC は新しい版の通知を押すと、入れ替えの窓を開く

- **GIVEN** 見つけた最新の版 `0.5.0` を持つ、版 `0.4.0` の PC の収集アプリ
- **WHEN** 「新しい版 0.5.0 が出ています」の通知を押す
- **THEN** 窓が開き、`0.4.0` と `0.5.0` と「入れ替えますか [y/N]」が出る

#### Scenario: PC は y で新しい版に入れ替え、前の版の実行ファイルを残す

- **GIVEN** 版 `0.4.0` の PC の収集アプリと、`0.5.0` の配布物とその指紋を返す手元の受け手（試験の配布元）
- **WHEN** `update` の口で `y` と答える
- **THEN** 1 分以内に版 `0.5.0` の収集アプリが動いていて、版 `0.4.0` の実行ファイルは元の場所に残り、`0.4.0` の収集アプリは動いていない

#### Scenario: PC は新しい版が動き出してから、自動起動の台本を新しい版に向ける

- **GIVEN** 新しい版が動き出す前に止める差し込み（試験の組み立て）
- **WHEN** `update` の口で `y` と答え、新しい版の起動を待つ間に自動起動の台本を読む
- **THEN** 台本は前の版の実行ファイルを指していて、新しい版が動き出したことを書いた後に読むと新しい版を指す

#### Scenario: PC は新しい版が 1 分以内に動き出さなければ、前の版に戻して起こし直す

- **GIVEN** 起きてすぐに落ちる新しい版の配布物（試験の配布元）
- **WHEN** `update` の口で `y` と答え、1 分待つ
- **THEN** 版 `0.4.0` の収集アプリが動いていて、自動起動の台本は `0.4.0` を指し、「新しい版 0.5.0 が動き出さなかったので、0.4.0 に戻しました」の通知が 1 回出る

#### Scenario: PC は y 以外の答えでは何も替えない

- **WHEN** `update` の口で空の答え（Enter だけ）と `n` を返す
- **THEN** 受け手への配布物の要求は 0 件で、実行ファイルと自動起動の台本は答える前と同じ

#### Scenario: PC は入っている版より新しくない版を入れない

- **GIVEN** 見つけた最新の版が `0.4.0` の、版 `0.4.0` の PC の収集アプリ
- **WHEN** `update` の口を使う
- **THEN** 窓に「入っている版が最新です」が出て、受け手への配布物の要求は 0 件である

#### Scenario: PC は入れ替えの前に積んだ未送信を、入れ替えた後に送る

- **GIVEN** 送り先のサーバが止まっていて、未送信が 3 件ある版 `0.4.0` の PC の収集アプリ
- **WHEN** `0.5.0` に入れ替えた後にサーバを起こす
- **THEN** 3 件はどれもサーバに入り、未送信は空になる

#### Scenario: PC は前の版に戻しても、新しい版が積んだ未送信を消さない

- **GIVEN** 新しい版が動き出す前に、送信契約の版を 1 つ上げた形の行を 1 件積んで止まる差し込み（試験の組み立て）と、前の版が積んだ未送信 2 件
- **WHEN** 新しい版が 1 分以内に動き出さずに前の版へ戻った後、サーバを起こす
- **THEN** 前の版が積んだ 2 件はサーバに入り、新しい版の行は未送信に残り、前の版は自分の知らない送信契約の版の行を送らない

#### Scenario: PC は入れ替えの間、前の版と新しい版が同時に記録を積まない

- **WHEN** `update` の口で `y` と答え、入れ替えの前後 2 分の収集アプリのプロセスと、受け手が受けた記録を読む
- **THEN** 収集アプリのプロセスが同時に 2 つ動いた時は無く、受け手が受けた記録に、2 つの版が同じ時刻に積んだ行は無い

#### Scenario: PC は窓を閉じた後も、入れ替えた新しい版が動き続ける

- **WHEN** `update` の口で `y` と答え、入れ替えが済んだ後に窓を閉じ、1 分待つ
- **THEN** 版 `0.5.0` の収集アプリが動いている

#### Scenario: PC は指紋の合わない配布物で入れ替えない

- **GIVEN** 版の一覧の指紋と中身の違う配布物を返す受け手
- **WHEN** `update` の口で `y` と答える
- **THEN** 窓に「入れられませんでした」が出て、実行ファイルと自動起動の台本は答える前と同じで、版 `0.4.0` の収集アプリが動いている

#### Scenario: 時刻サーバの検査は、入れ替えた新しい版を起こす形を許し、ほかの子のプロセスを許さない

- **WHEN** `tools/check-no-time-server.sh` と `tools/check-no-time-server.sh --self-test` を走らせる
- **THEN** どちらも rc=0 で、自己検査は入れ替えた新しい版を起こす決まった形を通し、名前を引数に取る形と `w32tm /resync` を落とす

### Requirement: 収集アプリは、押したときだけ配布物を落とし、版の一覧の指紋と照らす

WHEN 本人が更新を入れる操作をする（携帯の行・PC の `y`）THE SYSTEM SHALL そのときだけ、版の一覧を更新の確認と同じ決まった形（「更新を確かめる問い合わせは、版の一覧を取る決まった形だけを配布元へ送る」）で取り直し、自分の部品の配布物の場所と指紋（`digest`）を読む。
THE SYSTEM SHALL 配布物を `https://github.com/rai-256/ashiato/releases/download/` の下からだけ落とし、転送（3xx）は `https://release-assets.githubusercontent.com/` へのものだけを追い、ほかの宛先・ほかの道への転送は「落とせない」として扱う。
THE SYSTEM SHALL 配布物を落とす要求を、方法 `GET`・本文なしにし、見出しを更新の確認と同じ 5 つの名前の内側にし、自分の版番号・端末の機種・OS の版・端末や利用者の識別子・資格情報・記録を入れない。
THE SYSTEM SHALL 落とした配布物の SHA-256 が、版の一覧の答えの指紋（`sha256:<64 桁の 16 進>`）と同じときだけ入れ、指紋の無い配布物は入れない。
THE SYSTEM SHALL 押す前に配布物を落とさない。
THE SYSTEM SHALL 押したときの取り直しを、24 時間ごとの確かめの数えと確かめた記録に入れない。
THE SYSTEM SHALL 宛先の差し替えを、更新の確認と同じく試験の組み立てだけで読む（配る組み立ては差し替えを持たない）。

導出元: FR-114・FR-116（記録を外へ出さない）。深掘り Q1・Q2（どの道でも指紋と照らしてから入れる）。defaults.md C9。premises P2・P3。
配布物を落とすと、どの版を落としたかと元の IP と時刻が配布元に見える。押したときだけに限り、中身は配布物の取得だけにする（ST57 の確かめと同じ扱い）。

#### Scenario: 押す前は配布物を落とさない

- **GIVEN** 「更新あり 0.5.0」を出している、携帯と PC の収集アプリ
- **WHEN** 24 時間ずつ時計を進めて確かめを 2 回迎える
- **THEN** 受け手への要求は版の一覧の取得だけで、配布物の要求は 0 件である

#### Scenario: 配布物は決まった 2 つの宛先からだけ落とす

- **GIVEN** 配布物の要求に、決まった宛先の外（試験の別の受け手）への転送を返す受け手
- **WHEN** 携帯と PC の収集アプリで更新を入れる操作をする
- **THEN** 別の受け手への要求は 0 件で、どちらも「落とせない」を理由に入れない

#### Scenario: 指紋の無い配布物は入れない

- **GIVEN** 版の一覧の答えの配布物に `digest` が無い受け手
- **WHEN** 携帯と PC の収集アプリで更新を入れる操作をする
- **THEN** どちらも入れず、PC の実行ファイルは前と同じで、携帯のインストール画面は開かない

#### Scenario: 落とす要求は自分の版も端末の情報も持たない

- **WHEN** 携帯と PC の収集アプリで更新を入れる操作をし、受け手が受けた要求を読む
- **THEN** どの要求も方法 `GET`・本文なしで、見出しは 5 つの名前の内側にあり、道と見出しのどこにも収集アプリの版番号・端末の機種・識別子が無い

#### Scenario: 押したときの取り直しは、確かめの数えを動かさない

- **GIVEN** 最後に確かめてから 2 時間の PC の収集アプリ
- **WHEN** 更新を入れる操作をし、確かめた記録と最後に確かめた時刻を読む
- **THEN** 確かめた記録の行の数と最後に確かめた時刻は、操作の前と同じである

### Requirement: サーバのインストーラは、入っている版と違う版で走らせると、サーバを止めてから更新の手順を進める

WHEN サーバのインストーラが、プログラムの置き場に自分と違う版のサーバがあるインストールの上で走る THE SYSTEM SHALL 管理者の確認を 1 回出し、次の順で更新する:
(1) 「更新の途中」の印を書く（前の版・新しい版・この回の退避の置き場・進んだ段）、(2) サーバと更新係のサービスを止め、サーバのサービスの開始の種類を「無効」にする、(3) プログラムの置き場を前の版の退け先（`<プログラムの置き場>\previous`）へ退ける、
(4) 新しい版の配布物で置き換える、(5) 新しい版の `ashiato-server migrate` で、この回のための空の置き場に退避を取ってから移行を当てる、(6) 新しい版のサーバを起こす、
(7) サーバが待ち受けを開いたら、まず「待ち受けを確かめた」を印に書いてから、サーバのサービスの開始の種類を「自動」に戻し、「アプリと機能」の版を新しい版にし、更新係を（切ってなければ）起こし、印を消す。
THE SYSTEM SHALL 移行の前の退避を取る前に、サーバのサービスを止めておく（退避の後に前の版が受け取った記録を、戻しが捨てない）。
THE SYSTEM SHALL 更新の手順で、DB の秘密・設定（`server.json`・`owner.json`）・画面の合言葉・更新係の置き場を書き換えない（新しい版が要る鍵を足すことと、集計だけを読む役割 `ashiato_status` の合言葉を作り直すことだけを許す）。
WHEN 入っている版と自分の版が同じ THE SYSTEM SHALL 更新の手順に入らず、走らせ直し（「インストールを走らせ直すと…」）として振る舞う。
THE SYSTEM SHALL 「更新の途中」の印と更新の記録を、状態の置き場の中の、管理者と SYSTEM だけが書ける置き場（`<状態の置き場>\update`）に置く（サーバと DB のサービスのアカウントは読めるが書けない）。
THE SYSTEM SHALL 開発版のインストーラには開発版の置き場だけを、それ以外のインストーラには正式版の置き場だけを更新させる。
THE SYSTEM SHALL この更新の手順を Windows のサーバにだけ持たせる（Linux のサーバの更新と戻しは、Linux の入れ方を持つ Story が扱う）。

導出元: FR-114（S-01 の更新の手順。手動で始める）・FR-119。申し送り st48 R21（新しい版の migrate の前に古いサーバを止める）・ST55 D14（配置の正本・正式版と開発版を混同しない）。defaults.md C1・C6・C8（design D1・D6・D8）。premises P10・P11・P14・P19。review/deep.md R2・R10。
今のインストーラは、別の版のファイルがあれば何も替えずに止まる（P10）。前の版を退けておかないと、FR-119 の「前の版の S-01 で起動し直す」ができない（P11）。
★ ST61: CI の更新の試験の組み立ての版を、本物の番号と重ならない 0.0.x に直した（`0.4.0`→`0.0.2`・`0.5.0`→`0.0.3`・`0.4.1`→`0.0.4`・`0.6.0`→`0.0.5`、開発版も同じ。deep.md Q4・D6）。CI の配る zip で走らせる Scenario だけを直し、試験の配布元や純粋な関数に渡す例の値は変えていない。

#### Scenario: 新しい版のインストーラで走らせると、移行を当てて新しい版のサーバが起きる

- **GIVEN** 版 `0.0.2` のサーバを入れ、記録の件数を控えたインストール
- **WHEN** 版 `0.0.3` の配る zip のインストーラを走らせる
- **THEN** rc=0 で、`/healthz` は 200 で答え、サーバの版は `0.0.3`、記録の件数は控えと同じで、前の版の退け先に `0.0.2` のサーバがあり、サービス `ashiato-server` の開始の種類は「自動」、更新の途中の印は無い

#### Scenario: 更新の移行の間、サーバは待ち受けない

- **GIVEN** 版 `0.0.2` のサーバを入れたインストールと、移行の段で止まって待つ差し込み（試験の組み立て）を持つ版 `0.0.3` のインストーラ
- **WHEN** インストーラを走らせ、移行の段で待っている間に、サーバの番号へ繋ぐ
- **THEN** 繋がらず、サービス `ashiato-server` は実行中でなく、開始の種類は「無効」である

#### Scenario: 更新しても、秘密と設定と画面の合言葉は変わらない

- **GIVEN** 版 `0.0.2` のインストールの設定のファイル（`server.json`・`owner.json`）の指紋を控えた
- **WHEN** 版 `0.0.3` のインストーラで更新する
- **THEN** 2 つの設定のファイルの指紋は控えと同じで、更新の前の画面の合言葉でログインできる

#### Scenario: 同じ版で走らせ直すと、更新の手順に入らない

- **WHEN** 入っている版と同じ版のインストーラを走らせる
- **THEN** 前の版の退け先は作られず、移行の前の退避の置き場の中身は走らせる前と同じである

#### Scenario: サーバのアカウントは、更新の途中の印を書けない

- **WHEN** 更新の印の置き場の ACL を読む
- **THEN** 書ける主体は Administrators と SYSTEM だけで、サーバと DB のサービスのアカウントは読むことだけができる

#### Scenario: 開発版のインストーラは、正式版のインストールを更新しない

- **GIVEN** 正式版の `0.0.2` だけを入れた PC
- **WHEN** 開発版のインストーラを走らせる
- **THEN** 正式版のプログラムの置き場と DB と記録の件数は走らせる前と同じである

#### Scenario: 正式版のインストーラは、開発版のインストールを更新しない

- **GIVEN** 開発版だけを入れた PC
- **WHEN** 正式版のインストーラを走らせる
- **THEN** 開発版のプログラムの置き場と DB と記録の件数は走らせる前と同じである

### Requirement: 更新の移行が落ち、この回の退避があれば、退避から DB を戻して前の版で起こし直す

IF 更新の手順の新しい版の `migrate` が終了コード 0・2・3・4 以外（移行の失敗の 1、落ちた・止められた）で終わり、この回のために渡した空の置き場に、取り終えた退避（退避を取り終えたときにだけ付く名前のファイル）がある THEN THE SYSTEM SHALL 退避を別の名前の DB に入れ、入り終えてから元の DB と名前を入れ替え、プログラムの置き場を前の版に戻し、前の版のサーバで起こし直す。
THE SYSTEM SHALL 戻すものを、DB・プログラムの置き場（サーバ・更新係・同梱の PostgreSQL）・「アプリと機能」の版にし、設定と更新係の置き場は戻さない。
THE SYSTEM SHALL 落ちた DB を、元の DB と入れ替えた後に `ashiato_failed_<時刻>` の名前で退け、前の版のサーバが待ち受けを開いたら直ちに消す。前の版が待ち受けを開かなければ残し、次に更新が通ったときに消す。
THE SYSTEM SHALL 戻しを、DB の管理者でない表の所有者の役割で行う。
THE SYSTEM SHALL 戻した後の前の版のサーバに、更新の前と同じ記録・同じ版の記録・同じ役割の検査で起きさせる。
THE SYSTEM SHALL 戻した後、更新の確認を切っていなければ、前の版の更新係のサービスを起こす。

導出元: FR-119。深掘り（ST58）Q5・Q10（落ちた DB は前の版が待ち受けを開いたら直ちに消す。本人が消した記録を、本人に見えない写しに残さない。確認バッチ 20261118-0905 で入っていないと分かり直した）。申し送り st48 R21・st54 D3（終了コード 3・4 の回は退避が無いので戻さない）。終了コード 1 に加えて、落ちた・止められた回（0〜4 以外）も、この回の取り終えた退避がある限り戻す —— 退避は回ごとの空の置き場に取り終えたときだけ `.dump` の名前になるので、前の回の退避や書きかけを戻すことは無く、戻さないと前の版も「DB が新しい」で起きない（review/spec.md R4）。defaults.md C2・C3・C6（design D2・D3・D6）。premises P12・P13・P18・P20。review/deep.md R1。
途中の版で落ちると、それより前の版は当たったまま残る（P13）。前の版のサーバは「DB が新しい」で起きないので、戻さないとどちらの版も動かない。別の名前の DB に入れてから入れ替えるので、戻しの途中で止まっても元の DB は壊れない。
★ ST61: CI の更新の試験の組み立ての版を、本物の番号と重ならない 0.0.x に直した（`0.4.0`→`0.0.2`・`0.5.0`→`0.0.3`・`0.4.1`→`0.0.4`・`0.6.0`→`0.0.5`、開発版も同じ。deep.md Q4・D6）。CI の配る zip で走らせる Scenario だけを直し、試験の配布元や純粋な関数に渡す例の値は変えていない。

#### Scenario: 更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる

- **GIVEN** 版 `0.0.2` のサーバを入れ、記録の件数と版の記録を控えたインストールと、必ず落ちる移行を末尾に足した版 `0.0.3` のインストーラ（試験の組み立て）
- **WHEN** インストーラを走らせる
- **THEN** rc≠0 で、`/healthz` は 200 で答え、サーバの版は `0.0.2`、記録の件数と版の記録は控えと同じで、`ashiato_failed_` で始まる名前の DB は走らせる前より増えていない

#### Scenario: 戻した後、更新の間に溜まった未送信が入る

- **GIVEN** 移行が落ちて前の版に戻したインストール
- **WHEN** 収集アプリの資格情報で記録を 1 件送る
- **THEN** 送った記録はサーバに入り、DB の記録の件数が 1 増える

#### Scenario: 戻した後の「アプリと機能」の版とプログラムの置き場は前の版

- **WHEN** 移行が落ちて前の版に戻したインストールの「アプリと機能」の版と、プログラムの置き場のサーバ・更新係の版を読む
- **THEN** どれも `0.0.2` で、プログラムの置き場の中身の指紋は、更新の前に控えた指紋と同じである

#### Scenario: 戻しは DB の管理者の役割を使わない

- **WHEN** 移行が落ちて戻したときに、インストーラが起こした命令の記録（試験の組み立て）を読む
- **THEN** DB へ繋いだ命令の役割はどれも `ashiato_owner` で、DB の管理者の役割 `ashiato` で繋いだ命令は無い

#### Scenario: 戻した後、切っていない更新係は動いている

- **WHEN** 更新の確認を切っていないインストールで、移行が落ちて前の版に戻した後に、サービス `ashiato-updater` を読む
- **THEN** 実行中で、開始の種類は「自動」で、その実行ファイルの版は前の版である

### Requirement: この回の退避が無いとき・移行の失敗でない終わり方では、DB を戻さずに前の版で起こし直す

IF 新しい版の `migrate` が終了コード 2（DB の接続先が手元でない）・3（DB に知らない版がある・版の記録を読めない）・4（系統が違う）で終わる、または 0 以外で終わってもこの回の置き場に取り終えた退避が無い THEN THE SYSTEM SHALL DB を戻さず、プログラムの置き場を前の版に戻し、前の版のサーバで起こし直す。
THE SYSTEM SHALL この回に取ったと特定できない退避（前の回の退避・いちばん新しい名前のファイル）と、取り終えていない退避（書きかけ）を、戻しに使わない。

導出元: FR-119。申し送り st48 R21（終了コード 3 の回は退避が無い）・st54 D3（終了コード 4 も）・ST55 D14。defaults.md C2（design D2）。premises P18。review/deep.md R1・R4。
`rc≠0` を一律に移行の失敗と扱って、いちばん新しい退避を戻すと、前の回の退避（それ以後の記録を含まない）を戻しうる。時計が戻ったときと 2 回目の試みでも同じ。
★ ST61: CI の更新の試験の組み立ての版を、本物の番号と重ならない 0.0.x に直した（`0.4.0`→`0.0.2`・`0.5.0`→`0.0.3`・`0.4.1`→`0.0.4`・`0.6.0`→`0.0.5`、開発版も同じ。deep.md Q4・D6）。CI の配る zip で走らせる Scenario だけを直し、試験の配布元や純粋な関数に渡す例の値は変えていない。

#### Scenario: DB に新しい版の知らない版があると、戻さずに前の版のまま起きる

- **GIVEN** 版 `0.0.5` が知らない版を当てた DB の上の、版 `0.0.4` のインストール（試験の組み立てで版の記録に版を足した）
- **WHEN** 版 `0.0.5` のインストーラを走らせる
- **THEN** rc≠0 で、`ashiato_failed_` で始まる DB も戻しの DB も無く、記録の件数は走らせる前と同じで、版 `0.0.4` のサーバが `/healthz` に 200 で答える

#### Scenario: 系統が違う DB には、戻さずに前の版のまま起きる

- **GIVEN** 系統の違う DB の上のインストール（試験の組み立ての差し込み）
- **WHEN** 新しい版のインストーラを走らせる
- **THEN** rc≠0 で、DB は戻されず、前の版のサーバが `/healthz` に 200 で答える

#### Scenario: 退避の前に落ちた回は、前の回の退避を戻さない

- **GIVEN** 移行の前の退避の置き場に前の回の退避があるインストールと、退避を取る前に終了コード 1 で落ちる差し込み（試験の組み立て）
- **WHEN** 新しい版のインストーラを走らせる
- **THEN** rc≠0 で、DB は戻されず（`ashiato_failed_` で始まる DB が無い）、記録の件数は走らせる前と同じで、前の版のサーバが起きる

#### Scenario: 書きかけの退避は戻さない

- **GIVEN** 退避を書いている途中で `migrate` を止める差し込み（試験の組み立て）
- **WHEN** 新しい版のインストーラを走らせる
- **THEN** rc≠0 で、DB は戻されず（`ashiato_failed_` で始まる DB が無い）、記録の件数は走らせる前と同じで、前の版のサーバが起きる

### Requirement: 新しい版のサーバが待ち受けを開く前に落ちたら戻し、開いた後は戻さない

IF 移行が通った後、新しい版のサーバが 180 秒以内に待ち受けを開かない THEN THE SYSTEM SHALL 移行が落ちたときと同じに、この回の退避から DB を戻し、プログラムの置き場を前の版に戻し、前の版のサーバで起こし直す。
WHEN 新しい版のサーバが待ち受けを開いた THE SYSTEM SHALL それ以後に新しい版が落ちても、手順がそこで止まって走らせ直しても、DB を戻さない（受け取った記録を捨てない）。

導出元: FR-119（★ Q5 で「移行は通ったが、新しい版が待ち受けを開く前に落ちた」を含める。record の段で要件へ戻す）。深掘り Q5（推奨: 待ち受けを開いた後は戻さない）。premises P13。review/deep.md R4。
待ち受けを開く前は、新しい版は記録を 1 件も受け取っていないので、戻しても失う記録は無い。開いた後に戻すと、新しい版が受け取って 200 を返した記録（収集アプリは未送信から消している）を捨てる。

#### Scenario: 新しい版のサーバが待ち受けを開かなければ、戻して前の版で起きる

- **GIVEN** 起きてすぐに落ちる新しい版のサーバ（試験の組み立ての差し込み）
- **WHEN** 新しい版のインストーラを走らせる
- **THEN** rc≠0 で、サーバの版は前の版、記録の件数と版の記録は走らせる前と同じで、`/healthz` は 200 で答える

#### Scenario: 待ち受けを開いた後に新しい版が落ちても、DB は戻さない

- **GIVEN** 待ち受けを開いた 5 秒後に落ちる新しい版のサーバ（試験の組み立ての差し込み）
- **WHEN** 新しい版のインストーラを走らせ、終わった後に版の記録を読む
- **THEN** インストーラは rc=0 で終わり、版の記録に新しい版の移行があり、`ashiato_failed_` で始まる DB は無い

### Requirement: 更新や戻しが途中で止まっても、サーバは半端な DB で起きず、走らせ直すと前の版へ戻し終えてからやり直す

THE SYSTEM SHALL 更新の手順の間、サーバのサービスの開始の種類を「無効」にしておき、新しい版の待ち受けを確かめた後か、前の版で起こし直すときにだけ「自動」に戻す。
WHEN 「更新の途中」の印が残ったインストールの上で、ST58 以後のどちらかの版のインストーラを走らせる THE SYSTEM SHALL まず前の版へ戻し終え（この回の移行を始めていて、この回の取り終えた退避があれば DB も戻す）、自分の版が前の版と違えば、更新の手順を初めからやり直す。
IF 印の段が「待ち受けを確かめた」である THEN THE SYSTEM SHALL 走らせ直しでも `rollback` の口でも DB とプログラムの置き場を戻さず、更新の手順の (7) の残りを進めて終える。
IF 戻しそのものが落ちる THEN THE SYSTEM SHALL サーバを止めたまま（開始の種類「無効」）、この回の退避の場所と、戻しをやり直す口（`ashiato-setup.exe rollback`）を示して止まる。
WHEN 本人が `rollback` の口を使う THE SYSTEM SHALL 管理者の確認を 1 回出し、印に従って前の版へ戻し終え、前の版のサーバで起こし直す。
IF 「更新の途中」の印が無い THEN THE SYSTEM SHALL `rollback` の口で何も替えず、「戻すものはありません」を示す。

導出元: FR-119。深掘り Q5（推奨: 更新の間はサーバが自分で起きないようにし、印を見てやり直す）。premises P19（サービスは「自動」で、落ちれば 10 秒後に起こし直す）。review/deep.md R3・R4。
途中で電源が落ちると、PC の起動のときにサーバが半分戻った DB で起き、受け取った記録を続きの戻しが捨てうる（Q5 の不可逆）。開始の種類を「無効」にしておけば、印を見て戻すまで起きない。
★ ST61: CI の更新の試験の組み立ての版を、本物の番号と重ならない 0.0.x に直した（`0.4.0`→`0.0.2`・`0.5.0`→`0.0.3`・`0.4.1`→`0.0.4`・`0.6.0`→`0.0.5`、開発版も同じ。deep.md Q4・D6）。CI の配る zip で走らせる Scenario だけを直し、試験の配布元や純粋な関数に渡す例の値は変えていない。

#### Scenario: 更新の途中で止まると、サービスは自分で起きない

- **GIVEN** 移行の後・新しい版のサーバを起こす前に止まる差し込み（試験の組み立て）
- **WHEN** 新しい版のインストーラを走らせ、止まった後に `sc start ashiato-server` を試みる
- **THEN** サービス `ashiato-server` の開始の種類は「無効」で、開始は断られ、更新の途中の印が残っている

#### Scenario: 移行の後に止まった更新は、走らせ直すと戻してからやり直し、新しい版で起きる

- **GIVEN** 移行の後に止まった更新（前の版 `0.0.2`・新しい版 `0.0.3`）
- **WHEN** 差し込みを外して、版 `0.0.3` のインストーラをもう一度走らせる
- **THEN** rc=0 で、サーバの版は `0.0.3`、記録の件数は更新の前と同じで、更新の途中の印は無い

#### Scenario: 移行の後に止まった更新は、前の版のインストーラで走らせ直すと前の版で起きる

- **GIVEN** 移行の後に止まった更新（前の版 `0.0.2`・新しい版 `0.0.3`。どちらも ST58 以後の組み立て）
- **WHEN** 版 `0.0.2` のインストーラを走らせる
- **THEN** rc=0 で、サーバの版は `0.0.2`、記録の件数と版の記録は更新の前と同じで、開始の種類は「自動」、更新の途中の印は無い

#### Scenario: 待ち受けを開いた後に止まった更新は、走らせ直しても DB を戻さない

- **GIVEN** 新しい版の待ち受けを確かめた直後に止まる差し込み（試験の組み立て）で止まった更新と、その後に新しい版が受け取った記録 1 件
- **WHEN** 差し込みを外して、前の版と新しい版のどちらかのインストーラを走らせる
- **THEN** rc=0 で、サーバの版は新しい版、受け取った 1 件は DB にあり、`ashiato_failed_` で始まる DB は無く、開始の種類は「自動」、更新の途中の印は無い

#### Scenario: 戻しが落ちると、サーバを止めたまま、退避の場所とやり直しの口を示す

- **GIVEN** 戻しの段で落ちる差し込み（試験の組み立て）と、必ず落ちる移行
- **WHEN** 新しい版のインストーラを走らせる
- **THEN** rc≠0 で、出力にこの回の退避の場所と `ashiato-setup.exe rollback` があり、サービス `ashiato-server` は実行中でなく開始の種類は「無効」で、元の名前の DB は消えていない

#### Scenario: 戻しをやり直す口で、前の版で起きる

- **GIVEN** 戻しが落ちて止まったインストール
- **WHEN** 差し込みを外して `ashiato-setup.exe rollback` を走らせる
- **THEN** rc=0 で、サーバの版は前の版、記録の件数と版の記録は更新の前と同じで、更新の途中の印は無い

#### Scenario: 印が無ければ、戻しの口は何も替えない

- **WHEN** 更新の途中の印の無いインストールで `ashiato-setup.exe rollback` を走らせる
- **THEN** 「戻すものはありません」が出て、プログラムの置き場と DB は走らせる前と同じである

### Requirement: 更新が入らなかったことを、インストーラの窓と状態の置き場の更新の記録に残す

WHEN 更新の手順が退避から戻した、または DB を戻さずに前の版で起こし直した THE SYSTEM SHALL インストーラの窓に、戻したか入らなかったか・新しい版・前の版・理由を出し、rc≠0 で終わる。
THE SYSTEM SHALL 理由を、移行が落ちたなら落ちた版の名前と SQLSTATE とその短い説明、移行の前に止まったなら止まった種別とその短い説明にし、DB の誤りの本文を出さない。短い説明は次の表にする（文は design D15（仮））:

| 種別・SQLSTATE の級 | 短い説明 |
|---|---|
| `db_ahead` | DB に新しい版の知らない版がある |
| `ledger_unreadable` | 版の記録を読めない |
| `channel_mismatch` | DB の系統が違う |
| `db_not_loopback` | DB の接続先が手元でない |
| `backup_failed` | 移行の前の退避に失敗した |
| `connect_failed` | DB に繋げない |
| `server_not_listening` | 新しい版のサーバが起きない |
| `aborted` | 移行が途中で終わった |
| `pg_major_mismatch` | 同梱の PostgreSQL の大きい版が違う |
| SQLSTATE `23…` | 制約に反した |
| SQLSTATE `42…` | 定義が当たらない |
| SQLSTATE `53…` | 資源が足りない |
| SQLSTATE `57…` | 止められた |
| SQLSTATE `08…` | 繋がらない |
| ほかの SQLSTATE | DB の誤り |

THE SYSTEM SHALL 更新の記録の 1 行を、欄 `at`（時刻）・`result`（`applied`・`rolled_back`・`not_applied` のどれか）・`to_version`（新しい版）・`from_version`（前の版）・`reason`（`kind`・`failed_version`・`sqlstate`。通った行は `null`）で持つ。
THE SYSTEM SHALL 同じ中身（時刻・結果・新しい版・前の版・理由）を、状態の置き場の更新の記録（`<状態の置き場>\update\outcomes.jsonl`）に 1 行足す（DB の外。戻した DB の形に依らずに残る）。
WHEN 更新が通る THE SYSTEM SHALL 通ったことを同じ記録に 1 行足す。

導出元: FR-120（★ Q4 で「入らなかった」も知らせる。record の段で要件へ戻す）。深掘り Q4（推奨: インストーラの窓と、画面の帯に出す）。申し送り st51 R1。premises P17。review/deep.md R4。
窓を閉じると窓の文は消える。画面の帯（「画面は、サーバの…帯に出し…」）はこの記録を読む。戻した DB が前の版の形だと更新の履歴が「戻した」を受け付けないことがあるので、元の記録は DB の外に置く。
★ ST61: CI の更新の試験の組み立ての版を、本物の番号と重ならない 0.0.x に直した（`0.4.0`→`0.0.2`・`0.5.0`→`0.0.3`・`0.4.1`→`0.0.4`・`0.6.0`→`0.0.5`、開発版も同じ。deep.md Q4・D6）。CI の配る zip で走らせる Scenario だけを直し、試験の配布元や純粋な関数に渡す例の値は変えていない。

#### Scenario: 移行が落ちて戻すと、窓に戻したことと版と理由が出る

- **GIVEN** 版 `0.0.2` のインストールと、値 `st58-secret-value` を持つ行を重ねて SQLSTATE `23505` で落ちる移行を足した版 `0.0.3` のインストーラ（試験の組み立て）
- **WHEN** インストーラを走らせる
- **THEN** 出力に「0.0.2 に戻しました」・`0.0.3`・落ちた版の名前・`23505`・「制約に反した」があり、更新の記録の最後の行は結果 `rolled_back` で同じ版と理由を持つ
- **AND** 出力・更新の記録・控え・インストーラとサーバのログのどれにも `st58-secret-value` が無い

#### Scenario: 移行の前に止まると、窓に入らなかったことと種別が出る

- **GIVEN** DB に新しい版の知らない版があるインストール
- **WHEN** 新しい版のインストーラを走らせる
- **THEN** 出力に「入りませんでした」・`db_ahead` の短い説明・前の版で動いていることがあり、更新の記録の最後の行は結果 `not_applied` で種別 `db_ahead` を持つ

#### Scenario: 更新が通ると、更新の記録に通った行が足される

- **WHEN** 新しい版のインストーラで更新が通る
- **THEN** 更新の記録の最後の行は結果 `applied` で、新しい版と前の版を持つ

### Requirement: 戻したことを、更新の履歴に「落ちた試みの結果」と「戻した」の 2 行で残す

WHEN 移行が落ちて退避から DB を戻した THE SYSTEM SHALL 前の版のサーバを起こす前に、更新の履歴に 2 行を足す:
「落ちた試みの結果」（きっかけ `migrate`・時刻は戻した時・前の版と今の版は戻した DB の試みの行と同じ・移行の結果は `failed`・落ちた版の名前と SQLSTATE（取れなければ空））と、
「戻した」（きっかけ `migrate`・時刻は戻した時・前の版は落ちた新しい版・今の版は戻した先の前の版・移行の結果 `rolled_back`・当てた版は空・落ちた版の名前と SQLSTATE は空）。
WHEN 移行は通ったが新しい版のサーバが待ち受けを開かずに退避から DB を戻した THE SYSTEM SHALL 「落ちた試みの結果」も、この回の移行の結果の行（`applied` / `nothing_to_apply`）も書き直さず、「戻した」の 1 行だけを足し、その行の当てた版に、この回に当てた版の名前（新しい版が知っている版の並び（`migrations/ORDER` の順）にあって、戻した DB の版の記録に無い版を、その順に）を持たせる（当てる版が無かった回は空。`migrate` は当てる版が無い回も退避を取るので、この回の退避はある）。
THE SYSTEM SHALL 戻した DB に残っている試みの行を書き直さない。
THE SYSTEM SHALL 「前の版」の読み（更新の履歴の中で最後の `applied` / `nothing_to_apply` の行の今の版）を変えない。`rolled_back` の行は前の版に数えないので、戻した後も前の版は戻した先の版のままになる。
IF 戻した DB の更新の履歴が `rolled_back` を受け付けない、または表が無い（ST58 の移行・ST51 の移行を持たない版へ戻した）THEN THE SYSTEM SHALL 足す行（移行が落ちた回は 2 行、待ち受けを開かずに戻した回は「戻した」の 1 行）を状態の置き場の控え（`<状態の置き場>\update\history-pending.jsonl`）に書き、次に `rolled_back` を知る版への更新が通ったとき（新しい版の待ち受けを確かめた後）に、更新の手順が控えた時刻のまま表へ足し、写したことを控えに印す（同じ控えを 2 度写さない）。

導出元: FR-120・FR-121。深掘り Q6（推奨: `outcome` に `rolled_back` を足す。書けない回は状態の置き場に控え、次に通った移行が表へ写す）。深掘り（ST58）Q9（推奨: 結果の行は書き直さず、「戻した」の 1 行に当てた版の名前を持たせる）。申し送り st51 R1。premises P17。review/deep.md R5。review/spec.md R3。
戻した DB には試みの行だけが残る（結果の行は退避より後に書いたので戻すと消える）。戻した後に、落ちた版と SQLSTATE を書き直さないと、書き出しから理由が分からない。書き出しを読む側は `outcome = rolled_back` で「戻した」を読み、直前に `failed` があれば移行が落ちて戻した回、無ければ移行は通ったが待ち受けを開かずに戻した回と読む（一度出た行は書き直せない）。
待ち受けを開かずに戻した回に `applied` / `nothing_to_apply` の行を書き直すと、動いていない新しい版を「前の版」と読み、以後の試みと起動の行の前の版が誤ったまま書き出しに出る（Q9）。
★ ST61: CI の更新の試験の組み立ての版を、本物の番号と重ならない 0.0.x に直した（`0.4.0`→`0.0.2`・`0.5.0`→`0.0.3`・`0.4.1`→`0.0.4`・`0.6.0`→`0.0.5`、開発版も同じ。deep.md Q4・D6）。CI の配る zip で走らせる Scenario だけを直し、試験の配布元や純粋な関数に渡す例の値は変えていない。

#### Scenario: 戻すと、更新の履歴に落ちた試みの結果と戻したの 2 行が足される

- **GIVEN** `rolled_back` を知る版 `0.4.0` のインストールと、SQLSTATE `23505` で落ちる移行を足した版 `0.5.0` のインストーラ
- **WHEN** インストーラを走らせて戻した後に、更新の履歴を書いた順に読む
- **THEN** 最後の 3 行は、試み（`attempted`・今の版 `0.5.0`）・落ちた試みの結果（`failed`・今の版 `0.5.0`・落ちた版の名前・`23505`）・戻した（`rolled_back`・前の版 `0.5.0`・今の版 `0.4.0`）の順である

#### Scenario: rolled_back を受け付けない DB に戻すと控えに書き、次に通った移行が表へ写す

- **GIVEN** 更新の履歴が `rolled_back` を受け付けない形の DB（ST58 の移行の前まで当てた）と、落ちた試みの結果と戻したの 2 行を持つ控え
- **WHEN** `rolled_back` を知る版への更新が通り、更新の手順が控えを写す
- **THEN** 更新の履歴に控えの 2 行が控えた時刻のまま足され、控えの行には写した印が付き、もう一度写しても行は増えない

#### Scenario: 戻しても、試みの行は書き直さない

- **WHEN** 戻した後に、戻す前の DB にあった試みの行と、戻した後の同じ `seq` の行を比べる
- **THEN** 2 つの行は全列が同じである

#### Scenario: 待ち受けを開かずに戻すと、更新の履歴に当てた版の名前を持つ戻したの 1 行が足される

- **GIVEN** `rolled_back` を知る版 `0.0.2` のインストールと、版 `V1` を当てる移行を足し、起きてすぐに落ちる新しい版 `0.0.3` のサーバ（試験の組み立て）
- **WHEN** インストーラを走らせて戻した後に、更新の履歴を書いた順に読む
- **THEN** 最後の 2 行は、試み（`attempted`・今の版 `0.0.3`）・戻した（`rolled_back`・前の版 `0.0.3`・今の版 `0.0.2`・当てた版 `V1`・落ちた版の名前と SQLSTATE は空）の順で、`applied` と `nothing_to_apply` の行は足されていない

#### Scenario: 当てる版の無い更新で待ち受けを開かずに戻すと、戻したの行の当てた版は空

- **GIVEN** `rolled_back` を知る版 `0.4.0` のインストールと、当てる版が無く、起きてすぐに落ちる新しい版 `0.5.0` のサーバ（試験の組み立て）
- **WHEN** インストーラを走らせて戻した後に、更新の履歴を書いた順に読む
- **THEN** 最後の 2 行は、試み（`attempted`）・戻した（`rolled_back`・前の版 `0.5.0`・今の版 `0.4.0`・当てた版は空）の順である

#### Scenario: 待ち受けを開かずに戻した後も、前の版は戻した先の版のまま

- **GIVEN** 待ち受けを開かずに `0.5.0` から `0.4.0` へ戻した後のインストール
- **WHEN** `0.4.0` のサーバが起き、その後に新しい版 `0.5.1` のインストーラで更新を試みる
- **THEN** `0.4.0` の起動で更新の履歴に行は足されず、`0.5.1` の試みの行の前の版は `0.4.0` である

#### Scenario: 待ち受けを開かずに rolled_back を受け付けない DB に戻すと、控えに戻したの 1 行を書く

- **GIVEN** 更新の履歴が `rolled_back` を受け付けない形の DB（ST58 の移行の前まで当てた）へ、待ち受けを開かずに戻した回
- **WHEN** 戻した後に控えを読み、`rolled_back` を知る版への更新が通って更新の手順が控えを写す
- **THEN** 控えには当てた版の名前を持つ「戻した」の 1 行だけがあり、写した後の更新の履歴に `applied` と `nothing_to_apply` の行は控えから足されていない

### Requirement: 移行の前の退避は、更新が通ったらその回の 1 つだけを残す

WHEN 更新の手順で新しい版のサーバが待ち受けを開いた THE SYSTEM SHALL 移行の前の退避の置き場（`<状態の置き場>\backups\pre-migrate`）の中で、この回の退避の 1 つだけを残し、それより前の退避（前の回の置き場と、ST58 より前の版がじかに置いた退避）を消す。
THE SYSTEM SHALL 戻した回・入らなかった回には、退避を消さない。
THE SYSTEM SHALL 前の回に残った落ちた DB（`ashiato_failed_<時刻>`。戻しが前の版の待ち受けの前に止まった回の残り）を、更新が通ったときに消す。

導出元: FR-119（退避は FR-66 とは別）。深掘り Q7（推奨: 更新が通ったら、その回の 1 つだけを残す）。review/deep.md R6。
更新のたびに DB 全体の写しが 1 つ増え、記録の削除が写しに届かない。戻すのに要るのはその回の退避だけで、毎日の拠点内のバックアップ（FR-66。30 日残す）は別にある。2 つ前より古い更新の前の写しは無くなる（Q7 の不可逆）。

#### Scenario: 更新が通ると、移行の前の退避は直前の 1 つだけになる

- **GIVEN** 移行の前の退避の置き場に、前の版が置いた退避が 2 つあるインストール
- **WHEN** 新しい版のインストーラで更新が通る
- **THEN** 移行の前の退避の置き場の退避は 1 つで、それはこの回の置き場の中にある

#### Scenario: 戻した回は退避を消さない

- **GIVEN** 移行の前の退避の置き場に、前の版が置いた退避が 2 つあるインストール
- **WHEN** 必ず落ちる移行を足した新しい版のインストーラを走らせて戻す
- **THEN** 前の 2 つの退避と、この回の退避が残っている

#### Scenario: 更新が通ると、前の回に残した落ちた DB を消す

- **GIVEN** `ashiato_failed_` で始まる DB が 1 つ残ったインストール（戻しが前の版の待ち受けの前に止まった回の残り。試験では表の所有者で置く）
- **WHEN** 新しい版のインストーラで更新が通る
- **THEN** `ashiato_failed_` で始まる DB は無い

### Requirement: 同梱の PostgreSQL の大きい版が違う配布物では、何も替えずに止まる

IF 更新の配布物に入っている PostgreSQL の大きい版が、入っている DB の置き場の大きい版と違う THEN THE SYSTEM SHALL サービス・プログラムの置き場・DB に何も触れず（印も前の版の退け先も作らず）、更新の記録に結果 `not_applied`・種別 `pg_major_mismatch` の 1 行だけを足し、大きい版が違うこととその 2 つの版を示して rc≠0 で止まる。
THE SYSTEM SHALL 大きい版が同じで小さい版が違う PostgreSQL は、プログラムの置き場と一緒に入れ替え、戻すときは一緒に前の版に戻す。

導出元: FR-119。defaults.md C5（design D5）。review/deep.md R8。
DB の置き場は大きい版を名前に持つ（`db\17`）。大きい版が違う配布物で入れ替えると、空の DB を新しく作り、記録のある DB を置いたまま空の DB に繋ぎうる。大きい版を上げる道（`pg_upgrade`）は、大きい版を上げる Story が扱う。
★ ST61: CI の更新の試験の組み立ての版を、本物の番号と重ならない 0.0.x に直した（`0.4.0`→`0.0.2`・`0.5.0`→`0.0.3`・`0.4.1`→`0.0.4`・`0.6.0`→`0.0.5`、開発版も同じ。deep.md Q4・D6）。CI の配る zip で走らせる Scenario だけを直し、試験の配布元や純粋な関数に渡す例の値は変えていない。

#### Scenario: 大きい版の違う PostgreSQL を持つ配布物では、何も替えずに止まる

- **GIVEN** 同梱の PostgreSQL の大きい版を `18` と申告する差し込み（試験の組み立て）を持つ新しい版のインストーラ
- **WHEN** 版 `0.0.2` のインストールの上で走らせる
- **THEN** rc≠0 で、出力に `17` と `18` があり、更新の途中の印も前の版の退け先も無く、サービス `ashiato-server` は実行中で開始の種類は「自動」で、更新の記録の最後の行は結果 `not_applied`・種別 `pg_major_mismatch` である

### Requirement: 切った更新の確認は、更新でも戻しでも切ったままで、戻した後も新しい版を「更新あり」に出す

THE SYSTEM SHALL サーバの更新係の切った印（`enabled: false`）・PC の収集アプリの `update-check off`・携帯の収集アプリの端末ごとのスイッチを、更新でも戻しでも書き換えない。
THE SYSTEM SHALL 切ってあるサーバの更新係を、更新の手順の最後に起こさない（開始の種類「無効」のまま）。
WHEN 前の版に戻した後に、更新の確認が有効である THE SYSTEM SHALL 戻した新しい版をまた「更新あり」に出し、同じ版をもう一度入れられるようにする。

導出元: FR-114。申し送り ST57（更新の確認を切った設定は、更新で戻さない・前の版へ戻したときの更新係）。defaults.md C4（design D4）。review/deep.md R7。
★ ST61: CI の更新の試験の組み立ての版を、本物の番号と重ならない 0.0.x に直した（`0.4.0`→`0.0.2`・`0.5.0`→`0.0.3`・`0.4.1`→`0.0.4`・`0.6.0`→`0.0.5`、開発版も同じ。deep.md Q4・D6）。CI の配る zip で走らせる Scenario だけを直し、試験の配布元や純粋な関数に渡す例の値は変えていない。

#### Scenario: サーバの切った更新の確認は、更新でも戻しでも切ったまま

- **GIVEN** `update-check off` で切った版 `0.0.2` のインストール
- **WHEN** 版 `0.0.3` のインストーラで更新し、続けて必ず落ちる移行を足した版 `0.0.5` のインストーラで戻す
- **THEN** どちらの後も、切った印は `enabled: false` で、サービス `ashiato-updater` の開始の種類は「無効」である

#### Scenario: PC の切った更新の確認は、入れ替えても切ったまま

- **GIVEN** `update-check off` で切った版 `0.4.0` の PC の収集アプリ
- **WHEN** `update` の口で `0.5.0` に入れ替える
- **THEN** 入れ替えた後の `update-check` の状態は切ったままで、受け手への版の一覧の要求は増えない

#### Scenario: 携帯の切った更新の確認は、入れ替えても切ったまま

- **GIVEN** 設定の画面で更新の確認を切った携帯の収集アプリ（エミュレータ）
- **WHEN** 新しい版の APK を `adb install -r` で入れる
- **THEN** 入れた後の設定の画面のスイッチは切ったままである

#### Scenario: 戻した後も、新しい版を更新ありに出す

- **GIVEN** 更新係の結果が見つけた最新の版 `0.5.0` を持ち、`0.5.0` の移行が落ちて `0.4.0` に戻したインストール
- **WHEN** ログインして `GET /update-status` を求める
- **THEN** `state` は `available` で、`latest` は `0.5.0`、`installed` は `0.4.0` である

### Requirement: PR の CI は、インストールと更新の試験の後に、配る形を外につながる状態で初めから入れて 5 分置く

WHEN Windows のインストールの試験の job が、その job のインストールと更新の試験の段を全部終えた THE SYSTEM SHALL 置く段（インストールと更新の試験の手順より後の段）で、次の順に進める: 前の段が入れたもの（サーバ・DB・更新係のサービスの登録、プログラムの置き場、状態の置き場、更新係の置き場、PC の収集アプリの置き場）を全部消す → 更新係の外向きの塞ぎを外す → 配る形のサーバの zip（Windows の配布物の job が組んだ配る形のもの）を入れる → 配る形の PC の収集アプリを設定せずに起こす → 入れ終わってから 5 分置く。
THE SYSTEM SHALL 「置く段の始まり」を、塞ぎの規則を消す直前の時刻とし、「置く間」を、配る zip を入れ終わってサーバの healthz が 200 になった時刻からの 5 分とする（確かめた記録は置く段の始まりより後を、起こし直し・止まり・誤りの行は置く間を数える。更新係は入れた直後に確かめるので、置く間より前に記録を書く）。
THE SYSTEM SHALL 更新の適用の試験（`tools/release/update-apply-install.sh`）を、Windows のインストールの試験の job と同時に、別の使い捨ての runner の job（更新の適用の試験の job）で走らせ、どちらかの job が落ちたら CI を落とす。
THE SYSTEM SHALL 置く段より前の段と、更新の適用の試験の job の全部の段を、それぞれの job の最初のインストールより前に置いた更新係の外向きの塞ぎを外さずに走らせる。
IF 前の段が入れたものを消せない、または塞ぎを外した後も塞ぎの規則が残る THEN THE SYSTEM SHALL 配る zip を入れずに置く段を落とす。
THE SYSTEM SHALL 置く段と、Windows のインストールの試験の job と、更新の適用の試験の job に、時間の上限を持たせる。
THE SYSTEM SHALL 置く段が出すもの（起こし直しの回数・見つけた誤りの行・確かめた記録の行・落ちたときの観測）を、インストールの試験の台本と同じ観測の部品で秘密の値を伏せてから出す（公開の CI のログに出る）。
THE SYSTEM SHALL 置く段の判定（下の 4 つの Requirement）が 1 つでも外れたら、Windows のインストールの試験の job を落とす。

導出元: CH22（受け皿の依頼 #332。本人の決定: CI の Windows のインストールの試験で、配る形のサーバを入れた後に外向きの塞ぎを外して数分置き、サービスの再起動の繰り返し・panic・誤りの記録の連続・クラッシュを機械が判定する。PR の CI の後段で 5 分ほど。最初のインストールより前に塞ぐ ST57 D18 は残す。製品のコードは変えない。長く置く毎晩の試験と、本物の答えの形の比べはやらない）。
深掘り第 1 回 Q5（消してから塞ぎを外し、それから入れる。更新係は入れた直後に 1 回確かめ、次は 24 時間後なので、入れた後に外すと 5 分の間に配布元へ聞かない。premises P1・P9）・Q1（PC の収集アプリも置く）・Q7（見つけた不具合で段を緩めない）。design D1〜D3・D5・D8・D9・D12（外れを許す一覧を持たない・送り先を設定しない・答えの形を見本と比べないは、台本の作りの決まりとして D12・D7 に置く）。
2026-12-27 に、待ち時間を縮めるため更新の適用の試験を別の runner の job へ分けた（本人の決定。試験は省かない）。
0.1.0 は入れて放っておくだけで更新係が 10 秒ごとに落ちたが、CI は外向きを塞ぎ、偽の受け手だけで試していたので素通りした（#329）。

#### Scenario: 置く段は、インストールと更新の試験の手順より後に走る

- **GIVEN** この repo の CI の定義
- **WHEN** Windows のインストールの試験の job の手順を読む
- **THEN** 置く段の手順は、ラベルの守りの試験・インストールの試験・更新の確認の試験・バックアップの試験の手順より後にある
- **AND** 更新の適用の試験の手順は更新の適用の試験の job にだけあり、その job に置く段の手順は無い
- **AND** 置く段の手順をインストールの試験の手順より前へ動かした写しでは、検査が 0 でない終了コードで落ちる

#### Scenario: 更新係の外向きを塞ぐ手順は、最初のインストールの試験の手順より前のままである

- **GIVEN** この repo の CI の定義
- **WHEN** Windows のインストールの試験の job と更新の適用の試験の job の手順を読む
- **THEN** どちらの job でも、更新係の外向きを塞ぐ手順が、最初のインストールの試験の手順より前にある
- **AND** 塞ぐ手順を消した写しでは、検査が 0 でない終了コードで落ちる

#### Scenario: 置く段の手順と、Windows のインストールの試験の job に時間の上限がある

- **GIVEN** この repo の CI の定義
- **WHEN** Windows のインストールの試験の job と更新の適用の試験の job の定義を読む
- **THEN** 置く段の手順と 2 つの job の全部に時間の上限がある
- **AND** どれかの上限を消した写しでは、検査が 0 でない終了コードで落ちる

#### Scenario: インストールと更新の試験と置く段の 4 つの台本の Scenario の突き合わせは残る

- **GIVEN** この repo の CI の定義
- **WHEN** Windows のインストールの試験の job と更新の適用の試験の job の手順を読む
- **THEN** インストールの試験・更新の確認の試験・更新の適用の試験と置く段の 4 つの台本のそれぞれについて、`--list` の出力と走った `== Scenario:` の行を突き合わせ、欠けがあれば 0 でない終了コードで終わる手順がある
- **AND** どれか 1 つの突き合わせを消した写しでは、検査が 0 でない終了コードで落ちる

#### Scenario: 置く段は、前の段の入れたものと更新係の置き場を消し、塞ぎを外してから配る zip を入れる

- **GIVEN** 偽の Windows の命令（サービスの制御・防火壁・インストーラ）を置いた自己試験の置き場と、前の段が残したサービス・状態の置き場・更新係の置き場（前回確かめた時刻と切った印）
- **WHEN** 置く段を走らせる
- **THEN** 走った命令の順は、サービスの登録の削除と置き場の削除 → 塞ぎの規則の削除 → 配る zip のインストール である

#### Scenario: 配る zip を入れる時に、前の段の更新係の置き場が残っていない

- **GIVEN** 前の段が残した更新係の置き場（前回確かめた時刻と切った印）を持つ自己試験の置き場
- **WHEN** 置く段を走らせ、偽のインストーラが呼ばれた時に更新係の置き場を見る
- **THEN** 更新係の置き場は無い

#### Scenario: 消した後に前の段の入れたものが残れば、配る zip を入れずに落ちる

- **GIVEN** サービスの登録を消しても消えたと答えず、状態の置き場の `settings` が残る偽の命令
- **WHEN** 置く段を走らせる
- **THEN** 置く段は 0 でない終了コードで終わり、標準エラーに残ったものの名前があり、塞ぎの規則の削除とインストーラは 1 回も呼ばれていない

#### Scenario: 塞ぎを外せなければ、配る zip を入れずに落ちる

- **GIVEN** 規則を消した後も塞ぎの規則を返す偽の防火壁の命令
- **WHEN** 置く段を走らせる
- **THEN** 置く段は 0 でない終了コードで終わり、標準エラーに塞ぎが外れない理由と観測があり、インストーラは 1 回も呼ばれていない

#### Scenario: 置く段の出力に秘密の値が出ない

- **GIVEN** 設定の秘密の値と画面の合言葉を含む誤りの行を書いたサーバのログと DB のログ
- **WHEN** 置く段の判定を走らせ、誤りの行を出して落ちる
- **THEN** 標準出力と標準エラーのどこにも秘密の値と合言葉が無く、`***` に置き換えた誤りの行がある

#### Scenario: 置く段の台本は観測を出さずに落ちる道を持たない

- **WHEN** 置く段の台本を、観測を出さずに NG で終わる道の検査にかける
- **THEN** 検査は終了コード 0 で終わる

#### Scenario: 配る形のサーバを外につながる状態で 5 分置くと、落ちず・止まらず・誤りが続かず、本物の配布元に確かめる

- **GIVEN** CI の Windows の runner で、ほかのインストールと更新の試験を終えた後
- **WHEN** 置く段が、前の段の入れたものを消し、塞ぎを外し、配る形のサーバの zip を入れて 5 分置く
- **THEN** 置く間の 3 つのサービスの起こし直しは 0 回で、置き終わりに 3 つのサービスが実行中で healthz が 200 で、同じ誤りの行が続かず、更新係の確かめた記録に置く段の始まりより後の確かめた行が 1 行以上ある（理由が全部「問い合わせの上限」の行だけのときは、警告を出して通る）

### Requirement: 置く間にサービスが起こし直された・止まったままなら、置く段を落とす

WHILE 置く間（入れ終わって healthz が 200 になってから 5 分）THE SYSTEM SHALL `ashiato-db`・`ashiato-server`・`ashiato-updater` の状態とプロセスの番号を見続ける。
IF 置く間に 3 つのサービスのどれかが 1 回でも、実行中でなくなる・プロセスの番号が変わる・サービスの異常な終わりの記録（Windows のシステムの記録）を持つ THEN THE SYSTEM SHALL 置く段を落とし、どのサービスが何回起こし直された・止まったかを出す。
IF 置き終わりに 3 つのサービスのどれかが実行中でない、またはサーバの healthz が 200 でない THEN THE SYSTEM SHALL 置く段を落とす。
THE SYSTEM SHALL 置く間より前のサービスの終わりの記録（前の段がわざとサービスを終わらせる試験の記録と、入れる最中の記録）を数えない。
THE SYSTEM SHALL システムの記録を読めたか（読めたなら置く間の件数）を、落ちない回にも 1 行出す。
IF システムの記録を読めない THEN THE SYSTEM SHALL 置く段を落とさず、CI の警告を出し、状態とプロセスの番号の読みだけで判定する。

導出元: CH22。深掘り第 1 回 Q2（1 回でも起こし直されたら落とし、置き終わりの状態も見る）。review/deep.md R2（サーバの起動の拒否は終了コード 0 で止まり、起こし直されない。起こし直しを数えるだけでは止まったままを見逃す）・R7。premises P2・P11。design D4・D5。
更新係の panic はログに出ず、プロセスの終わりとしてだけ見える。

#### Scenario: 置く間に 1 回でも起こし直されたら、サービスの名前と回数を出して落ちる

- **GIVEN** 置く間に `ashiato-updater` のプロセスの番号が 1 回だけ変わる偽のサービスの状態
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーに `ashiato-updater` と起こし直しの回数 1 がある

#### Scenario: 起こし直されずに止まったままのサービスがあれば落ちる

- **GIVEN** 置く間の途中から `ashiato-server` が停止のまま、プロセスの番号の変わらない偽のサービスの状態
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーに `ashiato-server` が実行中でないことがある

#### Scenario: 置き終わりに healthz が 200 でなければ落ちる

- **GIVEN** 3 つのサービスがずっと実行中で、置き終わりの healthz が 503 を返す偽の状態
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーに healthz の番号 503 がある

#### Scenario: 置く間より前のサービスの終わりの記録は数えない

- **GIVEN** 置く間より前の時刻だけに `ashiato-server` の異常な終わりの記録を持つ偽のシステムの記録と、置く間ずっと実行中で番号の変わらない 3 つのサービスと、200 の healthz
- **WHEN** 置く段の判定を走らせる
- **THEN** この判定は通り、起こし直しの回数は 3 つとも 0 と出て、システムの記録を読めたことと置く間の件数 0 の行がある

#### Scenario: システムの記録を読めなければ、警告を出し、状態とプロセスの番号で判定する

- **GIVEN** 終了コード 1 で何も返さない偽のシステムの記録の命令と、置く間ずっと実行中で番号の変わらない 3 つのサービスと、200 の healthz
- **WHEN** 置く段の判定を走らせる
- **THEN** この判定は通り、標準出力に CI の警告の行（`::warning::`）とシステムの記録を読めなかった行がある
- **AND** 同じ命令のまま `ashiato-db` の番号を 1 回変えた入力では、判定は 0 でない終了コードで終わる

### Requirement: 置く間に同じ誤りの行が続いたら、置く段を落とす

THE SYSTEM SHALL 置く間に書かれた誤りの行を、置き場ごとに次のとおり数える: 更新係の誤りのログ（`logs/updater.log`）は全部の行、サーバの日付のログは誤りの段の行と panic の行、DB のログは `ERROR`・`FATAL`・`PANIC` の行、PC の収集アプリのログは誤りの段の行（どれも警告の段の行は数えない）。
THE SYSTEM SHALL 行の頭の日時と DB のログのプロセスの番号を除いた中身が同じ行を、同じ誤りとして数える。
IF 置く間に 1 つのログに同じ誤りが 3 回以上ある THEN THE SYSTEM SHALL 置く段を落とす。
IF 置く間にサーバのログに panic の行が 1 行でもある THEN THE SYSTEM SHALL 置く段を落とす（分けた作業の panic はプロセスを止めず、起こし直しとしては見えない）。
THE SYSTEM SHALL 落とすかどうかに依らず、置く間に見つけた誤りの行を全部、置き場の名前を付けて出す。

導出元: CH22。深掘り第 1 回 Q3（同じ誤りが続いたら落とし、1〜2 回の誤りは出力に出すだけ）。review/deep.md R8（更新係は誤りしか書かない・panic の hook はサーバだけ・DB のログは LOG と ERROR が混ざる）。premises P8。design D6（仮）。review/spec.md R8（サーバは分けた作業で動き、その中の panic は誤りの段の 1 行だけを書いてプロセスを残す。`crates/server/src/lib.rs:4583-4586`）。

#### Scenario: 同じ誤りが 3 回あると落ちる

- **GIVEN** 置く間の時刻に、日時だけが違う同じ誤りの行を 3 行持つ更新係の誤りのログ
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーにその誤りの行と回数がある

#### Scenario: 2 回の同じ誤りは、行を出して通る

- **GIVEN** 置く間の時刻に、同じ誤りの行を 2 行持つサーバのログと、ほかに誤りの行の無いログ
- **WHEN** 置く段の判定を走らせる
- **THEN** この判定は通り、出力にその誤りの行とサーバのログの名前がある

#### Scenario: 警告の段の行と置く段の始まりより前の行は数えない

- **GIVEN** 置く間の時刻に警告の段の同じ行を 5 行持つ PC の収集アプリのログと、置く段の始まりより前の時刻に同じ `FATAL` の行を 5 行持つ DB のログ
- **WHEN** 置く段の判定を走らせる
- **THEN** この判定は通る

#### Scenario: 置く段の始まりと置く間の始まりの間に書かれた誤りの行は数えない

- **GIVEN** 置く段の始まりより後で置く間より前（入れる最中）の時刻に同じ `FATAL` の行を 5 行持つ DB のログ
- **WHEN** 置く段の判定を走らせる
- **THEN** この判定は通る
- **AND** 同じ 5 行の時刻を置く間に移した入力では、判定は 0 でない終了コードで終わる

#### Scenario: プロセスの番号だけが違う DB のログの行は、同じ誤りとして数える

- **GIVEN** 置く間の時刻に、プロセスの番号（`[1234]`・`[1240]`・`[1251]`）だけが違う同じ `ERROR` の行を 3 行持つ DB のログ
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わる

#### Scenario: サーバのログの panic の行は 1 行でも落ちる

- **GIVEN** 置く間の時刻に panic の行を 1 行だけ持つサーバのログと、置く間ずっと実行中で番号の変わらない 3 つのサービス
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーに panic の行がある

### Requirement: 置く段の始まりより後に更新係が本物の配布元に確かめた記録が無ければ、置く段を落とす

THE SYSTEM SHALL 置き終わりに、更新係の確かめた記録に、時刻が置く段の始まりより後の「確かめた」（成功）の行が 1 行以上あることを確かめる。
IF その行が無く、置く段の始まりより後の行の理由が全部「問い合わせの上限」である THEN THE SYSTEM SHALL 置く段を落とさず、CI の警告を出す。
IF その行が無く、ほかの理由（配布元に届かない・時間切れ・配布元が見つからない・読めない答え・宛先なし）の行がある、または置く段の始まりより後の行が 1 行も無い THEN THE SYSTEM SHALL 置く段を落とす。
THE SYSTEM SHALL 置く段の始まりより後の確かめた記録の行を全部出す。

導出元: CH22。深掘り第 1 回 Q4（段の始まりより後の「確かめた」が 1 回は無ければ落とす。上限だけ警告）。review/deep.md R1（記録が 1 行も無いまま緑になる道: 24 時間の間隔・塞ぎの外し漏れ・前の段が残した切った印）・R4（理由の語は ashiato の誤りか外の揺れかで分かれていない）。premises P1・P5・P6・P12。design D5・D13。
配布元が落ちている日（5xx・時間切れ）も赤になり、走らせ直しで済ませる。
PC の収集アプリはこの判定に含めない（2026-11-21 本人の決定で深掘り Q1 の答えを変えた。正典の「PC の収集アプリは送り先を設定するまで確かめない」のとおり、設定せずに置いた PC の収集アプリは配布元に聞かないので、下の Requirement で問い合わせが 0 件であることを見る）。

#### Scenario: 置く段の始まりより後に確かめた行があれば通る

- **GIVEN** 置く段の始まりより後の時刻に「確かめた。新しい版なし」の行を 1 行持つ更新係の確かめた記録
- **WHEN** 置く段の判定を走らせる
- **THEN** この判定は通り、出力にその行がある

#### Scenario: 置く段の始まりより後の確かめた記録が 1 行も無ければ落ちる

- **GIVEN** 置く段の始まりより前の時刻に「確かめた」の行だけを持つ更新係の確かめた記録
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーに更新係の確かめた行が無いことがある

#### Scenario: 届かない・読めない答えの行だけなら落ちる

- **GIVEN** 置く段の始まりより後の時刻に「配布元に届かない」と「読めない答え」の行だけを持つ更新係の確かめた記録
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーに 2 行の理由がある

#### Scenario: 問い合わせの上限の行だけなら、警告を出して通る

- **GIVEN** 置く段の始まりより後の時刻に「問い合わせの上限」の行だけを持つ更新係の確かめた記録
- **WHEN** 置く段の判定を走らせる
- **THEN** この判定は通り、標準出力に CI の警告の行（`::warning::`）がある

#### Scenario: 問い合わせの上限と届かないの行が混ざれば落ちる

- **GIVEN** 置く段の始まりより後の時刻に「問い合わせの上限」と「配布元に届かない」の行を 1 行ずつ持つ更新係の確かめた記録
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わる

### Requirement: 同梱の PostgreSQL の小さい版を上げるときは、lock の版・URL・指紋をそろえ、大きい版と置き場は変えない

WHEN 同梱の PostgreSQL の小さい版を上げるとき、THE SYSTEM SHALL `tools/release/pgsql.lock` の `version`・`url`（その版の EDB の Windows の zip）・`sha256`（その zip の値）をそろえて替え、
大きい版・`executables`・`license`・`license_destination` は変えない（DB の置き場の名前 `db\<大きい版>` は大きい版から決まるので変わらない）。
THE SYSTEM SHALL lock の `dlls` を、その版の zip の `executables` から辿れる同梱の DLL の集まりにそろえる。
（CH26 では 17.6-1 を 17.12-1 にした。版の時点の事実は `docs/changes/CH26.md` の完了の判定が持つ）
導出元: CH26

#### Scenario: lock の url は lock の version の zip を指す
- **WHEN** 確かめの台本が `tools/release/pgsql.lock` を読む
- **THEN** `url` は `postgresql-<version>-windows-x64-binaries.zip` で終わる

#### Scenario: 小さい版を上げても、大きい版と実行ファイルと許諾の置き場は変わらない
- **WHEN** 確かめの台本が、比べる元の版と今の `tools/release/pgsql.lock` を読む
- **THEN** `version` の `.` の前・`executables`・`license`・`license_destination` は元の版と同じ

#### Scenario: lock の DLL の一覧は、zip の実行ファイルから辿れる同梱の DLL と一致する
- **WHEN** 確かめの台本が、lock の zip を落として展開し、`executables` の実行ファイルから `x86_64-w64-mingw32-objdump -p` の `DLL Name:` を辿って、zip の `bin` にある DLL の集まりを作る（Windows と VC の実行時の DLL は数えない）
- **THEN** その集まりは lock の `dlls` と同じである

#### Scenario: 同梱の版が最新の minor なら、遅れの検査は通る
- **WHEN** 確かめの台本が、大きい版の最新 minor を lock の小さい版とする版の一覧の写し（`PG_VERSIONS_URL`）と、EDB の写し（`PG_EDB_URL_BASE`。どちらも `file://`）で `tools/check-pg-minor.sh` を走らせる
- **THEN** rc=0 で終わる

### Requirement: 小さい版を上げる前に使っていた DB の置き場を、上げた版がそのまま使い、前の版に戻しても使える

WHEN 同梱の PostgreSQL が同じ大きい版の中で小さい版を上げるとき、THE SYSTEM SHALL 前の小さい版で作り、サーバの移行を当てて記録を入れた DB の置き場を、作り直さず・移さずに新しい小さい版で起こし、同じ中身を返す。
WHEN 新しい小さい版で記録を足した後に前の小さい版へ戻すとき、THE SYSTEM SHALL 同じ置き場を前の小さい版で起こし、足した記録を含めて返す。
WHEN 新しい小さい版の `pg_dump` で取った退避を、前の小さい版の `pg_restore` で空の DB に戻すとき（インストーラの戻しの道）、THE SYSTEM SHALL 退避を取ったときと同じ中身を返す。
導出元: CH26

#### Scenario: 前の小さい版で移行を当てた置き場を、新しい小さい版が同じ中身で使う
- **WHEN** 確かめの台本が、使い捨ての置き場を前の小さい版で作ってサーバの移行を当て、表に行を入れてから止め、同じ置き場を新しい小さい版で起こす
- **THEN** 新しい小さい版は起き、DB の中身は前の小さい版で起きていたときと同じである

#### Scenario: 新しい小さい版で移行をもう一度当てても、足す移行は無い
- **WHEN** 確かめの台本が、上の新しい小さい版の DB にサーバの移行をもう一度当てる
- **THEN** rc=0 で終わり、当てた移行の数は変わらない

#### Scenario: 新しい小さい版で足した記録を、前の小さい版に戻しても読める
- **WHEN** 確かめの台本が、新しい小さい版で表に 1 行足してから止め、同じ置き場を前の小さい版で起こす
- **THEN** 前の小さい版は起き、DB の中身は新しい小さい版で行を足した後と同じで、足した行がある

#### Scenario: 新しい小さい版で取った退避を、前の小さい版が戻せる
- **WHEN** 確かめの台本が、新しい小さい版の `pg_dump` で（インストーラの退避と同じ形式で）退避を取り、前の小さい版の空の DB に前の小さい版の `pg_restore` で戻す
- **THEN** `pg_restore` は rc=0 で終わり、戻した DB の中身は退避を取ったときと同じである（CHECK 制約の行で、同じ `AND` の連なりの中の `AND` の括弧の入れ子を平らにしてから比べる。`pg_restore` が式を読み直す表記の違いで、意味は同じ）

#### Scenario: 退避の戻しの比べは、括弧の入れ子のほかの違いを同じとみなさない
- **WHEN** 確かめの台本の退避の戻しの比べに、CHECK 制約の行の同じ `AND` の連なりの括弧の入れ子だけが違う 2 つの平文と、それ以外（式の値・式の演算子・`AND` と `OR` の組み替え・CHECK 制約の外の行）が 1 か所違う 2 つの平文を渡す
- **THEN** 前者は同じと判定し、後者はどれも違うと判定する

### Requirement: 同梱の PostgreSQL の lock を変える PR では、変える前の lock で組んだ試験の zip から今の lock の zip への更新と戻しを Windows で通す

WHEN PR の差分（PR の base との分岐点から PR の head まで）が `tools/release/pgsql.lock` を変え、分岐点の lock と PR の lock の大きい版が同じとき、THE SYSTEM SHALL CI の Windows の組み立てで、更新の試験の古い側の zip（`package-windows-test-old`）だけを分岐点の lock で組み、新しい側の zip（`package-windows-test-new`）とほかの試験の zip は PR の lock で組み、更新の適用の試験の job で、古い側を入れた上での新しい側への更新と、移行が落ちたときの古い側への戻しを、今の更新の試験の Scenario 群（`tools/release/update-apply-install.sh`）で通す。
IF PR の差分が lock を変えたのに、分岐点の lock が取れないか、分岐点の lock と大きい版が違う THEN THE SYSTEM SHALL 古い側を組まずに CI を落とす（大きい版を上げる道は大きい版を上げる Story が扱う）。
WHEN PR の差分が lock を変えないか（base の側だけが lock を変えた古い枝を含む）、PR でない run のとき、THE SYSTEM SHALL 分岐点の lock を読まず、試験の zip を今のまま全部 PR の lock で組む。
WHEN 古い側を分岐点の lock で組んだ run では、THE SYSTEM SHALL 組んだ後、保存する前と、前の組み立てを使い回したときの両方で、古い側の zip が同梱する PostgreSQL の版が分岐点の lock の版で、新しい側の zip の版が PR の lock の版であることを確かめ、違えば CI を落とし、版の組を出力に出す。
THE SYSTEM SHALL この判定と確かめを Windows の runner の bash（bash・git・unzip・sha256sum）で動かし、lock の改行の違い（LF と CRLF）だけでは中身が違うと判定しない。
導出元: CH26（本人の決定 R2 = C）

#### Scenario: PR の差分が lock を変えたら、変えたと判定して分岐点を示す
- **WHEN** 確かめの台本が、分岐点の後に lock の版を `17.6-1` から `17.12-1` へ変えた commit を head とする使い捨ての git の木で、PR の差分が lock を変えたかを判定する
- **THEN** 変えたと判定し、分岐点の commit を示す

#### Scenario: base の側だけが lock を変えた古い枝は、変えたと判定しない
- **WHEN** 確かめの台本が、分岐点の後に base の側だけが lock を変え、head の側は lock を変えていない使い捨ての git の木で、PR の差分が lock を変えたかを判定する
- **THEN** 変えていないと判定する

#### Scenario: 中身が違い大きい版が同じ前の lock なら、古い側を前の lock で組むと判定する
- **WHEN** 確かめの台本が、版 `17.6-1` の前の lock と版 `17.12-1` の今の lock を比べる
- **THEN** rc=0 で、古い側を前の lock で組むと判定する

#### Scenario: 改行だけが違う 2 つの lock は、同じ中身と判定する
- **WHEN** 確かめの台本が、同じ lock の LF の写しと CRLF の写しを比べる
- **THEN** rc=0 で、同じ中身と判定する

#### Scenario: 前の lock と大きい版が違えば、古い側を組まずに落ちる
- **WHEN** 確かめの台本が、版 `16.4-1` の前の lock と版 `17.12-1` の今の lock を比べる
- **THEN** rc≠0 で、出力に `16` と `17` がある

#### Scenario: 組んだ zip の同梱の版を、許諾の文から読む
- **WHEN** 確かめの台本が、`THIRD-PARTY-NOTICES.txt` の PostgreSQL の節に `version: 17.6-1` を持つ使い捨てのサーバの zip から同梱の版を読む
- **THEN** rc=0 で `17.6-1` を出す

#### Scenario: 許諾の文に PostgreSQL の版が無い zip では、版を読めずに落ちる
- **WHEN** 確かめの台本が、`THIRD-PARTY-NOTICES.txt` に PostgreSQL の節が無い使い捨てのサーバの zip から同梱の版を読む
- **THEN** rc≠0 で終わる

#### Scenario: 古い側と新しい側の zip が前と今の lock の版なら、確かめは通って版の組を出す
- **WHEN** 確かめの台本が、版 `17.6-1` の前の lock・版 `17.12-1` の今の lock・同梱の版が `17.6-1` の古い側の zip・`17.12-1` の新しい側の zip で、試験の zip の版を確かめる
- **THEN** rc=0 で、出力に `17.6-1 → 17.12-1` がある

#### Scenario: 古い側の zip が前の lock の版でなければ、確かめは落ちる
- **WHEN** 確かめの台本が、上と同じ 2 つの lock と、同梱の版がどちらも `17.12-1` の古い側と新しい側の zip で、試験の zip の版を確かめる
- **THEN** rc≠0 で終わる

#### Scenario: CI の定義は、lock を変えた PR でだけ前の lock を取り、古い側だけを置き換えて組んで戻す
- **GIVEN** この repo の CI の定義
- **WHEN** 確かめの台本が、変更の判定の job と Windows の配布物の job の手順を読む
- **THEN** 前の lock を取る手順は、PR の差分が lock を変えたと判定された run でだけ走り、鍵を出す手順より前にあり、試験の zip を組む手順は古い側を組む間だけ lock を前の lock で置き換え、組んだ後に戻す

#### Scenario: CI の定義は、試験の zip の版を、保存の前と使い回した run の両方で確かめる
- **GIVEN** この repo の CI の定義
- **WHEN** 確かめの台本が、Windows の配布物の job の手順を読む
- **THEN** 試験の zip の版の確かめは、組み立ての手順の中（保存の前）と、保存の手順の後の、引けたかどうかに依らず走る手順の 2 か所にある

#### Scenario: CI の定義の形が 1 つでも崩れると、形の確かめは落ちる
- **WHEN** 確かめの台本が、上の 2 つの形のどれか 1 つを崩した CI の定義の写し（前の lock を取る手順を鍵の手順の後へ動かす・判定に依らず走らせる・古い側のほかも置き換える・置き換えを戻さない・保存の前の版の確かめを消す・使い回したときの版の確かめを引けなかったときだけにする・鍵に前の lock を渡さない）で形を確かめる
- **THEN** どの写しでも rc≠0 で終わる

### Requirement: main の commit には、CI が通り、前の番号から製品が変わったときだけ次の番号を付ける

WHEN main への push の CI の run が成功で終わる THE SYSTEM SHALL その run の commit に、前に番号を付けた commit からの差分が製品（`docs/`・`openspec/`・名前が `.md` で終わるファイル以外。道具・CI・試験を含む）に触れていれば、次の番号を 1 つ付ける。
THE SYSTEM SHALL 差分が `docs/`・`openspec/`・`*.md` だけの commit には番号を付けない。
THE SYSTEM SHALL 前の番号の commit との差分が空の commit（間の変更が戻され、木が同じ）には番号を付けない（製品は変わっていない）。
THE SYSTEM SHALL 取り消された・落ちた run の commit には番号を付けない。その commit の中身は、後で番号が付く子孫の commit の番号に入る（番号は前の番号から 1 つ進む）。
THE SYSTEM SHALL 番号の付いていない commit で、番号を付けた commit の祖先（main の first-parent の上で、それより前の commit）には、後からその run が成功しても番号を付けない。
THE SYSTEM SHALL 1 つの commit に番号を 2 つ付けず、既に番号の印がある commit の run を走らせ直したときは、それが最新の番号でなくても、付けた番号のまま返す（欠けた配布物の続きを置く）。
IF 番号の印がまだ 1 つも無い THEN THE SYSTEM SHALL 製品が変わったかを、その commit の first-parent の親からの差分で決める。
THE SYSTEM SHALL main に commit を積まずに番号を付ける（番号を記録するのに main のファイルを書き換えない）。
THE SYSTEM SHALL PR の run・fork の run・main 以外の枝の run では番号を付けない（PR の組み立ては自分の番号を持たない）。

導出元: FR-134。deep.md Q1（答え待ち・推奨: CI が通り、前の番号から製品が変わった commit に付ける）・Q6（差分が空の commit に番号を付けない）・D4（仮）。premises P2・P3・P12・P13。review/deep.md R1・R2。
「製品が変わった」の見分けは、PR の CI が配る形の組み立てを走らせるかの判定（`tools/release/changes.sh code`）と同じにする。

#### Scenario: 製品に触れた merge の commit の run が成功すると、次の番号が付く
- **GIVEN** 番号 `0.2.0` を付けた commit の後に、`crates/server/src/lib.rs` に触れる merge を 1 つ足した main の木
- **WHEN** その merge の commit の run が成功で終わったとして、番号付けの判定を走らせる
- **THEN** 判定はその commit に番号 `0.2.1` を付けると返す

#### Scenario: 文書だけの merge の commit には番号を付けない
- **GIVEN** 番号 `0.2.0` を付けた commit の後に、`docs/` と `openspec/` だけに触れる merge を 1 つ足した main の木
- **WHEN** その commit の run が成功で終わったとして、番号付けの判定を走らせる
- **THEN** 判定は番号を付けないと返す

#### Scenario: 前の番号の commit と差分が空の commit には番号を付けない
- **GIVEN** 番号 `0.2.1` を付けた commit の後に、`crates/server/src/lib.rs` に触れる merge B（run は取り消された）と、B を戻す revert の merge C を順に足した main の木
- **WHEN** C の run が成功で終わったとして、番号付けの判定を走らせる
- **THEN** 判定は番号を付けないと返す（`0.2.1` の commit と C の差分は空）

#### Scenario: 道具だけの merge の commit にも番号が付く
- **GIVEN** 番号 `0.2.0` を付けた commit の後に、`tools/lanes.json` だけに触れる merge を 1 つ足した main の木
- **WHEN** その commit の run が成功で終わったとして、番号付けの判定を走らせる
- **THEN** 判定はその commit に番号 `0.2.1` を付けると返す

#### Scenario: 取り消された merge の中身は、後の文書だけの merge の番号に入る
- **GIVEN** 番号 `0.2.0` を付けた commit の後に、製品に触れる merge A（run は取り消された）と、文書だけの merge B を順に足した main の木
- **WHEN** B の run が成功で終わったとして、番号付けの判定を走らせる
- **THEN** 判定は B に番号 `0.2.1` を付けると返し、A には番号を付けない

#### Scenario: 番号を付けた commit の祖先の run が後から成功しても、番号を付けない
- **GIVEN** 製品に触れる merge A と B を順に足し、B に番号 `0.2.1` を付けた main の木
- **WHEN** A の run を走らせ直して成功で終わったとして、番号付けの判定を走らせる
- **THEN** 判定は番号を付けないと返す

#### Scenario: 同じ commit の run を走らせ直しても、番号は変わらない
- **GIVEN** commit B に番号 `0.2.1` を付けた main の木
- **WHEN** B の run を走らせ直して成功で終わったとして、番号付けの判定を走らせる
- **THEN** 判定は B の番号 `0.2.1` を返し、新しい番号を付けない

#### Scenario: 欠番の commit を走らせ直すと、後の番号が付いていても、その番号を返す
- **GIVEN** commit A に番号 `0.2.1` の印を付けたが組み立てを置けず、その後の commit B に番号 `0.2.2` を付けた main の木
- **WHEN** A の run を走らせ直して成功で終わったとして、番号付けの判定を走らせる
- **THEN** 判定は A の番号 `0.2.1` を返し、新しい番号を付けない

#### Scenario: 番号の印が無い木では、文書だけの merge に番号を付けない
- **GIVEN** 番号の印が 1 つも無く、最後の commit が `docs/` だけに触れる merge の main の木
- **WHEN** その commit の run が成功で終わったとして、番号付けの判定を走らせる
- **THEN** 判定は番号を付けないと返す

#### Scenario: 番号を付けても main の commit は増えない
- **GIVEN** 製品に触れる merge を 1 つ足した main の木
- **WHEN** 番号付けの判定と記録を走らせる
- **THEN** main の HEAD の commit は走らせる前と同じで、記録は番号の印だけ

#### Scenario: main の push の成功した run だけが番号付けを起こす
- **WHEN** 番号付けの workflow を読む
- **THEN** 番号付けは CI の workflow の run が終わったときに起き、その run が main への push で、この repo の枝から走り、成功で終わったときだけ先へ進む条件を持つ

### Requirement: 番号は、左の数字を本人のファイルから読み、真ん中と右の数字を機械が決める

THE SYSTEM SHALL 番号を `<左>.<真ん中>.<右>` の 3 つの数字にし、左の数字を repo のファイル `tools/release/MAJOR`（数字 1 つ。本人が PR で変える）から読む。
THE SYSTEM SHALL 次の番号を、前に付けた番号（番号の印のうち最も大きいもの）から次のとおり決める:
(1) まだ番号が 1 つも無ければ `<左>.2.0`（今の形で使った 0.1.0・0.1.1 より大きいところから始める）、
(2) 左の数字のファイルの値が前の番号の左より大きければ `<左>.0.0`、
(3) 前の番号の commit を除き、番号を付ける commit を含む main の first-parent の commit のうちに、確認バッチの merge（枝 `verify/` の PR の merge）が 1 つでもあれば、真ん中を 1 上げて右を 0 にする、
(4) どれでもなければ右を 1 上げる。
IF 左の数字のファイルの値が前の番号の左より小さい・数字 1 つでない THEN THE SYSTEM SHALL 番号を付けずに止まり、理由を示す。
IF 次の番号の真ん中が 999 を超える・右が 9,999 を超える・左が 209 を超える THEN THE SYSTEM SHALL 番号を付けずに止まり、超えた数字を示す（携帯の versionCode に収まらない番号を作らない）。
THE SYSTEM SHALL 一度付けた番号を、別の commit に付けない（付けた番号の組み立てが落ちても、その番号を次の commit に回さない）。
IF 番号付けの判定を走らせる木が浅い THEN THE SYSTEM SHALL 番号を付けずに止まり、出力に「履歴が浅い」を示す。
THE SYSTEM SHALL 次の番号を、番号の印と左の数字のファイルと main の履歴だけから決める（付けた番号を数え直さない）。

導出元: FR-134, NFR-25, FR-104。deep.md Q3（答え待ち・推奨: 確認バッチが入ったら上げる）・D5。premises の C2・C3・C4・C5・P3・P14。review/deep.md R10・R11。

#### Scenario: 最初の番号は 0.2.0
- **GIVEN** 左の数字のファイルが `0` で、番号の印が 1 つも無い main の木
- **WHEN** 製品に触れる merge の commit に番号付けの判定を走らせる
- **THEN** 判定は番号 `0.2.0` を返す

#### Scenario: 間に確認バッチの merge が無ければ、右の数字が 1 上がる
- **GIVEN** 番号 `0.2.3` の後に、枝 `fix/x` の PR の merge だけを足した main の木
- **WHEN** その merge の commit に番号付けの判定を走らせる
- **THEN** 判定は番号 `0.2.4` を返す

#### Scenario: 間に確認バッチの merge があれば、真ん中が上がり右が 0 に戻る
- **GIVEN** 番号 `0.2.3` の後に、枝 `verify/2026-11-23` の PR の merge と、文書だけの merge を順に足した main の木
- **WHEN** 文書だけの merge の commit に番号付けの判定を走らせる
- **THEN** 判定は番号 `0.3.0` を返す

#### Scenario: 左の数字のファイルを上げると、真ん中と右が 0 になる
- **GIVEN** 番号 `0.7.12` の後に、左の数字のファイルを `1` に変える merge を足した main の木
- **WHEN** その merge の commit に番号付けの判定を走らせる
- **THEN** 判定は番号 `1.0.0` を返す

#### Scenario: 左の数字のファイルを下げると、番号を付けずに止まる
- **GIVEN** 番号 `1.0.3` の後に、左の数字のファイルを `0` に変える merge を足した main の木
- **WHEN** その merge の commit に番号付けの判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、左の数字が前の番号より小さいことを示し、番号を返さない

#### Scenario: 確認バッチの merge 自身の番号は、真ん中が上がる
- **GIVEN** 番号 `0.2.3` の後に、枝 `verify/2026-11-23` の PR の merge だけを足した main の木
- **WHEN** その merge の commit に番号付けの判定を走らせる
- **THEN** 判定は番号 `0.3.0` を返す

#### Scenario: 前の番号の commit が確認バッチの merge でも、次は右が上がる
- **GIVEN** 枝 `verify/2026-11-23` の PR の merge に番号 `0.3.0` を付け、その後に `tools/lanes.json` だけに触れる merge を足した main の木
- **WHEN** 後の merge の commit に番号付けの判定を走らせる
- **THEN** 判定は番号 `0.3.1` を返す

#### Scenario: 真ん中か左が上限を超える番号は付けない
- **GIVEN** 番号 `0.999.4` の後に確認バッチの merge を足した main の木と、番号 `0.2.0` の後に左の数字のファイルを `210` に変える merge を足した main の木
- **WHEN** それぞれの merge の commit に番号付けの判定を走らせる
- **THEN** どちらも判定は 0 でない終了コードで終わり、超えた数字を示し、番号を返さない

#### Scenario: 左の数字のファイルが数字 1 つでなければ、番号を付けずに止まる
- **GIVEN** 左の数字のファイルが `0.1` の main の木
- **WHEN** 製品に触れる merge の commit に番号付けの判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、番号を返さない

#### Scenario: 携帯の versionCode に収まらない番号は付けない
- **GIVEN** 番号 `0.2.9999` の後に、製品に触れる merge を足した main の木
- **WHEN** その merge の commit に番号付けの判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、右の数字が上限を超えることを示し、番号を返さない

#### Scenario: 組み立てが落ちた番号は、次の commit に回さない
- **GIVEN** commit A に番号 `0.2.1` の印を付けたが、その番号の組み立てを置けなかった main の木に、製品に触れる merge B を足した
- **WHEN** B に番号付けの判定を走らせる
- **THEN** 判定は番号 `0.2.2` を返す

#### Scenario: 浅い木では、番号付けの判定は通らない
- **GIVEN** 番号の印を持つ main の木を、深さ 1 で clone した木
- **WHEN** 番号付けの判定を走らせる
- **THEN** 終了コードは 0 でなく、出力に「履歴が浅い」を含み、番号を返さない

### Requirement: 番号を付けた組み立ては、番号の印と配布元の下書きのリリースに残し、上書きしない

WHEN 番号を付ける THE SYSTEM SHALL 組む前に、その commit を指す番号の印 `build-<番号>` を配布元に作り（同じ名前の印が既にあれば作らず、別の commit を指していれば止まる）、その後で、その commit から版番号に番号を渡して 4 つの配布物（サーバの Windows 向けと Linux 向け・携帯の APK・PC の収集アプリ）と、署名していない携帯の APK を組む。署名していない APK は、debug の鍵で署名した APK と同じ組み立ての印と versionCode を持つ。
THE SYSTEM SHALL 下書きに置く配布物の名前を、版の所を `<番号>-build` にした形にする: `ashiato-server-<番号>-build-windows-x86_64.zip`・`ashiato-server-<番号>-build-linux-x86_64.tar.gz`・`ashiato-collector-<番号>-build.apk`（debug の鍵）・`ashiato-collector-<番号>-build-unsigned.apk`・`ashiato-collector-windows-<番号>-build-x86_64.zip`。今の更新の確認は、この名前を候補に数えない（下書きが公開されても、入っている機器に「更新あり」が出ない）。
THE SYSTEM SHALL 置く前に配布物の検査（組み立ての印・`.dirty`・資格情報・名前・版番号）を通し、落ちれば配布元へ何も書かない。
THE SYSTEM SHALL 組んだ配布物を、印 `build-<番号>` の下書き（draft）のリリース 1 つに置き、説明文に `ashiato-build: <番号> <commit の 40 桁>` の行を書く。下書きは公開せず、印 `v*` を作らない。
IF 同じ番号の下書きの説明文の commit が、置こうとする commit と違う THEN THE SYSTEM SHALL 何も置かずに止まる。
THE SYSTEM SHALL 下書きを作るときに、説明文に `ashiato-built-at: <UTC の日時>` の行を書く。
THE SYSTEM SHALL 番号を付けた組み立てを、番号ごとに 1 つの下書きに残す。この Requirement の名前の「残し」は、番号の印と下書きのリリース（説明文を含む）を指す。正式版かベータ版のラベルを一度も付けていない番号の下書きの配布物は、消す手順の Requirement（「正式版かベータ版のラベルを一度も付けていない番号の下書きは、90 日を過ぎると配布物を消し、…」）の日数と条件で消す。ラベルを付けた番号の下書きは消さない。
WHEN 同じ番号の下書きに決めた配布物が揃っている THE SYSTEM SHALL 何も組み直さず、何も置き直さない（置いた配布物を上書きしない）。揃っていなければ、欠けた配布物だけを同じ commit から組んで足す。ただし説明文に `ashiato-pruned:` の行のある下書き（消した番号）には、何も組まず、何も置かない。
THE SYSTEM SHALL 番号を付けた組み立てに、CI のキャッシュの前の組み立てを使い回さず、番号を付けた組み立てを CI のキャッシュに保存しない。
THE SYSTEM SHALL 番号の印 `build-*` を、配った印（`v[0-9]*`）にも開発版の印にも数えない。
THE SYSTEM SHALL 番号を付ける job にだけ配布元へ書く権限を与え、その job は配布元の公開と印 `v*` の操作をしない。
WHEN 番号付けの実行が終わる THE SYSTEM SHALL その実行の成果物の 1 つずつに、出どころの証明（GitHub の artifact attestations）を付ける。証明は、配布物の名前と SHA-256・証明を付けた workflow（`.github/workflows/attest.yml`）と枝・番号の commit（番号付けの実行の題 `number <commit の 40 桁>`）を持つ。
THE SYSTEM SHALL 証明を付ける workflow を番号付けと別にし、証明を作る権限を持つ job で、リポジトリのコードを取り出さず、走らせない。

導出元: FR-134, FR-104。premises の C1・C2・C5・C6・C8・P1・P4・P5・P16。D1（仮）・D2（仮）・D7。review/deep.md R3・R6・R7・R9。
CI の成果物は 90 日で消える（P1）ので、番号の組み立ては CI の成果物でなく配布元の下書きに残す。消し方は札を作る ST62 で決めた（下の ★ ST62）。
★ ST62: 本人がラベルの無い番号の下書きを 90 日で消すと決めた（深掘り Q2。FR-135 ★ 2026-12-03。ST62 の D8・D19・D20（仮））。消す日の数え方のために下書きに作った日時の行を書き、消した番号を組み直さない。下書きの配布物の名前を `<番号>-build` の形にした（ST62 の premises の C2・P17・P18・review/spec.md R1・R7・R8・D6（仮））。旧い名前は正式版と同じ `ashiato-collector-<番号>.apk` などと `ashiato-collector-<番号>-unsigned.apk` で、下書きを公開にすると今の更新の確認が正式版の更新として読んだ。
★ 2026-12-28: 出どころの証明を足した（配布物の出どころを署名の前に確かめるため。証明を付けて署名の前に照らす所は本人の言葉（作り始めてよい。2026-12-28。#645 のコメント）。細かい形は AI が決めた）。証明を付け始める前の番号には証明が無く、ラベルを付けられない（ここは AI が決めた）。

#### Scenario: 出どころの証明を付ける workflow は、決まった形だけを許す
- **GIVEN** 証明を付ける workflow に、コードの取り出し・命令の手順・ほかの起こし方・広い権限・版を commit で固定しない action のどれかを足すか、番号付けの実行だけを受ける条件を外した偽の木
- **WHEN** workflow の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる。手を加えない木では通る

#### Scenario: 番号の印を作る手順は、印を作る要求だけを出す
- **GIVEN** 印 `build-0.2.1` の無い偽の配布元
- **WHEN** commit C に番号 `0.2.1` の印を作る手順を走らせ、続けて同じ手順をもう一度走らせる
- **THEN** 1 回目は C を指す印 `build-0.2.1` を作る要求だけを出し、2 回目は要求を 1 つも出さずに終了コード 0 で終わる

#### Scenario: 番号を付けると、下書き 1 つに配布物を置く要求だけを出す
- **GIVEN** commit に番号 `0.2.1` の印があり、その番号で組んだ 4 つの配布物と署名していない携帯の APK がある置き場
- **WHEN** 番号の組み立てを置く手順を、偽の配布元に向けて走らせる
- **THEN** 手順は印 `build-0.2.1` の下書きのリリースを 1 つ作って、`0.2.1-build` の名前の 5 つの配布物（`ashiato-collector-0.2.1-build-unsigned.apk` を含む）を置く要求だけを出し、印を作る要求・公開する要求・印 `v*` を作る要求を出さない
- **AND** 下書きの説明文に `ashiato-build: 0.2.1 <commit の 40 桁>` の行がある

#### Scenario: 下書きを作るときに、作った日時の行を書く
- **GIVEN** 印 `build-0.2.1` があり、下書きの無い偽の配布元と、番号 `0.2.1` で組んだ 5 つの配布物の置き場
- **WHEN** 番号の組み立てを置く手順を走らせる
- **THEN** 下書きを作る要求の説明文に、`ashiato-build: 0.2.1 <commit の 40 桁>` の行と `ashiato-built-at: <UTC の日時>` の行がある

#### Scenario: 配布物の検査に落ちた置き場では、配布元へ何も書かない
- **GIVEN** 番号 `0.2.1` の置き場のうち 1 つの組み立ての印が `.dirty` を持つ置き場
- **WHEN** 番号の組み立てを置く手順を、偽の配布元に向けて走らせる
- **THEN** 手順は 0 でない終了コードで終わり、配布元へ書く要求を 1 つも出さない

#### Scenario: 署名していない APK は、debug の鍵の APK と同じ組み立て
- **GIVEN** 番号 `0.2.1` で組んだ `ashiato-collector-0.2.1-build.apk` と `ashiato-collector-0.2.1-build-unsigned.apk`
- **WHEN** 2 つの組み立ての印と versionCode を読む
- **THEN** 2 つは同じ組み立ての印 `0.2.1+<commit の 40 桁>` と同じ versionCode 20001 を持ち、署名していない方は署名を持たない

#### Scenario: 下書きの説明文の commit が違えば、何も置かずに止まる
- **GIVEN** 下書き `build-0.2.1` の説明文が commit A を指す偽の配布元
- **WHEN** commit B で番号 `0.2.1` の組み立てを置く手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、配布元へ書く要求を 1 つも出さない

#### Scenario: 番号を付けた配布物の印は、番号と commit を持つ
- **GIVEN** commit C に番号 `0.2.1` を付けて組んだ 4 つの配布物
- **WHEN** 配布物の検査を版番号 `0.2.1` で走らせる
- **THEN** 4 つの組み立ての印はどれも `0.2.1+<C の 40 桁>` で、`.dirty` を持たない

#### Scenario: 同じ番号の下書きに配布物が揃っていれば、置き直さない
- **GIVEN** 印 `build-0.2.1` の下書きに 5 つの配布物が揃っている偽の配布元
- **WHEN** 同じ commit で番号の組み立てを置く手順を走らせる
- **THEN** 手順は配布物を置く要求も消す要求も出さずに、終了コード 0 で終わる

#### Scenario: 下書きに欠けた配布物があれば、それだけを足す
- **GIVEN** 印 `build-0.2.1` の下書きに、PC の収集アプリの配布物だけが欠けている偽の配布元
- **WHEN** 同じ commit で番号の組み立てを置く手順を走らせる
- **THEN** 手順は PC の収集アプリの配布物を置く要求だけを出し、ほかの配布物を置き直さない

#### Scenario: 番号の印が別の commit を指していれば、何も置かずに止まる
- **GIVEN** 印 `build-0.2.1` が commit A を指す偽の配布元
- **WHEN** commit B で番号 `0.2.1` の組み立てを置く手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、配布元へ書く要求を 1 つも出さない

#### Scenario: 番号の印は、配った印に数えない
- **GIVEN** 配った印 `v*` が 0 個で、番号の印 `build-0.2.0` と `build-0.2.1` だけがある木
- **WHEN** 配った移行の検査と送信契約の版の検査を走らせる
- **THEN** どちらも配った印が 0 個として通る

#### Scenario: 番号付けの workflow は、前の組み立てを使い回さず、書く権限をその job にだけ持つ
- **WHEN** 番号付けの workflow を読む
- **THEN** 配布元へ書く権限（`contents: write`）を持つのは判定の job（下書きを読み、古い下書きを消す）と置く job だけで、印を作る job はデプロイ鍵で印だけを作り、CI のキャッシュから前の組み立てを引く手順も保存する手順も持たず、公開する手順と印 `v*` を作る手順を持たない
- **AND** 組み立ての job は印を作る job の後（`needs`）にある

#### Scenario: 下書きの名前の配布物は、今の更新の確認の候補にならない
- **GIVEN** `0.2.1-build` の名前の 5 つの配布物を持つリリースが、公開リリースの一覧にある
- **WHEN** 入っている版 `0.1.1` のサーバの更新係・PC の収集アプリ・携帯の収集アプリが、その一覧から新しい版を選ぶ
- **THEN** どれも新しい版を見つけない

### Requirement: 番号付けは取り消されずに 1 本ずつ流れ、走らせた run の commit を組む

THE SYSTEM SHALL 番号付けを、main への push の CI と別の流れにし、main への次の push で取り消されないようにする。
THE SYSTEM SHALL 番号を決めて印を作る段を 1 本ずつ流す（同時に 2 つの番号付けが前の番号を読まない）。その順番待ちには、番号付けの条件（main への push・成功・この repo の枝）を満たした run だけが入り、条件を満たさない run は待っている番号付けを取り消さない。待っている番号付けは、後から条件を満たす run が来ても取り消さず、1 本ずつ流す（GitHub が待たせる上限の 100 本まで。CI が遅れて終わった古い commit の run が、待っている新しい commit の番号付けを消さない）。
THE SYSTEM SHALL 判定・印を作る・組み立て・置くを、1 つの順番待ちの中で終わりまで流す（判定と印を作る job が分かれているので、その間に次の番号付けの判定を入れない）。どの job も時間の上限を持つ（1 本が固まって後の番号付けを止め続けない）。
THE SYSTEM SHALL 番号付けで、終わった CI の run の commit を、履歴を全部持つ木で取り出して判定し、組む（main の HEAD を組まない）。

導出元: FR-134。premises の C5・P12・P13・P14。review/deep.md R1・R11。

#### Scenario: 番号付けは、CI と別の、取り消さない 1 本ずつの流れにある
- **WHEN** 番号付けの workflow を読む
- **THEN** その workflow は CI の workflow の外にあり、workflow の単位に同時に走らせない組を持ち、走っているものを取り消す設定を持たない

#### Scenario: 番号付けを起こさない run は、待っている番号付けを取り消さない
- **WHEN** 番号付けの workflow を読む
- **THEN** 同時に走らせない組の名前は、番号付けの条件を満たす run だけが同じ 1 つになり、満たさない run は run ごとの別の名前になる。待っている run は捨てない（`queue: max`）（全部の run を同じ組に入れた偽の workflow と、判定の job だけを組に入れた偽の workflow では、検査が 0 でない終了コードで終わる）

#### Scenario: 番号付けは、終わった run の commit を全部の履歴で取り出す
- **WHEN** 番号付けの workflow を読む
- **THEN** 判定と組み立ての job は、終わった CI の run の commit を、履歴を全部持つ形（`fetch-depth: 0`）で取り出す

### Requirement: main への push の CI は、前に成功した main の run からの差分で出し分ける

WHEN main への push が CI を走らせる THE SYSTEM SHALL 重い job の出し分けを、直前の push からの差分でなく、前に成功で終わった main への push の run の commit からの差分で決める。
IF その commit が見つからない・木から引けない THEN THE SYSTEM SHALL 全部の job を走らせる。
THE SYSTEM SHALL PR の CI の出し分けは今のまま（PR の元の commit からの差分）にする。

導出元: FR-134。deep.md Q1（推奨の「CI が通り」）・D8。premises P12。
取り消された run のコードは、次の main の run が試してから番号が付く（文書だけの merge の run でもコードの job が走る）。

#### Scenario: 取り消された run の後の文書だけの merge でも、コードの job が走る
- **GIVEN** 前に成功した main の run の commit の後に、製品に触れる merge A（run は取り消された）と文書だけの merge B を足した木
- **WHEN** B の push の CI の出し分けを判定する
- **THEN** コードの job と配る形の組み立ての job は走る

#### Scenario: 前に成功した main の run が見つからなければ、全部走らせる
- **GIVEN** 前に成功した main の push の run が 1 つも無い配布元
- **WHEN** main への push の CI の出し分けを判定する
- **THEN** 全部の job が走る

### Requirement: 番号を持たない組み立ては、0.0.x を名乗る

THE SYSTEM SHALL 番号を付けない組み立て（PR の組み立て・手元の組み立て・main の push の CI の組み立て）を、出所の版 `0.0.1` で組む。
THE SYSTEM SHALL CI の更新の試験の組み立てを、`0.0.2`・`0.0.3`・`0.0.4`・`0.0.5` と、その開発版の形（`0.0.2-dev.<日付>`・`0.0.3-dev.<日付>`）で組み、0.1 以上の版番号を名乗らせない。
THE SYSTEM SHALL `0.0.0` をどの組み立ての版番号にも使わない（インストーラが「版を読めない古いサーバ」の互換値に使う）。
THE SYSTEM SHALL CI の配る形の組み立ての job（PR と main の push）に、番号の形の版番号を渡さない（番号を渡すのは番号付けの workflow だけ）。

導出元: FR-134。deep.md Q4（答え待ち・推奨: 本物に使わない 0.0.x（1 以上）を名乗る）・D6。premises P15・P17。review/deep.md R5・R6。

#### Scenario: 版番号を渡さずに組んだ部品の版番号は 0.0.1
- **GIVEN** この repo の木
- **WHEN** 版番号を渡さずに、サーバ・PC の収集アプリ・携帯の収集アプリ・画面を組み立てる
- **THEN** 4 つの組み立ての印の版番号はどれも `0.0.1`

#### Scenario: CI の更新の試験の組み立ては、0.0.x だけを名乗る
- **WHEN** CI の workflow の、更新の試験の組み立ての手順を読む
- **THEN** 組む版番号は `0.0.2`・`0.0.3`・`0.0.4`・`0.0.5`・`0.0.2-dev.20261115`・`0.0.3-dev.20261116` で、真ん中か左の数字が 0 でない版番号は無い

#### Scenario: 配る形の組み立ての job は、番号を版番号に渡さない
- **WHEN** CI の workflow の、配る形の組み立ての job を読む
- **THEN** どの job も `ASHIATO_BUILD_VERSION` を渡さないか、`0.0.` で始まる値だけを渡す（`0.2.0` を渡す偽の ci.yml では、検査が 0 でない終了コードで終わる）

### Requirement: 携帯の versionCode は、番号の 3 つの数字から計算する

THE SYSTEM SHALL 携帯の収集アプリの versionCode を、版番号の 3 つの数字から `左×10,000,000 + 真ん中×10,000 + 右` で計算し、手で付けない。後ろの `-beta.<N>`・`-dev.<YYYYMMDD>` は値に入れない（同じ番号は同じ値）。
THE SYSTEM SHALL 真ん中が 999 を超える・右が 9,999 を超える・左が 209 を超える版番号では、携帯の組み立てを失敗させる（versionCode の桁があふれて順が崩れる・Android の上限 2,100,000,000 を超える）。
THE SYSTEM SHALL この式を、配った携帯の APK の versionCode の付け方として、版をまたいで変えない（Android は小さい versionCode の上書きを拒むので、一度配った付け方より小さい数になる付け方へは戻れない）。
THE SYSTEM SHALL 最初の番号 `0.2.0` の versionCode（20,000）を、前の式で組んだ 0.1.0・0.1.1 の APK の versionCode（10,099・10,199）より大きくする。

導出元: FR-104, FR-105, FR-134。深掘り Q3（推奨）。premises P5・P13。review/deep.md R4。
★ ST61: 式を `左×1,000,000 + 真ん中×10,000 + 右×100 + 末尾` から変えた（deep.md Q2。答え待ち・推奨: 桁を広げる。D3（仮））。番号を自動で進めると右と真ん中が 99 を数か月で超える（ST61 premises P2・P8）。配った APK はまだ無い（ST61 premises P9）ので、変えても上書きできなくなる APK は無い。

#### Scenario: versionCode は版番号の 3 つの数字から決まる
- **WHEN** 版番号 `0.0.1`・`0.2.0`・`0.2.7`・`0.3.0`・`0.250.9999`・`1.0.0` で携帯の versionCode を計算する
- **THEN** それぞれ 1・20000・20007・30000・2509999・10000000 になる

#### Scenario: 後ろに -beta や -dev が付いても、同じ番号は同じ versionCode になる
- **WHEN** 版番号 `0.4.0`・`0.4.0-beta.2`・`0.4.0-dev.20261101`・`0.4.0-dev.20261102` で携帯の versionCode を計算する
- **THEN** どれも 40000

#### Scenario: 最初の番号は、前の式の 0.1.x の APK より大きい
- **WHEN** 版番号 `0.2.0` で携帯の versionCode を計算する
- **THEN** 値は 20000 で、前の式の `0.1.1` の値 10199 より大きい

#### Scenario: 桁を超える版番号では、versionCode の計算が失敗する
- **WHEN** 版番号 `0.1000.0`・`0.1.10000`・`210.0.0` のどれかで携帯の versionCode を計算する
- **THEN** 計算は 0 でない終了コードで終わり、超えた部分が示される

#### Scenario: 桁を超える版番号では、携帯の組み立てが失敗する
- **GIVEN** 出所の版が `0.0.1`、左の数字のファイルが `0` の木
- **WHEN** 版番号 `0.1000.0` を渡して携帯の収集アプリを組み立てる
- **THEN** 組み立ては 0 でない終了コードで終わる

#### Scenario: 組み立てた APK の versionCode は、渡した版番号から計算した値
- **WHEN** 版番号 `0.4.0-beta.2` を渡して携帯の収集アプリを組み立てる
- **THEN** できた APK の versionCode は 40000 で、versionName は `0.4.0-beta.2`

### Requirement: 開発版は、最新の番号の commit が印 nightly と違うときだけ、その commit から携帯の APK を含めて作り直す

THE SYSTEM SHALL 開発版の作り直しを、日本時間の毎日 0:00 に起こす。
WHEN 開発版の作り直しが起きる THE SYSTEM SHALL main の first-parent の上で最も大きい番号を付けた commit（以下「最新の番号の commit」）を選び、印 `nightly` の commit がそれと同じなら何も組まずに終わり、違えば最新の番号の commit から開発版の 3 部品（サーバ・携帯の収集アプリ・PC の収集アプリ）を組んで開発版を作り直す（main の HEAD を組まない）。
THE SYSTEM SHALL 開発版の版番号を `<最新の番号>-dev.<作り直した日の日本時間の YYYYMMDD>` にする。
IF main にまだ番号が 1 つも無い THEN THE SYSTEM SHALL 開発版を組まずに終え、番号がまだ無いことを示す。
WHILE 本人が開発版の公開の設定を入れていない THE SYSTEM SHALL 予定の実行で何も組まず、何も公開せず、印 `nightly` も動かさない（手で起こした作り直しだけが組み、そのときも公開しない）。
THE SYSTEM SHALL 予定の実行が 1 回落ちても、次の回に `nightly` と最新の番号の commit の違いで同じ変更を拾う（日付の窓で「その日の変更」を決めない）。
IF 作り直しの判定を走らせる木が浅い（番号の印と main の祖先の関係を決められない）THEN THE SYSTEM SHALL 判定を通さず、`build=` の行を出さず（何も組まず、何も公開しない）、出力に「履歴が浅い」を示す。
THE SYSTEM SHALL 開発版の携帯の APK を、組み立ての job では署名せずに組み、開発版の Environment の付いた公開の job の中でだけ開発版の鍵で署名する。

導出元: FR-107, FR-106, FR-134。ST52 の深掘り Q5（推奨。開発版の公開は ST53 の後に本人が始める）・premises の C6・P7・P17・review/deep.md R16・D24（仮。review/spec.md R29）。ST54 の premises の C3・C4。
★ ST61: 札の形（ST63）ができるまでの移る間、組む commit を main の HEAD から最新の番号の commit に変え、版番号を出所の版から最新の番号にした（premises の C7・D11。review/deep.md R8）。番号は正式版の印と重ならない（同じ番号は同じ commit）ので、旧い「出所の版の正式版を出した後は組まない」を外した。

#### Scenario: 浅い木では、開発版の作り直しの判定は通らない
- **GIVEN** 開発版の公開の設定が入った配布元で、番号の印を持つ main の木を、深さ 1 で clone した木
- **WHEN** 開発版の作り直しの判定を走らせる
- **THEN** 終了コードは 0 でなく、出力に「履歴が浅い」を含み、`build=` の行は無い

#### Scenario: nightly が最新の番号の commit を指していれば、開発版を作らない
- **GIVEN** 開発版の公開の設定が入った配布元で、印 `nightly` が最新の番号の commit を指し、その後に番号の無い commit が main に足された木
- **WHEN** 開発版の作り直しの判定を走らせる
- **THEN** 判定は「組まない」を返す

#### Scenario: nightly より新しい番号があれば、その番号の commit で開発版を作り直す
- **GIVEN** 開発版の公開の設定が入った配布元で、印 `nightly` の commit の後に番号 `0.4.0` を付けた commit と、番号の無い commit が main に足された木
- **WHEN** 日本時間 2026-11-02 0:00 に開発版の作り直しの判定を走らせる
- **THEN** 判定は「組む」と、組む commit に番号 `0.4.0` の commit を、版番号 `0.4.0-dev.20261102` を返す

#### Scenario: 予定の実行が落ちた次の回に、同じ変更を拾う
- **GIVEN** 開発版の公開の設定が入った配布元で、印 `nightly` の後に main へ番号を付けた commit が足され、その日の作り直しが落ちて `nightly` が動いていない木
- **WHEN** 次の日に開発版の作り直しの判定を走らせる
- **THEN** 判定は「組む」を返す

#### Scenario: 印 nightly がまだ無ければ、作り直す
- **GIVEN** 開発版の公開の設定が入った配布元で、番号を付けた commit があり、印 `nightly` が無い木
- **WHEN** 開発版の作り直しの判定を走らせる
- **THEN** 判定は「組む」を返す

#### Scenario: 番号がまだ無ければ、開発版を組まない
- **GIVEN** 開発版の公開の設定が入った配布元で、番号の印が 1 つも無い main の木
- **WHEN** 開発版の作り直しの判定を走らせる
- **THEN** 判定は「組まない」を返し、番号がまだ無いことが示される

#### Scenario: 公開の設定が入っていなければ、予定の実行は組まずに終える
- **GIVEN** 開発版の公開の設定が入っていない配布元で、番号を付けた commit があり、印 `nightly` が無い木
- **WHEN** 予定の実行として開発版の作り直しの判定を走らせる
- **THEN** 判定は「組まない」と「公開しない」を返す

#### Scenario: 公開の設定が入っていなければ、手で起こした作り直しも公開しない
- **GIVEN** 開発版の公開の設定が入っていない配布元で、番号を付けた commit がある木
- **WHEN** 手で起こした開発版の作り直しの判定を走らせる
- **THEN** 判定は「組む」と「公開しない」を返す

#### Scenario: 公開の設定が無ければ、印 nightly を動かす手順は走らない
- **WHEN** 開発版の作り直しの workflow を読む
- **THEN** 印 `nightly` を動かしリリースを入れ替える job は、公開の設定が `on` のときだけ走る条件を持つ

#### Scenario: 開発版の作り直しの workflow は、判定が返した commit を組む
- **WHEN** 開発版の作り直しの workflow を読む
- **THEN** 組み立ての job は、判定が返した最新の番号の commit を取り出して組み、印 `nightly` を動かす手順もその commit を指す

#### Scenario: 開発版の作り直しの workflow は、携帯の APK を組み、公開の job の中でだけ開発版の鍵で署名する
- **WHEN** 開発版の作り直しの workflow を読む
- **THEN** 携帯の APK を組む手順が組み立ての job にあり、APK に署名する手順は開発版の Environment の付いた公開の job にだけあり、その手順は開発版の鍵の指紋の期待値を開発版の Environment の変数から受け取る。どれかが欠ければ、workflow の検査は 0 でない終了コードで終わる

#### Scenario: 開発版の作り直しは、日本時間の 0:00 に起きる
- **WHEN** 開発版の作り直しの予定を読む
- **THEN** 予定は毎日 UTC 15:00（日本時間 0:00）

### Requirement: 3 つの部品の版番号は、番号か、番号を持たない出所の版から決まる

THE SYSTEM SHALL サーバ（画面を含む）・携帯の収集アプリ・PC の収集アプリの版番号を、組み立てのときに渡された版番号か、渡されなければ根の `Cargo.toml` の `[workspace.package]` の `version`（以下「出所の版」）から決める。
携帯の収集アプリの `versionName` と画面の版番号に、版番号の写しを手で書かない。
THE SYSTEM SHALL 出所の版を `0.0.<N>`（N は 1 以上）の形に限り、それ以外（`0.0.0`・`0.1.0`・後ろに何か付くもの）なら版の検査を落とす（出所の版は番号を持たない組み立ての版。番号は main の番号付けが渡す）。
THE SYSTEM SHALL 組み立ての時に版番号が渡されたときだけ、出所の版の代わりにそれを版番号にする。渡せる版番号は次の 2 つの系に限り、それ以外の値が渡されたら、どの部品の組み立ても版番号を作らずに失敗する:
(1) 番号を持たない版 —— `<出所の版>`・`<出所の版>-beta.<N>`（N は 1〜98）・`<出所の版>-dev.<YYYYMMDD>`、
(2) 番号 —— `<左>.<真ん中>.<右>`・その `-beta.<N>`（N は 1〜98）・その `-dev.<YYYYMMDD>` で、左が左の数字のファイル `tools/release/MAJOR` の値と同じで、`<左>.<真ん中>` が `0.0` でないもの。
THE SYSTEM SHALL 版番号を渡すのに、出所の版を持つファイル（`Cargo.toml`・`Cargo.lock`・携帯の組み立ての設定・画面の木）と左の数字のファイルを書き換えない。
THE SYSTEM SHALL 組み立ての印・版の記録の「当てた組み立ての版番号」・更新の履歴の版・`db_ahead` の行に示す自分の版番号に、同じ組み立ての同じ版番号を使う。
THE SYSTEM SHALL API の契約（`docs/openapi.json`）の版（`info.version`）を、渡した版番号でなく出所の版にする（契約の写しは checked-in で、組み立てごとに変えない）。
組み立ての印を持つのは、サーバ・画面・携帯の収集アプリ・PC の収集アプリの 4 つ（画面はサーバが配るが、印は画面自身が持つ。ST49）で、この Requirement の「部品」はこの 4 つを指す。
THE SYSTEM SHALL 3 部品と画面の版番号の出所を見る検査を持ち、手書きの版番号が残っている・部品ごとの版番号が食い違うときに CI を落とす。

導出元: FR-104（版の出所は 1 つにする —— K3）, NFR-25, FR-134。深掘り Q6（推奨）。premises P10。review/deep.md R12。
★ ST61: 旧い名前は「3 つの部品の版番号は、1 つの出所から決まる」。出所の版を番号を持たない組み立ての版 `0.0.x` にし、番号を左の数字のファイルと番号付けから渡す形にした（deep.md Q4・D6・D9。premises の C4）。旧い本文は「出所の版を MAJOR.MINOR.PATCH に限り MAJOR が 0 でなければ検査を落とす」「渡せる版番号は出所の版の 3 つの形だけ」。
書き換えずに渡すのは、書き換えると組み立ての印が `.dirty` になり、配った版が書いた追記のみの記録の印が、手元で直して組んだものと区別できなくなるため。

#### Scenario: 版番号を渡さない組み立てでは、4 つの部品の版番号が出所の版と同じ
- **GIVEN** 出所の版が `0.0.1` の木
- **WHEN** 版番号を渡さずに、サーバ・PC の収集アプリ・携帯の収集アプリ・画面を組み立てる
- **THEN** 4 つの組み立ての印の版番号はどれも `0.0.1`

#### Scenario: 渡した版番号は、4 つの部品の印に同じ値で入り、印は .dirty を持たない
- **GIVEN** 出所の版が `0.0.1`、左の数字のファイルが `0` の、未 commit の変更の無い木
- **WHEN** 版番号 `0.4.0-beta.2` を渡して、4 つの部品を release で組み立てる
- **THEN** 4 つの組み立ての印はどれも `0.4.0-beta.2+<HEAD の 40 桁>` で、`.dirty` も `.debug` も持たない
- **AND** 組み立ての前と後で、木の `git status --porcelain` は空のまま

#### Scenario: 渡した番号の左の数字が左の数字のファイルと違うと、組み立てが失敗する
- **GIVEN** 出所の版が `0.0.1`、左の数字のファイルが `0` の木
- **WHEN** 版番号 `1.4.0` を渡して組み立てる
- **THEN** 組み立ては 0 でない終了コードで終わり、左の数字のファイルの値と渡した版番号の両方が示される

#### Scenario: 出所の版と違う 0.0.x を渡すと、組み立てが失敗する
- **GIVEN** 出所の版が `0.0.1` の木
- **WHEN** 版番号 `0.0.2` を渡して組み立てる
- **THEN** 組み立ては 0 でない終了コードで終わり、出所の版と渡した版番号の両方が示される

#### Scenario: 決めた形でない版番号を渡すと、組み立てが失敗する
- **GIVEN** 出所の版が `0.0.1`、左の数字のファイルが `0` の木
- **WHEN** 版番号 `0.4.0-rc.1`・`0.4.0-beta.99`・`0.4.0-beta.0`・`0.4.0-dev.2026111`・`0.0.0` のどれかを渡して組み立てる
- **THEN** どれも組み立ては 0 でない終了コードで終わる

#### Scenario: 渡した版番号で組んだサーバの版の記録は、渡した版番号を持つ
- **GIVEN** 版番号 `0.4.0-beta.2` を渡して組み立てたサーバ
- **WHEN** 空の DB に `ashiato-server migrate` を走らせる
- **THEN** 版の記録のどの行も、組み立ての版番号が `0.4.0-beta.2`

#### Scenario: 渡した版番号で組んだサーバが知らない版で止まると、self の行は渡した版番号を持つ
- **GIVEN** 版番号 `0.4.0-beta.2` を渡して組み立てたサーバと、そのサーバの知らない版の記録を 1 行持つ DB
- **WHEN** `ashiato-server migrate` を走らせる
- **THEN** 終了コードは 3 で、標準エラーの `  self: ` の行の版番号は `0.4.0-beta.2`

#### Scenario: 渡した版番号で組んだサーバの更新の履歴の今の版は、渡した版番号で始まる
- **GIVEN** 版番号 `0.4.0-beta.2` を渡して組み立てたサーバ
- **WHEN** 空の DB に `ashiato-server migrate` を走らせる
- **THEN** 更新の履歴の最後の行の今の版は `0.4.0-beta.2+` で始まる

#### Scenario: API の契約の版は、渡した版番号に依らず出所の版
- **GIVEN** 出所の版が `0.0.1` の木
- **WHEN** 版番号 `0.4.0-beta.2` を渡して API の契約を生成する
- **THEN** 契約の `info.version` は `0.0.1`

#### Scenario: 携帯の組み立ての設定に版番号を手で書くと、版の検査が落ちる
- **WHEN** 携帯の組み立ての設定に `versionName = "0.1.0"` の文字の版番号を書いて版の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、手書きの版番号の場所が示される

#### Scenario: 画面の package.json に版番号を書くと、版の検査が落ちる
- **WHEN** `web/package.json` に `version` の欄を書いて版の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる

#### Scenario: 出所の版が 0.0.x でないと、版の検査が落ちる
- **WHEN** 出所の版を `0.1.0`・`1.0.0`・`0.0.0` のどれかにして版の検査を走らせる
- **THEN** どれも検査は 0 でない終了コードで終わる

#### Scenario: 出所の版が MAJOR.MINOR.PATCH の形でないと、版の検査が落ちる
- **WHEN** 出所の版を `0.0.1-beta.1` にして版の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる

#### Scenario: 左の数字のファイルが数字 1 つでないと、版の検査が落ちる
- **WHEN** 左の数字のファイルを `0.1` か空にして版の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる

### Requirement: サーバの Windows の配布物は、中の exe と dll が読み込む DLL を、読む側から見える置き場か Windows に持つ

THE SYSTEM SHALL サーバの Windows の配布物（zip）の中の全部の exe と dll について、読み込みの表（`objdump -p` が `DLL Name:` で出すもの）に載った DLL が、読む側から見える置き場の zip の中にあるか、Windows に入っている DLL の一覧（`tools/release/windows-system-dlls.txt` の名前と `api-ms-win-` で始まる名前）にあることを、配布物の検査で確かめる。
読む側から見える置き場は、zip の根の exe なら zip の根、`pgsql/bin` と `pgsql/lib` の直下の exe と dll なら `pgsql/bin`、それ以外の場所の exe と dll なら自分と同じ置き場とする（`pgsql/lib` の dll が `pgsql/lib` にだけある DLL を読めば落とす）。名前は大文字と小文字を区別せずに比べる。
IF 読み込む DLL がそのどちらにも無い THEN THE SYSTEM SHALL 配布物の検査を落とし、読む側の zip の中の場所と、無い DLL の名前を示す。
IF zip の中の exe か dll を `objdump` が PE（`file format pei-`）として読めない、または遅延読み込みの表を持つ（`objdump -p` は遅延読み込みの DLL の名前を出さない）THEN THE SYSTEM SHALL 飛ばさずに配布物の検査を落とし、そのファイルの場所を示す。PE として読めて読み込みの表を持たない dll（ICU のデータの dll など）は、読み込む DLL が無いものとして通す。
IF 検査を走らせる `objdump` が Windows の PE（`pei-x86-64`）を読めない、または zip にある `pgsql/bin/postgres.exe` から読み込む DLL を 1 つも取れない THEN THE SYSTEM SHALL 配布物の検査を落とす。
THE SYSTEM SHALL ashiato が使わない言語の拡張と、PostgreSQL の拡張を作るときの試験の道具（`pgsql/lib/pgxs/src/test/` の exe）が読む、読む側から見える置き場に無い DLL を、例外の表（`tools/release/dll-import-exceptions.txt`。読む側の zip の中の場所・無い DLL の名前・理由）に載った組に限って通し、表に無い組は落とす。例外の表に `pgsql/lib/` の外の場所の行があれば、配布物の検査を落とす（VC ランタイムの欠けを表で隠さない）。
IF 例外の表の拡張が zip にあり、その拡張がもう表の DLL を読まないか、表の DLL が読む側から見える置き場か Windows の一覧にある THEN THE SYSTEM SHALL 古くなった例外として配布物の検査を落とす。zip に無い場所の行は見ない。
THE SYSTEM SHALL Windows に入っている DLL の一覧に、VC ランタイムの DLL（`vcruntime`・`msvcp`・`concrt` で始まる名前。大文字と小文字を区別しない）を載せない。
THE SYSTEM SHALL サーバの Windows の配布物の `pgsql\bin` に、Visual Studio の再頒布の置き場の `vcruntime140.dll`・`vcruntime140_1.dll`・`msvcp140.dll` を入れ、`THIRD-PARTY-NOTICES.txt` の VC ランタイムの節の `files:` の行に、zip の `pgsql\bin` にある VC ランタイムの DLL と同じ名前の集まりを挙げる。

導出元: CH28（CH21 の Sandbox で、`msvcp140.dll` が読む `VCRUNTIME140_1.dll` が zip に無く、まっさらな Windows でインストールが失敗した）。
Windows の一覧の基準は、まっさらな Windows 10 と 11 とする（要件に版の定めは無い）。
起動した後に名前で読み込む DLL（`LoadLibrary`）は読み込みの表に載らないので、この検査の外とする。

#### Scenario: 組んだ Windows の配布物は、読み込む DLL が全部そろっている

- **WHEN** 配る形で組んだサーバの Windows の配布物に、配布物の検査（`tools/release/check-artifacts.sh`）を当てる
- **THEN** 読み込みの検査は通り、`pgsql/bin` に `vcruntime140.dll`・`vcruntime140_1.dll`・`msvcp140.dll` がある

#### Scenario: 読み込む DLL が置き場か Windows の一覧にあれば、名前の大文字と小文字が揺れても通る

- **GIVEN** 読み込みの表の `KERNEL32.dll`・`VCRUNTIME140.dll`・`api-ms-win-crt-runtime-l1-1-0.dll` を、一覧の `kernel32.dll`・zip の `pgsql/bin/vcruntime140.dll`・`api-ms-win-` の規則で満たし、`pgsql/lib` の dll が `pgsql/bin` の DLL を読み、読み込みの表を持たない dll も入れた偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 読み込みの検査は rc=0 で通る

#### Scenario: msvcp140.dll が読む vcruntime140_1.dll を抜いた zip は、検査で落ちる

- **GIVEN** `pgsql/bin/msvcp140.dll` が `VCRUNTIME140.dll` と `VCRUNTIME140_1.dll` を読み込む偽の zip から、`pgsql/bin/vcruntime140_1.dll` を抜く
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/bin/msvcp140.dll` と `VCRUNTIME140_1.dll` を示す

#### Scenario: 読む DLL が zip にあっても、読む側から見えない置き場なら落ちる

- **GIVEN** zip の根の `ashiato-setup.exe` が `libpq.dll` を読み込み、`libpq.dll` は `pgsql/bin` にだけある偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`ashiato-setup.exe` と `libpq.dll` を示す

#### Scenario: pgsql/lib の dll が pgsql/lib にだけある DLL を読むと落ちる

- **GIVEN** `pgsql/lib/plsample.dll` が `libsample.dll` を読み込み、`libsample.dll` は `pgsql/lib` にだけある偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/lib/plsample.dll` と `libsample.dll` を示す

#### Scenario: Windows の一覧にも zip にも無い DLL を読むと落ちる

- **GIVEN** `pgsql/bin/postgres.exe` が、Windows の一覧にも zip にも無い `libnotbundled.dll` を読み込む偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/bin/postgres.exe` と `libnotbundled.dll` を示す

#### Scenario: PE として読めない exe か dll があれば落ちる

- **GIVEN** `pgsql/bin` に、中身が空の dll・PE でない（ELF の）dll・遅延読み込みの表を持つ dll のどれか 1 つを置いた偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、その dll の場所を示す

#### Scenario: objdump が PE を読めなければ、検査は飛ばさずに落ちる

- **GIVEN** `pei-x86-64` を持たない偽の `objdump` を先に見つける PATH
- **WHEN** 通るはずの偽の zip に配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`objdump` が Windows の PE を読めないと示す

#### Scenario: postgres.exe から読み込みが 1 つも取れなければ落ちる

- **GIVEN** `pgsql/bin/postgres.exe` が読み込みの表を持たない偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/bin/postgres.exe` を示す

#### Scenario: 例外の表の拡張は通り、表に無い組は落ちる

- **GIVEN** 試験用の例外の表に (`pgsql/lib/plfake.dll`, `fakelang.dll`) の組だけを載せ、`pgsql/lib/plfake.dll` と表に無い `pgsql/lib/other.dll` がどちらも `fakelang.dll` を読み込む偽の zip
- **WHEN** 試験用の例外の表で配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/lib/other.dll` を示し、`pgsql/lib/plfake.dll` は示さない

#### Scenario: 例外が要らなくなった拡張があれば落ちる

- **GIVEN** 試験用の例外の表に (`pgsql/lib/plfake.dll`, `fakelang.dll`) を載せ、`pgsql/lib/plfake.dll` があって `pgsql/bin/fakelang.dll` も置いた偽の zip と、`pgsql/lib/plfake.dll` がもう `fakelang.dll` を読まない偽の zip
- **WHEN** 試験用の例外の表で、それぞれに配布物の検査を当てる
- **THEN** どちらも 0 でない終了コードで終わり、古くなった例外として `pgsql/lib/plfake.dll` と `fakelang.dll` を示す

#### Scenario: zip に無い拡張の例外の行は見ない

- **GIVEN** 試験用の例外の表に (`pgsql/lib/plfake.dll`, `fakelang.dll`) を載せ、`pgsql/lib/plfake.dll` を持たない偽の zip
- **WHEN** 試験用の例外の表で配布物の検査を当てる
- **THEN** 読み込みの検査は rc=0 で通る

#### Scenario: Windows の一覧は VC ランタイムの名前を持たない

- **WHEN** 検査の自己試験が `tools/release/windows-system-dlls.txt` を読む
- **THEN** 大文字と小文字を区別せずに、`vcruntime`・`msvcp`・`concrt` で始まる名前は 1 つも無い

#### Scenario: 許諾の一覧に zip の VC ランタイムの名前が欠ければ落ちる

- **GIVEN** `pgsql/bin` に `vcruntime140_1.dll` があるのに、`THIRD-PARTY-NOTICES.txt` の VC ランタイムの `files:` の行が `vcruntime140.dll` と `msvcp140.dll` だけを挙げる偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`vcruntime140_1.dll` を示す

#### Scenario: 許諾の一覧が zip に無い VC ランタイムの名前を挙げれば落ちる

- **GIVEN** `THIRD-PARTY-NOTICES.txt` の VC ランタイムの `files:` の行が、zip に無い `pgsql\bin\concrt140.dll` も挙げる偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`concrt140.dll` を示す

#### Scenario: 根の exe が VC ランタイムを読む文字を持てば、今までどおり落ちる

- **GIVEN** zip の根の `ashiato-server.exe` が、読み込みの表には Windows の DLL だけを持ち、中に `VCRUNTIME140.dll` の文字を持つ偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`ashiato-server.exe` が VC の実行時の DLL を読むと示す

### Requirement: インストールと更新は、毎日の増分に要る DB の設定と写しを取る役割を整える

WHEN インストーラが DB を初めて作る、更新の手順を進める、または同じ版で走らせ直す THE SYSTEM SHALL DB の設定に変更の要約を取る設定（`summarize_wal = on`）が無ければ、今の配布の設定の塊とは別の印（`# ashiato backup settings`）の塊で足す。
THE SYSTEM SHALL 写しを取るだけの役割 `ashiato_backup`（`REPLICATION` と `LOGIN` を持ち、管理者でなく、役割を作れず、どの役割も継がず、記録の表の権限を持たない）が無ければ作る。
THE SYSTEM SHALL `ashiato_backup` の合言葉を OS の暗号の乱数で作り、状態の置き場の `settings\server.json` に書き終えてから、DB の役割を作るか合言葉を替える（途中で落ちても「合言葉はあるのに役割が無い」側に倒れ、走らせ直しで揃う）。
IF `ashiato_backup` があり、`settings\server.json` にその合言葉が無い THEN THE SYSTEM SHALL 新しい合言葉を作って設定に書いてから、役割の合言葉をそれに替える。
THE SYSTEM SHALL 既に `ashiato_backup` と設定の合言葉が揃っていれば、作り直さず上書きしない。
THE SYSTEM SHALL 実行時の役割 `ashiato_app` に `REPLICATION` を与えない。
WHEN 更新の手順か走らせ直しで、管理者として DB に繋ぐために一時の接続の規則で DB を起こした THE SYSTEM SHALL 終わる前に一時の接続の規則のファイルを消し、DB をいつもの接続の規則と待ち受けで起こし直す。
THE SYSTEM SHALL 自分の系統の組の置き場（状態の置き場の `backups\sets`、開発版は `backups\sets-dev`）を、記録の中身が入るフォルダの権限で作る。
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
IF 組の置き場が前からある THEN THE SYSTEM SHALL その持ち主が管理者・SYSTEM・サーバのサービスのアカウント（画面から選んだときにサーバが作った置き場）のどれかで、権限が既定の置き場と同じ項目を持つか、前の版が作った形（受け継がず、サーバのサービスの書きと本人の読みだけ。どちらも、個別のアカウントの読みと実行だけなら足されていてもよい）のときだけ、中のファイルまで既定の置き場と同じ形に閉じてから使い、ほかの持ち主の置き場は、何も変えずに理由を示して rc≠0 で止まる。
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
- **THEN** 親から受け継がず、項目を持つのはサーバのサービスのアカウント（読み書き）と管理者と SYSTEM だけで、インストールした本人・`Users`・`Authenticated Users`・`Everyone` の項目が無い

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
- **THEN** 2 つのサービスのアカウントのほかに書きを持つ項目が無い（設定のフォルダ・`status-reader`・記録の中身が入るフォルダの、管理者と SYSTEM の項目を除く）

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

### Requirement: 本人が承認すると、ラベルを選んだ番号へ動かし、その番号の組み立てを組み直さずに公開する

THE SYSTEM SHALL 正式版（`official`）とベータ版（`beta`）のラベルを動かす操作を、GitHub Actions の手動実行（workflow `label.yml`。入力はラベルと番号）として持つ。起こすのは本人でも、エージェントや操作盤でもよい。run の名前に操作・ラベル・番号を出す。
THE SYSTEM SHALL その操作で、配布元へ書く最初の job を配布用の Environment `release` に置き、本人が承認するまで始めない。記録のタグを作る job と公開する job は、その job が通った後にだけ始める。本人の「操作 1 つ」はこの承認とする。
WHEN 本人が承認し、その番号にまだ公開リリースが無い THE SYSTEM SHALL 番号の下書き（Git タグ `build-<番号>`）の配布物を組み直さずに使い、その番号の公開リリース（Git タグ `v<番号>`）に、下書きと同じ名前で置く。サーバの 2 つと PC の収集アプリの配布物は、下書きと同じファイル（SHA-256 が同じ）を置く。
WHEN その番号に初めてラベルを付ける THE SYSTEM SHALL 下書きの署名していない携帯の APK（`ashiato-collector-<番号>-build-unsigned.apk`）に正式な鍵の署名を 1 回だけ足し、その APK を `ashiato-collector-<番号>-build.apk` の名前で公開リリースに置く。署名を足した APK の、署名のファイル（`META-INF/` の署名と、APK の署名の区画）以外の中身は、署名していない APK と同じにする。
WHEN 既に公開リリースのある番号にラベルを付ける THE SYSTEM SHALL 署名し直さず、配布物を置き直さず足さない（変えるのはラベルの行とリリースの種類だけ）。
THE SYSTEM SHALL 下書きの debug の鍵で署名した APK と、署名していない APK を公開リリースに置かない。
THE SYSTEM SHALL ラベルの操作で、番号の下書きと Git タグ `build-<番号>` を消さず、書き換えない。
IF 書く途中で落ちた THEN THE SYSTEM SHALL 走らせ直したとき、揃っていない所（配布物・署名ファイル・記録のタグ・公開・ラベルの行）だけを足して終える。置いた配布物を上書きしない。
THE SYSTEM SHALL 判定と書き込みの論理をスクリプト（`tools/release/label.sh`）に置き、workflow の YAML に書かない。スクリプトは配布元のリポジトリを引数で受け、使い捨てのリポジトリに向けて走らせられる。
IF スクリプトが印と記録のタグを読み書きする git の配布元が、受けたリポジトリと違う THEN THE SYSTEM SHALL 何も書かずに止まり、違うことを示す（D22（仮）。review/code.md R3・R9）。
THE SYSTEM SHALL Git タグの push で起きる workflow を持たない（記録のタグを打っても、組み立ても公開も起きない）。

導出元: FR-135（札を動かすのは本人の操作 1 つ。組み直さずに配布物にする）・FR-105・FR-104。深掘り Q1（推奨: ラベルを付けるときに署名を足す）・Q2（本人の答え: ラベルの無い番号は 90 日で消す。消すのは D19 の手順だけで、ラベルの操作は消さない）。premises の C2・C3・C5・C7・P2・P3・P4・P16。D4（仮）・D6（仮）・D7（仮）・D8・D15・D17。review/spec.md R10・R17。
★ ST64: 走らせ直しで揃える物に、ラベルを付けた記しの署名ファイル（FR-136 ★ 2026-12-05）を足した（ST64 の design D1・review/spec.md R7）。

#### Scenario: 承認の後に、下書きの配布物を同じファイルのまま公開リリースへ置く
- **GIVEN** 番号 `0.2.5` の下書きに 5 つの配布物が揃い、ラベルがまだどの番号にも無い偽の配布元（偽の `gh`）と、使い捨ての正式な鍵
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を、承認の後の段として走らせる
- **THEN** 公開リリース `v0.2.5` に置く配布物のうち、サーバの 2 つと PC の収集アプリの SHA-256 は、下書きの同じ名前の配布物と同じ

#### Scenario: ラベルの操作は、組み立ての命令を呼ばない
- **GIVEN** 呼ばれたら落ちる偽の `build.sh`・`cargo`・`gradlew` を `PATH` の先に置いた環境
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を、偽の配布元に向けて走らせる
- **THEN** 手順の終了コードは 0 で、偽の組み立ての命令は 1 つも呼ばれていない

#### Scenario: 初めてのラベルで、署名していない APK に正式な鍵の署名を足す
- **GIVEN** 番号 `0.2.5` の下書きと使い捨ての正式な鍵
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** 公開リリースに置く `ashiato-collector-0.2.5-build.apk` の署名の証明書の指紋は使い捨ての正式な鍵のもので、署名のファイル以外の中身（項目の名前と CRC）は `ashiato-collector-0.2.5-build-unsigned.apk` と同じ

#### Scenario: 2 つ目のラベルでは署名し直さず、配布物を置き直さない
- **GIVEN** ラベル `beta` を付けて公開した番号 `0.2.5`（公開リリースに正式な鍵で署名した APK がある）
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** 署名の手順（`sign-apk.sh`）は呼ばれず、配布物を置く要求も消す要求も出ない

#### Scenario: 公開リリースに debug の鍵の APK と署名していない APK を置かない
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を、偽の配布元に向けて走らせる
- **THEN** 公開リリースに置く要求の中に、debug の鍵で署名した APK も、署名していない APK も無い

#### Scenario: ラベルを付けても、番号の下書きとタグは消さない
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かし、続けて番号 `0.2.6` へ動かす手順を、偽の配布元に向けて走らせる
- **THEN** 下書き `build-0.2.5`・`build-0.2.6` と Git タグ `build-*` を消す要求も書き換える要求も出ない

#### Scenario: 書く途中で落ちた後に走らせ直すと、足りない所だけを足す
- **GIVEN** 公開リリース `v0.2.5` に配布物が揃い記録のタグもあるが、公開とラベルの行がまだの偽の配布元
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を走らせ直す
- **THEN** 公開する要求とラベルの行を書く要求だけが出て、配布物を置く要求も記録のタグを打つ要求も出ない

#### Scenario: ラベルの操作のスクリプトは、渡したリポジトリにだけ要求を出す
- **GIVEN** `--repo o/throwaway` を渡した偽の配布元
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** 偽の `gh` が受けた要求はどれも `o/throwaway` を宛先に持ち、記録のタグの push も `o/throwaway` を指す git の配布元へ出る

#### Scenario: git の配布元が渡したリポジトリと違えば、ラベルの操作は何もしない
- **GIVEN** git の配布元が `o/throwaway` を指す作業木
- **WHEN** `--repo o/other` を渡してラベル `beta` を番号 `0.2.6` へ動かす手順を走らせる（判定も同じ）
- **THEN** 手順は 0 でない終了コードで終わり、git の配布元が違うことが示され、配布元へ書く要求は出ない

#### Scenario: ラベルの workflow は、書く job を承認の Environment に置き、論理をスクリプトに置く
- **WHEN** 守りの確かめで `.github/workflows/label.yml` を読む
- **THEN** 手動実行の入力に操作・ラベル（`official` か `beta`）・番号があり、run の名前がその 3 つを持ち、配布元へ書く最初の job は Environment `release` を持ち、記録のタグを作る job と公開する job はその job を `needs` に持ち、手順は `tools/release/label.sh` か `tools/release/number.sh` を呼ぶだけ。そうでなければ確かめは 0 でない終了コードで終わる

#### Scenario: Git タグの push で起きる workflow は無い
- **WHEN** 守りの確かめで `.github/workflows/` の全部の workflow を読む
- **THEN** `on.push.tags` を持つ workflow は無く、`release.yml` は無い。どちらかがあれば確かめは 0 でない終了コードで終わる

### Requirement: ラベルを付けられるのは、main の番号で、下書きに配布物が揃っているものだけ

THE SYSTEM SHALL ラベルを付ける前に、次のすべてを確かめ、1 つでも満たさなければ配布元に何も書かない。
- その番号の Git タグ `build-<番号>` があり、main に直に並ぶ commit（first-parent の上の commit）を指す。それより小さい番号の Git タグのうち main にある物は、全部、その commit より前にある
- 下書き `build-<番号>` の説明文の `ashiato-build: <番号> <commit>` の commit が、タグの commit と同じ
- 下書きに 5 つの配布物（サーバの 2 つ・PC の収集アプリ・debug の鍵の APK・署名していない APK）が揃い、配布物の検査（組み立ての印・`.dirty`・資格情報・名前・版番号・許諾）を通る
- 下書きの 5 つの配布物の 1 つずつに、枝 `main` の `.github/workflows/attest.yml` が、GitHub の用意した runner で、その番号の commit の番号付けの実行に付けた出どころの証明があり、証明の配布物の名前と SHA-256 が手元の物と同じ。証明は、配布物の中身を開く検査より前に照らす
IF 証明が無い・証明の値が 1 つでも違う・証明を読めない THEN THE SYSTEM SHALL その番号にラベルを付けない。
IF 判定を走らせる木が浅い（履歴が途中で切れていて、タグの commit が main の祖先かを決められない）THEN THE SYSTEM SHALL 祖先を見る前に判定を通さず、出力に「履歴が浅い」を示す。
THE SYSTEM SHALL 急ぎの直しを、main で直して次の番号へ正式版のラベルを動かす形で出す。main の祖先でない commit の番号（別の枝の番号）を持たない。

導出元: FR-135・FR-105（急ぎの直しの未決）・FR-134。深掘り Q3（推奨: main で直し、次の番号へ正式版のラベルを動かす）。premises の C6。D9（仮）・D16。review/spec.md R16。
★ 2026-12-28: 出どころの証明を足し、「main の祖先」を「main に直に並ぶ commit」にした（番号が付くのは first-parent の commit だけ。配布物の出どころを署名の前に確かめるため。証明を署名の前に照らす所は本人の言葉（作り始めてよい。2026-12-28。#645 のコメント）。証明の無い番号に付けない所と、commit と番号の順の決まりは AI が決めた）。

#### Scenario: 番号の順と main の commit の順が合わない番号にはラベルを付けない
- **GIVEN** `0.2.5` より前の main の commit を指す Git タグ `build-9.9.9` を持つ使い捨ての木と、さらに前の commit を指す `build-9.9.8` を足した木
- **WHEN** ラベル `beta` を番号 `9.9.9` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、順が合わないことが示され、配布元へ書く要求は出ない

#### Scenario: 出どころの証明が無い・中身・workflow・枝・リポジトリ・runner・commit・名前が違う配布物には、署名も公開もしない
- **GIVEN** 下書きの 5 つのうち 1 つだけ、証明が無いか、中身が 1 バイト違うか、証明の workflow・枝・リポジトリ・runner・commit・配布物の名前のどれかが違う偽の配布元
- **WHEN** 判定の手順と、承認の後の手順を走らせる
- **THEN** どちらも 0 でない終了コードで終わり、署名の手順は呼ばれず、配布元へ書く要求は出ない

#### Scenario: main の祖先でも、main に直に並ばない commit の番号にはラベルを付けない
- **GIVEN** main に merge した枝の途中の commit を指す Git タグ `build-0.2.8` を持つ使い捨ての木
- **WHEN** ラベル `beta` を番号 `0.2.8` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、main に直に並ぶ commit でないことが示される

#### Scenario: 下書きに配布物が欠けた番号にはラベルを付けない
- **GIVEN** 下書き `build-0.2.5` から PC の収集アプリの配布物を除いた偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、欠けた配布物の名前が示され、配布元へ書く要求は出ない

#### Scenario: 下書きの説明文の commit とタグの commit が違う番号にはラベルを付けない
- **GIVEN** 下書き `build-0.2.5` の説明文の commit が、Git タグ `build-0.2.5` の commit と違う偽の配布元
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、配布元へ書く要求は出ない

#### Scenario: 番号の無い番号にはラベルを付けない
- **GIVEN** Git タグ `build-0.2.9` が無い偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.9` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、番号が無いことが示される

#### Scenario: main の祖先でない commit の番号にはラベルを付けない
- **GIVEN** main の祖先でない枝の commit を指す Git タグ `build-0.2.5` を持つ使い捨ての木
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、main の祖先でないことが示される

#### Scenario: 浅い木では、ラベルの判定は通らない
- **GIVEN** Git タグ `build-0.2.5` のある main の木を、深さ 1 で clone し、タグだけを取り寄せた木
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、出力に「履歴が浅い」を含む

### Requirement: 初めてラベルを付けた番号に、消せず動かせない記録のタグを打つ

WHEN ある番号に初めて正式版かベータ版のラベルを付ける THE SYSTEM SHALL その番号の commit を指す注釈つきの Git タグ `v<番号>` を配布元に打つ。タグの説明に、そのとき付けたラベルと日時（UTC）を `ashiato-label: <ラベル> <日時>` の形で持たせる。
THE SYSTEM SHALL 既に記録のタグがある番号には打ち直さない（タグは最初のラベルと日時だけを持つ。後でラベルを動かしても、取り下げても消さない）。
IF 記録のタグ `v<番号>` が既にあり、別の commit を指す THEN THE SYSTEM SHALL 配布元に何も書かずに止まる。
THE SYSTEM SHALL 移行の凍結・送信契約の版・衛星の API の 3 つの検査が「配ったリリース」として数える Git タグ（`v[0-9]*`）を、この記録のタグにする（タグの数え方は変えない）。移行の凍結の検査は、このタグに加えて、本人の機器に入った commit の一覧（`tools/release/owner-installed.txt`）も配った版として数える（「本人の PC に入った 0.1.0 の移行も、配った移行として変えさせない」）。衛星の API の検査は、記録のタグの注釈の日付を、その版を最初に配った日として読む。

導出元: FR-124（正式版として出した契約の版は受け付け続ける。ベータ版を含む）・FR-129・FR-130（版 1 は最初にラベルを付けた番号で閉じる）・FR-95（衛星の 6 か月の起点）。premises の C1・P9。review/deep.md R7。review/spec.md R9。D1（仮）。
★ ST64: 移行の凍結の検査が、記録のタグに加えて本人の機器に入った commit の一覧も数えることを書いた（ST64 の defaults C1・design D9）。

#### Scenario: 初めてのラベルで、ラベルと日時を持つ注釈つきの記録のタグを打つ
- **GIVEN** Git タグ `v0.2.5` の無い使い捨ての配布元（使い捨ての bare の git）
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** 配布元に、番号 `0.2.5` の commit を指す注釈つきの Git タグ `v0.2.5` ができ、その説明に `ashiato-label: beta ` で始まる行がある

#### Scenario: 2 つ目のラベルでは、記録のタグを打ち直さない
- **GIVEN** 説明に `ashiato-label: beta` を持つ記録のタグ `v0.2.5` がある使い捨ての配布元
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** タグ `v0.2.5` の中身（指す commit と説明）は変わらず、タグを作る要求も動かす要求も出ない

#### Scenario: 記録のタグが別の commit を指していれば、何も書かずに止まる
- **GIVEN** 番号 `0.2.5` の commit と違う commit を指す Git タグ `v0.2.5` がある使い捨ての配布元
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、公開リリースを作る要求もラベルの行を書く要求も出ない

#### Scenario: 記録のタグは、配った移行の検査が配ったリリースとして数える
- **GIVEN** 番号 `0.2.5` の commit に記録のタグ `v0.2.5` を持つ使い捨ての木
- **WHEN** その番号にある移行の中身を 1 行変え、配った移行の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、変えた移行の名前と `v0.2.5` が示される

#### Scenario: 記録のタグは、送信契約の版の検査が配ったリリースとして数える
- **GIVEN** 番号 `0.2.5` の commit に注釈つきの記録のタグ `v0.2.5`（送信契約の版 1）を持つ使い捨ての木
- **WHEN** その後に記録に最上位の欄を 1 つ足し、送信契約の版を 1 のまま送信契約の版の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、`v0.2.5` と比べて版が上がっていないことが示される

#### Scenario: 衛星の API の検査は、記録のタグの注釈の日付を最初に配った日として読む
- **GIVEN** commit の日が 2027-01-01 で、注釈の日付が 2027-03-01 の記録のタグ `v0.2.5` を持ち、その版に衛星の API の契約の写しがある使い捨ての木
- **WHEN** 衛星の API の検査の「最初に配った日」を求める
- **THEN** 最初に配った日は 2027-03-01

#### Scenario: ラベルを別の番号へ動かした後も、前の番号の記録のタグは残り、検査が数える
- **GIVEN** ラベル `official` を番号 `0.2.5` に付けた後、番号 `0.2.6` へ動かした使い捨ての配布元と木
- **WHEN** 番号 `0.2.5` にある移行の中身を 1 行変え、配った移行の検査を走らせる
- **THEN** タグ `v0.2.5` は残り、検査は 0 でない終了コードで終わり、`v0.2.5` が示される

### Requirement: 古い番号へラベルを付ける前に、移行を、ラベルのある全番号と main に照らす

WHEN ラベルを番号に付ける THE SYSTEM SHALL 付ける前に、その番号をラベル付きとみなし、既に記録のタグのある全番号と、main の HEAD を相手に、配った移行の検査（名前と中身を変えていないか）を走らせる。新しい番号への初めてのラベルでも同じに走らせる。
IF どれか 1 つの相手と食い違う（その番号にある移行の名前か中身が、記録のタグのある番号か main の HEAD と違う。その番号に無い移行が、その番号より前の記録のタグのある番号にある）THEN THE SYSTEM SHALL 配布元に何も書かずに止まり、食い違った移行の名前と相手の番号を示す。
THE SYSTEM SHALL 送信契約の版の同じ照らし合わせも、付ける前に走らせる（record-envelope の「ラベルを付ける前に、番号の送信契約の形を、ラベルのある全番号と main の HEAD に照らす」）。

導出元: FR-124・FR-129。premises の C6・P9。review/deep.md R1。D2（仮）。
後から古い番号へラベルを付けると、その番号と HEAD の間で中身が変わった移行が配った版に入り、両方を入れた DB が分かれ、main の CI が直す道の無いまま赤になる。断る側は何も公開しないので失わない。

#### Scenario: 中身の違う移行を持つ古い番号には、ラベルを付けない
- **GIVEN** 記録のタグ `v0.2.20` を持つ番号 `0.2.20` と、同じ名前の移行の中身が `0.2.20` と違う古い番号 `0.2.10` を持つ使い捨ての木
- **WHEN** ラベル `beta` を番号 `0.2.10` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、食い違った移行の名前と `v0.2.20` が示され、配布元へ書く要求は出ない

#### Scenario: main の HEAD と移行が食い違う番号には、ラベルを付けない
- **GIVEN** 記録のタグが 1 つも無く、番号 `0.2.5` にある移行の中身を main の HEAD で変えた使い捨ての木
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、食い違った移行の名前が示される

#### Scenario: 移行がそろっている古い番号には、ラベルを付けられる
- **GIVEN** 記録のタグ `v0.2.20` を持つ番号 `0.2.20` と、移行が `0.2.20` と main の HEAD のどちらとも食い違わない古い番号 `0.2.10` を持つ使い捨ての木
- **WHEN** ラベル `beta` を番号 `0.2.10` へ動かす判定の移行の照らし合わせを走らせる
- **THEN** 照らし合わせの終了コードは 0

### Requirement: ラベルがどの番号を指すかは、公開リリースの説明文の行で表す

THE SYSTEM SHALL ラベルがどの番号を指すかを、その番号の公開リリースの説明文の行 `ashiato-labels: <ラベル…>`（空白区切り。`official`・`beta` のどちらか、両方、または空）で表す。
THE SYSTEM SHALL 配布元の公開リリースのうち、`official` を持つものを、一度も正式版のラベルを付けていない間は 0、一度でも付けた後はちょうど 1 つにする。`beta` を持つものは 1 つまでとする。
WHEN ラベルを番号へ動かす THE SYSTEM SHALL 動かす先の公開リリースの行にラベルを足し、前に指していた公開リリースの行からラベルを外す。この行を書くのはラベルの操作の承認の後の job だけとする。
THE SYSTEM SHALL 公開リリースを、一度も `official` を持ったことが無い間は先行公開（pre-release）にし、`official` を足したときに通常のリリースにする。`official` が別の番号へ移っても、通常のリリースのまま戻さない。
THE SYSTEM SHALL 番号の下書きと公開リリースの配布物の名前を、版の所を `<番号>-build` にした形にする（「番号を付けた組み立ては、番号の印と配布元の下書きのリリースに残し、上書きしない」）。今の更新の確認（配布物の名前から版を読み、正式版には先行公開の版を、ベータ版には `beta.` で始まる先行公開の版だけを足す）は、この名前を候補に数えない。
THE SYSTEM SHALL 書いた後に配布元の公開リリースを読み直し、`official` と `beta` の数が上の決まりと合わなければ、0 でない終了コードで終わり、どの公開リリースが食い違っているかを示す。

導出元: FR-105（チャンネルは番号を指す札。同じ番号に 2 つの札が付きうる）・FR-135。premises の C2・P8・P16・P17・P18。review/deep.md R4・R8。review/spec.md R4・R6・R7・R8・R18。D6（仮）。
どの番号を指すかを、今の更新の確認がすでに取っている公開リリースの一覧（説明文を含む）から読める形にする。ラベルを読む更新の確認は ST63 が作る（`docs/handoff/ST63.md`）。0.1.x の機器はラベルの公開リリースを更新に数えないので、新しい番号へは本人が手で入れ替える（ST64）。
★ ST64: 公開リリースに、配布物とは別の署名ファイルを足した（FR-136 ★ 2026-12-05・ST64 の design D1）。

#### Scenario: ラベルを動かすと、前の公開リリースの行から外し、先の行に足す
- **GIVEN** 公開リリース `v0.2.5` の行が `ashiato-labels: official` で、公開リリース `v0.2.6` の行が `ashiato-labels: beta` の偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.6` へ動かす手順を走らせる
- **THEN** `v0.2.5` の行は `ashiato-labels:`（空）に、`v0.2.6` の行は `official` と `beta` の両方を持つ形になる

#### Scenario: 正式版のラベルを持ったことの無い公開リリースは先行公開
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を、偽の配布元に向けて走らせる
- **THEN** 公開リリース `v0.2.5` は先行公開で、置く配布物は `ashiato-server-0.2.5-build-windows-x86_64.zip`・`ashiato-server-0.2.5-build-linux-x86_64.tar.gz`・`ashiato-collector-0.2.5-build.apk`・`ashiato-collector-windows-0.2.5-build-x86_64.zip` の 4 つと、配布物とは別の署名ファイル `ashiato-label-0.2.5-build.sig`

#### Scenario: 正式版のラベルを付けると、通常のリリースにする
- **GIVEN** ベータ版のラベルを付けて公開した番号 `0.2.5`
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** 公開リリース `v0.2.5` を通常のリリースにする要求が出る

#### Scenario: 正式版のラベルが去った公開リリースは、通常のリリースのまま
- **GIVEN** `official` が `v0.2.5`（通常のリリース）を指す偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.6` へ動かす手順を走らせる
- **THEN** `v0.2.5` を先行公開に戻す要求は出ない

#### Scenario: 今の更新の確認は、ラベルを付けた公開リリースを更新に数えない
- **GIVEN** 先行公開の `v0.2.5` と通常のリリースの `v0.2.6`（どちらも `<番号>-build` の名前の 4 つ）を持つ公開リリースの一覧
- **WHEN** 入っている版 `0.1.1` のサーバの更新係・PC の収集アプリ・携帯の収集アプリが、その一覧から新しい版を選ぶ
- **THEN** どれも新しい版を見つけず、「更新あり」にならない

#### Scenario: ベータ版だけを付けた後の読み直しは通る
- **GIVEN** 公開リリースが `v0.2.5`（行は `beta`）の 1 つだけの偽の配布元
- **WHEN** ラベルの行の読み直しを走らせる
- **THEN** 読み直しの終了コードは 0

#### Scenario: 正式版のラベルが 2 つの公開リリースにあれば、読み直しで落ちる
- **GIVEN** 公開リリース `v0.2.5` と `v0.2.6` の両方の行が `official` を持つ偽の配布元
- **WHEN** ラベルの行の読み直しを走らせる
- **THEN** 読み直しは 0 でない終了コードで終わり、`v0.2.5` と `v0.2.6` が示される

#### Scenario: 正式版を付けた後に正式版のラベルがどこにも無ければ、読み直しで落ちる
- **GIVEN** 通常のリリースの `v0.2.5`（一度 `official` を持った）があり、どの公開リリースの行も `official` を持たない偽の配布元
- **WHEN** ラベルの行の読み直しを走らせる
- **THEN** 読み直しは 0 でない終了コードで終わる

### Requirement: ラベルは前の番号へも動かせ、正式版がベータ版を追い越すとベータ版も一緒に動く

THE SYSTEM SHALL ラベルを、今指している番号より前の番号へも動かせるようにする（付ける前の判定は新しい番号と同じに走らせる）。
THE SYSTEM SHALL 前の番号へ動かすときは、判定の要約に「前の番号へ戻す」ことと、今の番号と次の番号を示す。
WHEN 正式版のラベルを、ベータ版のラベルが指す番号より新しい番号へ動かす THE SYSTEM SHALL ベータ版のラベルも同じ番号へ動かし、判定の要約と操作の結果に、ベータ版のラベルも動くことを示す。
WHILE ベータ版のラベルがどの番号も指していない THE SYSTEM SHALL 正式版を動かしてもベータ版のラベルを付けない。
THE SYSTEM SHALL ラベルを外してどの番号も指さない形にする操作を持たない。ベータ版のラベルを経ずに正式版のラベルを付けることは断らない。

導出元: FR-105・FR-135（できる、とするだけで必ずとはしていない）・FR-112。深掘り Q4（推奨: 前の番号へも動かせる）・Q5（推奨: ベータ版のラベルも一緒に動かす）。premises の C8。D10（仮）・D11（仮）。review/spec.md R10・R17。

#### Scenario: 判定の要約は、前の番号へ戻すことと今と次の番号を示す
- **GIVEN** 公開リリース `v0.2.5` と `v0.2.3` があり、`official` が `v0.2.5` を指す偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.3` へ動かす判定を走らせる
- **THEN** 判定の要約に「前の番号へ戻す」と `0.2.5` と `0.2.3` が出る

#### Scenario: 正式版のラベルを前の番号へ戻せる
- **GIVEN** 公開リリース `v0.2.5` と `v0.2.3` があり、`official` が `v0.2.5` を指す偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.3` へ動かす手順を走らせる
- **THEN** 手順の後は `v0.2.3` の行が `official` を持ち、`v0.2.5` の行は持たない

#### Scenario: 判定の要約は、ベータ版のラベルも動くことを示す
- **GIVEN** `beta` が `v0.2.5` を、`official` が `v0.2.3` を指す偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.7` へ動かす判定を走らせる
- **THEN** 判定の要約にベータ版のラベルも `0.2.7` へ動くことが出る

#### Scenario: 正式版がベータ版を追い越すと、ベータ版のラベルも同じ番号へ動く
- **GIVEN** `beta` が `v0.2.5` を、`official` が `v0.2.3` を指す偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.7` へ動かす手順を走らせる
- **THEN** 手順の後は `v0.2.7` の行が `official` と `beta` を持ち、`v0.2.5` の行は `beta` を持たない

#### Scenario: 正式版がベータ版より前なら、ベータ版のラベルは動かない
- **GIVEN** `beta` が `v0.2.7` を、`official` が `v0.2.3` を指す偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** `v0.2.7` の行は `beta` を持ったまま

#### Scenario: ベータ版のラベルが無ければ、正式版を動かしてもベータ版は付かない
- **GIVEN** `official` が `v0.2.3` を指し、どの公開リリースの行も `beta` を持たない偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** 手順の後は `v0.2.5` の行が `official` だけを持つ

#### Scenario: ベータ版を経ずに正式版のラベルを付けられる
- **GIVEN** どのラベルも付いていない番号 `0.2.5` の下書き
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は、ベータ版のラベルが無いことでは落ちない

### Requirement: ラベルの無い公開リリースは、本人の承認を経て下書きへ戻せる

THE SYSTEM SHALL ラベルの workflow に、公開リリースを下書きへ戻す操作（取り下げ。入力は番号）を持たせ、配布元へ書く job をラベルを動かす操作と同じく Environment `release` の承認の後に置く。
IF 取り下げる番号の公開リリースの行がラベルを持つ THEN THE SYSTEM SHALL 何もせずに止まり、先にラベルを別の番号へ動かすことを示す。
THE SYSTEM SHALL 取り下げても、記録のタグ `v<番号>` と、番号の下書き `build-<番号>` を消さない（移行の凍結と送信契約の版の受け付けは続く）。
THE SYSTEM SHALL 取り下げの判定（承認の前の job）では、変数・番号の形・公開リリース `v<番号>` があること・その行が空なことだけを見て、配布物・移行の凍結と送信契約・依存の脆弱性の検査を通さない（勧告の出た番号ほど取り下げが要る。D21（仮）。review/code.md R1・R6）。
WHEN 本人が取り下げを承認した後 THE SYSTEM SHALL 書く前に変数 `ASHIATO_LABELS_OPEN` をもう一度見て、閉じていれば何も書かずに 0 でない終了コードで終わり、書いた後にラベルの数の決まりを読み直す（ラベルを動かす操作と揃える。D14（仮）。review/code.md R14）。
THE SYSTEM SHALL 取り下げの書き込みの手順に署名の鍵の secrets を渡さない（取り下げは署名しない。review/code.md R24）。

導出元: FR-105・FR-124。深掘り Q9（推奨: 取り下げを用意する）。premises の C8。review/deep.md R11。D14（仮）。

#### Scenario: ラベルの無い公開リリースを下書きへ戻し、記録のタグを残す
- **GIVEN** 行が空の公開リリース `v0.2.5` と記録のタグ `v0.2.5` がある偽の配布元
- **WHEN** 番号 `0.2.5` を取り下げる手順を走らせる
- **THEN** 公開リリース `v0.2.5` を下書きにする要求だけが出て、タグ `v0.2.5` と下書き `build-0.2.5` を消す要求は出ない

#### Scenario: 承認の後に変数が閉じていれば、取り下げは何も書かない
- **GIVEN** 行が空の公開リリース `v0.2.5` と記録のタグ `v0.2.5` があり、変数 `ASHIATO_LABELS_OPEN` が `1` でない偽の配布元
- **WHEN** 番号 `0.2.5` を取り下げる手順（承認の後の段）を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、変数が開いていないことが示され、公開リリース `v0.2.5` は下書きに戻らず、配布元へ書く要求は出ない

#### Scenario: ラベルの付いた公開リリースは取り下げない
- **GIVEN** 行が `official` を持つ公開リリース `v0.2.5` がある偽の配布元
- **WHEN** 番号 `0.2.5` を取り下げる手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、配布元へ書く要求は出ない

#### Scenario: 依存の脆弱性の検査に落ちる番号も、取り下げの判定は通る
- **GIVEN** 行が空の公開リリース `v0.2.5` と記録のタグ `v0.2.5` があり、配布物の検査・凍結と契約の検査・依存の脆弱性の検査のどれかが番号 `0.2.5` で落ちる偽の配布元
- **WHEN** 番号 `0.2.5` を取り下げる判定を走らせる
- **THEN** 判定は終了コード 0 で終わり、要約に取り下げる番号が出て、配布物・凍結と契約・脆弱性の検査は呼ばれず、配布元へ書く要求は出ない

### Requirement: ラベルの操作は、承認の前に読むだけの判定の結果を見せ、承認の後に配布元の守りを確かめてから書く

THE SYSTEM SHALL ラベルの workflow の最初の job を、配布元へ書く要求を出さず鍵も読まない判定にし、その要約（run の要約）に、ラベル・今指している番号・次の番号・前の番号へ戻すか・ベータ版のラベルも動くか・付けられるか（落ちたならその理由）・その番号の依存の脆弱性の検査で効いた例外の一覧（表の期限内の行のうち、その番号の配る物に当たった行だけ。review/code.md R10）を出す。判定が落ちたら承認の job を始めない。
THE SYSTEM SHALL 判定の job に、下書きを読むための書き込みの権限の token を渡してよい（下書きは書き込みの権限でしか読めない）。判定の job には Environment も鍵の secrets も持たせず、main の commit だけを走らせる（書き込みの権限の token は配布元のリリースを変えられるので、ほかの枝の台本に渡さない。review/code.md R5）。
WHEN 本人が承認した後 THE SYSTEM SHALL 配布元へ書く前に、守りの確かめ（`rules`・`environments`・`approvals`）と、付ける前の判定（ラベルを付けられる番号か・移行と送信契約の照らし合わせ・依存の脆弱性の検査）をもう一度走らせ、1 つでも落ちれば正式な鍵を使わず、配布元に何も書かない。
THE SYSTEM SHALL 承認の後の手順で、鍵を使う前に、正式な証明書の照合番号のファイルを確かめ、下書きの配布物を取り寄せて出どころの証明と照らし、署名と公開にはその照らした物だけを使う。前の回が公開リリースに置いた配布物（携帯の APK 以外）を使うときも、同じように照らす。
IF 公開リリースに決めた名前（4 つの配布物と署名ファイル）でない配布物があるか、置いてある署名ファイルがその番号の物として通らない THEN THE SYSTEM SHALL 公開もラベルの変更もしない。
THE SYSTEM SHALL 承認の後を 3 つの job に分けて順に流す: 署名して公開リリースの下書きに置く（`apply`。Environment `release`）→ 記録のタグを作る（`record`）→ 公開してラベルの行を書く（`publish`）。承認は `apply` の 1 回とし、`apply` が通るまで後の 2 つは始まらない。
WHEN 公開の段が書く前 THE SYSTEM SHALL 変数 `ASHIATO_LABELS_OPEN`・守りの確かめ・付ける前の判定をもう一度見て、番号の印と記録のタグがどちらも承認した commit を指すことを確かめ、1 つでも違えば公開もラベルの変更もしない。
IF ラベルの操作の run を走らせ直したとき、その run より後に起こしたラベルの操作が 1 つでも終わっている THEN THE SYSTEM SHALL 署名も公開もラベルの変更もせずに止まる（job だけの走らせ直しでは承認を取り直さないので、古い承認で後の操作を巻き戻さない）。
WHEN 公開の段が公開かラベルの変更をする THE SYSTEM SHALL その直前に、公開リリースが下書きか公開済みかに依らず、置いてある配布物を取り寄せ直し、名前と中身が照らした物と同じときだけ進める。
THE SYSTEM SHALL 署名の鍵と合言葉を、それを使う手順（APK の署名と PC の署名）にだけ渡し、守りの確かめ・判定・配布元への要求の処理には渡さない。署名の鍵を持つ処理から届く台本は、作業フォルダ・台本の隣・組み立て済みの置き場にある python の部品を読まない。
THE SYSTEM SHALL ラベルの操作の run を 1 本ずつ走らせ（workflow の単位の `concurrency`。group `label`）、走っている run を後から起こした run で止めない（書き込みの途中で止めると、ラベルの行が食い違ったまま残る。D4（仮）。review/code.md R12・R22）。

導出元: FR-135 ★ 2026-11-21 補足（本人の承認・脆弱性の関門を札を動かす操作へ移す）。premises の C5・P13。review/deep.md R15。review/spec.md R5。D4（仮）・D13（仮）。
★ 2026-12-28: 承認の後の出どころの確かめを足した（署名の前に照らす所は本人の言葉（作り始めてよい。2026-12-28。#645 のコメント）。公開の前に照らす所と、鍵を渡す先は AI が決めた）。

#### Scenario: 署名の鍵は、それを使う手順にだけ渡り、置いた python の部品は走らない
- **GIVEN** 作業フォルダと台本の隣に、守りの確かめが使う部品と同じ名前の python のファイルを置いた使い捨ての木
- **WHEN** 承認の後の手順を走らせる
- **THEN** 置いたファイルは走らず、署名の手順のほかの処理の環境に鍵と合言葉は無い

#### Scenario: 署名の鍵を持つ処理から届く台本は、守っていない場所の python の部品を読まない
- **GIVEN** ラベルの操作から届く台本の python の呼び出しから `-I` を外すか、鍵と合言葉を子の処理へ渡さない行を外した偽の木
- **WHEN** 守りの確かめの台本の workflow の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる。手を加えない木では通る

#### Scenario: 依存の検査は、作業フォルダと台本の隣に置いた python の部品を読まない
- **GIVEN** 作業フォルダ・台本の隣・`__pycache__` に、依存の検査が使う部品と同じ名前の偽物を置いた木
- **WHEN** 依存の検査を走らせる
- **THEN** 置いた偽物は走らない

#### Scenario: 公開リリースの下書きに決めた名前でない配布物があれば、署名も公開もしない
- **GIVEN** 下書きの公開リリース `v0.2.5` に、決めた名前でない配布物が 1 つある偽の配布元
- **WHEN** 承認の後の手順を走らせる
- **THEN** 0 でない終了コードで終わり、署名の手順は呼ばれず、配布元へ書く要求は出ない

#### Scenario: 公開リリースの下書きに置いてある署名ファイルが通らなければ、公開しない
- **GIVEN** 下書きの公開リリース `v0.2.5` に、中身の違う署名ファイルがある偽の配布元
- **WHEN** 承認の後の手順を走らせる
- **THEN** 0 でない終了コードで終わり、配布元へ書く要求は出ない

#### Scenario: 置いた後に公開リリースの下書きの中身が変われば、公開しない
- **GIVEN** 配布物を置いた後の取り寄せだけ中身が変わる偽の配布元
- **WHEN** 承認の後の手順を走らせる
- **THEN** 0 でない終了コードで終わり、公開リリースは下書きのまま残る

#### Scenario: 承認の後の段だけでは、記録のタグも公開もラベルの行もできない
- **WHEN** 承認の後の段（`apply`）だけを走らせる
- **THEN** 公開リリースは下書きのままで、記録のタグもラベルの行も無い

#### Scenario: 記録のタグが無い・別の commit を指すなら、公開しない
- **GIVEN** 承認の後の段が置いた下書きがあり、記録のタグ `v0.2.5` が無いか別の commit を指す偽の配布元
- **WHEN** 公開の段を走らせる
- **THEN** 0 でない終了コードで終わり、公開リリースは下書きのまま残る

#### Scenario: 公開の段は、変数・守り・承認の後の段が渡した物を見直してから書く
- **GIVEN** 変数が閉じている・守りの規則が無い・渡された commit か配布物の一覧が無いか違う、のどれかの偽の配布元
- **WHEN** 公開の段を走らせる
- **THEN** 0 でない終了コードで終わり、公開リリースは下書きのまま残る

#### Scenario: 公開済みのリリースの配布物が、承認の後の段の後に変われば、ラベルを足さない
- **GIVEN** ベータ版のラベルの付いた公開リリース `v0.2.5` の配布物が、正式版のラベルを付ける承認の後の段が終わった後に、差し替わる・増える・消えるのどれかになった偽の配布元
- **WHEN** 公開の段を走らせる
- **THEN** 0 でない終了コードで終わり、ラベルの行と公開の状態は変わらない

#### Scenario: 記録のタグの後で止まった操作は、公開の段だけを走らせ直せる
- **GIVEN** 記録のタグまでできて公開の前で止まった run
- **WHEN** 後から起こしたラベルの操作が終わっていないときに、公開の段を走らせ直す
- **THEN** 公開してラベルの行を書く。後の操作が 1 つでも終わっていれば、0 でない終了コードで終わり何も書かない

#### Scenario: 承認の後の段と公開の段は、書く途中のどこで止まっても、やり直すと同じ所に着く
- **GIVEN** 公開リリースの下書きを作る・配布物を置く・署名ファイルを置く・公開する・ラベルの行を足す・前の番号から外す・通常のリリースにする、のどれか 1 つで配布元が応えない偽の配布元
- **WHEN** 止まった後に、同じ番号の操作をやり直す
- **THEN** 止まった間も、正式版のラベルは前の番号か新しい番号に残り、やり直した後は、新しい番号だけがラベルを持って公開されている

#### Scenario: 記録のタグができて公開できなかった番号を捨てても、次の番号にラベルを付けられる
- **GIVEN** 記録のタグ `v0.2.5` までできて、公開の前の判定に落ちる番号 `0.2.5` と、次の番号 `0.2.6`
- **WHEN** `0.2.6` にラベルを付ける
- **THEN** `0.2.6` が公開されてラベルを持つ。`0.2.5` は下書きのままで、記録のタグ `v0.2.5` は残る

#### Scenario: ラベルの操作は、鍵を使う前と中身を開く前に、全部の配布物の出どころと照合番号を照らす
- **GIVEN** ラベルの台本から、判定か承認の後の手順の出どころの確かめを外すか、1 つの配布物だけにするか、署名を先にするか、照合番号のファイルの確かめを外した偽の木
- **WHEN** 守りの確かめの台本の workflow の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる

#### Scenario: 判定の後に差し替えた下書きの配布物には、署名しない
- **GIVEN** 承認の後の手順で、判定が見た後の取り寄せだけ中身が変わる偽の配布元
- **WHEN** 承認の後の手順を走らせる
- **THEN** 0 でない終了コードで終わり、署名の手順は呼ばれず、配布元へ書く要求は出ない

#### Scenario: 前の回が公開リリースの下書きに置いた配布物も、出どころを照らしてから使う
- **GIVEN** 下書きの公開リリース `v0.2.5` に、証明と中身の違うサーバの配布物がある偽の配布元
- **WHEN** 承認の後の手順を走らせる
- **THEN** 0 でない終了コードで終わり、配布元へ書く要求は出ない

#### Scenario: 判定の job は、Environment も鍵も持たず、承認の job の前にある
- **WHEN** 守りの確かめで `.github/workflows/label.yml` を読む
- **THEN** 最初の job は Environment も鍵の secrets も持たず `if: github.ref == 'refs/heads/main'` を持ち、承認の job はその job を `needs` に持つ。そうでなければ確かめは 0 でない終了コードで終わる

#### Scenario: ラベルの workflow は、ラベルの操作を 1 本ずつ走らせる
- **WHEN** 守りの確かめで `.github/workflows/label.yml` を読む
- **THEN** workflow は `concurrency` の group `label` と `cancel-in-progress: false` を持つ。どちらかが無い・違えば確かめは 0 でない終了コードで終わる

#### Scenario: 取り下げの手順は、署名の鍵を受け取らない
- **WHEN** 守りの確かめで `.github/workflows/label.yml` を読む
- **THEN** 承認の job の取り下げの step（`if: inputs.op == 'retract'`）は `label.sh retract "$NUMBER"` の 1 行だけを走らせ、secrets を読まない。後ろにコマンドを付けた・コマンド置換を書いた・secrets を渡した形は、確かめが 0 でない終了コードで落とす

#### Scenario: 判定の手順は、配布元へ書く要求を出さない
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす判定を、偽の配布元に向けて走らせる
- **THEN** 偽の `gh` と git が受けた要求に、作る・変える・消す・push の要求は無い

#### Scenario: 判定の要約は、ラベルと今の番号と次の番号と効いている例外を出す
- **GIVEN** `official` が `v0.2.3` を指し、例外の表に 2 行あり、番号 `0.2.5` の依存の脆弱性の検査で効くのはそのうち 1 行の偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 要約に `official`・`0.2.3`・`0.2.5` と、効いた例外の行の勧告の ID と期限が出て、効かなかった行の勧告の ID は出ない

#### Scenario: 承認の後の守りの確かめが落ちれば、鍵を使わず何も書かない
- **GIVEN** Git タグ `build-*` の作成を拒む規則を持たない偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす承認の後の手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、署名の手順は呼ばれず、配布元へ書く要求は出ない

### Requirement: 本人が配布元の変数で開くまで、ラベルの操作は配布元に何も置かない

THE SYSTEM SHALL ラベルの操作（ラベルを動かす・取り下げる）を、配布元のリポジトリ変数 `ASHIATO_LABELS_OPEN` が `1` のときだけ進め、そうでなければ判定の段で、何も書かずに 0 でない終了コードで終わり、変数が開いていないことを示す。変数は誤って開かないための仕掛けで、守りの本体は Environment `release` の承認とする（変数は書き込みの権限で変えられる）。
THE SYSTEM SHALL 最初の本物の公開（初めて記録のタグを打つ公開）の前に本人が入れる設定と、その順（エージェントの資格情報の権限 → Git タグのルールセットと Environment `release` の承認者 → 鍵 → 変数 `ASHIATO_LABELS_OPEN`）と、本人が自分の資格情報で走らせる確かめ（`check-guards.sh owner`）と、最初の公開を ST63（ラベルを読む更新の確認）と ST64（本人の機器を移す）の後にすることと、急ぎの直しの手順（main で直して次の番号へ正式版のラベルを動かす）を、配る手順の文書に書く。

導出元: FR-135・FR-124・FR-130（最初の公開で送信契約の版 1 が閉じ、移行の凍結が始まる）。深掘り Q3・Q6（推奨: 確かめは使い捨ての場所で済ませ、最初の公開は ST63・ST64 の後）・Q7。premises の P1・P8・P11・P15。review/deep.md R2・R3。review/spec.md R3・R16。D9（仮）・D12（仮）。

#### Scenario: 変数が開いていなければ、ラベルの操作は何も書かない
- **GIVEN** 変数 `ASHIATO_LABELS_OPEN` を持たない偽の配布元
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、変数が開いていないことが示され、配布元へ書く要求は出ない

#### Scenario: 配る手順の文書は、最初の公開の前の設定と順を持つ
- **WHEN** `docs/release.md` を読む
- **THEN** エージェントの資格情報の権限・Git タグのルールセット・Environment `release`・変数 `ASHIATO_LABELS_OPEN` を入れる手順が、この順で書かれ、`check-guards.sh owner`・最初の公開を ST63 と ST64 の後にすること・急ぎの直しの手順が書かれている

### Requirement: 開発版は印 nightly の 1 つの先行公開のリリースで持ち、どのリリースも決めた名前の 4 つの配布物を同じ版番号で並べる

THE SYSTEM SHALL 開発版を、印 `nightly` の付いた 1 つの先行公開のリリースとして持ち、作り直すたびに印をその commit へ動かし、リリースの配布物を入れ替える（開発版のリリースは 1 つだけ）。
THE SYSTEM SHALL 1 つのリリースに、サーバ（画面を含む。Windows x86_64 向けと Linux x86_64 向けの 2 つ）・携帯の収集アプリの APK・PC の収集アプリ（Windows x86_64 向け）を、同じ版番号で並べる（ラベルを付けた公開リリースと開発版は 4 つ。番号の下書きはこれに署名していない APK を足した 5 つ）。ラベルを付けた公開リリースは、4 つの配布物とは別に、署名ファイル `ashiato-label-<番号>-build.sig` を 1 つ持つ（ST64。配布物に数えない）。
THE SYSTEM SHALL 配布物の名前を `ashiato-server-<版番号>-windows-x86_64.zip`・`ashiato-server-<版番号>-linux-x86_64.tar.gz`・`ashiato-collector-<版番号>.apk`（開発版は `ashiato-collector-dev-<版番号>.apk`）・`ashiato-collector-windows-<版番号>-x86_64.zip` にし、版をまたいで変えない（後の Story が版の確認で名前を読む）。番号の下書きとラベルを付けた公開リリースでは、`<版番号>` の所を `<番号>-build` にした名前を使う（「番号を付けた組み立ては、番号の印と配布元の下書きのリリースに残し、上書きしない」）。
THE SYSTEM SHALL 配布物が 1 つでも組めなければ公開しない（開発版は前の版のリリースを残す）。開発版の置き場に正式版の名前の APK（`ashiato-collector-<版番号>.apk`）があれば公開しない。
THE SYSTEM SHALL 配った移行の凍結と送信契約の版の検査が数える Git タグを `v[0-9]*`（ラベルを付けた番号の記録のタグ）に限り、開発版の Git タグ `nightly` と番号の Git タグ `build-*` を数えない。
THE SYSTEM SHALL チャンネルごとの枝を持たない（正式版もベータ版も開発版も main の番号から作る）。

導出元: FR-104, FR-105, FR-106, FR-134。ST52 の深掘り Q7・Q10・Q4。ST52 の premises の C2・C7・C9・P17・D23（仮）・D24（仮）。ST54 の premises の C3。
★ ST62: 「印（タグ）の名前で 3 つのチャンネルに分けて配り、印は番号を付けた commit にだけ付ける」を外し、開発版とリリースの配布物の部分をここへ移した。正式版とベータ版は印の push でなくラベル（FR-105 ★ 2026-11-21）。番号の下書きとラベルの公開リリースの名前を `<番号>-build` にした（D6（仮））。
★ ST64: ラベルを付けた公開リリースが、配布物とは別に署名ファイルを持つことを書いた（ST64 の design D1）。

#### Scenario: 1 つのリリースの配布物は、決めた名前の 4 つで、同じ版番号を持つ
- **GIVEN** 版番号 `0.4.0` を渡して組み立てた配布物の置き場
- **WHEN** 配布物の検査を走らせる
- **THEN** 配布物は `ashiato-server-0.4.0-windows-x86_64.zip`・`ashiato-server-0.4.0-linux-x86_64.tar.gz`・`ashiato-collector-0.4.0.apk`・`ashiato-collector-windows-0.4.0-x86_64.zip` の 4 つで、どの組み立ての印の版番号も `0.4.0`

#### Scenario: 開発版のリリースの配布物は、開発版の APK を含む 4 つで、同じ版番号を持つ
- **GIVEN** 版番号 `0.4.0-dev.20261102` を渡して組み立て、開発版の鍵で署名した配布物の置き場
- **WHEN** 開発版の配布物の検査を走らせる
- **THEN** 検査の終了コードは 0 で、配布物は `ashiato-server-0.4.0-dev.20261102-windows-x86_64.zip`・`ashiato-server-0.4.0-dev.20261102-linux-x86_64.tar.gz`・`ashiato-collector-dev-0.4.0-dev.20261102.apk`・`ashiato-collector-windows-0.4.0-dev.20261102-x86_64.zip` の 4 つ

#### Scenario: 開発版の置き場に携帯の APK が無ければ、検査は落ちる
- **GIVEN** 上の 4 つから `ashiato-collector-dev-0.4.0-dev.20261102.apk` を除いた置き場
- **WHEN** 開発版の配布物の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、欠けた `ashiato-collector-dev-0.4.0-dev.20261102.apk` の名前が示される

#### Scenario: 開発版の置き場に正式版の名前の APK があれば、検査は落ちてその名前を示す
- **GIVEN** 開発版の 4 つに `ashiato-collector-0.4.0-dev.20261102.apk` を足した置き場
- **WHEN** 開発版の配布物の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、足した APK の名前が示される

#### Scenario: 番号の組み立ての名前の 4 つは、ラベルを付けるときの配布物の検査を通る
- **GIVEN** 番号 `0.2.5` の `0.2.5-build` の名前の 4 つの配布物（携帯の APK は使い捨ての正式な鍵で署名した）の置き場
- **WHEN** `--channel beta --expect-version 0.2.5 --asset-version 0.2.5-build` と `--channel release --expect-version 0.2.5 --asset-version 0.2.5-build` で、それぞれ配布物の検査を当てる
- **THEN** どちらも検査の終了コードは 0 で、どの組み立ての印の版番号も `0.2.5`

#### Scenario: 開発版の印は、配った印に数えない
- **GIVEN** 配った印 `v*` が 0 個で、開発版の印 `nightly` だけがある木
- **WHEN** 配った移行の検査と送信契約の版の検査を走らせる
- **THEN** どちらも配った印が 0 個として通る

### Requirement: 携帯の APK は、チャンネルごとに決めた識別子と鍵で署名し、正式な鍵はラベルの操作の承認の後にだけ渡す

THE SYSTEM SHALL 正式版とベータ版の携帯の APK を、アプリ識別子 `dev.ashiato.collector` と正式な鍵で署名する。
THE SYSTEM SHALL 開発版の携帯の APK を、アプリ識別子 `dev.ashiato.collector.dev` と、正式な鍵と別の開発版の鍵で署名する（扉 34）。
THE SYSTEM SHALL 正式な鍵を、ラベルの操作の承認の後の job にだけ渡す置き場（配布用の Environment `release`。配る対象は枝 `main`）から、開発版の鍵を開発版の予定の実行と main からの実行にだけ開いた置き場（開発版の Environment）から読み、PR の実行（同じリポジトリの枝からの PR を含む）には渡さない。正式な鍵は開発版の作り直しの実行にも、番号付けの実行にも渡さない。
THE SYSTEM SHALL PR の組み立ての携帯の APK を debug の鍵で署名し、正式な鍵も開発版の鍵も使わない。
IF 署名する鍵が置き場に無い THEN THE SYSTEM SHALL 署名しない APK を公開せず、そのリリースを公開しない（開発版は前の版のリリースを残し、落ちた理由に開発版の鍵が無いことを示す）。
IF 開発版の APK に署名するときに、開発版の鍵の指紋の期待値（開発版の Environment の変数）が渡されないか、渡した鍵の指紋と違う THEN THE SYSTEM SHALL 署名せずに失敗する。
THE SYSTEM SHALL 正式な証明書の照合番号（SHA-256）を main のファイル `tools/release/official-cert.sha256`（小文字の 16 進 64 桁の 1 行）に持ち、正式な鍵で署名する前と、正式版とベータ版の配布物の検査で、証明書をこのファイルと照らす。
IF 照合番号のファイルが無い・空・形が違う、または証明書が照合番号と違う THEN THE SYSTEM SHALL 正式な鍵で署名せず、正式版とベータ版の配布物を通さない。環境変数や Environment の変数で渡した値は見ない。
THE SYSTEM SHALL 鍵を作る台本で、正式な鍵と開発版の鍵を RSA 4096 bit・有効期限 25 年以上で作り、作った鍵の種類・長さ・有効期限を読み直して確かめ、満たさなければ失敗する。

THE SYSTEM SHALL 開発版の識別子 `dev.ashiato.collector.dev` の APK に正式な鍵を、そうでない APK に開発版の鍵を当てようとしたら、署名せずに失敗する。
導出元: 扉 34（識別子と署名鍵）。FR-106（開発版は別のアプリ）。ST52 の深掘り Q2・Q11（本人の答え。推奨と同じ）。ST52 の premises P2・P8・P12・review/deep.md R2・R3・R13・review/spec.md R10・review/code.md R26・D3（仮）・D21（仮）。
ST54 の premises の C4・C5・P15。鍵の置き場は扉 34 の「手元の USB と拠点外の 2 か所」に GitHub の Environment を足す（ST52 Q2。扉 34 ★ 2026-11-01。Environment の値は GitHub から取り出せないので、控えの代わりにはならない）。★ 2027-01-01: 控えは手元の USB 1 本にした（本人の決定。issue #681）。
★ ST62: 正式な鍵の置き場を、印 `v*` の push の実行からラベルの操作の承認の後の job へ移した（FR-135 ★ 2026-11-21 補足。深掘り Q1。premises の P2・P5・C5。review/deep.md R5。D4（仮）・D7（仮））。旧い本文は「正式な鍵を、印 `v*` の push の実行にだけ開いた置き場（配布用の Environment）から」。
★ 2026-12-28: 正式な証明書の照合番号の置き場を、`release` Environment の変数から main のファイルにした（本人の言葉（作り始めてよい。2026-12-28。#645 のコメント））。開発版の期待値は今までどおり開発版の Environment の変数。

#### Scenario: 照合番号のファイルが無い・空・形が違う・別の番号なら、署名も公開もしない
- **GIVEN** 照合番号のファイルが無いか、空か、形が違うか、別の番号の木と、環境変数で渡した正しい値
- **WHEN** 正式な鍵で署名する手順と、承認の後の手順を走らせる
- **THEN** どれも 0 でない終了コードで終わり、署名した APK はできず、配布元へ書く要求は出ない

#### Scenario: 正式版の APK は、正式な識別子と正式な鍵で署名されている
- **GIVEN** 使い捨ての正式な鍵
- **WHEN** 版番号 `0.4.0` で配る形に組み立てた携帯の APK に、署名する手順を当てる
- **THEN** APK のアプリ識別子は `dev.ashiato.collector` で、署名の証明書の指紋は使い捨ての正式な鍵の指紋と一致する

#### Scenario: 開発版の APK は、.dev の識別子と開発版の鍵で署名されている
- **GIVEN** 使い捨ての開発版の鍵
- **WHEN** 版番号 `0.4.0-dev.20261101` で配る形に組み立てた携帯の APK に、署名する手順を当てる
- **THEN** APK のアプリ識別子は `dev.ashiato.collector.dev` で、署名の証明書の指紋は使い捨ての開発版の鍵の指紋と一致し、正式な鍵の指紋と一致しない

#### Scenario: PR の組み立ての APK は debug の鍵で署名される
- **WHEN** PR の組み立てで携帯の APK を組む
- **THEN** APK の署名の証明書は debug の鍵のもの

#### Scenario: 識別子とチャンネルの鍵を取り違えると、署名しない
- **WHEN** 開発版の識別子の APK に正式な鍵を、正式な識別子の APK に開発版の鍵を当てて、署名する手順を走らせる
- **THEN** どちらも手順は 0 でない終了コードで終わり、署名された APK はできない

#### Scenario: 開発版の鍵の指紋の期待値が無ければ、開発版の APK に署名しない
- **GIVEN** 使い捨ての開発版の鍵と、版番号 `0.4.0-dev.20261102` で組み立てた携帯の APK
- **WHEN** 開発版の鍵の指紋の期待値を渡さずに、また別の回に別の鍵の指紋を渡して、署名する手順を走らせる
- **THEN** どちらも手順は 0 でない終了コードで終わり、署名された APK はできない

#### Scenario: 鍵の置き場は、どちらも枝 main にだけ開いている
- **WHEN** 鍵の置き場の検査を配布元に向けて走らせる
- **THEN** 配布用の Environment の配る対象は枝 `main` だけで、開発版の Environment の配る対象も枝 `main` だけ。そうでなければ検査は 0 でない終了コードで終わる

#### Scenario: 鍵が置き場に無ければ、署名しない APK を公開しない
- **GIVEN** 正式な鍵の置き場が空の、ラベルの操作の承認の後の手順
- **WHEN** 番号 `0.4.0` に初めてラベルを付ける手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、署名された APK はできず、公開リリースを作る要求も記録のタグを打つ要求も出ない

#### Scenario: 開発版の鍵が置き場に無ければ、開発版は前の版のまま残る
- **GIVEN** 開発版の鍵の置き場が空で、前の開発版のリリースがある配布元を模した公開の手順（偽の `gh`）
- **WHEN** 開発版の公開の手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、出力に開発版の鍵が無いことを示し、リリースの配布物を入れ替える要求も印 `nightly` を動かす要求も出ない

#### Scenario: 鍵を作る台本は、決めた種類・長さ・有効期限の鍵だけを作る
- **WHEN** 鍵を作る台本を、使い捨ての置き場に向けて走らせる
- **THEN** できた鍵は RSA 4096 bit で、有効期限は作った日から 25 年以上先

#### Scenario: 鍵を作る台本は、決めた長さに満たない鍵を確かめで落とす
- **WHEN** 鍵を作る台本の確かめを、RSA 2048 bit の鍵に当てる
- **THEN** 確かめは 0 でない終了コードで終わる

### Requirement: 配布物は、本体の許諾・依存の許諾の一覧と、組み立てた commit で示すソースの場所を持つ

THE SYSTEM SHALL サーバの Linux 版・Windows 版、PC の収集アプリ、携帯の APK の 4 つの配布物に、次の 3 つのファイルを入れる。tar / zip では根に、APK では `assets/licenses/` に置く。
- `LICENSE`: 木の `LICENSE` と同じ中身（追加の許可を含む）
- `THIRD-PARTY-NOTICES.txt`: その配布物に入る依存の一覧。部品ごとに `== <名前> <版>` の見出し・`License: <式>` の行・許諾の全文と著作権の表示を書く
- `SOURCE.txt`: 対応するソースの場所
THE SYSTEM SHALL `THIRD-PARTY-NOTICES.txt` の依存に、次のものを入れる。
- サーバ: 実行ファイル（Windows 版はサーバと更新係の `ashiato-updater.exe` の両方）に入る Rust の部品、組み込んだ画面に入る Node の部品（開発だけの部品を除く）、Rust の標準ライブラリ（`rust-std`）
- PC の収集アプリ: 実行ファイルに入る Rust の部品と、Rust の標準ライブラリ（`rust-std`）
- 携帯の APK: `releaseRuntimeClasspath` の部品と、名指しの Google のライブラリが中に持つ第三者の一覧（各 aar の `third_party_licenses.txt` の中身。見出し `(gms の中の第三者)`）
IF ある部品の許諾の全文も著作権の表示も見つからない THEN THE SYSTEM SHALL 依存の一覧を組まずに、組み立てを落とす。
THE SYSTEM SHALL `SOURCE.txt` に、リポジトリの場所と、組み立てた木の 40 桁の commit を書く。番号の組み立て（ラベルを付けて正式版・ベータ版として公開するものを含む）・開発版と main への push の組み立てでは main の commit、PR の組み立てでは PR の head の commit になる（PR の CI が使い回した Windows の配布物では、それを組んだ commit になる）。
THE SYSTEM SHALL PR の組み立てを、PR の head の commit そのものから組む（GitHub が作る、head とその時の main を合わせた merge の commit からは組まない）。`SOURCE.txt` の commit・組み立ての印・組んだソースが同じ commit を指す。
WHEN PR の CI が、組み立ての入力（鍵）が同じ前の組み立ての Windows の配布物を使い回す THE SYSTEM SHALL その配布物の `SOURCE.txt` と組み立ての印を書き換えずに上げ、どちらもそれを組んだ commit（同じ PR の前の push の head か main の commit。ほかの PR の組み立ては使わない）を指したままにする。
THE SYSTEM SHALL 配布物の検査で、期待する版番号と、配布物の `LICENSE` と比べる `LICENSE` を、配布物を組んだのと同じ commit の中身から取る。PR の CI の配布物を検査する job は、ほかの job と同じく head とその時の main を合わせた木で走り、期待値だけを PR の head の commit（main への push では push した commit）から取る。使い回した Windows の配布物では、期待値を取る head と配布物を組んだ commit が別になる。THE SYSTEM SHALL 版番号の出所（`Cargo.toml`）と `LICENSE` を組み立ての鍵に入れ、その 2 つが head と同じ中身のときだけ使い回す（head から取った期待値が、組んだ commit の中身と同じになる）。
THE SYSTEM SHALL 3 つのファイルを組み立ての台本の中で入れる。番号の組み立て・開発版・main への push・PR の組み立てのどれにも同じ手順で入れる。ラベルを付けて公開するときは入れ直さない（組み直さない）。
IF 配布物のどれかに 3 つのファイルのどれかが無い、`LICENSE` が期待する `LICENSE`（配布物を組んだ commit の `LICENSE`）と違う、サーバと PC の収集アプリの一覧に `rust-std` の項が無い、または携帯の APK の一覧に Google のライブラリの第三者の一覧が無い THEN THE SYSTEM SHALL 配布物の検査を落とし、その配布物を公開しない。
THE SYSTEM SHALL 配布物の検査で、`SOURCE.txt` を次の決まりで見る。合わなければ検査を落とす。
- どの検査でも: 組み立ての印と同じ 40 桁の commit
- 正式版・ベータ版として公開する配布物の検査（debug の鍵を許さない、チャンネルが `release` か `beta` の検査）: 加えて、渡された期待する commit（番号の下書きの説明文の commit）と同じ

導出元: FR-127（本体の許諾と依存の許諾の一覧を同梱する。対応するソースは、その番号を組んだ main の commit で示す）。深掘り Q6・Q7（第 1 回の推奨）。review/deep.md R5・R6・R7・R10 の C。review/spec.md R1・R2・R5・R11・R16。D8・D9・D16・D18。深掘り Q13・Q14・Q15（第 2 回）・Q16（第 3 回）・Q17（第 4 回）。FR-127 ★ 2026-11-02・★ 2026-11-03・★ 2026-11-03（第 3 回）・★ 2026-11-17（CH17 の深掘り第 1 回 Q2。本人の答え）。
★ ST57: サーバの Windows 版の一覧に、更新係の実行ファイルに入る Rust の部品を足した（review/spec.md R11）。
動く印 `nightly` は翌日に別の commit を指すので、開発版の写しには動かない commit を書く（Q7）。配った写しに書いた場所は、後から直せない。
★ ST62: 正式版・ベータ版も commit で示す形にした（FR-127 ★ 2026-11-21。ラベルを付けるときに組み直さないので、番号の組み立てのときに書いた commit がそのまま出る。premises の C2・review/deep.md R8）。旧い本文は「正式版・ベータ版の公開の組み立てでは、それに加えて印 `v<版番号>` を書く」と、公開の組み立てに渡された印が `v<版番号>` と違えば落とす決まり。

#### Scenario: 4 つの配布物は、許諾・依存の一覧・ソースの場所を持つ
- **WHEN** 配る形の 4 つの配布物の置き場に、配布物の検査を当てる
- **THEN** 4 つのどれにも `LICENSE`・`THIRD-PARTY-NOTICES.txt`・`SOURCE.txt` があり（携帯の APK は `assets/licenses/` の下）、検査の終了コードは 0

#### Scenario: 配布物の LICENSE が木の LICENSE と違えば、公開しない
- **GIVEN** サーバの Linux 版の tar の `LICENSE` を、AGPL の全文だけのものに差し替えた配布物の置き場
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`LICENSE` が違う配布物の名前が示される

#### Scenario: 許諾のファイルが欠けた配布物は、公開しない
- **GIVEN** サーバの Linux 版の tar から `THIRD-PARTY-NOTICES.txt` を抜いた配布物の置き場
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、欠けたファイルと配布物の名前が示される

#### Scenario: Rust の実行ファイルの依存の一覧は、標準ライブラリを含む
- **WHEN** サーバと PC の収集アプリの配布物の `THIRD-PARTY-NOTICES.txt` を読む
- **THEN** どちらにも `== rust-std ` の見出しの項（`License: MIT OR Apache-2.0`）がある

#### Scenario: サーバの依存の一覧は、画面に入る Node の部品を含み、開発だけの部品を含まない
- **WHEN** サーバの配布物の `THIRD-PARTY-NOTICES.txt` を読む
- **THEN** `react` の項があり、`vitest` の項は無い

#### Scenario: 許諾の全文も著作権の表示も見つからない部品があれば、組み立てが落ちる
- **GIVEN** 許諾のファイルも作者の欄も持たず、許諾の式の全文の写しも無い部品を 1 つ持つ、偽の依存の一覧
- **WHEN** 依存の一覧を組む
- **THEN** 組む手順は 0 でない終了コードで終わり、その部品の名前が示され、依存の一覧のファイルはできない

#### Scenario: 携帯の APK の依存の一覧は、Google のライブラリの中の第三者を含む
- **WHEN** 携帯の APK の `assets/licenses/THIRD-PARTY-NOTICES.txt` を読む
- **THEN** `play-services-location` の aar の `third_party_licenses.txt` から取り出した、`(gms の中の第三者)` の見出しの項がある

#### Scenario: ラベルを付けた配布物のソースの場所は、その番号を組んだ commit
- **GIVEN** 番号 `0.2.5` を commit C で組んだ下書きの配布物
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かして公開リリースに置いた配布物の `SOURCE.txt` を読む
- **THEN** `SOURCE.txt` はリポジトリの場所と C の 40 桁を持ち、`v0.2.5` の文字を持たない

#### Scenario: 開発版と main への push の配布物のソースの場所は、組み立てた commit
- **GIVEN** main の commit を checkout した木で、印を渡さない組み立て（開発版か main への push の組み立て）
- **WHEN** 配布物の `SOURCE.txt` を読む
- **THEN** `SOURCE.txt` はリポジトリの場所と、組み立ての印と同じ 40 桁の commit を持ち、`nightly` の文字を持たない

#### Scenario: PR の組み立ての配布物のソースの場所は、PR の head の commit
- **GIVEN** main と合わせていない枝の commit（PR の head）を checkout した木で、印を渡さない組み立て
- **WHEN** 配布物の `SOURCE.txt` と組み立ての印を読む
- **THEN** `SOURCE.txt` はリポジトリの場所と、その head の 40 桁の commit を持ち、組み立ての印も同じ commit を持つ

#### Scenario: 組み立ての commit が 40 桁の 16 進でなければ、配布物を作らずに落ちる
- **GIVEN** 印を渡さず、組み立ての印の commit の上書き（`ASHIATO_BUILD_COMMIT`）に `main` を渡した組み立て
- **WHEN** `SOURCE.txt` を組む
- **THEN** 手順は 0 でない終了コードで終わり、`SOURCE.txt` はできない

#### Scenario: PR の配布物は、PR の head の commit から組まれ、同じ commit の期待値で検査される
- **WHEN** CI の配る形を組む job（サーバの Linux 版・携帯の APK と、Windows の 2 つ）と、その配布物を検査する job の checkout と検査の呼び出しを、workflow の検査で読む
- **THEN** 組む 2 つの job は、PR では PR の head の commit を、main への push では push した commit を checkout する
- **AND** 検査する job の作業の checkout は `ref` を持たない（合わせた木）
- **AND** 検査する job は、期待する版番号と比べる `LICENSE` を、組む 2 つの job と同じ commit を別の置き場に checkout したものから検査に渡す

#### Scenario: 配布物の LICENSE は、渡した期待する LICENSE と比べる
- **GIVEN** 台本の木の `LICENSE` と違う `LICENSE` のファイル（配布物を組んだ commit の `LICENSE` に当たる）と、その `LICENSE` を持つ配布物の置き場
- **WHEN** そのファイルを期待する `LICENSE` として渡して配布物の検査を当て、次に渡さずに当てる
- **THEN** 渡したときは検査の終了コードは 0、渡さないときは 0 でない終了コードで終わり、`LICENSE` が違うことが示される

#### Scenario: PR の組み立てと下書きの配布物の検査は、head の commit のソースの場所で通る
- **GIVEN** `SOURCE.txt` が組み立ての印と同じ 40 桁の commit（PR の head）を持つ配布物の置き場
- **WHEN** debug の鍵を許す配布物の検査（PR の組み立てと下書きの検査）を当てる
- **THEN** 検査の終了コードは 0

#### Scenario: debug の鍵を許す検査でも、組み立ての印の commit でないソースの場所の配布物は落ちる
- **GIVEN** `SOURCE.txt` に、commit でなく印 `v0.4.0` を持つ配布物の置き場と、`Commit: main` を持つ配布物の置き場と、7 桁の短い commit を持つ配布物の置き場と、組み立ての印と違う 40 桁の commit を持つ配布物の置き場
- **WHEN** それぞれに debug の鍵を許す配布物の検査を当てる
- **THEN** 4 つとも検査は 0 でない終了コードで終わり、`SOURCE.txt` が決まりと合わないことが示される

#### Scenario: ソースの場所がチャンネルの決まりと合わない配布物は、公開しない
- **GIVEN** `SOURCE.txt` に commit でなく印 `v0.2.5` を持つ配布物の置き場と、組み立ての印と同じだが渡した期待する commit と違う 40 桁の commit を持つ配布物の置き場
- **WHEN** それぞれに `--channel beta --expect-version 0.2.5` と期待する commit を渡して配布物の検査を当てる
- **THEN** どちらも検査は 0 でない終了コードで終わり、`SOURCE.txt` が決まりと合わないことが示される

#### Scenario: サーバの Windows 版の依存の一覧は、更新係だけが持つ部品を含む
- **WHEN** サーバの Windows 版の配布物の `THIRD-PARTY-NOTICES.txt` を読み、更新係の実行ファイルの依存の木と突き合わせる
- **THEN** 更新係だけが持つ暗号化した接続の部品（`rustls` など。サーバは持たない）の項がある

#### Scenario: 使い回した Windows の配布物は、組んだ commit のソースの場所と印のまま上げる
- **GIVEN** この repo の CI の定義
- **WHEN** Windows の配布物の job の手順を読む
- **THEN** 配布物の置き場に書く手順（インストーラの試験と配布物の組み立て。`SOURCE.txt` と組み立ての印はここで作られる）は前の組み立てを引けなかったときだけ走り、成果物を上げる手順は引いた置き場を書き換えずにそのまま上げる

### Requirement: 正式な鍵を読むラベルの操作は、本人の承認を経る

THE SYSTEM SHALL 配布用の Environment `release` に、本人を必須の承認者として付け、管理者が承認を飛ばせない設定にする。承認されるまで、その Environment を使うラベルの操作の job は始まらず、正式な鍵も渡らない。
THE SYSTEM SHALL 本人がラベルの操作を起こして本人が承認する運用を止めない（自分の承認を禁じる設定を求めない）。
THE SYSTEM SHALL AI のエージェントが使う資格情報を、リポジトリの管理の権限と公開の承認の権限を持たないものにする。
THE SYSTEM SHALL 本人が鍵を置く手順の順を「エージェントの資格情報の切り替え → ルールセットと承認者 → 鍵」にする。
THE SYSTEM SHALL 守りの確かめの台本に、2 つの副コマンドを持たせる。どちらも、満たさなければ 0 でない終了コードで終わる。
- `approvals`: `release` に必須の承認者が付き、本人がその中にいて、管理者が承認を飛ばせないことを確かめる
- `agent-credential`: 今の資格情報がリポジトリの管理者でないことを確かめる
THE SYSTEM SHALL ラベルの操作の承認の後の job で、署名と配布元への書き込みの前に `approvals` を通し、通らなければ署名も書き込みもしない。
THE SYSTEM SHALL ラベルの操作の job の中の確かめが守りの本体でないことを、手順の文書に書く。job の定義は main の中の workflow で、main に入る変更が書き換えられるため。守りの本体は、GitHub が job を始める前に効く承認である。
THE SYSTEM SHALL 配布の台本（`tools/release/` と、ラベルの操作が呼ぶ `tools/` 直下の台本）と CI の設定（`.github/`）の持ち主を、`.github/CODEOWNERS` で本人だけにする。製品のコードには広げない。

導出元: ST52 の IMP-01（印を push できる人が main を通さずに正式な鍵を読めるかもしれない。後の Story で扱う → ST53）。扉 34。深掘り Q3（第 1 回の推奨）。premises P7・P8・P11・P12。review/deep.md R4。D11（仮）。
一度読まれた鍵は、読まれなかったことにできない。鍵を替えると配った APK は上書きできなくなり、全員に入れ直しを頼むことになる（ST52 の P2）。
公開の承認の権限は API から読めないので、資格情報がそれを持たないことは確認バッチで確かめる（tasks の「人間の確認待ち」）。
★ ST62: 承認を、印 `v*` の push の公開の job からラベルの操作の承認の後の job へ移した（FR-135 ★ 2026-11-21 補足。深掘り Q1・Q7。premises の P5・P11。review/deep.md R5・R6。D4（仮）・D13（仮））。workflow の定義は印の commit でなく main のものになる。
★ 2026-12-28: 持ち主の指定を足した（本人の承認を必須にする所は本人の言葉（作り始めてよい。2026-12-28。#645 のコメント）。並べる場所は AI が決めた）。main のルールで本人の承認を必須にする設定は本人が入れる（`docs/release.md` §3.2）。

#### Scenario: 配布の台本と CI の設定は、本人を持ち主に指定してある
- **GIVEN** `.github/CODEOWNERS` が無いか、決めた場所かラベルの操作が呼ぶ台本の 1 つが抜けているか、本人以外の持ち主か持ち主の無い行を足した偽の木
- **WHEN** 守りの確かめの台本の workflow の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わる。手を加えない木では通る

#### Scenario: 承認者の無い配布用の Environment では、公開の前の確かめが落ちる
- **GIVEN** `release` に保護の規則が無い偽の配布元
- **WHEN** `approvals` の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、必須の承認者が無いことが示される

#### Scenario: 管理者が承認を飛ばせる設定では、公開の前の確かめが落ちる
- **GIVEN** `release` に本人が必須の承認者として付いているが、管理者が承認を飛ばせる偽の配布元
- **WHEN** `approvals` の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、管理者が承認を飛ばせることが示される

#### Scenario: 本人が承認者で管理者が飛ばせなければ、公開の前の確かめを通る
- **GIVEN** `release` に本人が必須の承認者として付き、管理者が承認を飛ばせず、自分の承認を禁じる設定が無い偽の配布元
- **WHEN** `approvals` の確かめを走らせる
- **THEN** 確かめの終了コードは 0

#### Scenario: 本人が承認者にいなければ、公開の前の確かめが落ちる
- **GIVEN** `release` の必須の承認者が本人でない利用者だけの偽の配布元
- **WHEN** `approvals` の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わる

#### Scenario: 管理者の資格情報では、エージェントの資格情報の確かめが落ちる
- **GIVEN** リポジトリの権限が `admin: true` と返る偽の配布元
- **WHEN** `agent-credential` の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、管理者の権限があることが示される

#### Scenario: 管理者でない資格情報では、エージェントの資格情報の確かめを通る
- **GIVEN** リポジトリの権限が `admin: false`・`maintain: false`・`push: true` と返る偽の配布元
- **WHEN** `agent-credential` の確かめを走らせる
- **THEN** 確かめの終了コードは 0

#### Scenario: ラベルの操作の job は、署名と書き込みの前に承認者を確かめる
- **WHEN** 守りの確かめで、ラベルの workflow と `tools/release/label.sh` を読む
- **THEN** 承認の後の job の手順で、`check-guards.sh approvals` が署名の手順（`sign-apk.sh`）と配布元への書き込みより前にある。そうでなければ確かめは 0 でない終了コードで終わる

### Requirement: 正式版かベータ版のラベルを一度も付けていない番号の下書きは、90 日を過ぎると配布物を消し、その番号は組み直さずラベルも付けない

WHEN 番号付けの workflow が番号の job を走らせる THE SYSTEM SHALL その最後に、番号の下書きを消す手順（`tools/release/number.sh prune`）を走らせ、消す手順が 0 でない終了コードで終わっても番号の job を落とさず、番号の組み立てと置く job を止めない。消す手順が落ちたことは、run の注釈と要約に示す。
THE SYSTEM SHALL 消す手順で、説明文の `ashiato-built-at: <UTC の日時>` から 91 日を過ぎ（90 日に、書き込みの途中で消えないための 1 日の余白を足す）、配布元に記録のタグ `v<番号>` が無い番号の下書きだけを対象にし、先に説明文へ `ashiato-pruned: <UTC の日時>` の行を足してから、その下書きの配布物を消す。
THE SYSTEM SHALL 消す手順で、下書きのリリース・説明文の `ashiato-build:` と `ashiato-built-at:` の行・Git タグ `build-<番号>`・記録のタグ・公開リリースを消さない。
IF 説明文に `ashiato-built-at:` の行が無い、または配布元の記録のタグを読めない THEN THE SYSTEM SHALL 消す手順で何も消さない。
THE SYSTEM SHALL 消す手順を、リポジトリ変数 `ASHIATO_LABELS_OPEN` に依らずに進める（この change が入った時から消す）。
IF 下書きの説明文に `ashiato-pruned:` の行がある THEN THE SYSTEM SHALL 番号付けでその番号を組まず、置かない。
IF 下書きの説明文に `ashiato-pruned:` の行がある、または配布元に記録のタグ `v<番号>` が無く `ashiato-built-at:` から 90 日を過ぎている THEN THE SYSTEM SHALL その番号へラベルを付ける判定を、配布物を取り寄せる前に通さず、配布元に何も書かない。記録のタグのある番号（一度ラベルを付けた番号）は、90 日を過ぎても判定で断らない。
IF 配布元に記録のタグ `v<番号>` が無く、下書きの説明文に `ashiato-built-at:` の行が無い THEN THE SYSTEM SHALL 90 日を過ぎたかを決められないので、その番号へラベルを付ける判定を通さない（リリースの `created_at` は commit の日時を表す（P19）ので代わりに使わない。review/code.md R7）。

導出元: FR-135（★ 2026-12-03。ラベルを一度も付けていない番号の組み立ては 90 日で消し、消した番号には後からラベルを付けられない。ラベルを付けた番号の組み立てと番号の記録は消さない）・FR-134（同じ番号で中身の違う組み立てを作らない）。深掘り Q2（本人の答え: ラベルの無い番号は 90 日で消す）・Q4（前の番号へも動かせる）・Q11（本人の答え: この change が入った時から消す）。D8・D19・D20（仮）・D1（仮）。docs/audit/2026-12-03-st62-fr135-consistency.md の C3・C7・K1。
消すのが 91 日を過ぎた番号なのは、承認の後の判定（90 日まで）を通った書き込みの途中で配布物が消えないための 1 日の余白（D19）。開発版のラベルは数えない。

#### Scenario: ラベルを一度も付けていない番号の下書きは、91 日を過ぎると配布物だけを消す
- **GIVEN** 説明文に `ashiato-build: 0.2.1 <commit の 40 桁>` の行と 92 日前の `ashiato-built-at:` の行を持つ下書き `build-0.2.1`（5 つの配布物）があり、記録のタグ `v0.2.1` の無い偽の配布元
- **WHEN** 番号の下書きを消す手順を走らせる
- **THEN** 手順は下書き `build-0.2.1` の説明文に `ashiato-pruned:` の行を足す要求を出し、その後で 5 つの配布物を消す要求を出す
- **AND** 説明文を書き換える要求の本文に、もとの `ashiato-build: 0.2.1 <commit の 40 桁>` と `ashiato-built-at:` の行が残る
- **AND** 下書きのリリースを消す要求・Git タグ `build-0.2.1` を消す要求・記録のタグと公開リリースへの要求を出さない

#### Scenario: 記録のタグのある番号の下書きは、91 日を過ぎても消さない
- **GIVEN** 説明文に 92 日前の `ashiato-built-at:` の行を持つ下書き `build-0.2.1` があり、記録のタグ `v0.2.1` がある（公開リリースは取り下げて下書きに戻した）偽の配布元
- **WHEN** 番号の下書きを消す手順を走らせる
- **THEN** 手順は配布元へ書く要求を 1 つも出さない

#### Scenario: 90 日を過ぎていない番号の下書きは消さない
- **GIVEN** 説明文に 89 日前の `ashiato-built-at:` の行を持つ下書き `build-0.2.1` があり、記録のタグ `v0.2.1` の無い偽の配布元
- **WHEN** 番号の下書きを消す手順を走らせる
- **THEN** 手順は配布元へ書く要求を 1 つも出さない

#### Scenario: 90 日を過ぎて 91 日を過ぎていない番号の下書きは、余白の間は消さない
- **GIVEN** 説明文に 90 日と 12 時間前の `ashiato-built-at:` の行を持つ下書き `build-0.2.1` があり、記録のタグ `v0.2.1` の無い偽の配布元（今の日時は自己試験が固定する）
- **WHEN** 番号の下書きを消す手順を走らせる
- **THEN** 手順は配布元へ書く要求を 1 つも出さない

#### Scenario: 作った日時の行の無い下書きは消さない
- **GIVEN** `ashiato-built-at:` の行の無い下書き `build-0.2.1` があり、記録のタグ `v0.2.1` の無い偽の配布元
- **WHEN** 番号の下書きを消す手順を走らせる
- **THEN** 手順は配布元へ書く要求を 1 つも出さない

#### Scenario: 記録のタグを読めなければ、下書きを消さない
- **GIVEN** 92 日前の `ashiato-built-at:` の行を持つ下書き `build-0.2.1` があり、タグの一覧を読むと失敗する偽の配布元
- **WHEN** 番号の下書きを消す手順を走らせる
- **THEN** 手順は配布元へ書く要求を 1 つも出さない

#### Scenario: 変数が開いていなくても、ラベルの無い 91 日を過ぎた下書きを消す
- **GIVEN** 変数 `ASHIATO_LABELS_OPEN` を持たず、92 日前の `ashiato-built-at:` の行を持つ下書き `build-0.2.1`（5 つの配布物）があり、記録のタグ `v0.2.1` の無い偽の配布元
- **WHEN** 番号の下書きを消す手順を走らせる
- **THEN** 手順は下書き `build-0.2.1` の説明文に `ashiato-pruned:` の行を足す要求を出し、その後で 5 つの配布物を消す要求を出す

#### Scenario: 消し始めた後に落ちた下書きは、走らせ直すと残りの配布物を消す
- **GIVEN** 説明文に `ashiato-pruned:` の行があり、配布物が 2 つ残っている下書き `build-0.2.1` の偽の配布元
- **WHEN** 番号の下書きを消す手順を走らせる
- **THEN** 手順は残りの 2 つの配布物を消す要求だけを出す

#### Scenario: 消す手順が落ちると、注釈と要約に何が落ちたかを書く
- **GIVEN** 92 日前の `ashiato-built-at:` の行を持つ下書き `build-0.2.1`（5 つの配布物）があり、記録のタグ `v0.2.1` が無く、配布物を消す要求に失敗を返す偽の配布元
- **WHEN** run の要約のファイルを渡して、番号の下書きを消す手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、標準出力に `::error::` で始まる行を出し、要約のファイルに番号 `0.2.1` と落ちた要求を書く

#### Scenario: 消した番号は、番号付けを走らせ直しても組み直さない
- **GIVEN** 説明文に `ashiato-build: 0.2.1 <C の 40 桁>` と `ashiato-pruned:` の行を持ち、配布物の無い下書き `build-0.2.1` の偽の配布元
- **WHEN** commit C で、下書きが揃っているかを聞く手順と、番号の組み立てを置く手順を走らせる
- **THEN** 揃っているかを聞く手順は `complete=pruned` を出し、置く手順は 0 でない終了コードで終わって配布元へ書く要求を 1 つも出さない

#### Scenario: 消した番号にはラベルを付けない
- **GIVEN** 説明文に `ashiato-pruned:` の行を持ち、配布物の無い下書き `build-0.2.5` の偽の配布元
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、消した番号であることが示され、配布物を取り寄せる要求も配布元へ書く要求も出ない

#### Scenario: ラベルの無い 90 日を過ぎた番号にはラベルを付けない
- **GIVEN** 5 つの配布物が揃い、説明文に 90 日と 12 時間前の `ashiato-built-at:` の行を持つ下書き `build-0.2.5` があり、記録のタグ `v0.2.5` の無い偽の配布元（今の日時は自己試験が固定する。89 日と 12 時間前なら判定は通る）
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、90 日を過ぎた番号であることが示され、配布元へ書く要求は出ない

#### Scenario: 作った日時の行の無い下書きの番号には、記録のタグが無ければラベルを付けない
- **GIVEN** 5 つの配布物が揃い、説明文に `ashiato-built-at:` の行の無い下書き `build-0.2.5` があり、記録のタグ `v0.2.5` の無い偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、作った日時の行が無いことが示され、配布物を取り寄せる要求も配布元へ書く要求も出ない（記録のタグ `v0.2.5` があれば判定は通る）

#### Scenario: 記録のタグのある番号には、90 日を過ぎても正式版のラベルを戻せる
- **GIVEN** 5 つの配布物が揃い、説明文に 120 日前の `ashiato-built-at:` の行を持つ下書き `build-0.2.5` と記録のタグ `v0.2.5` があり、正式版のラベルが番号 `0.2.7` を指す偽の配布元
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は終了コード 0 で終わり、要約に前の番号へ戻すことが示される

#### Scenario: 番号付けの workflow は、番号の job の最後に下書きを消す手順を走らせる
- **WHEN** 番号付けの workflow を読む
- **THEN** 番号の job の最後の手順が `tools/release/number.sh prune` を走らせ、その手順は `continue-on-error: true` を持ち、変数 `ASHIATO_LABELS_OPEN` を渡さない

#### Scenario: 番号付けの workflow は、消した番号を組まない
- **WHEN** 番号付けの workflow を読む
- **THEN** 組み立ての job と置く job は、揃っているかの答えが `yes` か `pruned` のときは走らず、それ以外（`no` と、新しい番号で答えの無いとき）は走る

### Requirement: main への push の CI は、後の push で取り消されない

THE SYSTEM SHALL main への push の CI の run を、commit ごとに別の同時実行の組に入れる。取り消しと待ちは同じ組の中でだけ起きるので、main への push の run は後の main への push で取り消されず、待たされもしない。
THE SYSTEM SHALL PR の CI の run を、`ci-` に PR の ref を続けた名前の組に入れ、同じ PR に後の push が来たら走っている run を取り消す（`cancel-in-progress: true`）。
THE SYSTEM SHALL CI の定義のこの形を検査のスクリプトで確かめ、そのスクリプトとその自己試験を、毎回走る `chain` の job から呼ぶ。形が崩れた CI の定義では、検査は 0 でない終了コードで終わる。

導出元: CH32。design D1（仮）・D2（仮）。premises P1・P2・P3。
製品のコードを変える merge の run が、数分後の文書だけの merge の push で取り消されると、番号付けが走らず、番号の印が 1 つも無い間は製品の変更が番号に乗らない（依頼の事実 2026-12-05）。
組を ref のままにして取り消しだけを止める形は採らない —— 同じ組の待ちは 1 本しか持てず、待っている run が次の push で取り消される（premises P1）。
GitHub の上で実際に取り消されず待たされないことは、CI の定義からは確かめられない。merge の後に main の run の結論と開始の時刻で見る（tasks 4.1）。

#### Scenario: main への push の run は commit ごとの組に入る
- **WHEN** 検査のスクリプトが CI の定義を読む
- **THEN** workflow の単位の同時実行の組は、字面が `${{ github.event_name == 'push' && format('ci-push-{0}', github.sha) || format('ci-{0}', github.ref) }}` と一致する
- **AND** この字面は、main への push では `ci-push-` に commit の SHA を続けた名前になり、PR では `ci-refs/pull/<番号>/merge` になる

#### Scenario: PR の run は ref ごとの組で、後の push が来れば取り消される
- **WHEN** 検査のスクリプトが CI の定義を読む
- **THEN** workflow の単位の同時実行の組は `cancel-in-progress: true` を持つ
- **AND** 組の字面の PR の側は `format('ci-{0}', github.ref)` で、同じ PR の run は同じ組に入る

#### Scenario: job は自分の同時実行の組を持たない
- **WHEN** 検査のスクリプトが CI の定義を読む
- **THEN** `jobs` のどの job も `concurrency` を持たない

#### Scenario: 毎回走る job が、形の検査とその自己試験を呼ぶ
- **WHEN** 検査のスクリプトが CI の定義を読む
- **THEN** `chain` の job は、`./tools/check-version.sh` を走らせる段の直後に、形の検査の自己試験と形の検査を走らせる段をちょうど 1 つ持つ

#### Scenario: 同時実行の組の形が崩れた CI の定義では、検査が落ちる
- **WHEN** 検査のスクリプトが、次のどれか 1 つに崩した CI の定義の写しを読む: 組を `ci-${{ github.ref }}` に戻す・組を `ci-${{ github.ref }}` にして `cancel-in-progress: false` にする・正しい組の字面のまま `cancel-in-progress: false` にする・PR も commit ごとの組にする・同時実行の組を消す・job に同時実行の組を足す・`chain` の job から形の検査を呼ぶ段を消す
- **THEN** どの写しでも検査は 0 でない終了コードで終わる

#### Scenario: repo の CI の定義で検査が通る
- **WHEN** 検査のスクリプトが、repo の `.github/workflows/ci.yml` を読む
- **THEN** 検査は終了コード 0 で終わる

### Requirement: 収集アプリは、自分と同じ系統のサーバにだけ送り、系統が違えば知らせる

THE SYSTEM SHALL サーバの契約の問い合わせ（`GET /contract`）の応答に、見出し `Ashiato-Channel` でサーバの系統（開発版は `dev`、それ以外（正式版・ベータ版）は `official`）を載せる。答えの本文（`{"contract_version": <整数>}`）は変えない。
WHEN 収集アプリが送る契機の頭で、契約の版を読めた答え（200 で版を読めた本文）を得る THE SYSTEM SHALL 応答の系統が自分の系統と違えば、その契機では記録・生存信号・破棄の報告・原本の欠け・原本のどれも送らず、未送信を手元に残し、送らなかった理由（相手の系統と自分の系統）をログに残す。
THE SYSTEM SHALL 系統を、契約の版を読めた答えの見出しからだけ読み、見出し `Ashiato-Channel` を持たない読めた答え（系統を答えない古いサーバ）を正式版のサーバの答えとみなす。404・200 で読めない本文・401 などの答えは系統の判定に使わず、今どおりに扱う（404 は「サーバを更新してください」、読めない 200 は 24 時間の待ち、401 などは一時的な失敗）。
THE SYSTEM SHALL 系統が違うことを、契約の版で止めていること（「サーバを更新してください」の通知の条件）に数えない。
WHILE 系統の違いで送らずにいる THE SYSTEM SHALL 本人に「送り先が開発版のサーバです。送り先を確かめてください」（相手が `dev`）か「送り先が正式版のサーバです。送り先を確かめてください」（相手が `official`）と知らせる。携帯は画面の行と通知、PC は通知で、どちらも状態に入った契機で 1 回、続く間は前に出してから 24 時間ごとに出し直す。前に出した時刻は手元に持ち、収集アプリを起こし直しても 24 時間経つまで出し直さない。系統の違いの知らせは「サーバを更新してください」の知らせと別に出し、片方を消してももう片方は消さない。
WHEN 系統の違いで送らずにいた収集アプリに、同じ系統のサーバが答える THE SYSTEM SHALL 手元に残した未送信を今どおり送り、系統の違いの知らせを消す。
THE SYSTEM SHALL 系統が同じサーバには、今どおり送る。系統の違うサーバからも、読む口（携帯と PC の途絶の判定の問い合わせ・携帯の気分の通知の判断の問い合わせ）は今どおり引く。
導出元: FR-106（★ 2026-11-03 を含む）・FR-30（収集した記録は書き換えない）。深掘り Q6（推奨のまま: 開発版のサーバにだけ送る）。深掘り第 2 回 Q12（本人の答え: どちらの向きも止める）・Q13（本人の答え: ST50 の知らせと同じ形で知らせる）。深掘り第 3 回 Q15（本人の答え: 系統の違うサーバからも読む口は止めない）。review/deep.md R1。D7・D12（仮）・D13・D14（仮）。
CH33（2026-12-08。review/code.md R22）: 携帯の上限の 7 日前の知らせは CH33 で無くなったので、その知らせに系統の違いの文を添える 1 文と Scenario を外した（D16（仮））。
系統を本文の欄でなく見出しで運ぶのは、送信契約の問い合わせの答えの形（正典 record-envelope「S-01 は受け付ける送信契約の版を、問い合わせの口で答える」）を変えないため。

#### Scenario: 開発版のサーバは、契約の問い合わせに系統 dev を答える
- **GIVEN** 開発版として振る舞うサーバ
- **WHEN** API の合言葉で `GET /contract` を引く
- **THEN** 200 で、見出し `Ashiato-Channel` は `dev`、本文は `{"contract_version": <今と同じ値>}` だけ

#### Scenario: 正式版のサーバは、契約の問い合わせに系統 official を答える
- **GIVEN** 正式版として振る舞うサーバ
- **WHEN** API の合言葉で `GET /contract` を引く
- **THEN** 200 で、見出し `Ashiato-Channel` は `official`、本文は `{"contract_version": <今と同じ値>}` だけ

#### Scenario: 開発版の PC の収集アプリは、正式版のサーバに何も送らず手元に残す
- **GIVEN** 未送信に記録が 3 件ある開発版の PC の収集アプリと、契約の問い合わせに見出し `Ashiato-Channel: official` を付けて答える偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 偽のサーバに届いた要求は契約の問い合わせだけで、未送信は 3 件のまま、ログに相手の系統 `official` と自分の系統 `dev` がある

#### Scenario: 正式版の PC の収集アプリは、開発版のサーバに何も送らず手元に残す
- **GIVEN** 未送信に記録が 3 件ある正式版の PC の収集アプリと、契約の問い合わせに見出し `Ashiato-Channel: dev` を付けて答える偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 偽のサーバに届いた要求は契約の問い合わせだけで、未送信は 3 件のまま、ログに相手の系統 `dev` と自分の系統 `official` がある

#### Scenario: 開発版の PC の収集アプリは、開発版のサーバには今どおり送る
- **GIVEN** 未送信に記録が 3 件ある開発版の PC の収集アプリと、契約の問い合わせに見出し `Ashiato-Channel: dev` を付けて答える偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 3 件が取り込み口へ送られ、未送信は 0 件になる

#### Scenario: 系統を答えない古いサーバは、正式版のサーバとみなす
- **GIVEN** 契約の問い合わせに見出し `Ashiato-Channel` を付けず `{"contract_version":1}` だけを答える偽のサーバ
- **WHEN** 正式版と開発版の PC の収集アプリに、それぞれ送る契機が 1 回来る
- **THEN** 正式版は未送信を送り、開発版は何も送らずに手元に残す

#### Scenario: 系統が違って送らない間は、サーバを更新してくださいの通知を出さない
- **GIVEN** 開発版の PC の収集アプリと、見出し `Ashiato-Channel: official` を付けて答える偽のサーバ
- **WHEN** 送る契機が 3 日にわたって何度も来る
- **THEN** 「サーバを更新してください」の通知は出ず、契約の版で止めている状態にならない

#### Scenario: 開発版の携帯の収集アプリは、正式版のサーバに何も送らず手元に残す
- **GIVEN** 未送信に記録がある開発版の携帯の収集アプリと、契約の問い合わせに見出し `Ashiato-Channel: official` を付けて答える偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 記録・生存信号・破棄の報告・原本の欠け・原本のどれも送られず、未送信の件数は変わらず、ログに相手の系統 `official` と自分の系統 `dev` がある

#### Scenario: 正式版の携帯の収集アプリは、開発版のサーバに何も送らず手元に残す
- **GIVEN** 未送信に記録がある正式版の携帯の収集アプリと、契約の問い合わせに見出し `Ashiato-Channel: dev` を付けて答える偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 記録・生存信号・破棄の報告・原本の欠け・原本のどれも送られず、未送信の件数は変わらず、ログに相手の系統 `dev` と自分の系統 `official` がある

#### Scenario: 開発版の携帯の収集アプリは、開発版のサーバには今どおり送る
- **GIVEN** 未送信に記録がある開発版の携帯の収集アプリと、契約の問い合わせに見出し `Ashiato-Channel: dev` を付けて答える偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 未送信の記録が取り込み口へ送られる

#### Scenario: 系統が違って送らない間、PC の収集アプリは送り先を確かめるよう知らせる
- **GIVEN** 開発版の PC の収集アプリと、契約の問い合わせに見出し `Ashiato-Channel: official` を付けて答える偽のサーバと、偽の通知の口
- **WHEN** 送る契機が 1 回来る
- **THEN** 札 `channel` の通知が 1 回出て、文に「送り先が正式版のサーバです。送り先を確かめてください」があり、「サーバを更新してください」は無い

#### Scenario: 系統の違いの知らせは、続く間 24 時間ごとに出し直す
- **GIVEN** 系統の違いで送らずにいて、札 `channel` の通知を出した PC の収集アプリ
- **WHEN** 送る契機が 23 時間後と 24 時間後に来る（どちらも系統の違うサーバが答える）
- **THEN** 23 時間後には出し直さず、24 時間後に 1 回出し直す

#### Scenario: 送り先を直すと、PC の収集アプリは手元に残した記録を送り、系統の違いの知らせを消す
- **GIVEN** 系統の違いで送らずに未送信が 3 件あり、札 `channel` の通知を出した開発版の PC の収集アプリ
- **WHEN** 送り先を、見出し `Ashiato-Channel: dev` を付けて答える偽のサーバに替えて、送る契機が 1 回来る
- **THEN** 3 件が取り込み口へ送られて未送信は 0 件になり、札 `channel` の通知が消える

#### Scenario: 契約の問い合わせが 404 なら、系統の違いの知らせでなく更新を促す
- **GIVEN** 開発版の PC の収集アプリと、`GET /contract` に 404 を返す偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 札 `contract` の「サーバを更新してください」の通知が出て、札 `channel` の通知は出ない

#### Scenario: 契約の問い合わせが読めない 200 なら、系統の違いの知らせを出さない
- **GIVEN** 開発版の PC の収集アプリと、`GET /contract` に 200 で HTML の本文（見出し `Ashiato-Channel` なし）を返す偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 札 `channel` の通知も札 `contract` の通知も出ず、ログに `channel_mismatch` は無く、契約の版の待ちの理由に「読めない答え」が記録される

#### Scenario: 契約の問い合わせが 401 なら、系統の違いの知らせを出さない
- **GIVEN** 開発版の PC の収集アプリと、`GET /contract` に 401 を返す偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 札 `channel` の通知も札 `contract` の通知も出ず、ログに `channel_mismatch` は無く、契約の版の待ちの状態に入らない

#### Scenario: 系統の違いの知らせの時刻は、収集アプリを起こし直しても引き継ぐ
- **GIVEN** 系統の違いで送らずにいて、札 `channel` の通知を出した PC の収集アプリ
- **WHEN** 1 時間後に収集アプリを起こし直し、系統の違うサーバが答える送る契機が来る
- **THEN** 札 `channel` の通知は出し直さない

#### Scenario: 系統の違いの知らせを消しても、サーバを更新してくださいの知らせは消えない
- **GIVEN** 札 `contract` の「サーバを更新してください」の通知と、札 `channel` の系統の違いの通知の両方を出した PC の収集アプリ
- **WHEN** 系統の違いの状態だけが抜ける（同じ系統のサーバが答え、契約の版の待ちは続く）
- **THEN** 札 `channel` の通知は消え、札 `contract` の通知は残る

#### Scenario: 系統が違って送らない間、携帯の収集アプリは画面の行と通知で送り先を確かめるよう知らせる
- **GIVEN** 正式版の携帯の収集アプリと、契約の問い合わせに見出し `Ashiato-Channel: dev` を付けて答える偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 画面の行と通知に「送り先が開発版のサーバです。送り先を確かめてください」が出て、「サーバを更新してください」の通知は出ない

#### Scenario: 送り先を直すと、携帯の収集アプリは手元に残した記録を送り、系統の違いの知らせを消す
- **GIVEN** 系統の違いで送らずに未送信が残り、系統の違いの通知を出した正式版の携帯の収集アプリ
- **WHEN** 見出し `Ashiato-Channel: official` を付けて答える偽のサーバに替えて、送る契機が 1 回来る
- **THEN** 未送信の記録が取り込み口へ送られ、系統の違いの通知と画面の行が消える

#### Scenario: 系統の違いの知らせは、携帯でも続く間 24 時間ごとに出し直す
- **GIVEN** 系統の違いで送らずにいて、系統の違いの通知を出した携帯の収集アプリ
- **WHEN** 送る契機が 23 時間後と 24 時間後に来る（どちらも系統の違うサーバが答える）
- **THEN** 23 時間後には出し直さず、24 時間後に 1 回出し直す

#### Scenario: 契約の問い合わせが 404 なら、携帯の収集アプリは系統の違いの知らせでなく更新を促す
- **GIVEN** 開発版の携帯の収集アプリと、`GET /contract` に 404 を返す偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 系統の違いの通知と画面の行は出ず、`Log.w` に相手の系統は無く、「サーバを更新してください」の通知が出る

#### Scenario: 契約の問い合わせが読めない 200 なら、携帯の収集アプリは系統の違いの知らせを出さない
- **GIVEN** 開発版の携帯の収集アプリと、`GET /contract` に 200 で HTML の本文（見出し `Ashiato-Channel` なし）を返す偽のサーバ
- **WHEN** 送る契機が 1 回来る
- **THEN** 系統の違いの通知と画面の行も「サーバを更新してください」の通知も出ず、`Log.w` に相手の系統は無く、契約の版の待ちの理由に「読めない答え」が記録される

#### Scenario: 系統の違うサーバからも、携帯の収集アプリは途絶の判定を今どおり引く
- **GIVEN** 送る契機で、契約の問い合わせに見出し `Ashiato-Channel: official` を付けて答える偽のサーバから系統の違いを知り、送らずにいる（系統の違いの知らせを出した）開発版の携帯の収集アプリ
- **WHEN** 途絶の判定を問い合わせる契機が来る
- **THEN** 同じ偽のサーバに `GET /outages` が引かれる

#### Scenario: 系統の違うサーバからも、PC の収集アプリは途絶の判定を今どおり引く
- **GIVEN** 送る契機で、契約の問い合わせに見出し `Ashiato-Channel: official` を付けて答える偽のサーバから系統の違いを知り、送らずにいる（系統の違いの知らせを出した）開発版の PC の収集アプリ
- **WHEN** 途絶の判定を問い合わせる契機が来る
- **THEN** 同じ偽のサーバに `GET /outages` が引かれる

### Requirement: PC の更新の入れ替えと戻しで起こす版は、二重起動の検査で断られない

THE SYSTEM SHALL 更新の窓が収集アプリが動いているかを、生存印の時刻ではなく、置き場のロック `collector.lock` が掛かっているかで決める（落ちて 2 分以内の収集アプリを「動いている」とみなして、止まるのを待って失敗しない）。
THE SYSTEM SHALL 更新の窓が生存印 `update-alive.json` を消すのを、動いている収集アプリに止まるよう頼むときだけにする（落ちた後の生存印は残す）。
WHEN 更新の窓が、動いている前の版に止まるよう頼み、前の版が止まった印を返す THE SYSTEM SHALL 新しい版を、窓を持たない収集のプロセス（引数 `--collect`）として起こし、新しい版は前の版がロックを手放すのを待って収集を始める。更新の窓から起こした版は、生存印を書かない前の版を疑う判定（生存印が無く、止まっていた期間の印が 150 秒より新しく、正しく止めた印も無い）を見ない（止めた直後・落ちた直後の印で断らない）。
WHEN 新しい版が 1 分以内に動き出さず、前の版に戻す THE SYSTEM SHALL 新しい版のプロセスを終わらせてから前の版を窓を持たない収集のプロセスとして起こし、前の版は新しい版が手放したロックを取って収集を始める。
THE SYSTEM SHALL 入れ替えと戻しの間に、前の版と新しい版が同時に収集しない（ロックを持つプロセスだけが収集する）。

導出元: CH37。深掘り第 1 回の聞かずに決めたもの C6。review/deep.md R12・R14。premises P3。正典 distribution の Requirement「PC の収集アプリは、本人が確かめてから自分を新しい版に入れ替え、動き出さなければ前の版に戻す」（入れ替えの間に同時に収集しない・戻す）。review/spec.md R1・R8・R9。design D6（仮）。
引数 `--collect` は「起こし直さずにそのプロセスで収集する」の意味で、Q1 の答えに依らずに使う（窓を残す答えなら、どの起動もそのプロセスで収集するので、付けても付けなくても同じ）。
この change の版へ上がる最初の 1 回は、前の版の更新の窓が行う。前の版の窓が新しい版を起こすときは引数を付けないので、新しい版は起動した側のプロセスとして窓を持たないプロセスを起こし直して収集を始める（design D6（仮）の Risks）。

#### Scenario: 動いている収集アプリを更新で入れ替えると、新しい版が動き出す

- **GIVEN** 版 `0.4.0` で収集している PC の収集アプリと、手元の受け手が返す版 `0.5.0` の配布物（どちらもこの change の版の組み立てで、版は試験の組み立ての差し込みで焼き分ける）
- **WHEN** `update` の口で `y` と答える
- **THEN** 窓に「0.5.0 に入れ替えました」が出て、版 `0.5.0` の収集アプリのプロセスが 1 つ動いていて、生存印の版は `0.5.0`、ログに `already_running` の行が無い

#### Scenario: 新しい版が動き出さずに戻すと、前の版が動き出す

- **GIVEN** 版 `0.4.0` で収集している PC の収集アプリと、生存印を書かない版 `0.5.0` の配布物
- **WHEN** `update` の口で `y` と答え、1 分待つ
- **THEN** 窓に「新しい版 0.5.0 が動き出さなかったので、0.4.0 に戻しました」が出て、版 `0.4.0` の収集アプリのプロセスが 1 つ動いていて、生存印の版は `0.4.0`

#### Scenario: 落ちた直後に更新しても、止まるのを待って失敗しない

- **GIVEN** 収集していたプロセスを強制終了した直後（生存印は 10 秒前の時刻）の置き場
- **WHEN** `update` の口で `y` と答える
- **THEN** 窓に「前の版が停止しない」が出ず、新しい版の収集アプリのプロセスが 1 つ動いている

### Requirement: 置く段は、PC の収集アプリを設定せずに置き、配布元に問い合わせないことと、止めた直後に 1 回起こし直しても動き続けることを確かめる

THE SYSTEM SHALL 置く段で、配る形の PC の収集アプリの zip を、送り先を設定せず、前の置き場を消してから起こし、置き終わりまで送り先を設定しない。
THE SYSTEM SHALL 入れ終わってから決まった時間の後に PC の収集アプリを 1 回強制終了し、止めてから 5 秒後に同じ実行ファイルを起こし直す（落ちた直後に本人が起こし直した場面にあたる）。
IF 置く段の始まりより後の PC の収集アプリの確かめた記録に、宛先なしで配布元へ出なかった行のほかの行（確かめた・届かない・時間切れ・問い合わせの上限・見つからない・読めない答え、または読めない行）が 1 行でもある、または PC の収集アプリの更新の状態に最後に確かめた時刻か最新の版がある THEN THE SYSTEM SHALL 置く段を落とし、配布元へ問い合わせた行の数を出す。
IF 置き終わりに PC の収集アプリに送り先が設定されている THEN THE SYSTEM SHALL 置く段を落とす。
IF 置く間に、台本が止めた 1 回のほかに PC の収集アプリの収集のプロセスが終わる・番号が変わる、または起こし直した後に収集のプロセスが現れない・置き終わりに収集のプロセスが無い THEN THE SYSTEM SHALL 置く段を落とし、起こしたプログラムの出力と終了の状態を出す。
THE SYSTEM SHALL PC の収集アプリを起こした後、起こした側のプロセスが終わるまで（最長 70 秒）の読みを、収集のプロセスの終わり・番号の変わりに数えない。同じ名前のプロセスが 2 つ以上ある読みでは、前の読みにあった番号を収集のプロセスとする（起こした側のプロセスや、定期起動から起こされてすぐ終わるプロセスを数えない）。
THE SYSTEM SHALL 配布元へ問い合わせた行の数と宛先なしの行の数・止めてから起こし直すまでの間を、落ちない回にも 1 行ずつ出す。
THE SYSTEM SHALL 置き終わりに、PC の収集アプリが登録した定期起動のタスク `ashiato-collector` があれば消す（置く段の runner は使い捨てで、配る形の収集アプリは本物のタスクを登録する。Q2 の推奨に依る）。

導出元: CH22（もとの Requirement）・CH37。深掘り第 1 回の聞かずに決めたもの C5。review/deep.md R13。review/spec.md R9・R10・R18。design D5（仮）。
CH22 の本人の決定（CH22 深掘り第 1 回 Q1、2026-11-21）: 設定せずに置いたまま、5 分のあいだ落ちず・止まらず・誤りが続かず、外への問い合わせが 0 件であることを確かめる。PC の収集アプリの「確かめた記録が 1 回は有る」の判定は外す。この決定は変えない。
起こした側のプロセスの読みの扱いは Q1 の推奨（窓を持たないプロセスで収集する）に依る。窓を残す答えなら起こした側は無く、この読みの扱いは使われない。

もとの Requirement は、二重起動の検査（止まっていた期間の印が 150 秒より新しければ何もせずに終わる）に当たらないように、止めてから 150 秒より長く空けて起こし直していた。CH37 でこの検査を収集のプロセスの生死で決めるようにしたので、止めた直後に起こし直しても動き続けることを確かめる。
誤りの行は、Requirement「置く間に同じ誤りの行が続いたら…」が同じ規則で見る。

#### Scenario: 台本が止めたほかに PC の収集アプリが終われば落ちる

- **GIVEN** 台本が止める前、または台本の起こし直しより後に収集のプロセスが消える・番号が変わる PC の収集アプリの読み
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーに PC の収集アプリが終わったことがある

#### Scenario: 起こし直した PC の収集アプリが置き終わりに動いていなければ落ちる

- **GIVEN** 台本が止めた後、起こし直しより後にも収集のプロセスが現れない PC の収集アプリの読みと、2 回目の起動の出力と終了の状態
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーに起こし直した PC の収集アプリが動いていないことと、2 回目の起動の出力と終了の状態がある

#### Scenario: 起こした側のプロセスから収集のプロセスへ番号が移るのは、終わったと数えない

- **GIVEN** 起こした直後の読みに起こした側のプロセスの番号があり、起こした側が終わるまでに収集のプロセスの番号へ移り、その後は変わらない PC の収集アプリの読み
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は PC の収集アプリが終わったとして落ちない。番号の移りが起こした側が終わった後なら落ちる

#### Scenario: 定期起動からすぐ終わるプロセスが読みに混ざっても、終わったと数えない

- **GIVEN** 収集のプロセスの番号が続く読みの途中に、同じ名前のプロセスが 2 つある読みが 1 回ある
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は PC の収集アプリが終わった・番号が変わったとして落ちない

#### Scenario: PC の収集アプリの記録に配布元へ問い合わせた行が 1 行でもあれば落ちる

- **GIVEN** 置く段の始まりより後の時刻に、宛先なしの行と、「確かめた」「配布元に届かない」「問い合わせの上限」「時間切れ」のどれか 1 行を持つ PC の収集アプリの確かめた記録（または、最後に確かめた時刻と最新の版を持つ更新の状態・読めない行）
- **WHEN** 置く段の判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、標準エラーに PC の収集アプリが配布元へ問い合わせたことがある

#### Scenario: 配る形の PC の収集アプリは、設定せずに置くと配布元に問い合わせず、止めた直後に起こし直しても動き続ける

- **GIVEN** CI の Windows の runner で、置く段が配る形のサーバを入れた後
- **WHEN** 置く段が配る形の PC の収集アプリを設定せずに起こし、決まった時間の後に 1 回強制終了し、5 秒後に起こし直して、置き終わりまで置く
- **THEN** PC の収集アプリの確かめた記録には宛先なしの行のほかに行が無く（記録が無くてもよい）、更新の状態に最後に確かめた時刻が無く、送り先が設定されておらず、置き終わりに起こし直した収集のプロセスが動いていて、同じ誤りの行が続かない

### Requirement: 初めてラベルを付けるとき、配布物とは別に、Windows の実行ファイルへの署名ファイルを置く

WHEN ある番号に初めて正式版かベータ版のラベルを付ける THE SYSTEM SHALL その番号の公開リリースに、配布物とは別のファイル `ashiato-label-<番号>-build.sig` を、ほかの配布物と同じく公開の前に置く。
THE SYSTEM SHALL 署名ファイルに、番号・組み立てた commit・番号の下書きの Windows のサーバの zip と PC の収集アプリの zip に入っている 4 つの実行ファイル（`ashiato-setup.exe`・`ashiato-server.exe`・`ashiato-updater.exe`・`ashiato-collector-windows.exe`）それぞれの SHA-256・署名した鍵の指紋を持たせ、それらへの Ed25519 の署名を PC の署名の鍵で付ける。配布物（zip・APK）は組み直さず変えない。
WHEN 既に署名ファイルのある番号にラベルを付ける・ラベルを取り下げる THE SYSTEM SHALL 署名ファイルを作り直さず、置き直さず、消さない。
IF 公開リリースと配布物を置いた後、署名ファイルを置く前に手順が落ちた THEN THE SYSTEM SHALL 走らせ直したとき、署名ファイルを作って置き、置いた配布物には触れない。
IF 番号の commit の公開鍵の一覧（`tools/release/label-keys/`）が空 THEN THE SYSTEM SHALL 承認の前の判定で、その番号にラベルを付けられないことを示す。
IF 番号の commit の公開鍵の一覧に、承認の後に渡された PC の署名の鍵の公開鍵が無い THEN THE SYSTEM SHALL 配布元に何も書かずに止まり、その番号が今の署名の鍵を知らない組み立てであることを示す。
IF 番号の commit が読む署名ファイルの形の版（`tools/release/label-format`）が、ラベルを付けるときのスクリプトの作る形の版と違う THEN THE SYSTEM SHALL 配布元に何も書かずに止まり、形の版が違うことを示す。
THE SYSTEM SHALL PC の署名の鍵を、ラベルの操作の承認の後の移動の手順にだけ渡す（判定の job・取り下げの手順・ほかの workflow（番号付け・開発版・CI）には渡さない）。
THE SYSTEM SHALL 署名ファイルの名前を、今の更新の確認と PC の収集アプリの入れ替えが配布物として選ぶ名前（`ashiato-server-…-windows-x86_64.zip` など）と重ならない形にする。

導出元: FR-136（★ 2026-12-05。札を付けるときに配布物とは別の署名ファイルを置き、PC の中の公開鍵で確かめる。鍵は PC の署名のために新しく作り、承認の後の job にだけ渡す）。深掘り Q1・Q2（本人の答え）。D1・D2（仮）・D3（仮）。premises の P14・P19・P20。review/spec.md R7・R8・R12。

#### Scenario: 初めてのラベルで、署名ファイルを公開の前に置く
- **GIVEN** 番号 `0.2.5` の下書きに配布物が揃い、ラベルがまだどの番号にも無い偽の配布元と、使い捨ての PC の署名の鍵（公開鍵は番号の commit の `tools/release/label-keys/` にある）
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を、承認の後の段として走らせる
- **THEN** 公開リリース `v0.2.5` に `ashiato-label-0.2.5-build.sig` を置く要求が、公開する要求より前に出る

#### Scenario: 署名ファイルは、4 つの実行ファイルの SHA-256 と番号を持ち、公開鍵で通る
- **GIVEN** 上の手順で置いた `ashiato-label-0.2.5-build.sig` と、下書きの Windows のサーバの zip と PC の収集アプリの zip
- **WHEN** 署名ファイルを使い捨ての公開鍵で確かめ、zip から取り出した 4 つの実行ファイルの SHA-256 と照らす
- **THEN** 署名は通り、番号は `0.2.5`、commit は番号の commit で、4 つの実行ファイルの SHA-256 がすべて署名ファイルの行と同じ

#### Scenario: 署名ファイルを置いても、配布物は下書きと同じファイルのまま
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を、偽の配布元に向けて走らせる
- **THEN** 公開リリースに置くサーバの 2 つと PC の収集アプリの配布物の SHA-256 は、下書きの同じ名前の配布物と同じ

#### Scenario: 2 つ目のラベルでは、署名ファイルを作り直さない
- **GIVEN** ラベル `beta` を付けて署名ファイルを置いた番号 `0.2.5`
- **WHEN** ラベル `official` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** 署名の手順は呼ばれず、`ashiato-label-0.2.5-build.sig` を置く要求も消す要求も出ない

#### Scenario: 取り下げでは、署名ファイルを消さない
- **GIVEN** ラベルを付けて署名ファイルを置いた後、ラベルを別の番号へ動かした番号 `0.2.5`
- **WHEN** 番号 `0.2.5` を取り下げる手順を走らせる
- **THEN** `ashiato-label-0.2.5-build.sig` を消す要求は出ない

#### Scenario: 署名ファイルを置く前に落ちた番号は、走らせ直すと署名ファイルだけを足す
- **GIVEN** 公開リリース `v0.2.5` に配布物が揃い記録のタグもあるが、署名ファイルと公開とラベルの行がまだの偽の配布元
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を走らせ直す
- **THEN** 署名ファイルを置く要求・公開する要求・ラベルの行を書く要求だけが出て、配布物を置く要求は出ない

#### Scenario: 番号の commit に公開鍵が 1 つも無ければ、承認の前の判定が断る
- **GIVEN** `tools/release/label-keys/` に公開鍵が 1 つも無い commit の番号 `0.2.5`
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、公開鍵の無い組み立てなのでラベルを付けられないことが示される

#### Scenario: 番号の commit が今の署名の鍵の公開鍵を持たなければ、何も書かずに止まる
- **GIVEN** `tools/release/label-keys/` に、渡した PC の署名の鍵と違う公開鍵だけを持つ commit の番号 `0.2.5`
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を、承認の後の段として走らせる
- **THEN** 手順は 0 でない終了コードで終わり、今の署名の鍵を知らない組み立てであることが示され、配布元へ書く要求は出ない

#### Scenario: 番号の commit の署名ファイルの形の版が違えば、何も書かずに止まる
- **GIVEN** `tools/release/label-format` が、ラベルを付けるスクリプトの形の版と違う commit の番号 `0.2.5`
- **WHEN** ラベル `beta` を番号 `0.2.5` へ動かす手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、形の版が違うことが示され、配布元へ書く要求は出ない

#### Scenario: PC の署名の鍵は、承認の後の移動の手順にだけ渡す
- **WHEN** 守りの確かめで `.github/workflows/` の全部の workflow を読む
- **THEN** PC の署名の鍵の secret は、`label.yml` の Environment `release` を持つ job の移動の手順（`op == 'move'`）にだけ現れ、判定の job・取り下げの手順・ほかの workflow には無い。そうでなければ確かめは 0 でない終了コードで終わる

#### Scenario: 今の更新の確認と入れ替えは、署名ファイルを配布物に選ばない
- **GIVEN** `<番号>-build` の名前の 4 つの配布物と `ashiato-label-0.2.5-build.sig` を持つ公開リリースの一覧
- **WHEN** サーバ・PC の収集アプリ・携帯の収集アプリの配布物の選び方を当てる
- **THEN** どの部品の選び方も `ashiato-label-0.2.5-build.sig` を選ばない

### Requirement: 配る組み立ては、リポジトリに置いた PC の公開鍵だけを信じる

THE SYSTEM SHALL 配る形のインストーラと PC の収集アプリに、組み立てた commit の `tools/release/label-keys/` にある公開鍵をすべて、署名ファイルを確かめる鍵として組み込む。公開鍵が 1 つも無い commit の配る組み立ても組み、その組み立てはどの署名ファイルも通さない。
THE SYSTEM SHALL 試験の組み立てにだけ、試験用の環境変数で渡した公開鍵を 1 つ足して信じさせる。配る組み立ては、その環境変数を読まず、名前も持たない。
THE SYSTEM SHALL 署名ファイルの確かめを外す起動の引数・環境変数・設定を持たない（試験用の環境変数は信じる鍵を足すだけで、確かめを外さない）。
THE SYSTEM SHALL 試験の鍵をリポジトリと成果物に置かない（試験の組み立てのたびに使い捨ての鍵を作り、組み終えたら秘密の鍵を消す）。

導出元: FR-136（★ 2026-12-05）。深掘り Q2。defaults C2。D3（仮）・D4（仮）・D19。review/spec.md R2・R8。

#### Scenario: 配る組み立ては、リポジトリに置いた公開鍵の署名ファイルを通し、ほかの鍵の署名ファイルを通さない
- **GIVEN** 使い捨ての公開鍵を 1 つ `tools/release/label-keys/` に置いた木で、配る形で組んだ Windows の実行ファイル
- **WHEN** その鍵で署名した署名ファイルと、別の使い捨ての鍵で署名した署名ファイルを、それぞれ確かめさせる
- **THEN** 前者は通り、後者は通らない

#### Scenario: 配る形の実行ファイルは、試験の鍵の環境変数の名前を持たない
- **GIVEN** 配る形で組んだ Windows のサーバの zip と PC の収集アプリの zip
- **WHEN** 配布物の検査を当てる
- **THEN** `ashiato-setup.exe` と `ashiato-collector-windows.exe` のどちらの文字列にも `ASHIATO_SETUP_TEST_LABEL_PUBKEY`・`ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY` が無く、検査の終了コードは 0。名前を足した実行ファイルでは 0 でない終了コードで終わり、名前が示される

#### Scenario: 公開鍵の無い commit の配る組み立ても組める
- **GIVEN** `tools/release/label-keys/` に公開鍵が 1 つも無い木
- **WHEN** 配る形の Windows の zip を組む
- **THEN** 組み立ての終了コードは 0 で、その組み立てのインストーラは、どの鍵で署名した署名ファイルも通さない

#### Scenario: どの起動の引数を付けても、署名ファイルの無い組み立ては止まる
- **GIVEN** 正式版の系統のサーバが入った PC と、署名ファイルを持たない正式版の系統のインストーラと PC の収集アプリ
- **WHEN** インストーラのサブコマンド install と PC の収集アプリの起動に、それぞれが受け付ける起動の引数を 1 つずつ付けて走らせる
- **THEN** どの組み合わせでも署名ファイルの確かめで止まる

#### Scenario: 試験の組み立ての zip は、使い捨ての試験の鍵の署名ファイルを持ち、秘密の鍵を残さない
- **WHEN** 試験の形の Windows の zip を組む（`package.sh windows --test-build`）
- **THEN** 置き場に、サーバの zip・PC の収集アプリの zip・その実行ファイルへの試験の鍵の署名ファイルが並び、試験の公開鍵は zip の置き場の外の別のファイルにあり、秘密の鍵はどこにも無い

### Requirement: このインストーラは、正式版の系統の入った PC に、ラベルを一度も付けていない組み立てを入れない

WHEN 正式版の系統（版番号に `-dev.` を持たない）のインストーラのサブコマンド install（初めてのインストール・入れ直し・更新・中断した更新の再開）が走り、その PC に正式版の系統の部品が入っている THE SYSTEM SHALL 何かを書く前（サービスを止める・プログラムを置く・中断した更新を再開する前）に、自分の番号の署名ファイル `ashiato-label-<番号>-build.sig` を、インストーラと同じフォルダ、呼んだ人のダウンロードのフォルダの順に探して確かめる。確かめは網に繋がずに行う（配布元に問い合わせない）。
THE SYSTEM SHALL 「正式版の系統の部品が入っている」を、正式版の状態の置き場の設定（`server.json`・`owner.json`）・正式版の D-01・正式版のサーバの実行ファイル・呼んだ人のプロファイルの下の PC の収集アプリの正式版の置き場のどれか 1 つがあることとする（プログラムを消した後に状態が残っていても「入っている」）。
THE SYSTEM SHALL 署名ファイルの確かめを、組み込んだ鍵で署名が通り、番号が自分の版番号と同じで、同じフォルダの `ashiato-setup.exe`・`ashiato-server.exe`・`ashiato-updater.exe` の SHA-256 が署名ファイルの行と同じときだけ通す。
IF 署名ファイルが見つからない・通らない THEN THE SYSTEM SHALL 何も書かずに 0 でない終了コードで止まり、コンソールに、入れようとした組み立ての版と「ラベルを一度も付けていない組み立ては、正式版の上に入れません」と、理由（署名ファイルが無い・合わない）を表示する。署名ファイルが無いときは、配布元から zip と一緒に落とすファイルの名前を表示する。
WHEN 署名ファイルが通り、インストールか更新を終える THE SYSTEM SHALL 署名ファイルをプログラムの置き場にサーバの実行ファイルと並べて置く。
THE SYSTEM SHALL 正式版の系統の部品が何も入っていない PC では、署名ファイルを確かめずに進む。開発版のインストーラは確かめない。
WHEN 正式版の系統のインストーラのサブコマンド repair が走り、その PC に正式版の系統の部品が入っている THE SYSTEM SHALL repair は最後に install を呼んで実行ファイルを置き換えうるので、サービスを止める・秘密を作り直す前に、install と同じ確かめを掛ける（通らなければ同じく何も書かずに止まる）。
THE SYSTEM SHALL サブコマンド rollback・uninstall・password・update-check では確かめない（前の版へ戻すこと・消すことを止めない）。
この守りを持つのは、この Requirement を実装したインストーラだけで、それより前の組み立てのインストーラは守りを持たない（入っている側のサーバの守りで受ける。FR-117・FR-129）。

導出元: FR-136（入れずに止める。開発版の上は対象にしない）。深掘り Q1（網に繋がない）。defaults C5・C7。D5・D18。premises の P4・P21。review/spec.md R8・R14。

#### Scenario: 正式版のサーバが入った PC に、署名ファイルの無い組み立てを入れようとすると、何も書かずに止まる
- **GIVEN** 正式版の系統のサーバが入った PC と、署名ファイルを持たない正式版の系統の別の版の zip を展開したフォルダ
- **WHEN** そのフォルダのインストーラでサブコマンド install を走らせる
- **THEN** 終了コードは 0 でなく、コンソールに入れようとした版と「ラベルを一度も付けていない組み立ては、正式版の上に入れません」と署名ファイルの名前が出て、サービスの状態・プログラムの置き場・状態の置き場は走らせる前と同じ

#### Scenario: 署名ファイルが通る組み立ては、正式版のサーバの上に更新として入り、署名ファイルを置く
- **GIVEN** 正式版の系統のサーバが入った PC と、試験の鍵の署名ファイルを同じフォルダに持つ試験の組み立ての別の版の zip
- **WHEN** 試験用の環境変数で試験の公開鍵を渡し、そのフォルダのインストーラでサブコマンド install を走らせる
- **THEN** 更新の手順が通り、プログラムの置き場に `ashiato-label-<番号>-build.sig` がある

#### Scenario: 署名ファイルの確かめは、網に繋がずに通る
- **GIVEN** 外への通信を塞いだ PC に入った正式版の系統のサーバと、試験の鍵の署名ファイルを持つ試験の組み立ての別の版
- **WHEN** 試験用の環境変数で試験の公開鍵を渡し、サブコマンド install を走らせる
- **THEN** 署名ファイルの確かめは通って更新の手順へ進み、塞いだ通信の記録に、インストーラからの外への接続の試みは無い

#### Scenario: 署名ファイルがダウンロードのフォルダにあっても通る
- **GIVEN** 正式版の系統のサーバが入った PC と、試験の鍵の署名ファイルを呼んだ人のダウンロードのフォルダにだけ持つ試験の組み立ての zip を展開したフォルダ
- **WHEN** 試験用の環境変数で試験の公開鍵を渡し、サブコマンド install を走らせる
- **THEN** 署名ファイルの確かめは通り、更新の手順へ進む

#### Scenario: 実行ファイルを 1 つ替えた組み立ては、署名ファイルがあっても止まる
- **GIVEN** 試験の鍵の署名ファイルを持つ試験の組み立ての zip を展開し、`ashiato-server.exe` だけを別の組み立てのものに替えたフォルダ
- **WHEN** 正式版の系統のサーバが入った PC で、試験用の環境変数で試験の公開鍵を渡してサブコマンド install を走らせる
- **THEN** 終了コードは 0 でなく、署名ファイルが合わないことが示され、何も書かれない

#### Scenario: 別の番号の署名ファイルでは止まる
- **GIVEN** 正式版の系統のサーバが入った PC と、別の番号の署名ファイルを自分の番号の名前に変えて置いたフォルダ
- **WHEN** 試験用の環境変数で試験の公開鍵を渡し、サブコマンド install を走らせる
- **THEN** 終了コードは 0 でなく、署名ファイルが合わないことが示され、何も書かれない

#### Scenario: 信じない鍵の署名ファイルでは止まる
- **GIVEN** 正式版の系統のサーバが入った PC と、試験の鍵の署名ファイルを置いたフォルダ
- **WHEN** 試験の公開鍵を渡さずに、サブコマンド install を走らせる
- **THEN** 終了コードは 0 でなく、署名ファイルが合わないことが示され、何も書かれない

#### Scenario: 何も入っていない PC には、署名ファイルの無い組み立ても入る
- **GIVEN** 正式版の系統の部品が何も無い PC と、署名ファイルを持たない正式版の系統の zip
- **WHEN** サブコマンド install を走らせる
- **THEN** 初めてのインストールが通る

#### Scenario: 消した後に状態が残っている PC は、入っているとみなす
- **GIVEN** 正式版のサーバを uninstall し、状態の置き場の設定と D-01 が残った PC
- **WHEN** 署名ファイルを持たない正式版の系統の組み立てでサブコマンド install を走らせる
- **THEN** 終了コードは 0 でなく、何も書かれない

#### Scenario: PC の収集アプリの置き場だけがある PC も、入っているとみなす
- **GIVEN** サーバは無く、呼んだ人のプロファイルの下に PC の収集アプリの正式版の置き場がある PC
- **WHEN** 署名ファイルを持たない正式版の系統のサーバの組み立てでサブコマンド install を走らせる
- **THEN** 終了コードは 0 でなく、何も書かれない

#### Scenario: 中断した更新が残っていても、再開より前に止まる
- **GIVEN** 更新の途中で止まった印（`update\state.json`）が残る正式版のサーバの PC
- **WHEN** 署名ファイルを持たない正式版の系統の組み立てでサブコマンド install を走らせる
- **THEN** 終了コードは 0 でなく、印・サービス・プログラムの置き場は走らせる前と同じ

#### Scenario: 開発版の組み立ては、署名ファイルを確かめない
- **GIVEN** 正式版の系統のサーバと開発版のサーバが入った PC
- **WHEN** 署名ファイルを持たない開発版の別の版のインストーラでサブコマンド install を走らせる
- **THEN** 開発版の更新の手順へ進み、署名ファイルの確かめで止まらない

#### Scenario: 戻しは、署名ファイルが無くても止めない
- **GIVEN** 正式版の系統のサーバが入った PC と、署名ファイルを持たない正式版の系統のインストーラ
- **WHEN** そのインストーラでサブコマンド rollback を走らせる
- **THEN** 署名ファイルの確かめで止まらず、戻しの手順へ進む

#### Scenario: 削除は、署名ファイルが無くても止めない
- **GIVEN** 正式版の系統のサーバが入った PC と、署名ファイルを持たない正式版の系統のインストーラ
- **WHEN** そのインストーラでサブコマンド uninstall を走らせる
- **THEN** 署名ファイルの確かめで止まらず、削除の手順へ進む

#### Scenario: 修復は、実行ファイルを置き換えうるので署名ファイルを確かめる
- **GIVEN** 正式版の系統のサーバが入った PC と、署名ファイルを持たない正式版の系統のインストーラ
- **WHEN** サブコマンド repair を、守りの判定の関数に当てる
- **THEN** 「確かめる」と判定される（開発版のインストーラなら「確かめない」）

#### Scenario: パスワード・更新の確認のサブコマンドは、署名ファイルを確かめない
- **GIVEN** 正式版の系統のサーバが入った PC と、署名ファイルを持たない正式版の系統のインストーラ
- **WHEN** サブコマンド password・update-check を、守りの判定の関数にそれぞれ当てる
- **THEN** どのサブコマンドも「確かめない」と判定される

### Requirement: 正式版の系統の PC の収集アプリは、起動のたびに自分がラベル付きかを確かめ、そうでなければ収集を始めない

WHEN 正式版の系統の PC の収集アプリが、正式版の置き場（`%LOCALAPPDATA%\ashiato\collector`）を状態の置き場として起動する THE SYSTEM SHALL 起動の引数（引数なし・`--setup`・`update`・`update-check`・`--install-autostart`）に依らず、何かを始める前に、実行ファイルの横の `ashiato-label-<番号>-build.sig` を確かめる。`--config-from-env` で起こしても、置き場が正式版の置き場なら確かめる。その PC に正式版の系統の部品がまだ何も無くても確かめる（PC の収集アプリでは、起動することがその PC に入れることに当たる）。
THE SYSTEM SHALL 状態の置き場が正式版の置き場かを、同じフォルダを指すかで決める（`.`・`..`・大文字小文字・短い名前・ジャンクションの違う字面でも正式版の置き場とみなす）。正式版の系統で `LOCALAPPDATA` が読めなければ確かめる。
THE SYSTEM SHALL 確かめを、組み込んだ鍵で署名が通り、番号が自分の版番号と同じで、`ashiato-collector-windows.exe` の行の SHA-256 が自分の実行ファイルの SHA-256 と同じときだけ通す。確かめは網に繋がずに行う。
IF 署名ファイルが無い・通らない THEN THE SYSTEM SHALL 収集・送信・未送信への書き込み・自動起動のスクリプトの書き換え・設定の保存を始めずに 0 でない終了コードで終わり、通知とログに、自分の版と「ラベルを一度も付けていない組み立てなので収集を始めません」と、理由（署名ファイルが無い・合わない）を示す。未送信と除外の登録と設定には触れない。
THE SYSTEM SHALL 開発版の組み立てと、正式版の置き場でない置き場で起こした組み立ては確かめない。

導出元: FR-136（★ 2026-12-05 補足。C-02 は起動のたびに署名ファイルを確かめ、札を一度も付けていない組み立てなら収集を始めずに止まり、理由を通知で示す）。深掘り Q3（本人の答え）。defaults C2・C5。D6（仮）。review/spec.md R1・R14。

#### Scenario: 何も入っていない PC で初めて起こしても、署名ファイルが無ければ収集を始めない
- **GIVEN** 正式版の置き場が無い PC と、横に署名ファイルの無い正式版の系統の PC の収集アプリ
- **WHEN** 引数なしで起こす
- **THEN** 終了コードは 0 でなく、通知とログに版と「ラベルを一度も付けていない組み立てなので収集を始めません」が出て、未送信の置き場に記録が積まれず、自動起動のスクリプトは作られない

#### Scenario: 置き場ができた後の起動でも、署名ファイルが無ければ収集を始めず、未送信に触れない
- **GIVEN** 未送信と除外の登録と設定のある正式版の置き場と、横に署名ファイルの無い正式版の系統の PC の収集アプリ
- **WHEN** 引数なしで起こす
- **THEN** 収集を始めずに終わり、未送信・除外の登録・設定のファイルの中身は起こす前と同じ

#### Scenario: 正式版のサーバのある PC でも、署名ファイルが合わなければ収集を始めない
- **GIVEN** 正式版のサーバが入った PC と、横に別の番号の署名ファイルを自分の番号の名前で置いた PC の収集アプリ
- **WHEN** 引数なしで起こす
- **THEN** 収集を始めずに終わり、署名ファイルが合わないことが通知に出る

#### Scenario: 署名ファイルが通れば、いつもどおり収集を始める
- **GIVEN** 横に試験の鍵の署名ファイルを置いた試験の組み立ての PC の収集アプリと、試験用の環境変数で渡した試験の公開鍵
- **WHEN** 引数なしで起こす
- **THEN** 収集を始め、記録が未送信の置き場に積まれる

#### Scenario: 署名ファイルが無ければ、設定を始めない
- **GIVEN** 横に署名ファイルの無い正式版の系統の PC の収集アプリ
- **WHEN** `--setup` で起こす
- **THEN** 0 でない終了コードで終わり、設定のファイルは起こす前と同じ

#### Scenario: 署名ファイルが無ければ、入れ替えを始めない
- **GIVEN** 横に署名ファイルの無い正式版の系統の PC の収集アプリ
- **WHEN** `update` で起こす
- **THEN** 0 でない終了コードで終わり、入れ替えの置き場（`versions\`）は起こす前と同じ

#### Scenario: 署名ファイルが無ければ、更新の確認の設定を変えない
- **GIVEN** 横に署名ファイルの無い正式版の系統の PC の収集アプリ
- **WHEN** `update-check off` で起こす
- **THEN** 0 でない終了コードで終わり、更新の確認の設定は起こす前と同じ

#### Scenario: 署名ファイルが無ければ、自動起動のスクリプトを書かない
- **GIVEN** 横に署名ファイルの無い正式版の系統の PC の収集アプリ
- **WHEN** `--install-autostart` で起こす
- **THEN** 0 でない終了コードで終わり、自動起動のスクリプトは起こす前と同じ

#### Scenario: 正式版の置き場を指す試験の印の起動も確かめる
- **GIVEN** 横に署名ファイルの無い PC の収集アプリ
- **WHEN** `--config-from-env` で、状態の置き場を正式版の置き場にして起こす
- **THEN** 収集を始めずに終わる

#### Scenario: 正式版の置き場を別の字面で指しても確かめる
- **GIVEN** 署名ファイルを置かない試験の組み立ての PC の収集アプリ
- **WHEN** `--config-from-env` で、状態の置き場を `..` を含む字面や大文字小文字の違う字面で正式版の置き場にして起こす
- **THEN** 収集を始めずに 0 でない終了コードで終わり、ログに `unlabeled_build` が残る

#### Scenario: 正式版の置き場でない置き場では確かめない
- **GIVEN** 横に署名ファイルの無い正式版の系統の PC の収集アプリ
- **WHEN** `--config-from-env` で、正式版の置き場でない置き場にして起こす
- **THEN** 署名ファイルの確かめで止まらず、収集を始める

#### Scenario: 開発版の PC の収集アプリは確かめない
- **GIVEN** 横に署名ファイルの無い開発版の PC の収集アプリ
- **WHEN** 開発版の置き場で起こす
- **THEN** 署名ファイルの確かめで止まらず、収集を始める

### Requirement: PC の収集アプリの入れ替えは、新しい版の署名ファイルも一緒に置き、無ければ入れ替えない

WHEN PC の収集アプリの入れ替えが、選んだ公開リリースの配布物を落とす THE SYSTEM SHALL 同じ公開リリースの `ashiato-label-<版>-build.sig` も、配布物と同じ決まった宛先からだけ落とし、新しい版の実行ファイルと同じ `versions\<版>\` に置いてから新しい版を起こす。
IF 正式版の系統の PC の収集アプリで、その公開リリースに署名ファイルが無い THEN THE SYSTEM SHALL 入れ替えず、前の版のまま動かし、コンソールに理由を表示する。開発版の系統（起動の守りが確かめない）は署名ファイルを求めず、あれば同じく置く。
THE SYSTEM SHALL 署名ファイルが合うかは新しい版が自分の起動の確かめで決め、新しい版が確かめで止まって動き出さなければ、今の入れ替えの規則どおり前の版へ戻す（今動いている版の鍵では確かめない。鍵を替えた後の版へも入れ替えられる）。
THE SYSTEM SHALL 前の版を残す・古い版の置き場を消すとき、署名ファイルを実行ファイルと同じ版の置き場ごと扱う（前の版へ戻したとき、前の版の署名ファイルが残っている）。

導出元: FR-136（C-02 は起動のたびに確かめる）・FR-114（PC の収集アプリの入れ替え。ST58）。D7。review/spec.md R3。

#### Scenario: 入れ替えは、署名ファイルを新しい版の置き場に置いてから起こす
- **GIVEN** 配布物と試験の鍵の署名ファイルを持つ公開リリースを返す手元の受け手と、試験用の環境変数で渡した試験の公開鍵
- **WHEN** 入れ替えのコンソールで `y` と答える
- **THEN** `versions\<版>\` に実行ファイルと `ashiato-label-<版>-build.sig` が並び、新しい版が起きて自動起動のスクリプトが新しい版を指す

#### Scenario: 署名ファイルの無い公開リリースでは入れ替えない
- **GIVEN** 配布物はあるが署名ファイルの無い公開リリースを返す手元の受け手
- **WHEN** 入れ替えのコンソールで `y` と答える
- **THEN** 入れ替えずに前の版のまま動き、コンソールに署名ファイルが無いことが表示される

#### Scenario: 開発版の入れ替えは、署名ファイルの無い公開リリースでも入れ替える
- **GIVEN** 配布物はあるが署名ファイルの無い開発版の公開リリースを返す手元の受け手と、開発版の PC の収集アプリ
- **WHEN** 入れ替えのコンソールで `y` と答える
- **THEN** 新しい版の置き場に実行ファイルが置かれ、新しい版が起きて入れ替わる

#### Scenario: 署名ファイルの合わない新しい版は起きず、前の版の署名ファイルで前の版が起き直す
- **GIVEN** 署名ファイルつきの版の置き場から動いている PC の収集アプリと、合わない署名ファイルを持つ新しい版を返す手元の受け手
- **WHEN** 入れ替えのコンソールで `y` と答える
- **THEN** 新しい版は自分の確かめで止まり、前の版の置き場に前の版の署名ファイルが残っていて、前の版が起き直す

### Requirement: 本人の PC に入った 0.1.0 の移行も、配った移行として変えさせない

THE SYSTEM SHALL 配った移行の凍結の検査に、記録のタグ `v[0-9]*` に加えて、リポジトリのファイル `tools/release/owner-installed.txt` に並べた commit（本人の機器に入った組み立て。`de49710d1`）を「配った版」として数えさせる。その commit にある移行の名前と中身を変えると検査は落ち、移行を足すことは止めない。
IF 一覧の commit を読み取れない（浅い履歴など） THEN THE SYSTEM SHALL 検査を 0 でない終了コードで終える。
THE SYSTEM SHALL 本人の機器を移した後も、一覧から commit を外さない。リポジトリの一覧が `de49710d1` の 40 桁を持たなければ、検査は 0 でない終了コードで終わる。

導出元: FR-137（D-01 の記録を失わずに移す）・FR-117・FR-129。defaults C1。D9。premises の P2・P3。review/spec.md R13。

#### Scenario: 本人の機器に入った版の移行を変えると、配った移行の検査が落ちる
- **GIVEN** 記録のタグ `v*` が 0 個で、`tools/release/owner-installed.txt` に commit A を持つ使い捨ての木
- **WHEN** commit A にある移行の中身を 1 行変え、配った移行の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、変えた移行の名前と commit A が示される

#### Scenario: 本人の機器に入った版の後に移行を足すのは止めない
- **GIVEN** 同じ木
- **WHEN** 新しい移行を 1 つ足して `migrations/ORDER` の末尾に 1 行足し、配った移行の検査を走らせる
- **THEN** 検査の終了コードは 0

#### Scenario: 一覧の commit を読めなければ、検査は落ちる
- **GIVEN** `tools/release/owner-installed.txt` に、木に無い commit を持つ使い捨ての木
- **WHEN** 配った移行の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、読めない commit が示される

#### Scenario: リポジトリの一覧から本人の機器の commit を消すと、検査は落ちる
- **GIVEN** リポジトリの `tools/release/owner-installed.txt` から `de49710d1` の行を消した作業木
- **WHEN** 配った移行の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、`de49710d1` が一覧に無いことが示される

### Requirement: サーバの PC で、端末ごと・種類ごとに最後に届いた時刻と、断って控えているものと、携帯が追いついたかを出す

THE SYSTEM SHALL インストーラのサブコマンド `last-received` で、サーバの D-01 から、端末の識別子と論理ソースの組ごとに、最後に届いた時刻（受信の時刻）・端末が作った時刻の最も新しいもの・今からの分を出す（届いた時刻と作られた時刻は、別の記録の値になりうる）。今からの分は、作られた時刻が今より 1 分を越えて先なら 0 に丸めずに `先` と出す。生存信号は記録と別の行で出す。
THE SYSTEM SHALL 端末ごとに、サーバが断って控えているもの（4 つのエンドポイントの拒否の控え）の件数と、端末が作った時刻の最も古いものを、エンドポイントと理由の内訳つきで出す。端末の分からない控えと `id` の読めない控えがあれば、両方を合わせた件数を「判定に入れない控え」の 1 行に出し、どの端末の控えの件数と判定にも入れない（端末が読めて `id` だけが読めない控えも同じ）。原本の欠けの報告の最後に届いた時刻の行は出さない。
THE SYSTEM SHALL 端末ごとに判定の行を出し、上から最初に当たったものにする: その端末の控えが 1 件でもあれば `まだ（断った記録が残っている）`、位置の記録のうち作られた時刻が今より 1 分を越えて先のもの（端末の時計が進んでいた間に作られたもの）を除いて 1 件も無ければ `判定できない`、除いた中で端末が作った時刻が最も新しい記録が今から 10 分以内（10 分ちょうどを含む。秒まで比べる）に作られ、届いた時刻も今から 10 分以内なら `追いついた`、ほかは `まだ`。
THE SYSTEM SHALL このコマンドで記録の中身（座標・題名・本文など）を出さない（出すのは端末の識別子・論理ソースの名前・エンドポイント・拒否の理由・時刻・分・件数と判定だけ）。
THE SYSTEM SHALL このコマンドは D-01 を読むだけにし、記録と読み出しの記録（`access_log`）に何も書かない。

導出元: FR-137（★ 2026-12-05。S-01 で端末から最後に届いた時刻が入れ直す直前に追いついたことを確かめてから C-01 を入れ直す。★ 2026-12-10。追いついたことには、S-01 が断って C-01 が捨てずに残すもので、まだ受け付けていないものが無いことを含める。受け入れた欠けに原本の欠けの報告を足す）。深掘り Q5・Q7・Q8・Q9（本人の答え）。defaults P1。D10・D20・D21（仮）・D25。premises の P16・P17・P23。review/spec.md R4・R5・R8・R21・R24。

#### Scenario: 端末とソースごとに、最後に届いた時刻と作られた時刻を出す
- **GIVEN** 端末 `phone-a` の位置の記録（作られた時刻 10:00・届いた時刻 10:02）と写真の記録（9:30・9:40）、端末 `pc-01` の前景のウィンドウの記録がある DB と、今の時刻 10:05
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の位置の行に 10:02 と 10:00 と 3 分、写真の行に 9:40 と 9:30 が出て、`pc-01` の行も出る。記録の中身は出ない

#### Scenario: 生存信号は、記録と別の行で出す
- **GIVEN** 端末 `phone-a` の位置の記録と、位置の論理ソースの生存信号（届いた時刻 8:00）がある DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の位置の記録の行とは別に、生存信号の行が 8:00 で出る

#### Scenario: 位置の最も新しい記録が 9 分前に作られて届いていれば、追いついた
- **GIVEN** 端末 `phone-a` の位置の記録のうち作られた時刻の最も新しいものが今から 9 分前の DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `追いついた`

#### Scenario: 位置の最も新しい記録がちょうど 10 分前なら、追いついた
- **GIVEN** 端末 `phone-a` の位置の記録のうち作られた時刻の最も新しいものが今からちょうど 10 分前の DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `追いついた`

#### Scenario: 位置の最も新しい記録が 11 分前なら、まだ
- **GIVEN** 端末 `phone-a` の位置の記録のうち作られた時刻の最も新しいものが今から 11 分前の DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `まだ`

#### Scenario: 位置の最も新しい記録が 10 分 1 秒前なら、まだ
- **GIVEN** 端末 `phone-a` の位置の記録のうち作られた時刻の最も新しいものが今から 10 分 1 秒前の DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `まだ`

#### Scenario: 今より 1 分を越えて先に作られた位置の記録しか無ければ、判定できない
- **GIVEN** 端末 `phone-a` の位置の記録が、今より 1 分 1 秒先に作られたもの（端末の時計が進んでいる）だけの DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `判定できない`

#### Scenario: 今より 1 分を越えて先に作られた位置の記録があっても、時計を直した後に届いた位置で追いついた
- **GIVEN** 端末 `phone-a` の位置の記録に、今より半年先に作られて 30 分前に届いたもの（時計が進んでいた間）と、今から 3 分前に作られて 2 分前に届いたもの（時計を直してアプリを起動し直した後）がある DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `追いついた`

#### Scenario: 時計の進む前の古い位置と、今より 1 分を越えて先に作られた位置の両方があれば、判定は まだ で、位置の行の今からの分は 先
- **GIVEN** 端末 `phone-a` の位置の記録に、今から 30 分前に作られたもの（時計が進む前）と、今より半年先に作られたもの（時計が進んでいる間）がある DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `まだ` で、位置の記録の行の今からの分は `先`

#### Scenario: 作られた時刻が今より 1 分先までの位置の記録は、判定に使う
- **GIVEN** 端末 `phone-a` の位置の記録のうち作られた時刻の最も新しいものが今よりちょうど 1 分先で、今届いた DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `追いついた`

#### Scenario: 今より 1 分を越えて先に作られた記録の今からの分は、先と出す
- **GIVEN** 端末 `phone-a` の位置の記録のうち作られた時刻の最も新しいものが今より 1 分 1 秒先の DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の位置の行の今からの分は `先`（0 ではない）

#### Scenario: 作られた時刻が今より 1 分先までの記録の今からの分は、0 と出す
- **GIVEN** 端末 `phone-a` の位置の記録のうち作られた時刻の最も新しいものが今より 30 秒先の DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の位置の行の今からの分は 0

#### Scenario: 位置の最も新しい記録が 10 分以内に作られていても、届いてから 10 分を越えていれば、まだ
- **GIVEN** 端末 `phone-a` の位置の記録のうち作られた時刻の最も新しいものが今から 5 分前で、その記録が届いたのは今から 20 分前の DB（時計の進んだ端末が送るのをやめた）
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `まだ`

#### Scenario: 位置が新しくても、断って控えているものが残っていれば、まだ
- **GIVEN** 端末 `phone-a` の位置の記録のうち作られた時刻の最も新しいものが今から 3 分前で、`phone-a` の記録を 1 件、理由 `unknown_source` で断って控えている DB（その記録の作られた時刻は 20 日前）
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の判定の行は `まだ（断った記録が残っている）` で、控えの件数 1・最も古い作られた時刻（20 日前）・エンドポイント `ingest`・理由 `unknown_source` が出る

#### Scenario: 控えていた記録を受け付けた後は、追いついた
- **GIVEN** 上の DB で、控えていた記録と同じ `id` の記録を取り込みのエンドポイントが受け付けた後
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の控えの件数は 0 で、判定の行は `追いついた`

#### Scenario: 生存信号・破棄の報告・原本の欠けの報告の控えも、判定をまだにする
- **GIVEN** 位置の最も新しい記録が 3 分前の端末 `phone-a`・`phone-b`・`phone-c` と、`phone-a` の生存信号・`phone-b` の破棄の報告・`phone-c` の原本の欠けの報告を 1 件ずつ断って控えている DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** 3 つの端末の判定の行はどれも `まだ（断った記録が残っている）` で、それぞれのエンドポイントが `heartbeat`・`drops`・`media_missing` と出る

#### Scenario: 端末の分からない控えは件数に出すが、判定を止めない
- **GIVEN** 位置の最も新しい記録が 3 分前の端末 `phone-a` と、端末の識別子の無い破棄の報告を理由 `missing_device` で拒否して控えている DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** 判定に入れない控えの行に件数 1 が出て、`phone-a` の判定の行は `追いついた`

#### Scenario: id の読めない控えは、その端末の判定も止めない
- **GIVEN** 位置の最も新しい記録が 3 分前の端末 `phone-a` と、端末 `phone-a` の `id` が UUID として読めない生存信号を理由 `malformed` で拒否して控えている DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** 判定に入れない控えの行に件数 1 が出て、`phone-a` の控えの件数は 0、判定の行は `追いついた`

#### Scenario: 控えが 2 件以上あれば、最も古い作られた時刻と、エンドポイントと理由ごとの件数を出す
- **GIVEN** 位置の最も新しい記録が 3 分前の端末 `phone-a` と、`phone-a` の記録を理由 `unknown_source` で 2 件（作られた時刻 5 日前と 20 日前）、生存信号を理由 `malformed` で 1 件拒否して控えている DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-a` の控えの件数は 3、最も古い作られた時刻は 20 日前で、内訳に `ingest`・`unknown_source`・2 件と `heartbeat`・`malformed`・1 件が出て、判定の行は `まだ（断った記録が残っている）`

#### Scenario: 原本の欠けの報告の届いた時刻の行は出さない
- **GIVEN** 端末 `phone-a` の位置の記録と、受け付け済みの原本の欠けの報告がある DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** 原本の欠けの報告の最後に届いた時刻の行は出ず、`phone-a` の判定は位置の時刻で決まる

#### Scenario: 位置の記録が無い端末は、判定できない
- **GIVEN** 端末 `phone-b` には写真の記録と生存信号だけがある DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** `phone-b` の判定の行は `判定できない`

#### Scenario: 最後に届いた時刻を出しても、何も書かない
- **GIVEN** 記録と読み出しの記録のある DB
- **WHEN** 最後に届いた時刻を出すコマンドを走らせる
- **THEN** 記録の表と読み出しの記録の件数は走らせる前と同じ

### Requirement: 0.1.0 の PC と携帯を、記録と PC の未送信を失わずに新しい形へ移せることを、機械で予行する

THE SYSTEM SHALL CI の Windows で、0.1.0（`de49710d1`）の木で組んだサーバと PC の収集アプリに記録・原本・PC の収集アプリの未送信を積み、今の木の試験の組み立て（試験の鍵の署名ファイルつき）へ、本人の手順書（`docs/owner-migration.md`）と同じ手順で移し、移す前の記録と原本が全部残り、PC の収集アプリの未送信が届き、自動起動のスクリプトが新しい実行ファイルを指すことを毎回確かめる。
THE SYSTEM SHALL CI のエミュレータで、debug の鍵の試験の組み立ての携帯の収集アプリに記録を積んで送り、最後に届いた時刻を出すコマンドで `追いついた` を確かめてから消し、試験用の正式な鍵で署名した版を入れて設定し直すと、記録が届き続けることを毎回確かめる。
THE SYSTEM SHALL 本人の PC と携帯を移す手順を 1 枚の手順書に置き、順をサーバ → PC の収集アプリ → 携帯にする。携帯の段は、サーバを移した後に携帯のアプリを起動し直し、起動し直した時刻より後に届いた位置で、最後に届いた時刻のコマンドの `追いついた` を見てから消すと書く。判定が `まだ（断った記録が残っている）` なら、受け付けるサーバの直しが入るまで入れ直さないと書く。判定が `判定できない` なら、消さずに携帯の時計を直してアプリを起動し直し、`追いついた` になるまで待つと書く。判定が `まだ` のまま変わらず、表の位置の行の今からの分が `先` なら（時計が進む前の古い位置で判定している）、同じく消さずに携帯の時計を直してアプリを起動し直し、`追いついた` になるまで待つと書く。受け入れた欠け（最後の数分の位置・生存信号・破棄の報告・原本の欠けの報告など）を書く。

導出元: FR-137（★ 2026-12-05。移す時期は最初の本物の札の後に本人が手順書で。0.1.0 からの移り方は CI で予行する。★ 2026-12-10。断った記録が残っていれば入れ直さない・原本の欠けの報告を受け入れた欠けに足す）。深掘り Q5・Q6・Q7・Q8・Q9（本人の答え）。defaults C3・C4・C6・P2。D11（仮）・D12・D13・D14・D25。review/spec.md R10。

#### Scenario: 0.1.0 のサーバと PC の収集アプリから移しても、記録と原本と未送信を失わない
- **GIVEN** CI の Windows で、0.1.0 の木で組んで入れたサーバ（記録と原本を取り込み済み）と、送り先を止めて未送信を積んだ 0.1.0 の PC の収集アプリ
- **WHEN** 今の木の試験の組み立てで、手順書の順にサーバを更新し、PC の収集アプリを入れ替え、送り先を戻す
- **THEN** 記録と原本の件数は移す前と同じで、積んだ未送信がサーバに届き、自動起動のスクリプトは新しい実行ファイルを指す

#### Scenario: 移した後の PC には、署名ファイルの無い組み立てが入らない
- **GIVEN** 上の予行で移した後の PC
- **WHEN** 署名ファイルを外した今の木の試験の組み立てでサブコマンド install を走らせる
- **THEN** 終了コードは 0 でなく、何も書かれない

#### Scenario: 携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける
- **GIVEN** エミュレータに入れた debug の鍵の試験の組み立ての携帯の収集アプリと、記録を受けている手元のサーバ
- **WHEN** 最後に届いた時刻を出すコマンドで `追いついた` を見てから、アプリを消し、試験用の正式な鍵で署名した版を入れて設定し直す
- **THEN** 消す前に `追いついた` が出て、入れ直した後の新しい記録が別の端末の識別子でサーバに届く

#### Scenario: 鍵の違う版は、上書きでは入らない
- **GIVEN** debug の鍵の試験の組み立てが入ったエミュレータ
- **WHEN** 試験用の正式な鍵で署名した版を上書きで入れようとする
- **THEN** Android がインストールを拒否し、前の版が入ったまま

#### Scenario: 手順書は、サーバ・PC の収集アプリ・携帯の順で、携帯は追いついたことを見てから消す
- **WHEN** 手順書 `docs/owner-migration.md` の段の見出しの順と携帯の段を読む
- **THEN** 段はサーバ → PC の収集アプリ → 携帯の順で、携帯の段は `last-received` で `追いついた` を見る手順を、アプリを消す手順より前に持つ

#### Scenario: 手順書の携帯の段は、アプリを起動し直してから見て、断った記録が残っていれば入れ直さない
- **WHEN** 手順書 `docs/owner-migration.md` の携帯の段を読む
- **THEN** 携帯のアプリを起動し直す手順と、起動し直した時刻を控える手順が `last-received` を見る手順より前にあり、`追いついた` は起動し直した時刻より後に届いた位置で見ると書いてあり、`まだ（断った記録が残っている）` のときは入れ直さないと書いてあり、受け入れた欠けに原本の欠けの報告が入っている

#### Scenario: 手順書の携帯の段は、判定できないときは消さずに、時計を直して起動し直してから待つ
- **WHEN** 手順書 `docs/owner-migration.md` の携帯の段を読む
- **THEN** `判定できない` のときの手順があり、その手順は携帯のアプリを消さないこと・携帯の時計を直すこと・アプリを起動し直すこと・`追いついた` になるまで待つことを書いていて、アプリを消す手順より前にある

#### Scenario: 手順書の携帯の段は、判定が まだ で位置の行が 先 のときは消さずに、時計を直して起動し直してから待つ
- **WHEN** 手順書 `docs/owner-migration.md` の携帯の段を読む
- **THEN** 判定が `まだ` で表の位置の行の今からの分が `先` のときの手順があり、その手順は携帯のアプリを消さないこと・携帯の時計を直すこと・アプリを起動し直すこと・`追いついた` になるまで待つことを書いていて、アプリを消す手順より前にある

### Requirement: 本人はインストーラのサブコマンドで暗号化の鍵を作り、紙に書き写したことを確かめてからサーバに渡す

WHEN 本人がインストーラのサブコマンド `ashiato-setup.exe offsite-key new` を開く THE SYSTEM SHALL 管理者の確認（UAC）を 1 回出し、OS の暗号の乱数で 160 ビットの鍵を作り、紙に書き写しやすい 32 文字（数字と大文字の英字。0・1 と紛れる O・I・L・U を使わない）を 4 文字ずつ区切って端末に示す。
WHEN 鍵を示した後 THE SYSTEM SHALL 紙に書くもの（鍵・保管先の rest-server の URL・機器の置き場所・PC なしで機器に入る手立て（私設網のアカウントと rest-server のパスワード、または機器のディスクを直に読む道）・火事の後に PC なしで機器の写しを開く手順の場所 `docs/backup-restore.md`）と、紙を自宅の外に置くことを示し、本人に紙から鍵を打ち直させ、区切りと大文字・小文字の違いを除いて合うまで（3 回まで）確かめる。
IF 3 回とも打ち直した鍵が合わない、または端末が対話できない THEN THE SYSTEM SHALL 鍵をサーバに渡さず、設定を変えずに rc≠0 で止まる。
WHEN 打ち直した鍵が合う THE SYSTEM SHALL 鍵を状態の置き場の引き継ぎのファイル（`settings\offsite-key.handoff`。サーバのサービスのアカウントと管理者だけが読め書ける）に置いてサーバのサービスを起こし直し、サーバが鍵を自分の資格情報ストアに入れて引き継ぎのファイルを消し、状態の置き場の `offsite\key.json` に同じ指紋を書いたことを確かめてから、鍵の指紋（SHA-256 の先頭 8 文字）を示して終える。
WHEN 本人が `ashiato-setup.exe offsite-key enter` を開く THE SYSTEM SHALL 紙の鍵を打ち込ませ、形を確かめて同じ引き継ぎでサーバに渡す（入れ直し・`repair` の後に使う）。
IF 拠点内の暗号化した組が 1 つ以上あり、その指紋を読める（既定の置き場と、設定に選んだ置き場があればその置き場も見える）とき、`offsite-key enter` で打ち込んだ紙の鍵がそのどれとも合わない THEN THE SYSTEM SHALL サーバの控え（`offsite\key.json`）の有無と指紋に依らず鍵を渡さず、控えと引き継ぎを変えずに rc≠0 で止まり、紙を確かめるよう示す。
WHEN 設定に選んだ置き場があり、その置き場が見えない（外付けがつながっていない）ので組の指紋を読めない THE SYSTEM SHALL 既定の置き場の組の指紋に依らず断らずに鍵を渡し、打ち込んだ紙の指紋と「組の鍵と合うかを確かめられなかった」ことを示す。ただし、見えている組のどれかと打ち込んだ紙が合うときは、確かめられなかったことを示さない（その組を開ける紙なので、失うものが無い）。
WHEN 組と合わない紙を断る上の IF に当たらずに受けた紙の鍵が、サーバの控えの指紋と違う THE SYSTEM SHALL 断らずに同じ引き継ぎでサーバに渡し、控えていた指紋と打ち込んだ紙の指紋を並べ、「保管庫の鍵と違う紙なら拠点外の送りが `repo_mismatch` で止まる。正しい紙を `offsite-key enter` で入れ直せば元の保管庫へ戻る」ことを示す。サーバは引き継ぎを取り込むときに控えを打ち込んだ紙の指紋に替え、保管先と保管庫は替えない。
WHILE サーバが保管庫の鍵と違う紙の鍵を持っている THE SYSTEM SHALL 保管庫を作り直さず、控えた保管庫の id と保管先を変えずに、拠点外へ送らない（data-durability の `repo_mismatch`）。正しい紙を `offsite-key enter` で入れ直した後の送りは、同じ保管庫へ届く。
IF サーバに鍵が既にある THEN THE SYSTEM SHALL `offsite-key new` を断り、鍵を替えるには `offsite-key new --replace <新しい保管庫の場所>` を使うよう示す。
WHEN 本人が `offsite-key new --replace <新しい保管庫の場所>` を開く THE SYSTEM SHALL 新しい鍵を同じ手順で確かめて渡し、保管先を新しい保管庫の場所に替え、前の保管庫の場所と「前の保管庫は消さない。12 か月の後に機器で手で消す」ことと、「拠点内の暗号化した組は、30 日の保持で消えるまで前の紙の鍵で解ける。前の紙は 30 日残す」ことを示す。
THE SYSTEM SHALL 鍵を、設定のファイル・ログ・命令の引数・組・拠点外の写しに置かない。鍵を端末に示すのは `offsite-key new` の 1 回だけにする。

導出元: 扉 24（★ 2026-11-30。Windows の資格情報ストアに置き、紙が本体。鍵は機械が作る）・FR-68。deep.md Q6（本人の選択（推奨と同じ）: 機械が作り、紙に書き写して確かめる）。defaults.md C7・C12。premises P6（仮想のサービスのアカウントは自分の資格情報ストアに書け、別の起動で読める）・P8（鍵の包みを替えても中身の鍵は替わらないので、鍵を替えるのは新しい保管庫にする）。deep.md Q20（本人の選択（推奨と同じ）: 控えと違う紙も受けて控えを替え、組の指紋を読めるときは合う紙だけ、読めないときは指紋を示して受ける）。design D4・D16・D17・D25・D28。
インストーラ（本人の管理者の権限）はサービスの資格情報ストアに直に書けないので、引き継ぎのファイルを通してサーバ自身が入れる（P6）。

#### Scenario: 鍵は 32 文字で、紛れる文字を持たない

- **WHEN** 鍵を作る関数で 1,000 個の鍵を作る
- **THEN** どれも 32 文字で、数字と `O`・`I`・`L`・`U` を除く大文字の英字だけでできていて、同じものは無い

#### Scenario: 打ち直した鍵が合えば、サーバが鍵を持ち、引き継ぎのファイルは残らない

- **WHEN** 管理者の確認を通して `ashiato-setup.exe offsite-key new` を走らせ、示された鍵を小文字と区切りを変えて打ち直す
- **THEN** rc=0 で鍵の指紋が示され、`settings\offsite-key.handoff` は無く、`offsite\key.json` の指紋は示された指紋と同じである

#### Scenario: 打ち直しが 3 回合わなければ、鍵を渡さない

- **WHEN** `offsite-key new` で示された鍵と違う文字を 3 回打つ
- **THEN** rc≠0 で止まり、`settings\offsite-key.handoff` は無く、サーバは鍵を持たない

#### Scenario: 対話できない端末では鍵を作らない

- **WHEN** 標準入力を端末でないもの（ファイル）にして `offsite-key new` を走らせる
- **THEN** rc≠0 で止まり、鍵は示されず、サーバは鍵を持たない

#### Scenario: 鍵を示す前後に、紙に書くものと置き場所が示される

- **WHEN** `offsite-key new` の出力を読む
- **THEN** 鍵・保管先の rest-server の URL・機器の置き場所と機器に入る手立てを書く欄・`docs/backup-restore.md` の場所と、紙を自宅の外に置くことが出ている

#### Scenario: 鍵が既にあれば、new は断る

- **GIVEN** サーバが鍵を持っている
- **WHEN** `ashiato-setup.exe offsite-key new` を走らせる
- **THEN** rc≠0 で `offsite-key new --replace` の案内が示され、`offsite\key.json` の指紋は前と同じである

#### Scenario: 紙の鍵を打ち込むと、サーバが同じ鍵を持つ

- **GIVEN** サーバが鍵を持っていない（入れ直した後）
- **WHEN** `ashiato-setup.exe offsite-key enter` で紙の鍵を打ち込む
- **THEN** rc=0 で示された鍵の指紋は、`offsite-key new` のときに示された指紋と同じである

#### Scenario: サーバの控えと違う紙でも受け、2 つの指紋と戻し方を示す

- **GIVEN** サーバの控え（`offsite\key.json`）の指紋が鍵 A で、拠点内の暗号化した組は無い
- **WHEN** `ashiato-setup.exe offsite-key enter` で鍵 B の紙を打ち込む
- **THEN** rc=0 で鍵が渡され、出力に鍵 A の指紋と鍵 B の指紋、`repo_mismatch` で止まること、`offsite-key enter` で入れ直せば元の保管庫へ戻ることがある

#### Scenario: サーバは控えと違う紙の引き継ぎを取り込むと、控えをその紙の指紋に替え、保管先を変えない

- **GIVEN** サーバの控えの指紋が鍵 A で、設定に保管先がある
- **WHEN** 鍵 B の引き継ぎのファイルを置いてサーバの鍵の読み込みを通す
- **THEN** `offsite\key.json` の指紋は鍵 B の指紋で、`settings\offsite-key.handoff` は無く、設定の保管先は前と同じである

#### Scenario: 組の指紋を読めるときは、控えと違ってもどれかの組と合う紙を受ける

- **GIVEN** サーバの控えの指紋が鍵 A で、拠点内の暗号化した組に鍵 A の組と鍵 B の組がある
- **WHEN** `offsite-key enter` で鍵 B の紙を打ち込む
- **THEN** rc=0 で鍵が渡される

#### Scenario: 組の指紋を読めて、どの組とも合わない紙は、控えがあっても無くても断る

- **GIVEN** 拠点内の暗号化した組が鍵 A の組だけで、サーバの控えは鍵 A か、控えが無い
- **WHEN** `offsite-key enter` で鍵 C の紙を打ち込む
- **THEN** rc≠0 で紙を確かめる案内が示され、`settings\offsite-key.handoff` は無く、`offsite\key.json` は前と同じである

#### Scenario: 選んだ置き場が見えないときは、既定の置き場に合わない組があっても指紋を示して受ける

- **GIVEN** 設定に選んだ置き場があり、その置き場のフォルダが無く、既定の置き場には鍵 A の暗号化した組があり、サーバの控えは無い
- **WHEN** `offsite-key enter` で鍵 C の紙を打ち込む
- **THEN** rc=0 で鍵が渡され、鍵 C の指紋と、組の鍵と合うかを確かめられなかったことが出力にある

#### Scenario: 取り違えた紙の間は送らず、保管庫の id と保管先を変えない

- **GIVEN** サーバが鍵 A で保管庫へ写しを送っている
- **WHEN** 鍵 B を引き継ぎで渡して次の完全の組を送らせる
- **THEN** 保管庫のスナップショットの数は増えず、最後の失敗の種類は `repo_mismatch` で、`offsite\state.json` に控えた保管庫の id と設定の保管先は前と同じである

#### Scenario: 取り違えた紙の後に正しい紙を入れ直すと、元の保管庫へ送りが戻る

- **GIVEN** 上の Scenario のとおり鍵 B の間に送りが `repo_mismatch` になった
- **WHEN** 鍵 A を引き継ぎで渡し直して次の完全の組を送らせる
- **THEN** `offsite\key.json` の指紋は鍵 A に戻り、同じ保管庫（控えた id が前と同じ）のスナップショットが 1 つ増え、拠点外の状態は `ok` になる

#### Scenario: 鍵を替えると保管先も新しい保管庫になり、前の保管庫の場所が示される

- **GIVEN** サーバが鍵を持ち、保管先に保管庫がある
- **WHEN** `ashiato-setup.exe offsite-key new --replace rest:http://keep-node:8000/ashiato2/` を走らせて新しい鍵を打ち直す
- **THEN** 設定の保管先は新しい場所で、前の保管庫の場所と、前の保管庫は消さないことと、前の紙を 30 日残すことが出力にあり、前の保管庫は rest-server に残っている

#### Scenario: 鍵は設定のファイルとログと命令の引数に出ない

- **WHEN** `offsite-key new` を走らせた後に、`settings\server.json`・ログのファイル・インストーラが組んだ命令の記録を、鍵の値で探す
- **THEN** 見つからない

### Requirement: 本人はインストーラのサブコマンドで、拠点外の保管先を設定し、外せる

WHEN 本人が `ashiato-setup.exe offsite-dest <rest-server の URL>` を開く THE SYSTEM SHALL 管理者の確認を 1 回出し、rest-server の URLの形（`rest:http://<名前>:<番号>/<利用者>/` か `rest:https://…`）を確かめ、rest-server の利用者のパスワードを打ち込ませ、場所とパスワードを設定（`settings\server.json`）に書いて、サーバのサービスを起こし直す。設定のほかの値は変えない。
IF rest-server の URLの形が違う THEN THE SYSTEM SHALL 設定を変えずに、理由を示して rc≠0 で止まる。
WHEN 本人が `offsite-dest` で、サーバの状態（`offsite\state.json`）に控えた保管庫の URL と違う URL を設定する THE SYSTEM SHALL 設定を書いた後に、控えた URL（元の保管庫の場所）と、「元の保管庫へは送らず、12 か月より古い写しも外さない。要らなければ機器で手で消す」ことを示す。控えた保管庫が無い・控えた URL と同じ URL を設定し直すときは、この案内を示さない。
WHEN 本人が `ashiato-setup.exe offsite-dest off` を開く THE SYSTEM SHALL 設定から保管先を外してサーバを起こし直し、保管庫の場所と「保管庫は消さない。要らなければ機器で手で消す」ことを示す。
THE SYSTEM SHALL 保管先を設定する口・外す口で、rest-server へ繋がず、保管庫を作りも消しもしない（保管庫を作るのはサーバの最初の送り）。
WHEN 保管先を設定し終える THE SYSTEM SHALL 紙に書く rest-server の URLと、rest-server を本人の機器で起こす手順の場所（`docs/install.md`）を示す。

導出元: FR-68（★ 2026-11-30）・FR-70（★ 2026-12-10。保管先の URL を替えるときは元の保管庫の場所と手で消す案内を示し、本人が手で消すまで元の保管庫の 12 か月より古い写しが残ることを受け入れる）・PERM-7。deep.md Q2（本人の選択: 自分の別の場所の機器）・Q8・Q16（本人の選択: URL を替えるとき、元の保管庫の場所と手で消す案内を示す）。defaults.md C2・C12・C14。premises P12。design D1・D15・D17・D24。
rest-server（rest-server）は本人が機器で起こす。パスワードと `--private-repos` の付け方は `docs/install.md` に書く（D1）。

#### Scenario: 保管先を設定すると、設定に場所とパスワードが入り、サーバが起き直す

- **WHEN** 管理者の確認を通して `ashiato-setup.exe offsite-dest rest:http://keep-node:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** `settings\server.json` に rest-server の URLとパスワードの項目があり、ほかの項目は走らせる前と同じで、サービス `ashiato-server` は起き直して `/healthz` に 200 で答える

#### Scenario: 形の違う場所は設定しない

- **WHEN** `offsite-dest s3:https://example.com/bucket`・`offsite-dest /mnt/keep`・`offsite-dest rest:ftp://keep-node/ashiato/` をそれぞれ走らせる
- **THEN** どれも rc≠0 で理由が示され、`settings\server.json` は走らせる前と同じである

#### Scenario: 保管先を外しても、保管庫は残る

- **GIVEN** 保管先を設定して、保管庫に写しがある
- **WHEN** `ashiato-setup.exe offsite-dest off` を走らせる
- **THEN** `settings\server.json` に保管先の項目は無く、出力に保管庫の場所と手で消す案内があり、rest-server の保管庫のスナップショットの数は前と同じである

#### Scenario: 保管先の URL を替えると、元の保管庫の場所と手で消す案内が示される

- **GIVEN** サーバの状態に、`rest:http://keep-node:8000/ashiato/` と組で控えた保管庫の id がある
- **WHEN** `ashiato-setup.exe offsite-dest rest:http://keep-node2:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** rc=0 で `settings\server.json` の保管先は新しい URL になり、出力に `rest:http://keep-node:8000/ashiato/` と、元の保管庫へは送らず手で消す案内がある

#### Scenario: 控えた URL と同じ場所を設定し直すと、元の保管庫の案内は出ない

- **GIVEN** サーバの状態に、`rest:http://keep-node:8000/ashiato/` と組で控えた保管庫の id がある
- **WHEN** `ashiato-setup.exe offsite-dest rest:http://keep-node:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** rc=0 で、出力に元の保管庫へは送らない旨と手で消す案内が無い

#### Scenario: 保管先を外した後に別の URL を設定しても、元の保管庫の場所と手で消す案内が示される

- **GIVEN** `offsite-dest off` の後で `settings\server.json` に保管先の項目が無く、サーバの状態に `rest:http://keep-node:8000/ashiato/` と組で控えた保管庫の id がある
- **WHEN** `ashiato-setup.exe offsite-dest rest:http://keep-node2:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** rc=0 で、出力に `rest:http://keep-node:8000/ashiato/` と、元の保管庫へは送らず手で消す案内がある

#### Scenario: 控えた保管庫が無ければ、保管先を設定しても元の保管庫の案内は出ない

- **GIVEN** `settings\server.json` に `rest:http://keep-node:8000/ashiato/` の保管先があり、サーバの状態に控えた保管庫の id が無い
- **WHEN** `ashiato-setup.exe offsite-dest rest:http://keep-node2:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** rc=0 で、出力に元の保管庫へは送らない旨と手で消す案内が無い

#### Scenario: 保管先を設定する口は rest-server へ繋がない

- **WHEN** rest-server が止まっている状態で `offsite-dest rest:http://keep-node:8000/ashiato/` を走らせる
- **THEN** rc=0 で設定が書かれ、インストーラの命令の記録に rest-server への接続も restic の起こし方も無い

#### Scenario: 保管先を設定すると、紙に書く場所と rest-server の手順の場所が示される

- **WHEN** `offsite-dest rest:http://keep-node:8000/ashiato/` の出力を読む
- **THEN** rest-server の URLと `docs/install.md` の場所が出ている

### Requirement: 本人はインストーラのサブコマンドで、控えた拠点外の保管庫を外し、新しい保管庫へ送らせられる

WHEN 本人が `ashiato-setup.exe offsite-repo new` を開く THE SYSTEM SHALL 管理者の確認を 1 回出し、引き継ぎのファイル（`settings\offsite-repo-new.request`。サーバのサービスのアカウントと管理者だけが読め書ける）を置いてサーバのサービスを起こし直し、サーバが控えた保管庫の id を外して引き継ぎのファイルを消したことを確かめてから、外す前に控えていた保管庫の場所と、「元の保管庫が後で見えるようになったら（ディスクが一時に外れていただけだったなど）、送りは `repo_mismatch` で止まる。そのときはもう一度 `offsite-repo new` を走らせると、元の保管庫へ送る。元の保管庫が要らなければ、機器で手で消す。走らせ直したときは、元の保管庫が見えなかった間に新しく作った保管庫（ディスクが外れていたなら、マウント先の下のディレクトリ）が送られないまま残る。その保管庫はディスクが戻ると隠れるので、要らなければディスクを外したときに機器で手で消す」ことを示して終える。
WHEN サーバが起動のときに `settings\offsite-repo-new.request` を見つける THE SYSTEM SHALL 控えた保管庫の id を外し、外した id と保管先の URL をログに 1 行残し、引き継ぎのファイルを消す（次の送りは初めて繋ぐ回と同じに扱う）。
THE SYSTEM SHALL `offsite-repo new` で rest-server へ繋がず、保管庫を作りも消しもしない（保管庫を作るのはサーバの次の送り）。
IF サーバに控えた保管庫の id が無い THEN THE SYSTEM SHALL `offsite-repo new` で設定も状態も変えず、「控えた保管庫は無い」と示して rc=0 で終える。

導出元: FR-68（★ 2026-11-30）・FR-70（★ 2026-11-30・★ 2026-12-10）。deep.md Q12（本人の選択: 止めて、本人の確かめを待つ。機器を入れ替えた・初期化した後は、本人がインストーラで作り直すと選ぶまで送らない）・Q16（元の保管庫の場所と手で消す案内を示す）。defaults.md C14。premises P15。design D3・D24。
サーバは、保管庫が一時に見えないのか本当に無いのかを見分けられないので、控えた id があるのに保管庫が無いときは送りを止め（`repo_missing`）、本人がこのサブコマンドで確かめを返すまで待つ。

#### Scenario: 控えた保管庫を外すと、サーバの控えが無くなり、前の保管庫の場所が示される

- **GIVEN** サーバに控えた保管庫の id があり、状態の拠点外の最後の失敗が `repo_missing` である
- **WHEN** `ashiato-setup.exe offsite-repo new` を走らせる
- **THEN** rc=0 で、サーバの状態に控えた id は無く、`settings\offsite-repo-new.request` は残っておらず、出力に前の保管庫の場所と、前の保管庫が見えるようになったら `repo_mismatch` で止まり `offsite-repo new` を走らせ直すと元の保管庫へ送ること、走らせ直したときは見えなかった間に新しく作った保管庫が残り、要らなければディスクを外したときに手で消すこと、元の保管庫も要らなければ手で消すことがあり、rest-server には何も作られていない

#### Scenario: 控えた保管庫が無ければ、何も変えない

- **GIVEN** サーバに控えた保管庫の id が無い
- **WHEN** `ashiato-setup.exe offsite-repo new` を走らせる
- **THEN** rc=0 で「控えた保管庫は無い」と出て、`settings\server.json` とサーバの状態は走らせる前と同じである

### Requirement: 本人はインストーラのサブコマンドで、拠点内の組の暗号化を入れ切りできる

WHEN 本人が `ashiato-setup.exe backup-encrypt on` を開く THE SYSTEM SHALL 管理者の確認を 1 回出し、サーバが暗号化の鍵を持っていること（`offsite\key.json`）を確かめ、設定に拠点内の暗号化を入れる印を書いてサーバを起こし直し、「次に取る組から暗号化する。前に取った組は暗号化されないまま 30 日の保持で消えるまで残る」ことと、暗号化していない組がある置き場の場所を示す。
IF サーバが暗号化の鍵を持っていない THEN THE SYSTEM SHALL 設定を変えずに、`offsite-key new` で鍵を作るよう示して rc≠0 で止まる。
WHEN 本人が `ashiato-setup.exe backup-encrypt off` を開く THE SYSTEM SHALL 設定から印を外してサーバを起こし直し、「次に取る組から暗号化しない。暗号化した組は 30 日残り、戻すには鍵が要る」ことを示す。
THE SYSTEM SHALL 走らせ直し・更新・`repair` で、拠点内の暗号化の印を勝手に入れない。

導出元: FR-69（★ 2026-11-30）。deep.md Q1（本人の選択）・Q6。design D5・D6。

#### Scenario: 鍵があれば、拠点内の暗号化を入れられる

- **GIVEN** サーバが暗号化の鍵を持っている
- **WHEN** `ashiato-setup.exe backup-encrypt on` を走らせる
- **THEN** rc=0 で `settings\server.json` に拠点内の暗号化の印があり、出力に「次に取る組から暗号化する」ことと、暗号化していない組が残る置き場の場所がある

#### Scenario: 鍵が無ければ、拠点内の暗号化を入れない

- **GIVEN** サーバが暗号化の鍵を持っていない
- **WHEN** `ashiato-setup.exe backup-encrypt on` を走らせる
- **THEN** rc≠0 で `offsite-key new` の案内が示され、`settings\server.json` は走らせる前と同じである

#### Scenario: 拠点内の暗号化を切れる

- **GIVEN** 拠点内の暗号化を入れている
- **WHEN** `ashiato-setup.exe backup-encrypt off` を走らせる
- **THEN** `settings\server.json` に拠点内の暗号化の印は無く、出力に暗号化した組を戻すには鍵が要ることがある

#### Scenario: 走らせ直しでは、拠点内の暗号化の印は変わらない

- **GIVEN** 拠点内の暗号化を切っている
- **WHEN** インストーラを走らせ直す
- **THEN** `settings\server.json` に拠点内の暗号化の印は無い

### Requirement: 本人は紙の鍵で、暗号化した拠点内の組を解ける

WHEN 本人が `ashiato-setup.exe backup-decrypt <組のフォルダ> <出力のフォルダ>` を開く THE SYSTEM SHALL 紙の鍵を打ち込ませ、組の印の鍵の指紋と合うことを確かめてから、組のファイルを解いて出力のフォルダに ST30 の組と同じ形で書く。
IF 鍵の指紋が組の印と合わない、または組が暗号化されていない THEN THE SYSTEM SHALL 出力のフォルダに何も書かずに、理由を示して rc≠0 で止まる。
THE SYSTEM SHALL 組のフォルダを書き換えない。

導出元: FR-69。扉 24（紙が本体）。design D5。手で戻す手順の全体と本人が使う戻す命令は ST32（FR-71）。

#### Scenario: 紙の鍵で解いた組は、暗号化しない組と同じ形になる

- **GIVEN** 拠点内の暗号化を入れて取った完全の組がある
- **WHEN** `backup-decrypt` に正しい鍵を打ち込んで解く
- **THEN** 出力のフォルダの DB の写しは `pg_verifybackup` が通り、原本と書庫の写しのファイルの SHA-256 は組の目録と合う

#### Scenario: 違う鍵では解かない

- **WHEN** `backup-decrypt` に違う鍵を打ち込む
- **THEN** rc≠0 で鍵が合わないことが示され、出力のフォルダは空である

### Requirement: サーバの Windows の配布物は、版と指紋を固定した restic を持つ

THE SYSTEM SHALL サーバの Windows の配布物に、版と指紋（SHA-256）を固定した restic の実行ファイル（0.18.1）と、その許諾の文を入れる。
IF 取ってきた restic の指紋が固定した指紋と違う THEN THE SYSTEM SHALL 配布物を組まない。
THE SYSTEM SHALL 依存の脆弱性の検査で、固定した restic の版を見る。

導出元: FR-68。deep.md Q3（本人の選択（推奨と同じ）: restic を同梱する）。design D14。
restic の許諾は BSD 2 条項。PostgreSQL の固定（`tools/release/pgsql.lock`）とは別のファイルに置く（`ch26-nightly-vulns-cleanup` と重ねない）。

#### Scenario: 配布物に restic と許諾の文がある

- **WHEN** 組んだサーバの Windows の zip の中身を読む
- **THEN** restic の実行ファイルがあり、その SHA-256 は固定した指紋と同じで、restic の許諾の文が許諾の一覧に載っている

#### Scenario: restic の指紋が違えば組まない

- **WHEN** 固定した指紋を差し替えた lock で restic を取る
- **THEN** rc≠0 で「指紋が違う」と示され、配布物は組まれない

#### Scenario: 脆弱性の検査が restic の版を見る

- **WHEN** 既知の脆弱性を持つ版として偽の答えを返す差し込みで、依存の脆弱性の検査を走らせる
- **THEN** 検査は restic の名前と版を挙げて落ちる

### Requirement: 消す・走らせ直す・更新・repair は、拠点外の写しと鍵を消さない

WHEN 利用者がサーバを消す THE SYSTEM SHALL 拠点外の保管庫に触れず、保管先を設定していればその場所と「機器の場所を取り続ける。要らなければ機器で手で消す」ことを示す。
THE SYSTEM SHALL サーバを消しても、サーバの資格情報ストアの鍵を消さない（記録を残して入れ直したときに、同じ鍵で続けて送る）。
THE SYSTEM SHALL 走らせ直しと更新で、保管先の設定・ rest-server のパスワード・拠点内の暗号化の印・サーバの鍵を変えない。
WHEN `repair` が設定を作り直す THE SYSTEM SHALL 保管先の設定と拠点内の暗号化の印を持たない設定を作り、「拠点外へ送っていた場合は `offsite-dest` で設定し直し、鍵が無いと出れば `offsite-key enter` で紙の鍵を入れてください。拠点内の暗号化を入れていた場合は `backup-encrypt on` で入れ直してください」と示す。

導出元: FR-108・FR-109・FR-68。defaults.md C14。design D16。

#### Scenario: 消すときに保管庫の場所が示され、保管庫は残る

- **GIVEN** 保管先を設定して、保管庫に写しがある
- **WHEN** インストーラの `uninstall` の口でサーバを消す
- **THEN** 出力に保管庫の場所と手で消す案内があり、rest-server の保管庫のスナップショットの数は前と同じである

#### Scenario: 消して入れ直すと、同じ鍵で続けて送る

- **GIVEN** 保管先と鍵を設定して 1 回送った後に、記録を残してサーバを消した
- **WHEN** もう一度インストールし、次の完全の組が取れる
- **THEN** `offsite\key.json` の指紋は消す前と同じで、新しい写しは同じ保管庫に届く

#### Scenario: 更新しても、拠点外の設定は変わらない

- **GIVEN** 保管先と拠点内の暗号化を設定している
- **WHEN** 更新の手順で新しい版を入れる
- **THEN** `settings\server.json` の保管先・ rest-server のパスワード・拠点内の暗号化の印は更新の前と同じで、`offsite\key.json` の指紋も同じである

#### Scenario: repair で設定を作り直すと、保管先の設定し直しを示す

- **GIVEN** 保管先を設定していたが、設定のファイルを退けて止まっている
- **WHEN** `ashiato-setup.exe repair` を走らせる
- **THEN** 作り直した `settings\server.json` に保管先の項目と拠点内の暗号化の印は無く、出力に `offsite-dest`・`offsite-key enter`・`backup-encrypt on` の案内がある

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

THE SYSTEM SHALL バックアップの予定（増分の頻度・始まりの時刻・完全の曜日）と、拠点内と拠点外の入切と切った時刻と、残っている写しの一覧を、設定のファイルでなく、状態の置き場のバックアップの置き場（`backups\controls.json`、開発版は `backups\controls-dev.json`。記録の中身が入るフォルダと同じ権限で、開けるのはサーバのサービスのアカウントと管理者と SYSTEM だけ）に持つ。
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
- **THEN** 項目を持つのはサーバのサービスのアカウント（読み書き）と管理者と SYSTEM だけで、インストールした本人・`Users`・`Authenticated Users`・`Everyone` の項目が無い

#### Scenario: 予定と入切のファイルが読めなければ、取らずに状態を読めないと返す

- **GIVEN** `backups\controls.json` が JSON として読めない中身に壊れていて、サーバが起きて 2 時間を過ぎた
- **WHEN** 予定の時刻を過ぎた後に `GET /server-alerts` を引く
- **THEN** 新しい組は無く、領域 `backup` の 1 件は種類 `backup_unreadable` である
