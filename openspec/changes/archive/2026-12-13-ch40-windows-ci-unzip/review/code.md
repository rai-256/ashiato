<!-- 処置の判定: re-review -->

# CH40 code-verify（base 99c0554 .. HEAD 0372913）

## 申告と実測

申告: 7/9（`[x]` は 1.1・1.2・1.3・2.1・2.2・2.3・2.4。3.1・3.2 は人間の確認待ち〔物理: deploy〕で未）

| 項目 | 検証コマンド | 実測 rc | 一致 |
|---|---|---|---|
| 1.1 | `windows-unzip.sh --self-test` の 8 場合の行を grep | 0（8 行すべて出る） | 一致 |
| 1.2 | Linux で unzip がある時に入れず、場所を出し、`GITHUB_PATH` に書かない | 0（出力: `unzip: /usr/bin/unzip` / `zipinfo: /usr/bin/zipinfo`） | 一致 |
| 1.3 | `chain` の job に 1 行 | 0 | 一致 |
| 2.1 (1) | base の workflow を `--check-workflows` が rc=1 で落とす | 0（4 job の名前を出して落ちる） | 一致 |
| 2.1 (2) | `--check-workflows` | 0 | 一致 |
| 2.1 (3) | `check-guards.sh workflows && --self-test` | 0 | 一致 |
| 2.1 (4) | `ALLOWED_CMDS` に 1 語足しただけ | 0 | 一致 |
| 2.2 | ほかの workflow の検査 9 本 | 0 | 一致 |
| 2.3 | 足した step の外が base と同じ・4 job の checkout の直後に置く | 0 | 一致 |
| 2.4 | 触ったファイルが範囲の中だけ | 0 | 一致 |

[x] のコマンドはすべて実在し、rc=0 になった。不一致は、コマンドが見ていない所で出た（R1〜R5）。

- 手 1: 埋め込みの zip（`ZIP_B64`）を python の `zipfile` で別に読んだ。`testzip()=None`、中身は `hello.txt` 1 つ（無圧縮）、本文は `b'hello\n'`。CRC は `zlib.crc32`=0x363a3020 で、zip のヘッダの値と同じだった。固定値は正しい
- 手 3: 該当なし（確かめた範囲: `.openspec.yaml` は `skip_specs: true` で Scenario を持たない。`check_scenarios.py . ch40-windows-ci-unzip` は rc=0、`scenarios: OK`）
- 手 4: 該当なし（確かめた範囲: `deep.md` は軽い路で「本人の答え」が無い。`docs/changes/CH40.md` にも「本人の決定」が無い）
- 手 7: 該当なし（確かめた範囲: `plan_fix.py pending` → `[]`）

## R1. 入れる前と後の道具の場所の比べ（design D3・完了の判定 3）は、どんな置き方をしても落ちない
- 成果物: tools/release/windows-unzip.sh:189,200-206 / design.md D3 / docs/changes/CH40.md 完了の判定 3
- 根拠: `after="$(snapshot_tools)"`（:205）は、この step 自身の `PATH` で取る。置いたフォルダを `PATH` に足すのは `( … )` の subshell の中（:200-204）だけなので、`after` には置いたフォルダが入らず、`before` と必ず同じになる。
  確かめ方: 一時フォルダに複製を作り、3 か所を変えた。(a) `source` を偽の MSYS2 のフォルダへ差し替える、(b) `cp` を `"$source"/*` に広げる、(c) `check_bin_dir` を外す。偽の MSYS2 のフォルダには `sed` を置いた。`uname`=MINGW64 と `cygpath` も偽にして走らせた結果は `M2 rc=0`、置いたフォルダの一覧に `sed` が出た。そのあと `GITHUB_PATH` を前に足した次の step では、`command -v sed` が置いたフォルダの `sed` を指し、`FAKE-SED` を出した。
  出荷のスクリプトで Git Bash の道具を替えないように実際に守っているのは `check_bin_dir`（`dir-extra-exe ok`）だけだった。比べは落ちることがなく、比べを見る自己試験の場合も無い。
- kind: technical
- 提案: 比べの `after` を `PATH="$(cygpath -u "$windows_dest"):$PATH"` の下で取る（後の step と同じ PATH にする）。そのうえで、置いたフォルダに `sed` を足すと落ちる自己試験の場合を足す。比べを残さないなら、design D3 と完了の判定 3 の文言を `check_bin_dir` に合わせて直す。
- 処置: fixed D3
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R2. 自己試験 `no-unzip-not-windows` は Windows でないときの守り（:191）を消しても緑になる
- 成果物: tools/release/windows-unzip.sh:173-176,191
- 根拠: 一時フォルダの複製で :191 の `case "$platform" in MINGW*|MSYS*) … die …` を消し、`--self-test` を走らせた。結果は rc=0 で、`self-test: no-unzip-not-windows ok` を含む 8 行すべてが出た。
  同じ場合を直に走らせて比べた。消した版は `line 191: /c/msys64/usr/bin/pacman.exe: No such file or directory` の rc=127、元の版は `NG: unzip と zipinfo が無く、Windows でもない: Linux` の rc=1。自己試験は「rc≠0」しか見ないので、守りが無くても `pacman.exe` が無いことで落ち、緑になる。
  あわせて、この場合は `PATH` に `uname` しか置かないので、元の版でも :5 で `dirname: command not found` が出る（実行の出力より）。
