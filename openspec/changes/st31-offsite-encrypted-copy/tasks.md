# ST31 実装タスク — 暗号化した写しを拠点外へ送る

読む順: `deep.md`（**本人の答え Q1〜Q19**。Q12〜Q14 は第 2 回、Q15・Q16 は第 3 回、Q17 は第 4 回、Q18 は第 5 回、Q19 は第 6 回）→ このファイル → `specs/data-durability/spec.md` → `specs/distribution/spec.md` → `specs/data-sensitivity/spec.md` → `design.md` → `premises.md`（`premise-checks/` の台本）→ `CLAUDE.md`。

**前提**: requires の ST30（`st30-daily-weekly-backup`）は archive 前。下流が gate を通った SHA を、下流の入口が取り込む（`python3 scripts/story_deps.py included ST31 ST30` rc=0 を確かめてから始める）。この Story は ST30 の組・目録・保持・状態の API の実装の上に積み、ST30 の Scenario の試験を書き換えない。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

**拠点外の試験は、本物の機器でなく使い捨ての rest-server に送る**（defaults.md C9）。Task 1 の `tools/st31-offsite-env.sh up` が、docker で rest-server 0.14.0 を起こし、Linux の restic を `tools/release/restic.lock` の指紋で取ってきて、試験が読む環境（`ASHIATO_TEST_RESTIC`・`ASHIATO_TEST_REST_URL`・`ASHIATO_TEST_REST_DATA`）を `$TMPDIR/st31-offsite.env` に書く。試験はこの環境が無ければ**落ちる**（飛ばさない）。
**Windows で管理者の権限が要る確かめ（資格情報ストア・サービスの起こし直し・ACL）は、下流の手元では走らない。** Windows の CI の job `install-windows` が `tools/release/install-check.sh` で見る（Task 10）。下流の手元は、命令を組む純粋な関数の Linux の `cargo test`・`x86_64-pc-windows-gnu` への `cargo clippy`・`install-check.sh --self-test` で閉じる。**本物の Windows の通しの完了の証跡は、PR の head の CI で `install-windows` が緑になること**（Q17。merge gate が全 workflow の緑を待つ）。本人の Windows 機での確認は merge 前に求めない（本人の別の場所の機器への到達は 12.1 に残る）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: …`）、bash は `echo "== Scenario: …"`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change の Scenario**: `data-durability` の ADDED 79 本・`data-sensitivity` の MODIFIED で足した 3 本・`distribution` の ADDED 33 本、計 **115 本に ST31 が印を置く**。全部このファイルのどこかの Task が名指しする。
  MODIFIED で本文をそのまま写した Scenario（`data-sensitivity` の 2 本は ST28、`distribution` の `backup-dir` の 15 本は ST30）の印は、それぞれの Story が持つ。**消さない**
- **本人の決定（下流は変えない）**: Q1 拠点内の暗号化の切り替えは拠点内の組に効き、拠点外はいつも暗号化する / Q2 保管先は本人の別の場所の機器 / Q3 restic を同梱して 1 つの保管庫へ送る / Q4 12 か月より前の写しを消す / Q5 本文ごと消した記録が消す前の写しに残ることを受け入れる（消し直しは ST32）/ Q6 鍵は機械が作り、紙に書き写して確かめる / Q7 毎週の完全だけを送る / Q8 サーバに消す権限を持たせる / Q9 費用が上限を越えても送り続ける / Q10 状態の API とログだけ（画面の帯と通知は足さない）/ Q11 いつでも送り、昼は速さを絞る / Q12 控えた保管庫が見えないときは作り直さずに送りを止め、本人の確かめ（`offsite-repo new`）を待つ / Q13 拠点内の暗号化で状態の置き場に置く平文は DB の写しだけ（原本と書庫は読みながら暗号化して置き場へ直に書く。送るときに組の全部を解く D19 はその代償） / Q14 時計が先へ進んだ回（PC を 2 日を超えて止めた回を含む）の守りは、その回の前後で 12 か月の境目をまたぐ写しだけに当て、重ねて延ばさない / Q15 時計が 12 か月未満だけ先へ狂ったまま送り続けた間に、境目をまたがなかった写しが狂った分だけ早く外れることを受け入れる（D23 の数え方・延ばす日数は P から J までの日数 − 1 日・1 つの写しに 1 回・時計が戻れば減らし、戻った知らせを取りこぼしても組の通し番号の並びと先の日付の写しから見つける）/ Q16 保管先の URL を替えたとき、元の保管庫の場所と手で消す案内を示す（D24。控えを外すサブコマンド `offsite-repo new`・控えは保管先の URL と組）/ Q17 Windows の資格情報ストア・ACL・サービスの起こし直しは、PR の CI の `install-windows` の緑を完了の証跡にする（本人の Windows 機での確認は merge 前の必須にしない）/ Q18 時計が先へ進んだ回の守り（Q14・Q15・D23）を、予定実行から拠点外送信まで本番の経路で効かせる（ST30 の時計の判断・1 つ前に取りにいった回の始まりの時刻を知らせに載せ、`clock_jumps` は ST30 の状態のファイル `backups\status.json` から読む）。この直しより前に消えた写しは戻らないことを受け入れる。/ Q19 拠点内の暗号化を切っている（既定）間の完全の組は、状態の置き場（C:）の `offsite\staging` へ写さずに組の置き場から直に送る（D26）。暗号化した組は Q13・D19 のまま C: に解いてから送る。衛星に渡した記録の台帳は DB の物理の写しから外せず、保管は 0 円なので拠点外に載せる。
  仮: D22（暗号化を入れたまま鍵が無い回は既定の置き場に平文）・D1（rest-server）・D2（私設網のIP アドレスの範囲）・D6（既定は切る・前の組は書き換えない）・D8（昼 1,024 KiB/s）・D10（`--max-unused 0`）・D11（12 分の 1 の読み戻し）・D13（`spawn.rs`）・D14（restic の lock と OSV）・D18（電気代は数えない）・D19（暗号化した組は解いてから送る。Q13 の代償）
- **名前は統一する**: 設定の鍵 `ASHIATO_OFFSITE_URL`・`ASHIATO_OFFSITE_PASSWORD`・`ASHIATO_BACKUP_ENCRYPT`・`ASHIATO_OFFSITE_DAY_LIMIT_KIB`・`ASHIATO_OFFSITE_ALLOWED_NETS`・`ASHIATO_OFFSITE_YEN_PER_GB_MONTH`、資格情報ストアの名前 `ashiato/offsite-key`、引き継ぎのファイル `settings\offsite-key.handoff`、鍵の指紋のファイル `offsite\key.json`、サーバの状態 `offsite\state.json`・`offsite\cache`・`offsite\staging`、拠点内の一時の写し `backups\staging`、組の印 `encryption.json`、スナップショットの印 `set=<組の名前>`・`part`・`full`・`pg=17`、機械の名前 `ashiato`、インストーラのサブコマンド `offsite-key new|enter`・`offsite-repo new`（引き継ぎのファイル `settings\offsite-repo-new.request`）・`offsite-key new --replace <場所>`・`offsite-dest <場所>|off`・`backup-encrypt on|off`・`backup-decrypt <組> <出力>`、道具 `tools/release/restic.lock`・`tools/release/restic.sh`・`tools/st31-offsite-env.sh`、サーバの部品 `crates/server/src/spawn.rs`・`crates/server/src/offsite/`、状態の API の欄 `offsite`
- **秘密（暗号化の鍵・ rest-server のパスワード）を、端末の出力（`offsite-key new` の 1 回を除く）・ログ・状態の API ・命令の引数・試験の期待値の出力・組・拠点外の写しに出さない**（restic へは子プロセスの環境 `RESTIC_PASSWORD` と rest-server の URLの環境にだけ渡す）
- **ST30 を壊さない**（壊してはいけないもの）: ST30 の Scenario の試験は書き換えずに緑のまま。拠点内の暗号化を切っている間の組の形は ST30 と 1 バイトも変えない。送る仕事は ST30 のロックを握らない
- **新しい Rust の依存は `age`（拠点内の暗号化）・`hkdf`（鍵から age の鍵を作る）の 2 つまで**（D5）。`tools/check-licenses.sh` に通す。網の依存（`reqwest` など）を足さない。restic の起こし方は `spawn.rs` だけ（D13）
- **`unsafe` は書かない**（作業場の `unsafe_code = "forbid"`）。資格情報ストアの呼び出しは `windows` crate の安全な包みか、既にある Windows の部品の形に合わせる。`unsafe` が要るなら、ST55 の `crates/winsvc` と同じく別の crate に閉じ込め、その判断を `design.md` の D4 の下に 1 行で書く
- **試験の差し込み（`ASHIATO_OFFSITE_TEST_*`: 名前解決・時計・送りを止める所）は試験の組み立てでだけ読み、配る組み立て（`ASHIATO_RELEASE=1`）には入れない**
- **長いコマンドは `scripts/quiet-run`**（cargo test）。試験の名前の接頭辞は `st31_`。サーバの試験は `crates/server/src/st31_tests.rs`・`crates/server/src/st31_offsite_tests.rs`（`lib.rs` の他の `*_tests` と同じ形）、インストーラの試験は `crates/installer/src/` の `#[cfg(test)]`
- 縦串・書き換え禁止・偽データの節は Story ごとの新しいファイル（`tools/smoke.d/` など）に置き、共有の台本の本体に書き足さない

