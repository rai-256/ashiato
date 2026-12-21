# verify-environment Specification

## Purpose
検証の準備（`tools/verify-env.sh`）が、ハーネスの印（`HARNESS_VERIFY=1`）を受けて worktree のテスト用 DB を空から作り直し、証跡が前の検証の残りに頼らないこと。作り直さない木・切った接続の知らせ・作り直せないときの止まり方と、worktree ごとの DB の network が被らない subnet で立つことを含む。並走する Story と change が同じ機械の上で証跡を取り続けるための、開発の道具の約束。

## Requirements

### Requirement: 印があれば、検証の準備がこの worktree の DB を空から作り直す

WHEN 検証の準備（`tools/verify-env.sh`）が `HARNESS_VERIFY=1` で呼ばれ、作り直す木（下の Requirement）であるとき、
THE SYSTEM SHALL この worktree の compose project の DB のコンテナとその volume を消して空の DB を立て直し、DB の役割（`tools/db-roles.sh`）を整えてから rc=0 で終わる。
前の DB にあった表・行・database は、立て直した DB に 1 つも残らない。移行は当てない（server の試験の初回が当てる）。
消すのは、この worktree の DB のコンテナが使っていた volume だけで、名前で 1 つずつ消す。立て直した後に前の volume は残らない。
DB の network は消さない。ほかの compose project のコンテナ・volume と、compose の外のコンテナ・volume には触らない。
ただし、作業ツリーが消えたことを機械で確かめられる `<main の名前>-` の compose project のコンテナとネットワークは、作り直しの前に片付けが外す（下の Requirement「作り直す検証の準備は、消えた作業ツリーのコンテナとネットワークを片付け、volume は消さない」）。volume はこのときも消さない。
導出元: CH06、CH05

#### Scenario: 溜まった DB は、印つきの準備の後に空になる
- **WHEN** worktree の DB に `core.event` の行が 3 件と、名前が `ch06_keep_` で始まる database が 1 つある状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、`core.event` は無いか 0 行である
- **AND** `ch06_keep_` で始まる database は無い

#### Scenario: 作り直した後も、所有者とアプリの役割で繋がる
- **WHEN** `HARNESS_VERIFY=1 tools/verify-env.sh` が作り直しを終えた後に、`.env`（か環境変数）の合言葉で `ashiato_owner` と `ashiato_app` が `ashiato` database に繋ぐ
- **THEN** どちらも繋がり、`ashiato` database の所有者は `ashiato_owner` である

#### Scenario: 作り直しの後、前の DB の volume は残らない
- **WHEN** 作り直しの前に DB のコンテナの volume の名前を控え、`HARNESS_VERIFY=1 tools/verify-env.sh` を 2 回続けて呼ぶ
- **THEN** どちらも rc=0 で、控えた名前の volume は `docker volume ls` に無い
- **AND** 立て直した DB のコンテナの volume はちょうど 1 つである

#### Scenario: 作り直しでは、DB の network を手放さない
- **WHEN** 作り直しの前に DB の network の id を控え、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** 作り直しの後の DB の network の id は控えた id と同じである

#### Scenario: ほかの compose project と compose の外のものには触らない
- **WHEN** 別の compose project（名前が `ch06-sentinel-` で始まり、service の名前が `db`）のコンテナと、compose の外の `ch06-sentinel-` で始まるコンテナとそれが使う volume を置いた状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** どちらのコンテナと volume も、作り直しの後に同じ id で残っている

#### Scenario: 消えた作業ツリーのコンテナは、印つきの準備で外れ、その volume は残る
- **WHEN** main の名前を一時の名前に差し替え、project の名前が `<main>-st97`・作業ツリーの path が main の親のフォルダの下の無い path、の印を持つ動いているコンテナ（名前の無い volume つき）を置いた状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、そのコンテナは無く、その volume（同じ id）は残っている
- **AND** 標準エラーに `切った接続:` の 1 行がある（この worktree の DB を立て直している）

### Requirement: 作り直すのは、印があり、worktree か CI のときだけ

THE SYSTEM SHALL 検証の準備が DB を作り直すのを、`HARNESS_VERIFY=1` があり、かつ（木が git の worktree である、か `CI=true`）のときだけにする。
それ以外は今までどおり、DB を起動して繋げるまで待ち、役割を整えるだけで、DB の中身に触らない。
CI でない main の checkout（worktree でない木）で印があるときは、作り直さなかったことと理由を標準エラーに 1 行出す。
判定は `tools/verify-env.sh --plan` で、docker にも `.env` にも触らずに `reset` か `keep: <理由>` の 1 行として出せる。
導出元: CH06

#### Scenario: 印が無ければ作り直さず、溜まった行は残る
- **WHEN** worktree の DB に `core.event` の行が 3 件ある状態で、`HARNESS_VERIFY` を渡さずに `tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、`core.event` の行は 3 件のままである

#### Scenario: CI でない main の checkout では、印があっても作り直さない
- **WHEN** worktree でない木で、`CI` を渡さず `HARNESS_VERIFY=1` で `tools/verify-env.sh --plan` を呼ぶ
- **THEN** 出力は `keep:` で始まり、main の checkout であることを理由に挙げる

#### Scenario: CI でない main の checkout では、印つきで呼んでも行が残る
- **WHEN** worktree でない木の DB に `core.event` の行が 3 件ある状態で、`CI` を渡さず `HARNESS_VERIFY=1` で `tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、`core.event` の行は 3 件のままである
- **AND** 標準エラーに `keep:` で始まる 1 行がある

#### Scenario: CI の main の checkout と、worktree では、印があれば作り直す
- **WHEN** worktree でない木で `CI=true HARNESS_VERIFY=1`、`<main>-st<NN>`・`-verify`・`-ch<NN>` の worktree で `HARNESS_VERIFY=1` を渡して `tools/verify-env.sh --plan` を呼ぶ
- **THEN** どれも出力は `reset` である

#### Scenario: 印が無ければ、どの木でも作り直さない判定になる
- **WHEN** worktree でない木（`CI=true` を含む）と、`<main>-st<NN>`・`-verify`・`-ch<NN>` の worktree で、`HARNESS_VERIFY` を渡さずに `tools/verify-env.sh --plan` を呼ぶ
- **THEN** どれも出力は `keep:` で始まる

### Requirement: 作り直しは、繋いでいたものを切り、その数と出所を 1 行出す

WHEN 作り直すとき、
THE SYSTEM SHALL 待たずに作り直して DB への接続を切り、作り直しの前に数えた接続の数と、接続ごとの出所（`application_name` と接続元。接続元が無ければ `local`）を、`切った接続: <数>` を含む 1 行で出す。
繋いでいるものが無いとき、DB が止まっていたとき、DB のコンテナが無かったときは、`切った接続: 0` を含む 1 行を出す。
導出元: CH06

#### Scenario: 繋いでいるものがあれば、切った数と出所を 1 行出す
- **WHEN** `application_name` が `ch06-holder` の接続が worktree の DB で `pg_sleep` を走らせている間に、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、出力の 1 行に `切った接続: 1` と `ch06-holder` がある
- **AND** `ch06-holder` の接続を持っていた psql は非 0 で終わっている

#### Scenario: 繋いでいるものが無ければ、切った接続は 0 と出す
- **WHEN** 準備の外から誰も繋いでいない worktree の DB で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、出力の 1 行に `切った接続: 0` がある

#### Scenario: DB のコンテナが無くても、切った接続は 0 と出して DB を立てる
- **WHEN** worktree の DB のコンテナが無い状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、出力の 1 行に `切った接続: 0` があり、DB のコンテナが立っている

### Requirement: 作り直せなければ、何も消さずに非 0 で終わる

IF 作り直しの前に、DB の volume をこの worktree の DB のコンテナのほかのコンテナが使っていると分かったら、
THEN THE SYSTEM SHALL コンテナも volume も消さずに、その volume と使っているコンテナの名前を出して非 0 で終わる。
コンテナや volume を消す・立て直す途中で docker が失敗したときも非 0 で終わる。どちらのときも、検証の準備は溜まった DB のまま rc=0 を返さない。
導出元: CH06

#### Scenario: DB の volume をほかのコンテナが使っていれば、何も消さずに非 0 で終わる
- **WHEN** DB のコンテナの volume を、compose の外の `ch06-sentinel-` で始まるコンテナにも付けた状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc は 0 でなく、出力にその volume の名前と `ch06-sentinel-` のコンテナの名前がある
- **AND** DB のコンテナは同じ id で残り、`core.event` の行は呼ぶ前と同じ件数である

### Requirement: worktree ごとの DB の network は、木ごとに被らない subnet で立つ

THE SYSTEM SHALL worktree ごとの DB の network の subnet（`/24`）を、その木の DB の port（`tools/ports.sh` の規則で、生きている木どうしで被らない）から決める。
`tools/env-init.sh` は、その subnet を書いた compose のファイル（`docker-compose.subnet.yml`。生成物で、追跡しない）を毎回作り直し、`.env` に `COMPOSE_FILE` を書く。呼び出し側が何も渡さない `docker compose` でも、DB の network はその subnet で立つ。
WHEN DB の network がまだ無いとき、THE SYSTEM SHALL 検証の準備が立てる前に、ほかの network が同じ subnet を持っていないかを確かめる。持っている network にコンテナが 1 つも繋がっていなければ（消えた worktree の残り）、その network だけを消して立てる。
コンテナが繋がっていれば、何も消さずに、その network とコンテナの名前を出して非 0 で終わる。
導出元: CH06

#### Scenario: どの 2 つの木も、DB の subnet が被らない
- **WHEN** 一時の repo の main の checkout と、`<main>-st<NN>`・`-verify`・`-ch<NN>` 2 つ・`-up-st<NN>`・`-rec-st<NN>` の worktree で、`tools/ports.sh` の subnet を読む
- **THEN** 7 つの木の subnet は全部違い、どれも `/24` である

#### Scenario: env-init の後は、compose の DB の network に木の subnet が入る
- **WHEN** 一時の木で `tools/env-init.sh` を呼んだ後に、環境変数を渡さずに `docker compose config` を読む
- **THEN** default の network の ipam の subnet は、その木の `tools/ports.sh` の subnet と同じである

#### Scenario: 同じ subnet を持つ、コンテナの繋がっていない network は消して立てる
- **WHEN** worktree の DB の network が無く、同じ subnet を持つ別の名前の network（`ch06-sentinel-` で始まる。コンテナは繋がっていない）がある状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、`ch06-sentinel-` の network は無く、worktree の DB の network がその subnet で立っている

#### Scenario: 同じ subnet の network にコンテナが繋がっていれば、何も消さずに非 0 で終わる
- **WHEN** worktree の DB の network が無く、同じ subnet を持つ別の名前の network に `ch06-sentinel-` で始まるコンテナが繋がっている状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc は 0 でなく、出力にその network とコンテナの名前がある
- **AND** その network とコンテナは同じ id で残っている

### Requirement: env-init は、既にある .env の合言葉を変えずに、subnet の設定だけを保つ

THE SYSTEM SHALL `tools/env-init.sh` に、`.env` が既にあるときも `COMPOSE_FILE` の行を今の木の値（`docker-compose.yml` と `docker-compose.subnet.yml`、木に `docker-compose.override.yml` があればそれも）にそろえさせ、ほかの行（合言葉・URL など）は 1 文字も変えさせず、`.env` の権限も変えさせない。何度呼んでも結果は同じである。
subnet は環境変数からも `.env` からも読まず、木の port から決める（別の木から写した `.env` でも、その木の値になる）。
`POSTGRES_PASSWORD`・`OWNER_DB_PASSWORD`・`APP_DB_PASSWORD` がどれも環境変数で渡っていて `.env` が無いとき（CI）は、`.env` も compose のファイルも作らない。
`.env` が `COMPOSE_PROJECT_NAME` の行を持つとき（録画の環境が書いたもの）は、その `.env` に触らない。
確認バッチの作業ツリーの準備（`tools/verify-prep.sh`）は、`.env` を写した後か作った後に `tools/env-init.sh` を呼ぶ。
導出元: CH06

#### Scenario: 既にある .env に、合言葉を変えずに COMPOSE_FILE を足す
- **WHEN** `COMPOSE_FILE` の無い `.env` がある一時の木で `tools/env-init.sh` を呼ぶ
- **THEN** `.env` に `COMPOSE_FILE` の行が 1 つあり、ほかの行は呼ぶ前と同じである

#### Scenario: 別の木から写した .env でも、その木の subnet になり、何度呼んでも同じである
- **WHEN** 別の一時の木で作った `.env` を写した木で、別の subnet を環境変数 `ASHIATO_DB_SUBNET` に入れて `tools/env-init.sh` を 2 回呼ぶ
- **THEN** `docker-compose.subnet.yml` の subnet はその木の `tools/ports.sh` の subnet で、1 回目の後と 2 回目の後の `.env` と `docker-compose.subnet.yml` は同じである

#### Scenario: env-init が書き換えた .env の権限は、書き換える前と同じである
- **WHEN** 権限が 600 の `.env` がある一時の木で `tools/env-init.sh` を呼び、`COMPOSE_FILE` の行が足される
- **THEN** `.env` の権限は 600 のままである

#### Scenario: 木に override のファイルがあれば、COMPOSE_FILE に並べる
- **WHEN** `docker-compose.override.yml` がある一時の木で `tools/env-init.sh` を呼ぶ
- **THEN** `.env` の `COMPOSE_FILE` は `docker-compose.yml`・`docker-compose.subnet.yml`・`docker-compose.override.yml` の 3 つを並べる

#### Scenario: 合言葉が環境変数で渡っていれば、.env を作らない
- **WHEN** `.env` の無い一時の木で、3 つの合言葉を環境変数で渡して `tools/env-init.sh` を呼ぶ
- **THEN** rc=0 で、`.env` も `docker-compose.subnet.yml` も作られていない

#### Scenario: compose project の名前を持つ .env には触らない
- **WHEN** `COMPOSE_PROJECT_NAME` の行を持つ `.env` がある一時の木で `tools/env-init.sh` を呼ぶ
- **THEN** `.env` は呼ぶ前と同じである

### Requirement: 作り直したら、検証の準備は作り直したものを 1 行で宣言する

WHEN 検証の準備（`tools/verify-env.sh`）が `HARNESS_VERIFY=1` で呼ばれ、作り直す木（Requirement「作り直すのは、印があり、worktree か CI のときだけ」）であり、
この worktree の DB のコンテナが使っていた volume を 1 つ以上消したか、DB のコンテナが無くて新しく立て、DB の役割まで整えて rc=0 で終わるとき、
THE SYSTEM SHALL 標準出力に `HARNESS_RESET: testdb` だけの行を、行頭から 1 行だけ出す。DB のコンテナが止まっていた場合も同じである。
行の前に何も付けず、volume の名前や切った接続の数を足さない（それは切った接続の 1 行が持つ）。標準エラーには出さない。
宣言の行は `tools/verify-env.sh` 自身が出し、字 `HARNESS_RESET: testdb` をその本文に置く（ハーネスの点検は準備の本文の字で読む）。
作り直しの対象・手順・切った接続の 1 行・`--plan` の出力は変えない。
導出元: CH07

#### Scenario: 溜まった DB を作り直したら、宣言を 1 行出す
- **WHEN** worktree の DB に `core.event` の行が 3 件ある状態（DB のコンテナは volume を持って動いている）で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、標準出力に `HARNESS_RESET: testdb` だけの行がちょうど 1 つある
- **AND** 標準エラーに `HARNESS_RESET:` で始まる行は無い