- kind: technical
- 提案: この場合で rc=1 と、stderr の `Windows でもない` を確かめる。`dirname` を `PATH` に足すか、`ROOT` を `${BASH_SOURCE%/*}` で組んで、余計な失敗を消す。
- 処置: fixed D5
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R3. 「既に使える」分岐は版をログに出さない（design D3）。そのため tasks 3.1 の済みの条件が、この分岐では満たせない
- 成果物: tools/release/windows-unzip.sh:217-221 / design.md D3（:54-55「見つけた場所と版をログに出して」）/ tasks.md 3.1
- 根拠: tasks 1.2 の実行の出力は `unzip: /usr/bin/unzip` と `zipinfo: /usr/bin/zipinfo` の 2 行だけで、`unzip -v` の 1 行目（版）が無い。
  tasks 3.1 の済みの条件は、`package-windows` のログを `grep -E 'UnZip|Info-ZIP'` して 1 行以上あることを求める。実行環境が `unzip` を戻した回（D3 の「この step は何もしなくなる」場合）は、この step の出力に該当の行が無い（job のログのほかの所に出るかは見ていない）。
  版を出すのは入れる分岐（:207）だけ。
- kind: technical
- 提案: 見つけた分岐でも `unzip -v | head -n 1` を出す（design D3 のとおり）。
- 処置: fixed D3
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R4. PATH に使えない `unzip` があると、MSYS2 から入れずに理由を出さないまま止まる
- 成果物: tools/release/windows-unzip.sh:217-219 / design.md D3
- 根拠: 偽の `PATH`（`uname`=MINGW64。`unzip` と `zipinfo` は、`/tmp` の形の場所を読めないふりをして rc=9 で返す偽）で、元のスクリプトを `bash -x` で走らせた。
  `probe_unzip` の `unzip -t` が落ち、`set -e` でそのまま rc=9 で終わった。`install_unzip`・`pacman` には届かず、`NG:` の行も出ない。
  design D2 が「`/tmp` の形の場所を読めない」と退けた Windows ネイティブの Info-ZIP（Chocolatey など）を、実行環境が PATH に戻した場合に当たる。このとき step は、MSYS2 の側へ移る代わりに、原因の行を出さずに落ちる。
  音を立てて止まるので、記録は失われない。
- kind: technical
- 提案: 確かめが落ちたら `NG: 見つけた unzip（<場所>）は Git Bash の場所を読めない` を出して `install_unzip` へ進む。止める方を選ぶなら、その旨を design D3 に書き、理由の行は出す。
- 処置: fixed D3
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R5. `--check-workflows` は `runs-on` を式で書いた Windows の job を黙って対象から外し、見た job の数を出さない
- 成果物: tools/release/windows-unzip.sh:65,86-88
- 根拠: 一時フォルダの写しを作り、`ci.yml` の `package-windows` を `runs-on: ${{ matrix.os }}`（`strategy.matrix.os: [windows-latest]`）に替えた。さらに `windows-unzip.sh` の step を消して `--check-workflows <写し>` を走らせると、rc=0 で何も出さなかった。
  判定は `runs-on` の文字列に `windows` が含まれるかだけで決める（:65）。式で書いた job は対象から外れ、通った時も見た job の数を出さない。そのため、対象が 0 になったことを緑と見分けられない。今の木の `--check-workflows` も rc=0 で、出力は無い。
  今の 5 つの Windows の job はどれも `windows-latest` の直書きなので、いま漏れている job は無い。
- kind: technical
- 提案: 見た job の名前と数を出し、期待する 4 つ（tasks 2.3 と同じ組）より少なければ落とす。もしくは、`runs-on` が式の job を「判定できない」で落とす。
- 処置: fixed D5
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## 手 6 で確かめて指摘にしなかったもの

- `/usr/bin/(unzip|zipinfo)` を直に呼ぶ所（切らずに grep した: `check-artifacts.sh` 18 か所・`install-check.sh` 1・`pgsql.sh` 1）。`/usr/bin/unzip` はこの直しでは戻らない。どれも Windows の job には届かない。
  - `pgsql.sh` は `build.sh:207,211` から `fetch`・`slim` だけが呼ばれる。`--self-test` を Windows の job から呼ぶ所は無い（`sandbox-probe.sh` は workflow から呼ばれない）
  - `install-check.sh --self-test` は `ci.yml:933`（chain、ubuntu-24.04）でだけ走る
  - `check-artifacts.sh` を直に・間接に呼ぶ所はどれも ubuntu-24.04 の job だった。直には ci.yml:583（package-linux）と :874（package-artifacts）。間接には `number.sh`（number.yml の number・place）、`publish-nightly.sh`（nightly.yml の publish）、`label.sh`（label.yml）
- Windows の job の数え漏れ。`runs-on: windows` は ci.yml:330・591・769、nightly.yml:56、number.yml:91 の 5 つある。:330 の `collector-windows-runtime` は `tools/release/` を呼ばず、`unzip` も使わない（cargo test と pwsh だけ）。`label.yml`・`vulns-nightly.yml` に Windows の job は無い

