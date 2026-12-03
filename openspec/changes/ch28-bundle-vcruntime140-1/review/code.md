<!-- 処置の判定: re-review -->
# CH28 code-verify（HEAD 79921df13・2026-12-03）

## 申告と実測

申告: `[x]` 8/8（1.1・1.2・1.3・2.1・3.1・4.1・4.2・4.3）。5.1 は確認バッチ（`[ ]`。人間の確認待ち）。
`bash -c '…; trap "rm -rf …" EXIT; …'` の形の検証は、この席の安全検査で走らせられなかった。trap を外し、同じ鎖を使い捨ての置き場 `/tmp/ch28-verify.vQdK58` の下で直に走らせた（中身の検査は同じ）。

| 項目 | 検証コマンド（tasks.md） | 申告 | 実測 |
|---|---|---|---|
| 1.1 | fake-pe の DLL Name 3 つ・一覧に VC の名前なし・`grep -cv "^#" dll-import-exceptions.txt = 10` | PASS（evidence: head caec66689） | **rc=1（不一致。R1）** |
| 1.2 | ok.zip が通り、vcruntime140.dll を抜いた ng.zip が落ちる | PASS | rc=0 一致 |
| 1.3 | `scripts/quiet-run dll-imports-self-test -- … --self-test` + 12 の印 | PASS | rc=0（7s）・12 の印あり。一致 |
| 2.1 | `tools/release/build.sh --self-test-vc-runtime` | PASS | rc=0 一致 |
| 2.1 | pgsql.lock の差分が注記だけ・check-dll-imports.sh の名前あり | PASS | rc=0 一致 |
| 3.1 | `scripts/quiet-run artifacts-self-test -- … check-artifacts.sh --self-test` + 3 の印 | PASS | rc=0（712s）・3 の印あり。一致 |
| 3.1 | `scripts/quiet-run draft-self-test -- tools/release/draft.sh --self-test` | PASS | rc=0（93s）一致 |
| 4.1 | release.md の 4 つの名前 | PASS | rc=0 一致 |
| 4.2 | `scripts/quiet-run pgsql-imports -- …`（本物の 17.12-1 を slim した zip・本番の表） | PASS | rc=0（78s）一致 |
| 4.3 | 触ったファイルの範囲 | PASS | rc=0 一致 |
| 完了の判定 4 | PR の CI の `package-artifacts`（本物の組んだ Windows の zip・runner の objdump） | — | **未実測**（PR が無い。`gh pr list --head feat/ch28-bundle-vcruntime140-1` が `[]`） |

## 手ごとの結果

- 手 1（固定値を別の道で計算）: fake-pe ではなく本物の道具で作った PE と、本物の Microsoft の DLL で確かめた。
  - mingw-gcc で作った PE（`libdelay.dll` を普通に読む）を根に置いた zip → `NG: ashiato-server.exe: libdelay.dll が…` rc=1。fake-pe と同じに読む。
  - 本人の PC の 0.1.0 の zip（`/mnt/c/dev/ashiato-dist/0.1.0-de49710d1/…windows-x86_64.zip`。本物の Rust の exe・EDB 17.6・Microsoft の DLL）→ `NG: pgsql/bin/msvcp140.dll: VCRUNTIME140_1.dll が…` の 1 件だけで rc=1。BuildTools 14.44.35112 の本物の `vcruntime140_1.dll` を足した写し → rc=0。依頼の欠けを、それ 1 件だけ正しく示す。
  - `build.sh` の自己試験の `want`（files: の行）は spec の文と一字一句同じ。自己試験は名前を `vc_runtime_dlls` から取らず文字で持つので、並びから 1 つ抜く変異で落ちる（手 2）
