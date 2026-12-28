# CH44 実装タスク — インストーラが更新係に状態の置き場の update フォルダの読みを付けている違反を直す

読む順: `deep.md`（Q1・Q2 と問いの検査の指摘の返し先）→ `premises.md` → `proposal.md` → `design.md` → `specs/distribution/spec.md` → このファイル → `docs/changes/CH44.md`。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。件数つきの検証は `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く。

**Windows の本物の icacls の確かめは、下流の手元（WSL）では走らない。** PR の CI の `install-windows`（`update-check-install.sh`・`update-apply-install.sh`）が見る。
下流の手元の検証は、(a) 命令を組む関数の Linux の `cargo test`、(b) `x86_64-pc-windows-gnu` への `cargo clippy`、(c) 台本の `--self-test` の 3 つで閉じる。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: インストーラが更新の置き場に付ける権限は、更新係を名指さない`）、bash は `echo '== Scenario: …'`（`update-apply-install.sh` は場面の名前の一覧と先頭の `# Scenario:` の行）。
  印の名前は spec の `#### Scenario:` と**一字一句合わせる**（`scripts/check_scenarios.py` が突き合わせる）
- **この change の Scenario**: distribution の MODIFIED の Requirement に足した 4 本（`前の版が付けた更新係の読みは、版を上げる更新で消える`・`前の版が付けた更新係の読みは、同じ版の走らせ直しで消える`・
  `インストーラが更新の置き場に付ける権限は、更新係を名指さない`・`更新係の項目を消す命令は、更新の置き場があり更新係が登録されているときだけ組まれる`）。MODIFIED で写した既存の 5 本は文を変えていない（印は今の場所のまま）
- **本人の決定（下流は変えない）**: CH43 の深掘り Q5（2026-12-16）「別の change で直し、CH43 は待つ」。この change の Q1・Q2 は答え待ちで、推奨（Q1 同じ版の走らせ直しでも消す／Q2 判定の 1 行を CH43 と同じ字面で入れる）で書いた。
  **Q1・Q2 に依る部分には【Q1】【Q2】の印を付けた**（design の「答えに依る部分」の表）。印の無い部分は答えに依らない。仮の決定 D2〜D4・D6 の反転条件は design
- **名前は統一する**: 消す命令を組む関数 `commands::updater_cleanup_commands`（引数は `layout`・更新の置き場が本物のフォルダか・更新係が登録済みか。命令 0 本か 1 本を返す）、
  試験の名前の接頭辞 `ch44_`、CI の場面の名前は spec の Scenario の名前のまま
- **更新の置き場の権限のうち、更新係のほかは変えない**: Administrators と SYSTEM の `(OI)(CI)M`、サーバと DB のサービスの `(OI)(CI)RX`、`/inheritance:r`。更新係の置き場（`C:\ProgramData\ashiato-updater`）の権限・状態の置き場のほかの置き場の権限・`repair`・`rollback`・更新係のプログラム（`crates/updater`・`crates/update-check`）に触れない
- **`tools/release/update-check-install.sh` は 249 行の判定の 1 行だけ**を CH43 のブランチと同じ字面にする（【Q2】design D4）。ほかの行・自己試験は触らない（CH43 が持つ）
- **状態の置き場の判定（`tools/release/install-check.sh`）を更新の置き場まで広げない**（design Non-Goals。review/deep.md R5）
- **触ってよいのは** `crates/installer/src/{commands,main,lib}.rs`・`tools/release/update-apply-install.sh`・`tools/release/update-check-install.sh`・`docs/install.md`・`docs/changes/CH44.md`・`openspec/changes/ch44-updater-no-state-read/**`
- **長いコマンドは `scripts/quiet-run`**

## Task 1: インストーラが更新係の項目を付けず、既に付いた項目を消す

