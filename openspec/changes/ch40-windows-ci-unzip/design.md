# CH40 design — Windows の CI の job に unzip を戻す

読む順: `proposal.md` → このファイル → `tasks.md`。依頼の逐語と完了の判定は `docs/changes/CH40.md`。

## 前提（確かめたこと。2026-12-10）

- `unzip` を Windows の job で呼ぶのは `tools/release/build.sh:209`（同梱の PostgreSQL の zip を展開）・`install-check.sh:716,846`・
  `backup-install.sh:386`・`update-check-install.sh:186`・`update-apply-install.sh:236`・`soak-install.sh:392,547`・
  `pgsql-prev-lock.sh:64`（`check-zips`。`package-windows` の ci.yml:709,760 で走る）。どれも名前で `unzip` を呼び、job 全体の PATH で覆う。
  `MSYS_NO_PATHCONV=1` の下で走るもの（`install-check.sh`・`soak-install.sh`・`update-check-install.sh`）があるので、D2・D3 の
  「Git Bash の形の場所を読める」はこのすべてに当たる。`zipinfo` は `build.sh:397`（自己試験の中。Windows で走るかは問わず、用意しておく）。
  `check-artifacts.sh` と `check-dll-imports.sh` は `package-artifacts`（ubuntu-24.04）で走り、影響を受けない
- `install-check.sh:709` は `unzip` を呼ぶ前に `MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*'` を置く。Git Bash は引数の場所を Windows の形に
  読み替えずに渡すので、`unzip` は `/tmp/ashiato-install.XXXX/unpacked` のような Git Bash の形の場所をそのまま読めなければならない
- Windows の実行環境（`windows-2025-vs2026 20261207.335.1`）には MSYS2 が `C:\msys64` にあり（PATH には無い。`pacman` 6.1.0）、7-Zip と Chocolatey もある
- `number.yml` の手順は `tools/release/check-guards.sh` の `number_steps` が許可リストで縛る（使ってよい action は 6 つ、`run` の各コマンドの先頭の語は
  `tools/release/{version,number,build}.sh` と `echo` `sed` `tee` `mkdir` `find` `cp` `[[` だけ。`bash` `sh` などは禁止）

## D1. 用意は 1 本のスクリプト `tools/release/windows-unzip.sh` に集め、4 つの job が checkout の直後に呼ぶ

- 4 つの job（`ci.yml` の `package-windows`・`install-windows`、`number.yml` の `build-windows`、`nightly.yml` の `package-windows`）に同じ手順を
  4 回書かない。直し方が変わったとき（D2 の反転）に 1 か所で済む
- step は `- run: tools/release/windows-unzip.sh` と `shell: bash` だけにする（`number.yml` の守りが `shell: bash` を求め、`run` の先頭の語を見る）
- スクリプトは `unzip` と `zipinfo` を置いたフォルダを、Windows の形（`cygpath -w` の出力）で `$GITHUB_PATH` に書く（後の step から見える）。
  その step の中の確かめ（D3）は、`GITHUB_PATH` に書いたのと同じ文字列を `cygpath -u` で戻して `PATH` の前に足して行う
  （step の中では通るが後の step で見つからない、という食い違いを作らない）
- 選ばなかった側: `.github/actions/` の composite action（lane.json の申告の時点の案）。`number.yml` の守りは使ってよい action を名前の許可リストで見て、
  action の中身を見ない。局所の action を許可すると、その中に何を書いても守りを通るので、守りを弱める

## D2（仮）. unzip は MSYS2 の作りのもの（Git Bash の場所の形を読める）を、実行環境の MSYS2 から入れる

- 入れ方: `C:\msys64\usr\bin\pacman.exe -S --noconfirm --needed unzip` で入れ、`unzip.exe`・`zipinfo.exe` と、それが読み込む MSYS2 の DLL を
  専用のフォルダ（`$RUNNER_TEMP/windows-unzip/bin` など）に写し、そのフォルダだけを `GITHUB_PATH` に足す
- `C:\msys64\usr\bin` を丸ごと PATH に足さない。`GITHUB_PATH` は前に足すので、Git Bash の `sed` `grep` `find` `tar` などが MSYS2 のものに替わり、
  確かめのスクリプトの振る舞いが変わりうる
- 選ばなかった側: Chocolatey の `unzip`（Windows ネイティブの Info-ZIP）。`MSYS_NO_PATHCONV=1` の下で `/tmp/…` の形の場所を読めないので、
  `install-check.sh` の展開が今と同じに動かない。7-Zip（`7z`）は引数の形が違い、スクリプトを書き換えることになる（依頼の「スクリプトを変えない」に反する）
- **仮の理由**: Windows の実機（runner）でしか確かめられない。手元（Linux）の検証はスクリプトの分岐と形までで、MSYS2 の `unzip` が Git Bash の
  プロセスから動くことは、この PR の CI の `package-windows`・`install-windows` が初めて確かめる