## code-verify の結論
- 結論: 不一致（5 件。R1・R2・R3・R4・R5）。[x] の 7 項目の検証コマンドはすべて実在し rc=0。ずれは、コマンドが見ていない所で出た。道具の比べが落ちない（R1）、自己試験が守りを観測していない（R2）、見つけた分岐が版を出さず 3.1 の条件と合わない（R3）、使えない unzip で入れずに止まる（R4）、workflow の検査が式の `runs-on` を黙って外す（R5）
- 確かめた範囲: [x] の全検証コマンドを実行した。`--self-test` と埋め込みの zip を python で別に読んだ。一時フォルダの複製で 3 つの守り（:191・道具の比べ・`--check-workflows` の対象）を壊し、偽の Windows（`uname`・`cygpath`・`pacman`）で入れる分岐を走らせた。使えない unzip の経路を走らせた。`check_scenarios.py` と `plan_fix.py pending` を走らせた。5 つの workflow の Windows の job と、`/usr/bin/unzip` を直に呼ぶ所と、それを呼ぶ job の runner を grep した。作業ツリーは前後で `git status --porcelain`・`git diff` が同じ
- 見ていない範囲: Windows の実機（runner）での D2 の挙動。写した MSYS2 の `unzip.exe` が Git Bash の下で起動するか、MSYS2 の DLL の置き場所から決まる根 `/` と Git Bash の `/tmp` が合うか、`pacman -S`（`-y` 無し）で取れるか。PR がまだ無い（`gh pr list --head feat/ch40-windows-ci-unzip` → `[]`）ので、PR と main の CI（tasks 3.1・3.2）も見ていない

## security review（99c0554..fdd93e9）

見た経路:
- `number.yml` `build-windows`（配布物を組む）: checkout → `windows-unzip.sh` → `pacman -S unzip`（MSYS2 の配布元から取得）→ `$RUNNER_TEMP/windows-unzip/bin` → `GITHUB_PATH` → `build.sh:209` が同梱の PostgreSQL の zip をこの `unzip` で展開 → 下書きのリリースへ（3）
- 同じ step の権限: 4 つの job とも `permissions: contents: read`、checkout は `persist-credentials: false`、この step に `env`・`secrets.*` は無い（`ci.yml:594-598,771-774`、`number.yml:91-99`、`nightly.yml:57-61`）（3）
- `ci.yml` `install-windows`: 後の step（`ci.yml:842-851`）が `secrets.HARNESS2_TOKEN` を受ける。前に足すのは `unzip.exe`・`zipinfo.exe`・`*.dll` だけのフォルダ（`check_bin_dir` `windows-unzip.sh:30-41`）で、`python`・`git` の解決は変わらない（3）
- `GITHUB_PATH` に書く値は固定の `$RUNNER_TEMP/windows-unzip/bin` の `cygpath -w` だけで、外から来る値を含まない（`windows-unzip.sh:197-200`）（3）
- 展開する zip は台本の中の固定の base64（`probe_unzip`）と、自前で組んだ／`pgsql.sh fetch` が取る配布物だけ。端末・取り込みの私的データはこの差分のどの経路にも流れない（3）
- `check-guards.sh` の `number_steps`: `ALLOWED_CMDS` に 1 語足しただけで、`FORBIDDEN`（gh・git・curl・bash など）と action の許可リストは不変（4）
安全の決め手: 新しい step は権限 `contents: read`・token を持たない checkout・`env` なしで走り、外から来る値を `GITHUB_PATH` にもコマンドにも入れない。私的データ・秘密に届く経路を足していない —— 確かさ 3（file:line で辿った）。`number.yml` の守りが引き続き直書きの禁止語を落とすことは 4: `tools/release/check-guards.sh workflows` rc=0、`tools/release/windows-unzip.sh --self-test` が 8 件 `ok`、`--check-workflows` rc=0
見ていない範囲: Windows の runner 上の MSYS2 の `pacman.conf`（`SigLevel`・鍵束）と、実際に入る `unzip` の版。手元が Linux なので Windows での実行は辿っていない

## R6. 配布物を組む `number.yml` `build-windows` が、版を固定しない MSYS2 の `unzip` をその場で取得し、同梱の PostgreSQL の展開に使う
- 成果物: tools/release/windows-unzip.sh
- 根拠: `windows-unzip.sh:191` `pacman -S --noconfirm --needed unzip`（版の指定なし）→ `:197-200` で `GITHUB_PATH` に前置き → `number.yml` `build-windows` の `build.sh server-windows` → `build.sh:209` `unzip -q "$archive" -d "$extracted"` → `pgsql.sh slim` → 配布の zip。取得したものの完全性は pacman の署名検査（runner の `pacman.conf` の `SigLevel`）だけに頼り、台本はそれを確かめず、`unzip.exe` の sha256 もログに残さない（`:203-205` は版の 1 行と名前だけ）。署名検査が効いているかは未証明（Windows で走らせていない）（確かさ 3。署名の部分は 1）
- kind: defer
- 提案: 入れた `unzip.exe`・`zipinfo.exe`・DLL の sha256 と `pacman -Q unzip` を step のログに出し、実行環境が変わったときに比べられるようにする。署名検査の前提（`SigLevel = Required`）を CI の run の出力で一度確かめ、D2 に書き足す。実行環境が `unzip` を戻したら（D3）、この取得の経路ごと消える
- 処置: fixed D2
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## /code-review（99c0554..40693ae）