## Task 1: restic を版と指紋で固定し、試験の rest-server を用意する

- [x] 1.1 `tools/release/restic.lock`（D14）: Windows（`restic_0.18.1_windows_amd64.zip`）と Linux（`restic_0.18.1_linux_amd64.bz2`）の `url_windows=`・`url_linux=` と `sha256_windows=`・`sha256_linux=`（GitHub の release から 1 回落として `sha256sum` で控える）・`version=0.18.1`・許諾の文の場所。Windows の CI の試験（Task 10.2）だけで使う rest-server（`rest-server_0.14.0_windows_amd64.zip`）の `url_rest_server_windows=`・`sha256_rest_server_windows=` も同じ lock に置く（配布物には入れない）。`tools/release/restic.sh`: `fetch <windows|linux> <置き場>`（指紋を比べ、違えば rc≠0 で「指紋が違う」）・`--self-test`（偽の zip と、指紋を差し替えた lock で `// Scenario: restic の指紋が違えば組まない` の印つきで rc≠0 と「指紋が違う」を見る）
  検証: `tools/release/restic.sh --self-test` rc=0 / `bash -c 'grep -cE "^sha256_(windows|linux|rest_server_windows)=[0-9a-f]{64}$" tools/release/restic.lock | grep -qx 3'` rc=0
- [x] 1.2 `tools/st31-offsite-env.sh`（`up` / `down` / `--self-test`）: `restic.sh fetch linux` で restic を取り、docker で rest-server 0.14.0 を `--private-repos` とパスワードの表で起こし（番号は `tools/ports.sh` の割り当てに足す。並走する worktree と被らない形）、環境を `$TMPDIR/st31-offsite.env` に書く。`--self-test` は起こして `restic init`・`backup`・`snapshots` が通り、`down` で container と置き場と `$TMPDIR/st31-offsite.env` が消えることを見る
  検証: `tools/st31-offsite-env.sh --self-test` rc=0
- [x] 1.3 許諾と脆弱性: `tools/licenses/` の表と全文に restic（BSD 2 条項）を足す。`tools/check-vulns.sh` に restic の版の問い合わせ（OSV の Go の module `github.com/restic/restic`。D14）を足し、自己検査に `// Scenario: 脆弱性の検査が restic の版を見る`（既知の脆弱性を持つ版として偽の答えを返す差し込みで、restic の名前と版を挙げて落ちる）を置く。依存を変えたら AGENTS.md の「依存の脆弱性」に従う
  検証: `tools/check-vulns.sh --self-test` rc=0 / `tools/check-licenses.sh` rc=0

## Task 2: 子プロセスを起こす部品を 1 つにし、検査で守る

- [x] 2.1 `crates/server/src/spawn.rs`（D13）: 起こしてよい実行ファイルを列挙型（PostgreSQL の道具・ restic）で持ち、列挙型からだけ `Command` を組む。`migrate_backup.rs` の `pg_dump` と、ST30 が足した PostgreSQL の道具の起こし方をここへ寄せる（ST30 の試験は書き換えない。寄せると ST30 の試験が変わるなら D13 の反転条件に従い、検査の除外に足して `design.md` の D13 の下に 1 行書く）。
  試験: `// Scenario: 子プロセスを起こす部品は、一覧の実行ファイルしか起こさない`（`curl` を渡すと起こさずに誤り）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st31_spawn_ && test "$(cargo test -p ashiato-server st31_spawn_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0