- 手 2（ガードを壊す）: 壊して落ちなかったのは 1 つ（R5）。ほかは全部落ちた。どれも戻し、`git status --porcelain` と `git diff` が壊す前と同じであることを確かめた。
  - `check-dll-imports.sh` の 9 通りの変異（大小を区別して比べる・PE として読めないを通す・`objdump -i` の検査を消す・postgres.exe の 0 件を通す・古くなった例外を見ない・`pgsql/lib` を `pgsql/lib` から見る・根の exe を `pgsql/bin` から見る・例外を DLL の名前だけで引く・`api-ms-win-` を通さない）では、`--self-test` が 9 通りとも rc=1
  - `build.sh` で `vc_runtime_dlls` から `vcruntime140_1.dll` を抜く／写しの for だけ 2 つに戻す → `--self-test-vc-runtime` がどちらも rc=1（`VC ランタイムを写していない: vcruntime140_1.dll`）
  - `check_windows_contents` の `check-dll-imports.sh` の呼び出しを `dll_out=""` に潰す → `check-artifacts.sh --self-test` rc=1（174s。log `.superpowers/sdd/logs/20261203-120032-mut-artifacts.log`）。D7 の突き合わせ（`… zip に無い: vcruntime140_1.dll`）は出るが、試験が `VCRUNTIME140_1.dll` を大文字で grep するので落ちる
  - D7 の 2 つの `die` を 1 つずつ潰す（`[[ -z "$extra" ]]`／`[[ -z "$lacking" ]]` を `:` に）→ `check-artifacts.sh --self-test` がどちらも rc=1（`NG: 許諾の一覧に欠けた名前を通した`／`NG: 許諾の一覧にだけある名前を通した`。log `…/20261203-123342-mut-d7-extra.log`・`…/20261203-123646-mut-d7-lacking.log`）
  - 対象が空: exe・dll を 1 つも持たない zip に `check-dll-imports.sh` を当てると rc=0。呼び出し元の `check_windows_contents` が、根の 3 つの exe と `pgsql/bin/postgres.exe` の有無を先に見るので、配布物の検査としては素通りしない（指摘にしない）
  - 検査の外側: 遅延読み込み（R2）、PE でない ELF（R3）、例外の表で VC の組を隠す（R4）
- 手 3（Scenario と test）: `python3 scripts/check_scenarios.py . ch28-bundle-vcruntime140-1` → `scenarios: OK` rc=0。CH28 の 16 本は全部に印がある。印の先を 1 本ずつ読み、15 本は GIVEN・THEN と試験が同じものを見ている。1 本は spec と試験で見ている exe が違う（R5）。「組んだ Windows の配布物は…」の印は、本物の zip を通す `check_artifacts` の道にだけあり、自己試験の出力には 0 回（`grep -c` = 0）。担保は PR の CI だけで、まだ走っていない（設計どおり。完了の判定 4）
- 手 4（本人の決定が試験で固定されているか）:
  - Q4 の 3 つの名前: `build.sh --self-test-vc-runtime` が並びの変異で落ちる（手 2）
  - Q2 の一覧の 17 個: 1 つずつ抜いて本物の zip 2 つに当てた。15 個は 17.12-1 の slim で落ち、`bcryptprimitives`・`combase`・`msvcrt`・`ntdll` の 4 つは 17.12-1 では落ちないが 0.1.0（本物の Rust の exe）で落ちる。17 個とも、どちらかの本物の zip で落ちる。自己試験は一覧の中身を固定しない（VC の名前が無いことだけを見る）。中身を固定するのは本物の zip を通す 4.2 と CI の `package-artifacts`
  - Q6 の例外の 9 行と Q1 の 10 行: 1 行ずつ抜いた写しを `ASHIATO_DLL_IMPORT_EXCEPTIONS` で渡すと、4.2 の本物の zip で 19/19 が rc=1。自己試験は design D4 のとおり試験用の表を使うので、本番の表の中身には依らない
  - D5（仮）・D7（仮）: どちらも、潰した変異で自己試験が落ちる（手 2）
- 手 5（`[x]` と実体）: 1.1 の検証コマンドが今の木で rc=1（R1）。ほかの 7 項目は rc=0。`cargo test --test` の形の検証は無い
- 手 6（隙間）: 依頼にあった 2 つの名前を並べた決め打ちが、ほかに残っていないかを `git grep -il 'msvcp140\|vcruntime140'` で探した。残りは `.cargo/config.toml`・`tools/record-env.sh` の注釈と、過去の資料だけ。`docs/handoff/ST30.md` の D11 の申し送りは main にある（`git merge-base --is-ancestor 8c7368875 origin/main` rc=0）。消したものが戻らない経路は、この change（組み立ての検査）には無い。失敗した自己試験が使い捨ての置き場を残す（R6）。Q6 の答えの出所（R7）
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/ch28-bundle-vcruntime140-1` → `[]`。`correction-review.md` は作らない）

## R1. tasks 1.1 は `[x]` だが、検証コマンドが今の木で rc=1（例外の表が 10 行でなく 19 行）
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/tasks.md（1.1）/ tools/release/dll-import-exceptions.txt
- 根拠: 1.1 の鎖をそのまま走らせて rc=1。最後の `test "$(grep -cv "^#" tools/release/dll-import-exceptions.txt)" = 10` を外すと rc=0。非注記の行は 19（9aa4f4a83 で Q6 の 9 行を足した）。`evidence.jsonl` の 1.1 の PASS は head caec66689（基点。9 行を足す前）の 1 件だけで、足した後に取り直していない。4.1・4.3 は 9aa4f4a83 で取り直している
- kind: technical
- 提案: 1.1 の検証の `= 10` を今の表に合わせる（`= 19`、または Q1 の 10 行と Q6 の 9 行をそれぞれ数える）訂正を `plan_fix.py` で出し、証跡を取り直す
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）