#### Scenario: 2 回続けて作り直しても、どちらも宣言を 1 行出す
- **WHEN** `HARNESS_VERIFY=1 tools/verify-env.sh` が作り直しを終えた直後に、もう一度 `HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、2 回目の標準出力にも `HARNESS_RESET: testdb` だけの行がちょうど 1 つある

#### Scenario: DB のコンテナが無くても、立てたら宣言を 1 行出す
- **WHEN** worktree の DB のコンテナとその volume が無い状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、DB のコンテナが立っており、標準出力に `HARNESS_RESET: testdb` だけの行がちょうど 1 つある

#### Scenario: DB のコンテナが止まっていても、作り直したら宣言を 1 行出す
- **WHEN** worktree の DB のコンテナを止めた（volume は持ったまま）状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、出力の 1 行に `切った接続: 0（DB は止まっていた）` がある
- **AND** 標準出力に `HARNESS_RESET: testdb` だけの行がちょうど 1 つある

#### Scenario: ハーネスの点検が、作り直して宣言する準備と認める
- **WHEN** この木で、準備の宣言を確かめる版のハーネスの点検 `python3 .harness2/scripts/init.py --check` を呼ぶ
- **THEN** 出力に `[人間] tools/verify-env.sh` を含む行が無く、`[ok] tools/verify-env.sh` を含む行がちょうど 1 つある

### Requirement: 作り直していなければ、検証の準備は宣言を出さない

THE SYSTEM SHALL 検証の準備が DB の中身を作り直さずに終わるとき、または非 0 で終わるときは、`HARNESS_RESET:` で始まる行を標準出力にも標準エラーにも出さない。
当たるのは、印が無いとき・CI でない main の checkout（worktree でない木）で印があるとき・git の木でないとき・作り直せずに（作り直しの途中で落ちたときを含む）非 0 で終わるとき・
DB のコンテナはあるが volume を 1 つも持たない（消した volume が 0 個の）ときである。`HARNESS_RESET: none` も出さない。
`tools/verify-env.sh --plan` は判定の 1 行（`reset` か `keep: <理由>`）だけを出し、宣言を出さない。
導出元: CH07

#### Scenario: 印が無ければ、宣言を出さない
- **WHEN** worktree の DB に `core.event` の行が 3 件ある状態で、`HARNESS_VERIFY` を渡さずに `tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、`core.event` の行は 3 件のままである
- **AND** 標準出力にも標準エラーにも `HARNESS_RESET:` で始まる行は無い

#### Scenario: CI でない main の checkout では、印つきでも宣言を出さない
- **WHEN** worktree でない木の DB に `core.event` の行が 3 件ある状態で、`CI` を渡さず `HARNESS_VERIFY=1` で `tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、標準エラーに `keep:` で始まる 1 行がある
- **AND** 標準出力にも標準エラーにも `HARNESS_RESET:` で始まる行は無い

#### Scenario: 作り直せずに非 0 で終わるときは、宣言を出さない
- **WHEN** DB のコンテナの volume を、compose の外の `ch06-sentinel-` で始まるコンテナにも付けた状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc は 0 でなく、標準出力にも標準エラーにも `HARNESS_RESET:` で始まる行は無い

#### Scenario: 作り直しの途中で落ちたら、宣言を出さない
- **WHEN** 作り直しの前に DB のコンテナの volume の名前を控え、DB の役割を整える段が失敗する（`ENV_FILE` に無いファイルを指す）ようにして `HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc は 0 でなく、控えた名前の volume は無い（volume を消した後で落ちた）
- **AND** 標準出力にも標準エラーにも `HARNESS_RESET:` で始まる行は無い

#### Scenario: git の木でなければ、印つきでも作り直さない判定になる
- **WHEN** git の木でない一時の場所に写した `tools/verify-env.sh` を、`CI` を渡さず `HARNESS_VERIFY=1` で `--plan` で呼ぶ
- **THEN** 出力は `keep:` で始まる 1 行で、`HARNESS_RESET:` で始まる行は無い