- [x] 2.2 `tools/check-offsite.sh` に、試験でないコード（`*_tests.rs`・`testdb.rs`・`tests/` を除く `crates/server/src` と、サーバが依る workspace の部品。`crates/build-stamp` の組み立てのときの `git` の補助だけを名前で例外に置く）で `Command::new` / `process::Command` を `spawn.rs` の外に見つけたら、そのファイルの名前を示して落ちる検査を足す。crate の名前の一覧の検査はそのまま残す。冒頭の「暗号化されたバックアップの restic を足す Story は…」の注記を、restic を `spawn.rs` から起こす形に書き直す。
  `--self-test` に `// Scenario: 子プロセスの検査は、部品の外で起こすコードを見つける`（`echo "== Scenario: …"`）、本番の走りに `// Scenario: サーバのコードで子プロセスを起こすのは 1 つの部品だけ` と、既にある `サーバは拠点外へ書き出す部品を持たない` の確かめが続けて通ること
  検証: `tools/check-offsite.sh --self-test` rc=0 / `tools/check-offsite.sh` rc=0

## Task 3: 鍵をサーバの資格情報ストアに入れる（サーバの側）

- [x] 3.1 `crates/server/src/offsite/key.rs`（D4）: 鍵の形（Crockford の base32 の 32 文字。区切りと大文字・小文字を除いて読む）・作り方（OS の暗号の乱数 160 ビット）・指紋（SHA-256 の先頭 8 文字）・置き場（Windows: 資格情報ストア `ashiato/offsite-key`、`CRED_PERSIST_LOCAL_MACHINE`。Linux の開発と試験: 状態の置き場の権限を絞ったファイル）・起動のときの引き継ぎ（`settings\offsite-key.handoff` を見つけたら置き場に入れ、読み戻して合えばファイルを消す。合わなければファイルを残してログに `key_import_failed`）。入れた後と起動のときに鍵を読めたら指紋を `offsite\key.json` に書き、読めなければ消す（インストーラはここで鍵の有無と指紋を見る）。
  鍵を作る関数と読む関数はインストーラと共有する（同じ crate に置くか、小さな共有の部品にする。インストーラに網の依存を入れない）。
  試験（Linux）: `// Scenario: 鍵は 32 文字で、紛れる文字を持たない`・引き継ぎのファイルの取り込みと消し方・読み戻しが合わないとファイルを残すこと（印は置かず、下支え）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server st31_key_ && test "$(cargo test -p ashiato-server st31_key_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0 / `cargo clippy -p ashiato-server --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0

## Task 4: インストーラのサブコマンド（鍵・保管先・拠点内の暗号化・解く口・消す・repair）

- [x] 4.1 `offsite-key new` / `offsite-key new --replace <場所>` / `offsite-key enter`（D4・D15・D17）: 鍵を示す → 紙に書くもの（鍵・ rest-server の URL・機器の置き場所と PC なしで機器に入る手立てを書く欄・`docs/backup-restore.md`）と自宅の外に置くことを示す → 3 回まで打ち直しを確かめる → 引き継ぎのファイル（ACL はサービスのアカウントと管理者だけ）に置き、サーバを起こし直し、ファイルが消えて `offsite\key.json` の指紋が合うのを待つ。対話できない端末では作らない。既に鍵があれば `new` を断る。
  命令を組む純粋な関数と、打ち直しの比べ方を Linux で試す: `// Scenario: 打ち直しが 3 回合わなければ、鍵を渡さない`・`// Scenario: 対話できない端末では鍵を作らない`・`// Scenario: 鍵を示す前後に、紙に書くものと置き場所が示される`・`// Scenario: 鍵が既にあれば、new は断る`・`// Scenario: 鍵は設定のファイルとログと命令の引数に出ない`（命令の記録 `ASHIATO_SETUP_TEST_TRACE=1` を鍵の値で探す）。
  Windows の通し（Task 10 の `install-check.sh`）: `打ち直した鍵が合えば、サーバが鍵を持ち、引き継ぎのファイルは残らない`・`紙の鍵を打ち込むと、サーバが同じ鍵を持つ`・`鍵を替えると保管先も新しい保管庫になり、前の保管庫の場所が示される`
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st31_key_ && test "$(cargo test -p ashiato-setup st31_key_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` rc=0
- [x] 4.2 `offsite-dest <場所>` / `offsite-dest off`・`backup-encrypt on|off`（D15・D24）: 場所の形の確かめ・パスワードを打ち込ませる・`server.json` を読み直して自分の項目だけを書く（ST59 の後はサーバも書く）・サーバを起こし直す・ rest-server へ繋がない。`offsite-dest <場所>` は書いた後に `offsite\state.json` を読み（Task 4.4 と同じ読み方。書かない）、控えた id があって控えた URL が新しい URL と違えば、控えた URL と「元の保管庫へは送らず、12 か月より古い写しも外さない。要らなければ機器で手で消す」を示す（Q16。控えが無い・同じ URL なら示さない）。`backup-encrypt on` は `offsite\key.json` で鍵の有無を見て、暗号化していない組が残る置き場の場所を示す。
  Linux の試験: `// Scenario: 形の違う場所は設定しない`・`// Scenario: 保管先を設定する口は rest-server へ繋がない`（命令の記録に rest-server への接続も restic も無い）・`// Scenario: 保管先を設定すると、紙に書く場所と rest-server の手順の場所が示される`・`// Scenario: 保管先の URL を替えると、元の保管庫の場所と手で消す案内が示される`・`// Scenario: 控えた URL と同じ場所を設定し直すと、元の保管庫の案内は出ない`・`// Scenario: 保管先を外した後に別の URL を設定しても、元の保管庫の場所と手で消す案内が示される`・`// Scenario: 控えた保管庫が無ければ、保管先を設定しても元の保管庫の案内は出ない`（どれも試験の置き場に `settings\server.json` と `offsite\state.json` を置き、出力の文を見る。`server.json` の前の URL でなく控えた URL と比べることを見分ける）・`// Scenario: 鍵が無ければ、拠点内の暗号化を入れない`・`// Scenario: 拠点内の暗号化を切れる`・`// Scenario: 走らせ直しでは、拠点内の暗号化の印は変わらない`。
  Windows の通し（Task 10）: `保管先を設定すると、設定に場所とパスワードが入り、サーバが起き直す`・`保管先を外しても、保管庫は残る`・`鍵があれば、拠点内の暗号化を入れられる`
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st31_dest_ && test "$(cargo test -p ashiato-setup st31_dest_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0
- [x] 4.3 消す・走らせ直す・更新・`repair` の出力と設定の扱い（D16）: `uninstall` の出力に保管庫の場所と手で消す案内、資格情報ストアに触れない、走らせ直しと更新で `ASHIATO_OFFSITE_*`・`ASHIATO_BACKUP_ENCRYPT` を変えない、`repair` の案内。ST61 が書き換えている更新の Requirement の手順そのものには触れない。
  Linux の試験（命令を組む関数）: `// Scenario: repair で設定を作り直すと、保管先の設定し直しを示す`。
  Windows の通し（Task 10）: `消すときに保管庫の場所が示され、保管庫は残る`・`消して入れ直すと、同じ鍵で続けて送る`・`更新しても、拠点外の設定は変わらない`
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st31_lifecycle_ && test "$(cargo test -p ashiato-setup st31_lifecycle_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0
- [x] 4.4 `offsite-repo new`（D3・D24。distribution の「本人はインストーラのサブコマンドで、控えた拠点外の保管庫を外し、新しい保管庫へ送らせられる」）: 管理者の確認は 1 回。`offsite\state.json` を読んで控えた id と保管先の URL を得る（無ければ「控えた保管庫は無い」と示して何も変えず rc=0）。あれば引き継ぎのファイル（ACL はサービスのアカウントと管理者だけ）を置き、サーバを起こし直し、ファイルが消えて控えが無くなったのを待ってから、前の保管庫の場所と、「元の保管庫が後で見えるようになったら送りは `repo_mismatch` で止まり、もう一度 `offsite-repo new` を走らせると元の保管庫へ送る。走らせ直したときは見えなかった間に新しく作った保管庫が残る（要らなければディスクを外したときに機器で手で消す）。元の保管庫が要らなければ機器で手で消す」を示す（Q16 で直した文。D24）。rest-server へ繋がない。
  Linux の試験（命令を組む純粋な関数）: `// Scenario: 控えた保管庫が無ければ、何も変えない`（命令の記録に rest-server への接続も restic も無い）。
  Windows の通し（Task 10）: `控えた保管庫を外すと、サーバの控えが無くなり、前の保管庫の場所が示される`
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st31_repo_new_ && test "$(cargo test -p ashiato-setup st31_repo_new_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0