- [x] 1.1 `crates/installer/src/commands.rs` の `update_directory_acl_command` から更新係の項目と引数 `updater_registered` を外す（design D1）。
  `crates/installer/src/main.rs` の 2 つの呼び出し（初回と `update_install_attempt`）から `service_exists(..)` の引数を外す（引数を外すと `main.rs` が組めなくなるので同じ項目で直す。review/spec.md R2）。
  `updater_cleanup_commands(layout, update_dir_is_real, updater_registered)` を足す: 2 つとも真のときだけ `icacls <状態の置き場>\update /remove:g *<更新係の SID> /L` の 1 本を返し、それ以外は空（design D2（仮）。`/T` を付けない）。
  `crates/installer/src/lib.rs` の `st58_update_directory_acl_names_updater_only_when_registered` を、次の試験に置き換える:
  `ch44_update_directory_acl_never_names_updater`（`// Scenario: インストーラが更新の置き場に付ける権限は、更新係を名指さない`。正式版と開発版の `Layout` で、付ける命令に更新係の SID（開発版は `ashiato-updater-dev` の SID）が無く、
  サーバと DB の SID は `(OI)(CI)RX`、Administrators と SYSTEM は `(OI)(CI)M` のまま）と、
  `ch44_updater_cleanup_removes_only_updater_from_update_directory`（`// Scenario: 更新係の項目を消す命令は、更新の置き場があり更新係が登録されているときだけ組まれる`。2 つとも真なら 1 本で、対象は `<状態の置き場>\update` の 1 つ・名指すのは更新係の SID だけ・`/remove:g` で `/T` が無い。どちらかが偽なら 0 本。正式版と開発版）。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup ch44_ && test "$(cargo test -p ashiato-setup ch44_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0
  検証: `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
  検証: `bash -c 'grep -n "pub fn update_directory_acl_command(layout: &Layout) -> SetupCommand" crates/installer/src/commands.rs'` rc=0（付ける命令が更新係の登録を引数に取らない）
- [x] 1.2 `crates/installer/src/main.rs` に関数 `remove_updater_from_update_directory(layout, trace)` を置く。更新の置き場が本物のフォルダか（`symlink_metadata` で、`ensure_real_directory` と同じ見方）と `service_exists(layout.updater_service)` を読んで
  `commands::updater_cleanup_commands` を `run_all` で走らせる。design D2（仮）の 3 か所で呼ぶ: 初めてのインストールの `update_directory_acl_command` の直後、
  `update_install_attempt` の `update_directory_acl_command` の直後、【Q1】`if !fresh` の分岐の更新係の登録と権限（`updater_acl_commands`）の後（`setup_updater` が偽でも呼ぶ）。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup'` rc=0（既存の試験が通る）
  検証: `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
  検証: `bash -c 'test "$(grep -c "remove_updater_from_update_directory(" crates/installer/src/main.rs)" -ge 4'` rc=0（定義の 1 つと呼び出しの 3 つ）
  絞った検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup ch44_'` rc=0

## Task 2: 更新係の否定の判定を、競合で見逃さない形にする（【Q2】design D4）

- [x] 2.1 `tools/release/update-check-install.sh` の `echo '== Scenario: 更新係のアカウントは状態の置き場を読めない'` の次の行を、CH43 のブランチと同じ字面
  `  ! windows_icacls 'C:\ProgramData\ashiato' /T | grep -Fi 'NT SERVICE\ashiato-updater' >/dev/null || die '状態の ACL に更新係がある'` にする。ほかの行は変えない。
  検証: `bash -c 'b=$(git merge-base origin/main HEAD) || exit 1; test "$(git diff -U0 "$b" -- tools/release/update-check-install.sh | grep -cE "^[-+][^-+]")" -eq 2'` rc=0（1 行だけを替えた）
  検証: `bash -c 'grep -nE "grep -Fi .NT SERVICE.ashiato-updater. >/dev/null [|][|] die" tools/release/update-check-install.sh && ! grep -nE "grep -Fqi .NT SERVICE.ashiato-updater" tools/release/update-check-install.sh'` rc=0
  検証: `tools/release/update-check-install.sh --self-test` rc=0

## Task 3: 既に付いた項目が更新と走らせ直しで消えることを、Windows の CI の更新の試験で見る（design D3（仮））