#### Scenario: volume を持たない DB のコンテナでは、作り直しても宣言を出さない
- **WHEN** worktree の DB のコンテナが volume を 1 つも持たずに動いている状態で、`HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、出力の 1 行に `切った接続: ` がある（作り直しの経路を通った）
- **AND** 標準出力にも標準エラーにも `HARNESS_RESET:` で始まる行は無い

#### Scenario: 判定だけを出すときは、宣言を出さない
- **WHEN** 一時の repo の main の checkout と worktree で、`HARNESS_VERIFY=1` を渡したときと渡さないときに `tools/verify-env.sh --plan` を呼ぶ
- **THEN** どれも出力は 1 行で、`reset` か `keep:` で始まる行であり、`HARNESS_RESET:` で始まる行は無い

### Requirement: 作り直す検証の準備は、消えた作業ツリーのコンテナとネットワークを片付け、volume は消さない

WHEN 検証の準備（`tools/verify-env.sh`）が作り直す（`--plan` が `reset`）とき、
THE SYSTEM SHALL この worktree の DB を消す前に `tools/docker-tidy.sh` を走らせ、作業ツリーが消えたことを機械で確かめられる docker のコンテナとネットワークだけを外す。
片付けは作り直すときだけ呼ぶ（印が無いとき・`--plan` では呼ばない）。
コンテナを外すのは、次を全部満たすときだけとする: compose の project の印と作業ツリーの path の印（`com.docker.compose.project`・`com.docker.compose.project.working_dir`）を持つ /
project の名前が `<main の名前>-` で始まる / 作業ツリーの path の親のフォルダが main の checkout の親のフォルダと同じ / その path がファイルシステムに無く、`git worktree list` にも無い /
その path が main の checkout でも確認バッチの作業ツリー（`-verify` で終わる）でもない。動いているコンテナも、この条件を満たせば止めて外す。
ネットワークを外すのは、compose の project の印を持ち、project の名前が `<main の名前>-` で始まり、繋がっているコンテナが（止まっているものも含めて。`docker ps -a --filter network=` で読む）この回で外すもののほかに無く、その project の印を持つコンテナもこの回で外すもののほかに無く、
`git worktree list` のどの作業ツリーの名前（小文字にしたもの）とも project の名前が同じでなく、確認バッチ（`-verify`）の project でもないときだけとする。コンテナを外した結果で空くネットワークも同じ回で外す。
docker の volume は 1 つも消さない（コンテナは volume ごと消す指定をせずに外す。名前の無い volume はコンテナを外した後も残る）。印の無いコンテナ・ネットワーク、別の repo の compose の project には触らない。
外したコンテナとネットワークは、1 つごとに名前と、コンテナならその作業ツリーの path を標準エラーに 1 行出す。外すものが無ければ何も出さない。`--dry-run` は外すもの（コンテナを外した結果で空くネットワークを含む）を同じ形で出すだけで、何も外さない。
外そうとしたものがもう無い（並んで走った別の片付けが先に外した）ときは、外せたものとして扱う。
片付けが docker に問えない・外すのに失敗したときは、理由を標準エラーに出して rc≠0 で終わり、検証の準備は `片付けに失敗した` と片付けの rc を含む 1 行を標準エラーに出したうえで作り直しを続ける（片付けが落ちても、この worktree の検証は止めない）。片付け自身の出す行は `片付けに失敗した` を含まない。
同じ検証の準備のほかの Requirement が言う「何も消さずに非 0 で終わる」（作り直せないとき・subnet を塞ぐ network にコンテナが繋がっているとき）は、この worktree の DB のコンテナ・volume と、塞いでいる network を指す。片付けはその判定より前に終わり、外したものはその判定が非 0 になっても戻さない。
CI の rust job は片付けの `--self-test` を走らせる。
導出元: CH05

#### Scenario: 作業ツリーが消えたコンテナは、動いていても外される
- **WHEN** main の名前が `<main>` の木で、project の名前が `<main>-st97`・作業ツリーの path が main の親のフォルダの下の無い path、の印を持つ動いているコンテナと、その project のネットワークがある状態で片付けを走らせる
- **THEN** 片付けは rc=0 で終わり、そのコンテナとそのネットワークは無い
- **AND** 標準エラーに、外したコンテナの名前と作業ツリーの path、外したネットワークの名前が出る

#### Scenario: 外したコンテナの名前の無い volume は残る
- **WHEN** 作業ツリーが消えたコンテナが名前の無い volume を持つ状態で片付けを走らせる
- **THEN** そのコンテナは無く、その volume（同じ id）は残っている

#### Scenario: 作業ツリーが残っていれば、止まっているコンテナも外さない
- **WHEN** `git worktree list` にあり path もある作業ツリーの path の印を持つ止まっているコンテナと、その project のネットワークと、path はあるが `git worktree list` に無い path の印のコンテナと、`git worktree list` にあるが path が無い（prune の前の）path の印のコンテナがある状態で片付けを走らせる
- **THEN** 片付けは rc=0 で終わり、3 つのコンテナとそのネットワークは残る

#### Scenario: main の checkout と確認バッチのコンテナは、path が無くても外さない
- **WHEN** 作業ツリーの path の印が main の checkout の path のコンテナと、`<main>-verify` の path のコンテナ（どちらの path もファイルシステムに無いとして渡す）がある状態で片付けを走らせる
- **THEN** 片付けは rc=0 で終わり、どちらのコンテナも残る

#### Scenario: 印の無いコンテナと、別の repo の compose のコンテナには触らない
- **WHEN** compose の印の無いコンテナと、project の名前が `<main>-` で始まらない（`ch06-sentinel-` で始まるものを含む。または作業ツリーの path の親のフォルダが main と違う）、path の無いコンテナがある状態で片付けを走らせる
- **THEN** 片付けは rc=0 で終わり、どのコンテナも残る

#### Scenario: コンテナの無いネットワークは、作業ツリーが残っていなければ外す
- **WHEN** コンテナが 1 つも繋がっていない `<main>-st98` の project のネットワークと、コンテナが 1 つも繋がっていないが `git worktree list` にある作業ツリーの project のネットワークと、確認バッチの project のネットワークと、
  外さないコンテナが繋がった `<main>-` のネットワークと、外さない止まったコンテナだけが繋がった `<main>-` のネットワークと、コンテナは繋がっていないがその project の印を持つ外さないコンテナがある `<main>-` のネットワークと、印の無いネットワークと、project の名前が `<main>-` で始まらないネットワークがある状態で片付けを走らせる
- **THEN** 片付けは rc=0 で終わり、前のネットワークは無く、後の 7 つは残る

#### Scenario: --dry-run は外すものを出すだけで、何も外さない
- **WHEN** 作業ツリーが消えたコンテナと、そのコンテナだけが繋がったネットワークと、コンテナの無い消えた作業ツリーのネットワークがある状態で、片付けを `--dry-run` で走らせる
- **THEN** 片付けは rc=0 で終わり、標準エラーにそのコンテナと 2 つのネットワークの名前が出る
- **AND** そのコンテナとネットワークは残っている

#### Scenario: 外すものが無ければ、片付けは何も出さない
- **WHEN** 外す条件に当たるコンテナもネットワークも無い状態で片付けを走らせる
- **THEN** 片付けは rc=0 で終わり、標準エラーにも標準出力にも何も出ない

#### Scenario: もう無いものを外そうとしたら、外せたものとして扱う
- **WHEN** 外すコンテナとネットワークに対して docker が `No such container` / `No such network` を返す状態で片付けを走らせる
- **THEN** 片付けは rc=0 で終わる

#### Scenario: 片付けが docker に問えなければ、片付けは rc≠0 で落ちる
- **WHEN** 片付けが docker に問う命令を、必ず失敗する命令に替えて片付けを走らせる
- **THEN** 片付けは rc≠0 で終わり、標準エラーに理由が出る

#### Scenario: 外す命令が失敗すれば、片付けは rc≠0 で落ちる
- **WHEN** 外すコンテナがある状態で、外す命令だけが（もう無い以外の理由で）失敗する命令に替えて片付けを走らせる
- **THEN** 片付けは rc≠0 で終わり、標準エラーに外せなかったものの名前と理由が出る

#### Scenario: 片付けが落ちても、検証の準備は DB を作り直して続く
- **WHEN** 片付けが docker に問う命令を、必ず失敗する命令に替えて `HARNESS_VERIFY=1 tools/verify-env.sh` を呼ぶ
- **THEN** rc=0 で、標準エラーに `片付けに失敗した` と片付けの rc を含む 1 行と、`切った接続:` の 1 行がある
- **AND** この worktree の DB のコンテナが立っている

#### Scenario: 印の無い検証の準備と --plan は、片付けを呼ばない
- **WHEN** 片付けが docker を呼ぶ命令を、打たれた引数を書き留める偽の命令に替えて、`HARNESS_VERIFY=1 tools/verify-env.sh`（作り直す）を呼んで書き留めた命令を数え直し、続けて `HARNESS_VERIFY` を渡さずに `tools/verify-env.sh` と `HARNESS_VERIFY=1 tools/verify-env.sh --plan` を呼ぶ
- **THEN** 作り直す呼び出しでは書き留めた命令が 1 つ以上あり、後の 2 つはどちらも rc=0 で、新しく書き留めた命令は 1 つも無い

#### Scenario: 片付けが docker に打つ命令に、volume を消すものは無い
- **WHEN** 作業ツリーが消えたコンテナとネットワークがある状態で、docker を呼ぶ命令を、打たれた引数を書き留める偽の命令に替えて片付けを走らせる
- **THEN** 書き留めた命令の subcommand は `ps`・`inspect`・`network ls`・`network inspect`・`rm`・`network rm` だけで、`rm` の引数は `-f` とコンテナの id だけである（`-v`・`--volumes`・`-fv` などは無い）

#### Scenario: CI の rust job は、片付けの self-test を走らせる
- **WHEN** `.github/workflows/ci.yml` の rust job を読む
- **THEN** `tools/docker-tidy.sh --self-test` を走らせる
- **AND** 検証の準備への組み込みを確かめる `tools/docker-tidy.sh --verify-env-check` も走らせる

### Requirement: 確認バッチの準備は、エミュレータにだけ携帯の APK を入れる

THE SYSTEM SHALL 確認バッチの作業ツリーの準備（`tools/verify-prep.sh`）に、debug の鍵の携帯の APK を、`adb devices` が `device` の状態で返す端末のうち、名前が `emulator-` で始まるものにだけ入れさせる。
THE SYSTEM SHALL `emulator-` で始まらない端末（USB や無線で繋いだ実機）には、繋がっていても APK を入れさせない。
THE SYSTEM SHALL エミュレータが 1 台も無いときは、何も入れさせない。そのとき確認の手順書には、エミュレータが無いので入れていないことと、手で入れるときのコマンドを書かせる。
導出元: 扉 34 ★ 2026-11-01（本人の携帯には、最初から正式な鍵の版を入れる）。ST52 の code_verify R30・`docs/audit/2026-11-01-st52-door34-consistency.md` の K1（`docs/handoff/ST53.md` の申し送り）。深掘り Q8（第 1 回の推奨）。
debug の鍵の版が本人の携帯に入ると、正式な鍵の版へ移るときに入れ直しが要り、未送信の記録を失うことがある。

#### Scenario: 実機とエミュレータが繋がっていれば、エミュレータにだけ入れる
- **GIVEN** `adb devices` が実機 `R58N12ABCDE` とエミュレータ `emulator-5554` を、どちらも `device` で返す偽の `adb`
- **WHEN** 確認バッチの準備の端末の選び方を走らせる
- **THEN** `adb -s emulator-5554 install -r` だけが呼ばれ、`R58N12ABCDE` への `install` は呼ばれない

#### Scenario: 実機だけが繋がっていれば、何も入れない
- **GIVEN** `adb devices` が実機 `R58N12ABCDE` だけを `device` で返す偽の `adb`
- **WHEN** 確認バッチの準備の端末の選び方を走らせる
- **THEN** `install` は 1 回も呼ばれず、エミュレータが無いので入れていないことと、手で入れるときのコマンドが示される

#### Scenario: 準備の台本は、端末を選ぶ手順を通して APK を入れる
- **WHEN** 確認バッチの準備の台本を読む
- **THEN** `adb` の `install` は端末の選び方の手順の中にだけあり、`adb devices` の最初の端末へ直に入れる行は無い

### Requirement: 使ってみる席の差し込み口は、画面と PC と携帯の相手を持ち、手で呼んでも確認バッチから呼んでも同じ置き場に結果を残す

THE SYSTEM SHALL harness2 の使ってみる席（`scripts/tsukau.py`）が読む差し込み口 `tools/tsukau/tsukau.json` を持たせる。
鍵は `env_hook`（`tools/tsukau/env-hook.sh`。実行できる）・`targets`（`web`（画面）・`pc`（PC）・`android`（携帯のエミュレータ）の 3 つ）・`out_root`（repo の外の `~/.local/state/ashiato2/tsukau`）・`ready_timeout_s`（900）の 4 つだけにする。
手で呼ぶ `/tsukau` の席から `adb` と `emulator` を隠す鍵（`seat_hide`）は CH21 では足さない（2026-12-11 本人の判断で Task 12 を外した。harness2 の依頼 #338 を見直すときに別の change で扱う）。確認バッチの準備から呼ぶ席は `verify-batch.sh` が外す（design D32）。
THE SYSTEM SHALL 手で呼ぶ `/tsukau` も、確認バッチの準備から呼ぶ席も、この差し込み口と同じ `out_root` を使わせる。手で呼んだ席には処置へ渡す目録を作らせない（結果を手元に残すだけ）。
導出元: CH21（依頼の「どこまで」。携帯は依頼では「外」だったが、仕様への違和感（第 1 回の合意）「スマホも操作するようにしてください。エミュレータとかで」で相手に足した）。深掘り Q5（第 1 回の推奨: 結果を残すだけ）・Q10（立てる上限 15 分）。`seat_hide` は IMP-13 の本人の答え（第 2 回の合意。design D32・D34（仮））だったが、2026-12-11 に CH21 から外した（design D34（仮）の追記）。

#### Scenario: 差し込み口の形が席の台本の契約に合う
- **WHEN** `tools/tsukau/tsukau.json` を読む
- **THEN** 鍵は `env_hook`・`targets`・`out_root`・`ready_timeout_s` だけで、`env_hook` の台本は実行でき、`ready_timeout_s` は 900、`out_root` は `~/.local/state/ashiato2/tsukau` である

#### Scenario: 相手は画面と PC と携帯の 3 つである
- **WHEN** `tools/tsukau/tsukau.json` の `targets` を読む
- **THEN** `targets` はちょうど `["web", "pc", "android"]` である

#### Scenario: 差し込み口だけで立てて片付けても、処置へ渡す目録は作らない
- **GIVEN** 偽の起動の台本と偽の `docker`
- **WHEN** 手で呼ぶ席と同じく `tools/tsukau/env-hook.sh up <repo> <state> web` と `down` だけを走らせる
- **THEN** `<repo>/dist` の下に `tsukau.json` は無い

### Requirement: 確認バッチの範囲と相手は、その回に入った Story と change が変えたファイルと表題から機械で決める

WHEN 確認バッチの準備が席を呼ぶとき、
THE SYSTEM SHALL 確認バッチの作業ツリーの、`origin/main` から HEAD までの merge のうち「確認バッチ <tag> に入れる」merge のそれぞれについて、その merge が入れたファイル（merge の 1 つ目の親との差）で相手を決めさせる。
画面のファイル（`web/src/`・`web/index.html`・`web/public/`）を変えたものは画面の相手に、サーバ・PC の収集アプリ・更新係・インストーラ・サービスの部品・移行・配る形の組み立て（`crates/` の下・`migrations/`・`tools/release/`）を変えたものは PC の相手に、携帯の収集アプリ（`collector-android/` の下）を変えたものは携帯の相手に入れる。2 つ以上を変えたものは、それぞれの相手に入れる。
試験の置き場（`web/src/__tests__/`・`crates/` の下の `tests/`・名前が `_tests.rs` で終わるファイル・`collector-android/app/src/test/`・`collector-android/app/src/androidTest/`）は数えない。文書・道具・試験だけを変えたものは、どの相手にも入れない。
THE SYSTEM SHALL 相手ごとの範囲を、入れたものごとに 1 行の「<ID> <表題>: <何のためか>」を並べたものにさせる。表題は Story の `docs/stories/ST<NN>.md` か change の `docs/changes/CH<NN>.md` の front matter の `title`、
「何のためか」はその文書の「価値」の節の段落のうち、`>`（引用）でも `（`（注記・雛形）でも始まらない最初の段落の 1 行目（120 字まで）。そういう段落が無ければ表題だけにする。
THE SYSTEM SHALL 同じ作業ツリーの同じ HEAD からは、何度求めても同じ範囲と相手を返させる。範囲を AI に要約させない。
導出元: CH21。深掘り Q6（第 1 回の推奨: 変えたファイルと表題から機械で）。携帯の相手は仕様への違和感（第 1 回の合意）で足した。

#### Scenario: 画面のファイルだけを変えた Story は、画面の相手の範囲に入る
- **GIVEN** `origin/main` に、`web/src/DayView.tsx` だけを変えた `feat/st12-day-view` を「確認バッチ t1 に入れる」merge を 1 つ重ねた木と、`docs/stories/ST12.md`（表題「1 日の画面」、価値の最初の行「本人として、1 日の動きを 1 枚で見たい。」）
- **WHEN** 範囲を求める
- **THEN** 画面の範囲は「ST12 1 日の画面: 本人として、1 日の動きを 1 枚で見たい。」の 1 行で、PC と携帯の範囲は空である

#### Scenario: 画面の入口と公開のファイルを変えたものも、画面の相手の範囲に入る
- **GIVEN** `web/index.html` だけを変えた `feat/ch34-a` の merge と、`web/public/icon.svg` だけを変えた `feat/ch35-b` の merge を重ねた木
- **WHEN** 範囲を求める
- **THEN** 画面の範囲は CH34・CH35 の 2 行で、PC の範囲は空である

#### Scenario: サーバか PC のアプリか配る形の組み立てを変えたものは、PC の相手の範囲に入る
- **GIVEN** `crates/updater/src/lib.rs` を変えた `feat/ch30-x` の merge と、`migrations/202611200000_x.sql` を変えた `feat/st40-y` の merge と、`tools/release/build.sh` を変えた `feat/ch32-v` の merge を重ねた木
- **WHEN** 範囲を求める
- **THEN** PC の範囲は CH30・ST40・CH32 の 3 行で、画面と携帯の範囲は空である

#### Scenario: 携帯の収集アプリを変えたものは、携帯の相手の範囲に入る
- **GIVEN** `collector-android/app/src/main/kotlin/dev/ashiato/collector/A.kt` だけを変えた `feat/st41-p` の merge と、`collector-android/app/build.gradle.kts` だけを変えた `feat/ch36-q` の merge を重ねた木
- **WHEN** 範囲を求める
- **THEN** 携帯の範囲は ST41・CH36 の 2 行で、画面と PC の範囲は空である

#### Scenario: 両方を変えたものは、両方の範囲に入る
- **GIVEN** `web/src/App.tsx` と `crates/server/src/lib.rs` を変えた `feat/st20-z` の merge を重ねた木
- **WHEN** 範囲を求める
- **THEN** 画面の範囲と PC の範囲の両方に ST20 の行がある

#### Scenario: 文書や道具だけ・試験だけを変えたものは、どの範囲にも入らない
- **GIVEN** `docs/testing.md` と `tools/verify-prep.sh` だけを変えた merge・`web/e2e/a.spec.ts` と `web/src/__tests__/a.test.ts` だけを変えた merge・`crates/server/src/stay_tests.rs` と `crates/collector-windows/tests/runtime_windows.rs` だけを変えた merge・`collector-android/app/src/test/kotlin/A.kt` と `collector-android/app/src/androidTest/kotlin/B.kt` だけを変えた merge を重ねた木
- **WHEN** 範囲を求める
- **THEN** 画面の範囲も PC の範囲も携帯の範囲も空である

#### Scenario: 価値の節の注記と引用は飛ばし、無ければ表題だけを範囲に書く
- **GIVEN** `web/src/App.tsx` を変えた `feat/ch31-w` の merge と、価値の節が「（`hx change` の依頼の逐語。…）」だけの `docs/changes/CH31.md`（表題「並びを直す」）、`web/src/B.tsx` を変えた `feat/ch33-u` の merge と、価値の節が「> 第 1 回の答えで…」の引用の段落の次に「本人として、並びを読みたい。」の段落を持つ `docs/changes/CH33.md`（表題「並び」）
- **WHEN** 範囲を求める
- **THEN** 画面の範囲は「CH31 並びを直す」と「CH33 並び: 本人として、並びを読みたい。」の 2 行である

#### Scenario: 同じ木から 2 度求めると、同じ範囲になる
- **GIVEN** 上の merge を重ねた木
- **WHEN** 範囲を 2 度求める
- **THEN** 2 度の出力はバイト単位で同じである

### Requirement: 確認バッチの準備は、範囲のある相手ごとに 1 回、使い捨ての作業ツリーで、決まった時間と token で席を呼ぶ

WHEN 確認バッチの準備（`tools/verify-prep.sh <tag>`）が、既存の成果物を作り終え、確認バッチから席を呼ぶスイッチが入っているとき（スイッチの Requirement）、
THE SYSTEM SHALL `tools/tsukau/verify-batch.sh <tag>` を呼ばせ、範囲のある相手ごとに 1 回、`scripts/tsukau.py run --target <相手> --minutes 10 --tokens 200000 --label verify-<tag>` で席を呼ばせる。範囲が空の相手は呼ばない。
THE SYSTEM SHALL 席を、確認バッチの作業ツリーではなく、その HEAD を detached で取り出した使い捨ての作業ツリーで走らせる（`--repo` にその作業ツリーを渡す）。
その作業ツリーには harness2 を繋ぎ（`init.py --worktree`）、`.env` を写さない。繋げなければ、その相手の席を呼ばない。席が終わったら（どの止まり方でも）その作業ツリーを消す。
THE SYSTEM SHALL 画面の相手と携帯の相手には、確認バッチの準備が組んだサーバと画面の置き場を絶対パスで渡させる（`ASHIATO_TSUKAU_SERVER_BIN`・`ASHIATO_TSUKAU_WEB_DIST`）。
THE SYSTEM SHALL PC の範囲があれば、席を呼ぶ前に確認バッチの木から配る zip を組ませ（`tools/tsukau/build-pc.sh`。上限 2,400 秒）、その置き場を絶対パスで渡させる（`ASHIATO_TSUKAU_PC_ZIPS`）。組めなければ PC の席を呼ばない（画面の席は呼ぶ）。
THE SYSTEM SHALL 1 回の呼び出しに、立てる上限・席の時間・席の台本の片付けの上限に 1 分を足した 1,860 秒（900 + 600 + 300 + 60）で SIGTERM を送り、席の台本の片付けを 360 秒まで待ってから止めさせる（合わせて 2,220 秒）。打ち切った後でも、最後の行が読めて `stop` が `done`・`time`・`tokens` なら、席を呼んだ回として件数と題を写させる。
打ち切った後、呼ぶ前に無かった Sandbox・専用の AVD（`ashiato-tsukau-api35`）のエミュレータ・携帯の相手の網を持たない箱（プロセスの名前が印 `ashiato-tsukau-box` のもの。印の無いプロセスは数えない）・`ashiato-tsukau-` で始まる compose project のどれかが残っていれば、片付けに残りがあるとみなす。
THE SYSTEM SHALL どの相手の席も、`PATH` から `$ANDROID_HOME` と `$ANDROID_SDK_ROOT` の下の置き場を外した環境で呼ばせ（ほかの置き場の並びは変えない。値が無いか空の変数は外す置き場に数えない）、その `PATH` で `adb` と `emulator` が名前で見つからないことを確かめさせる。見つかれば、その回はどの相手の席も呼ばず、段落を「席を呼べなかった」、目録の `state` を `not_run` にさせる（理由は `dist/verify-<tag>/tsukau.log` にだけ書く）。
導出元: CH21（依頼「小さい時間と token で毎回呼ぶ」）。深掘り Q7（第 1 回の推奨: 準備の中で、確認バッチの木から手元で組む）・Q10（10 分・20 万）。review/deep.md R2・R11。携帯の相手は仕様への違和感（第 1 回の合意）で足した。席の `PATH` から Android の道具を外すのは IMP-13 の本人の答え（第 2 回の合意「席を呼ぶ間は adb を席の PATH から外し、phone.sh だけが使えるようにする」。design D32・D33（仮））。

#### Scenario: 範囲のある相手だけを、決まった時間と token で呼ぶ
- **GIVEN** 画面の範囲だけがある確認バッチの木 `t1` と、受けた引数を記録し、本物と同じ 2 行（1 行目「使ってみた結果: <絶対パス>/RESULT.md」、最後の行に `stop`・`count`・`titles`・`run`・`cleanup` の JSON）を出して rc=0 で終わる偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 偽の席の台本はちょうど 1 回呼ばれ、引数に `--target web`・`--minutes 10`・`--tokens 200000`・`--label verify-t1` があり、`--target pc` の呼び出しは無い

#### Scenario: 席を呼ぶ作業ツリーは確認バッチの作業ツリーと別で、harness2 が繋がり、.env が無い
- **GIVEN** 呼ばれた作業ツリー（`--repo`）のパスと、そこに `.harness2` と `.env` があるかを記録する偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** `--repo` は確認バッチの作業ツリーと違うパスで、そこに `.harness2` があり、`.env` は無かった

#### Scenario: 席が作業ツリーを書き換えても、確認バッチの作業ツリーは変わらず、使い捨ての作業ツリーは消える
- **GIVEN** 呼ばれた作業ツリーに `scribble.txt` を書く偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 確認バッチの作業ツリーの `git status --porcelain` は呼ぶ前と同じで、`--repo` のパスは無く、`git worktree list` にも無い

#### Scenario: 席を呼ぶ PATH には Android の道具の置き場が無く、adb が名前で見つからない
- **GIVEN** 偽の `$ANDROID_HOME` の `platform-tools`・`emulator`・`cmdline-tools/latest/bin` に偽の `adb`・`emulator`・`avdmanager` を置き、その 3 つの置き場を `PATH` の先に持つ準備の環境と、受けた `PATH` と `command -v adb`・`command -v emulator` の結果を記録する偽の席の台本
- **WHEN** 画面・PC・携帯の範囲がある確認バッチの木 `t1` で `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 偽の席の台本は 3 回呼ばれ、どの回も記録した `PATH` に `$ANDROID_HOME` の下の置き場は無く、`command -v adb` と `command -v emulator` は空で、準備の環境の `PATH` のほかの置き場は同じ順で残っている

#### Scenario: Android の道具の置き場の外にも adb があれば、どの相手の席も呼ばない
- **GIVEN** 上の準備の環境に、`$ANDROID_HOME` の外の置き場に置いた偽の `adb` を `PATH` に足したものと、受けた引数を記録する偽の席の台本
- **WHEN** 画面と携帯の範囲がある確認バッチの木 `t1` で `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** rc=0 で、偽の席の台本は呼ばれず、「画面: 」と「携帯: 」の段落は「席を呼べなかった」で始まり、目録の `web` と `android` の `state` は `not_run` で、`dist/verify-t1/tsukau.log` に「席の PATH から adb を外せない」があり、段落と目録には無い

#### Scenario: Android の道具の置き場の外に emulator だけがあっても、どの相手の席も呼ばない
- **GIVEN** `$ANDROID_HOME` の置き場を `PATH` に持つ準備の環境に、`$ANDROID_HOME` の外の置き場に置いた偽の `emulator` を `PATH` に足したものと、受けた引数を記録する偽の席の台本
- **WHEN** 画面の範囲がある確認バッチの木 `t1` で `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** rc=0 で、偽の席の台本は呼ばれず、「画面: 」の段落は「席を呼べなかった」で始まる

#### Scenario: ANDROID_SDK_ROOT だけが指す置き場の道具も、席の PATH から外す
- **GIVEN** `$ANDROID_HOME` と別の偽の置き場を `$ANDROID_SDK_ROOT` に向け、その `platform-tools` に偽の `adb` を置いて `PATH` に持つ準備の環境と、受けた `PATH` と `command -v adb` の結果を記録する偽の席の台本
- **WHEN** 画面の範囲がある確認バッチの木 `t1` で `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 偽の席の台本は 1 回呼ばれ、記録した `PATH` に `$ANDROID_SDK_ROOT` の下の置き場は無く、`command -v adb` は空である

#### Scenario: Android の SDK が無い環境では、席の PATH を変えずに画面の席を呼ぶ
- **GIVEN** `ANDROID_HOME` と `ANDROID_SDK_ROOT` を持たず、`PATH` に `adb` と `emulator` の無い準備の環境と、受けた `PATH` を記録する偽の席の台本
- **WHEN** 画面の範囲がある確認バッチの木 `t1` で `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 偽の席の台本は 1 回呼ばれ、記録した `PATH` は準備の環境の `PATH` と同じである