## Task 5: restic を起こす部品と、送る先の確かめ

- [x] 5.1 `crates/server/src/offsite/restic.rs`（D1・D12）: `spawn.rs` から restic を起こす（`RESTIC_PASSWORD` と rest-server の URLのパスワードは子プロセスの環境にだけ。機械の名前 `ashiato`・cache は `offsite\cache`・`--json`）。終了コードと JSON の決まった欄だけを読み、標準誤りの本文は捨てて失敗の種類（D12 の対応）に写す。`unlock`（止まった送りのロック）を送りの前に走らせる。
  試験（Task 1 の rest-server）: `// Scenario: restic の引数にパスワードと鍵が無い`・`// Scenario: 止まった送りのロックは、次の送りの前に外れる`（restic を止めてロックを残し、次の送りと prune が通る）
  検証: `bash -c 'tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test -p ashiato-server st31_restic_ ; rc=$?; tools/st31-offsite-env.sh down; [ $rc = 0 ] && test "$(cargo test -p ashiato-server st31_restic_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0
- [x] 5.2 `crates/server/src/offsite/target.rs`（D2・D3）: 既定の範囲は `crates/server/src/offsite/nets.rs` の定数だけに置き、そのパスを `tools/check-private.allow` に足す（試験は IP アドレスを定数から作り、字面を書かない）。名前を引いてIP アドレスの全部が許した範囲に入るかを見る（名前解決は差し込める形）・初めて繋ぐと保管庫を作り id を保管先の URL と組にして `offsite\state.json` に控える（URL が控えと違えば初めて繋ぐのと同じ）・id が違えば `repo_mismatch`・控えた id があって保管庫が無ければ（restic の終了コード 10。premises P15）作らずに送りを止め、控えを変えず `repo_missing`（1 時間後に試し直し、元の保管庫が戻ればそこへ送る。D3・Q12）・起動のときに `settings\offsite-repo-new.request` があれば控えを外してログに 1 行残し、ファイルを消す（D24）。
  試験: `// Scenario: 私設網の外のIP アドレスには送らない`・`// Scenario: 私設網の中のIP アドレスには送る`・`// Scenario: 名前の 1 つでも私設網の外を指せば送らない`・`// Scenario: 初めて繋ぐと保管庫を作り、id を控える`・`// Scenario: 別の保管庫を指していれば送らない`・`// Scenario: 保管庫が見えなければ作り直さずに送りを止め、repo_missing を残す`・`// Scenario: 見えなかった保管庫が戻れば、元の保管庫へ送る`・`// Scenario: 控えを外した後は、保管庫が無ければ新しく作って送る`・`// Scenario: 保管先の URL を替えると、新しい場所に初めて繋ぐのと同じに扱う`
  検証: `bash -c 'tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test -p ashiato-server st31_target_ ; rc=$?; tools/st31-offsite-env.sh down; [ $rc = 0 ] && test "$(cargo test -p ashiato-server st31_target_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` rc=0

## Task 6: 拠点内の組の暗号化と、解く口