- **反転条件**（PR の CI の `windows-unzip.sh` の step で、症状ごとに）:
  - 写したフォルダの `unzip` が起動できない（DLL が見つからない・MSYS2 と Git の実行時ライブラリの食い違い）→ (1)
  - 起動はするが、D3 の確かめ（Git Bash の `/tmp` の形の場所で展開・一覧）で落ちる（MSYS2 の実行時ライブラリは DLL の置き場所から根 `/` を決めるので、
    写した先では Git Bash と `/tmp` が別の場所になりうる。推定で、手元では確かめられない）→ (1)
  - `pacman` で入れられない（包みの一覧が古い・鍵・取得の失敗）→ `pacman -Sy` で一覧を更新して 1 回だけやり直し、それでも駄目なら (1) の写す元が無いので人間へ返す
  - (1): MSYS2 から入れた `unzip.exe`・`zipinfo.exe` だけを、Git for Windows の実行時ライブラリと同じフォルダに置いて動かす（Git の `usr/bin` に写すか、
    Git の `msys-2.0.dll` を写したフォルダに置く。MSYS2 の DLL は写さない）。(1) でも D3 の確かめが通らなければ、外から取る手段（`curl` など）は
    `number.yml` の守りが禁じているので AI は先へ進めず、人間へ返す（7-Zip に替えるとスクリプトを書き換えることになり、依頼の範囲を越える）
  - どれに替えたかと CI の run の番号をこの D2 に書き足す
  - **記録（確認バッチ 20261211-1930 の ci-fix、2026-12-13）**: PR の CI（run 48748906451）の runner は Git Bash に `unzip` を持っていて D3 で終わり、
    D2 の経路は実機で走っていなかった。統合の木の CI（run 48764733448 の `package-windows`）の runner は `unzip` を持たず D2 へ進み、
    MSYS2 の DLL を写した先の probe が理由を出さずに rc=9（Info-ZIP の「zip が見つからない」の終了コード）で落ちた。
    2 つ目の症状（起動はするが D3 の確かめで落ちる）に当たるので、(1) を MSYS2 の DLL で probe が落ちたときの次の手として足した
    （`unzip runtime: MSYS2` / `unzip runtime: Git (<場所>)` をログに出す）。probe は落ちた命令・rc・出力をログに出す。
    (1) が実機で通るかは次の CI で確かめる。通らなければ上のとおり人間へ返す
  - **記録 2（確認バッチ 20261211-1930 の ci_help の調べ、2026-12-13）**: PR の CI（run 48998764522 の `package-windows`）で、MSYS2 の DLL の probe は
    `cannot find or open /tmp/tmp.…/sample.zip`（rc=9）、(1) の Git の実行時ライブラリは rc=127（出力なし。MSYS2 の `unzip` が Git の古い `msys-2.0.dll` で起動できない）で落ちた。
    rc=9 の理由は推定どおり根 `/` の食い違い: 版の違う実行時ライブラリの子は Git Bash の mount の表を受け継がず、DLL の場所（`<根>/usr/bin`）から根を決めて
    `<根>/etc/fstab` を読む。Windows の手元（Git for Windows の `msys-2.0.dll` と `cat.exe` を `<根>/usr/bin` に写し、親を cmd にして受け継ぎを断つ）で、
    `<根>/etc/fstab` が無いと Git Bash の `/tmp/…` を読めず、Git Bash の `/etc/fstab`（`none /tmp usertemp …`）を写すと読めることを確かめた。
    そこで置く先を `$RUNNER_TEMP/windows-unzip/usr/bin` にし、`$RUNNER_TEMP/windows-unzip/etc/fstab` に mount の表を置く（MSYS2 の DLL を混ぜずに使う。
    依頼の範囲・`GITHUB_PATH` に足すのが 1 フォルダだけであること・置くフォルダの中身の規則は変わらない）。(1) は次の手として残す。
    Git の fstab をそのまま写した版（run 49050508422）は同じ rc=9 で落ちた: Git Bash は版の違う子にも TMP・TEMP を `/tmp` の形で渡すので、子の `usertemp` が
    実体を引けない（手元で TMP=/tmp にすると再現し、下の表で直ることを確かめた）。表は `none / cygdrive …` と、`cygpath -m /tmp` で引いた Git Bash の
    `/tmp` の実体を `/tmp` に mount する 1 行にする
- 入れたものの版（`unzip -v` の 1 行目）と置いた場所、置いたフォルダの中身の一覧を、step のログに出す（後で実行環境がまた変わったときに比べる）
- 入れた包みは `pacman -Q unzip` でも記録し、置いた各ファイルは SHA-256 を出す。PR の CI の 3.1 は `package-windows`・`install-windows`・`package-artifacts` の成功だけでなく、`objdump` で DLL を調べられたこと、probe が通ったこと、置いた DLL の一覧をログで確認する。どれかが満たせなければ merge しない
- Linux で動く自己試験は、隔離した MSYS2 の写しで最初の `pacman -S` の失敗後に `-Sy` で再試行すること、DLL の写し、`GITHUB_PATH`、配置した `unzip`・`zipinfo` による probe、Git Bash の道具の場所の比較までを観測する。本番でだけ使う写しの場所と probe の差し込み口は、自己試験の印があるときだけ受け入れる
- 置くフォルダの中身は `unzip.exe`・`zipinfo.exe` と DLL（`*.dll`）だけにする。ほかの `*.exe` を置くと、Git Bash の道具を替えうる

