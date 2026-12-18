# ST64 実装タスク — 札の無い組み立てを正式版の上に入れず、本人の PC と携帯を新しい形へ移す

読む順: `deep.md`（**本人の答え Q1〜Q9**）→ `defaults.md`（聞かない既定 C1〜C7・仮の候補 P1〜P4）→ このファイル → `specs/distribution/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

**前提**: requires の ST62（ラベルの操作 `label.sh`・`label.yml`・記録のタグ・`<番号>-build` の名前）と ST58（インストーラの更新と戻し・PC の収集アプリの入れ替え）。ST58 は archive 済みで main にある。ST62 は下流の PR の head で gate を通った `d5f98f1` の spec を読んだ（`deps.json`）。下流の入口が ST62 の gate 済みの実装を取り込む（`python3 scripts/story_deps.py included ST64 ST62` が真であることを Task 3 の前に確かめる）。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list`（gradle は結果の XML）の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

**Windows で管理者の権限が要る確かめ（インストーラの守り・0.1.0 からの予行）と、本物の Windows の PC の収集アプリの起動（通知・自動起動のスクリプト）は、下流の手元では走らない。** Windows の CI の job（`install-windows`・`collector-windows-runtime`・新しい `owner-migration-windows`）が毎回見る。
下流の手元の検証は、(a) 署名ファイルの規則・守りの判定の純粋な関数の Linux の `cargo test`、(b) `x86_64-pc-windows-gnu` への `cargo clippy`、(c) スクリプトの `--self-test`（偽の `ashiato-setup.exe`・`gh` を `PATH` の先に置き、段の順と確かめの論理だけを試す）の 3 つで閉じる。本物の Windows の通しは PR の CI で見る。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust / Kotlin はコメント（`// Scenario: 何も入っていない PC には、署名ファイルの無い組み立ても入る`）、bash は `echo "== Scenario: …"`。
  `scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change の Scenario**: `distribution` の ADDED 80 本と `record-envelope` の ADDED 16 本に ST64 が印を置く（全部このファイルのどこかの Task が名指しする）。MODIFIED の 4 本のうち、文を変えた Scenario は「正式版のラベルを持ったことの無い公開リリースは先行公開」（置くものに署名ファイルを足した）だけで、ST62 の印のある確かめ（`label.sh --self-test`）を新しい文に合わせて直す。**ST62 の印を消さない**
- **本人の決定（下流は変えない）**: Q1 ラベルを付けるときに配布物とは別の署名ファイルを置く（網に繋がずに確かめる）/ Q2 PC の署名の鍵は新しく作る（携帯の正式な鍵は使わない）/ Q3 PC の収集アプリは起動のたびに確かめる /
  Q4 本人の携帯の鍵は本人も分からない（手順書は鍵を照らさずに進む。D16（仮））/ Q5 携帯はサーバで最後に届いた時刻が追いついたことを見てから入れ直す（最後の数分の欠けは受け入れた）/ Q6 本人の機器は最初の本物のラベルの後に本人が移す（この Story では移さない）/
  Q7 サーバが 4 つのエンドポイントで拒否し、携帯が捨てずに残すものを控え、残っている間は `追いついた` を出さない（D20。携帯が捨てる記録の 6 つの理由は控えない）/ Q8 最後の数分の原本の欠けの報告は受け入れた欠けに足す（`last-received` に原本の欠けの報告の時刻の行を足さない）/ Q9 今より 1 分を越えて先に作られた位置の記録を判定の 1 件から除き、表の今からの分は `先` と出し、手順書に `判定できない` のときは消さずに時計を直して起動し直し待つ段を足す（D25）。
  聞かない既定: D5・D8・D9・D12・D13・D14・D17・D18（`defaults.md` C1〜C7）。D7 は D6 に伴う ST58 の入れ替えへの積み増し。仮: D2・D3・D4・D6・D11・D15・D16・D19・D21・D22・D23・D24（反転条件は design）。D1 は本人の答え（Q1）、D10・D20 は本人の答え（Q5・Q7・Q8）、D25 は本人の答え（Q9）
- **名前は統一する**: 署名ファイル `ashiato-label-<番号>-build.sig`（1 行目 `ashiato-label 1`。形は design D2）・形の版のファイル `tools/release/label-format`・公開鍵の置き場 `tools/release/label-keys/<作った日>.pub`・鍵と署名のスクリプト `tools/release/label-key.sh`（`new`・`test`・`pub`・`sign`・`verify`）・secret `ASHIATO_LABEL_KEY`・
  試験用の環境変数 `ASHIATO_SETUP_TEST_LABEL_PUBKEY`・`ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY`・試験の公開鍵のファイル `label-test-key.pub`（zip の置き場の外）・本人の機器の一覧 `tools/release/owner-installed.txt`・インストーラのサブコマンド `last-received`・サーバのサブコマンド `ashiato-server last-received`・判定の語 `追いついた`・`まだ`・`まだ（断った記録が残っている）`・`判定できない`・拒否の控えの表 `core.rejected_item`（エンドポイントの名前 `ingest`・`heartbeat`・`drops`・`media_missing`）・その移行 `<作成時刻>_rejected_item.sql`・
  スクリプト `tools/release/label-guard-install.sh`・`tools/release/label-embed-check.sh`・`tools/release/owner-migration-rehearsal.sh`・`tools/android-st64-reinstall.sh`・`tools/check-owner-migration-doc.sh`・CI の job `owner-migration-windows`・手順書 `docs/owner-migration.md`・共有の材料 `docs/contracts/label-sig-vectors.json`
- **抜け道を持たない**（D19）: 署名ファイルの確かめを外す起動の引数・環境変数・設定を足さない。試験用の環境変数は信じる鍵を 1 つ足すだけ
- **試験用の環境変数は試験の組み立て（`cfg(ashiato_test_build)`）でだけ読む**。配る組み立てに名前ごと持たせない（`tools/release/check-artifacts.sh` の試験用の名前の一覧に足す）
- **秘密の鍵をリポジトリ・成果物・ログに置かない**。試験の鍵は `$TMPDIR` に作って組み終えたら消す（`tools/check-secrets.sh` が今のまま通る）。本物の PC の署名の鍵は本人が作る（下流は作らない・本物の配布元に何も書かない）
- **新しい依存を足さない**: Ed25519 の確かめは `Cargo.lock` に既にある `ring` を直に使う（P18）。足すときは `tools/check-licenses.sh`・`tools/check-vulns.sh` を通す（例外の表に足したら PR 本文に一覧）
- **署名ファイルの規則は 1 つ**: 作る側（`label-key.sh`。openssl）と確かめる側（Rust の関数）は、共有の材料 `docs/contracts/label-sig-vectors.json`（openssl で作った署名ファイルと期待する判定）を両方の試験で当てて揃える
- **自動の試験と CI は本物の配布元に問い合わせない**（受け手は loopback の手元の HTTP・偽の `gh`）
- **送信の封筒・送信契約の版・取り込みの 1 件ごとの結果の形・状態符号・冪等の判定を変えない**（`tools/check-contract-version.sh` が落ちない）。エンドポイントに足すのは拒否の控えを書く・消すことだけ（D20）。移行は控えの表の 1 つだけ足し、`migrations/ORDER` の末尾へ 1 行（`tools/check-migrations.sh`・`tools/check-released-migrations.sh` が落ちない）。`last-received` は読むだけ
- **長いコマンドは `scripts/quiet-run`**（cargo test・gradle・エミュレータ）。試験の名前の接頭辞は `st64_`（Rust）・`St64`（Kotlin のクラス名）
- 縦串・書き換え禁止・偽データ・録画のシナリオを足すなら Story ごとの新しいファイルに置き、共有のスクリプトの本体に書き足さない。Windows のインストーラの守りの確かめは `install-check.sh` に書き足さず、新しい `tools/release/label-guard-install.sh` に置く

## Task 1: 署名ファイルを確かめる関数（共有の部品）

- [x] 1.1 署名ファイルを読んで確かめる純粋な関数を、インストーラと PC の収集アプリが同じものを使える置き場（`crates/update-check` か新しい小さな crate）に置く（D2（仮））: 入力は署名ファイルのバイト・信じる公開鍵の並び・自分の版番号・確かめる実行ファイルの名前と SHA-256 の組。網に繋がない。
  1 行目の版・`number`・`commit`・`sha256` の行・`key`・`signature` を D2 の形で読み、知らない行・欠けた行・同じ名前の 2 つ目の行・`key` と署名の鍵の食い違い・番号の食い違い・SHA-256 の食い違い・署名の不一致を、理由（無い / 合わない）つきで断る。`ring` の Ed25519 で確かめる。
  試験（`#[cfg(test)]`、名前は `st64_label_`。試験の中で `ring` で鍵を作って署名する）: 通る 1 本と、断る理由ごとに 1 本ずつ（行の欠け・余分な行・同じ行の 2 つ目・番号違い・SHA-256 違い・信じない鍵・署名の 1 バイト違い・空のファイル）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test --workspace st64_label_ && test "$(cargo test --workspace st64_label_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` rc=0 / `tools/check-licenses.sh` rc=0 / `tools/check-vulns.sh` rc=0