- [x] 6.1 ST30 の組を取る流れに、拠点内の暗号化を足す（D5・D6）: 入れている間は DB の写しだけを `backups\staging\<組の名前>\db` に写して `pg_verifybackup` を済ませ、ファイルごとに age で暗号化して組の置き場に書き、原本と書庫の写しは平文の写しをどこにも置かず、元の置き場のファイルを読みながら暗号化して組の置き場の `.part` に直に書き（読みながら数えた平文の SHA-256 と大きさを目録に載せ、読み戻しの確かめもこの値と比べる。Q13）、`encryption.json` を置き、暗号化した目録を ST30 と同じ名前（`manifest.json`）で最後に書き（D5。前の版へ戻したとき「目録はあるが読めない組」として残るため。試験で名前を固定する）、一時の写しを消す。共有は暗号化した後のファイルどうし（同じ鍵の指紋のときだけ）。増分の元の目録は前の組が暗号化してあれば一時の場所へ解いて渡す。空きの見込みに、状態の置き場のドライブの分として DB の写しの大きさを足す（組の全部ではない）。切っている間は ST30 の流れのまま（1 バイトも変えない）。
  premises.md の P13 を、この Task の試験の結果で確かさ 4 に上げて書き直す。
  試験: `// Scenario: 既定では、拠点内の組は暗号化しない`・`// Scenario: 暗号化を入れると、組の中に平文が無い`・`// Scenario: 暗号化した組の置き場に、暗号化する前の写しが書かれない`・`// Scenario: 状態の置き場の空きが組より小さくても、DB の写しの分があれば暗号化した完全が取れる`（空きの見え方を差し込む）・`// Scenario: 暗号化した毎週の完全も、変わらない原本を前の完全と共有する`・`// Scenario: 暗号化した組の増分を順に組み直すと、取った時点の DB になる`・`// Scenario: 暗号化を入れても、前に取った組はそのまま残る`・`// Scenario: 暗号化していない組の次の増分は、暗号化して取れる`・`// Scenario: 暗号化を切っても、暗号化した組は残り、次の組から暗号化しない`・`// Scenario: 鍵の無い組は、鍵が無ければ読めない`・`// Scenario: 暗号化して書いたファイルが壊れていれば、組は取れた回にならない`・`// Scenario: 前の組の暗号化した原本が壊れていれば、共有せずに写す`・`// Scenario: 暗号化した完全に依る平文の増分も組み直せる`・`// Scenario: 暗号化を入れたまま鍵を読めない回は、既定の置き場に暗号化せずに取る`・`// Scenario: 鍵が無くても、暗号化した組は保持で消える`。
  書いた後の読み戻しの確かめ・共有の前の確かめ・`encryption.json` の平文の欄（保持が鍵なしで走る）・鍵が無い回の既定の置き場（D22）を入れる。暗号化を切っている間は `encryption.json` を置かない
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st31_local_enc_ && test "$(cargo test -p ashiato-server st31_local_enc_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` rc=0 /
  ST30 を壊していないこと: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ && test "$(cargo test -p ashiato-server st30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo test -p ashiato-server st31_local_enc_'` rc=0
- [x] 6.2 `ashiato-setup.exe backup-decrypt <組> <出力>`（distribution の「本人は紙の鍵で、暗号化した拠点内の組を解ける」）: 紙の鍵を打ち込ませ、`encryption.json` の指紋と比べ、合えば出力に ST30 の組の形で書く。組のフォルダは書き換えない。
  試験（Linux。Task 6.1 で作った暗号化した組の材料を使う）: `// Scenario: 紙の鍵で解いた組は、暗号化しない組と同じ形になる`・`// Scenario: 違う鍵では解かない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-setup st31_decrypt_ && test "$(cargo test -p ashiato-setup st31_decrypt_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0

## Task 7: 送る仕事（区切り・速さ・ST30 との繋ぎ目）

- [x] 7.1 `crates/server/src/offsite/sender.rs`（D7・D8・D19・D20）: ST30 の回が終わるたびの知らせ（組の種類・確かめの結果・その回の時計の判断・その回と 1 つ前に取りにいった回の始まりの時刻。D20）を受け、完全の組が取れて確かめが通った回だけ最新の完全を送る。時計の判断は全部の回で Task 8.1 の控えに渡す。区切り（DB・2 GB までの区切り・全体）の写しで確定させ、全体が確定したら `part` を外す。止まった後は確定した区切りの次から。昼は `--limit-upload`、時間帯をまたぐときは次の区切りから。暗号化した組は `offsite\staging` に解いてから送る。新しい完全が取れたら・送っている組が消えたら最新へ移る。ST30 のロックを握らない。保管先か鍵が無ければ `not_configured`。失敗は 1 時間空けて試し直す。
  試験（Task 1 の rest-server と ST30 の組の材料）: `// Scenario: 確かめの通った完全の組が拠点外の保管庫に届く`・`// Scenario: 保管庫の中に記録の平文が無い`・`// Scenario: 増分の組は拠点外へ送らない`・`// Scenario: 日曜以外に取れた完全も送る`・`// Scenario: 確かめの通らなかった完全は送らない`・`// Scenario: 拠点内の暗号化を切っていても、拠点外の写しは暗号化されている`・`// Scenario: 拠点外の写しに設定のファイルと鍵が無い`・`// Scenario: 保管先が無ければ送らず、未設定と出す`・`// Scenario: 鍵がサーバに無ければ送らず、未設定と出す`・`// Scenario: 送り終える前に次の完全が取れたら、新しい組を送る`・`// Scenario: 送っている組が拠点内の保持で消えたら、最も新しい完全を送る`・`// Scenario: 送っている間も増分の組が取れ、記録を受け取る`・`// Scenario: 機器に届かなくても、拠点内の組は取れる`・`// Scenario: 止まった送りは、確定した区切りを送り直さない`・`// Scenario: 全体のスナップショットが確定したら区切りのスナップショットは残らない`・`// Scenario: 昼は速さを絞って送る`・`// Scenario: 夜中は速さを絞らずに送る`・`// Scenario: 8:00 をまたぐと、次の区切りから絞る`・`// Scenario: 失敗した回は 1 時間空けて試し直す`・`// Scenario: 拠点内の暗号化を入れていても、送った写しは元の中身と合い、2 回目は重複の除去が効く`・`// Scenario: 拠点内の回の空きが足りなければ、拠点外の一時の写しを消して拠点内の組を取る`・`// Scenario: 落ちた後に残った拠点外の一時の写しは、次の起動で消える`・`// Scenario: 送った写しに DB の大きな版の印が付く`・`// Scenario: 送りをやめた組の区切りのスナップショットは、次の組が確定したときに外れる`。
  一時の写しと restic の手元の目録を ST30 の空きの見込みに数え、拠点内の回を先にする（D19）。スナップショットに `pg=17` の印（D21）。
  区切りの大きさは試験の組み立てでだけ小さくできる（`ASHIATO_OFFSITE_TEST_PART_BYTES`）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test -p ashiato-server st31_send_ ; rc=$?; tools/st31-offsite-env.sh down; [ $rc = 0 ] && test "$(cargo test -p ashiato-server st31_send_ -- --list 2>/dev/null | grep -c ": test$")" -ge 24'` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && cargo test -p ashiato-server st31_send_ -- --test-threads=1; rc=$?; tools/st31-offsite-env.sh down; exit $rc'` rc=0

## Task 8: 送った後の確かめと 12 か月の保持

- [x] 8.1 `crates/server/src/offsite/retention.rs`（D9・D10・D11）: 全体のスナップショットの後に `check --read-data-subset <k>/12`。終了コード 3 は写しを外して `source_unreadable`。確かめが通ったら、組の時刻から 12 か月前の同じ日より前の `full` のスナップショットを id で外し（最後に送れたスナップショットを除く・`clock_behind`・時計が先へ進んだ回の守り（D9・D23: 境目をまたぐ写しだけを、P から J までの日数 − 1 日だけ遅らせて比べる。J の回の送りでも外す仕事は走らせる。時計が狂ったまま送り続けた間に早く外れるのは Q15 で受け入れた振る舞いで、守りを広げない）・`future_snapshot`）、`prune --max-unused 0`。保管庫の外に触れない。
  試験（Task 1 の rest-server。写しの時刻は `--time` で作る）: `// Scenario: 送った後に保管庫の確かめが走る`・`// Scenario: 確かめが通らなければ送れたと数えない`・`// Scenario: 読めないファイルがあった送りは外され、送れたと数えない`・`// Scenario: 12 か月より前の写しは消える`・`// Scenario: 消した写しだけが持っていた中身は保管庫から消える`・`// Scenario: 最後に送れたスナップショットは、古くても消えない`・`// Scenario: 前に送れた組より古い組の回は消さない`・`// Scenario: PC を止めた後は、境目をまたぐ写しだけが止めた日数の分だけ長く残る`・`// Scenario: 時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない`・`// Scenario: 前の回の守りだけで残っている写しは、次に PC を止めても延びない`・`// Scenario: 時計が戻ったら、守りで足す日数も戻る`・`// Scenario: 時計が先へ狂ったまま送り続けると、境目をまたがなかった写しは狂った分だけ早く外れる`・`// Scenario: 時計が戻った知らせを取りこぼしても、組の通し番号の並びから戻ったことを見つけて足す日数を戻す`・`// Scenario: 時計が戻った知らせも拠点内の組も無くても、先の日付の写しから戻ったことを見つけて足す日数を戻す`・`// Scenario: 先の日付のスナップショットは残り、ほかの古いスナップショットは消える`・`// Scenario: 保管庫の外のファイルは消さない`・`// Scenario: 12 か月前の同じ日のスナップショットは残る`・`// Scenario: 12 か月前に同じ日が無ければ、その月の末日を境目にする`・`// Scenario: 機器の空きが足りなくても、新しいスナップショットを外して空きを作らない`（rest-server の手前に 507 を返す差し込み）。
  時計が先へ進んだ回の控え（`offsite\state.json` に件ごとの J の日付・P の日付・J の時点の置き場の印ごとの最後の通し番号・延ばす日数・減らした戻り。D23。平日の増分の回の `clock_ahead` も Task 7.1 の知らせから受け、起動のときに ST30 の `status.json` の `clock_jumps` から控えに無い件を足す。時計が戻った回の知らせで延ばす日数を減らし、知らせを取りこぼしたときは、送る回と起動のときに拠点内の組を通し番号の順に並べて前の組より前の時刻の組から、送る回に保管庫の先の日付の写しから戻りを見つけて減らす（同じ戻りで 2 回減らさない。送る回の中では組の並びを先に見る。組の通し番号で見つけた戻りは組で、先の日付の写しで見つけた戻りはその写しの id で見分け、先の日付の写しは件にまだ減らした戻りが無いときだけ使う）。守る写しが無くなった件は消す）を入れる
  検証: `bash -c 'tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test -p ashiato-server st31_retention_ ; rc=$?; tools/st31-offsite-env.sh down; [ $rc = 0 ] && test "$(cargo test -p ashiato-server st31_retention_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'` rc=0

