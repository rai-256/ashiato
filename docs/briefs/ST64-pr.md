# ST64 —— 札の無い組み立てを正式版の上に入れず、本人の PC と携帯を新しい形へ移す

change: `openspec/changes/st64-unlabeled-guard-and-owner-migration/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D2（仮）. 署名ファイルの中身: 番号・commit・Windows の 4 つの実行ファイルの SHA-256 と、それへの Ed25519 の署名
- D3（仮）. PC の署名の鍵は新しく作る Ed25519。秘密は承認の後の job に、公開鍵はリポジトリに置く（deep.md Q2 の答えに伴う）
- D4（仮）. 試験の組み立ては、試験用の環境変数で信じる鍵を 1 つ足す。試験の鍵は使い捨てで、リポジトリに置かない（defaults C2）
- D6（仮）. PC の収集アプリの守り: 起動のたびに、どの起動の引数でも、自分の実行ファイルを確かめる。何も入っていない PC でも確かめる（deep.md Q3。本人の答え・defaults C2・C5・review/spec.md R1）
- D11（仮）. 本人の機器を移す手順は手順書 1 枚 `docs/owner-migration.md`（defaults P2・`docs/handoff/ST64.md` の C9）
- D15（仮）. 入れ直した携帯が写真の原本を全部送り直すのを受け入れる（defaults P3）
- D16（仮）. 本人の携帯の署名の鍵は「分からない」として扱う（defaults P4・deep.md Q4 の補足）
- D19（仮）. 止めを外す引数（抜け道）を持たない（defaults C2・review/deep.md R12）
- D21（仮）. 鍵の読めない拒否は控えるが、判定に入れない（整合の確認 C5・review/spec.md R21）
- D22（仮）. 控えを書けない・消せなければ、その要求全体を 500 にする（review/spec.md R20）
- D23（仮）. 携帯が上限で捨てた記録の控えも、自動では消さない（整合の確認 K1・review/spec.md R23）
- D24（仮）. 控えは書き出さず、読み出す API も足さない
- D26（仮）. repair にも install と同じ署名ファイルの確かめを掛ける（review/code.md R11）
- D27（仮）. この Story の間に出た画面の依存の勧告は、この Story の中で互換の範囲で上げる（review/code.md R35）
- D28（仮）. 判定が `まだ` で位置の行が `先` の携帯も、手順書は消さずに時計を直して待たせる（review/code.md R44）
- D29（仮）. 定期起動で何もしない場合は、PC の収集アプリの守り（D6）より先に終わる（review/code.md R38・R45）

全 Task の ledger の `Ruling:`（逐語）:
- 全 Task の ledger の `Ruling:`（逐語）:
- Task 4: parked — F2・F15・F16・F17・F19・F20・F21・F22・F23（fix round 5 回で閉じない。指摘の本文は task-4-findings.md）— Ruling: 2026-12-14 本人が承認した (1')。判断は会話の AI の技術判断: 計画の Task の順の矛盾。Task 4 の検証（label-embed-check.sh の実地・CI の package-windows）が Task 7.1 の起動の守り（D6）を前提にしていた — 間違っていたときの費用: 持ち越した 9 件が final review / settle / Task 7 で拾われなければ、配る組み立ての署名の守りが欠けたまま merge gate に届く（CI の package-windows が赤なら merge gate が draft に戻す）
- - Ruling: F15（label-embed-check.sh:82。署名した zip の実行ファイルと起こす実行ファイルが違い SHA-256 が合わない）→ final review が読み settle で直す — 台本の誤りで、Task 7 の守りに依らず直せる — 費用: 残れば CI の package-windows が赤のまま（merge gate が止める）
- - Ruling: F20（label-embed-check.sh:87。配布物の置き場の zip を使い捨ての鍵の組み立てで上書きする）→ final review が読み settle で直す — 台本の誤りで、作業用の複製に対して行えば閉じる — 費用: 残れば上がる成果物（package-windows-release・release-package）が試験の鍵の実行ファイルに替わる。CI の赤では捕まらないので final review が見落とすと残る
- - Ruling: F21（label-embed-check.sh:87。/usr/bin/zip の直書き。windows-latest の Git Bash に zip が無い）→ final review が読み settle で直す — 台本の誤り — 費用: 残れば CI の package-windows が赤のまま
- - Ruling: F22（label-embed-check.sh:104。ASHIATO_CONFIG_FROM_ENV=1 の起動に設定の環境変数を渡していない）→ final review が読み settle で直す — 台本の誤り — 費用: 残れば正しい鍵の段が落ちて CI の package-windows が赤のまま
- - Ruling: F2（label-embed-check.sh:672。組んだ実行ファイルをその鍵と別の鍵の署名ファイルで起こして判定する形）→ Task 7 で直す — 実地で「止まる」を見るには 7.1 の起動の守り（D6）が要る。7.1 の検証に label-embed-check.sh の判定と終了の条件（package-windows が緑）を足した — 費用: Task 7 で閉じなければ CI の package-windows が赤（別の鍵の段で「通した」と落ちる）
- - Ruling: F16（main.rs:24。試験の組み立ても署名ファイルが無いと起動できない）→ Task 7 で直す（7.1 の守りを D6 どおり入れ、Task 5・7.2 で既存の試験を試験の鍵で通す）— 先に入った守りは外した — 費用: Task 7 の形を誤れば CI の collector-windows-runtime・install-windows が赤
- - Ruling: F17（main.rs:16。守りが D6 と違う形で先に入った）→ Task 7 で直す — 先に入った守り（main.rs の起動時の確認と official_state_dir）を外し、7.1 が D6 どおり入れる — 費用: 小さい（外した形はどの配布にも出ていない）
- - Ruling: F19（main.rs:17。init_logging の前倒しで定期起動が 2 回目の init で panic）→ Task 7 で直す — 先に入った守りを外して main.rs を merge-base の形に戻したので今は起きない。7.1 で守りを入れるときに再び起こさない — 費用: 7.1 で同じ誤りをすると定期起動が rc=101
- - Ruling: F23（main.rs:16。定期起動の「何もしない」判定より前に設定とログが走る）→ Task 7 で直す — 同上（今は merge-base の順）— 費用: 7.1 で同じ誤りをすると一度も収集していない PC に置き場とログができる
- Ruling: repair にも install と同じ署名ファイルの確かめを掛ける（design D26（仮）・review/code.md R11） — repair は最後に install を呼び、新しい番号なら更新・サーバの実行ファイルが無ければ写すので、守りを掛けないとラベルの無い組み立てが正式版の上に入る — 間違っていたときの費用: ラベルの無い組み立てで repair できない（ラベル付きの同じ番号の zip で repair すれば通る）

## Task

15 Task のうち、埋めた Task は 15 本。

残した項目:
- 15.1（人間の確認待ち（確認バッチが持つ））: 15.1 **止まった通知が読めるか**: 何も入っていない Windows Sandbox に試験の zip のサーバを入れた後、署名ファイルを外した PC の収集アプリを起こし、通知に版と「ラベルを一度も付けていない組み立てなので収集を始めません」と理由が出て、何をすればよいか（署名ファイルを zip と同じフォルダに置く）が読めるかを見る。続けて署名ファイルの無いサーバの zip のインストーラを走らせ、コンソールの文が読めるかを見る

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'scripts/quiet-run ct -- cargo test --workspace st64_label_ && test "$(cargo test --workspace st64_label_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` → rc=0（PASS・head b9ac740）
- 1.1 `tools/check-licenses.sh` → rc=0（PASS・head b9ac740）
- 1.1 `tools/check-vulns.sh` → rc=0（PASS・head b9ac740）
- 2.1 `tools/release/label-key.sh --self-test` → rc=0（PASS・head 2615df0）
- 2.1 `tools/release/check-artifacts.sh --self-test` → rc=0（PASS・head 2615df0）
- 2.1 `bash -c 'scripts/quiet-run ct -- cargo test --workspace st64_label_vectors && test "$(cargo test --workspace st64_label_vectors -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` → rc=0（PASS・head 2615df0）
- 2.1 `tools/check-secrets.sh` → rc=0（PASS・head 2615df0）
- 3.1 `tools/release/label.sh --self-test` → rc=0（PASS・head 44d7328）
- 3.1 `tools/release/check-guards.sh --self-test` → rc=0（PASS・head 44d7328）
- 3.1 `tools/release/check-guards.sh workflows` → rc=0（PASS・head 44d7328）
- 3.1 `bash -c 'f=.github/workflows/label.yml; actionlint "$f" || docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:1.7.7 "$f"'` → rc=0（PASS・head 44d7328）
- 4.1 `tools/release/package.sh --self-test` → rc=0（PASS・head 0eb3cc7）
- 4.1 `tools/release/check-artifacts.sh --self-test` → rc=0（PASS・head 0eb3cc7）
- 4.1 `bash -c 'tools/release/build.sh --self-test'` → rc=0（PASS・head 0eb3cc7）
- 4.1 `tools/release/label-embed-check.sh --self-test` → rc=0（PASS・head 0eb3cc7）
- 4.1 `bash -c 'grep -q "label-embed-check.sh" .github/workflows/ci.yml'` → rc=0（PASS・head 0eb3cc7）
- 4.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st64_keys_ && test "$(cargo test -p ashiato-setup st64_keys_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` → rc=0（PASS・head 0eb3cc7）
- 5.1 `tools/release/install-check.sh --self-test` → rc=0（PASS・head 6039c1e）
- 5.1 `tools/release/update-check-install.sh --self-test` → rc=0（PASS・head 6039c1e）
- 5.1 `tools/release/update-apply-install.sh --self-test` → rc=0（PASS・head 6039c1e）
- 5.1 `tools/release/soak-install.sh --self-test` → rc=0（PASS・head 6039c1e）
- 5.1 `bash -c 'test -d tools/tsukau && grep -rq -- "--test-build" tools/tsukau || grep -q "ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY" docs/handoff/CH21.md'` → rc=0（PASS・head 6039c1e）
- 6.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st64_guard_ && test "$(cargo test -p ashiato-setup st64_guard_ -- --list 2>/dev/null | grep -c ": test$")" -ge 14'` → rc=0（PASS・head c54bad1）
- 6.1 `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head c54bad1）
- 6.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup'` → rc=0（PASS・head c54bad1）
- 6.2 `tools/release/label-guard-install.sh --self-test` → rc=0（PASS・head c54bad1）
- 6.2 `bash -c 'grep -q "label-guard-install.sh --self-test" .github/workflows/ci.yml && grep -q "label-guard-install.sh --list" .github/workflows/ci.yml && test "$(tools/release/label-guard-install.sh --list | wc -l)" -ge 15'` → rc=0（PASS・head c54bad1）
- 7.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows st64_guard_ && test "$(cargo test -p ashiato-collector-windows st64_guard_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` → rc=0（PASS・head 88a14de）
- 7.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows'` → rc=0（PASS・head 88a14de）
- 7.1 `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head 88a14de）
- 7.1 `tools/release/label-embed-check.sh --self-test` → rc=0（PASS・head 88a14de）
- 7.1 `bash -c 'grep -q "run: tools/release/label-embed-check.sh \"" .github/workflows/ci.yml'` → rc=0（PASS・head 88a14de）
- 7.2 `cargo clippy -p ashiato-collector-windows --tests --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head 88a14de）
- 7.2 `bash -c 'test "$(grep -c "fn st64_" crates/collector-windows/tests/runtime_windows.rs)" -ge 4 && grep -q "\-lt 23" .github/workflows/ci.yml'` → rc=0（PASS・head 88a14de）
- 8.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows st64_update_ && test "$(cargo test -p ashiato-collector-windows st64_update_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head 269c58b）
- 8.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows st58_pc_ && test "$(cargo test -p ashiato-collector-windows st58_pc_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` → rc=0（PASS・head 269c58b）
- 8.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-update-check st64_asset_ && test "$(cargo test -p ashiato-update-check st64_asset_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` → rc=0（PASS・head 269c58b）
- 9.1 `tools/check-released-migrations.sh --self-test` → rc=0（PASS・head a9c6d59）
- 9.1 `tools/check-released-migrations.sh` → rc=0（PASS・head a9c6d59）
- 9.1 `tools/check-migrations.sh` → rc=0（PASS・head a9c6d59）
- 10.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st64_rejected_ && test "$(cargo test -p ashiato-server st64_rejected_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` → rc=0（PASS・head b685cef）
- 10.1 `tools/check-migrations.sh` → rc=0（PASS・head b685cef）
- 10.1 `tools/check-released-migrations.sh` → rc=0（PASS・head b685cef）
- 10.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server export_'` → rc=0（PASS・head b685cef）
- 10.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server app_role'` → rc=0（PASS・head b685cef）
- 10.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st64_last_received_ && test "$(cargo test -p ashiato-server st64_last_received_ -- --list 2>/dev/null | grep -c ": test$")" -ge 14'` → rc=0（PASS・head b685cef）
- 10.2 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st64_setup_last_received_ && test "$(cargo test -p ashiato-setup st64_setup_last_received_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` → rc=0（PASS・head b685cef）
- 10.2 `tools/check-offsite.sh` → rc=0（PASS・head b685cef）
- 11.1 `tools/check-owner-migration-doc.sh` → rc=0（PASS・head 04a5a59）
- 11.1 `tools/check-owner-migration-doc.sh --self-test` → rc=0（PASS・head 04a5a59）
- 11.1 `bash -c 'grep -q "owner-migration.md" docs/release.md && grep -q "label-key.sh new" docs/release.md && grep -q "ashiato-label-" docs/install.md && grep -q "ashiato-label-" docs/collector-setup.md && grep -q "ashiato-label-" docs/handoff/ST63.md && grep -q "ST64" docs/handoff/ST60.md'` → rc=0（PASS・head 04a5a59）
- 12.1 `tools/release/owner-migration-rehearsal.sh --self-test` → rc=0（PASS・head 326d61f）
- 12.1 `bash -c 'f=.github/workflows/ci.yml; actionlint "$f" || docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:1.7.7 "$f"'` → rc=0（PASS・head 326d61f）
- 12.1 `bash -c 'grep -q "owner-migration-windows:" .github/workflows/ci.yml && grep -q "owner-migration-rehearsal.sh --list" .github/workflows/ci.yml'` → rc=0（PASS・head 326d61f）
- 13.1 `scripts/quiet-run emu -- tools/android-st64-reinstall.sh` → rc=0（PASS・head 6e6c1fc）
- 13.1 `tools/android-st64-reinstall.sh --self-test` → rc=0（PASS・head 6e6c1fc）
- 13.1 `bash -c 'grep -q "android-st64-reinstall.sh" .github/workflows/ci.yml'` → rc=0（PASS・head 6e6c1fc）
- 14.1 `python3 scripts/check_scenarios.py . st64-unlabeled-guard-and-owner-migration` → rc=0（PASS・head 6e6c1fc）
- 14.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` → rc=0（PASS・head 6e6c1fc）
- 14.1 `bash -c 'tools/check-offsite.sh && tools/check-updater-deps.sh && tools/check-contract-version.sh && tools/check-licenses.sh && tools/check-secrets.sh && tools/check-no-time-server.sh && tools/check-migrations.sh'` → rc=0（PASS・head 6e6c1fc）
- 16.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st64_last_received_ && test "$(cargo test -p ashiato-server st64_last_received_ -- --list 2>/dev/null | grep -c ": test$")" -ge 21'` → rc=0（PASS・head b2bd0f1）
- 16.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo clippy -p ashiato-server --all-targets -- -D warnings'` → rc=0（PASS・head b2bd0f1）
- 16.2 `tools/check-owner-migration-doc.sh` → rc=0（PASS・head b2bd0f1）
- 16.2 `tools/check-owner-migration-doc.sh --self-test` → rc=0（PASS・head b2bd0f1）
- 16.2 `bash -c 'out=$(tools/check-owner-migration-doc.sh 2>&1); grep -qxF "== Scenario: 手順書の携帯の段は、判定できないときは消さずに、時計を直して起動し直してから待つ" <<<"$out"'` → rc=0（PASS・head b2bd0f1）
- 16.3 `python3 scripts/check_scenarios.py . st64-unlabeled-guard-and-owner-migration` → rc=0（PASS・head b2bd0f1）
- 16.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` → rc=0（PASS・head b2bd0f1）

## レビュー（`review/code.md`）

- 指摘 49 件（escalated 1・fixed 43・rejected 5）
- 処置の re-review: 7 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