## Task 2: 鍵と署名ファイルを作るスクリプト

- [x] 2.1 `tools/release/label-key.sh`（`new <置き場>`: Ed25519 の秘密の鍵の PEM と公開鍵を作る。`test <置き場>`: 試験の鍵を作る。`pub <秘密の鍵>`: 公開鍵を出す。`sign <秘密の鍵> <番号> <commit> <サーバの zip> <PC の収集アプリの zip>`: zip から 4 つの実行ファイルを取り出して D2 の形の署名ファイルを出す。`verify <署名ファイル> <公開鍵> <zip…>`。`--self-test`）。openssl を使う（P19 を走らせて確かさ 4 に上げ、`premises.md` に書く）。
  `tools/release/label-format`（中身 `1`）と、公開鍵の形の説明を持つ `tools/release/label-keys/README.md` を置く（公開鍵は本人が作ってから入れる。D3（仮））。`tools/release/check-artifacts.sh` に `label-verify <署名ファイル> <公開鍵> <zip…>`（`label-key.sh verify` を呼ぶ）を足す。
  共有の材料 `docs/contracts/label-sig-vectors.json`（`label-key.sh sign` で作った署名ファイルと公開鍵と期待する判定。通る 1 件と、番号違い・SHA-256 違い・署名違いの断る 3 件）を置き、Task 1 の関数の試験（名前は `st64_label_vectors`）と `label-key.sh --self-test` の両方が当てる
  検証: `tools/release/label-key.sh --self-test` rc=0 / `tools/release/check-artifacts.sh --self-test` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test --workspace st64_label_vectors && test "$(cargo test --workspace st64_label_vectors -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0 / `tools/check-secrets.sh` rc=0

## Task 3: ラベルの操作が署名ファイルを置く

- [x] 3.1 `tools/release/label.sh` を直す（D1・D2（仮）・D3（仮））: `apply` は初めてのラベルのとき、下書きの Windows のサーバの zip と PC の収集アプリの zip から `label-key.sh sign` で `ASHIATO_LABEL_KEY` の署名ファイルを作り、`check-artifacts.sh label-verify` で確かめてから、ほかの配布物と同じく公開の前に置く。走らせ直しで揃えるものに署名ファイルを入れる（置いた配布物には触れない）。
  判定（承認の前）は、番号の commit の `tools/release/label-keys/` が空なら断る。承認の後のもう一度の判定は、番号の commit の公開鍵の一覧に `ASHIATO_LABEL_KEY` の公開鍵が無ければ・番号の commit の `tools/release/label-format` が自分の作る形の版と違えば、何も書かずに断る。既に署名ファイルのある番号（2 つ目のラベル）と取り下げでは、署名ファイルを作り直さず、置き直さず、消さない。
  `.github/workflows/label.yml` の承認の後の移動の手順にだけ `ASHIATO_LABEL_KEY` を渡し、`tools/release/check-guards.sh workflows` が全部の workflow を読んでそれを見る。
  試験（`label.sh --self-test` に足す。偽の `gh`・使い捨ての bare の git・試験の鍵）: `echo "== Scenario: 初めてのラベルで、署名ファイルを公開の前に置く"`・`署名ファイルは、4 つの実行ファイルの SHA-256 と番号を持ち、公開鍵で通る`・`署名ファイルを置いても、配布物は下書きと同じファイルのまま`・`2 つ目のラベルでは、署名ファイルを作り直さない`・`取り下げでは、署名ファイルを消さない`・`署名ファイルを置く前に落ちた番号は、走らせ直すと署名ファイルだけを足す`・`番号の commit に公開鍵が 1 つも無ければ、承認の前の判定が断る`・`番号の commit が今の署名の鍵の公開鍵を持たなければ、何も書かずに止まる`・`番号の commit の署名ファイルの形の版が違えば、何も書かずに止まる`。
  ST62 の `== Scenario: 正式版のラベルを持ったことの無い公開リリースは先行公開` の確かめを、置くものに署名ファイルを足した文に合わせて直す。`check-guards.sh --self-test` に `echo "== Scenario: PC の署名の鍵は、承認の後の移動の手順にだけ渡す"`（判定の job・取り下げの手順・`ci.yml`・`number.yml` に secret を足した workflow をそれぞれ落とす植え付け）
  検証: `tools/release/label.sh --self-test` rc=0 / `tools/release/check-guards.sh --self-test` rc=0 / `tools/release/check-guards.sh workflows` rc=0 / `bash -c 'f=.github/workflows/label.yml; actionlint "$f" || docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:1.7.7 "$f"'` rc=0