## Task 9: 状態の API の拠点外の欄とログ

- [x] 9.1 `GET /backup-status` に `offsite` を足す（D12・D18）。ST30 の欄は変えない。月の費用の見込み・100 円を越えるか・鍵の指紋・拠点内の暗号化の印。ログは 1 回 1 行・決まった語。`docs/openapi.json` を `src/bin/openapi.rs` から作り直す。
  試験: `// Scenario: 送れた後に状態を読むと、最後に送れた組と保管庫の大きさが出る`・`// Scenario: 送っている途中は、送っている組と確定した区切りの数が出る`・`// Scenario: 拠点外の失敗の状態とログは決まった語だけを持つ`・`// Scenario: 拠点外の失敗は、拠点内の最後の失敗に入らない`・`// Scenario: 単価が 0 円なら、月の費用の見込みは 0 円`・`// Scenario: 見込みが 100 円を越えても送り続ける`・`// Scenario: 拠点外の回は、ログに 1 行ずつ残る`・`// Scenario: 違うパスワードでは auth_failed になる`・`// Scenario: 古いスナップショットを消す仕事が失敗すると prune_failed になり、送れた組は数える`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test -p ashiato-server st31_status_ ; rc=$?; tools/st31-offsite-env.sh down; [ $rc = 0 ] && test "$(cargo test -p ashiato-server st31_status_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` rc=0 / `tools/check-openapi.sh` rc=0 / `tools/check-log-private.sh` rc=0

## Task 10: 配布物・Windows の通し・文書

- [x] 10.1 配布物に restic を入れる: `tools/release/package.sh windows` が `restic.sh fetch windows` で取って `restic\restic.exe` に置き、許諾の一覧に載せる。`tools/release/install-check.sh` に `// Scenario: 配布物に restic と許諾の文がある` を足す
  検証: `tools/release/install-check.sh --self-test` rc=0
- [x] 10.2 Windows の CI の job `install-windows`（`tools/release/install-check.sh`）に ST31 の通しを足す。rest-server は同じ runner の中で rest-server の Windows の実行ファイルを起こす（私設網の範囲の確かめは、試験の組み立ての `ASHIATO_OFFSITE_ALLOWED_NETS=127.0.0.0/8` で loopback を許す）。鍵の打ち直しは試験の組み立てで標準入力から流せる形にする（配る組み立ては端末でなければ断る）。
  通しで印を置く: `打ち直した鍵が合えば、サーバが鍵を持ち、引き継ぎのファイルは残らない`・`紙の鍵を打ち込むと、サーバが同じ鍵を持つ`・`鍵を替えると保管先も新しい保管庫になり、前の保管庫の場所が示される`・`保管先を設定すると、設定に場所とパスワードが入り、サーバが起き直す`・`保管先を外しても、保管庫は残る`・`鍵があれば、拠点内の暗号化を入れられる`・`消すときに保管庫の場所が示され、保管庫は残る`・`消して入れ直すと、同じ鍵で続けて送る`・`更新しても、拠点外の設定は変わらない`・`控えた保管庫を外すと、サーバの控えが無くなり、前の保管庫の場所が示される`
  検証: `tools/release/install-check.sh --self-test` rc=0 / `tools/release/install-check.sh --check-coverage openspec/changes/st31-offsite-encrypted-copy` rc=0（本物の通しは PR の CI の `install-windows` が見る。merge gate が CI の緑を見る）
