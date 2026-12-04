# ST64 実装タスク — 札の無い組み立てを正式版の上に入れず、本人の PC と携帯を新しい形へ移す

読む順: `deep.md`（**本人の答え Q1〜Q6**）→ `defaults.md`（聞かない既定 C1〜C7・仮の候補 P1〜P4）→ このファイル → `specs/distribution/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

**前提**: requires の ST62（ラベルの操作 `label.sh`・`label.yml`・記録のタグ・`<番号>-build` の名前）と ST58（インストーラの更新と戻し・PC の収集アプリの入れ替え）。ST58 は archive 済みで main にある。ST62 は下流の PR の head で gate を通った `d5f98f1` の spec を読んだ（`deps.json`）。下流の入口が ST62 の gate 済みの実装を取り込む（`python3 scripts/story_deps.py included ST64 ST62` が真であることを Task 2 の前に確かめる）。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list`（gradle は結果の XML）の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

**Windows で管理者の権限が要る確かめ（インストーラの守り・0.1.0 からの予行）と、本物の Windows の PC の収集アプリの起動は、下流の手元では走らない。** Windows の CI の job（`install-windows`・`collector-windows-runtime`・新しい `owner-migration-windows`）が毎回見る。
下流の手元の検証は、(a) 署名ファイルの規則・守りの判定の純粋な関数の Linux の `cargo test`、(b) `x86_64-pc-windows-gnu` への `cargo clippy`、(c) 台本の `--self-test`（偽の `ashiato-setup.exe`・`gh`・`openssl` を `PATH` の先に置き、段の順と確かめの論理だけを試す）の 3 つで閉じる。本物の Windows の通しは PR の CI で見る。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust / Kotlin はコメント（`// Scenario: 何も入っていない PC には、署名ファイルの無い組み立ても入る`）、bash は `echo "== Scenario: …"`。
  `scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change の Scenario**: `distribution` の ADDED 44 本に ST64 が印を置く。MODIFIED の 3 本のうち、文を変えた Scenario は「正式版のラベルを持ったことの無い公開リリースは先行公開」（置くものに署名ファイルを足した）だけで、ST62 の印のある確かめ（`label.sh --self-test`）を新しい文に合わせて直す。**ST62 の印を消さない**
- **本人の決定（下流は変えない）**: Q1 ラベルを付けるときに配布物とは別の署名ファイルを置く / Q2 PC の署名の鍵は新しく作る（携帯の正式な鍵は使わない）/ Q3 PC の収集アプリは起動のたびに確かめる /
  Q4 本人の携帯の鍵は本人も分からない（手順書は鍵を照らさずに進む。D16（仮））/ Q5 携帯はサーバで最後に届いた時刻が追いついたことを見てから入れ直す（最後の数分の欠けは受け入れた）/ Q6 本人の機器は最初の本物のラベルの後に本人が移す（この Story では移さない）。
  聞かない既定: D5・D6・D7・D8・D9・D12・D13・D14・D17・D18・D19（`defaults.md` C1〜C7）。仮: D2・D3・D4・D10・D11・D15・D16（反転条件は design）。D1 は本人の答え（Q1）
- **名前は統一する**: 署名ファイル `ashiato-label-<番号>-build.sig`（1 行目 `ashiato-label 1`。形は design D2）・公開鍵の置き場 `tools/release/label-keys/<作った日>.pub`・鍵の道具 `tools/release/label-key.sh`（`new`・`test`・`pub`）・secret `ASHIATO_LABEL_KEY`・
  試験の差し込み `ASHIATO_SETUP_TEST_LABEL_PUBKEY`・`ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY`・試験の公開鍵のファイル `label-test-key.pub`・本人の機器の一覧 `tools/release/owner-installed.txt`・インストーラの口 `last-received`・サーバの口 `ashiato-server last-received`・判定の語 `追いついた`・`まだ`・`判定できない`・
  台本 `tools/release/label-guard-install.sh`・`tools/release/owner-migration-rehearsal.sh`・`tools/android-st64-reinstall.sh`・CI の job `owner-migration-windows`・手順書 `docs/owner-migration.md`
- **抜け道を持たない**（D19）: 署名ファイルの確かめを外す引数・環境変数・設定を足さない。試験の差し込みは信じる鍵を 1 つ足すだけ
- **試験の差し込みは試験の組み立て（`cfg(ashiato_test_build)`）でだけ読む**。配る組み立てに名前ごと持たせない（`tools/release/check-artifacts.sh` の差し込みの名前の一覧に足す）
- **秘密の鍵をリポジトリ・成果物・ログに置かない**。試験の鍵は `$TMPDIR` に作って組み終えたら消す（`tools/check-secrets.sh` が今のまま通る）。本物の PC の署名の鍵は本人が作る（下流は作らない・本物の配布元に何も書かない）
- **新しい依存を足さない**: Ed25519 の確かめは `Cargo.lock` に既にある `ring` を直に使う（P18）。足すときは `tools/check-licenses.sh`・`tools/check-vulns.sh` を通す（例外の表に足したら PR 本文に一覧）
- **自動の試験と CI は本物の配布元に問い合わせない**（受け手は loopback の手元の HTTP・偽の `gh`）
- **送信の封筒・送信契約の版・取り込みの口・移行を変えない**（`tools/check-contract-version.sh`・`tools/check-migrations.sh` が落ちない。`last-received` は読むだけ）
- **長いコマンドは `scripts/quiet-run`**（cargo test・gradle・エミュレータ）。試験の名前の接頭辞は `st64_`（Rust）・`St64`（Kotlin のクラス名）
- 縦串・書き換え禁止・偽データ・録画のシナリオを足すなら Story ごとの新しいファイルに置き、共有の台本の本体に書き足さない。Windows のインストーラの守りの確かめは `install-check.sh` に書き足さず、新しい `tools/release/label-guard-install.sh` に置く

## Task 1: 署名ファイルの規則（共有の部品）

- [ ] 1.1 署名ファイルを読んで確かめる純粋な関数を、インストーラと PC の収集アプリが同じものを使える置き場（`crates/update-check` か新しい小さな crate。D2（仮））に置く: 入力は署名ファイルのバイト・信じる公開鍵の並び・自分の版番号・確かめる実行ファイルの名前と SHA-256 の組。
  1 行目の版・`number`・`commit`・`sha256` の行・`key`・`signature` を D2 の形で読み、知らない行・欠けた行・同じ名前の 2 つ目の行・`key` と署名の鍵の食い違い・番号の食い違い・SHA-256 の食い違い・署名の不一致を、理由（無い / 合わない）つきで断る。`ring` の Ed25519 で確かめる。
  試験（`#[cfg(test)]`、名前は `st64_label_`。試験の中で `ring` で鍵を作って署名する）: 通る 1 本と、断る理由ごとに 1 本ずつ（行の欠け・余分な行・同じ行の 2 つ目・番号違い・SHA-256 違い・信じない鍵・署名の 1 バイト違い・空のファイル）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test --workspace st64_label_ && test "$(cargo test --workspace st64_label_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` rc=0 / `tools/check-licenses.sh` rc=0 / `tools/check-vulns.sh` rc=0