## Task 4: 配る組み立てと試験の組み立てが信じる鍵

- [x] 4.1 インストーラと PC の収集アプリの `build.rs` が、組み立てた commit の `tools/release/label-keys/*.pub` の全部を信じる鍵として組み込む（無ければ空。組み立ては落とさない）。試験の組み立てだけが、実行のときに試験用の環境変数 `ASHIATO_SETUP_TEST_LABEL_PUBKEY`・`ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY` の公開鍵を 1 つ足す（D4（仮））。
  `tools/release/build.sh`・`package.sh` の `windows --test-build` を、サーバに加えて PC の収集アプリも試験の組み立てで組み、`label-key.sh test` の使い捨ての鍵で 2 つの zip の実行ファイルへの署名ファイル（番号は組み立ての版番号）を置き場に置き、公開鍵 `label-test-key.pub` は置き場の外（`<置き場>.label-test-key.pub`）に書き、秘密の鍵を消す形にする。`tools/release/check-artifacts.sh` の試験用の名前の一覧に 2 つの名前を足す。
  新しいスクリプト `tools/release/label-embed-check.sh`（使い捨ての作業木に使い捨ての公開鍵を `label-keys/` に置き、`ASHIATO_RELEASE=1` で PC の収集アプリを組み、正式版の置き場から、その鍵の署名ファイルと別の鍵の署名ファイルで起こして、通る／止まるを見る。配る組み立ての守りは Windows でしか起きないので、実地は CI の Windows の `package-windows` の job の段で走らせ、`--self-test` は偽の組み立てで段の順と判定の論理だけを見る）。
  試験: `package.sh --self-test` に `echo "== Scenario: 試験の組み立ての zip は、使い捨ての試験の鍵の署名ファイルを持ち、秘密の鍵を残さない"`・`check-artifacts.sh --self-test` に `echo "== Scenario: 配る形の実行ファイルは、試験の鍵の環境変数の名前を持たない"`・`build.sh --self-test` に `echo "== Scenario: 公開鍵の無い commit の配る組み立ても組める"`・`label-embed-check.sh` に `echo "== Scenario: 配る組み立ては、リポジトリに置いた公開鍵の署名ファイルを通し、ほかの鍵の署名ファイルを通さない"`。
  インストーラの試験（`#[cfg(test)]`、名前は `st64_keys_`）: 公開鍵の無い組み立ての信じる鍵が空で、どの署名ファイルも通らない
  検証: `tools/release/package.sh --self-test` rc=0 / `tools/release/check-artifacts.sh --self-test` rc=0 / `bash -c 'tools/release/build.sh --self-test'` rc=0 / `tools/release/label-embed-check.sh --self-test` rc=0 / `bash -c 'grep -q "label-embed-check.sh" .github/workflows/ci.yml'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st64_keys_ && test "$(cargo test -p ashiato-setup st64_keys_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0 / 終了の条件: PR の CI の `package-windows` が緑（`label-embed-check.sh` の実地。下流の手元では走らない）

## Task 5: ラベルの無い組み立てを入れる・起こす今の道具を、試験の鍵で通す

- [x] 5.1 design D8 の表の道具を直す: `install-check.sh`・`update-check-install.sh`・`update-apply-install.sh`・`soak-install.sh` は、正式版の系統が入った runner に続けて入れる段を、試験の zip（署名ファイルつき）と試験用の環境変数の公開鍵（`<置き場>.label-test-key.pub` から読む）で通し、配る形の zip は何も入っていない段でだけ入れる。`soak-install.sh` は試験の zip の PC の収集アプリに替える。CI は試験の公開鍵を試験の zip と別の成果物として渡す（D4（仮））。
  `tools/record-env.sh` は、組んだ PC の収集アプリの横に試験の鍵の署名ファイルを置き、試験用の環境変数を渡して起こす。`tools/release/sandbox-probe.sh` は何も入っていない Sandbox で配る形のサーバだけを入れるので変えない（変えない理由をスクリプトの注記に書く）。
  CH21 の使ってみる席（`tools/tsukau/`）が main にあれば、`package.sh windows --test-build` と試験用の環境変数に替える。無ければ `docs/handoff/CH21.md` に「ST64 の後は配る形の zip の PC の収集アプリが Sandbox で起きない。`--test-build` の zip と試験用の環境変数 `ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY` で起こす」を書く
  検証: `tools/release/install-check.sh --self-test` rc=0 / `tools/release/update-check-install.sh --self-test` rc=0 / `tools/release/update-apply-install.sh --self-test` rc=0 / `tools/release/soak-install.sh --self-test` rc=0 / `bash -c 'test -d tools/tsukau && grep -rq -- "--test-build" tools/tsukau || grep -q "ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY" docs/handoff/CH21.md'` rc=0 / 終了の条件: Task 6 の後に PR の CI の `install-windows` が緑（下流の手元では走らない）

## Task 6: インストーラの守り

- [x] 6.1 `crates/installer` のサブコマンド install の最初（中断した更新の再開・ポートの確かめ・何かを書くより前）に守りを置く（D5）: 正式版の系統の組み立てで、正式版の系統の部品（設定 2 つ・`PG_VERSION`・サーバの実行ファイル・呼んだ人のプロファイルの下の `AppData\Local\ashiato\collector`）のどれかがあれば、署名ファイルを同じフォルダ → ダウンロードのフォルダの順に探し、Task 1 の関数で `ashiato-setup.exe`・`ashiato-server.exe`・`ashiato-updater.exe` を確かめる（網に繋がない）。
  通らなければ何も書かずに 0 でない終了コードで、版と「ラベルを一度も付けていない組み立ては、正式版の上に入れません」と理由（無い / 合わない。無いときは署名ファイルの名前）をコンソールに表示する。通ってインストールか更新を終えたら、署名ファイルをプログラムの置き場に置く（uninstall はプログラムの置き場ごと消す）。サブコマンド rollback・uninstall・repair・password・update-check には掛けない。
  判定（入っているか・どこを探すか・どのサブコマンドに掛けるか）は純粋な関数にする。試験（`#[cfg(test)]`、名前は `st64_guard_`）: 入っているかの印を 1 本ずつ（`server.json`・`owner.json`・`PG_VERSION`・サーバの実行ファイル・PC の収集アプリの置き場の 5 本）・何も無いとき 1 本・開発版 1 本・6 つのサブコマンドを 1 本ずつ（6 本）・探す順 1 本の 14 本。`// Scenario: 修復・パスワード・更新の確認のサブコマンドは、署名ファイルを確かめない`
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st64_guard_ && test "$(cargo test -p ashiato-setup st64_guard_ -- --list 2>/dev/null | grep -c ": test$")" -ge 14'` rc=0 / `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup'` rc=0（既存の試験が通る）
- [x] 6.2 新しいスクリプト `tools/release/label-guard-install.sh`（Windows の CI の `install-windows` が走らせる。`--self-test` は偽の `ashiato-setup.exe` で段の順と確かめの論理を見る。`--list` は印の一覧）。試験の zip 2 つ（版の違う `package-windows-test-old`・`-new`。試験の鍵の署名ファイルつき）・開発版の試験の zip・配る形の zip で:
  `echo "== Scenario: 正式版のサーバが入った PC に、署名ファイルの無い組み立てを入れようとすると、何も書かずに止まる"`（サービスの状態・プログラムの置き場・状態の置き場の前後の一覧を比べる）・`署名ファイルが通る組み立ては、正式版のサーバの上に更新として入り、署名ファイルを置く`・`署名ファイルの確かめは、網に繋がずに通る`（`update-check-install.sh --block-outbound` と同じ外への通信の塞ぎの下で走らせ、塞いだ通信の記録を見る）・`署名ファイルがダウンロードのフォルダにあっても通る`・`実行ファイルを 1 つ替えた組み立ては、署名ファイルがあっても止まる`・
  `別の番号の署名ファイルでは止まる`・`信じない鍵の署名ファイルでは止まる`・`何も入っていない PC には、署名ファイルの無い組み立ても入る`・`消した後に状態が残っている PC は、入っているとみなす`・`PC の収集アプリの置き場だけがある PC も、入っているとみなす`・`中断した更新が残っていても、再開より前に止まる`（`ASHIATO_SETUP_TEST_STOP_AT` で止めた印を使う）・`開発版の組み立ては、署名ファイルを確かめない`（`package-windows-test-dev-*`）・`戻しは、署名ファイルが無くても止めない`・`削除は、署名ファイルが無くても止めない`・`どの起動の引数を付けても、署名ファイルの無い組み立ては止まる`（インストーラの側。受け付ける起動の引数を 1 つずつ付ける）。
  `ci.yml` の `install-windows` に段を足し、`--list` の全部が実地の出力に印を持つことを見る（ST55 と同じ形）
  検証: `tools/release/label-guard-install.sh --self-test` rc=0 / `bash -c 'grep -q "label-guard-install.sh --self-test" .github/workflows/ci.yml && grep -q "label-guard-install.sh --list" .github/workflows/ci.yml && test "$(tools/release/label-guard-install.sh --list | wc -l)" -ge 15'` rc=0 / 終了の条件: PR の CI の `install-windows` が緑（下流の手元では走らない）

## Task 7: PC の収集アプリの起動の守り

- [x] 7.1 `crates/collector-windows` の入口（`main.rs` の全部の起動の引数の処理より前）に守りを置く（D6（仮））: 正式版の系統で、状態の置き場が正式版の置き場（`LOCALAPPDATA` から決まる `ashiato\collector`。`--config-from-env` でも同じ置き場なら）のとき、その PC に何が入っているかに依らず、実行ファイルの横の署名ファイルを Task 1 の関数で確かめる。
  通らなければ、記録・送信・未送信・自動起動のスクリプト・設定・入れ替えの置き場・更新の確認の設定に触れる前に、今の通知の仕組みとログに版と「ラベルを一度も付けていない組み立てなので収集を始めません」と理由を出し、0 でない終了コードで終わる。開発版と正式版の置き場でない置き場は確かめない。判定は純粋な関数にする。
  試験（Linux。`crates/collector-windows/tests/st64_label_guard.rs`。ST58 の `tests/st58_pc_update.rs` と同じく試験の組み立ての実行ファイルを起こし、試験の中で作った鍵で署名ファイルを置き、試験用の環境変数で公開鍵を渡す。観測はログ・終了コード・置き場のファイルのバイト）: `// Scenario: 置き場ができた後の起動でも、署名ファイルが無ければ収集を始めず、未送信に触れない`（未送信・除外の登録・設定の前後のバイトを比べる）・`// Scenario: 正式版のサーバのある PC でも、署名ファイルが合わなければ収集を始めない`・`// Scenario: 署名ファイルが通れば、いつもどおり収集を始める`・`// Scenario: 署名ファイルが無ければ、設定を始めない`・`// Scenario: 署名ファイルが無ければ、更新の確認の設定を変えない`・`// Scenario: 正式版の置き場を指す試験の印の起動も確かめる`・`// Scenario: 正式版の置き場でない置き場では確かめない`・`// Scenario: 開発版の PC の収集アプリは確かめない`
  実地（Windows の CI の `package-windows`。Task 4 で置いた `tools/release/label-embed-check.sh`）: この守りが入った後、組んだ実行ファイルを正式版の置き場から起こし、その鍵の署名ファイルでは通り、別の鍵の署名ファイルでは止まる（Scenario「配る組み立ては、リポジトリに置いた公開鍵の署名ファイルを通し、ほかの鍵の署名ファイルを通さない」の実地）。手元では `--self-test`（偽の組み立てで、別の鍵の署名ファイルを通したら落ちる判定）と、CI がその実地を走らせる段を見る
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows st64_guard_ && test "$(cargo test -p ashiato-collector-windows st64_guard_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows'` rc=0（既存の試験が通る）/ `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `tools/release/label-embed-check.sh --self-test` rc=0（別の鍵の署名ファイルでは止まる判定） / `bash -c 'grep -q "run: tools/release/label-embed-check.sh \"" .github/workflows/ci.yml'` rc=0（CI の `package-windows` が実地を走らせる） / 終了の条件: PR の CI の `package-windows` が緑（`label-embed-check.sh` の実地で、別の鍵の署名ファイルでは止まる。下流の手元では走らない）
- [x] 7.2 Windows の実行時の試験（`crates/collector-windows/tests/runtime_windows.rs`）: 既存の試験が、試験の中で作った鍵の署名ファイルと試験用の環境変数で起きるように直し、st64 の関数を足す（通知の仕組みを呼んだこと・自動起動のスクリプトの有無は Windows でだけ観測できる）: `// Scenario: 何も入っていない PC で初めて起こしても、署名ファイルが無ければ収集を始めない`・`// Scenario: 署名ファイルが無ければ、入れ替えを始めない`・`// Scenario: 署名ファイルが無ければ、自動起動のスクリプトを書かない`・`// Scenario: どの起動の引数を付けても、署名ファイルの無い組み立ては止まる`（PC の収集アプリの側）。
  CI の `collector-windows-runtime` の本数の下限（`ci.yml` の `-lt 19`）を 23 に上げ、文の「19 本のはず」も直す
  検証: `cargo clippy -p ashiato-collector-windows --tests --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `bash -c 'test "$(grep -c "fn st64_" crates/collector-windows/tests/runtime_windows.rs)" -ge 4 && grep -q "\-lt 23" .github/workflows/ci.yml'` rc=0 / 終了の条件: PR の CI の `collector-windows-runtime` が緑（下流の手元では走らない）

## Task 8: PC の収集アプリの入れ替えが署名ファイルを運ぶ

- [x] 8.1 `crates/collector-windows/src/update_apply.rs`（D7）: 選んだ公開リリースから zip に加えて `ashiato-label-<版>-build.sig` を、配布物と同じ決まった宛先からだけ落とし、`versions\<版>\` に置いてから新しい版を起こす。無ければ入れ替えずにコンソールに理由を表示する。合うかは新しい版が自分の起動の確かめで決める（今動いている版の鍵では確かめない）。古い `versions\` を消す・前の版へ戻す規則は版の置き場ごと（署名ファイルも一緒）。
  `docs/contracts/update-apply-vectors.json` に、署名ファイルを持つ公開リリースの材料を足す。
  試験（`crates/collector-windows/tests/st58_pc_update.rs` の手元の受け手に署名ファイルを返させ、st64 の関数を足す）: `// Scenario: 入れ替えは、署名ファイルを新しい版の置き場に置いてから起こす`・`// Scenario: 署名ファイルの無い公開リリースでは入れ替えない`・`// Scenario: 署名ファイルの合わない新しい版は起きず、前の版の署名ファイルで前の版が起き直す`。既存の st58 の試験は署名ファイルつきの受け手で通るように直す。
  `crates/update-check` の試験（名前は `st64_asset_`）: `// Scenario: 今の更新の確認と入れ替えは、署名ファイルを配布物に選ばない`（3 つの部品の選び方に、署名ファイルを含む一覧を当てる。`de49710d1` の選び方と同じ規則であることを材料の注記に書く。P20 を確かさ 4 に上げて `premises.md` に書く）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows st64_update_ && test "$(cargo test -p ashiato-collector-windows st64_update_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows st58_pc_ && test "$(cargo test -p ashiato-collector-windows st58_pc_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-update-check st64_asset_ && test "$(cargo test -p ashiato-update-check st64_asset_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0

## Task 9: 本人の機器に入った移行の凍結

- [x] 9.1 `tools/release/owner-installed.txt` に `de49710d1` の 40 桁を書き（1 行に 1 つ。`#` の行は注記）、`tools/check-released-migrations.sh` が記録のタグ `v[0-9]*` に加えて一覧の commit を配った版として数える（読めない commit は落ちる。一覧が `de49710d1` を持たなければ落ちる。D9）。CI の検査の job が一覧の commit を取り寄せられる履歴の深さか確かめ、足りなければ取り寄せを直す。
  試験（`check-released-migrations.sh --self-test` に足す。使い捨ての木）: `echo "== Scenario: 本人の機器に入った版の移行を変えると、配った移行の検査が落ちる"`・`本人の機器に入った版の後に移行を足すのは止めない`・`一覧の commit を読めなければ、検査は落ちる`・`リポジトリの一覧から本人の機器の commit を消すと、検査は落ちる`
  検証: `tools/check-released-migrations.sh --self-test` rc=0 / `tools/check-released-migrations.sh` rc=0 / `tools/check-migrations.sh` rc=0
  例外（2026-12-14 本人が承認した (1)。D9）: ST24 `e93517b5d` が当て直しの守りを足した 2 つの移行は、`migrations/LINEAGE` の `rewritten … # sha256=<64 桁>` で認めた中身に固定する。検査は本人の機器の commit の中身か記録した sha256 と同じときだけ通し、それ以外の書き換えと sha256 の無い・形の違う例外の行を落とす。`--self-test` に、例外で認めた中身なら通る・例外の移行を更に書き換えると落ちる・sha256 の無い／形の違う例外の行で落ちる場合を足す

## Task 10: 拒否の控えと、最後に届いた時刻を出すコマンド

- [x] 10.1 拒否の控えの表と 4 つのエンドポイント（D20・D21（仮）・D22（仮）・D23（仮）・D24（仮））: 移行 `migrations/<作成時刻>_rejected_item.sql`（と `.down.sql`。`migrations/ORDER` の末尾へ 1 行）で `core.rejected_item` を足す（エンドポイント・利用者・端末（空を許す）・論理ソース（空を許す）・送られた `id`（空を許す）・内容の SHA-256（`id` の読めないときの鍵）・端末が作った時刻（空を許す）・理由・最初と最後に拒否した時刻・回数。エンドポイントと鍵で一意。アプリの役割に読む・足す・直す・消すの権限、ほかの役割には付けない）。
  `crates/server` の `/ingest`・`/heartbeat`・`/drops`・`/media/missing` が、収集アプリの API キーの要求の 1 件ごとの拒否を控え（記録は携帯が捨てる 6 つの理由を除く。生存信号・破棄の報告・原本の欠けの報告は全部。`id` の読めない 1 件は内容の SHA-256 で、端末の読めない 1 件は端末を空にして）、受け付けた（重複を含む）1 件の控えを消す。1 件 1 トランザクションは変えず、控えの書き込み・削除はその 1 件のトランザクションに入れる。控えを書けない・消せなければその 1 件を戻し、残りを処理せずに 500（D22（仮））。破棄の報告では控えを消さない（D23（仮））。記録を消す操作は控えに触れない。要求全体の拒否と画面のログインの要求は控えない。1 件ごとの結果・状態符号・冪等は変えない。
  書き出しの分類（`crates/server/src/export.rs`）に `rejected_item` を「書き出さない」（理由: 受け付けると消える拒否の一時の控え）で足す。記録の控えない理由の一覧は 1 か所の定数にし、試験が `collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt` の `PERMANENT_ERRORS` を読んで突き合わせる。
  試験（`crates/server/src/st64_rejected_tests.rs`。テスト用 DB。名前は `st64_rejected_`）: `// Scenario: 携帯が残す理由で拒否した記録を控える`・`// Scenario: 携帯が捨てる理由で拒否した記録は控えない`・`// Scenario: 生存信号・破棄の報告・原本の欠けの報告は、どの理由で拒否しても控える`・`// Scenario: 控えていた 1 件を受け付けたら、控えを消す`・`// Scenario: 重複として受け付けたときも、控えを消す`・`// Scenario: 同じ 1 件をまた拒否しても、控えは 1 行のまま`・`// Scenario: id の読めない拒否は内容のハッシュで控え、同じ内容をまた拒否しても 1 行のまま`・`// Scenario: 端末の識別子の無い拒否は、端末の空の控えになる`・`// Scenario: 破棄の報告を受け付けても、記録の控えは消さない`・`// Scenario: 要求全体を拒否したときは控えない`・`// Scenario: 画面のログインで届いた要求の拒否は控えない`・`// Scenario: 控えを書けなければ、要求全体を 500 で返し、送り直すと揃う`・`// Scenario: 控えを消せなければ、要求全体を 500 で返し、その 1 件は格納しない`・`// Scenario: 控えない理由の一覧は、携帯の収集アプリが捨てる理由の一覧と同じ`・`// Scenario: 書き出しは控えの表を含めない`・`// Scenario: 記録を消しても、控えは残る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st64_rejected_ && test "$(cargo test -p ashiato-server st64_rejected_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` rc=0 / `tools/check-migrations.sh` rc=0 / `tools/check-released-migrations.sh` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server export_'` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server app_role'` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo test -p ashiato-server st64_rejected_'` rc=0

- [x] 10.2 `crates/server` にサブコマンド `ashiato-server last-received` を足す（D10。`update-history` と同じく `DATABASE_OWNER_URL`・loopback に限る。読むだけの取引で、記録と `access_log` に書かない）: 端末の識別子 × 論理ソースごとに、記録の最後の受信の時刻・その記録が作られた時刻・今からの分、生存信号を別の行で、端末ごとの控えの件数と最も古い作られた時刻（エンドポイントと理由ごとの件数の内訳）、端末の分からない控えと `id` の読めない控えを合わせた件数の「判定に入れない控え」の行（どの端末の件数と判定にも入れない。D21（仮））、端末ごとの判定の行（D10 の 1〜4 の順: `まだ（断った記録が残っている）` → `判定できない` → 位置のソースの最も新しい記録が 10 分以内（ちょうどを含む）なら `追いついた` → `まだ`）を出す。原本の欠けの報告の時刻の行は出さない（Q8）。記録の中身は出さない。
  `crates/installer` にサブコマンド `last-received` を足す（昇格して設定を読み、`ashiato-server last-received` を呼んで出力をそのままコンソールに表示する）。
  試験（`crates/server/src/st64_tests.rs`。テスト用 DB、今の時刻は引数で固定する。名前は `st64_last_received_`）: `// Scenario: 端末とソースごとに、最後に届いた時刻と作られた時刻を出す`・`// Scenario: 生存信号は、記録と別の行で出す`・`// Scenario: 位置の最も新しい記録が 9 分前に作られて届いていれば、追いついた`・`// Scenario: 位置の最も新しい記録がちょうど 10 分前なら、追いついた`・`// Scenario: 位置の最も新しい記録が 11 分前なら、まだ`・`// Scenario: 位置が新しくても、断って控えているものが残っていれば、まだ`・`// Scenario: 控えていた記録を受け付けた後は、追いついた`（取り込みのエンドポイントへ同じ `id` を送って控えを消してから）・`// Scenario: 生存信号・破棄の報告・原本の欠けの報告の控えも、判定をまだにする`・`// Scenario: 端末の分からない控えは件数に出すが、判定を止めない`・`// Scenario: id の読めない控えは、その端末の判定も止めない`・`// Scenario: 控えが 2 件以上あれば、最も古い作られた時刻と、エンドポイントと理由ごとの件数を出す`・`// Scenario: 原本の欠けの報告の届いた時刻の行は出さない`・`// Scenario: 位置の記録が無い端末は、判定できない`・`// Scenario: 最後に届いた時刻を出しても、何も書かない`（記録の表・控えの表・`access_log` の件数の前後）。
  インストーラの試験（`st64_setup_last_received_`）: サブコマンドが昇格の命令と `ashiato-server last-received` の命令を組む
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st64_last_received_ && test "$(cargo test -p ashiato-server st64_last_received_ -- --list 2>/dev/null | grep -c ": test$")" -ge 14'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st64_setup_last_received_ && test "$(cargo test -p ashiato-setup st64_setup_last_received_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0 / `tools/check-offsite.sh` rc=0

## Task 11: 文書

- [x] 11.1 新しい手順書 `docs/owner-migration.md`（D11（仮）・D12・D16（仮））: 移す前の控え（`last-received` の出力と記録の件数。サーバの更新は通ったら前の版へ戻せないこと）→ サーバ（ラベル付きの zip と署名ファイルを落とし、インストーラで更新。通らなければ「アプリと機能」で消して入れ直す）→ PC の収集アプリ（0.1.x を止め、新しい zip と署名ファイルを同じフォルダに展開し、`--install-autostart`、起こす。古い zip を消す）→ 携帯（サーバを移した後に携帯のアプリを設定の「アプリ」から強制停止して開き直し、その時刻を控える → `last-received` で、その端末の位置の行の届いた時刻が控えた時刻より後で判定が `追いついた` になるのを見て、できれば最も新しい位置が 5 分以内になるのを待って消す。`まだ（断った記録が残っている）` なら入れ直さず、出ているエンドポイントと理由を開発の側へ渡して受け付けるサーバの直しを待つ（D10・Q7）→ 正式な鍵の APK を入れて設定し直す。受け入れた欠け（最後の数分の位置・生存信号・破棄の報告・原本の欠けの報告・時計のずれの測定・健康の権限の変わり目。Q5・Q8）を書く。写真の原本の送り直し）→ 移した後の確かめ。付録に携帯の鍵を照らす 3 行。
  `docs/release.md`: PC の署名の鍵を作って公開鍵を入れる順（最初の本物のラベルの前）・鍵を替える・漏れたとき（D3（仮））・§7 を手順書へ向ける 1 行に置き換える。`docs/install.md` と `docs/collector-setup.md`: 署名ファイルを zip と一緒に落とす・止まったときの文。
  `docs/handoff/ST63.md`: 入れ替えが署名ファイルを運ぶこと・署名ファイルの名前は更新の確認の候補にしない（D7）。`docs/handoff/ST60.md`: Linux のサーバに入れる手段を作るとき、同じ守りと署名ファイルの行を足す（D2 の反転条件）。
  スクリプト `tools/check-owner-migration-doc.sh`（`--self-test` つき）: `echo "== Scenario: 手順書は、サーバ・PC の収集アプリ・携帯の順で、携帯は追いついたことを見てから消す"`（段の見出しの順と、携帯の段で `last-received` が消す手順より前にあることを見る）・`echo "== Scenario: 手順書の携帯の段は、アプリを起動し直してから見て、断った記録が残っていれば入れ直さない"`（携帯の段で「起動し直す」と起動し直した時刻を控える手順が `last-received` より前・起動し直した時刻より後に届いた位置で見る旨の行・`まだ（断った記録が残っている）` と入れ直さない旨の行・受け入れた欠けに「原本の欠けの報告」）
  検証: `tools/check-owner-migration-doc.sh` rc=0 / `tools/check-owner-migration-doc.sh --self-test` rc=0 / `bash -c 'grep -q "owner-migration.md" docs/release.md && grep -q "label-key.sh new" docs/release.md && grep -q "ashiato-label-" docs/install.md && grep -q "ashiato-label-" docs/collector-setup.md && grep -q "ashiato-label-" docs/handoff/ST63.md && grep -q "ST64" docs/handoff/ST60.md'` rc=0

## Task 12: 0.1.0 からの移り方を CI の Windows で予行する

- [x] 12.1 新しいスクリプト `tools/release/owner-migration-rehearsal.sh`（D13。`--self-test` は偽の `ashiato-setup.exe` と収集アプリで段の順と確かめの論理を見る。`--list` は印の一覧）と、新しい CI の job `owner-migration-windows`（`windows-latest`。`de49710d1` を別の作業木に取り出してその木の `tools/release/package.sh windows` で 0.1.0 の zip を組み、キャッシュの鍵を `de49710d1` で固定する。今の木の試験の zip は `package-windows` の成果物を使う）:
  0.1.0 のサーバを入れて記録と原本を取り込みの API へ送り、0.1.0 の PC の収集アプリを送り先を止めて起こして未送信を積む → 手順書（Task 11）の段のとおりサーバを更新し、PC の収集アプリを入れ替え、送り先を戻す →
  `echo "== Scenario: 0.1.0 のサーバと PC の収集アプリから移しても、記録と原本と未送信を失わない"`（記録と原本の件数・積んだ未送信の件数がサーバに届く・自動起動のスクリプトの実行ファイルの場所）・`echo "== Scenario: 移した後の PC には、署名ファイルの無い組み立てが入らない"`。
  結果（通ったか・更新か消して入れ直しか）を `premises.md` の P5・P6・P15 に書き、確かさを 4 に上げる。更新が通らなければ、design D11 の反転条件として手順書のサーバの段を「消して入れ直す」に替えてから通す（上流に返さなくてよい。defaults C6 が決めている）
  検証: `tools/release/owner-migration-rehearsal.sh --self-test` rc=0 / `bash -c 'f=.github/workflows/ci.yml; actionlint "$f" || docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:1.7.7 "$f"'` rc=0 / `bash -c 'grep -q "owner-migration-windows:" .github/workflows/ci.yml && grep -q "owner-migration-rehearsal.sh --list" .github/workflows/ci.yml'` rc=0 / 終了の条件: PR の CI の `owner-migration-windows` が緑（下流の手元では走らない）

## Task 13: 携帯の入れ直しをエミュレータで予行する

- [x] 13.1 新しい段のスクリプト `tools/android-st64-reinstall.sh`（D14。ST58 の `android-st58-replace.sh` と同じ形。`--self-test` は印の行の欠けた出力で落ちる）: debug の鍵の試験の組み立ての APK と、試験用の正式な鍵（使い捨て）で署名した同じ版番号より大きい APK を組む → 前者を入れて手元のサーバ（CI のエミュレータの job が既に使う `127.0.0.1:18787` の受け手と、同じ job の DB）に設定し、位置（`adb emu geo fix`）・写真・アプリの利用を積んで送る → 手元のサーバで `ashiato-server last-received` を走らせ `追いついた` を見る →
  `echo "== Scenario: 鍵の違う版は、上書きでは入らない"`（`adb install -r` が拒否され、前の版の `versionCode` のまま）→ `adb uninstall` → 後者を入れて設定し直す → `echo "== Scenario: 携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける"`（入れ直した後の位置の記録が別の端末の識別子で届く）。
  写真とアプリの利用が読み直されて重ならないこと（同じ内容の記録の件数が増えない）と、位置を取る間隔と送る間隔（止まっている間も含む）を見て、`premises.md` の P11・P12・P23 に結果を書き、確かさを 4 に上げる（P23 が外れたら D10 の判定を上流へ返す。P16 は断られる記録を作らないので見ない）。
  位置を取る間隔が 1 分・送る間隔が 5 分から外れたら（止まっている間に位置が作られない・送りが 10 分を越えて遅れる）、スクリプトは理由を出して rc≠0 で落ちる（D10 の前提 P23 が崩れた印で、上流へ返す）。
  CI のエミュレータの job（`ci.yml` の `../tools/android-st58-replace.sh` の後）に `../tools/android-st64-reinstall.sh` の段を足す
  検証: `scripts/quiet-run emu -- tools/android-st64-reinstall.sh` rc=0（スクリプトの中で段ごとの印を照らし、1 つでも欠ければ落ちる） / `tools/android-st64-reinstall.sh --self-test` rc=0 / `bash -c 'grep -q "android-st64-reinstall.sh" .github/workflows/ci.yml'` rc=0

## Task 14: 全体

- [x] 14.1 Scenario の印の突き合わせと、作業場の検査
  検証: `python3 scripts/check_scenarios.py . st64-unlabeled-guard-and-owner-migration` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` rc=0 /
  `bash -c 'tools/check-offsite.sh && tools/check-updater-deps.sh && tools/check-contract-version.sh && tools/check-licenses.sh && tools/check-secrets.sh && tools/check-no-time-server.sh && tools/check-migrations.sh'` rc=0

## 人間の確認待ち（確認バッチ。PR の CI が緑になった後）

Scenario ではない —— 機械が全部の Scenario を見る。ここは本物の画面と端末で、結果は確認バッチが `premises.md` に書く。本人の機器は移さない（Q6）。

- [ ] 15.1 **止まった通知が読めるか**: 何も入っていない Windows Sandbox に試験の zip のサーバを入れた後、署名ファイルを外した PC の収集アプリを起こし、通知に版と「ラベルを一度も付けていない組み立てなので収集を始めません」と理由が出て、何をすればよいか（署名ファイルを zip と同じフォルダに置く）が読めるかを見る。続けて署名ファイルの無いサーバの zip のインストーラを走らせ、コンソールの文が読めるかを見る
  > 物理: device —— CI の Windows の runner は対話の無いセッションで、通知が画面にどう出るかは見えない（試験は通知の仕組みを呼んだことまで見る）

## Task 16: 時計の進んだ携帯の判定と表と手順書（深掘り第 3 回 Q9。design D25）

番号 15 は上の「人間の確認待ち」が使っているので飛ばす。済んだ Task 10・11 の行は変えない。

- [ ] 16.1 `crates/server/src/lib.rs` の判定と表を D25 にする:
  `query_last_received_statuses` の位置の 1 件を、作られた時刻が `now` より 1 分を越えて先の記録を除いた中で選ぶ（問い合わせの条件に `event_time <= $now + 1 分` を足す。ORDER BY は今のまま）。除いた後に 1 件も無ければ `判定できない`。
  `last_received_position_status` から「作られた時刻が 1 分を越えて先なら `判定できない`」の枝を外す（その記録はもう渡らない）。秒まで比べること・届いた時刻も 10 分以内を求めることは変えない。
  `last_received_report_conn` の記録の行の `minutes_ago` を、作られた時刻が `now` より 1 分を越えて先なら文字列 `先` にする（1 分先までは今と同じく 0 に丸めた数）。作られた時刻・届いた時刻の列は今のまま最大の値を出す。1 分の値は判定と表で 1 つの定数を使う。
  `tools/` のスクリプト（`android-st64-reinstall.sh`・`release/owner-migration-rehearsal.sh` など）が `minutes_ago` を数として読んでいれば、`先` を受けても落ちないように直す（読んでいなければ触らない）。
  試験（`crates/server/src/st64_tests.rs`。名前は `st64_last_received_`）: 今の `st64_last_received_future_created_cannot_judge` の印を `// Scenario: 今より 1 分を越えて先に作られた位置の記録しか無ければ、判定できない` に替え、中の「1 分までの進みは許す」の確かめを新しい試験へ移す。
  新しい試験: `// Scenario: 今より 1 分を越えて先に作られた位置の記録があっても、時計を直した後に届いた位置で追いついた`（半年先に作られて 30 分前に届いた位置と、3 分前に作られて 2 分前に届いた位置。届いた時刻は `core.event.ingest_time` を試験の中で書き換えて固定する）・
  `// Scenario: 作られた時刻が今より 1 分先までの位置の記録は、判定に使う`（ちょうど 1 分先で `追いついた`）・
  `// Scenario: 今より 1 分を越えて先に作られた記録の今からの分は、先と出す`（1 分 1 秒先の位置の行の `minutes_ago` が `"先"`）・
  `// Scenario: 作られた時刻が今より 1 分先までの記録の今からの分は、0 と出す`（30 秒先の行の `minutes_ago` が数の 0）。
  印を替えた試験（しか無ければ判定できない）の GIVEN は 1 分 1 秒先にする（半年先の確かめは残してよい）。
  ほかの `st64_last_received_` の試験（控えが先に効く・10 分ちょうど・10 分 1 秒・届いてから 10 分を越えて `まだ`）が今のまま通ること。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st64_last_received_ && test "$(cargo test -p ashiato-server st64_last_received_ -- --list 2>/dev/null | grep -c ": test$")" -ge 21'` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo clippy -p ashiato-server --all-targets -- -D warnings'` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo test -p ashiato-server st64_last_received_'` rc=0

- [ ] 16.2 手順書 `docs/owner-migration.md` の「4. 携帯を移す」に、判定が `判定できない` のときの段を、アプリをアンインストールする段より前に足す: 携帯のアプリを**消さない**・携帯の時計（日付と時刻の自動設定）を直す・設定の「アプリ」から強制停止して開き直す（開き直した時刻を控え直す）・`last-received` で `追いついた` になるまで待つ。表の今からの分に `先` と出る行は、携帯の時計が進んでいた間に作られた記録で、判定には使わないこと、その端末では表の分で 5 分以内を待つ目安は使えず `追いついた` で決めることを書く（D25）。
  `tools/check-owner-migration-doc.sh` に `echo '== Scenario: 手順書の携帯の段は、判定できないときは消さずに、時計を直して起動し直してから待つ'` と確かめ（携帯の段に `判定できない` の行があり、その段落に消さない旨・時計を直す旨・起動し直す旨・待つ旨があり、アンインストールの行より前）を足す。`--self-test` に、その段を消した手順書を落とす場合を足す。
  検証: `tools/check-owner-migration-doc.sh` rc=0 / `tools/check-owner-migration-doc.sh --self-test` rc=0 / `bash -c 'out=$(tools/check-owner-migration-doc.sh 2>&1); grep -qxF "== Scenario: 手順書の携帯の段は、判定できないときは消さずに、時計を直して起動し直してから待つ" <<<"$out"'` rc=0

- [ ] 16.3 全体の突き合わせ
  検証: `python3 scripts/check_scenarios.py . st64-unlabeled-guard-and-owner-migration` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` rc=0
