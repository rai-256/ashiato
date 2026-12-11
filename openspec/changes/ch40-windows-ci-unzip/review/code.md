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

## R2. 自己試験 `no-unzip-not-windows` は Windows でないときの守り（:191）を消しても緑になる
- 成果物: tools/release/windows-unzip.sh:173-176,191
- 根拠: 一時フォルダの複製で :191 の `case "$platform" in MINGW*|MSYS*) … die …` を消し、`--self-test` を走らせた。結果は rc=0 で、`self-test: no-unzip-not-windows ok` を含む 8 行すべてが出た。
  同じ場合を直に走らせて比べた。消した版は `line 191: /c/msys64/usr/bin/pacman.exe: No such file or directory` の rc=127、元の版は `NG: unzip と zipinfo が無く、Windows でもない: Linux` の rc=1。自己試験は「rc≠0」しか見ないので、守りが無くても `pacman.exe` が無いことで落ち、緑になる。
  あわせて、この場合は `PATH` に `uname` しか置かないので、元の版でも :5 で `dirname: command not found` が出る（実行の出力より）。
- kind: technical
- 提案: この場合で rc=1 と、stderr の `Windows でもない` を確かめる。`dirname` を `PATH` に足すか、`ROOT` を `${BASH_SOURCE%/*}` で組んで、余計な失敗を消す。

## R3. 「既に使える」分岐は版をログに出さない（design D3）。そのため tasks 3.1 の済みの条件が、この分岐では満たせない
- 成果物: tools/release/windows-unzip.sh:217-221 / design.md D3（:54-55「見つけた場所と版をログに出して」）/ tasks.md 3.1
- 根拠: tasks 1.2 の実行の出力は `unzip: /usr/bin/unzip` と `zipinfo: /usr/bin/zipinfo` の 2 行だけで、`unzip -v` の 1 行目（版）が無い。
  tasks 3.1 の済みの条件は、`package-windows` のログを `grep -E 'UnZip|Info-ZIP'` して 1 行以上あることを求める。実行環境が `unzip` を戻した回（D3 の「この step は何もしなくなる」場合）は、この step の出力に該当の行が無い（job のログのほかの所に出るかは見ていない）。
  版を出すのは入れる分岐（:207）だけ。
- kind: technical
- 提案: 見つけた分岐でも `unzip -v | head -n 1` を出す（design D3 のとおり）。

## R4. PATH に使えない `unzip` があると、MSYS2 から入れずに理由を出さないまま止まる
- 成果物: tools/release/windows-unzip.sh:217-219 / design.md D3
- 根拠: 偽の `PATH`（`uname`=MINGW64。`unzip` と `zipinfo` は、`/tmp` の形の場所を読めないふりをして rc=9 で返す偽）で、元のスクリプトを `bash -x` で走らせた。
  `probe_unzip` の `unzip -t` が落ち、`set -e` でそのまま rc=9 で終わった。`install_unzip`・`pacman` には届かず、`NG:` の行も出ない。
  design D2 が「`/tmp` の形の場所を読めない」と退けた Windows ネイティブの Info-ZIP（Chocolatey など）を、実行環境が PATH に戻した場合に当たる。このとき step は、MSYS2 の側へ移る代わりに、原因の行を出さずに落ちる。
  音を立てて止まるので、記録は失われない。
- kind: technical
- 提案: 確かめが落ちたら `NG: 見つけた unzip（<場所>）は Git Bash の場所を読めない` を出して `install_unzip` へ進む。止める方を選ぶなら、その旨を design D3 に書き、理由の行は出す。

## R5. `--check-workflows` は `runs-on` を式で書いた Windows の job を黙って対象から外し、見た job の数を出さない
- 成果物: tools/release/windows-unzip.sh:65,86-88
- 根拠: 一時フォルダの写しを作り、`ci.yml` の `package-windows` を `runs-on: ${{ matrix.os }}`（`strategy.matrix.os: [windows-latest]`）に替えた。さらに `windows-unzip.sh` の step を消して `--check-workflows <写し>` を走らせると、rc=0 で何も出さなかった。
  判定は `runs-on` の文字列に `windows` が含まれるかだけで決める（:65）。式で書いた job は対象から外れ、通った時も見た job の数を出さない。そのため、対象が 0 になったことを緑と見分けられない。今の木の `--check-workflows` も rc=0 で、出力は無い。
  今の 5 つの Windows の job はどれも `windows-latest` の直書きなので、いま漏れている job は無い。
- kind: technical
- 提案: 見た job の名前と数を出し、期待する 4 つ（tasks 2.3 と同じ組）より少なければ落とす。もしくは、`runs-on` が式の job を「判定できない」で落とす。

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