見た: Claude Code の組み込みの `/code-review`（10 件）。写しは scripts/code_review_record.py

## R7. The check that Git Bash tools did not move can never fail. It takes the before and after snapshots with the same, unchanged PATH, because writing to GITHUB_PATH only affects later steps and the probe changes PATH only inside a subshell. Fix: take the after snapshot with the new directory in front of PATH, e.g. `after="$(PATH="$(cygpath -u "$windows_dest"):$PATH" snapshot_tools)"`.
- 成果物: tools/release/windows-unzip.sh:199
- 根拠: If a later change lets sed.exe or grep.exe into the directory (for example a check_bin_dir bug, or the D2 fallback changing what gets copied), those tools would shadow Git Bash's in every later step. before==after still holds, so the step passes, and design D3's promise to confirm on the spot that Git Bash's tools were not replaced does nothing.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D3
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R8. MSYS2's msys-2.0.dll is copied into `$RUNNER_TEMP/windows-unzip/bin` along with unzip.exe. The MSYS2 runtime works out its root `/` from where the DLL sits, so the copied unzip treats `/` as `$RUNNER_TEMP/windows-unzip`. A path like `/tmp/tmp.X/sample.zip`, passed unconverted under MSYS_NO_PATHCONV=1, then points to a different place than Git Bash's /tmp, and probe_unzip (and install-check.sh after it) fail. Fix: implement design D2's fallback (1) now: put only unzip.exe and zipinfo.exe alongside Git for Windows' msys-2.0.dll, and copy no MSYS2 DLLs.
- 成果物: tools/release/windows-unzip.sh:194
- 根拠: On a windows-2025 runner, `unzip -t /tmp/tmp.abc/sample.zip` cannot find the file, so the step goes red. package-windows, install-windows and build-windows in number.yml all fail at their first step.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: Linux の再現環境では MSYS2 の実行時ライブラリと Git for Windows の `/tmp` の対応を観測できず、D2 はこの症状を PR の Windows CI で確認した時だけ (1) へ反転すると正本に定めている。実行結果・run 番号の無い確かさ 2 の主張だけで既定の経路を反転すると、実機で比較する D2 の仮決めを失う。現行経路は `probe_unzip` が失敗時に後続 step の前で停止し、3.1 の CI 確認が反転条件を判定する。
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R9. pacman runs as `-S` only. It never refreshes the package list (-Sy) and never retries, even though design D2 says to refresh with `pacman -Sy` and try once more when the package list is stale or the download fails. Fix: if the first `pacman -S` fails, run `pacman -Sy --noconfirm --needed unzip` once.
- 成果物: tools/release/windows-unzip.sh:189
- 根拠: The runner image's MSYS2 package list is stale and the unzip version it names has been removed from the mirror, so the download returns 404. The step fails right away and every Windows job is red, including the release build in number.yml.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D2
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R10. Every `*.dll` in `C:\msys64\usr\bin` is copied (hundreds of files), not just the DLLs unzip needs, and that directory goes to the front of PATH for all later steps through GITHUB_PATH. Design D2 says to copy only 'the MSYS2 DLLs it loads'. Native Windows programs such as cargo, node or the PostgreSQL tools could pick up a different DLL with the same name from it. Fix: copy only the DLLs unzip.exe and zipinfo.exe depend on (find them with `ldd` or `objdump -p`).
- 成果物: tools/release/windows-unzip.sh:193
- 根拠: In a later step, a native program loads an MSYS2-built DLL from the front of PATH instead of the one it expects, and crashes or behaves differently. It works on the Linux self-test and breaks only on the runner, so the cause is hard to trace.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D2
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R11. number.yml's build-windows release build now fetches an unpinned package from the network with pacman. The number.yml guard forbids curl and wget, and this script gets around it; nothing checks the version or hash of the package it installs, so release builds are not reproducible. Fix: compare the installed unzip version and hash against expected values and stop on a mismatch, or at least record them in the release evidence.
- 成果物: tools/release/windows-unzip.sh:189
- 根拠: A mirror, or an updated package, ships a different unzip.exe, which build-windows in the release build then uses as is. The release output can change with nothing in the repo noticing.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D2
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R12. When unzip is already available, the script logs only where unzip and zipinfo are, not their versions, although design D3 says to 'log where they were found and their version'. Fix: also print `unzip -v | head -n 1`.
- 成果物: tools/release/windows-unzip.sh:215
- 根拠: When the runner image puts unzip back, the step log has no version, so the version comparison design D2 expects ('to compare when the runner changes again') cannot be done.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D3
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R13. The no-unzip-not-windows case only checks for rc≠0, so it passes even when the script fails for some other reason. With PATH containing only uname, dirname and mktemp are missing too, so a failure partway through still counts as success. Fix: check that stderr contains `Windows でもない` ("not Windows either").
- 成果物: tools/release/windows-unzip.sh:175
- 根拠: Someone breaks the platform check in install_unzip, e.g. it stops dying on Linux, but the script still fails on another missing command. The self-test stays green.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R14. self_test cleans up its temp directory with `trap ... RETURN`, but a failure under set -e (for example check_workflows failing in workflow-ok) exits without returning, so the RETURN trap never runs and the directory under /tmp is left behind. Fix: use an EXIT trap as well, or run self_test in a subshell with an EXIT trap.
- 成果物: tools/release/windows-unzip.sh:92
- 根拠: Each time the chain job's self-test goes red, a `mktemp -d` directory containing copies of the workflows stays behind on the developer's machine.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R15. check_workflows does not check that the step right after checkout is a dict before calling `step.get`. It also detects Windows only by the literal runs-on string, so a job whose runs-on is a matrix expression like `${{ matrix.os }}` is never checked. Fix: report a non-dict step as an error, and expand matrix values when evaluating runs-on.
- 成果物: tools/release/windows-unzip.sh:77
- 根拠: A Windows job using a matrix (runs-on: ${{ matrix.os }}) is added and forgets to call windows-unzip.sh. --check-workflows passes it, and CI fails with `unzip: command not found`.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R16. The usage text in the header comment and in the `*)` branch does not mention `--check-dir`, the option self_test relies on. Fix: add `--check-dir <dir>` to both usage strings.
- 成果物: tools/release/windows-unzip.sh:222
- 根拠: A maintainer reads the usage, never learns that --check-dir exists, and repeats the same check some other way.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 1 @d48bb29e3339fe47fe41a3b701367c31f271aa55）
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## settle_review（re-review 1 @d48bb29）: 処置の直しが新しく壊したもの