- [x] 10.3 文書: `docs/install.md`（rest-server を本人の機器で起こす手順・紙に書く欄（機器の置き場所・PC なしで機器に入る手立て）・`--private-repos` とパスワードの表・保管庫をごみ箱やスナップショットの外に置く・サブコマンド・消すときの案内・状態の API に `repo_missing` が出たときの確かめ方（機器のディスク・rest-server の URL パスを見る。元の保管庫が戻れば何もしない。機器を入れ替えた・初期化したなら `offsite-repo new`。Q12）・ST31 より前の版へ戻したときの暗号化した組の扱い（design の Migration Plan））、`docs/backup-restore.md`（紙に書くもの・火事の後に PC なしで写しを開く 2 つの道・暗号化した拠点内の組を `backup-decrypt` で解いてから ST30 の手順で組み直す・紙を失ったとき）。`tools/requirements_brief.py` の FR-69 の 1 行要約を「拠点内のバックアップの暗号化は設定で切り替えられる（拠点外はいつも暗号化）」に直す（整合の確認 C13）
  検証: `bash -c 'grep -q "offsite-key" docs/install.md && grep -q "offsite-repo new" docs/install.md && grep -q "backup-decrypt" docs/backup-restore.md && grep -q "拠点内のバックアップの暗号化" tools/requirements_brief.py'` rc=0 / `python3 scripts/check_chain.py .` rc=0
- [x] 10.4 Linux の CI（`.github/workflows/ci.yml` の `rust` の job）で、`./tools/tmp-leak-check.sh rust` の前に `tools/st31-offsite-env.sh up` を走らせて `$TMPDIR/st31-offsite.env` の値を `$GITHUB_ENV` に写し、終わりに `down` する。ST31 の試験は受け口が無ければ落ちるので、これが無いと CI が赤になる
  検証: `bash -c 'grep -q "st31-offsite-env.sh up" .github/workflows/ci.yml && grep -q "st31-offsite-env.sh down" .github/workflows/ci.yml'` rc=0

## Task 11: 全体の確かめ

- [x] 11.1 Scenario の印が全部あり、全体の試験が通る
  検証: `python3 scripts/check_scenarios.py . st31-offsite-encrypted-copy` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test --workspace ; rc=$?; tools/st31-offsite-env.sh down; exit $rc'` rc=0 / `cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0

## Task 13: Windows の通しを CI の `install-windows` の緑で閉じられるようにする（Q17）

本人の答え Q17（deep.md 第 4 回）: Windows の資格情報ストア・ACL・サービスの起こし直しは、PR の head の CI で `install-windows` が緑になることを完了の証跡にする。本人の Windows 機での確認は merge 前に求めない。Task 10.2 は `--self-test` と `--check-coverage` で `[x]` になったが、本物の通しは一度も走っておらず、review/code.md R11 は今の木で落ちる箇所（`install-check.sh` の拠点内の暗号化の設定の比べ方、`repo_missing` の状態を書く経路）を挙げている。この Task は、CI の初回の通しが ST31 の理由で落ちないように、通しの台本を今のサーバとインストーラに合わせる。Windows の実地は手元で走らないので、本物の通しの結果は merge gate が待つ CI の緑で見る（この Task の検証には含めない）。

- [x] 13.1 `tools/release/install-check.sh` の ST31 の通し（Task 10.2 で印を置いた 10 本）を、今のコードと突き合わせて直す: (a) 設定の値の比べ方を、インストーラが `server.json` に書く形とサーバの `load_settings` が読む形に合わせる（R3・R11 の `ASHIATO_BACKUP_ENCRYPT`）、(b) `status.json` の `repo_missing` を見る手順が、本番の送る経路（R1 の配線の後の `Sender`）が書く状態と一致するかを確かめ、ずれていれば台本の側を直す（サーバの振る舞いと spec は変えない）、(c) `.github/workflows/ci.yml` の `changes` の `windows` の出口が ST31 の触るパス（`crates/`・`tools/release/`）で `true` になり、`install-windows` が飛ばされずに `install-check.sh` を配布 zip へ走らせ、`--list` との照合にかけることを確かめる。直せない食い違い（サーバの振る舞いを変えないと通らない）が見つかったら、直さずに理由を書いて止める
  検証: `tools/release/install-check.sh --self-test` rc=0 / `tools/release/install-check.sh --check-coverage openspec/changes/st31-offsite-encrypted-copy` rc=0 / `bash -c 'grep -q "crates/" <(grep -n "windows=true" .github/workflows/ci.yml) && grep -q "install-check.sh package/package-windows-release" .github/workflows/ci.yml && grep -q "install-check.sh --list" .github/workflows/ci.yml'` rc=0 / `cargo clippy -p ashiato-server -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0

## Task 14: 時計が先へ進んだ回の守りを、予定実行から拠点外送信まで通す（Q18）

本人の答え Q18（deep.md 第 5 回）: 既決の守り（Q14・Q15・D23）を実装して送信を続ける。review/code.md R27 のとおり、本番で `Sender` に知らせを渡すのは `crates/server/src/backup/mod.rs` の 1 か所だけで、いつも `ClockDecision::Normal`・`previous_started_at: None` を渡し、組が取れた回にしか知らせない。取りこぼしを補う `retention.rs` の `status_jumps` は状態の置き場の根の `status.json` を読み、ST30 の状態のファイル（`BackupConfig::status_file()`。`<根>/backups/status.json`、開発の組み立ては `status-dev.json`）を読まない。単体の保持の試験は `ClockDecision::Ahead` を直に渡すので、この配線を通らない。spec と D9・D20・D23 の振る舞いは変えない（約束は既にある。届いていないだけ）。

- [x] 14.1 本番の経路をつなぐ（D20・D23）: (a) ST30 の回が終わるたびに（平日の増分の回・取れなかった回も。D20）、その回の時計の判断（`clock_ahead` / `clock_behind` / 通常）と、その回と 1 つ前に取りにいった回の始まりの時刻を、ST30 の実装が持つ値から `BackupNotice` に載せて `Sender` に渡す。送るのは今と同じく完全の組が取れて確かめが通った回だけで、時計の判断は全部の回で Task 8.1 の控えに渡す。(b) `status_jumps` は ST30 の `status_file()` と同じ場所を読む（チャンネルの違いも同じに扱う。場所を 2 か所に書かず、ST30 の `BackupConfig` から得る）。(c) 試験は `crates/server/src/st31_offsite_tests.rs` に `st31_wiring_clock_` の接頭辞で置き、`Sender` を直に呼ばず予定の仕事（ST30 の回を取る入口）から通す: 時計を 1 年先へ進めた回の完全を予定の仕事で取ると、Scenario「時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない」の値で境目をまたぐ写しが保管庫に残る・平日の増分の回の `clock_ahead` が `offsite\state.json` の控えに載る（送りは起きない）・送りより前に ST30 が `backups/status.json` に書いた `clock_jumps` の件が、起動のときに控えに足される・時計が戻った増分の回の知らせで延ばす日数が減る。それぞれに対応する spec の `// Scenario:` の印を置く（Task 8.1 の印は消さない）。ST30 の Scenario の試験は書き換えない
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test -p ashiato-server st31_ ; rc=$?; tools/st31-offsite-env.sh down; [ $rc = 0 ] && test "$(cargo test -p ashiato-server st31_wiring_clock_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct30 -- cargo test -p ashiato-server st30_'` rc=0 / `python3 scripts/check_scenarios.py . st31-offsite-encrypted-copy` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && cargo test -p ashiato-server st31_wiring_clock_ -- --test-threads=1; rc=$?; tools/st31-offsite-env.sh down; exit $rc'` rc=0