## R2. spec の「遅延読み込みの表を含む」は偽。GNU objdump 2.46 の `-p` は遅延読み込みの DLL を `DLL Name:` に出さず、欠けていても検査が通る
- 成果物: tools/release/check-dll-imports.sh / openspec/changes/ch28-bundle-vcruntime140-1/specs/distribution/spec.md（Requirement の 1 段落目）/ design.md D2
- 根拠: mingw-gcc と `dlltool -y` で `libdelay.dll` を遅延読み込みする `m_delay.exe` を作った。`objdump -p` は `Entry d 0000000000004990 00000020 Delay Import Directory` を出すが、`DLL Name:` は `KERNEL32.dll`・`msvcrt.dll` だけ（`x86_64-w64-mingw32-objdump` も同じ）。`libdelay.dll` の無い zip の根に置くと `check-dll-imports.sh` が rc=0 で通る。同じ DLL を普通に読む `m_norm.exe` では rc=1（`NG: ashiato-server.exe: libdelay.dll が…`）。
  いまの実物で遅延読み込みを持つものは、17.12-1 の slim（偽の VC の DLL と偽の根の exe を含む）で 0/117、0.1.0 の zip（本物の Rust の exe と本物の VC の DLL）で 0/116。いまは実害が無い
- kind: technical
- 提案: `Delay Import Directory` の値が 0 でない exe・dll は `NG`（または遅延読み込みの DLL の名前を別の手段で読む）にし、自己試験に印を足す。読まないなら、spec と design D2 から「遅延読み込みの表を含む」を外し、Risks に書く
- 処置: fixed D2
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R3. PE でないファイル（ELF）を `.exe`・`.dll` の名前で置くと、「読み込みの表を持たない PE」として通る
- 成果物: tools/release/check-dll-imports.sh（`objdump -p` の rc だけで「PE として読める」とみなす所）
- 根拠: `/usr/bin/true`（ELF）を `ashiato-server.exe` と `pgsql/bin/libpq.dll` として置き、偽の postgres.exe を足した zip → `check-dll-imports.sh` rc=0。`objdump -p` はこれを `file format elf64-x86-64` として rc=0 で読む。spec は「`objdump` が PE として読めない exe か dll は飛ばさずに落とす」と書く。自己試験の「PE として読めない」は空のファイルしか試していない
- kind: technical
- 提案: `objdump -p` の出力の `file format pei-` を確かめ、それ以外の形式は `NG: <場所>: PE として読めない` にする。ELF を置く試しを自己試験に足す
- 処置: fixed D2
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R4. 例外の表に VC ランタイムの組を 1 行足すと、今回の欠けそのものが黙って通る。それを止める検査が無い
- 成果物: tools/release/dll-import-exceptions.txt / tools/release/check-dll-imports.sh（`--self-test`）
- 根拠: 本番の表に `pgsql/bin/msvcp140.dll<TAB>VCRUNTIME140_1.dll<TAB>使わない` を 1 行足した写しを `ASHIATO_DLL_IMPORT_EXCEPTIONS` で渡すと、0.1.0 の zip（依頼の欠けを持つ本物）が rc=0 で通る（足さなければ rc=1）。spec は例外を「使わない言語の拡張」と「`pgsql/lib/pgxs/src/test/` の exe」に限るが、自己試験が本番の一覧に「VC の名前が無い」ことを見るのと同じ形の検査が、例外の表には無い。`docs/release.md` の直し方は「ashiato が使わない拡張…の欠けなら、`dll-import-exceptions.txt` に…足す」と条件付きで書くが、その条件を機械は見ていない
- kind: technical
- 提案: 自己試験（または `check_zip`）が本番の例外の表を読み、場所が `pgsql/lib/` の下でない行を落とす。VC の名前を一律に禁じると、本番の pgxs の `VCRUNTIME140.dll` の 3 行と矛盾するので、禁じるのは場所で
- 処置: fixed D4
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R5. Scenario「根の exe が VC ランタイムを読む文字を持てば、今までどおり落ちる」の試験は `ashiato-server.exe` を見ていない。server を検査から外しても自己試験は緑
- 成果物: tools/release/check-artifacts.sh:649-655（試験）/ :253-257（検査の for）/ specs/distribution/spec.md の同じ Scenario
- 根拠: spec の GIVEN・THEN は `ashiato-server.exe` だが、印の後の試験は `ashiato-setup.exe` に `\0VCRUNTIME140.dll\0` を足し、`ashiato-setup.exe が VC の実行時の DLL を読む` を grep する。
  検査の for から `ashiato-server.exe` を外した変異で `check-artifacts.sh --self-test` が **rc=0**（log `.superpowers/sdd/logs/20261203-121731-mut-server-loop.log`。34 行目に同じ印）。
  同じ変異の `check_windows_contents` を抜き出して、server に同じ文字を足した偽の zip に当てると、元は rc=1（`ashiato-server.exe が VC の実行時の DLL を読む`）、変異は rc=0