#### Scenario: 本物の席の Bash で、adb と emulator が名前で見つからない
- **WHEN** この PC で、`tools/tsukau/verify-batch.sh` が席に渡す `PATH` で本物の `claude -p` を起こし、席の Bash で `command -v adb` と `command -v emulator` を走らせる
- **THEN** どちらも何も出さず、同じ席の Bash で `command -v git` は見つかる

#### Scenario: 画面の相手には、準備が組んだ置き場を絶対パスで渡す
- **GIVEN** 受けた環境変数を記録する偽の席の台本
- **WHEN** 確認バッチの作業ツリーで `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** `ASHIATO_TSUKAU_SERVER_BIN` は `/` で始まり確認バッチの作業ツリーの `dist/verify-t1/ashiato-server` を指し、`ASHIATO_TSUKAU_WEB_DIST` は `/` で始まり `dist/verify-t1/web` を指す

#### Scenario: 携帯の相手にも、準備が組んだサーバと画面の置き場を絶対パスで渡す
- **GIVEN** 携帯の範囲だけがある確認バッチの木と、受けた環境変数を記録する偽の席の台本
- **WHEN** 確認バッチの作業ツリーで `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 偽の席の台本は `--target android` で 1 回だけ呼ばれ、渡った `ASHIATO_TSUKAU_SERVER_BIN` は `/` で始まり `dist/verify-t1/ashiato-server` を、`ASHIATO_TSUKAU_WEB_DIST` は `/` で始まり `dist/verify-t1/web` を指す

#### Scenario: PC の相手には、組んだ配る zip の置き場を絶対パスで渡す
- **GIVEN** PC の範囲がある確認バッチの木と、置き場に zip を 2 つ置いて rc=0 で終わる偽の組み立ての台本と、受けた環境変数を記録する偽の席の台本
- **WHEN** 確認バッチの作業ツリーで `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** `--target pc` の呼び出しに渡った `ASHIATO_TSUKAU_PC_ZIPS` は `/` で始まり、確認バッチの作業ツリーの `dist/verify-t1/tsukau-pc` を指す

#### Scenario: harness2 を繋げなければ、席を呼ばずに「席を呼べなかった」と書く
- **GIVEN** rc=1 で終わる偽の `init.py` と、受けた引数を記録する偽の席の台本
- **WHEN** 画面の範囲がある確認バッチの木で `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 偽の席の台本は呼ばれず、画面の段落は「画面: 席を呼べなかった」で始まり、目録の `web` の `state` は `not_run` である

#### Scenario: 配る zip を組めなければ、PC の席は呼ばず、画面の席は呼ぶ
- **GIVEN** 画面と PC の両方の範囲がある確認バッチの木と、rc=1 で終わる偽の組み立ての台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 偽の席の台本は `--target web` で 1 回だけ呼ばれ、PC の段落は「配る zip を組めず、回さなかった」である

#### Scenario: 時間の上限で打ち切り、片付けの間は待つ
- **GIVEN** SIGTERM を受けると 1 秒後に `"stop":"interrupted"` の最後の行を出して rc=3 で終わり、それまでは終わらない偽の席の台本と、SIGTERM までの秒数を 2 秒に縮めた自己試験
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 偽の席の台本は SIGTERM を受けて最後の行を出してから終わり、`verify-batch.sh` は rc=0 で、画面の段落は「時間の上限で打ち切った」である

#### Scenario: 打ち切った後に立てたものが残っていれば、片付けに残りがあると書く
- **GIVEN** 呼ぶ間に `ashiato-tsukau-x` の compose project を残したと偽の `docker` に答えさせ、SIGTERM を受けても終わらない偽の席の台本と、秒数を縮めた自己試験
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 画面の段落に「時間の上限で打ち切った」と「片付けに残りがある」がある

#### Scenario: 打ち切った後に専用の AVD のエミュレータが残っていれば、片付けに残りがあると書く
- **GIVEN** 呼ぶ間に `-avd ashiato-tsukau-api35` のエミュレータのプロセスを残したと偽の `ps` に答えさせ、SIGTERM を受けても終わらない偽の席の台本と、秒数を縮めた自己試験と、携帯の範囲がある確認バッチの木
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 携帯の段落に「時間の上限で打ち切った」と「片付けに残りがある」がある

#### Scenario: 打ち切りの秒数は、立てる上限・席の時間・片付けの和で決まる
- **WHEN** `tools/tsukau/verify-batch.sh --print-limits` を走らせ、`tools/verify-prep.sh` の席を呼ぶ部分を読む
- **THEN** SIGTERM までは 1860・待ちは 360・組み立ては 2400・全体は 9360 である

#### Scenario: 打ち切った後でも、最後の行が読めて席が終えていれば結果を写す
- **GIVEN** SIGTERM を受けると `"stop":"done"`・`"count":1` の最後の行を出して rc=0 で終わる偽の席の台本と、秒数を縮めた自己試験
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 画面の段落は「席が自分で終えた。違和感の候補 1 件」で始まり、目録の `web` の `state` は `ran` である

### Requirement: 確認バッチの準備は、処置へ渡す目録を手元にだけ書き、自分では直さず issue も作らない

WHEN `tools/tsukau/verify-batch.sh <tag>` が相手ごとの処理を終えたとき、
THE SYSTEM SHALL 処置（harness2 の確認バッチ）が読む目録 `dist/verify-<tag>/tsukau.json` を書かせる。形は `{"v": 1, "tag", "targets": [{"target", "state", "scope", "run", "earlier", "recheck"}]}` で、
`targets` は `web`・`pc`・`android` の 3 つをこの順に持ち、`state` は `ran`（席を呼んだ）・`skipped`（範囲が空か、新しく入ったものが無い）・`not_run`（組めない・呼べない・打ち切って最後の行が読めないか席が終えていない）のどれか、
`scope` はこの回に席へ渡した範囲のものの `{"id", "title"}` の配列、`run` は結果のある実行のフォルダの絶対パス（無ければ `null`）、`earlier` は前の回で試したので範囲から外したものの `{"id", "tag", "run"}` の配列（無ければ空）、`recheck` は確かめ直した候補の配列（確かめ直しでなければ空）。
THE SYSTEM SHALL 候補の本文・根拠・止まり方は目録に写させない（実行のフォルダの `result.json`・`candidates.jsonl` が持つ）。目録は git が無視する場所にだけ置く。
THE SYSTEM SHALL 席を呼ぶ台本に、確認バッチの作業ツリーのファイルを直させず、`gh` を呼ばせない（直す・本人に聞く・issue にするのは処置の側）。
導出元: CH21（依頼「見つけた後の処置」「どこまでを ashiato2 に置き、どこからを harness2 の依頼にするか」）。深掘り Q1（第 1 回の推奨: 呼ぶまで ashiato2、処置は harness2 の確認バッチ）・Q11（本人の答え: 新しく入ったものだけを範囲にする）。

#### Scenario: 目録は相手ごとの状態と範囲と実行のフォルダを持つ
- **GIVEN** 画面の範囲に ST12 だけがある確認バッチの木 `t1` と、`"run":"/home/someone/.local/state/ashiato2/tsukau/20261120-010203-web"` を出して rc=0 で終わる偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** `dist/verify-t1/tsukau.json` の `targets` は `web`・`pc`・`android` の順で、`web` は `state` が `ran`・`scope` に `{"id":"ST12", …}`・`run` が上の絶対パス・`earlier` が空、`pc` と `android` は `state` が `skipped`・`run` が `null` である

#### Scenario: 目録は git が無視する場所にあり、候補の本文を持たない
- **GIVEN** 候補 1 件（題「並びがおかしい」、根拠「画面の写し a.png」）を `candidates.jsonl` に書き、最後の行を出す偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** `git check-ignore dist/verify-t1/tsukau.json` は rc=0 で、目録に「画面の写し a.png」は無い

#### Scenario: 席を呼ぶ台本は、作業ツリーを直さず issue も作らない
- **GIVEN** 受けた引数を記録する偽の `gh` を `PATH` の先に置き、候補 1 件を出す偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 偽の `gh` は 1 回も呼ばれず、確認バッチの作業ツリーの `git status --porcelain` と HEAD は呼ぶ前と同じである（`dist/` は無視される）

### Requirement: 席の結果は、止まり方と件数と伏せた題だけを決まった文言で手順書に写す

THE SYSTEM SHALL 確認バッチから席を呼ぶスイッチが入っているとき（スイッチの Requirement。切っているときの 1 段落はそちら）、確認バッチの準備に、席の結果を `dist/verify-<tag>/manifest.md` の最後に、頭の 1 段落と相手ごとに 1 段落ずつ足させる（手順書の冒頭と verify PR の本文に載る。手順書は段落ごとに 1 つの note になる）。
頭の段落は「使ってみる席（AI が利用者として使ってみた結果。人間の確認ではない）」、相手の段落は「画面: 」か「PC: 」か「携帯: 」で始まる。
写すのは、席の台本の最後の行の JSON の止まり方（`stop`）・件数（`count`）・片付けに残りがあるか（`cleanup` が「済み」か）と、その実行のフォルダ（最後の行の `run`）の `result.json` の `candidates` の候補ごとの番号（席の台本が振る `id`。`C1` から）と題（公開の題の Requirement の台本を通したもの）と、前の回で試したものの ID・tag・候補の件数と番号（題は常に「（題は手元の結果に）」）だけで、
1 行目のパス・`run`・`cleanup` の文・候補の本文・根拠・画像・ログは写さない。最後の行が JSON として読めなければ「席を呼べなかった」にする。
THE SYSTEM SHALL 止まり方ごとに次の決まった文言を書かせる: `done` は「席が自分で終えた」、`time` は「時間を使い切った」、`tokens` は「token を使い切った」に続けて「。違和感の候補 <件数> 件」と候補の番号つきの題の一覧、
`crashed` は「席が途中で落ちた」、`env_failed` は「相手を立てられなかった」、`interrupted` は「中断した」、席の台本が rc=2 で終わった・最後の行が読めない・台本が無い・harness2 を繋げなかったときは「席を呼べなかった」、
打ち切ったときは、最後の行が読めて `stop` が `done`・`time`・`tokens` ならその文言、そうでなければ「時間の上限で打ち切った」、範囲が空の相手は「回さなかった（この回に<相手>を変えたものが無い）」、前の回で試したものを外して範囲が空になった相手は「回さなかった（この回に新しく入った<相手>のものが無い）」、確かめ直しで項目の無い相手は「回さなかった（直した候補が無い）」、PC の配る zip を組めなかったときは「配る zip を組めず、回さなかった」。
片付けに残りがあれば、その段落に「片付けに残りがある」を足す。確かめ直しの回は「直した候補を確かめ直した」を足す。前の回で試したので範囲から外したものがあれば、「前の回で試した: <ID>（<前の tag>、候補 <件数> 件（<番号> （題は手元の結果に）…））」を並べる。題は常に「（題は手元の結果に）」にして、公開に自由文を写さない。
候補がある段落には、候補の本文は手元の目録から確認し、人間が直す・本人に聞く・違和感の issue にすることを足す。
THE SYSTEM SHALL どの相手をどの範囲で呼び、どの実行のフォルダに結果があるかは、手元の目録と `dist/verify-<tag>/tsukau.log`（どちらも git が無視する）にだけ書かせる。
導出元: CH21（依頼「落ちても準備は止めず、警告として手順書に書く」「候補の本文を公開の repo に出さない」）。深掘り Q4（第 1 回の推奨: 題と種類とどの Story だけ）・Q12（止まり方ごとの決まった文言だけ）。

#### Scenario: 席が終えた相手は、件数と番号つきの題を手順書に載せる
- **GIVEN** 1 行目に「使ってみた結果: /home/someone/.local/state/ashiato2/tsukau/20261120-010203-web/RESULT.md」、最後の行に `"stop":"done"`・`"count":2`・`"titles":["更新の確認が赤いまま","設定の言葉が分からない"]`・`"run":"/home/someone/.local/state/ashiato2/tsukau/20261120-010203-web"`・`"cleanup":"済み"` を出し、その `run` の `result.json` の `candidates` に `id` が `C1`・`C2` の 2 つ（題は上の 2 つ）を書く偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 出力は空行で分かれた段落で、頭の段落は「使ってみる席（AI が利用者として使ってみた結果。人間の確認ではない）」で始まり、「画面: 」で始まる段落に「席が自分で終えた。違和感の候補 2 件」と「C1」「C2」に続く 2 つの題がある

#### Scenario: 席が終えた相手の段落に、手元のパスは出ない
- **GIVEN** 上と同じ偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 出力に `/home/`・`RESULT.md`・`.local/state` は無い

#### Scenario: 止まり方ごとに決まった文言だけを書く
- **GIVEN** 最後の行の `stop` が `time`・`tokens`・`crashed`・`env_failed`・`interrupted` のそれぞれで、`cleanup` に「残りあり（down rc=1。logs/env-down.log）」を出す偽の席の台本と、rc=2 で終わり何も出さない偽の席の台本と、最後の行が JSON でない偽の席の台本
- **WHEN** それぞれで `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 画面の段落はそれぞれ「画面: 」に続けて「時間を使い切った」「token を使い切った」「席が途中で落ちた」「相手を立てられなかった」「中断した」「席を呼べなかった」「席を呼べなかった」で始まり、`cleanup` を出した 5 つには「片付けに残りがある」がある
- **AND** どの出力にも `logs/env-down.log` と `down rc=1` は無い

#### Scenario: 携帯の段落は「携帯: 」で始まり、画面・PC・携帯の順に並ぶ
- **GIVEN** 画面と携帯の範囲がある確認バッチの木と、どの相手でも `"stop":"done"`・`"count":0` の最後の行を出す偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 頭の段落の後に「画面: 」「PC: 」「携帯: 」で始まる段落がこの順にあり、「携帯: 」の段落は「席が自分で終えた。違和感の候補 0 件」で始まる

#### Scenario: 範囲が空の相手は、回さなかったと書く
- **GIVEN** 文書だけを変えた merge だけを重ねた確認バッチの木
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 席の台本は呼ばれず、段落に「回さなかった（この回に画面を変えたものが無い）」と「回さなかった（この回に PC を変えたものが無い）」と「回さなかった（この回に携帯を変えたものが無い）」がある

### Requirement: 公開の repo に出す題は、1 つの台本で私的な形と commit を止める形を伏せ、1 行に整える

THE SYSTEM SHALL 題を公開の repo に出す前に通す台本 `tools/tsukau/public-title.sh` を持たせる。標準入力の題 1 行ずつに、標準出力へ同じ数の行を返す。手順書の段落も、処置（harness2）が公開の repo に書く題も、これを通す。
THE SYSTEM SHALL 題に次のどれかがあれば、その題を「（題は手元の結果に）」に置き換えさせる:
この PC の利用者名・ホスト名・私設網の名前、確認バッチの作業ツリーの `.env` の 8 字以上の値、ホームや絶対パスの形（`/home/`・`/mnt/`・`/Users/`・`C:\`・`\\` で始まる語）、メールの形、IPv4 の形、
ホームを表す `~/`・`$HOME`、手元の実行結果を表す `.local/state`・`RESULT.md`、IPv6 の形、
確認バッチの手順書の commit の検査（`tools/check-private.sh`・`tools/check-secrets.sh`）が止める形。
検査は台本を持つ使い捨ての作業ツリーに題を置き、一時の index で stage して当てる（確認バッチの作業ツリーには何も置かない）。検査を走らせられない（`tools/check-secrets.sh` が gitleaks を用意できない など）ときは、全部の題を伏せる。
THE SYSTEM SHALL 伏せなかった題は、改行を空白にし、80 字で切り、`@` を「＠」に、`#` に続く数字の `#` を「＃」に替えてから返させる（公開の repo で人への通知や issue への繋がりにしない）。
導出元: CH21（依頼「候補の本文を公開の repo に出さない決まりは残す。issue にするときは私的な値を伏せる」）。深掘り Q4（第 1 回の推奨）。review/deep.md R1・R14・R15。