## D3. 既に使えるなら何もしない

- スクリプトは最初に `unzip` と `zipinfo` が PATH で見つかり、小さな zip を Git Bash の形の場所（`MSYS_NO_PATHCONV=1` の下）で展開・一覧できるかを確かめる。
  できれば入れずに、見つけた場所と版をログに出して rc=0 で終える
- PATH に見つけた `unzip`・`zipinfo` が probe を通らなければ、理由を出して D2 の用意へ移る
- 確かめに使う zip は、スクリプトの中に base64 で持った数十バイトの zip（中身は 1 つの短い文書）を `base64 -d` で `mktemp -d` の中に書いて作る。
  Windows の実行環境には `zip` が無く（`install-check.sh:1780`）、Windows の python には `/tmp/…` の形の場所を渡せない（`install-check.sh:386`）ので、
  どちらも使わない。`base64` は Git Bash にも Linux にもある
- 入れる前と後で `command -v sed grep find tar sha256sum base64` の結果を比べ、1 つでも変われば rc≠0 で止める（Git Bash の道具を替えていないことを、その場で確かめる）
- 実行環境が `unzip` を戻したとき、この step は何もしなくなる（スクリプトと step を消す change を急がなくてよい）
- 入れた後も同じ確かめをもう一度走らせ、通らなければ rc≠0 で止める（後の step で `command not found` になるより前に、ここで原因を出す）
- Windows でない（`uname -s` が `MINGW*`・`MSYS*` でない）ときに `unzip` が無ければ、入れようとせずに rc≠0 で止める（Linux では入れ方を持たない）

## D4. `check-guards.sh` の許可リストに `tools/release/windows-unzip.sh` を 1 語だけ足す

- `number.yml` の `build-windows` に step を置くと、今の `number_steps` は「許していないコマンド」で落とす。`ALLOWED_CMDS` にスクリプトの名前を足す
- 足すのはスクリプトの名前 1 つで、`bash`・`gh`・`git` などの禁止の語、使ってよい action、ほかの規則は変えない。スクリプトの中身は `build.sh` と同じく
  PR のレビューで見る（守りは「`number.yml` に直に書いた手順」を縛るもので、呼ぶスクリプトの中身は今も見ていない）
- `check-guards.sh --self-test` が今と同じに通り、`check-guards.sh workflows` が新しい `number.yml` を通すことを確かめる

## D5. 呼び忘れを機械で落とす（`windows-unzip.sh --check-workflows`）

- 3 つの workflow（`ci.yml`・`number.yml`・`nightly.yml`）を YAML として読み、`runs-on` が `windows` を含む job のうち、`run` に `tools/release/` を含む
  step を持つものは、最初の `actions/checkout` の step の次の step が `run: tools/release/windows-unzip.sh` で、その shell が `bash`
  （step・job の `defaults.run.shell`・workflow の `defaults.run.shell` のどれかで決まる）であることを確かめる。欠けた job の名前と理由を出して rc=1。
  `ci.yml`・`nightly.yml` には既定の shell の指定が無く、書き忘れると Windows の既定の pwsh で走るので、shell も見る
- `ci.yml` の `collector-windows-runtime` は `tools/release/` を走らせないので、対象に入らない（入れなくても落ちない）
- `--self-test` は、step を足した形の workflow の写しが通ることと、写しから `windows-unzip.sh` の step を 1 つ消した・checkout の直後でない位置へ動かした・
  shell を消した写しが落ちることを確かめる。加えて D3 の分岐を偽の `unzip`（PATH を差し替えた使い捨てのフォルダ）で確かめる:
  使える偽があれば入れずに rc=0、無くて Windows でなければ rc≠0。置くフォルダの中身の確かめ（D2）も、偽のフォルダに `unzip.exe`・`zipinfo.exe`・`x.dll` だけなら通り、
  `sed.exe` を足すと落ちることで確かめる。`runs-on` の式は、完全な matrix 式だけを matrix の値から判定し、それ以外の式（文字列の途中と list の要素を含む）は黙って外さず落とす。自己試験は 15 場合でこの 2 形も確かめ、場合ごとに `self-test: <場合の名前> ok` の 1 行を出す
- どちらも `ci.yml` の `chain` の job（ubuntu-24.04）で PR ごとに走らせる（既存の `windows-build-key.sh --check-workflow` の並び）

## D6. 申告と計画の違い（`tools/release/` に触れる）

- 軽い路の申告（`lane.json`）は「`tools/release/` のスクリプトを変えない」「`.github/actions/**`」と書いたが、計画は `tools/release/windows-unzip.sh` を足し、
  `number.yml` の守り（`check-guards.sh`）の許可リストに 1 語足す（D1・D4）。申告は判定の後に変えられないので触らず、この違いを PR 本文と
  security-review に渡る要約に書く。足したスクリプトの中身は、守りの外で PR のレビューと security-review が見る