- kind: technical
- 提案: 試しを spec のとおり `ashiato-server.exe` に当てる（3 つの exe それぞれに当てるとなお良い）
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）

## R6. `check-dll-imports.sh --self-test` が落ちると、使い捨ての置き場を消さずに残す
- 成果物: tools/release/check-dll-imports.sh（`self_test` の `trap 'rm -rf "$work"' RETURN`）
- 根拠: 木を変えずに、`pei-x86-64` を出さない偽の `objdump` を PATH の先頭に置いて `--self-test` を落とした。rc=1、`$TMPDIR/dllimpst.*` が 10 → 11 に増えた。`set -e` で `exit` すると RETURN の trap は走らない。通るときは増えない（12 → 12）。tasks の Global Constraints は「使い捨ては `trap` で消す」。`build.sh --self-test-vc-runtime` も同じ RETURN の形で、`die` で抜けると残る（変異の 2 回で `ashiato-vc-selftest.*` が 2 つ残った）。
  この席の実行とは別に、前日 23:08 の `$TMPDIR/dllimpst.3z2Sco` が残っていた（実装の席の落ちた実行と見られる）。この席が残した 12 個は消した。`dllimpst.3z2Sco` と、01:45 の `tmp.ntMLy8D7YV` はこの席のものではないので残した
- kind: daily
- 提案: `self_test` の置き場の後始末を `EXIT` の trap にも置く（`check_zip` の置き場も同じ）
- 処置: fixed D12 仮
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R7. 例外の表の 9 行が理由に書く「2026-12-03 本人の決定」に、本人の答えの逐語の記録が無い
- 成果物: tools/release/dll-import-exceptions.txt（pgxs の 9 行）/ openspec/changes/ch28-bundle-vcruntime140-1/deep.md Q6 / design.md D4
- 根拠: `ls openspec/changes/ch28-bundle-vcruntime140-1/` に `deep-answers-3.txt` が無い。決定の記録は ledger `.superpowers/sdd/ch28-task-4/progress.md` の 3 行目の `Ruling: 本人の決定（2026-12-03）: … 例外の表に 9 行足す（推奨の (a)）…`（席の要約）と、commit 9aa4f4a83・design D4 だけ。deep.md Q6 は「逐語の記録は、どのファイルにも無い。final review で本人の答えを確かめる」と自分で書いている
- kind: premise
- 提案: 確認バッチか final で、Q6 の答え（例外の表に 9 行足す）を本人に確かめ、答えのファイルを残す。違えば R1 の 1.1 の行の数も直す
- 処置: escalated
- 答えの後の見直し: deep.md Q7 の答えは「例外の表に 9 行足す（今のまま）」。本人の逐語は `deep-answers-3.txt`（Q6・Q7）に残った。表の pgxs の 9 行（`grep -c pgxs/src/test tools/release/dll-import-exceptions.txt` → 9）・design D4・spec はいまのままで答えと合うので、成果物は変えない。premise の処置は escalated のまま

## code-verify の結論
- 結論: 不一致（7 件。R1〜R7）。`[x]` の 8 項目のうち 7 項目は rc=0 で一致し、1.1 だけが今の木で rc=1（R1）。依頼の欠けは本物の 0.1.0 の zip で正しく 1 件だけ示し、本物の `vcruntime140_1.dll` を足すと通る
- 確かめた範囲: tasks の 8 項目の検証（1.3・3.1・4.2 は `scripts/quiet-run` で全体）、check_scenarios（CH28 の 16 本の印の先を通読）、check-dll-imports の 9 通り・build.sh の 2 通り・check-artifacts の 4 通り（呼び出し・根の exe の for・D7 の 2 つ）の変異（壊して戻した）、mingw で作った本物の PE（遅延読み込みあり・なし）と ELF、本人の PC の 0.1.0 の zip（本物の Rust の exe・Microsoft の DLL）と BuildTools 14.44 の `vcruntime140_1.dll`、本物の EDB 17.12-1 の slim で一覧の 17 個と例外の 19 行を 1 つずつ抜く試し、`plan_fix.py pending`（`[]`）
- 見ていない範囲: PR の CI の `package-artifacts`（組んだ本物の Windows の zip・今の main の根の Rust の exe・ubuntu-24.04 の runner の objdump。PR がまだ無い）、まっさらな Windows Sandbox へのインストール（5.1・確認バッチ）、Windows 10 の System32 に一覧の名前があるか、`release.yml`・`nightly.yml`・`number.yml` の job での実行