## R17. `if probe_unzip` の中では errexit が効かず、`unzip -t` と `zipinfo` の失敗が、最後の test が通れば隠れる。以前の既存分岐は errexit 下で走っていた。
- 成果物: tools/release/windows-unzip.sh
- 根拠: tools/release/windows-unzip.sh:266（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed D3
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R18. `objdump` が Git Bash の PATH に無いと、process substitution の失敗は set -e に拾われず、DLL が一つも写されない。後で probe が落ちて止まるので黙って通ることはないが、原因が分かりにくい。
- 成果物: tools/release/windows-unzip.sh
- 根拠: tools/release/windows-unzip.sh:238-243（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed D2
- 判定: ADDRESSED（re-review 2 @35749d4b2d230adf64a4b5daf5ecf230d8745c13）
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## final review（99c0554..25ae137）

final reviewer の手元の実測: `--self-test` は 10 場合すべて ok（rc=0）、`--check-workflows` は rc=0、`check-guards.sh workflows` は rc=0。本物の Info-ZIP がある Linux で引数なしに走らせると、場所と版（`UnZip 6.00 … Info-ZIP`）を出して rc=0、`GITHUB_PATH` は空のまま。R1〜R18 の処置は、R8 を除いて Linux で見られる範囲では健全だった。Task 1 F2・F3・F5・F6・F7 と Task 2 F1・⚠️（2.2 は PATH を上書きして取った）は直さなくてよいと仕分けた（F7 は空振りしても赤に倒れる。F1 は記録だけの問題で、素の環境で緑になるかは 3.1 の run が確かめる）。

## R19. Windows で入れる経路（`install_unzip`）はまだ一度も走っていない。最初の run で D2 の反転が要る見込みが高い
- 成果物: tools/release/windows-unzip.sh:234-272 / design.md D2 / tasks.md 3.1
- 根拠: `git branch -r --contains 25ae137` は空で、`gh run list --branch feat/ch40-windows-ci-unzip` も 0 件。R6〜R11・R18 の直しはすべてこの関数の中にあるが、Linux の試験が通るのは「Windows でない」の入口だけ。
  Git for Windows の `/tmp` は、`/etc/fstab` の `usertemp` によって `%TEMP%` に写されている。一方、写した先の `$RUNNER_TEMP/windows-unzip/` には `etc/fstab` が無い。そのため、写した `msys-2.0.dll` から見た根は Git Bash の `/tmp` と食い違い、入れた後の probe が落ちる見込みが高い（R8 と同じ疑い）。
  D2 の (1)（Git の `usr/bin` を使う）へ反転した場合、(1) は「MSYS2 の DLL は写さない」としている。しかし unzip は `msys-bz2-1.dll` を読み込むので、Git for Windows の `usr/bin` にこの DLL が有るかは確かめていない。
  Task 1・Task 2 の ⚠️（Cannot verify from diff）もこの指摘と同じことを指す。
- kind: technical
- 提案: 3.1（この change の PR の CI）で `package-windows`・`install-windows`・`package-artifacts` が緑になるまで merge しないことを、PR 本文か tasks 3.1 にはっきり書く。3.1 のログでは次の 3 つを確かめる。
  1. runner の Git Bash の PATH に `objdump` が有るか
  2. 写した `msys-2.0.dll` の `/tmp` が Git Bash の `/tmp` と同じ所を指すか
  3. (1) へ反転するなら、Git の `usr/bin` に `msys-bz2-1.dll` が有るか
  反転したときは、DLL を写すコード（:246-255）と `check_bin_dir` で `*.dll` を許すところも見直す。