## Task 15: 暗号化していない組を、状態の置き場へ写さずに送る（Q19）

本人の答え Q19（deep.md 第 6 回）: 拠点内の暗号化を切っている（既定）間は、組の置き場から C: へ写さずに直に拠点外へ送る。暗号化した組は Q13・D19 のまま組の全部を C: に解いてから送る。review/code.md R83・R84 のとおり、今の `crates/server/src/offsite/sender.rs` は暗号化の有無に依らず `materialize` で組の全部を `offsite\staging` に写し、区切りも `.part-<n>` へ写してから送る。`enough_staging_space` も組の大きさを C: の空きに数える。spec（data-durability の「WHILE 拠点内の暗号化を切っている …」と Scenario「拠点内の暗号化を切っていれば、状態の置き場に組を写さずに送る」）と design D26 に合わせる。暗号化した組の送り方（D19）と、ほかの Scenario の振る舞いは変えない。

- [x] 15.1 `crates/server/src/offsite/sender.rs`（D26・D19・D7）: (a) 組の印 `encryption.json` が無いか暗号化していない組は、`offsite\staging` へ写さず、区切りは組の置き場の中のその区切りのファイルを restic に名指しして送り（区切りのための写しを作らない）、全体は組のフォルダを渡して送る。取り出したときの相対の場所は、暗号化した組と同じく組のフォルダからの相対の場所に揃える。(b) 空きの見込み（`enough_staging_space` と ST30 の空きの見込みへの数え方）は、暗号化していない組では restic の手元の目録の分だけを数える。(c) 暗号化した組は今のまま `offsite\staging` に解いてから送る（Task 7.1 の試験を書き換えない）。(d) 試験は `st31_send_direct_` の接頭辞で置き、`// Scenario: 拠点内の暗号化を切っていれば、状態の置き場に組を写さずに送る` の印を付ける: 状態の置き場の空きを組より小さく見せ（空きの見え方を差し込む）、1 つ目の区切りを送り終えた所で止め（`ASHIATO_OFFSITE_TEST_*` の止める所）、`offsite\staging` の下に組のファイルが無いことを見てから送りを終え、`no_space` にならず、全体のスナップショットから取り出したファイルの相対の場所と SHA-256 の一覧が組の DB の写し・原本の写し・書庫の写しの一覧と同じであること、止めた所で組のフォルダの中身（相対の場所・大きさ・SHA-256）が送る前と同じであることを見る。Task 7.1・8.1・14.1 の試験は緑のまま
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test -p ashiato-server st31_ ; rc=$?; tools/st31-offsite-env.sh down; [ $rc = 0 ] && test "$(cargo test -p ashiato-server st31_send_direct_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1 && test "$(cargo test -p ashiato-server st31_send_ -- --list 2>/dev/null | grep -c ": test$")" -ge 37'` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct30 -- cargo test -p ashiato-server st30_'` rc=0 / `python3 scripts/check_scenarios.py . st31-offsite-encrypted-copy` rc=0 / `cargo clippy -p ashiato-server --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && cargo test -p ashiato-server st31_send_ -- --test-threads=1; rc=$?; tools/st31-offsite-env.sh down; exit $rc'` rc=0

- [x] 15.2 `premises.md` の P5（送る量）の見込みに、動画の原本（CH30。年 10〜30 GB の見込み・過去の動画 0.79 GB）と衛星に渡した記録の台帳（ST45 Q5。年 約 48 GB の実測）を足し、1 年目 約 100〜120 GB・5 年目は数百 GB になりうると書き直す（出所: `docs/handoff/ST31.md` の 2 節・review/code.md R83・R84・deep.md Q19）。暗号化を切っている間は C: の一時の空きに効かず、入れている間は D19 の空きがこの大きさになることを 1 行添える
  検証: `bash -c 'grep -q "100〜120 GB" openspec/changes/st31-offsite-encrypted-copy/premises.md && grep -q "48 GB" openspec/changes/st31-offsite-encrypted-copy/premises.md'` rc=0

## 人間の確認待ち

- [ ] 12.1 本物の本人の機器（自宅の外）に rest-server を起こし、`offsite-key new`（紙に書き写す）→ `offsite-dest` → 次の毎週の完全が機器に届き、`GET /backup-status` の拠点外の欄が `ok` になることを見る。サーバのサービスのアカウントから私設網の中の機器へ届くか（premises P12 の Windows の部分）もここで分かる
  > 物理: device