## security review（caec666..c9b4895）

見た経路: 配る Windows の zip の中身 —— 差分が足すのは `bundle_vc_runtime` が写す `vcruntime140_1.dll` 1 つだけ。写し元は既存の 2 つと同じ Visual Studio の再頒布の置き場（`vswhere` → `VC/Redist/MSVC/*/x64/Microsoft.VC14*.CRT`、または `ASHIATO_VC_CRT_DIR`）で、写し元を決める行・`cp` の行は差分で変わっていない（tools/release/build.sh:166-179。`git diff` の非コメント行から `cp `・`crt=`・`vswhere`・`Redist` を拾うと自己試験の 1 行だけ）（3）
見た経路: 同梱の効き目 —— 差分の前は `msvcp140.dll` が読む `VCRUNTIME140_1.dll` が pgsql\bin に無く、まっさらな Windows では Windows の DLL の探し順の先（PATH の置き場）まで探しに行っていた。同梱で pgsql\bin で見つかるようになり、植え込まれた DLL を拾う経路はこの名前については閉じる側に動く（2）
見た経路: 組み立て後の zip → `check-artifacts.sh:217` → `check-dll-imports.sh check_zip` → `unzip -d $work/x` → `objdump -p` → 標準エラーへ zip の中の相対パスと DLL の名前だけ。読むのは CI が自分で組んだ zip（ci.yml:837・release.yml:125）と `draft.sh` が引く同じ run の成果物で、外の人の入力は届かない。出すのは配布物の中のファイル名だけで、記録の中身・秘密は通らない（3）
見た経路: `../` と絶対パスの項目を持つ zip を `check_zip` に渡す —— unzip が絶対パスを剥がし `../` の項目で失敗し、検査は rc=1（`NG: zip を展開できない`）で落ちる。置き場の外にファイルは出来ず、使い捨ての置き場も残らない（4）
見た経路: 例外の表の差し替え口 `ASHIATO_DLL_IMPORT_EXCEPTIONS` —— 環境変数でだけ変わり、`.github/workflows` も `tools/` のどの台本も設定しない（`grep -rn ASHIATO_DLL_IMPORT_EXCEPTIONS .github tools` は check-dll-imports.sh の中だけ）。CI を書き換えられる人にしか使えず、新しい入口にならない（3）
見た経路: 依存 —— crate・npm・gradle は増えない。新しく使う道具は `objdump`（binutils）と標準ライブラリだけの `fake-pe.py`（試験の偽の PE。配布物には入らない）（2）
安全の決め手: 「この差分が配布物に足すのは、既存の 2 つと同じ写し元からの Microsoft の `vcruntime140_1.dll` 1 つだけで、ほかの差分は CI が自分の zip を読む検査の道具」—— 確かさ 4。`tools/release/build.sh --self-test-vc-runtime`（rc=0、`OK: VC ランタイムの自己試験`。3 つを写し、1 つ欠けた置き場では `bundle_vc_runtime` が落ちる）と、`../../escaped-ch28sec.dll`・`/tmp/abs-ch28sec.dll` を持つ zip を `check-dll-imports.sh` に渡した台本（rc=1、`/tmp/abs-ch28sec.dll`・`$T/escaped-ch28sec.dll`・`/tmp/escaped-ch28sec.dll` は無し、`TMPDIR` の使い捨ての置き場は空）
見ていない範囲: CI の runner の Visual Studio の再頒布の置き場そのものの真正さ（写し元は差分の前と同じで、この差分は変えない）、インストール先の pgsql\bin の書き込み権限（ST55 側）

指摘なし

範囲外: 例外の表の 10 行（perl540・python312・tcl86t・libxslt）の DLL は差分の前から zip に無く、まっさらな Windows では拡張を読み込むときに PATH の先まで探す。読み込ませるには DB の superuser が要り、この差分は配布物の中身を変えていない（表は既存の欠けを記録しただけ）

## /code-review（caec666..005820f）

見た: Claude Code の組み込みの `/code-review`（4 件）。写しは scripts/code_review_record.py

## R8. D1 makes `vc_runtime_dlls` in build.sh the one list of VC runtime DLLs, and docs/release.md tells people to add new VC runtime names only there. But several places still hard-code the same three names: the `check_artifacts` presence loop, `build.sh --self-test-vc-runtime` (both the fake CRT folder and `want`), `VC_FILES_LINE` in draft.sh, and `win_fixture`. Fix: build these lists from `vc_runtime_dlls`, or pull the names from one shared file.
- 成果物: tools/release/check-artifacts.sh:341
- 根拠: Someone follows docs/release.md and adds concrt140.dll to `vc_runtime_dlls`. `build.sh --self-test-vc-runtime` only creates three files in the fake CRT folder, so `bundle_vc_runtime` dies with 'VC の実行時の DLL が無い: …/concrt140.dll' and the package-linux self-test turns red. The `check_artifacts` loop keeps checking only the old three names. If a name is ever dropped from the array, that loop fails the build.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D1
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）