- 処置: fixed D2
- 詳細: `--self-test` が隔離した MINGW/MSYS2 の写しで `install_unzip` を最後まで通し、`pacman`・DLL の収集・`GITHUB_PATH`・probe・道具の場所の比較を検証する。実 runner での D2 の確定は tasks 3.1 のまま残す。
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R20. Windows でしか働かない 2 つの守りは、無効にしても `--self-test` が緑のまま
- 成果物: tools/release/windows-unzip.sh:256,265
- 根拠: final reviewer の変異試験では、:265 の前後の道具の比べを `true` に替えても `--self-test` は緑だった。:256 の `check_bin_dir "$dest"` も同じ。どちらも Windows でしか走らない経路なので、Linux の試験では見られないという限界はある。置いたフォルダに余計な `.exe` があれば `dir-extra-exe` の場合が落ちるので、同じ性質を別の形で守ってはいる。merge は止めない（Minor）。
- kind: technical
- 提案: 比べの部分を関数に切り出し、偽の `PATH` で `sed` を差し替えたときに落ちる自己試験の場合を足す。あるいは、守れない旨を design D5 に書く。
- 処置: fixed D5
- 詳細: 道具の場所の比較を `check_tools_unchanged` に切り出し、異なる `sed` の snapshot を渡すと失敗する `tool-path-changed` の自己試験を足した。`check_bin_dir` の拒否は既存の `dir-extra-exe` で継続して検証する。
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R21. matrix の判定は `${{ matrix.x }}` の形（括弧の内側に空白あり）しか解かず、ほかの式で書いた `runs-on` は黙って Windows でないとみなす
- 成果物: tools/release/windows-unzip.sh:64-71
- 根拠: `${{matrix.os}}`（空白なし）・`${{ inputs.os }}`・`${{ fromJSON(...) }}` は `startswith("${{ matrix.")` に当たらない。どれも `bad` に入らないまま `return False` になる。R15 が防ぎたかった「式で書いた Windows の job を黙って外す」が、形を変えると残る。今の 3 つの workflow に式で書いた `runs-on` は無いので、実害はまだ無い（Minor）。
- kind: technical
- 提案: `runs-on` が `${{` を含み、空白を詰めた matrix の形で解けないものは、すべて `bad` に入れて落とす。
- 処置: fixed D5
- 詳細: 空白を詰めた `${{matrix.os}}` を matrix として解き、matrix 以外の `${{ ... }}` は job 名つきで `bad` に入れる。`expression-unresolved` の自己試験で後者を検証する。
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R22. `WINDOWS_UNZIP_SELF_TEST=1` はどこからも読まれない（Task 1 F4 の残り）
- 成果物: tools/release/windows-unzip.sh:207
- 根拠: スクリプトの中にこの変数を読む所が無い。自己試験の場合で特別な分岐があるように読めてしまう（Minor）。
- kind: technical
- 提案: 変数を消すか、使う所を作る。
- 処置: fixed D2
- 詳細: 隔離したインストール経路の自己試験だけが MSYS2 の写しを `install_unzip` に渡せるよう、この印を読む。通常の実行で写しの場所を指定すると失敗する。
- 判定: ADDRESSED（re-review 3 @c7e89f48c5418f5f6e6b828d18e0443331ac96e2）
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## settle_review（re-review 3 @c7e89f4）: 処置の直しが新しく壊したもの

## R23. install-unzip の自己試験は probe が置いた物を通ることを確かめない。probe は `unzip` を呼ぶが、置くのは `unzip.exe` で、Linux の PATH では引かれない。そのため PATH 上の本物の unzip が試される。PATH に unzip が無い環境ではこの場合が落ちる。
- 成果物: tools/release/windows-unzip.sh
- 根拠: tools/release/windows-unzip.sh:388-401（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: fixed D5
- 詳細: 自己試験だけは配置先の `unzip.exe`・`zipinfo.exe` を指す互換名を PATH に置き、両方が実行された印を検査する。通常の Windows 実行の PATH と probe は変えない。
- 判定: ADDRESSED（re-review 4 @1ffc56d366ff6ac49502373dbca336e6efbab56c）
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## final review（99c0554..f629cb6）

final reviewer（2 回目）の手元の実測は次のとおり。
- `--self-test` は 13 場合すべて ok（rc=0）。`--check-workflows`、`check-guards.sh workflows`、引数なしの実行もすべて rc=0。引数なしでは場所と `UnZip 6.00 … Info-ZIP` を出し、`GITHUB_PATH` は空のまま。
- tasks 1.1・1.3・2.1（1）（4）・2.2・2.3・2.4 を、書かれたとおりに走らせて rc=0。2.1（1）は base の workflow を 4 つの job 名つきで rc=1 で落とした。
- 25ae137 以降、workflow と `check-guards.sh` は変わっておらず、直しはすべて `tools/release/windows-unzip.sh` の中にある。

R4・R17・R18 の直しと、`check_workflows` の守り（shell・式・matrix・対象の範囲）は、変異試験で働いていることを確かめた。
Task の残りは次のように判定した。
- Task 1 F5・F7 と Task 2 F1・⚠️（2.2 は PATH を上書きして取った）は退ける。上書きなしでも 2.2 は rc=0 だった。
- Task 1・Task 2 の ⚠️（Windows の経路）は R24 に残る。