## Task 2: PC の署名の鍵と、ラベルの操作が署名ファイルを置く

- [ ] 2.1 `tools/release/label-key.sh`（`new <置き場>`: Ed25519 の秘密の鍵の PEM と公開鍵のファイルを作る。`test <置き場>`: 試験の鍵を作る。`pub <秘密の鍵>`: 公開鍵を出す。`--self-test`）。`tools/release/label-keys/` に、公開鍵の形の説明を持つ `README.md` だけを置く（公開鍵は本人が作ってから入れる。D3（仮））。
  `tools/release/label.sh` を直す（D1・D2（仮）・D3（仮））: `apply` は初めてのラベルのとき、下書きの Windows のサーバの zip と PC の収集アプリの zip から 4 つの実行ファイルを取り出して SHA-256 を数え、`ASHIATO_LABEL_KEY` で署名ファイルを作り、作った署名ファイルを Task 1 と同じ規則で確かめてから（`check-artifacts.sh label-verify`）、ほかの配布物と同じく公開の前に置く。
  書く前の判定（承認の後のもう一度の判定）で、番号の commit の `tools/release/label-keys/*.pub` に、`ASHIATO_LABEL_KEY` から作った公開鍵と同じものが無ければ断る（判定の job では「公開鍵が 1 つ以上あるか」だけを見る）。2 つ目のラベル・取り下げ・走らせ直しで署名ファイルを作り直さず、置き直さず、消さない（揃っていない所だけを足す規則に署名ファイルを入れる）。
  `.github/workflows/label.yml` の承認の後の移動の手順にだけ `ASHIATO_LABEL_KEY` を渡し、`tools/release/check-guards.sh workflows` がそれを見る。
  試験（`label.sh --self-test` に足す。偽の `gh`・使い捨ての bare の git・試験の鍵）: `echo "== Scenario: 初めてのラベルで、署名ファイルを公開の前に置く"`・`署名ファイルは、4 つの実行ファイルの SHA-256 と番号を持ち、公開鍵で通る`・`署名ファイルを置いても、配布物は下書きと同じファイルのまま`・`2 つ目のラベルと取り下げでは、署名ファイルを作り直さず消さない`・`番号の commit が今の署名の鍵の公開鍵を持たなければ、何も書かずに止まる`。
  ST62 の `== Scenario: 正式版のラベルを持ったことの無い公開リリースは先行公開` の確かめを、置くものに署名ファイルを足した文に合わせて直す。`check-guards.sh --self-test` に `echo "== Scenario: PC の署名の鍵は、承認の後の移動の手順にだけ渡す"`（判定の job か取り下げの手順に secret を足した workflow を落とす植え付け）
  検証: `tools/release/label-key.sh --self-test` rc=0 / `tools/release/label.sh --self-test` rc=0 / `tools/release/check-guards.sh --self-test` rc=0 / `tools/release/check-guards.sh workflows` rc=0 / `bash -c 'f=.github/workflows/label.yml; actionlint "$f" || docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:1.7.7 "$f"'` rc=0 / `tools/check-secrets.sh` rc=0