## R9. The D7 check compares the licence list with the zip using `comm` on `printf '%s\n' "$listed"`. When either side is empty, that printf still emits one blank line, and `comm` reports the blank line as a difference. Fix: compare with `grep -v '^$'` on both inputs, or test for an empty side first and print a clear message such as 'files: の行が無い'.
- 成果物: tools/release/check-artifacts.sh:126
- 根拠: The notices file has the `== Microsoft Visual C++ Runtime` heading but no `files:` line, while the zip has the three DLLs. The check fails as it should, but the message after the colon is empty: 'zip に有る … 許諾の一覧に無い: ' is followed only by the three names, and in the reverse case only by a stray blank. When the zip has no VC DLLs and the list does, the message 'zip に無い' contains just a space instead of DLL names.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D7
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）

## R10. The script runs with `set -o pipefail` and checks objdump with `objdump -i | grep -q pei-x86-64`. `grep -q` exits on the first match, so objdump can be killed by SIGPIPE while still writing. The pipeline then fails and the script stops with 'objdump が Windows の PE を読めない'. Fix: store the output in a variable before grepping, as the check_artifacts change in this same PR already does for unzip.
- 成果物: tools/release/check-dll-imports.sh:297
- 根拠: On a binutils build with many targets (`--enable-targets=all`, or mingw binutils), `objdump -i` prints more than one stdio buffer. grep exits after it sees pei-x86-64, objdump gets SIGPIPE (exit 141), and the CI package check fails intermittently even though objdump can read PE. With the local Ubuntu objdump (2.3KB of output) the race is unlikely.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D9
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R11. The stale-exception loop reads the exceptions file with `IFS=$'\t' read`, which keeps a trailing CR, but the awk lookup uses `tolower($2)` the same way. If the table has CRLF line endings (for example after editing on Windows), the DLL name is stored as `perl540.dll\r`. Every exception row is then reported as stale and the real imports are no longer exempted. Fix: strip `\r` when reading the table, in both the awk lookup and the read loop.
- 成果物: tools/release/check-dll-imports.sh:342
- 根拠: dll-import-exceptions.txt is saved with CRLF. The plperl.dll / perl540.dll row no longer matches in awk because `$2` ends in \r, so the real EDB zip fails with 'perl540.dll が … 無い'. The read loop also prints 'NG: 古くなった例外' for every row.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D4
- 判定: ADDRESSED（re-review 1 @02d099e9171bdb206109b7b8a71883b22c1e45e2）
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## final review（caec666..ea8945f）

見た: whole-branch の final reviewer（`requesting-code-review` の `code-reviewer.md`）。R1〜R11 の直しが HEAD で効いていることと、Task の ⚠️（`check_windows_contents`・`self_test` からの呼び出し・release.md の手順の実在・CI の `package-artifacts` の配線・Q6/Q7 と表の pgxs の 9 行）を確かめた。Critical・Important は無し。結論は「条件つきで merge してよい（CI の `package-artifacts` が緑になること）」。以下は Minor・nit で、どれも欠けを見逃す方向ではない。Task の Minor のうち T3 F2・T3 F3 は、HEAD では当たらないので書かない。

## R12. `windows-system-dlls.txt` を読むときに CR を落としていない。一覧が CRLF だと、全部の system DLL が「無い」になる
- 成果物: tools/release/check-dll-imports.sh:35-38
- 根拠: 使い捨ての worktree で一覧を CRLF にし、KERNEL32 だけを読む偽の zip に当てた → `NG: ashiato-server.exe: KERNEL32.dll が…無い` rc=1。LF に戻すと rc=0。R11 で例外の表には CR を落とす処置を入れたが、一覧の側には無い（Task 1 の F4 がまだある）。落ちる方向に倒れるので見逃しは起きないが、原因の分かりにくい赤になる
- kind: technical
- 提案: 読み込みのループに `line="${line%$'\r'}"` を足し、CRLF の一覧を置く試しを自己試験に足す
- 処置: fixed D3
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R13. 3.1 の「壊した zip の試しは、落ちた理由の文言も grep する」が、rustls の見出しを消す試しだけ漏れている
- 成果物: tools/release/check-artifacts.sh:684-689
- 根拠: `sed -i '/^== rustls /d'` の試し（:689）は `if output=$(check_windows_contents …); then die …; fi` で終わる。`rustls` の見出しが無いことを示す文言（:226 の `更新係の rustls の見出しが無い`）を grep していない。DLL の検査（:217）が先に走るので、偽の zip の形が崩れて別の理由で落ちても、この試しは緑のまま残る
- kind: technical
- 提案: `grep -Fq 'rustls の見出しが無い' <<<"$output" || die …` を足す。あわせて、677・681 の試し（PostgreSQL の許諾の見出し・THIRD-PARTY-NOTICES.txt の欠け）は grep を持つが、通したときの die の文言が「rustls の無い依存一覧を通した」で中身と合わないので、それぞれの中身に合わせる
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）