- [x] 3.1 `tools/release/update-apply-install.sh` に場面を 2 つ足す（先頭の `# Scenario:` の行・`scenario_names`・`run_windows_check` の版の選び方・`run_scenario` の前準備・`assert_scenario_result` の判定）:
  `前の版が付けた更新係の読みは、版を上げる更新で消える`（0.0.2 → 0.0.3）と【Q1】`前の版が付けた更新係の読みは、同じ版の走らせ直しで消える`（0.0.2 → 0.0.2。`run_windows_check` で `scenario_new="$old_zip"`）。
  前準備は、前の版を入れた後・2 回目のインストーラの前に `icacls C:\ProgramData\ashiato\update /grant "NT SERVICE\ashiato-updater:(OI)(CI)(RX)" /L` をかけ、
  `icacls C:\ProgramData\ashiato /T` に更新係の行があることを確かめる（無ければ「前準備で項目を付けられない」で落ちる）。観測として、前と後の `icacls C:\ProgramData\ashiato /T` の更新係の行を trace に残す。
  判定は rc=0・後の観測に `NT SERVICE\ashiato-updater` の行が無い（`grep -Fi … >/dev/null` の否定の形。`grep -q` を使わない）。あわせて更新の置き場の権限で `assert_update_acl` も走らせる（Scenario の文は前の 2 つだけを言う。サーバと DB の読みは既存の Scenario「サーバのアカウントは、更新の途中の印を書けない」が持つ）。
  `--self-test` が場面の名前と印の数を突き合わせているなら、それも通す。
  検証: `tools/release/update-apply-install.sh --self-test` rc=0
  検証: `bash -c 'out=$(tools/release/update-apply-install.sh --list) || exit 1; for n in "前の版が付けた更新係の読みは、版を上げる更新で消える" "前の版が付けた更新係の読みは、同じ版の走らせ直しで消える"; do grep -Fx -- "$n" <<<"$out" >/dev/null || { echo "場面が無い: $n"; exit 1; }; done'` rc=0

## Task 4: 文書と範囲の確かめ

- [x] 4.1 `docs/install.md` の更新の節に 1 行: この change を含む版より前の版のインストーラで入れ直す（更新し直す）と、更新の置き場に更新係の読みがまた付き、次にこの版以降で入れ直せば消える（design D6（仮））。
  検証: `bash -c 'grep -n "更新係の読み" docs/install.md'` rc=0
- [x] 4.2 Scenario の印が揃い、触ったファイルが Global Constraints の中だけであることを確かめる。
  検証: `python3 scripts/check_scenarios.py . ch44-updater-no-state-read` rc=0
  検証: `./openspec/changes/ch44-updater-no-state-read/check-scope.sh` rc=0

  （訂正 2026-12-17: 検証の入口を「bash -c 'base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; if printf "%s\n" "$files" | grep -vE "^(crates/installer/src/(commands|main|lib)\.rs|tools/release/update-(apply|check)-install\.sh|docs/install\.md|docs/changes/CH44\.md|openspec/changes/ch44-updater-no-state-read/|docs/briefs/CH44|\.superpowers/|$)"; then echo "範囲の外に触れた"; exit 1; fi'」から上の入口に。受け入れ条件は変えない。理由: CH44 review R3・R4 の処置で申し送り docs/handoff/CH43.md を足した（settle の規則が求める置き場）。旧コマンドの許可の一覧にこれが無く、いまの HEAD で「範囲の外に触れた」で rc=1 になる（CH44 review R8）。新しい台本は同じ比べに docs/handoff/CH43.md を足しただけ 実証: evidence.jsonl 2026-12-17T09:57:54+00:00 FAIL。承認: machine: evidence.jsonl 2026-12-17T09:58:09+00:00 PASS。記録: plan-corrections.md）
## 人間の確認待ち（確認バッチ）

物理の理由の付いたものだけ。Scenario は上の Task と PR の CI が見る。

- [ ] 5.1 この change の PR の CI で、`chain`・`package-windows`・`install-windows` が緑になる。`install-windows` は、Task 2 の判定（新しく入れた PC）と Task 3.1 の 2 つの場面（既に項目が付いた PC）を本物の Windows で走らせる。
  `install-windows` が Task 3.1 で「下のファイルに更新係の項目が残る」で赤になったら、design D2（仮）の反転条件のとおり `/T` を付けて走らせ直す。
  AI が CI の記録で確かめる。済みの条件:
  `gh run view <run> --json jobs --jq '[.jobs[]|select(.name=="chain" or .name=="package-windows" or .name=="install-windows")|.conclusion]|(length==3 and all(.=="success"))'` が `true`
  > 物理: deploy —— Windows の icacls は PR の CI の runner でだけ走る
- [ ] 5.2 本番の PC にこの change を含む版を入れた後（更新か【Q1】同じ版の走らせ直し）、`icacls C:\ProgramData\ashiato /T` に `NT SERVICE\ashiato-updater` の行が無く、
  `icacls C:\ProgramData\ashiato\update` にサーバと DB のサービスの読みが残っている。AI がインストールの後の記録（本人が貼った icacls の出力か、配布の後の観測）で確かめる
  > 物理: deploy —— 本番の PC に前の版が付けた項目は、配布の後でしか見られない