#### Scenario: 私的な形を含む題は伏せる
- **GIVEN** 題が「/home/someone/x が開けない」「/mnt/c/x で止まる」「/Users/a/x が無い」「\\srv\share が見えない」「C:\Users\a で落ちる」「a@example.com に送れない」「並びがおかしい」の 7 つと、この PC のホスト名を含む題 1 つ
- **WHEN** `tools/tsukau/public-title.sh` に通す
- **THEN** 出力は 8 行で、「（題は手元の結果に）」が 7 つと「並びがおかしい」で、ホスト名・`/home/someone`・`/mnt/c`・`/Users/a`・`\\srv`・`C:\Users\a`・`a@example.com` は出力に無い

#### Scenario: 利用者名と .env の値を含む題は伏せる
- **GIVEN** cwd の木の `.env` に `WEB_PASSWORD=honnin-no-aikotoba` があり、題が「honnin-no-aikotoba で入れない」と、この PC の利用者名を含む題と、「並びがおかしい」の 3 つ
- **WHEN** `tools/tsukau/public-title.sh` に通す
- **THEN** 出力は 3 行で、「（題は手元の結果に）」が 2 つと「並びがおかしい」で、`honnin-no-aikotoba` と利用者名は出力に無い

#### Scenario: 検査を走らせられなければ、全部の題を伏せる
- **GIVEN** gitleaks の置き場を無い場所に向け、取りに行けなくした自己試験と、題「並びがおかしい」「設定の言葉が分からない」
- **WHEN** `tools/tsukau/public-title.sh` に通す
- **THEN** 出力は 2 行とも「（題は手元の結果に）」である

#### Scenario: 伏せた後の題は、確認バッチの commit の検査を通る
- **GIVEN** 私設網の IPv4 の形（自己試験が数から組んだもの）を含む題、私設網のホスト名の形を含む題、秘密の形を含む題、ふつうの題 1 つ
- **WHEN** `tools/tsukau/public-title.sh` の出力を、台本を持つ使い捨ての作業ツリーのファイルに置いて一時の index で stage し、`tools/check-private.sh --staged` と `tools/check-secrets.sh --staged` を走らせる
- **THEN** どちらも rc=0 で、出力は 4 行、「（題は手元の結果に）」は 3 つである

#### Scenario: 題は 1 行に整え、通知の形を替える
- **GIVEN** 題「@media の指定が 効かない #12 と同じ」と、100 字の題 1 つ
- **WHEN** `tools/tsukau/public-title.sh` に通す
- **THEN** 出力は「＠media の指定が 効かない ＃12 と同じ」と、元の題の頭 80 字の 2 行で、出力に `@` と `#12` は無い

#### Scenario: 席の段落の題は、公開の題の台本を通したものである
- **GIVEN** 題「/home/someone/x が開けない」と「並びがおかしい」を出す偽の席の台本
- **WHEN** `tools/tsukau/verify-batch.sh t1` を走らせる
- **THEN** 画面の段落は「違和感の候補 2 件」で、題は「（題は手元の結果に）」と「並びがおかしい」で、`/home/someone` は出力に無い

### Requirement: 席が落ちても時間切れでも、確認バッチの準備は止まらず、今の成果物を変えない

THE SYSTEM SHALL 席の呼び出し（`tools/tsukau/verify-batch.sh`）がどんな終わり方をしても（非 0・何も出さない・台本が無い・終わらない）、確認バッチの準備（`tools/verify-prep.sh`）を rc=0 のまま続けさせ、そのときは手順書に「使ってみる席: 呼べなかった」で始まる 1 段落を足させる。
THE SYSTEM SHALL 確認バッチの準備に、席の呼び出し全体を 9,360 秒（組み立ての 2,400 秒 + 3 つの相手の 2,220 秒ずつ + 300 秒）で打ち切らせる。
THE SYSTEM SHALL 席を呼んでも、確認バッチの準備が作る成果物（`ashiato-server`・`web/`・`app-debug.apk`・`run.sh`）と、手順書の既存の段落を変えさせない。席の段落は既存の段落の後に足すだけにする。
導出元: CH21（依頼「席が落ちても・時間切れでも、確認バッチの準備は止めない」）。深掘り Q13（第 1 回の推奨: 守るもの）。

#### Scenario: 席の呼び出しが落ちても、準備の rc は 0 のまま
- **GIVEN** rc=1 で終わり何も出さない偽の `tools/tsukau/verify-batch.sh` と、中身のある仮の `manifest.md`（確認バッチから席を呼ぶスイッチを入れた環境）
- **WHEN** 確認バッチの準備の、席を呼ぶ部分を `set -euo pipefail` の下で走らせる
- **THEN** rc=0 で、`manifest.md` の頭は元の中身のままで、その後に「使ってみる席: 呼べなかった」で始まる 1 段落がある

#### Scenario: 席の呼び出しが終わらなくても、上限で打ち切って準備を続ける
- **GIVEN** 終わらない偽の `tools/tsukau/verify-batch.sh` と、上限を 2 秒に縮めた自己試験（確認バッチから席を呼ぶスイッチを入れた環境）
- **WHEN** 確認バッチの準備の、席を呼ぶ部分を `set -euo pipefail` の下で走らせる
- **THEN** 10 秒以内に rc=0 で終わり、`manifest.md` に「使ってみる席: 呼べなかった」で始まる段落がある

#### Scenario: 準備の外側の上限は、内側の合計より片付けの余白 600 秒だけ長い
- **WHEN** `tools/verify-prep.sh` の席を呼ぶ部分と `tools/tsukau/verify-batch.sh --print-limits` を読む
- **THEN** 席の部分の既定の上限は 9960 で、`--print-limits` の全体の値より片付けの余白 600 秒だけ長い

#### Scenario: 席の段落は、既存の段落の後に足すだけ
- **WHEN** 確認バッチの準備の台本を読む
- **THEN** 席を呼ぶ部分は `manifest.md` を書く部分より後にあり、`manifest.md` へは追記（`>>`）だけで書き、`run.sh`・`ashiato-server`・`web/`・`app-debug.apk` を書く行を持たない

### Requirement: 確認バッチから席を呼ぶのは、本人が手元でスイッチを入れたときだけにし、既定は呼ばない

THE SYSTEM SHALL 確認バッチの準備（`tools/verify-prep.sh`）に、準備を走らせる利用者のホームの `~/.local/state/ashiato2/tsukau/verify-batch.on` が通常のファイル（symlink でない）としてあるときだけ、席の呼び出し（`tools/tsukau/verify-batch.sh <tag>`）を呼ばせる。
ファイルが無い（既定）か、通常のファイルでないか symlink なら、席の呼び出しを呼ばず、手順書（`manifest.md`）の既存の段落の後に「使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）」の 1 段落だけを足させ、準備を rc=0 のまま続けさせる。
THE SYSTEM SHALL スイッチを、確認バッチの木の中の同じ名前のファイルや木の中の値から読ませず、木の中のファイルを指す symlink でも、置き場の途中のフォルダが木の中を指す symlink でも入らないようにする（木に置いただけのファイルではスイッチが入らない）。確認バッチに入れた PR のコードが準備の中で利用者のホームにスイッチを作る経路は、この Requirement では塞がない（design の Risks・IMP-05 の残るリスク）。手順書の段落には、スイッチのパスとホームのパスを書かせない。
導出元: CH21。settle の第 2 回の Q-S1 の本人の答え（2026-12-17「確認バッチから席を呼ぶかどうかのスイッチを足し、既定は呼ばないにしてから merge する」。review/code.md R31・IMP-05）。木の中から入らない範囲は settle の第 4 回の Q-S3 の本人の答え（2026-12-18「主張を守れる範囲に狭めて merge する」。review/code.md R73）。置き場は design D41（仮）。

#### Scenario: スイッチが無ければ、確認バッチの準備は席を呼ばず、回さなかったと 1 段落だけ書く
- **GIVEN** ホームを空の一時の置き場にした環境（`~/.local/state/ashiato2/tsukau/verify-batch.on` が無い）と、呼ばれたら記録のファイルに 1 行書いて段落を出す偽の `tools/tsukau/verify-batch.sh` と、中身のある仮の `manifest.md`
- **WHEN** 確認バッチの準備の、席を呼ぶ部分を `set -euo pipefail` の下で走らせる
- **THEN** rc=0 で、偽の `tools/tsukau/verify-batch.sh` の記録は空で、`manifest.md` の頭は元の中身のままで、その後に「使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）」の段落がちょうど 1 つあり、`manifest.md` にホームのパスと `verify-batch.on` は無い

#### Scenario: スイッチを入れたときだけ、確認バッチの準備は席を呼ぶ
- **GIVEN** ホームの一時の置き場に `.local/state/ashiato2/tsukau/verify-batch.on` を空のファイルとして置いた環境と、上と同じ偽の `tools/tsukau/verify-batch.sh` と仮の `manifest.md`
- **WHEN** 確認バッチの準備の、席を呼ぶ部分を `set -euo pipefail` の下で走らせる
- **THEN** rc=0 で、偽の `tools/tsukau/verify-batch.sh` はちょうど 1 回呼ばれ、`manifest.md` には偽物の出した段落があり、「回さなかった（確認バッチから席を呼ぶスイッチが切ってある）」は無い

#### Scenario: 確認バッチの木にスイッチの名前のファイルがあっても、手元のホームに無ければ席を呼ばない
- **GIVEN** ホームを空の一時の置き場にし、確認バッチの作業ツリーの側に `tools/tsukau/verify-batch.on` と `.local/state/ashiato2/tsukau/verify-batch.on` を置いた環境と、上と同じ偽の `tools/tsukau/verify-batch.sh` と仮の `manifest.md`
- **WHEN** 確認バッチの準備の、席を呼ぶ部分を `set -euo pipefail` の下で走らせる
- **THEN** 偽の `tools/tsukau/verify-batch.sh` の記録は空で、`manifest.md` に「使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）」の段落がある

#### Scenario: スイッチの置き場がファイルでなければ、切ったままとして扱う
- **GIVEN** ホームの一時の置き場に `.local/state/ashiato2/tsukau/verify-batch.on` をフォルダとして作った環境と、上と同じ偽の `tools/tsukau/verify-batch.sh` と仮の `manifest.md`
- **WHEN** 確認バッチの準備の、席を呼ぶ部分を `set -euo pipefail` の下で走らせる
- **THEN** rc=0 で、偽の `tools/tsukau/verify-batch.sh` の記録は空で、`manifest.md` に「使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）」の段落がある

#### Scenario: ホームのスイッチが確認バッチの木の中のファイルを指す symlink なら、切ったままとして扱う
- **GIVEN** 確認バッチの作業ツリーの側に `tools/tsukau/verify-batch.on` を置き、ホームの一時の置き場の `.local/state/ashiato2/tsukau/verify-batch.on` をそれを指す symlink にした環境と、上と同じ偽の `tools/tsukau/verify-batch.sh` と仮の `manifest.md`
- **WHEN** 確認バッチの準備の、席を呼ぶ部分を `set -euo pipefail` の下で走らせる
- **THEN** rc=0 で、偽の `tools/tsukau/verify-batch.sh` の記録は空で、`manifest.md` に「使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）」の段落がある

### Requirement: 確認バッチを作り直したときは、前の回で試していない新しく入ったものだけを範囲にする

WHEN 確認バッチの準備が相手の範囲を決めたとき（確かめ直しのときを除く）、
THE SYSTEM SHALL 範囲に入ったものごとに、相手・ID・その PR のいちばん新しいコミット（その merge の 2 つ目の親）の組を、`out_root` の下の試した記録と突き合わせ、同じ組で席が終えた（止まり方が `done`・`time`・`tokens`）記録があるものを範囲から外させる。外した後の範囲が空なら、その相手の席を呼ばない。
`origin/main` が進んだだけでは、試したものを範囲に戻さない。PR のいちばん新しいコミットが変わったものは、新しく入ったものとして範囲に入れる。
THE SYSTEM SHALL 席が終えたら（最後の行の `stop` が `done`・`time`・`tokens`）、席に渡した範囲のものの組を、回の tag と実行のフォルダとともに試した記録に足させる。それ以外の止まり方・最後の行が読めない打ち切りでは足さない（次の回に試し直す）。
THE SYSTEM SHALL 範囲から外したものを、その相手の段落に「前の回で試した: <ID>（<前の tag>、候補 <件数> 件（<番号> （題は手元の結果に）…））」の形で並べさせ、目録のその相手の `earlier` に `{"id", "tag", "run"}` を書かせる。題は常に固定の伏せ文言にし、公開に自由文を写さない。外した後の範囲が空の相手は、段落を「回さなかった（この回に新しく入った<相手>のものが無い）」で始め、目録の `state` を `skipped` にする。
導出元: CH21（依頼「毎回」）。深掘り Q11（本人の答え: 新しく入ったものだけを範囲にする）。design D10・D21。

#### Scenario: 前の回で試したものは外し、新しく入ったものだけを範囲にする
- **GIVEN** 確認バッチ `t1` で画面の範囲 ST12 の席が `done` で終わった後、同じ PR のコミットの ST12 と、新しい `web/src/B.tsx` を変えた `feat/st13-b` を重ねた確認バッチ `t2`
- **WHEN** `tools/tsukau/verify-batch.sh t2` を走らせる
- **THEN** 偽の席の台本は `--target web` で 1 回だけ呼ばれ、`--scope` は ST13 の行だけで ST12 の行が無く、画面の段落に「前の回で試した: ST12（t1、候補 1 件（C1 （題は手元の結果に）））」があり、目録の `web` の `earlier` に `"id": "ST12"`・`"tag": "t1"` がある

#### Scenario: 目録の earlier の run は、前の回で席を呼んだ実行のフォルダである
- **GIVEN** 確認バッチ `t1` で画面の範囲 ST12 の席が `done` で終わり、`t1` の目録の `web` の `run` が `/home/someone/.local/state/ashiato2/tsukau/20261120-010203-web` だった後、同じ PR のコミットの ST12 を重ねた確認バッチ `t2`
- **WHEN** `tools/tsukau/verify-batch.sh t2` を走らせる
- **THEN** `t2` の目録の `web` の `earlier` の ST12 の `run` は、`t1` の目録の `web` の `run` と同じ絶対パスである

#### Scenario: 新しく入ったものが無ければ、呼ばずに回さなかったと書く
- **GIVEN** 確認バッチ `t1` で画面の範囲 ST12 の席が `done`・候補 1 件で終わった後、同じ `origin/main` と同じ PR のコミットで merge を作り直した確認バッチ `t2`
- **WHEN** `tools/tsukau/verify-batch.sh t2` を走らせる
- **THEN** 席の台本は呼ばれず、画面の段落は「回さなかった（この回に新しく入った画面のものが無い）」で始まって「前の回で試した: ST12（t1、候補 1 件（C1 （題は手元の結果に）））」と候補の扱い方の案内があり、目録の `web` は `state` が `skipped`・`earlier` に `"tag": "t1"` がある

#### Scenario: main が進んだだけでは、呼び直さない
- **GIVEN** `t1` の後に、`origin/main` だけを進め、画面の範囲は同じ PR のコミットの ST12 だけの確認バッチ `t3`
- **WHEN** `tools/tsukau/verify-batch.sh t3` を走らせる
- **THEN** 席の台本は呼ばれない

#### Scenario: PR のコミットが変われば、新しく入ったものとして呼び直す
- **GIVEN** `t1` の後に、ST12 の PR のコミットだけを進めた確認バッチ `t4`
- **WHEN** `tools/tsukau/verify-batch.sh t4` を走らせる
- **THEN** 画面の席の台本が 1 回呼ばれ、`--scope` に ST12 の行がある