## R14. 読み込みの検査で落ちたときの die の前置きが「読み込む DLL が欠けている」で固定。原因がほかの場合と区別できない
- 成果物: tools/release/check-artifacts.sh:217
- 根拠: `check-dll-imports.sh` は、DLL の欠けのほかに、objdump が PE を読めない・ELF・遅延読み込み・例外の表の行が `pgsql/lib/` の外・古い例外・postgres.exe の読み込みが 0 件でも落ちる。どれでも前置きは「Windows の zip の読み込む DLL が欠けている」になる。後ろに `$dll_out` を付けるので原因は読めるが、前置きを読んで誤解しうる（Task 3 の F4 がまだある）
- kind: technical
- 提案: 前置きを「Windows の zip の読み込む DLL の検査で落ちた」のように中立にする
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）

## R15. docs/release.md の直し方は名前で選ぶ 4 通りだけで、名前に依らない落ち方の直し方が無い
- 成果物: docs/release.md（読み込む DLL の検査が落ちたときの箇条）
- 根拠: 次の場合の直し方が無い。①zip にはあるが、読む側から見えない置き場にある（4.2 で `VCRUNTIME140.dll` が pgxs から見えなかった例。`pgsql/bin` にあるので `vc_runtime_dlls` に足しても直らない）、②PE として読めない・遅延読み込みの表を持つ（R2・R3 で足した NG）、③例外の表の行は `pgsql/lib/` の下に限る（R4 で足した NG）。Task 4 の F2 がまだあり、R2〜R4 で増えた落ち方の分だけ広がった
- kind: technical
- 提案: 箇条を足す。見えない置き場なら、見える置き場へ写すか、例外にするかを決める（例外は `pgsql/lib/` の下だけ）。PE でない・遅延読み込みなら、そのファイルを調べる
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R16. spec の「`pgsql/bin` と `pgsql/lib` の exe と dll」が、下の階層を含むかが曖昧。実装は直下だけ
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/specs/distribution/spec.md:6
- 根拠: 実装（`visible_dir`）は `pgsql/lib` の直下だけを `pgsql/bin` から見る。`pgsql/lib/pgxs/src/test/…` の exe は「それ以外の場所」として自分の置き場を見る。10 行目の例外（pgxs の exe）はこの読みに依るが、6 行目は「直下」と書いていない（Task 4 の F3 がまだある）
- kind: technical
- 提案: 6 行目を「`pgsql/bin` と `pgsql/lib` の直下の exe と dll」にする
- 処置: fixed D2
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）

## R17. objdump の Scenario の自己試験が `shows "objdump" "PE"` で、spec の THEN の文言を見ていない
- 成果物: tools/release/check-dll-imports.sh:164
- 根拠: spec の THEN は「objdump が Windows の PE を読めない」で落とす。試験は 2 つの語が出ることだけを見る。変異では落ちるので実害は無いが、別の文言の NG（例: `PE として読めない`）でも通る（Task 1 の F2 がまだある）
- kind: technical
- 提案: `shows "objdump が Windows の PE を読めない"` にする
- 処置: fixed 1.3
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R18. 偽の objdump の台本が、本物の objdump のパスを引用せずに埋めている
- 成果物: tools/release/check-dll-imports.sh:161
- 根拠: `printf '…exec %s "$@"\n' "$(command -v objdump)"`。objdump のパスに空白があると偽の objdump が壊れる（Task 1 の F3 がまだある。nit）
- kind: technical
- 提案: `%q` で埋める
- 処置: fixed 1.3
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R19. `build.sh --self-test-vc-runtime` の欠けた場合の試しが、rc≠0 だけを見て stderr を捨てている
- 成果物: tools/release/build.sh:424
- 根拠: `if (ASHIATO_VC_CRT_DIR="$crt" bundle_vc_runtime "$bin") 2>/dev/null; then`。`vcruntime140_1.dll` の欠け以外の理由で落ちても試験は通る（Task 2 の F2 がまだある。nit）
- kind: technical
- 提案: stderr を受け取り、`vcruntime140_1.dll` を名指しする `die` の文言が出ることを確かめる
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 2 @442951fe1b6e235a27f294eaa9325ee1dece9779）