## R24. Windows で入れる経路は、実 runner でまだ一度も走っていない（R19 の続き）。3.1 で確かめる項目が済みの条件に入っていない
- 成果物: tools/release/windows-unzip.sh:280-330 / openspec/changes/ch40-windows-ci-unzip/tasks.md 3.1
- 根拠: `gh pr list --head feat/ch40-windows-ci-unzip` も `gh run list --branch feat/ch40-windows-ci-unzip` も空で、`git branch -r --contains HEAD` も空。
  R19 の処置（偽の MINGW 環境での自己試験）は、Linux での回帰の守りにしかならない。次の疑いは、どれも実 runner でしか解けない。
  - 写した `msys-2.0.dll` から見た根が `$RUNNER_TEMP/windows-unzip` になり、`/tmp/…` が Git Bash と食い違う（R8・R19）。
  - runner の Git Bash の PATH に `objdump` が有るか。
  - `objdump -p` は直接の import しか見ないので、間接の依存（`msys-bz2-1.dll` のさらに先）が欠けるかもしれない。
  どの疑いも音を立てて赤に倒れる形なので、記録は失われない。ただし最初の run で D2 の反転が要る見込みは高い。
  tasks 3.1 の済みの条件が見るのは、3 つの job の結論と `UnZip|Info-ZIP` の行だけ。
- kind: technical
- 提案: 3.1 で `package-windows`・`install-windows`・`package-artifacts` が緑になるまで merge しない。3.1 のログでは次の 3 つを確かめる。
  - (a) `objdump` が見つかったか
  - (b) probe が通ったか（根の食い違いが無いか）
  - (c) 置いたフォルダの DLL の一覧（間接の依存が欠けていないか）
  あわせて、`objdump` が無いときに `ldd` へ落とす道を用意してもよい（必須ではない）。
- 処置: fixed D2
- 詳細: D2 に、3 job の成功と `objdump`・probe・DLL 一覧のログ確認が揃うまで merge しない条件を記録した。実 runner の結果と D2 の反転判断は、PR 作成後の 3.1 で run 番号とともに確定する。
- 判定: NOT ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）: 確認項目は design.md:31 にだけある。tasks.md:57-61 の 3.1 の済みの条件は未変更で、objdump・probe・DLL 一覧が入っていない
- 処置: fixed 3.1
- 詳細: 3.1 の済みの条件に、`objdump` の DLL 調査、Git Bash 形式の場所での probe 成功、DLL を含む配置先一覧のログ確認を明記した。スクリプトも `objdump:`・`unzip probe: ok`・`unzip directory files:` を出すため、CI 記録でそれぞれを確認できる。
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R25. install-unzip の自己試験は、pacman の呼び出し・DLL を写す処理・道具の場所の比べを外しても緑のまま（R19・R20・R1/R7 の処置の詳細が実態より強い）
- 成果物: tools/release/windows-unzip.sh:254-256,288-290,301,316-317
- 根拠: final reviewer の変異試験では、次のどれを入れても `--self-test` は緑だった。
  - M4: `:288-290` の pacman の呼び出しを `:` に替える。
  - M9: `:301` の DLL を写す処理を `:` に替える。
  - M2: `:316` の `after` を、置き先なしの `snapshot_tools` に戻す。R7 が直した、決して落ちない比べに戻る。
  - M3: `:317` の `check_tools_unchanged` の呼び出しを `true` に替える。R20 が名指しした変異そのもので、`tool-path-changed`（`:254-256`）は文字列を比べる補助関数しか試していない。
  `install-unzip` の場合が見ているのは、`GITHUB_PATH` が空でないこと、`check_bin_dir`、probe の印の 3 つだけ。
  R19 の詳細は「`pacman`・DLL の収集・`GITHUB_PATH`・probe・道具の場所の比較を検証する」と書いており、実態より強い。
  `pacman -Sy` でやり直す経路（R9）も試験されていない。
  M1（`:304` の `check_bin_dir` を外す）は、`dir-extra-exe` と `:273` が守っているので退ける。
- kind: technical
- 提案:
  - 偽の `pacman.exe` に印を書かせ、その印を確かめる（最初の `-S` を失敗させて `-Sy` へ進む場合も足す）。
  - `test -f "$runner_temp/windows-unzip/bin/msys-2.0.dll"` を確かめる。
  - `github-path` の中身が置き先と一致するかを見る。
  - 偽の `cygpath -u` が `sed` を含むフォルダを返すと「道具の場所が変わった」で落ちる場合を足す。
  - 守れない部分が残るなら、R19・R20 の詳細を実態に合わせて書き直す。
- 処置: fixed D2
- 詳細: 隔離した install-unzip の自己試験で、最初の `pacman -S` の失敗と `-Sy` の再試行、配置先への `msys-2.0.dll` の写し、`GITHUB_PATH` の正確な中身、配置済みの `unzip`・`zipinfo` による probe を確認する。偽の `cygpath -u` が `sed` を含むパスを返す場合は、道具の場所の比較が失敗することも確認する。
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R26. 式で書いた `runs-on` の判定は `${{` で始まる形しか見ず、式を途中に含む書き方は黙って Windows でないとみなす（R21 の残り）
- 成果物: tools/release/windows-unzip.sh:62-63,70
- 根拠: 判定は `startswith("${{")` を使う。step を外した写しで試すと、次の 2 つが rc=0 で通った。
  - `runs-on: x-${{ matrix.os }}`
  - list の `[self-hosted, "${{ matrix.os }}"]`
  R21 の提案は「`${{` を含み」だった。今の workflow にこの形は無いので、実害はまだ無い（Minor）。