#### Scenario: 前の回が落ちていたら、試していないものとして呼び直す
- **GIVEN** `t1` で画面の席が `env_failed` で終わった後、同じ中身の確認バッチ `t2`
- **WHEN** `tools/tsukau/verify-batch.sh t2` を走らせる
- **THEN** 画面の席の台本が 1 回呼ばれ、`--scope` に ST12 の行がある

### Requirement: 直した後の確かめ直しは、直した候補だけを範囲に、半分の大きさで呼ぶ

WHEN 処置が `TSUKAU_RECHECK=<ファイル>`（`{"items": [{"target", "run", "id"}]}`。`id` は席の台本が振る `C<n>`）を渡して確認バッチの準備を走らせたとき、
THE SYSTEM SHALL 相手ごとに、その相手の項目の候補の題（`run` の下の `result.json` の `candidates` から `id` で引き、公開の題の台本は通さない —— 範囲は手元にだけある）を「直した違和感が直ったか: <題>」の行で並べたものだけを範囲にして、`--minutes 5 --tokens 100000` で席を呼ばせる。項目の無い相手は呼ばず、段落を「回さなかった（直した候補が無い）」、目録の `state` を `skipped` にする。
THE SYSTEM SHALL 確かめ直しでは試した記録を読ませず（範囲から外さない）、足させもせず（直しで進んだ PR のコミットは、次のふだんの回に新しく入ったものとして試す）、確かめ直しの範囲のほかは呼ばせない。目録のその相手の `recheck` に項目（前の `run` と番号）を書かせ、段落に「直した候補を確かめ直した」を足させる。
導出元: CH21（依頼「直した後に席でもう一度確かめる」）。深掘り Q10（第 1 回の推奨: 直した候補だけを範囲に上限の半分で）・Q11（本人の答え: 新しく入ったものだけを範囲にする）。review/deep.md R5。design D21。

#### Scenario: 確かめ直しは、直した候補の題だけを範囲に、5 分と 10 万で呼ぶ
- **GIVEN** 前の実行のフォルダの `candidates.jsonl` が、壊れた 1 行の後に `id` が `C1`（題「設定の言葉が分からない」）と `C2`（題「並びがおかしい」）の 2 行を持ち、`result.json` の `candidates` もその 2 つで、`{"items":[{"target":"web","run":<そのフォルダ>,"id":"C2"}]}` を書いた `TSUKAU_RECHECK` のファイルと、受けた引数を記録する偽の席の台本
- **WHEN** `TSUKAU_RECHECK` を渡して `tools/tsukau/verify-batch.sh t5` を走らせる
- **THEN** 偽の席の台本は `--target web` で 1 回だけ呼ばれ、引数に `--minutes 5`・`--tokens 100000` があり、`--scope` は「直した違和感が直ったか: 並びがおかしい」だけである

#### Scenario: 確かめ直しは、試した記録で外さず足しもせず、目録に直した候補を書く
- **GIVEN** 上と同じ `TSUKAU_RECHECK` と、画面の範囲の ST12 を同じ PR のコミットで試した記録（`done`）が `out_root` にある木
- **WHEN** `TSUKAU_RECHECK` を渡して `tools/tsukau/verify-batch.sh t5` を走らせる
- **THEN** 偽の席の台本は 1 回だけ呼ばれ、目録の `web` の `recheck` に `"id": "C2"` があり、画面の段落に「直した候補を確かめ直した」があり、試した記録の行の数は走らせる前と同じである

#### Scenario: 確かめ直しで項目の無い相手は、回さなかったと書く
- **GIVEN** `web` の項目だけを書いた `TSUKAU_RECHECK` と、画面と PC の両方の範囲がある確認バッチの木
- **WHEN** `TSUKAU_RECHECK` を渡して `tools/tsukau/verify-batch.sh t5` を走らせる
- **THEN** 偽の席の台本は `--target pc` で呼ばれず、PC の段落は「回さなかった（直した候補が無い）」、目録の `pc` の `state` は `skipped` である

### Requirement: PC の相手は、私設網と手元の網を塞いで外にはつないだまっさらな Windows Sandbox に配る形を入れて立て、自分が起こした Sandbox だけを、中のログを写してから片付ける

WHEN 差し込み口が PC の相手を立てるとき（`env-hook.sh up <repo> <state> pc`）、
THE SYSTEM SHALL 起こす前に別の Windows Sandbox が動いていれば立てずに `UNAVAILABLE=` を置かせる（待たない）。
THE SYSTEM SHALL 配る形のサーバの zip と PC の収集アプリの zip が、`ASHIATO_TSUKAU_PC_ZIPS` の置き場にも `dist/tsukau-pc/<HEAD のコミット>/` にも無ければ、立てずに `UNAVAILABLE=` を置かせる（理由に `tools/tsukau/build-pc.sh` の名前）。
THE SYSTEM SHALL `wsb` と Windows 側の `powershell.exe` を、Windows 側のフォルダを作業フォルダにして呼ばせる（`powershell.exe` は名前で見つからなければ Windows の決まった置き場から）。`wsb list` が応えない（rc≠0・時間切れ・rc=0 のまま `Status(` を出す）ときは、動いている Sandbox を確かめられないとして立てずに `UNAVAILABLE=` を置かせる（理由に「応えない」）。
THE SYSTEM SHALL そうでなければ、網をつないだ（`.wsb` に `<Networking>Disable</Networking>` を書かない）Sandbox を 1 つ起こし、その id を `<state>` に残し、何かを入れる前に、Sandbox の中のファイアウォールで、Sandbox を起こすたびに Windows が足す行き先を問わない許可の規則（`Container: allow outbound`）を含め、塞ぐ台本が自分で作るもの（`tsukau` の組）のほかの有効な外向きの許可の規則を全部切り、外向きの既定を「塞ぐ」にし、GitHub の番地と、Sandbox の既定のゲートウェイへの名前の問い合わせ（53 番）だけを通させる。塞ぐ台本が許可の規則を切れた印（`outbound-allow=off`）を返さなければ、何も入れずに `UNAVAILABLE=` を置かせる（理由に `Container: allow outbound` と `outbound-allow=off`）。
通す外の宛先は、立てるたびに GitHub の番地の表（`api.github.com/meta`）を取り、その `web` と `api` の範囲から `env-hook.sh` が組む（`env-hook.sh --print-net-rules` で出せる）。表にあっても、私設網（tailscale の IPv4 の範囲と IPv6 の範囲）・3 つの私用の範囲・リンクローカル（IPv4 と IPv6）・IPv6 の私用の範囲・マルチキャストに当たる範囲は含めない。表を取れないか通す範囲が無ければ、外を通す規則を置かずに外向きを全部塞いで確かめ、続けて `INFO_NET=` と案内に「外に届かない」と書かせる（案内には表を取れなかったことも書く）。
THE SYSTEM SHALL 確かめは対照つきで行わせる: その回だけ待ち受ける一時の口を、この PC の私設網の宛先（IPv4 と、あれば IPv6）と手元の網の宛先（Windows 側のこの PC のアドレス）と、Sandbox がつながる網のこの PC のリンクローカル（IPv6。あれば）に立て、塞ぐ前に Sandbox の中からその口に届く（つながる）ことを、塞いだ後に同じ口に届かない（時間切れ・道が無い・ファイアウォールの拒否）ことを見る。外は `api.github.com` を引いて HTTPS で届くかを見る。
私設網の IPv6 の口に、塞ぐ前に「道が無い」で届かなければ、Sandbox の中にその宛先だけへの一時の道（リンクローカル経由）と一時の送り元の番地を足して当て直し、Sandbox の外へ出る（時間切れか、つながる）ことを見て、塞いだ後はファイアウォールに拒まれることまで見る（拒まれなければ、塞げていないとして下の全部塞ぐ側に倒す）。一時の道は確かめの後、何かを入れる前に外す。リンクローカルの口が無く一時の道を足せなければ、確かめられないとして何も入れずに `UNAVAILABLE=` を置かせる（理由に口の名前 `tail6`）。
一時の口を立てられない（この PC の私設網の宛先を求められない・待ち受けを立てられない）か、塞ぐ前に一時の口に届かなければ、確かめられないとして何も入れずに `UNAVAILABLE=` を置かせる（理由に口の名前）。塞いだ後に私設網か手元の網の口に届いたら、外の宛先を通す規則も外して外向きを全部塞ぎ、同じ口で確かめ直す。それでも届けば、何も入れずに `UNAVAILABLE=` を置かせる。外にだけ届かなかったときは続け、案内と `INFO_NET=` にそう書く。一時の口は確かめの後に閉じる。
THE SYSTEM SHALL 確かめた後に、配る形のサーバの zip を、その場で作った乱数の合言葉でインストーラで入れ（`--repo` と確認バッチの作業ツリーの `.env` は読まない）、サーバが応えたら Sandbox の窓を本人のデスクトップに開き（`wsb connect`）、その後に配る形の PC の収集アプリを利用者のセッション（`ExistingLogin`）で起こしてから、案内（`GUIDE=`）を置いた `ready` を置かせる。
案内には、Sandbox の中でコマンドを走らせて出力を受け取る口と画面の写しを撮る口（`tools/tsukau/pc.sh`）、サービスとログの場所、網の様子（外へつながるのは GitHub だけで、私設網と手元の網とほかの外のサイトは塞いである。全部塞いだ回・外に届かなかった回はそう書く）、
触らないもの（本人のサーバ・本人の PC の配布版 `C:\ProgramData\ashiato`・確認バッチの DB・main の checkout の `.env`・本人が起こした Sandbox・ファイアウォールの規則）を書く。
THE SYSTEM SHALL 片付け（`env-hook.sh down <repo> <state> pc`）では、Sandbox の中のサービスのログ・更新係の置き場の `checks.jsonl` とログ・PC の収集アプリのログ・サービスに関わるシステムのイベントの抜き書きを `$TSUKAU_EVIDENCE/pc-logs/` へ写してから、`<state>` に残した id の Sandbox だけを止めさせる。
止めた後もその id が動いていれば rc≠0 で終わらせる。ほかの Sandbox には触らせない。
導出元: CH21（依頼「PC（Windows Sandbox に配る zip を入れる）」）。深掘り Q7（第 1 回の推奨: 確認バッチの木から手元で組む）・Q8（本人の答え: 外にはつなぎ、私設網と手元の網を塞ぐ。選んだ案の「塞げたことを確かめてから渡す」と、塞げなければ網を切る側に倒す。2026-12-02 の本人の答えで外は GitHub だけにした。review/real-sandbox.md）・Q9（窓を開いて画面も触る）。review/deep.md R4。review/spec.md R22・R23。design D6・D26（仮）・D29（仮）。

#### Scenario: 別の Sandbox が動いていれば、立てずに断る
- **GIVEN** 動いている Sandbox の id を 1 つ返す偽の `wsb`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、`wsb start` は呼ばれない

#### Scenario: 配る zip が無ければ、立てずに断る
- **GIVEN** 動いている Sandbox が無い偽の `wsb` と、空の配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、その理由に `tools/tsukau/build-pc.sh` の名前がある。`wsb start` は呼ばれない

#### Scenario: Sandbox は網をつないで起こす
- **GIVEN** 動いている Sandbox が無く、`start` で id `sb-1` を返し、受けた設定を記録し、塞ぐ前の確かめに「一時の口に届く」、塞いだ後の確かめに「私設網に届かない・手元の網に届かない・外に届く」と答える偽の `wsb` と、配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `wsb start` は 1 回だけ呼ばれ、渡した設定に `<Networking>Disable</Networking>` は無い

#### Scenario: 何かを入れる前に、塞いで確かめる
- **GIVEN** 上と同じ偽の `wsb`（`exec` で走らせた台本の名前を記録する）と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** 塞ぐ前の確かめ・塞ぐ台本・塞いだ後の確かめの `exec` がこの順に、サーバのインストールの `exec` より先に呼ばれる

#### Scenario: 通す外の宛先は、GitHub の番地の表の web と api の範囲だけで、私設網と手元の網の範囲を含まない
- **GIVEN** 外の範囲（IPv4 と IPv6）を `web` と `api` に持ち、そこに tailscale の IPv4 と IPv6 の範囲・3 つの私用の範囲・IPv4 と IPv6 のリンクローカル・IPv6 の私用の範囲・マルチキャストを混ぜ、別の鍵に外の範囲を 1 つ持つ偽の GitHub の番地の表と、自己試験が数から組んだ見本の宛先（表の `web` と `api` の外の範囲の 1 つずつ・混ぜた範囲の 1 つずつ・表に無い外の宛先・別の鍵の範囲の 1 つ）
- **WHEN** その表で `tools/tsukau/env-hook.sh --print-net-rules` を走らせ、出力の範囲に見本を 1 つずつ当てる
- **THEN** 表の `web` と `api` の外の見本だけがどれかの範囲に入り、ほかの見本はどの範囲にも入らず、出力は立てたときに塞ぐ台本へ渡った範囲と同じである

#### Scenario: GitHub の番地の表を取れなければ、外向きを全部塞いで続け、外に届かないと書く
- **GIVEN** 番地の表を取れない環境と、確かめに「一時の口に届く」（塞ぐ前）・「どこにも届かない」（全部塞いだ後）と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** 外を通す塞ぎ方は呼ばれず、全部塞ぐ台本・確かめ・サーバのインストールの `exec` がこの順に呼ばれ、`ready` に `INFO_NET=外に届かない` があり、案内に「GitHub の番地の表を取れなかった」がある

#### Scenario: wsb と powershell.exe は Windows 側のフォルダで呼ぶ
- **GIVEN** 呼ばれたときの作業フォルダを記録する偽の `wsb` と偽の `powershell.exe`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** 記録された作業フォルダは、どれも Windows 側のフォルダ（自己試験では差し替えたフォルダ）である

#### Scenario: wsb list が応えなければ、立てずに断る
- **GIVEN** `list` に rc=0 のまま `Status(StatusCode="Cancelled", …)` を返す偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、その理由に「応えない」があり、`wsb start` は呼ばれない

#### Scenario: 塞ぐ台本が既定の何でも通す規則を切れた印を返さなければ、何も入れずに断る
- **GIVEN** 塞ぐ台本に `outbound-allow=off` を返さない偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、その理由に `Container: allow outbound` と `outbound-allow=off` があり、サーバのインストールの `exec` も `connect` も呼ばれない

#### Scenario: 私設網の IPv6 に道が無ければ、Sandbox の中に一時の道を足して塞ぎを確かめ、入れる前に外す
- **GIVEN** 私設網の IPv6 の宛先を返す偽の `tailscale`、リンクローカルを返す偽の `powershell.exe`、塞ぐ前の確かめに「私設網の IPv6 は道が無い」、一時の道を足した後は「私設網の IPv6 は時間切れ・ほかは届く」、塞いだ後は「どれも拒まれる」と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** 塞ぐ前の確かめ・一時の道を足す（私設網の IPv6 の宛先へ、リンクローカル経由）・塞ぐ前の確かめ（1 回）・塞ぐ台本・塞いだ後の確かめ・一時の道を外す・サーバのインストールの `exec` がこの順に呼ばれ、`ready` に `INFO_NET=塞いだ` がある

#### Scenario: 一時の道を足した私設網の IPv6 がファイアウォールに拒まれなければ、外向きを全部塞いで確かめ直す
- **GIVEN** 上と同じ偽の `tailscale` と `powershell.exe`、塞いだ後の確かめに「私設網の IPv6 は時間切れ（拒否でない）」、全部塞いだ後は「どれも拒まれる」と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** 全部塞ぐ台本の `exec` がサーバのインストールの `exec` より先に呼ばれ、`ready` に `INFO_NET=全部塞いだ` がある

#### Scenario: 私設網の IPv6 に道が無く一時の道も足せなければ、何も入れずに断る
- **GIVEN** 私設網の IPv6 の宛先を返す偽の `tailscale`、リンクローカルを返さない偽の `powershell.exe`、塞ぐ前の確かめに「私設網の IPv6 は道が無い」と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、その理由に `tail6` があり、塞ぐ台本の `exec` もサーバのインストールの `exec` も呼ばれない