## final review（caec666..cf2cb22）

見た: 2 回目の whole-branch の final reviewer（`requesting-code-review` の `code-reviewer.md`）。直しの commit 442951fe1（R12〜R19）が HEAD で効いていることを、変異（R12・R19）と自己試験（`check-dll-imports.sh --self-test`・`build.sh --self-test-vc-runtime`・`check-artifacts.sh --self-test` を HEAD で rc=0）で確かめた。docs/release.md の箇条が引く文言は check-dll-imports.sh の NG の文言と全部一致する。Task の Minor・⚠️ の残り（T1 F2〜F4・T2 F2・T3 F4・T4 F2/F3）は R12〜R19 で処置済み。Critical・Important は無し。結論は「直しを入れれば merge してよい（CI の `package-artifacts` が緑になること）」。直した後の証跡に 3.1 が無い（evidence.jsonl の直しの後の記録は 1.3・2.1・4.1・4.3 だけ）ので、settle で `scripts/verify-run 3.1` を取り直すのが筋（この席で HEAD に当てて rc=0 は確かめた）。

## R20. R16 が半分だけ直っている。design D2 と visible_dir の注釈に「直下」が無く、spec と食い違う
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/design.md:35、tools/release/check-dll-imports.sh:10
- 根拠: spec.md:6 は「`pgsql/lib` の直下の exe と dll」に直した（R16）。design.md:35 は「`pgsql/bin` と `pgsql/lib` の exe・dll は `pgsql/bin`」のまま、check-dll-imports.sh:10 の注釈も「pgsql/bin と pgsql/lib は pgsql/bin」のまま。例外の表の pgxs の 9 行は「下の階層は自分の置き場を見る」読みに依るので、design を読む人が R16 と同じ曖昧さに当たる
- kind: technical
- 提案: design.md:35（と :37 の「外」）と visible_dir の注釈に「直下」を足す
- 処置: fixed D2
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R21. docs/release.md の「例外の表の行は pgsql/lib の下に限る」の直し方が、Windows の一覧へ無条件に逃がすことを許す
- 成果物: docs/release.md:55
- 根拠: 「その行を消し、欠けた DLL を同梱するか Windows の一覧に足して直す」。表の行が `pgsql/bin` や根を指すのは、多くは同梱が要る欠けを隠そうとした場合（R4 の趣旨）。VC ランタイムの名前は一覧の自己試験（`^(vcruntime|msvcp|concrt)`）が止めるが、ほかの第三者の DLL は一覧に足せてしまい、本物の欠けを見逃す読み方になる
- kind: technical
- 提案: 「Windows に入っている DLL のときだけ一覧に足す（ほかは同梱する）」と条件を書く
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R22. 一覧の差し替え口 `ASHIATO_WINDOWS_SYSTEM_DLLS` が増えたが、注釈と security review の記録に無い（nit）
- 成果物: tools/release/check-dll-imports.sh:22
- 根拠: R12 の試しのために足された。設定しているのは自己試験だけ（`grep -rn` で確認）。security review の節は `ASHIATO_DLL_IMPORT_EXCEPTIONS` についてだけ「CI を書き換えられる人にしか使えない」と記録している。害は無いが、差し替え口の記録が実態と合わない
- kind: technical
- 提案: 注釈に「自己試験用」と書く。code.md の security review の節に 1 行足すとなお良い
- 処置: fixed D3
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## R23. R12 で一覧から落とすのは CR だけで、行末の空白は残る（nit）
- 成果物: tools/release/check-dll-imports.sh:36
- 根拠: Task 1 の F4 は前後の空白も挙げていた。行末に空白のある行の名前は効かず、落ちる側に倒れる（見逃しにはならない）
- kind: technical
- 提案: 任意。前後の空白も落とす
- 処置: fixed D3
- 判定: ADDRESSED（re-review 3 @1e106cb52c360928be91ef0873ad5f32e24a3015）

## 手 7: 機械が承認した検証コマンドの訂正（machine-corrections・2026-12-03）
- 1.1（at 2026-12-03T03:53:31+00:00。新しいコマンド `./openspec/changes/ch28-bundle-vcruntime140-1/verify-1.1.sh`）: 落ちた。指摘なし
  - 例外の表から使わない言語の拡張の行を 1 つ消す → rc=1（`使わない言語の拡張の行が 10 でない: 9`）／`fake-pe.py:108` で読み込む DLL の最後の 1 つを書かない → rc=1。戻した後、`git status --porcelain`・`git diff` は壊す前と同じ、rc=0 に戻る
  - 新しい入口は pgxs の試験の道具の 9 行を数えない。この 9 行は 4.2（本物の zip・本番の表）が守る（手 4 で 1 行ずつ消すと rc=1）。記録は `correction-review.md`