## Task 3: 配る組み立てと試験の組み立てが信じる鍵

- [ ] 3.1 インストーラと PC の収集アプリの `build.rs` が、配る組み立て（`ASHIATO_RELEASE=1`）で `tools/release/label-keys/*.pub` の全部を信じる鍵として組み込む（無ければ空。組み立ては落とさない）。試験の組み立てだけが、実行のときに差し込み `ASHIATO_SETUP_TEST_LABEL_PUBKEY`・`ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY` の公開鍵を 1 つ足す（D4（仮））。
  `tools/release/build.sh`・`package.sh` の `windows --test-build` を、サーバに加えて PC の収集アプリも試験の組み立てで組み、`label-key.sh test` の使い捨ての鍵で 2 つの zip の実行ファイルへの署名ファイル（番号は組み立ての版番号）と `label-test-key.pub` を置き場に置き、秘密の鍵を消す形にする。
  `tools/release/check-artifacts.sh` の差し込みの名前の一覧に 2 つの名前を足し、`label-verify <署名ファイル> <公開鍵> <zip…>` の副コマンドを足す（Task 2 が使う）。
  試験: `package.sh --self-test` に `echo "== Scenario: 試験の組み立ての zip は、使い捨ての試験の鍵の署名ファイルを持ち、秘密の鍵を残さない"`（偽の `build.sh` で置き場の中身を見る）・`check-artifacts.sh --self-test` に `echo "== Scenario: 配る形の実行ファイルは、試験の鍵の差し込みの名前を持たない"`（名前を足した偽の実行ファイルで落ちる）・`build.sh --self-test` に `echo "== Scenario: 公開鍵の無い commit の配る組み立ても組める"`（公開鍵の無い木で組み立ての命令が呼ばれ、落ちない）。
  インストーラの試験（`#[cfg(test)]`、名前は `st64_keys_`）: 公開鍵の無い組み立ての信じる鍵が空で、どの署名ファイルも通らない
  検証: `tools/release/package.sh --self-test` rc=0 / `tools/release/check-artifacts.sh --self-test` rc=0 / `bash -c 'tools/release/build.sh --self-test'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st64_keys_ && test "$(cargo test -p ashiato-setup st64_keys_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0

## Task 4: インストーラの守り

- [ ] 4.1 `crates/installer` の install の口の最初（中断した更新の再開・ポートの確かめ・何かを書くより前）に守りを置く（D5）: 正式版の系統の組み立てで、正式版の系統の部品（設定 2 つ・`PG_VERSION`・サーバの実行ファイル・呼んだ人のプロファイルの下の `AppData\Local\ashiato\collector`）のどれかがあれば、署名ファイルを同じフォルダ → ダウンロードの置き場の順に探し、Task 1 の関数で `ashiato-setup.exe`・`ashiato-server.exe`・`ashiato-updater.exe` を確かめる。
  通らなければ何も書かずに 0 でない終了コードで、版と「ラベルを一度も付けていない組み立ては、正式版の上に入れません」と理由（無い / 合わない。無いときは署名ファイルの名前）を窓に出す。通ってインストールか更新を終えたら、署名ファイルをプログラムの置き場に置く（uninstall はプログラムの置き場ごと消す）。rollback・uninstall・repair・password・update-check の口には掛けない。
  判定（入っているか・どこを探すか・どの口に掛けるか）は純粋な関数にする。試験（`#[cfg(test)]`、名前は `st64_guard_`）: 入っているかの 4 つの印それぞれと、何も無いとき・開発版・6 つの口の表・探す順
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st64_guard_ && test "$(cargo test -p ashiato-setup st64_guard_ -- --list 2>/dev/null | grep -c ": test$")" -ge 12'` rc=0 / `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup'` rc=0（既存の試験が通る）
- [ ] 4.2 新しい台本 `tools/release/label-guard-install.sh`（Windows の CI の `install-windows` が走らせる。`--self-test` は偽の `ashiato-setup.exe` で段の順と確かめの論理を見る。`--list` は印の一覧）。試験の zip 2 つ（版の違う `package-windows-test-old`・`-new`。試験の鍵の署名ファイルつき）と配る形の zip で:
  `echo "== Scenario: 正式版のサーバが入った PC に、署名ファイルの無い組み立てを入れようとすると、何も書かずに止まる"`（サービスの状態・プログラムの置き場・状態の置き場の前後の一覧を比べる）・`署名ファイルが通る組み立ては、正式版のサーバの上に更新として入り、署名ファイルを置く`・`署名ファイルがダウンロードの置き場にあっても通る`・`実行ファイルを 1 つ替えた組み立ては、署名ファイルがあっても止まる`・
  `別の番号の署名ファイル・信じない鍵の署名ファイルでは止まる`・`何も入っていない PC には、署名ファイルの無い組み立ても入る`・`消した後に状態が残っている PC は、入っているとみなす`・`PC の収集アプリの置き場だけがある PC も、入っているとみなす`・`中断した更新が残っていても、再開より前に止まる`（`ASHIATO_SETUP_TEST_STOP_AT` で止めた印を使う）・`開発版の組み立ては、署名ファイルを確かめない`（`package-windows-test-dev-*`）・`戻しと削除は、署名ファイルが無くても止めない`。
  `ci.yml` の `install-windows` に段を足し、`--list` の全部が実地の出力に印を持つことを見る（ST55 と同じ形）
  検証: `tools/release/label-guard-install.sh --self-test` rc=0 / `bash -c 'grep -q "label-guard-install.sh --self-test" .github/workflows/ci.yml && grep -q "label-guard-install.sh --list" .github/workflows/ci.yml'` rc=0 / 終了の条件: PR の CI の `install-windows` が緑（下流の手元では走らない）

## Task 5: PC の収集アプリの起動の守り

- [ ] 5.1 `crates/collector-windows` の入口（`main.rs` の全部の口より前）に守りを置く（D6）: 正式版の系統で、状態の置き場が正式版の置き場（`LOCALAPPDATA` から決まる `ashiato\collector`。`--config-from-env` でも同じ置き場なら）のとき、実行ファイルの横の署名ファイルを Task 1 の関数で確かめる。
  通らなければ、記録・送信・未送信・自動起動の台本・設定・入れ替えの置き場・更新の確認の設定に触れる前に、今の通知の仕組みとログに版と「ラベルを一度も付けていない組み立てなので収集を始めません」と理由を出し、0 でない終了コードで終わる。開発版と正式版の置き場でない置き場は確かめない。判定は純粋な関数にする。
  試験（Linux。`crates/collector-windows/tests/st64_label_guard.rs`。試験の組み立ての小さな実行ファイルを起こし、試験の中で作った鍵で署名ファイルを置き、差し込みで公開鍵を渡す）: `// Scenario: 何も入っていない PC で初めて起こしても、署名ファイルが無ければ収集を始めない`・`// Scenario: 置き場ができた後の起動でも、署名ファイルが無ければ収集を始めず、未送信に触れない`（未送信・除外の登録・設定の前後のバイトを比べる）・`// Scenario: 正式版のサーバのある PC でも、署名ファイルが合わなければ収集を始めない`・`// Scenario: 署名ファイルが通れば、いつもどおり収集を始める`・`// Scenario: 署名ファイルが無ければ、設定・入れ替え・自動起動の口も始めない`・`// Scenario: 正式版の置き場を指す試験の印の起動も確かめる`・`// Scenario: 正式版の置き場でない置き場と開発版は確かめない`
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows st64_ && test "$(cargo test -p ashiato-collector-windows st64_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows'` rc=0（既存の試験が通る）/ `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
- [ ] 5.2 Windows の実行時の試験（`crates/collector-windows/tests/runtime_windows.rs`）: 既存の試験が、試験の中で作った鍵の署名ファイルと差し込みで起きるように直し、st64 の関数を足す（通知の表示の呼び出し・署名ファイルが通る版が自動起動の台本から起きる）。CI の `collector-windows-runtime` の本数の下限を、足した本数だけ上げる（今の下限の行を直す）
  検証: `cargo clippy -p ashiato-collector-windows --tests --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `bash -c 'grep -q "st64_" crates/collector-windows/tests/runtime_windows.rs'` rc=0 / 終了の条件: PR の CI の `collector-windows-runtime` が緑（下流の手元では走らない）

## Task 6: PC の収集アプリの入れ替えが署名ファイルを運ぶ

- [ ] 6.1 `crates/collector-windows/src/update_apply.rs`（D7）: 選んだ公開リリースから zip に加えて `ashiato-label-<版>-build.sig` を、配布物と同じ決まった宛先からだけ落とし、`versions\<版>\` に置き、新しい版を起こす前に Task 5 と同じ確かめを走らせる。無い・通らなければ入れ替えずに窓に理由を出す。古い `versions\` を消す・前の版へ戻す規則は版の置き場ごと（署名ファイルも一緒）。
  `docs/contracts/update-apply-vectors.json` に、署名ファイルを持つ公開リリースの材料を足す。
  試験（`crates/collector-windows/tests/st58_pc_update.rs` の手元の受け手に署名ファイルを返させ、st64 の関数を足す）: `// Scenario: 入れ替えは、署名ファイルを新しい版の置き場に置いてから起こす`・`// Scenario: 署名ファイルの無い公開リリースでは入れ替えない`・`// Scenario: 前の版に戻しても、前の版の署名ファイルが残っていて前の版が起きる`（差し込み `ASHIATO_COLLECTOR_TEST_UPDATE_NO_ALIVE`）。既存の st58 の試験は署名ファイルつきの受け手で通るように直す。
  `crates/update-check` の試験（名前は `st64_asset_`）: `// Scenario: 今の更新の確認と入れ替えは、署名ファイルを配布物に選ばない`（3 つの部品の選び方に、署名ファイルを含む一覧を当てる。`de49710d1` の選び方と同じ規則であることを材料の注記に書く。P20 を確かさ 4 に上げて `premises.md` に書く）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows st64_update_ && test "$(cargo test -p ashiato-collector-windows st64_update_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows st58_pc_ && test "$(cargo test -p ashiato-collector-windows st58_pc_ -- --list 2>/dev/null | grep -c ": test$")" -ge 12'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-update-check st64_asset_ && test "$(cargo test -p ashiato-update-check st64_asset_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0

## Task 7: ラベルの無い組み立てを入れる・起こす今の道具を、試験の鍵で通す

- [ ] 7.1 design D8 の表の道具を直す: `install-check.sh`・`update-check-install.sh`・`update-apply-install.sh`・`soak-install.sh` は、正式版の系統が入った runner に続けて入れる段を、試験の zip（署名ファイルつき）と差し込みの公開鍵（`label-test-key.pub` から読む）で通し、配る形の zip は何も入っていない段でだけ入れる。`soak-install.sh` は試験の zip の PC の収集アプリに替える。
  `tools/record-env.sh` は、組んだ PC の収集アプリの横に試験の鍵の署名ファイルを置き、差し込みを渡して起こす。`tools/release/sandbox-probe.sh` は何も入っていない Sandbox で走るので変えない（変えないことを台本の注記に書く）。
  CH21 の使ってみる席（`tools/tsukau/`）が main にあれば、`package.sh windows --test-build` と差し込みに替える。無ければ `docs/handoff/CH21.md` に「ST64 の後は配る形の zip の PC の収集アプリが Sandbox で起きない。`--test-build` の zip と差し込み `ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY` で起こす」を書く
  検証: `tools/release/install-check.sh --self-test` rc=0 / `tools/release/update-check-install.sh --self-test` rc=0 / `tools/release/update-apply-install.sh --self-test` rc=0 / `tools/release/soak-install.sh --self-test` rc=0 / `bash -c 'test -d tools/tsukau && grep -rq -- "--test-build" tools/tsukau || grep -q "ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY" docs/handoff/CH21.md'` rc=0 / 終了の条件: PR の CI の `install-windows` が緑（下流の手元では走らない）

## Task 8: 本人の機器に入った移行の凍結

- [ ] 8.1 `tools/release/owner-installed.txt` に `de49710d1` の 40 桁を書き（1 行に 1 つ。`#` の行は注記）、`tools/check-released-migrations.sh` が記録のタグ `v[0-9]*` に加えて一覧の commit を配った版として数える（読めない commit は落ちる。D9）。CI の検査の job が一覧の commit を取り寄せられる履歴の深さか確かめ、足りなければ取り寄せを直す。
  試験（`check-released-migrations.sh --self-test` に足す。使い捨ての木）: `echo "== Scenario: 本人の機器に入った版の移行を変えると、配った移行の検査が落ちる"`・`本人の機器に入った版の後に移行を足すのは止めない`・`一覧の commit を読めなければ、検査は落ちる`
  検証: `tools/check-released-migrations.sh --self-test` rc=0 / `tools/check-released-migrations.sh` rc=0 / `tools/check-migrations.sh` rc=0

## Task 9: 最後に届いた時刻を出す口

- [ ] 9.1 `crates/server` に口 `ashiato-server last-received` を足す（D10（仮）。`update-history` と同じく `DATABASE_OWNER_URL`・loopback に限る。読むだけの取引で、記録と `access_log` に書かない）: 端末の識別子 × 論理ソースごとに、記録の最後の受信の時刻・その記録が作られた時刻・今からの分、生存信号を別の行で、端末ごとの判定の行（位置のソースの最も新しい記録が 15 分以内に作られて届いていれば `追いついた`、無ければ `判定できない`、ほかは `まだ`）を出す。記録の中身は出さない。
  `crates/installer` に口 `last-received` を足す（昇格して設定を読み、`ashiato-server last-received` を呼んで出力をそのまま窓に出す）。
  試験（`crates/server/src/st64_tests.rs`。テスト用 DB、今の時刻は引数で固定する）: `// Scenario: 端末とソースごとに、最後に届いた時刻と作られた時刻を出す`・`// Scenario: 位置の最も新しい記録が 15 分以内に作られて届いていれば、追いついた`・`// Scenario: 位置の最も新しい記録が 15 分より前なら、まだ`・`// Scenario: 位置の記録が無い端末は、判定できない`・`// Scenario: 最後に届いた時刻を出しても、何も書かない`（記録の表と `access_log` の件数の前後）。
  インストーラの試験（`st64_last_received_`）: 口が昇格の命令と `ashiato-server last-received` の命令を組む
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st64_ && test "$(cargo test -p ashiato-server st64_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st64_last_received_ && test "$(cargo test -p ashiato-setup st64_last_received_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0 / `tools/check-offsite.sh` rc=0

## Task 10: 0.1.0 からの移り方を CI の Windows で予行する

- [ ] 10.1 新しい台本 `tools/release/owner-migration-rehearsal.sh`（D13。`--self-test` は偽の `ashiato-setup.exe` と収集アプリで段の順と確かめの論理を見る。`--list` は印の一覧）と、新しい CI の job `owner-migration-windows`（`windows-latest`。`de49710d1` を別の作業木に取り出してその木の `tools/release/package.sh windows` で 0.1.0 の zip を組み、キャッシュの鍵を `de49710d1` で固定する。今の木の試験の zip は `package-windows` の成果物を使う）:
  0.1.0 のサーバを入れて記録と原本を取り込み口へ入れ、0.1.0 の PC の収集アプリを送り先を止めて起こして未送信を積む → 手順書（Task 12）の段のとおりサーバを更新し、PC の収集アプリを入れ替え、送り先を戻す →
  `echo "== Scenario: 0.1.0 のサーバと PC の収集アプリから移しても、記録と原本と未送信を失わない"`（記録と原本の件数・積んだ未送信の件数がサーバに届く・自動起動の台本の実行ファイルの場所）・`echo "== Scenario: 移した後の PC には、署名ファイルの無い組み立てが入らない"`。
  結果（通ったか・更新か消して入れ直しか）を `premises.md` の P5・P6・P15 に書き、確かさを 4 に上げる。更新が通らなければ、design D11 の反転条件として手順書のサーバの段を「消して入れ直す」に替えてから通す（上流に返さなくてよい。defaults C6 が決めている）
  検証: `tools/release/owner-migration-rehearsal.sh --self-test` rc=0 / `bash -c 'f=.github/workflows/ci.yml; actionlint "$f" || docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:1.7.7 "$f"'` rc=0 / `bash -c 'grep -q "owner-migration-windows:" .github/workflows/ci.yml && grep -q "owner-migration-rehearsal.sh --list" .github/workflows/ci.yml'` rc=0 / 終了の条件: PR の CI の `owner-migration-windows` が緑（下流の手元では走らない）

## Task 11: 携帯の入れ直しをエミュレータで予行する

- [ ] 11.1 新しい段の台本 `tools/android-st64-reinstall.sh`（D14。ST58 の `android-st58-replace.sh` と同じ形。`--self-test` は `OK` の行の欠けた出力で落ちる）: debug の鍵の試験の組み立ての APK と、試験用の正式な鍵（使い捨て）で署名した同じ版番号より大きい APK を組む → 前者を入れて手元のサーバに設定し、位置（`adb emu geo fix`）・写真・アプリの利用を積んで送る → 手元のサーバで `ashiato-server last-received` を走らせ `追いついた` を見る →
  `echo "== Scenario: 鍵の違う版は、上書きでは入らない"`（`adb install -r` が断られ、前の版の `versionCode` のまま）→ `adb uninstall` → 後者を入れて設定し直す → `echo "== Scenario: 携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける"`（入れ直した後の位置の記録が別の端末の識別子で届く）。
  写真とアプリの利用が読み直されて重ならないこと（同じ内容の記録の件数が増えない）を見て、`premises.md` の P11・P12・P16 に結果を書き、確かさを 4 に上げる（P16 が外れたら D10 の判定を上流へ返す）
  検証: `scripts/quiet-run emu -- tools/android-st64-reinstall.sh` rc=0（台本の中で段ごとの印を照らし、1 つでも欠ければ落ちる） / `tools/android-st64-reinstall.sh --self-test` rc=0

## Task 12: 文書

- [ ] 12.1 新しい手順書 `docs/owner-migration.md`（D11（仮）・D12・D16（仮））: 移す前の控え（`last-received` の出力と記録の件数）→ サーバ（ラベル付きの zip と署名ファイルを落とし、インストーラで更新。通らなければ「アプリと機能」で消して入れ直す）→ PC の収集アプリ（0.1.x を止め、新しい zip と署名ファイルを同じフォルダに展開し、`--install-autostart`、起こす。古い zip を消す）→ 携帯（`last-received` で `追いついた` を見てから消し、正式な鍵の APK を入れて設定し直す。受け入れた欠けを書く。写真の原本の送り直し）→ 移した後の確かめ。付録に携帯の鍵を照らす 3 行。
  `docs/release.md`: PC の署名の鍵を作って公開鍵を入れる順（最初の本物のラベルの前）・鍵を替える・漏れたとき（D3（仮））・§7 を手順書へ向ける 1 行に置き換える。`docs/install.md` と `docs/collector-setup.md`: 署名ファイルを zip と一緒に落とす・止まったときの文。
  `docs/handoff/ST63.md`: 入れ替えが署名ファイルを運ぶこと・署名ファイルの名前は更新の確認の候補にしない（D7）。`docs/handoff/ST60.md`: Linux のサーバに入れる口を作るとき、同じ守りと署名ファイルの行を足す（D2 の反転条件）。
  台本 `tools/check-owner-migration-doc.sh`（`--self-test` つき）: `echo "== Scenario: 手順書は、サーバ・PC の収集アプリ・携帯の順で、携帯は追いついたことを見てから消す"`（段の見出しの順と、携帯の段で `last-received` が消す手順より前にあることを見る）
  検証: `tools/check-owner-migration-doc.sh` rc=0 / `tools/check-owner-migration-doc.sh --self-test` rc=0 / `bash -c 'grep -q "owner-migration.md" docs/release.md && grep -q "label-key.sh new" docs/release.md && grep -q "ashiato-label-" docs/install.md && grep -q "ashiato-label-" docs/collector-setup.md && grep -q "ashiato-label-" docs/handoff/ST63.md && grep -q "ST64" docs/handoff/ST60.md'` rc=0

## Task 13: 全体

- [ ] 13.1 Scenario の印の突き合わせと、作業場の検査
  検証: `python3 scripts/check_scenarios.py . st64-unlabeled-guard-and-owner-migration` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` rc=0 /
  `bash -c 'tools/check-offsite.sh && tools/check-updater-deps.sh && tools/check-contract-version.sh && tools/check-licenses.sh && tools/check-secrets.sh && tools/check-no-time-server.sh'` rc=0

## 人間の確認待ち（確認バッチ。PR の CI が緑になった後）

Scenario ではない —— 機械が全部の Scenario を見る。ここは本物の画面と端末で、結果は確認バッチが `premises.md` に書く。本人の機器は移さない（Q6）。

- [ ] 14.1 **止まった通知が読めるか**: 何も入っていない Windows Sandbox に試験の zip のサーバを入れた後、署名ファイルを外した PC の収集アプリを起こし、通知に版と「ラベルを一度も付けていない組み立てなので収集を始めません」と理由が出て、何をすればよいか（署名ファイルを zip と同じフォルダに置く）が読めるかを見る。続けて署名ファイルの無いサーバの zip のインストーラを走らせ、窓の文が読めるかを見る
  > 物理: device —— CI の Windows の runner は対話の無いセッションで、通知が画面にどう出るかは見えない（試験は通知の仕組みを呼んだことまで見る）