#### Scenario: 一時の口を立てられなければ、何も入れずに断る
- **GIVEN** この PC の私設網の宛先を返さない偽の `tailscale` と、配る zip の置き場と、受けた引数を記録する偽の `wsb`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、その理由に一時の口の名前があり、サーバのインストールの `exec` も `connect` も呼ばれない

#### Scenario: 塞ぐ前に一時の口に届かなければ、確かめられないとして何も入れずに断る
- **GIVEN** 塞ぐ前の確かめに「一時の口に届かない」と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、サーバのインストールの `exec` も `connect` も呼ばれない

#### Scenario: 私設網か手元の網に届いたら、外向きを全部塞いで確かめ直す
- **GIVEN** 塞いだ後の 1 回目の確かめに「私設網に届く」、全部塞いだ後の確かめに「どこにも届かない」と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** 全部塞ぐ台本の `exec` がサーバのインストールの `exec` より先に呼ばれ、`ready` に `UNAVAILABLE=` は無く、案内に「外向きを全部塞いだ」がある

#### Scenario: 全部塞いでも届くなら、何も入れずに断る
- **GIVEN** 塞いだ後のどの確かめにも「私設網に届く」と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、サーバのインストールの `exec` も `connect` も呼ばれない

#### Scenario: 外にだけ届かなければ、続けて案内に書く
- **GIVEN** 塞いだ後の確かめに「私設網に届かない・手元の網に届かない・外に届かない」と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** サーバのインストールの `exec` が呼ばれ、`ready` に `UNAVAILABLE=` は無く、`INFO_NET=` と案内に「外に届かなかった」がある

#### Scenario: 立てるときは、塞いで確かめ、サーバを入れ、窓を開き、利用者のセッションで PC の収集アプリを起こしてから案内を置く
- **GIVEN** 塞ぐ前の確かめに「一時の口に届く」、塞いだ後の確かめに「私設網に届かない・手元の網に届かない・外に届く」と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** 偽の `wsb` は `start`・塞ぐ前の確かめの `exec`・塞ぐ台本の `exec`・塞いだ後の確かめの `exec`・サーバのインストールの `exec`・`connect --id sb-1`・`-r ExistingLogin` で PC の収集アプリを起こす `exec` の順に呼ばれ、その後に `<state>/ready` が置かれる

#### Scenario: PC の相手は、本人の合言葉でなく、その場の合言葉で入れる
- **GIVEN** `--repo` の作業ツリーに `WEB_PASSWORD=honnin-no-aikotoba` を持つ `.env` と、`exec` が受けた引数と標準入力を記録する偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** 偽の `wsb` の記録と案内のどこにも `honnin-no-aikotoba` は無い

#### Scenario: Sandbox の中のコマンドは、利用者のセッションで走り、出力が返る
- **GIVEN** `<state>` に id `sb-1` が残り、`exec` で共有のフォルダに「hello」を書く偽の `wsb`
- **WHEN** `tools/tsukau/pc.sh exec 'Write-Output hello'` を走らせる
- **THEN** 偽の `wsb` は `exec --id sb-1 -r ExistingLogin` で呼ばれ、`pc.sh` の標準出力は「hello」である

#### Scenario: PC の案内は、口と網と触らないものを書く
- **GIVEN** 塞ぐ前の確かめに「一時の口に届く」、塞いだ後の確かめに「私設網に届かない・手元の網に届かない・外に届く」と答える偽の `wsb` と配る zip の置き場
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> pc` を走らせる
- **THEN** `ready` の `GUIDE=` の案内に `tools/tsukau/pc.sh exec`・`tools/tsukau/pc.sh shot`・画面の操作の仕方（`exec` で UI Automation を使う）・「GitHub」・「私設網と手元の網とほかの外のサイトは塞いで」・`C:\ProgramData\ashiato`・`.env`・「触らない」がある

#### Scenario: 片付けは、中のログを写してから自分の Sandbox だけを止める
- **GIVEN** `<state>` に id `sb-1` が残り、動いている Sandbox として `sb-1` と `sb-other` を返す偽の `wsb`
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> pc` を走らせる
- **THEN** ログを共有のフォルダへ写す `exec --id sb-1` が `stop --id sb-1` より先に呼ばれ、`$TSUKAU_EVIDENCE/pc-logs/` に写したファイルがある

#### Scenario: 片付けは、自分の Sandbox だけを止める
- **GIVEN** 上と同じ `<state>` と偽の `wsb`
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> pc` を走らせる
- **THEN** `stop` は `sb-1` にだけ呼ばれ、`sb-other` への呼び出しは 1 つも無い

#### Scenario: 止めた後も自分の Sandbox が動いていれば、片付けは非 0 で終わる
- **GIVEN** `stop` の後も `sb-1` を動いていると返す偽の `wsb`
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> pc` を走らせる
- **THEN** rc≠0 で終わる

#### Scenario: 本物の Sandbox で、私設網と手元の網を塞いだまま配る形が入り、片付けで残らない
- **WHEN** この PC で、組んだ配る zip を置いて `tools/tsukau/env-hook.sh up` と `down` を PC の相手で本物の Sandbox に対して走らせる
- **THEN** `ready` に `UNAVAILABLE=` が無く、`INFO_NET=` は「塞いだ」で、塞ぐ前には届いたこの PC の私設網（IPv4 と IPv6）と手元の網とリンクローカルの一時の口に、塞いだ後の Sandbox の中から届かず（一時の道を足した私設網の IPv6 はファイアウォールに拒まれ）、GitHub 以外の外のサイト（`www.microsoft.com`）に届かず、`api.github.com` の名前が引けて HTTPS で届き、Sandbox の中のサーバが loopback で応え、PC の収集アプリのプロセスがあり、`down` は rc=0 で、終わった後に動いている Sandbox は無い

### Requirement: 携帯の相手は、専用のエミュレータを網を切って起こし、その回のサーバ向けに組んだ APK を入れて立て、自分が起こしたエミュレータだけを、中のログを写してから片付ける

WHEN 差し込み口が携帯の相手を立てるとき（`env-hook.sh up <repo> <state> android`）、
THE SYSTEM SHALL `/dev/kvm` を読み書きで開けない・エミュレータか SDK か JDK が無い・専用の AVD（`ashiato-tsukau-api35`）のエミュレータがもう動いている（エミュレータのプロセスの引数で見る。ほかの端末に `adb` で問わない）、のどれかなら、何も起こさずに `UNAVAILABLE=` を置かせる（待たない）。
THE SYSTEM SHALL そうでなければ、その回の専用の環境を立てる前に、この PC の網を持たない箱（利用者と網の名前空間を分けたもの。中の網は loopback だけ）を作り、その中に loopback のほかの網が無いことを確かめさせる。箱を作れない・loopback のほかの網がある・箱の外のサーバへ橋を渡す道具が無い、のどれかなら、その回の環境も APK も作らず、何も起こさずに `UNAVAILABLE=` を置かせる。
THE SYSTEM SHALL 箱ができたら、画面の相手と同じ形で `<state>/tree` にその回の専用の環境（`ashiato-tsukau-` で始まる compose project・空いている port・乱数の合言葉・偽データ）を立て、その木で、接続先を端末の中の `http://127.0.0.1:18787`、資格情報（`ashiato.apiToken`・`ashiato.userId`）をその回の環境のものにした debug の APK を組ませる。
接続先と資格情報は組み立ての引数（`-P`）で渡し、`~/.gradle/gradle.properties` の値に負けないようにする。`--repo` の作業ツリーの `.env`・`~/.gradle/gradle.properties` の接続先と資格情報・配る APK の署名の鍵は使わない。
THE SYSTEM SHALL 専用の AVD のエミュレータと、それを扱う adb のサーバを、起動の時からその箱の中で動かし、箱の外のその回のサーバへは `<state>` に置いた橋（Unix のソケット）でだけ届かせる。エミュレータは、空いている port で、画面を出さず、前のデータを消して 1 つ起こし、その serial を `<state>` に残させる。起動を待ってから、端末の中から、エミュレータがホストの loopback に付ける別名の宛先のその回のサーバの port に届くことを見て（対照。外へは出ない）、端末の網（Wi-Fi と携帯の回線）を切り、端末に既定のネットワークが無いこと（`dumpsys connectivity` の「Active default network」が `none`。外へは問わない）と、同じ別名の宛先に届かないことを確かめ、`adb reverse` で端末の中の 18787 をその回のサーバの API の port へ渡し、端末の中から `http://127.0.0.1:18787` に問うてその回のサーバが応えることを見てから、APK を入れて起こし、案内を置いた `ready` を置かせる。切る前に届かなかった・切った後も届いた・渡した後の 18787 にサーバが応えない、のどれかなら、確かめられないとして APK を入れずに `UNAVAILABLE=` を置かせる。
THE SYSTEM SHALL `adb` の操作を、箱の中の adb のサーバに対して、端末の一覧（`adb devices`）のほかはどれも残した serial の名指し（`-s`）で行わせ、実機と、ほかのエミュレータ（本人のもの・計測テストのもの）には問いも入れも止めもさせない。
THE SYSTEM SHALL 差し込み口と `tools/tsukau/phone.sh` に、`adb`・`emulator`・`avdmanager` を `PATH` の名前でなく `$ANDROID_HOME` の下の置き場から見つけさせ、受けた `PATH` に `adb` が無くても端末を操作させる（席の `PATH` には `adb` が無い）。`phone.sh` には、箱の中の adb のサーバに対して操作させ（`<state>` に残した箱に入れなければ、`adb` を呼ばずに rc≠0 で終わらせ、この PC の adb のサーバへは落とさない）、`<state>` に残した serial のほかを名指させず、最初の引数が `shell`・`shot`・`ui` でなければ `adb` を呼ばずに rc≠0 で終わらせ、`$ANDROID_HOME` の下に `adb` が無ければ「携帯の道具が見つからない」と 1 行出して rc≠0 で終わらせる。
案内には、端末を操作する口（`tools/tsukau/phone.sh` の `shell`・`shot`・`ui`）と、席の `PATH` に `adb` は無く端末は `phone.sh` だけで触ること、その回の画面の URL と合言葉、サーバのログの場所、網の様子（端末の網は切ってあり、サーバへは `adb reverse` の道だけで届く）、触らないもの（本人の携帯・本人のサーバ・確認バッチの DB・main の checkout の `.env`・ほかのエミュレータ・端末の網の設定）を書く。
THE SYSTEM SHALL 片付け（`env-hook.sh down <repo> <state> android`）では、端末のログ（`logcat`）を `$TSUKAU_EVIDENCE/phone-logs/` へ写してから、残した serial のエミュレータだけを止め、橋と箱を止め、その回の compose project と `<state>/tree`（APK を組むときに書いた合言葉を含む）を消させる。箱に入れなければ（箱の PID が無い・生きていない）、`adb` を呼ばずに `<state>` に残したエミュレータの PID で止め、この PC の adb のサーバへは落とさない。止めた後も `<state>` に残したエミュレータのプロセスか、専用の AVD のエミュレータのプロセスが残っていれば rc≠0 で終わらせる。
導出元: CH21（仕様への違和感（第 1 回の合意）「スマホも操作するようにしてください。エミュレータとかで」）。design D22（仮）・D30（仮）・D31・D25・D26（仮）。起動の時から網を持たせない箱は Q-G2 の本人の答え（起動の時から網を持たせない道を確かめて使う。道が無ければ携帯の相手を回さず本人に返す。design D31・D35（仮））。review/spec.md R20〜R27。`$ANDROID_HOME` から道具を見つけるのと案内の「`phone.sh` だけ」は IMP-13 の本人の答え（第 2 回の合意。design D32）。

#### Scenario: KVM を開けなければ、何も起こさずに断る
- **GIVEN** 読み書きで開けない置き場を `/dev/kvm` の代わりに向けた自己試験と、受けた引数を記録する偽の `emulator`・`adb`・起動の台本
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、偽の `emulator` と起動の台本は呼ばれない

#### Scenario: エミュレータか SDK か JDK が無ければ、何も起こさずに断る
- **GIVEN** `emulator`・`adb`・`java` のどれか 1 つを無い場所に向けた自己試験（3 通り）と、受けた引数を記録する起動の台本
- **WHEN** それぞれで `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** 3 通りとも `<state>/ready` に `UNAVAILABLE=` の行があり、起動の台本は呼ばれない

#### Scenario: 網を持たない箱を作れなければ、何も起こさずに断る
- **GIVEN** 箱を作る命令（`unshare`）が rc≠0 で終わる自己試験と、受けた引数を記録する偽の `emulator`・`adb`・`docker`・`gradlew`・起動の台本
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、偽の `emulator` と起動の台本は呼ばれず、偽の `docker` の `compose up` と偽の `gradlew` も呼ばれない

#### Scenario: 箱に loopback のほかの網があれば、エミュレータを起こさずに断る
- **GIVEN** 箱の中の網の一覧（`ip -o link`）に loopback と `eth0` を返す自己試験と、受けた引数を記録する偽の `emulator`・`adb`・`docker`・`gradlew`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、偽の `emulator` は呼ばれず、偽の `docker` の `compose up` と偽の `gradlew` も呼ばれない

#### Scenario: 橋を渡す道具が無ければ、何も起こさずに断る
- **GIVEN** 橋を渡す道具（`socat`）を無い場所に向けた自己試験と、受けた引数を記録する偽の `emulator`・`docker`・`gradlew`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、偽の `emulator` と、偽の `docker` の `compose up` と偽の `gradlew` は呼ばれない

#### Scenario: 箱の外のサーバへの道は、<state> のソケットの橋だけである
- **GIVEN** 受けた引数を記録する偽の `socat` と、網の確かめとサーバの問いに試験が決めた答えを返す偽の `adb`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** 偽の `socat` は 2 回呼ばれ、どちらも片方の引数が `<state>` の下の `UNIX-` で始まり、箱の外の 1 回のもう片方の引数がその回のサーバの API の port を指す

#### Scenario: reverse の後に端末の中の 18787 でサーバが応えなければ、APK を入れずに断る
- **GIVEN** 切る前の確かめに「ホストに届く」、切った後の確かめに「既定のネットワークが無い・ホストに届かない」、渡した後の `127.0.0.1:18787` への問いに「応えない」と答える偽の `adb` と偽の `emulator`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、`install` は呼ばれない

#### Scenario: エミュレータと adb は、網を持たない箱の中で動く
- **GIVEN** 利用者と網の名前空間を分ける引数を受けたときだけ印の環境変数を付けて残りを走らせる偽の `unshare` と `nsenter`、受けた引数と印を記録する偽の `emulator`・`adb`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` と `down` を走らせ、その間に `tools/tsukau/phone.sh shell 'echo hello'` を走らせる
- **THEN** 偽の `emulator` の呼び出しと、偽の `adb` の呼び出しのどれもが印を持つ

#### Scenario: 箱が無いか止まっていれば、phone.sh は adb を呼ばずに断る
- **GIVEN** `<state>` に serial `emulator-5600` が残り、箱の PID が残っていない（2 通り目は、残した PID のプロセスが生きていない）自己試験と、受けた引数を記録する偽の `adb`
- **WHEN** それぞれで `tools/tsukau/phone.sh shell 'echo hello'` を走らせる
- **THEN** 2 通りとも rc≠0 で、偽の `adb` は呼ばれない

#### Scenario: 専用の AVD のエミュレータが動いていれば、立てずに断る
- **GIVEN** `-avd ashiato-tsukau-api35` を引数に持つエミュレータのプロセスを返す偽の `ps` と、受けた引数を記録する偽の `adb`・`emulator`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、偽の `emulator` は呼ばれず、偽の `adb` に `-s` の呼び出しは無い

#### Scenario: 携帯の相手の APK は、<state>/tree で組む
- **GIVEN** 組み立ての場所と引数を記録する偽の `gradlew`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** 偽の `gradlew` は `<state>/tree` の中で `:app:assembleDebug` を組み、`--repo` の `git status --porcelain` は呼ぶ前と同じである