- kind: technical
- 提案: `"${{" in compact` で判定し、list の各要素にも同じ判定を当てる。どちらも自己試験の場合を足す。
- 処置: fixed D5
- 詳細: `runs-on` の文字列と list の各要素で `${{` を含む形を未解決の式として止め、完全な matrix 式だけを解く。`x-${{ matrix.os }}` と `[self-hosted, "${{ matrix.os }}"]` の自己試験を足した。
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## R27. design.md がこのブランチで 1 行も変わっておらず、処置の「fixed D2/D3/D5」が design に写っていない
- 成果物: openspec/changes/ch40-windows-ci-unzip/design.md D2・D3・D5
- 根拠: `git diff --stat 99c0554..HEAD -- openspec/changes/ch40-windows-ci-unzip/design.md` が空。処置で決めた次のことが design に無い。
  - D5 の自己試験の場合が 8 から 13 に増えた。
  - 使えない unzip があると入れる経路へ移る（R4）。
  - sha256 と `pacman -Q` をログに出す（R6・R11）。
  - 本番の経路に自己試験の差し込み口（`WINDOWS_UNZIP_SELF_TEST`・`_PROBE_PATH`・`_MARKER`）がある（R22・R23）。
  R6 の提案「SigLevel を CI で確かめて D2 に書き足す」も未着手（Minor）。
- kind: technical
- 提案: 上の 4 つを D2・D3・D5 に書き足す。SigLevel の確認は、3.1 の run の番号を D2 に書くときにあわせて行う。
- 処置: fixed D2
- 詳細: D2 に包みの版・SHA-256 と 3.1 の確認条件、隔離した install-unzip 自己試験の観測範囲を記録した。D3 に使えない既存 unzip から用意へ移る条件を、D5 に式の runner を黙って外さない条件と 15 場合の自己試験を記録した。SigLevel は実 runner の run 番号とともに 3.1 で確認する。
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）

## R28. 小さな残り（R2・R22・Task 1 F7 の残りと、出力・名前・commit の件名）
- 成果物: tools/release/windows-unzip.sh:5,170,207,228,321-323
- 根拠:
  - `:228` の `fake-unzip-present` は今も `WINDOWS_UNZIP_SELF_TEST=1` を渡すが、この経路では読まれない（R22 の残り）。
  - `no-unzip-not-windows` は今も `line 5: dirname: command not found` を出し、`ROOT` が黙って `/` になる（R2 の後半の残り）。
  - `:170,207` の step を外す処理に `removeprefix("./")` が無い（Task 1 F7）。`./` 付きで書いても赤に倒れるだけなので、害は無い。
  - `install-unzip` の自己試験が `unzip:`・`unzip directory:`・sha256 の行を stdout に出し、「場合ごとに 1 行」の出力に雑音が混ざる。
  - `:321-323` の loop の変数名 `dll` は `.exe` も回すので、名前と中身が合わない。
  - 直しの commit のうち 3 つ（`d48bb29e3`・`35749d4b2`・`c7e89f48c`）は件名が英語で、CLAUDE.md の「日本語 1 行」に合わない。
  どれも Minor。
- kind: technical
- 提案:
  - `:228` の不要な印を外す。
  - `ROOT` を `${BASH_SOURCE%/*}` で組む。
  - step を外す処理を `removeprefix("./")` に揃える。
  - `install-unzip` の場合の出力を `>/dev/null` に流す。
  - 変数名を `f` などに改める。
  - commit の件名は書き換えない（履歴は書き換えない）。以後の commit で守る。
- 処置: fixed D5
- 詳細: `fake-unzip-present` から不要な自己試験の印を外し、`ROOT` は `${BASH_SOURCE[0]%/*}` で組む。workflow の step を外す自己試験は `./` を外して比較し、配置先のファイルを回す変数名は `file` に改めた。install-unzip の自己試験中の出力は捨て、既存 commit の件名は履歴を書き換えず残す。
- 判定: ADDRESSED（re-review 5 @750b2ffec7bd2c216fc4a6c09648412ed7f6fb35）
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）

## settle_review（re-review 5 @750b2ff）: 処置の直しが新しく壊したもの

## R29. check_bin_dir の `test -x … || die` は、|| list の中なので errexit が効かない。unzip.exe・zipinfo.exe が無くても後続の検査へ進み、関数は最後の while の status で返りうる。後の probe が落とすので黙って通ることはない。
- 成果物: tools/release/windows-unzip.sh
- 根拠: tools/release/windows-unzip.sh:35-36（re-review 5 の New Breakage。Minor）
- kind: technical
- 処置: fixed D2
- 詳細: 実行権のある `unzip.exe` または `zipinfo.exe` が無いとき、`die` の直後に明示的に `return 1` するようにした。自己試験では `zipinfo.exe` だけを置いた directory を `if check_bin_dir` から呼び、条件文で errexit が抑止されても失敗を返すことを確認する。
- 判定: ADDRESSED（re-review 6 @a444958298e5f525aca2e41c712281fd23b224f3）
