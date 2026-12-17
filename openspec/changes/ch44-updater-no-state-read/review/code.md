<!-- 処置の判定: re-review -->
# CH44 code-verify（作業ツリー: `feat/ch44-updater-no-state-read` @ 1fe75933e、base 3332fb441）

## 申告と実測

申告: tasks 6/8（`[x]` は 1.1・1.2・2.1・3.1・4.1・4.2 の 6 件。5.1・5.2 は人間の確認待ちで `[ ]`）。

| Task | 検証コマンド | 申告 | 実測 |
|---|---|---|---|
| 1.1 | `scripts/quiet-run ct -- cargo test -p ashiato-setup ch44_` ＋ `-- --list` が 2 本以上 | rc=0 | rc=0。lib の unittests で `ch44_update_directory_acl_never_names_updater`・`ch44_updater_cleanup_removes_only_updater_from_update_directory` の 2 本が走って ok（ログ `.superpowers/sdd/logs/20261217-182652-ct.log`）。`--list` は 2 本 → 一致 |
| 1.1 / 1.2 | `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | rc=0 | rc=0 → 一致 |
| 1.1 | `grep -n "pub fn update_directory_acl_command(layout: &Layout) -> SetupCommand"` | rc=0 | rc=0（commands.rs:1313）→ 一致 |
| 1.2 | `scripts/quiet-run ct -- cargo test -p ashiato-setup` | rc=0 | rc=0 → 一致 |
| 1.2 | `grep -c "remove_updater_from_update_directory(" main.rs` が 4 以上 | rc=0 | 4（定義 1023、呼び出し 1814・2818・2965）→ 一致 |
| 2.1 | `git diff -U0 <base> -- update-check-install.sh` の変更行が 2 | rc=0 | 2 → 一致 |
| 2.1 | `grep -Fi … >/dev/null || die` があり `grep -Fqi` が無い | rc=0 | rc=0 → 一致 |
| 2.1 | `tools/release/update-check-install.sh --self-test` | rc=0 | rc=0（`OK: update-check-install の self-test`）→ 一致 |
| 3.1 | `tools/release/update-apply-install.sh --self-test` | rc=0 | rc=0（`OK: update-apply-install の自己試験`）→ 一致 |
| 3.1 | `--list` に 2 つの場面の名前がある | rc=0 | 2 つとも有る → 一致 |
| 4.1 | `grep -n "更新係の読み" docs/install.md` | rc=0 | rc=0（install.md:78）→ 一致 |
| 4.2 | `python3 scripts/check_scenarios.py . ch44-updater-no-state-read` | rc=0 | rc=0（`scenarios: OK`）→ 一致 |
| 4.2 | 触ったファイルの範囲の検査 | rc=0 | rc=0 → 一致 |

検証コマンドはすべて申告どおり rc=0。ずれは「Scenario の主張」と「テストが観測しているもの」の間に 2 件（R1・R2）と、CH43 へ申し送る 1 件（R3）。

## 手 1: 固定値の再計算

`ch44_` の試験は SID を `commands::service_sid` で組み、直書きの期待値を持たない（実装と同じ関数で比べている）。そこで `service_sid` の計算を独立に確かめた:
Python（`hashlib.sha1(name.upper().encode("utf-16-le"))` を `<5I` で並べる）で `TrustedInstaller` を計算 → `S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464`。
これは Windows の既知の SID で、`lib.rs:569` の `st55_layout_service_sid_matches_windows_virtual_account_sid` が直書きしている値と一致する。
同じ計算で `ashiato-updater` = `S-1-5-80-2598144229-309838423-2735310072-1549084468-550510432`、`ashiato-updater-dev` = `S-1-5-80-781507852-…-2617414023`（正式版と開発版で違う SID）。不一致なし。

## 手 2: ガードをわざと壊す（どれも作業ツリーで壊して `git checkout` で戻し、`git status --porcelain` が壊す前と同じことを確かめた）

| 壊したもの | 走らせたもの | 結果 |
|---|---|---|
| `update_directory_acl_command` に更新係の `(OI)(CI)RX` を足し戻す（commands.rs:1323） | `cargo test -p ashiato-setup ch44_` | rc=101。`ch44_update_directory_acl_never_names_updater` が lib.rs:623 で落ちた |
| `updater_cleanup_commands` の条件を `&&` → `||`（commands.rs:1334） | 同上 | rc=101。`ch44_updater_cleanup_…` が lib.rs:654 で落ちた |
| 消す命令に `/T` を足す | 同上 | rc=101 |
| 消す命令の対象を `<状態の置き場>\update` → `<状態の置き場>` | 同上 | rc=101 |
| 消す命令にサーバと DB の SID を足す（`service_principal(server_service)`・`(db_service)`） | 同上 | **rc=0。2 本とも ok** → R1 |
| main.rs:2965（走らせ直しの呼び出し）を消す | 同上 ／ 1.2 の `grep -c … -ge 4` | cargo test は rc=0（main.rs は単体の試験の外）。grep の検査は rc=1 で落ちた。走らせ直しの振る舞いそのものは Windows の CI の場面だけが見る |
| update-apply-install.sh:425（走らせた後に更新係の行が残れば die）を消す | `update-apply-install.sh --self-test` | rc=1（`NG: 更新係の項目が残る trace が、残りの判定で落ちていない`） |
| 自己試験の trace の「走らせた後の観測」を空にする（icacls が何も出さなかったときの形） | `--self-test`（$TMPDIR の複製） | rc=1。ただし落ちた理由は同じ `NG: … 残りの判定で落ちていない` —— 空の観測は更新係の判定を**通った** → R2 |
| 観測の行（update-apply-install.sh:723）と判定（:419-425）を抜き出し、`icacls.exe` を「何も出さず rc=5」の stub にして PATH の先頭に置く | `set -Eeuo pipefail` の下で bash | rc=0。trace は `state-acl-after:` と `state-acl-after-end` だけで、判定を通った → R2 |
| update-check-install.sh:250 を `grep -Fqi`（直す前の字面）に戻す | 2.1 の grep の検証 ／ `update-check-install.sh --self-test` | grep の検証は rc=1 で落ちた。`--self-test` は rc=0（この行は自己試験の外。字面を守るのは 2.1 の grep だけ） |
| update-check-install.sh:250 の行を抜き出し、`windows_icacls`・`die` を stub にして `set -Eeuo pipefail` の下で走らせる | bash | stub が更新係の行（と 20000 行）を出す → rc=1（`die: 状態の ACL に更新係がある`）。何も出さず rc=0 → 通る。何も出さず rc=5 → **通る**（R3） |

## R1. 「消す命令が名指すのは更新係の SID だけ」を試験が観測していない（サーバ・DB の SID を足しても緑）
- 成果物: crates/installer/src/lib.rs:638-658（`ch44_updater_cleanup_removes_only_updater_from_update_directory`）/ crates/installer/src/commands.rs:1327-1342 / specs/distribution/spec.md の Scenario「更新係の項目を消す命令は、更新の置き場があり更新係が登録されているときだけ組まれる」
- 根拠: 消す命令の引数に `service_principal(layout.server_service)` と `service_principal(layout.db_service)` を足した複製で `scripts/quiet-run ct -- cargo test -p ashiato-setup ch44_` → rc=0、2 本とも ok。
  試験の「サーバを名指さない」の確かめは `!command.args.iter().any(|a| a.contains(layout.server_service))`（lib.rs:653-656）で、サービスの**名前**（`ashiato-server`）を探している。
  命令は SID（`*S-1-5-80-…`）で主体を渡すので、この否定は常に真になる。Scenario の THEN「名指すのは更新係の SID だけ」は観測されていない。
  壊れたときの実害は、更新の置き場からサーバと DB の読みが消えること（spec の「サーバと DB のサービスのアカウントの読み…は変えない」）。Windows の CI の新しい場面の `assert_update_acl` は拾うはずだが、単体の層の Scenario の担保は空
- kind: technical
- 提案: 引数の主体を数で固める（例: `command.args` のうち `*S-1-5-` で始まるものが `*{updater}` の 1 つだけ、または `command.args == [<update>, "/remove:g", "*{updater}", "/L"]` と全体を比べる）。名前の否定は SID で書き直す
- 処置: fixed 1.1 —— `ch44_updater_cleanup_removes_only_updater_from_update_directory`（crates/installer/src/lib.rs）で引数の全体を `[<state_dir>\update, "/remove:g", "*<更新係の SID>", "/L"]` と比べ、`*S-1-5-` で始まる引数が更新係の SID の 1 つだけであること・サーバと DB の SID が無いことを見る（名前の否定を SID に替えた）。消す命令にサーバの SID を足した複製で `cargo test -p ashiato-setup ch44_` が FAILED になることを確かめた
- 判定: ADDRESSED（re-review 1 @96dc0f5f53ce20380a555bd3dc13030414337406）
- 判定: ADDRESSED（re-review 3 @7a416c2ce1f645de804e07ccc06579a6e01f71a2）

## R2. 走らせた後の観測が空でも「更新係の項目が無い」として通る（icacls の失敗と区別しない）
- 成果物: tools/release/update-apply-install.sh:419-427（`assert_scenario_result` の 2 つの場面）/ :722-724（`state-acl-after:` の観測）/ :186（`windows_icacls` が stderr を捨てる）
- 根拠: (1) 自己試験の trace の `state-acl-after:` と `state-acl-after-end` の間を空にした複製で `bash <複製> --self-test` → rc=1 だが、落ちた行は `NG: 更新係の項目が残る trace が、残りの判定で落ちていない`。
  空の観測は「状態の置き場に更新係の項目が残っている」の判定を通り、その先の `assert_update_acl` まで進んだ（Linux では更新の置き場の icacls が空なので、そこで落ちるだけ）。
  (2) 観測の行（:723）と判定（:419-425）を抜き出し、`icacls.exe` を「何も出さず rc=5 で終わる」stub にして PATH の先頭に置き、`set -Eeuo pipefail` の下で走らせた → rc=0、trace は印の 2 行だけで判定を通った。
  観測は `$(windows_icacls … /T | grep -Fi … || true)` で、icacls の rc は `|| true` で消え、stderr は `windows_icacls` が捨てる。`[[ -n "$stale_after" ]]`（:422）は印の行があることだけを見る。
  空の観測は「項目が無いときの正しい緑」と同じ形で、判定はこの 2 つを区別しない。
  緩和: 同じ場面の前準備（:607-610）は、同じ `icacls C:\ProgramData\ashiato /T` が直前に更新の置き場の項目まで読めたことを確かめている（読めなければ落ちる）。崩れるのは、2 回目のインストーラの後に icacls が失敗・途中で止まったときだけ。
  `/T` が `/C` 無しでは途中のファイルの失敗で止まる点は Windows の挙動で、実行していない（未実行）
- kind: technical
- 提案: 後の観測は grep で絞る前に icacls の rc（`PIPESTATUS[0]`）を trace に残し、判定で 0 を求める。あわせて、絞らない出力に `C:\ProgramData\ashiato\update` の行があること（読んだ範囲に更新の置き場が入っていること）を見る
- 処置: fixed 3.1 —— tools/release/update-apply-install.sh の後の観測で、`icacls C:\ProgramData\ashiato /T /C` の絞る前の出力を変数に取り、rc（`state-acl-after-rc=`）と更新の置き場の行の有無（`state-acl-after-update=present|absent`）を trace に残してから更新係の行を絞る。`assert_scenario_result` は rc=0 と present を、更新係の行の判定より前に求める。自己試験に「rc=5」「更新の置き場が absent」「rc の記録が無い」の 3 つの trace を足し、それぞれその理由で落ちることを見る（判定の 2 行を消すと自己試験が NG）
- 判定: ADDRESSED（re-review 1 @96dc0f5f53ce20380a555bd3dc13030414337406）
- 判定: ADDRESSED（re-review 2 @debe22879169ec984477a144388f7ee4ed6bac46）
- 判定: ADDRESSED（re-review 3 @7a416c2ce1f645de804e07ccc06579a6e01f71a2）
- 判定: ADDRESSED（re-review 4 @d09734a41f45994204d67d67a7a94536eadba2da）

## R3. 判定の 1 行（update-check-install.sh:250）は、icacls が何も出さずに失敗しても緑になる（CH43 の持ち物）
- 成果物: tools/release/update-check-install.sh:250 / docs/changes/CH43.md の「壊してはいけないもの」
- 根拠: 250 行を抜き出し、`windows_icacls` を stub にして `set -Eeuo pipefail` の下で走らせた。更新係の行を出す → rc=1（`die: 状態の ACL に更新係がある`。陽性は効く）、何も出さず rc=5 → rc=0 で通った。
  `!` の付いたパイプでは、左の失敗も「一致なし」と同じく成功になる。CH43.md は「パイプの左の命令が失敗すれば失敗（いまの pipefail の判定のまま）」を壊さないとするが、否定の形でこの判定がもともと成り立っていないことには触れていない（`git show origin/feat/ch43-fix-pipefail-grep-q-race:docs/changes/CH43.md` で「空」「icacls」に当たる記述は無い）。
  この行の字面は本人の決定（CH44 Q2: CH43 と同じ字面）で固定されており、CH44 では変えない
- kind: defer
- 提案: CH43（か後の change）へ申し送る: 否定の判定（`! … | grep … || die`）は、左の rc と読んだ範囲を別に確かめる形にする。CH44 の側では直さない
- 処置: followup CH43 —— `docs/handoff/CH43.md` に R4 と一緒に書いた（CH43 は tasks.md がある＝凍結なので deferred ではなく followup）

## 手 3: Scenario と test の突き合わせ

`python3 scripts/check_scenarios.py . ch44-updater-no-state-read` → rc=0（`scenarios: OK`。warn は既存のものだけで、CH44 の印には無い）。新しい 4 本を 1 本ずつ見た:
- 「インストーラが更新の置き場に付ける権限は、更新係を名指さない」→ `ch44_update_directory_acl_never_names_updater`。正式版と開発版の両方で更新係の SID と名前の不在、サーバ・DB の `(OI)(CI)RX`、Administrators・SYSTEM の `(OI)(CI)M` を見る。壊して落ちた（手 2）。主張と階層が合う
- 「更新係の項目を消す命令は…ときだけ組まれる」→ `ch44_updater_cleanup_…`。4 通りの組・対象 1 つ・`/remove:g`・`/T` 無しは観測している。「名指すのは更新係の SID だけ」は観測していない（R1）
- 「前の版が付けた更新係の読みは、版を上げる更新で消える」「…同じ版の走らせ直しで消える」→ update-apply-install.sh の場面（Windows の CI の `install-windows` でだけ走る）。前準備が付けた項目を `/T` で拾えないと落ちる形・後に残れば落ちる形は自己試験で確かめた。後の観測が空の扱いは R2。更新の場面は `install()` から `update_install()` へ早く返る（main.rs:2722）ので、走らせ直しの呼び出し（2965）とは別に更新の呼び出し（1814）を通る —— 2 つの場面は別の経路を見ている
- MODIFIED で写した既存の 5 本は文が変わっておらず、update-check-install.sh:250（tasks の言う 249 行） の字面だけが CH43 と同じ形に替わった（`grep -Fqi` → `grep -Fi … >/dev/null`）

## 手 4: 本人の決定が test で固定されているか

| 決定 | 値を変えたときに落ちるもの |
|---|---|
| Q1 A: 同じ版の走らせ直しでも消す | main.rs:2965 を消すと 1.2 の `grep -c … -ge 4` が rc=1。振る舞いは Windows の CI の場面「…同じ版の走らせ直しで消える」（未実行。PR が無い）。単体の試験は落ちない（main.rs の流れは単体の外） |
| Q2 A: 判定の 1 行を CH43 と同じ字面に | `grep -Fqi` に戻すと 2.1 の grep の検証が rc=1 で落ちた。`--self-test` は rc=0 のまま（字面を守るのは grep の検証だけ） |
| D2（仮）: 更新の置き場 1 つ・`/T` 無し・2 つが真のときだけ | 手 2 で `/T`・対象・条件のどれを変えても `ch44_` が落ちた |
| D1: 正式版と開発版とも更新係を名指さない | 手 2 で落ちた |

値を変えても全部通る決定は無い（Q1 は grep と Windows の CI に依る）。

## 手 5: tasks の `[x]` と実体

上の表のとおり、`[x]` の 6 項目の検証コマンドはすべて実在し rc=0。名前の挙がった試験 2 本は lib.rs に実在し、`--list` で 2 本。`cargo test --test <名前>` 型の検証は無い。
1.1 の「`icacls <状態の置き場>\update /remove:g *<SID> /L`」の `/L` は、`commands::icacls`（commands.rs:181-189）が全部の命令に足すので満たしている。

## 手 6: 隙間

- 記録・設定・秘密を捨てる経路: この change は ACL の項目だけを足し引きし、ファイルを消さない。「捨てたものは復元できない」型は見つからなかった
- 初めてのインストールで前のインストールの更新の置き場が残っている PC: 更新係の登録（main.rs:2799）が消す呼び出し（2818）より前にあるので拾う
- 更新係を手で消した PC の版を上げる更新: 更新の手順は更新係を登録しないので消す命令をかけない。未登録の間は SID の項目が残るが、次に登録するのは初回か走らせ直しで、どちらも登録の後に消す（design D2（仮）のとおり。CH44.md の「どこまで」の範囲内）
- 項目の無い置き場への `/remove:g` の終わり方（premises の「未確認」）: 新しく入れる全部の PC が通る経路（main.rs:2818）なので、0 以外なら初回のインストールが止まる。Windows でしか確かめられず、CI の `install-windows`（tasks 5.1）待ち。指摘にはしない（実行していない）
- `rollback`・`repair`・古い版での入れ直し: design D6（仮）と docs/install.md:78 に書かれたとおり、項目は戻らない／古い版はまた付ける

## 手 7: 機械が承認した訂正

`python3 scripts/plan_fix.py pending openspec/changes/ch44-updater-no-state-read` → `[]`（rc=0）。手 7: 該当なし（確かめた範囲: pending の一覧が空であること）。

## code-verify の結論
- 結論: 申告と実測が不一致（3 件。R1 消す命令の試験が「更新係の SID だけ」を観測していない／R2 CI の場面の後の観測が空・icacls の失敗でも緑／R3 判定の 1 行も同じ形（defer、CH43 へ）。`[x]` 6 項目の検証コマンドは全部 rc=0 で一致）
- 確かめた範囲: tasks の `[x]` の検証コマンド全部を実行、SID の計算を Python で独立に再計算、commands.rs・main.rs・update-apply-install.sh・update-check-install.sh を 11 通り壊して（icacls の stub を含む）試験・自己試験・grep の検査の落ち方を確かめた、check_scenarios.py と新しい 4 本の Scenario の観測の中身、Q1・Q2・D1・D2 の固定、plan_fix の pending
- 見ていない範囲: Windows の本物の icacls（`/remove:g` の終わり方・下のファイルの受け継ぎの項目が消えるか・2 つの新しい場面と update-check-install.sh:250（tasks の言う 249 行） の判定）。この branch の PR が無く `install-windows` は未実行（tasks 5.1）。本番の PC（tasks 5.2）

## security review（3332fb4..fa4b454）

見た経路:
- 版を上げる更新: `update_install_attempt` → `update_directory_acl_command`（`/inheritance:r /grant:r` にサーバ・DB の RX と Administrators・SYSTEM の M だけ）→ `remove_updater_from_update_directory`（main.rs:1813-1814）。付ける命令は更新係を名指さず、`?` で落ちれば消す前に止まる（付ける側も止まるので、更新係の項目が新しく付く窓は無い）（3）
- 初めてのインストール: サービス登録 → 付ける命令 → 消す命令（main.rs:2817-2818）。更新係の登録（main.rs:2799 の `register_updater_command`）は消す命令より前（3）
- 同じ版の走らせ直し: 更新係が未登録なら登録（main.rs:2938-2940）→ 更新係の置き場の ACL → 消す命令（main.rs:2965）（3）
- 消す命令の対象: `updater_cleanup_commands` は `<state_dir>\update` 1 つに `/remove:g *<更新係の SID>`、`/T` 無し、置き場が本物のフォルダ（`symlink_metadata` でリンクでない）かつ更新係が登録済みのときだけ（commands.rs:1327-1342、main.rs:1023-1039）（4: `cargo test -p ashiato-setup --lib ch44` 2 本 ok）
- 更新係の SID を名指す命令の全部: commands.rs の `service_principal(layout.updater_service)` は 540（`updater_dir` とその下の settings・logs）・572（`updater_settings_path` = `updater_dir` の下）・1340（消す命令）の 3 か所だけ。状態の置き場の下に付ける命令は残っていない（3）
- CI の台本: `update-apply-install.sh` が前準備で更新の置き場に更新係の読みを付ける（`windows_icacls … /grant`）のは Windows の CI の使い捨ての VM の中だけで、配布物には入らない。`update-check-install.sh:250` は `grep -q` を `>/dev/null` に替えた字面だけ（2）
- 外への送信・待ち受け・依存・記録の中身の出力: 差分に無い（ACL の項目の足し引きだけ。trace に出るのは icacls の出力 = パスと SID で、記録の中身は出ない）（2）

安全の決め手: 「この差分の後、インストーラが組む命令のうち更新係の SID を状態の置き場（`C:\ProgramData\ashiato` の下）に grant するものは無い」 —— 確かさ 4（付ける命令について）／3（命令の全体について）。`cargo test -p ashiato-setup --lib ch44` → `ch44_update_directory_acl_never_names_updater ... ok`・`ch44_updater_cleanup_removes_only_updater_from_update_directory ... ok`（2 passed）。正式版と開発版の両方で、付ける命令に更新係の SID も名前も無いことを固定している。命令の全体については commands.rs の `updater_service` の参照を grep で全部辿った（3）
見ていない範囲: Windows の本物の icacls での `/remove:g` の振る舞い（項目の無い置き場での終わり方・親から消した受け継ぎの項目が下のファイルから消えるか）。Linux では走らせられず、CI の `install-windows`（tasks 5.1）待ち。本番の PC（tasks 5.2）

指摘なし

範囲外: `update_install_attempt` は `update_root` を作った後に `ensure_real_directory` を通さず `icacls` をかける（main.rs:1812-1813。差分の前から。ジャンクションなら行き先に ACL が付く。この差分の消す命令はリンクなら何もしないので新しい経路ではない）

## /code-review（3332fb4..b096857）

見た: Claude Code の組み込みの `/code-review`（2 件）。写しは scripts/code_review_record.py

## R4. The negative check can still pass when the updater line is present. `windows_icacls ... /T | grep -Fi ... >/dev/null` runs under `set -euo pipefail`, so a non-zero exit from icacls becomes the pipeline's status even when grep matched, and the leading `!` then turns that into success. Fix: capture the output first (`acl="$(windows_icacls 'C:\ProgramData\ashiato' /T || true)"`) and grep the captured string, so the icacls exit code cannot hide a match.
- 成果物: tools/release/update-check-install.sh:250
- 根拠: While `/T` walks the live state folder, Postgres or log rotation deletes a file. icacls prints 'Failed processing 1 files' and exits 1 (the race CH44 D4 is meant to close), yet it still printed `NT SERVICE\ashiato-updater:(OI)(CI)(RX)` for `update`. grep exits 0, pipefail reports 1, `!` makes it 0, and the check passes even though the updater ACE is still there.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: followup CH43 —— 再現した（icacls を「更新係の行を出して rc=1」の stub にして 250 行を `set -euo pipefail` の下で走らせると die に届かず通る）。ただしこの 1 行の字面は本人の決定 Q2（CH43 と同じ字面。design D4）で固定され、行の持ち主は CH43 なので CH44 では変えない。R3 と同じ行の同じ型（パイプの左の失敗を `!` が成功にする）として `docs/handoff/CH43.md` に直し方の案（出力を先に取り、rc と読んだ範囲を別に確かめてから grep する）と書いた

## R5. The after-run check passes when icacls produced nothing. `state-acl-after` is filled from `windows_icacls ... /T | grep ... || true`, so an empty or failed icacls run still writes the header and footer lines. That makes `[[ -n "$stale_after" ]]` true, the updater grep finds nothing, and the scenario is green without having observed anything. Fix: record the icacls exit code and output size separately, and fail in `assert_scenario_result` when the after-run `/T` listing is empty or icacls failed, the same way the before-run setup refuses a vacuous green.
- 成果物: tools/release/update-apply-install.sh:723
- 根拠: After the second installer run, `icacls C:\ProgramData\ashiato /T` fails (exit code non-zero, stdout empty, with stderr sent to /dev/null by windows_icacls). The trace gets `state-acl-after:` and `state-acl-after-end` with nothing between them, and both new scenarios pass even if the updater ACE was never removed.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1 —— R2 と同じ直し。後の観測の icacls の rc と、出力に更新の置き場の行があるかを trace に残し、`assert_scenario_result` が rc=0 と present を求める（空の出力は present にならず落ちる）。stub（何も出さず rc=5）で観測を走らせると `state-acl-after-rc=5`・`state-acl-after-update=absent` が残ることを確かめた
- 判定: ADDRESSED（re-review 1 @96dc0f5f53ce20380a555bd3dc13030414337406）
- 判定: ADDRESSED（re-review 2 @debe22879169ec984477a144388f7ee4ed6bac46）
- 判定: ADDRESSED（re-review 3 @7a416c2ce1f645de804e07ccc06579a6e01f71a2）
- 判定: ADDRESSED（re-review 4 @d09734a41f45994204d67d67a7a94536eadba2da）

## settle_review（re-review 1 @96dc0f5）: 処置の直しが新しく壊したもの

## R6. 後の観測に /C を足したが、icacls は失敗したファイルがあると /C 付きでも rc≠0 を返すと思われる（未実行）。その場合、/T の歩きの途中でファイルが消える競合では state-acl-after-rc=0 を求める判定が落ちる。偽の緑ではなく偽の赤の側に倒れるので、今回は変えなくてよい。
- 成果物: tools/release/update-apply-install.sh
- 根拠: tools/release/update-apply-install.sh:719（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 3.1 —— 本物の Windows では未実行のため「/C 付きでも rc≠0」は反証できず、偽の赤の側でも CI を不安定にするので直した。後の観測を `observe_state_acl_after`（tools/release/update-apply-install.sh）に切り出し、icacls の rc≠0 のときだけ最大 3 回まで読み直す（途中でファイルが消える競合は次の読みで rc=0 になる）。trace に `state-acl-after-attempts=<回>` を残し、3 回とも rc≠0 なら最後の rc を残して従来どおり `state-acl-after-rc=0` の判定で落とす（偽の緑にはしない）。自己試験に「1 回目だけ rc=5 → 2 回目で rc=0・present」「ずっと rc=5 → 3 回で止まり rc=5 が残り、判定が『読めない』で落ちる」を足した。読み直しを 1 回にする・rc=0 で抜けないようにする複製で、自己試験がそれぞれ NG になることを確かめた
- 判定: ADDRESSED（re-review 2 @debe22879169ec984477a144388f7ee4ed6bac46）
- 判定: ADDRESSED（re-review 3 @7a416c2ce1f645de804e07ccc06579a6e01f71a2）
- 判定: ADDRESSED（re-review 4 @d09734a41f45994204d67d67a7a94536eadba2da）

## final review（3332fb4..a22372b）

見た: whole-branch review（`superpowers:requesting-code-review` の code-reviewer.md。review package `.superpowers/sdd/tasks/review-3332fb441..a22372b16.diff`）。Task 1〜3 の findings の Minor と ⚠️ を振り分けた。⚠️（本物の Windows での `/remove:g` の終わり方・下のファイルの受け継ぎ・前準備の `/grant`・Task 2 の判定）はコードの直しは要らず、tasks 5.1 の `install-windows` が緑になることが merge の条件。125 分の上限は、直近の緑の run で約 69 分、足した 2 場面で約 3 分増えるだけなので届かない。

## R7. 後の観測の「更新の置き場が読めた」判定は、icacls に渡す場所と探す字面でバックスラッシュの数が違うので、本物の Windows では必ず absent になるおそれがある（R2・R5 の直しで入った）
- 成果物: tools/release/update-apply-install.sh:592・:598・自己試験の icacls の stub
- 根拠: :592 は `windows_icacls 'C:\\ProgramData\\ashiato' /T /C` を呼ぶ。単一引用符の中なので、icacls には `C:\\ProgramData\\ashiato` がバックスラッシュ 2 つのまま渡る。`MSYS2_ARG_CONV_EXCL='*'`（:186）があるので変換もされない。
  一方 :598 は `grep -Fqi 'C:\ProgramData\ashiato\update'`（1 つ）で探す。icacls は渡された場所をそのまま行の頭に出す（同じ前提を `tools/release/install-check.sh:186` の `acl_lines` が置いている）。そうなると子の行は `C:\\ProgramData\\ashiato\update …` になって字面が合わず、2 つの新しい場面がどちらも「走らせた後の権限の観測に更新の置き場が入っていない」で落ちる。
  自己試験の stub は 1 つの形を出すので、この食い違いを捕まえない。前の観測（:634）は更新係の名前で絞るので、場所の形には依らない。
  確かさ 2（Windows では未実行。過去の CI のログにも、どちらの形の出力も見つからなかった）。偽の緑ではなく偽の赤の側。ただ、`install-windows`（約 70 分）を 1 回むだにする
- kind: technical
- 提案: :592 の場所を `'C:\ProgramData\ashiato'`（1 つ。update-check-install.sh:250 と同じ形）にするか、:598 の判定を形に依らないもの（例 `grep -Eqi 'ProgramData\\+ashiato\\+update'`）にする。あわせて自己試験の stub に、渡された `$1` を行の頭に付けて出させる。そうすれば、呼び出しと判定で形が食い違えば自己試験が落ちる
- 処置: fixed 3.1 —— 再現した（後の観測の自己試験の stub を、渡された `$1` を行の頭に付けて出す形にし、呼び出しをバックスラッシュ 2 つのままにした複製で `--self-test` が `NG: 読み直した観測に更新の置き場が入っていない` になる）。tools/release/update-apply-install.sh の `observe_state_acl_after` の呼び出しを `'C:\ProgramData\ashiato'`（1 つ。判定の字面・update-check-install.sh と同じ形）にし、自己試験の stub を `$1` を行の頭に付けて出すように替えた。今の木で自己試験は OK、呼び出しを 2 つに戻した複製では上の NG で落ちる（呼び出しと判定の字面の食い違いを自己試験が捕まえる）
- 判定: ADDRESSED（re-review 3 @7a416c2ce1f645de804e07ccc06579a6e01f71a2）
- 判定: ADDRESSED（re-review 4 @d09734a41f45994204d67d67a7a94536eadba2da）

## R8. tasks 4.2 の範囲の検査が、今の HEAD では rc=1 になる（`docs/handoff/CH43.md` が許可の一覧の外）
- 成果物: openspec/changes/ch44-updater-no-state-read/tasks.md（4.2 の検証と Global Constraints の「触ってよいのは」）/ docs/handoff/CH43.md
- 根拠: R3・R4 の処置（96dc0f5f5）で `docs/handoff/CH43.md` を足した。4.2 の検証コマンドを今の HEAD で走らせると、このファイルを出して「範囲の外に触れた」で exit 1 になる。
  code-verify の 4.2 の証跡（rc=0）は、このファイルを足す前の 1fe75933e のもの。`docs/handoff/` は申し送りの正規の置き場で、触ったこと自体は処置として妥当。ただ `[x]` の証跡が古いままになっている
- kind: technical
- 提案: 4.2 の許可の正規表現と Global Constraints の一覧に `docs/handoff/CH43\.md` を足す（計画の側を直す）。それをしない場合は、意図したずれとして `Ruling:` に残す
- 処置: fixed 4.2 —— 再現した（`scripts/verify-run 4.2` が `docs/handoff/CH43.md` を出して「範囲の外に触れた」で rc=1）。同じ比べに `docs/handoff/CH43\.md` を足した台本 `openspec/changes/ch44-updater-no-state-read/check-scope.sh` を置き、`verify-run 4.2 --candidate` で PASS を取って `scripts/plan_fix.py … 4.2 --approved machine` で 4.2 の検証コマンドを差し替えた（`plan-corrections.md` に記録）。差し替えた後の `scripts/verify-run 4.2` は PASS。Global Constraints の「触ってよいのは」の文は凍結した計画の本文なので変えず、許す理由は台本の先頭と plan-corrections.md に書いた
- 判定: ADDRESSED（re-review 3 @7a416c2ce1f645de804e07ccc06579a6e01f71a2）

## R9. 更新の置き場の権限の観測が、icacls の stderr と rc を捨てる（Minor。Task 3 F3 の残り）
- 成果物: tools/release/update-apply-install.sh:428
- 根拠: `assert_update_acl "$(windows_icacls 'C:\\ProgramData\\ashiato\\update')"` は、`windows_icacls` が stderr を捨て、`$(…)` で rc も消える。そのため、落ちたときに理由が trace に残らない。既存の :416 は `2>&1` と `icacls-rc=` の形を取っており、それとそろっていない。判定は落ちる側に倒れるので、壊れはしない
- kind: technical
- 提案: :416 と同じく、rc と stderr を trace に残す形にそろえる。merge 前に直さなくてもよい
- 処置: fixed 3.1 —— tools/release/update-apply-install.sh の更新係の項目の場面の最後の更新の置き場の権限の確かめを、:416 と同じく `icacls.exe … 2>&1 | tr -d '\r'; echo "icacls-rc=${PIPESTATUS[0]}"` の形にそろえた（標準エラーと rc が assert_update_acl の die の trace に残る）。場所もバックスラッシュ 1 つにした。`--self-test` は OK
- 判定: ADDRESSED（re-review 3 @7a416c2ce1f645de804e07ccc06579a6e01f71a2）
- 判定: ADDRESSED（re-review 4 @d09734a41f45994204d67d67a7a94536eadba2da）

## R10. `ch44_update_directory_acl_never_names_updater` の末尾の `assert_ne!(dev.updater_service, release.updater_service)` は Layout の定数を見ているだけ（Minor。Task 1 F2 の残り）
- 成果物: crates/installer/src/lib.rs（`ch44_update_directory_acl_never_names_updater`）
- 根拠: Scenario「インストーラが更新の置き場に付ける権限は、更新係を名指さない」の振る舞いを観測していない。害は無い
- kind: technical
- 提案: 消すか、そのまま残す。merge 前に直さなくてもよい
- 処置: fixed 1.1 —— crates/installer/src/lib.rs の `ch44_update_directory_acl_never_names_updater` の末尾の `assert_ne!(dev.updater_service, release.updater_service)` を消した（Layout の定数を見るだけで Scenario の振る舞いを観測しない）。`cargo test -p ashiato-setup ch44_` は 2 本とも ok（`-- --list` で 2 本）、fmt・clippy（windows-gnu、-D warnings）も rc=0
- 判定: ADDRESSED（re-review 3 @7a416c2ce1f645de804e07ccc06579a6e01f71a2）

## final review 2（3332fb4..cdc9f1d）

見た: whole-branch review の 2 回目（`superpowers:requesting-code-review` の code-reviewer.md。review package `.superpowers/sdd/tasks/review-3332fb441..cdc9f1d5d.diff`。7a416c2ce を重点に）。`cargo test -p ashiato-setup ch44_`（2 本 ok）・`update-apply-install.sh --self-test`・`update-check-install.sh --self-test`・`check-scope.sh`・`tools/check-shared-appends.sh` は OK。本物の icacls の出力の形は CH43 の PR の CI run 49616288008（install-windows）のログで確かめた。Task 1〜3 の ⚠️（`/remove:g` が項目の無い置き場で 0 で終わるか・下のファイルの受け継ぎ・前準備の `/grant … /L`・update-check-install.sh:250・125 分の上限）は Windows でしか分からず、tasks 5.1 の `install-windows` で確かめる。Task 1 F3（evidence の summary が doctest の 0 本を写す）は記録の見え方だけで判定に響かない。

## R11. `assert_update_acl` は icacls の 1 行目の主体を `C` と読んで取りこぼすので、CH44 で更新係の項目が無くなると更新の置き場の ACL の判定が 3 か所とも必ず落ちる（Critical）
- 成果物: tools/release/update-apply-install.sh:130（`principal="${line%%:*}"`）・:837 の自己試験の合格側の入力
- 根拠: icacls の 1 行目は `C:\ProgramData\ashiato\update <最初の項目>` の形で、最初の `:` で切ると主体が `C` になり、その項目は数えられない。CH43 の run 49616288008 のログでは 1 行目が `C:\ProgramData\ashiato\update NT SERVICE\ashiato-updater:(OI)(CI)(RX)` で、続く行が db・server・SYSTEM・Administrators だった。これまでは 1 行目が更新係だったので取りこぼしても害が無かった。
  CH44 の後は 1 行目が判定の求める 4 つ（Administrators・SYSTEM・server・db）のどれかになり、db / server なら `db-read=0` / `server-read=0`、SYSTEM / Administrators なら `Administrators と SYSTEM 以外に更新の印の書き権限がある: C` で落ちる（判定の関数だけを抜き出して 4 通りとも NG、更新係が先頭の CH44 より前の形は PASS を reviewer が再現）。
  呼び出しは :417（既存の場面「サーバのアカウントは、更新の途中の印を書けない」）・:431（CH44 の新しい 2 場面）・:790（`run_windows_check` の最後）の 3 か所。CI の 0.0.2 の zip は同じ commit から組むので、新しい場面だけでなく既存の場面と最後の確かめも赤になる見込み。
  自己試験の合格側の入力（:837）はパスを付けておらず、パス付きの入力（:841）は `expect_fail` の側にしかないので捕まえない。ST58 の review（`openspec/changes/archive/2026-11-18-st58-update-apply-rollback/review/code.md:76`）が「パスの `C:` を主体と読む」ことに触れていた。
  確かさ 2（Windows では未実行）。偽の緑ではなく偽の赤の側で製品には害が無いが、merge の条件 tasks 5.1（`install-windows` が緑、約 70 分）が決まって落ち、新しい場面が落ちても CH44 の直しが効いていないのか判定が壊れているのかを区別できない
- kind: technical
- 提案: 1 行目の頭から渡した場所を外す（`tools/release/install-check.sh:187` の `acl_lines` が同じことをしている）か、主体を `:(` で切る（`principal="${line%%:(*}"`。今の正規表現 `(^|\\)Administrators$` などはパスが前に付いても当たる）。あわせて自己試験に「本物の形で、4 項目だけ、1 行目にパス（バックスラッシュ 1 つと 2 つの両方）が付く」入力を合格側として足し、4 つのどれを先頭にしても PASS することを見る
- 処置: fixed 3.1 —— 再現した（`assert_update_acl` を抜き出し、1 行目に場所（バックスラッシュ 1 つと 2 つ）が付く本物の形の 4 項目を、4 つのどれを先頭にしても渡す → 8 通りとも NG。Administrators / SYSTEM が先頭なら「書き権限がある: C」、server / db なら server-read=0 / db-read=0）。tools/release/update-apply-install.sh の `assert_update_acl` を、主体と権限を `:(` で分け、1 行目の頭の場所（ドライブから始まる空白の無い字面）を外す形にした。自己試験に、その 8 通りを合格側として足し、場所の直後が `\` の付かない `Administrators` の入力も合格側に足した（場所を外す処理を守る）。今の木で 8 通りとも PASS・`--self-test` は OK。複製で分け方を元の `${line%%:*}` に戻すと `NG: 場所の付いた 1 行目の主体を取りこぼした`、場所を外す行を消すと `NG: 場所の直後の主体（Administrators）を場所ごと読んだ` で落ちる。Windows の本物の icacls では未実行（tasks 5.1）
- 判定: ADDRESSED（re-review 4 @d09734a41f45994204d67d67a7a94536eadba2da）

## R12. 前準備と trace の観測に、バックスラッシュ 2 つの場所がまだ残る（Minor）
- 成果物: tools/release/update-apply-install.sh:636・:637・:750
- 根拠: 7a416c2ce は後の観測の呼び出しを「判定の字面とそろえる」としてバックスラッシュ 1 つにしたが、前準備の `/grant`（:636）と `/T` の確かめ（:637）、trace に出す `windows_icacls 'C:\\ProgramData\\ashiato\\update'`（:750）は 2 つのまま。どれも更新係の名前で絞るか trace に出すだけで、判定は場所の形に依らないので壊れはしない。同じ場面の中で形が混ざる
- kind: technical
- 提案: 1 つの形にそろえる。merge 前に直さなくてもよい
- 処置: fixed 3.1 —— tools/release/update-apply-install.sh の前準備の `/grant`・`/T` の確かめ、trace に出す `windows_icacls` の 3 か所を、バックスラッシュ 1 つ（`'C:\ProgramData\ashiato\update'` / `'C:\ProgramData\ashiato'`）にそろえた。更新係の項目の場面の中の場所はすべて 1 つの形。`bash -n`・`--self-test` は OK
- 判定: ADDRESSED（re-review 4 @d09734a41f45994204d67d67a7a94536eadba2da）

## R13. `check-scope.sh` は repo の根から走らせる前提で、別のフォルダから呼ぶと比べる範囲が狭まって緑になりうる（Minor）
- 成果物: openspec/changes/ch44-updater-no-state-read/check-scope.sh:6
- 根拠: `git diff --name-only "$base" -- .` と `git ls-files -o` は今いるフォルダに絞られる。tasks 4.2 の検証は根から呼ぶので今は問題にならない
- kind: technical
- 提案: 先頭で `cd "$(git rev-parse --show-toplevel)" || exit 1` する。merge 前に直さなくてもよい
- 処置: fixed 4.2 —— 再現した（根に範囲の外のファイル `zz-r13.txt` を置き、`crates/` から元の台本を呼ぶと `OK: 触ったファイルは範囲の中` で rc=0）。`check-scope.sh` の先頭で `cd "$(git rev-parse --show-toplevel)" || exit 1` するようにした。直した台本は同じ条件で `zz-r13.txt` / `範囲の外に触れた` で rc=1、置かなければ `crates/` からも根からも OK。`scripts/verify-run 4.2` は PASS
- 判定: ADDRESSED（re-review 4 @d09734a41f45994204d67d67a7a94536eadba2da）

---

# 手 7（machine-corrections: provisional_review。2026-12-17）

申告: 機械が承認した訂正 1 件（4.2。旧 `bash -c '…grep -vE…'` → 新 `./openspec/changes/ch44-updater-no-state-read/check-scope.sh`）

| 訂正 | 壊したもの | 新コマンドの結果 | 実測 |
|---|---|---|---|
| 4.2 2026-12-17T09:58:09+00:00 | crates/server/src/lib.rs の末尾に 1 行 | rc=1、`crates/server/src/lib.rs` / `範囲の外に触れた`（`crates/` から呼んでも rc=1） | 一致（落ちた） |
| 同上 | 未追跡の docs/handoff/zz-hand7.md | rc=1、`docs/handoff/zz-hand7.md` / `範囲の外に触れた` | 一致（許可は docs/handoff/CH43.md の 1 件だけで、`docs/handoff/` 全体へは広がっていない） |

- 壊す前の木では rc=0（`OK: 触ったファイルは範囲の中`）。戻した後の `git status --porcelain` と `git diff` は壊す前と同じ（どちらも空）
- 旧と新の許可の正規表現の差は `docs/handoff/CH43\.md` の 1 項だけ（plan-corrections.md の記録と台本の本文を突き合わせた）。ほかに、根へ `cd` する 1 行が足されており、比べる範囲は狭まらず根に揃う側に変わっている
- 指摘なし（`落ちなかった` の訂正は無い）

## code-verify の結論
- 結論: 申告と実測が一致（手 7 の訂正 4.2 は、範囲の外に触れると新しいコマンドが rc=1 で落ちる。指摘 0 件）
- 確かめた範囲: 手 7 のみ —— `plan_fix.py pending` の 1 件（4.2）について、範囲の外の追跡済みファイルの変更と `docs/handoff/` 下の未追跡ファイルの 2 通りで壊し、新しいコマンドを根と `crates/` から走らせて rc と出力を写し、元に戻したことを git status / git diff で確かめた
- 見ていない範囲: 手 1〜6（この呼ばれ方では対象外）。merge-base を取る `origin/main` が最新かどうか（fetch はしていない）