#### Scenario: 携帯の相手の APK の接続先は、端末の中のその回のサーバである
- **GIVEN** 上と同じ偽の `gradlew`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** 組み立ての引数に `-Pashiato.baseUrl=http://127.0.0.1:18787` がある

#### Scenario: 携帯の相手の APK に、本人の資格情報は入らない
- **GIVEN** `--repo` の作業ツリーに `WEB_PASSWORD=honnin-no-aikotoba`・`API_TOKEN=honnin-no-token`・`ASHIATO_USER_ID=honnin-no-id` を持つ `.env` と、組み立ての引数と `collector-android/local.properties` の中身を記録する偽の `gradlew`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** 組み立ての引数・`local.properties`・案内のどこにも `honnin-no-aikotoba`・`honnin-no-token`・`honnin-no-id` は無く、`-Pashiato.apiToken=` の値はその回の環境の `.env` の `API_TOKEN` と同じである

#### Scenario: エミュレータは画面を出さず、前のデータを消して起こす
- **GIVEN** 受けた引数を記録する偽の `emulator` と、網の確かめに試験が決めた答えを返す偽の `adb`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** 偽の `emulator` の引数に `-avd ashiato-tsukau-api35`・`-no-window`・`-wipe-data` がある

#### Scenario: 携帯の相手は、自分の serial だけを名指す
- **GIVEN** 実機 `R58N12ABCDE` と別のエミュレータ `emulator-5554` を一覧に返し、受けた引数を記録する偽の `adb` と偽の `emulator`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` と `down` を走らせる
- **THEN** 偽の `adb` の `devices` 以外の呼び出しはどれも `-s` に `<state>` に残した serial を持ち、`R58N12ABCDE` と `emulator-5554` を名指す呼び出しは無い

#### Scenario: 網を切って確かめてから、サーバへの道を渡し、APK を入れて案内を置く
- **GIVEN** 切る前の確かめに「ホストに届く」、切った後の確かめに「既定のネットワークが無い・ホストに届かない」、渡した後の `127.0.0.1:18787` への問いに「応える」と答える偽の `adb` と偽の `emulator`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** 偽の `adb` は、切る前の確かめ・`svc wifi disable` と `svc data disable`・切った後の確かめ・`reverse tcp:18787`・端末の中から `127.0.0.1:18787` への問い・`install`・アプリを起こす `am start` の順に呼ばれ、その後に `<state>/ready` が置かれる

#### Scenario: 切った後も既定のネットワークがあれば、APK を入れずに断る
- **GIVEN** 切る前の確かめに「ホストに届く」、切った後の確かめに「既定のネットワークがある・ホストに届かない」と答える偽の `adb` と偽の `emulator`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、`install` は呼ばれない

#### Scenario: 切った後もホストに届けば、APK を入れずに断る
- **GIVEN** 切る前の確かめに「ホストに届く」、切った後の確かめに「既定のネットワークが無い・ホストに届く」と答える偽の `adb` と偽の `emulator`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、`install` は呼ばれない

#### Scenario: 切る前に届かなければ、確かめられないとして APK を入れずに断る
- **GIVEN** 切る前の確かめに「ホストに届かない」と答える偽の `adb` と偽の `emulator`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行があり、`install` は呼ばれない

#### Scenario: 端末の中のコマンドは、自分の serial で走り、出力が返る
- **GIVEN** `<state>` に serial `emulator-5600` と生きている箱の PID が残り、箱の印を付けて残りを走らせる偽の `nsenter` と、偽の `$ANDROID_HOME` の `platform-tools` に置いた、`shell` で「hello」を返す偽の `adb` と、`adb` の置き場を持たない `PATH`
- **WHEN** `tools/tsukau/phone.sh shell 'echo hello'` を走らせる
- **THEN** 偽の `adb` は `-s emulator-5600 shell` で呼ばれ、`phone.sh` の標準出力は「hello」である

#### Scenario: 受けた PATH に adb が無くても、差し込み口は SDK の置き場の道具で携帯の相手を立てる
- **GIVEN** 偽の `$ANDROID_HOME` に置いた偽の `adb`・`emulator`・`avdmanager`（切る前の確かめに「ホストに届く」、切った後の確かめに「既定のネットワークが無い・ホストに届かない」、渡した後の `127.0.0.1:18787` への問いに「応える」と答える）と、`adb`・`emulator`・`avdmanager` の置き場を持たない `PATH`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行は無く、偽の `adb` に `install` の呼び出しがある

#### Scenario: phone.sh は serial を引数で受けず、ほかの端末を名指さない
- **GIVEN** `<state>` に serial `emulator-5600` と生きている箱の PID が残り、箱の印を付けて残りを走らせる偽の `nsenter` と、受けた引数を記録する偽の `adb`
- **WHEN** `tools/tsukau/phone.sh -s emulator-5554 shell 'echo hello'` と、`ANDROID_SERIAL=emulator-5554 tools/tsukau/phone.sh shell 'echo hello'` と `tools/tsukau/phone.sh shot <置き場>` と `tools/tsukau/phone.sh ui` を走らせる
- **THEN** `-s emulator-5554` から始めた呼び出しは rc≠0 で、偽の `adb` を呼ばず、ほかの 3 つの呼び出しで偽の `adb` が受けた呼び出しはどれも最初の 2 つの引数が `-s emulator-5600` である

#### Scenario: 携帯の道具が見つからなければ、phone.sh は 1 行で断る
- **GIVEN** `<state>` に serial `emulator-5600` と生きている箱の PID が残り、偽の `nsenter` と、`platform-tools` に `adb` を置かない偽の `$ANDROID_HOME`
- **WHEN** `tools/tsukau/phone.sh shell 'echo hello'` を走らせる
- **THEN** rc≠0 で、出力に「携帯の道具が見つからない」がある

#### Scenario: 携帯の案内は、口と網と触らないものを書く
- **GIVEN** 切る前の確かめに「ホストに届く」、切った後の確かめに「既定のネットワークが無い・ホストに届かない」、渡した後の `127.0.0.1:18787` への問いに「応える」と答える偽の `adb` と偽の `emulator`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> android` を走らせる
- **THEN** `ready` の `GUIDE=` の案内に `tools/tsukau/phone.sh shell`・`tools/tsukau/phone.sh shot`・`tools/tsukau/phone.sh ui`・「`phone.sh` だけ」・`http://127.0.0.1:` で始まる画面の URL・「網は切って」・`.env`・「触らない」がある

#### Scenario: 片付けは、端末のログを写してから自分のエミュレータを止める
- **GIVEN** `<state>` に serial `emulator-5600` とエミュレータの PID と生きている箱の PID が残り、箱の印を付けて残りを走らせる偽の `nsenter` と、動いている端末として `emulator-5600` と `emulator-5554` を返す偽の `adb`
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> android` を走らせる
- **THEN** `-s emulator-5600 logcat -d` が `-s emulator-5600 emu kill` より先に呼ばれ、`$TSUKAU_EVIDENCE/phone-logs/` に写したファイルがある

#### Scenario: 携帯の片付けは、ほかのエミュレータに触らない
- **GIVEN** 上と同じ `<state>` と偽の `adb`
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> android` を走らせる
- **THEN** `emulator-5554` を名指す呼び出しは 1 つも無い

#### Scenario: 携帯の片付けは、その回の project と木を消す
- **GIVEN** 上と同じ `<state>` と偽の `adb` と、立てた回の compose project と別の `ashiato-verify-t1` の project を返す偽の `docker`
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> android` を走らせる
- **THEN** `docker compose` の `down -v` は立てた回の project にだけ呼ばれ、`<state>/tree` は無い

#### Scenario: 携帯の片付けは、橋と箱を持つプロセスを止め、ソケットを消す
- **GIVEN** 上と同じ `<state>` と偽の `nsenter`・`adb`、`up` が起こした偽の `socat` の 2 つのプロセスと箱を持つプロセス
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> android` を走らせる
- **THEN** 偽の `socat` の 2 つのプロセスと箱を持つプロセスは生きておらず、`<state>` の下にソケットのファイルは無い

#### Scenario: 箱が止まっていれば、片付けは adb を呼ばずに自分のエミュレータを止める
- **GIVEN** `<state>` に serial `emulator-5554` とエミュレータの PID が残り、残した箱の PID のプロセスが生きていない自己試験と、受けた引数を記録する偽の `adb`
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> android` を走らせる
- **THEN** 偽の `adb` は呼ばれず、`<state>` に残したエミュレータの PID のプロセスは生きていない

#### Scenario: 止めた後も自分のエミュレータが残っていれば、片付けは非 0 で終わる
- **GIVEN** 上と同じ `<state>` と偽の `nsenter`・`adb`、止めた後も引数に `-avd ashiato-tsukau-api35` を持つプロセスを返す偽の `ps`
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> android` を走らせる
- **THEN** rc≠0 で終わる

#### Scenario: 本物のエミュレータで、網を切ったまま APK が入ってサーバに届き、片付けで残らない
- **WHEN** この PC で `tools/tsukau/env-hook.sh up` と `down` を携帯の相手で本物のエミュレータに対して走らせる
- **THEN** `ready` に `UNAVAILABLE=` が無く、エミュレータのプロセス（`<state>` の PID）の網の名前空間が箱を持つプロセスと同じで（`/proc/<PID>/ns/net` のリンク先が一致する）、その中の網は loopback だけで、端末に既定のネットワークが無く、切る前には届いたホストの loopback の別名の宛先に端末から届かず、端末の中の `http://127.0.0.1:18787` でその回のサーバが応え、携帯の収集アプリのプロセスがあり、`down` は rc=0 で、終わった後に専用の AVD のエミュレータは無い

#### Scenario: 本物のエミュレータで、席の口で端末を操作できる
- **WHEN** この PC で携帯の相手を本物のエミュレータに立て、`tools/tsukau/phone.sh shot`・`phone.sh ui`・`phone.sh shell 'input keyevent KEYCODE_HOME'` を走らせてから片付ける
- **THEN** `shot` は PNG を 1 枚置き、`ui` は携帯の収集アプリのパッケージ名を含む XML を返し、`input` の呼び出しは rc=0 で終わる

### Requirement: 画面の相手は専用の環境で立て、本人の合言葉と確認バッチの DB を使わない

WHEN 差し込み口が画面の相手を立てるとき（`env-hook.sh up <repo> <state> web`）、
THE SYSTEM SHALL `<state>/tree` に `--repo` の HEAD を detached で取り出した木に、実行ごとの compose project（`ashiato-tsukau-` で始まる名前）・空いている port・その場で作った乱数の合言葉を持つ `.env` と port の上書きを置き（録画の専用環境と同じ形）、その木で作り直した偽データとともに `tools/stack.sh up` を起こさせる。
`--repo` の作業ツリーの `.env` は読まず、`--repo` には何も書かない。本人の合言葉・確認バッチの DB（`ashiato-verify-` の compose project）・既定の compose project を使わない。
THE SYSTEM SHALL サーバと画面の置き場が `ASHIATO_TSUKAU_SERVER_BIN`・`ASHIATO_TSUKAU_WEB_DIST` で渡されたらそれを使い、渡された置き場が無ければ組まずに `UNAVAILABLE=` を置かせる。渡されていなければ（手で呼んだとき）`<state>/tree` で組む。
THE SYSTEM SHALL 案内に、画面の URL・その回の画面の合言葉・本物のブラウザで画面を開いて写しを撮るコマンド・サーバのログの場所・触らないもの（本人のサーバ・確認バッチの DB・main の checkout の `.env`）を書かせ、`INFO_COMMIT=` に立てたコミットを残させる。
THE SYSTEM SHALL 片付けでは、その compose project のコンテナと volume だけを消し、`<state>/tree` を消させ、残れば rc≠0 で終わらせる。
THE SYSTEM SHALL 画面の相手を、Android の SDK（`$ANDROID_HOME`）が無い・その下に道具が無い環境でも立てさせる（SDK の道具を確かめて断るのは携帯の相手だけ）。
導出元: CH21。review/deep.md R2（本物の合言葉と本人の記録の入った DB を席に渡さない）。深掘り Q8 の context（どの案でも共通の既定）。SDK が無くても立てるのは、席の PATH から Android の道具を外したこと（IMP-13・design D32）に伴う。review/spec.md R38。

#### Scenario: Android の SDK が無くても、画面の相手は立つ
- **GIVEN** `ANDROID_HOME` と `ANDROID_SDK_ROOT` を持たず、`PATH` に `adb` と `emulator` の無い環境と、偽の `docker` と偽の起動の台本
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> web` を走らせる
- **THEN** `<state>/ready` に `UNAVAILABLE=` の行は無く、`GUIDE=` の行がある

#### Scenario: 画面の相手は、本人の .env を持たない別の木から起動する
- **GIVEN** `--repo` の作業ツリーに `WEB_PASSWORD=honnin-no-aikotoba` を持つ `.env` と、起こされた場所とその木の根の `.env` の中身を記録する偽の起動の台本（`<state>/tree/tools/stack.sh` の位置に置く）
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> web` を走らせる
- **THEN** 起動の台本は `<state>/tree` の中で起こされ、その木の `.env` に `honnin-no-aikotoba` は無く `COMPOSE_PROJECT_NAME=ashiato-tsukau-` の行がある

#### Scenario: 画面の相手を立てても、--repo は変わらない
- **GIVEN** 上と同じ `.env` と偽の起動の台本
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> web` と `down` を走らせる
- **THEN** `--repo` の `git status --porcelain` は呼ぶ前と同じである

#### Scenario: 画面の相手は、専用の project と本人のものでない合言葉で立つ
- **GIVEN** 上と同じ `.env` と、受けた環境変数を記録する偽の起動の台本
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> web` を走らせる
- **THEN** 起動に渡った `COMPOSE_PROJECT_NAME` は `ashiato-tsukau-` で始まり、`WEB_PASSWORD` は `honnin-no-aikotoba` でなく、案内にも `honnin-no-aikotoba` は無い

#### Scenario: 渡されたサーバと画面の置き場がそのまま起動に届く
- **GIVEN** 受けた環境変数を記録する偽の起動の台本と、`ASHIATO_TSUKAU_SERVER_BIN`・`ASHIATO_TSUKAU_WEB_DIST` に、ある一時の置き場の絶対パス
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> web` を走らせる
- **THEN** 起動に渡った `SERVER_BIN`・`WEB_DIST` は渡した絶対パスと同じである

#### Scenario: 渡された置き場が無ければ、立てずに断る
- **GIVEN** 受けた環境変数を記録する偽の起動の台本と、`ASHIATO_TSUKAU_SERVER_BIN`・`ASHIATO_TSUKAU_WEB_DIST` に無い置き場の絶対パス
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> web` を走らせる
- **THEN** `ready` に `UNAVAILABLE=` があり、起動の台本は呼ばれない

#### Scenario: 手で呼んだときは、置き場が渡されなければ別の木で組む
- **GIVEN** `ASHIATO_TSUKAU_SERVER_BIN`・`ASHIATO_TSUKAU_WEB_DIST` を渡さず、組む命令を記録する偽の `cargo` と偽の `npm`
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> web` を走らせる
- **THEN** 偽の `cargo` と偽の `npm` は `<state>/tree` の中で呼ばれ、`--repo` では呼ばれない

#### Scenario: 画面の案内は、URL と触らないものを書き、立てたコミットを残す
- **GIVEN** 受けた環境変数を記録する偽の起動の台本
- **WHEN** `tools/tsukau/env-hook.sh up <repo> <state> web` を走らせる
- **THEN** 案内に `http://127.0.0.1:` で始まる画面の URL・その回の画面の合言葉・写しを撮るコマンド（`playwright`）・サーバのログの場所・「触らない」があり、`ready` に `INFO_COMMIT=` と `--repo` の HEAD のコミットがある

#### Scenario: 片付けは、その回の project だけを消す
- **GIVEN** 立てた回の compose project と、別の `ashiato-verify-t1` の project を返す偽の `docker`
- **WHEN** `tools/tsukau/env-hook.sh down <repo> <state> web` を走らせる
- **THEN** `docker compose` の `down -v` は立てた回の project にだけ呼ばれ、`ashiato-verify-t1` への呼び出しは無く、`<state>/tree` は無い
