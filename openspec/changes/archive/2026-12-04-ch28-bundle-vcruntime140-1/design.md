# CH28 design — vcruntime140_1.dll の同梱と、読み込む DLL の欠けの検査

## Context

依頼（`docs/changes/CH28.md` の逐語）は、`vcruntime140_1.dll` を同じ置き場から同梱し、`tools/release/check-artifacts.sh` の検査を
「同梱の exe と dll が読み込む DLL のうち、Windows の DLL でないものが全部 zip にある」を機械で見る形にし、今回の欠けで落ちる自己試験を置くことを求めている。
外の事実は `premises.md`。第 1 回の深掘り（Q1〜Q5）は答え待ちで、この design は推奨の答えで書いた（`deep.md`。違う答えが返ったら、その Q を refs に持つ D を直す）。

今の形:

- `tools/release/build.sh` の `bundle_vc_runtime` は、Visual Studio の再頒布の置き場（`VC\Redist\MSVC\<版>\x64\Microsoft.VC14x.CRT`。runner の最新）から `vcruntime140.dll`・`msvcp140.dll` の 2 つを `pgsql\bin` に写す。`windows_notices` の `files:` の行は同じ 2 つを文字で持つ
- `check_windows_contents`（`check-artifacts.sh:207`）は、その 2 つの名前が `pgsql/bin` にあるかと、根の 3 つの exe が VC ランタイムの名前の文字を持たないか（`strings`）を見る
- 自己試験の偽の zip（`check-artifacts.sh` の `win_fixture`、`draft.sh` の 2 か所）は、exe が印の文字列だけのファイル、dll が空のファイル
- 配布物の検査はどれも `ubuntu-24.04` の job で走る（`ci.yml` の `package-artifacts`・`release.yml`・`nightly.yml`・`number.yml`・`draft.sh`）

## Goals / Non-Goals

- Goals: 組んだサーバの Windows の zip の `pgsql/bin` に `vcruntime140_1.dll` がある。zip の中の exe・dll が読み込む DLL の欠けを、配布物の検査が名前を示して落とす。今回の欠け（`msvcp140.dll` → `VCRUNTIME140_1.dll`）で落ちることを、全 PR の自己試験が見る
- Non-Goals: 起動した後に名前で読み込む DLL（`LoadLibrary`。PostgreSQL の `pgsql/lib` の拡張そのもの）の欠けを機械で見ること（読み込みの表に載らない。Q3 の確認バッチで見る）・使わない言語の拡張を zip から外すこと（Q1 の案 2。推奨では外さない）・同梱の PostgreSQL の版を変えること・PC の収集アプリと Linux の配布物の検査

## Decisions

### D1. VC ランタイムは決め打ちの 3 つを写し、許諾の行も同じ並びから書く（Q4。推奨・答え待ち）

`build.sh` に VC ランタイムの名前の並びを 1 つ持つ（`vc_runtime_dlls=(vcruntime140.dll vcruntime140_1.dll msvcp140.dll)`）。`bundle_vc_runtime` はこの並びを写し、1 つでも置き場に無ければ落ちる（今と同じ）。
`windows_notices` の `files:` の行は、同じ並びから `pgsql\bin\<名前>` を `, ` でつないで書く（文字で 2 か所に持たない）。

Visual Studio が上がって `msvcp140.dll` などが新しい DLL を読むようになると、D2 の検査が CI で落ちる。そのときは人が並びに足す（`docs/release.md` に手順を書く）。
Q4 で「読み込みから要る名前だけを写す」が選ばれたら、並びの代わりに D2 の検査の結果から写す名前を決める形に直す（この D を書き直す）。

### D2. 読み込みの検査は別のスクリプト `tools/release/check-dll-imports.sh` に置き、zip の全部の exe・dll を見る（Q1。推奨・答え待ち）

- 入口: `check-dll-imports.sh <zip>`（rc=0 で通る、rc=1 で落ちる。落ちた理由は 1 行ずつ `NG: <zip の中の場所>: <DLL の名前> …` で標準エラーに出す）と `--self-test`。`check_windows_contents` は、今の 2 つの名前の検査の代わりにこれを呼ぶ
- 見るもの: zip の中の名前が `.exe` か `.dll` で終わる全部のファイル（大文字と小文字を区別しない）。使い捨ての置き場（`mktemp -d`。終わりに消す）に展開し、1 つずつ `objdump -p` の `DLL Name:` の行を集める。GNU objdump（2.46 で実測）は遅延読み込みの DLL を `DLL Name:` に出さないので、データの表の遅延読み込みの項（`Entry d`）が 0 でない exe・dll は、名前を読めないものとして落とす（code.md R2。今の EDB の 17.12-1 と 0.1.0 の zip には遅延読み込みを持つものが無い）
- 読む側から見える置き場（R3。聞かない既定）: 根の exe は zip の根、`pgsql/bin` と `pgsql/lib` の直下の exe・dll は `pgsql/bin`（`pgsql/lib/pgxs/…` などの下の階層は含めない。code.md R16・R20）。PostgreSQL は `pgsql/lib` の拡張を `postgres.exe` の置き場から依存を探させる（`premises.md` の 4 行目。`plpgsql.dll` の `libintl-9.dll` は `pgsql/bin` にだけある）。拡張の dll は `postgres.exe` も読み込むので、置き場には exe も含める
- 名前は小文字にそろえて比べる（読み込みの表は `KERNEL32.dll`、zip は `kernel32.dll` のように揺れる）
- 根の 3 つの exe と `pgsql/bin`・`pgsql/lib` の直下の外の exe・dll（`pgsql/lib/pgxs/src/test/…` の exe を含む） が出てきたら（今は無い）、その exe・dll と同じ置き場を見る
- `objdump` が PE として読めないファイル（空・文字列だけ）は落とす。`objdump -p` は ELF なども rc=0 で読むので、形式が `pei-` であることまで見る（code.md R3）。PE として読めて読み込みの表を持たない dll は通す（0.1.1 の zip の `pgsql/bin/icudt67.dll` は ICU のデータだけの dll で、`DLL Name:` を 1 つも持たない。spec-review R4）
- `pgsql/bin/postgres.exe` が zip にあって、読み込みが 1 つも取れなければ落とす（`objdump` の出し方が変わって名前を集められないまま通るのを防ぐ）

### D3. Windows の DLL は repo の名前の一覧で決め、一覧に無い名前は落とす（Q2。推奨・答え待ち）

`tools/release/windows-system-dlls.txt` に 1 行 1 つの小文字の名前で持つ（`#` で始まる行は注記）。それに加えて `api-ms-win-` で始まる名前（UCRT などの API の集まり。Windows 10 から標準）を Windows のものとみなす。
最初の中身は `premises.md` で zip に無かった名前: `advapi32.dll`・`bcrypt.dll`・`bcryptprimitives.dll`・`combase.dll`・`crypt32.dll`・`iphlpapi.dll`・`kernel32.dll`・`msvcrt.dll`・`ntdll.dll`・`ole32.dll`・`oleaut32.dll`・`pdh.dll`・`secur32.dll`・`shell32.dll`・`user32.dll`・`wldap32.dll`・`ws2_32.dll`。
基準は、まっさらな Windows 10 と 11 の System32 とする（R11。聞かない既定）。どれもまっさらな System32 にあることは名前からの知識（確かさ 2）で、Q3 の確認バッチで実地に当たる。

一覧に VC ランタイムの名前（`vcruntime`・`msvcp`・`concrt` で始まる。大文字と小文字を区別しない）を入れると今回の欠けを通すので、検査の自己試験が一覧を読んで、その名前が無いことを見る（Scenario「Windows の一覧は VC ランタイムの名前を持たない」）。
根の exe（Rust の 3 つ）が今の main でどの Windows の DLL を読むかは、0.1.0 の zip でしか測っていない。一覧に無い名前が出れば、PR の CI（`package-artifacts`）で落ちる。そのときは、まっさらな Windows に入っている DLL かを確かめてから一覧に足す（Task 4.2）。

### D4. 使わない言語の拡張は例外の表に載せる（Q1。推奨・答え待ち）

`tools/release/dll-import-exceptions.txt` に、タブ区切りで `<zip の中の場所>	<無い DLL の名前>	<理由>` を 1 行 1 組で持つ（`#` で始まる行は注記）。最初の中身は `premises.md` の 10 個:

| 拡張（`pgsql/lib/`） | 無い DLL |
|---|---|
| `plperl.dll`・`bool_plperl.dll`・`hstore_plperl.dll`・`jsonb_plperl.dll` | `perl540.dll` |
| `plpython3.dll`・`hstore_plpython3.dll`・`jsonb_plpython3.dll`・`ltree_plpython3.dll` | `python312.dll` |
| `pltcl.dll` | `tcl86t.dll` |
| `pgxml.dll` | `libxslt.dll` |

理由は「ashiato は使わない言語の拡張。EDB の zip にも言語の処理系は入っておらず、今も動かない」。例外は (場所, DLL) の組で効く。同じ DLL を表に無いファイルが読めば落ちる。

**試験の道具も載せる（2026-12-03 本人の決定。deep.md Q6・Q7。Task 4.2 で本物の PostgreSQL 17.12-1 に当てて分かった）**: `slim` した `pgsql` には、拡張を作るときの試験の道具 `lib/pgxs/src/test/isolation/isolationtester.exe`・`lib/pgxs/src/test/isolation/pg_isolation_regress.exe`・`lib/pgxs/src/test/regress/pg_regress.exe` が残り、どれも `VCRUNTIME140.dll`・`libintl-9.dll`・`libpq.dll` を、読む側から見える置き場（exe と同じ置き場）に無いまま読む（DLL は `bin` にだけある）。ashiato はこれらを走らせないので、3 つ × 3 つの 9 組を理由「PostgreSQL の拡張を作るときの試験の道具。ashiato は走らせない」で表に載せる。`slim` で落とす案は `pgsql.sh` が範囲の外（ST30 と重なる）、検査を緩める案（zip の別の場所にあれば通す）は本物の欠けを見逃すので採らなかった。

表の行の場所は `pgsql/lib/` の下に限る。外の行（`pgsql/bin/msvcp140.dll` など）があれば検査は落ち、その行は例外として効かない（code.md R4。VC ランタイムの名前を一律に禁じると pgxs の `VCRUNTIME140.dll` の 3 行と矛盾するので、禁じるのは場所で）。

表の置き場は環境変数 `ASHIATO_DLL_IMPORT_EXCEPTIONS` で差し替えられる（無ければ `tools/release/dll-import-exceptions.txt`）。自己試験は本番の表の中身（`perl540.dll` など）に依らず、試験用の表（`pgsql/lib/plfake.dll`・`fakelang.dll`）で例外の規則を確かめる。PostgreSQL を上げて言語の処理系の版が変わっても、自己試験と Scenario は書き直さない（spec-review R6）。

### D5（仮）. 古くなった例外は、拡張が zip にあるときだけ落とす

例外の表の行のうち、zip にその場所のファイルがあり、そのファイルが今は表の DLL を読まない、または表の DLL が読む側から見える置き場か Windows の一覧にあるものは、古くなった例外として落とす。
zip にその場所のファイルが無い行は見ない（自己試験の偽の zip は拡張を持たない。`slim` が拡張を写さなくなったときも落とさない）。

- 失わない側: 表は検査の入力で、行を足し引きすれば戻る。何も捨てない
- 費用: PostgreSQL を上げて拡張が言語の処理系を読まなくなったら、一度落ちて行を消す手間
- **反転条件**: 古くなった例外で落ちることが、PostgreSQL を上げる PR で繰り返し手間になる／zip に無い場所の行が溜まって表が読めなくなる。どちらかなら、zip に無い場所の行も落とす形か、落とさず警告にする形へ変える

### D6. 自己試験の偽物は、読み込みの表と印の文字列を持つ小さな PE を試験の中で作る（Q5。推奨・答え待ち）

`tools/release/fake-pe.py`（python3 の標準ライブラリだけ）: `fake-pe.py <出力> <exe|dll> [--text <ファイル>] <読み込む DLL…>` で、読み込みの表に指定の DLL を持つ x86-64 の PE を書き、`--text` のファイルの中身を末尾に足す。
今の偽の exe が持つ印の文字列（組み立ての印・試験の差し込みの文字・更新係の宛先）は末尾の文字として残り、`strings` で今までどおり読める。末尾に足しても `objdump -p` は読める（`premises.md` の最後の行。確かさ 4）。偽物を作った後に `printf >>` で文字を足す今の形もそのまま使える。

偽物の zip の中身（`check-artifacts.sh` の `win_fixture`・`draft.sh` の 2 か所でそろえる）:

| 場所 | 読み込む DLL |
|---|---|
| 根の `ashiato-server.exe`・`ashiato-setup.exe`・`ashiato-updater.exe` | `KERNEL32.dll`・`ws2_32.dll` |
| `pgsql/bin/postgres.exe` | `VCRUNTIME140.dll`・`libpq.dll`・`KERNEL32.dll` |
| `pgsql/bin/libpq.dll` | `VCRUNTIME140.dll`・`KERNEL32.dll` |
| `pgsql/bin/msvcp140.dll` | `VCRUNTIME140.dll`・`VCRUNTIME140_1.dll`・`KERNEL32.dll`・`api-ms-win-crt-runtime-l1-1-0.dll` |
| `pgsql/bin/vcruntime140.dll`・`pgsql/bin/vcruntime140_1.dll` | `KERNEL32.dll`・`api-ms-win-crt-runtime-l1-1-0.dll`（`_1` は `VCRUNTIME140.dll` も） |
| `pgsql/lib/plpgsql.dll` | `postgres.exe`・`VCRUNTIME140.dll`・`KERNEL32.dll` |
| `pgsql/bin/icudt67.dll` | なし（読み込みの表を持たない dll） |

本物の Microsoft・EDB の DLL は repo に入れない（Q5 の案 3。公開の repo の履歴から消せない）。読み込みの表を読めない exe・dll は、どの案でも検査が落とす。

### D7（仮）. 許諾の一覧の VC ランタイムの名前を、zip の DLL と突き合わせる

`check_windows_contents` は、`THIRD-PARTY-NOTICES.txt` の `== Microsoft Visual C++ Runtime` の節の `files:` の行から `pgsql\bin\<名前>` を集め、zip の `pgsql/bin` にある `vcruntime`・`msvcp`・`concrt` で始まる DLL の名前の集まりと同じであることを見る。違えば、多い名前・足りない名前を示して落ちる。

- 失わない側: 検査を 1 つ足すだけで、配る中身は変わらない。外すのも検査を消すだけ
- 費用: `check-artifacts.sh` に十数行。D1 で並びを 1 つにしたので、組み立てが正しければ落ちない
- **反転条件**: VC ランタイムの許諾の書き方が「置き場の全部」のような名前を挙げない形に変わる／Q4 で「置き場の全部を写す」が選ばれ、名前を並べる行が長くなりすぎる。どちらかなら、名前の突き合わせをやめて見出しの有無だけを見る今の形に戻す

### D8. 誤った注記を直す（R4。聞かない既定）

`tools/release/pgsql.lock` の VC ランタイムの注記（「VCRUNTIME140_1.dll is imported only by pgAdmin/StackBuilder files … so build.sh bundles vcruntime140.dll and msvcp140.dll only」）は、EDB の DLL だけを見た結論で、`build.sh` が Visual Studio の置き場から写す `msvcp140.dll` を見ていなかった。
「EDB の DLL では VCRUNTIME140_1.dll を読むのは pgAdmin・StackBuilder だけだが、build.sh が Visual Studio の置き場から写す msvcp140.dll が読むので、build.sh は 3 つを同梱する。欠けは check-dll-imports.sh が見る」の形に直す。`build.sh` の `bundle_vc_runtime` の上の注釈（「ICU は MSVCP140.dll も」）も同じに直す。
CH26 の正典の Scenario「lock の DLL の一覧は、zip の実行ファイルから辿れる同梱の DLL と一致する」の「Windows と VC の実行時の DLL は数えない」は直さない（EDB の zip の lock を見る検査で、組んだ zip の VC ランタイムはこの change の検査が見る）。

### D9. 新しい検査は今の job で走らせ、`objdump` が PE を読めなければ落ちる

`check-dll-imports.sh` は始めに `objdump -i` に `pei-x86-64` があることを確かめ、無ければ「objdump が Windows の PE を読めない」で落ちる（黙って飛ばさない）。`objdump` は `ubuntu-24.04` の runner に入っている binutils を使う（`premises.md`。runner での確かさは 3 で、PR の CI で確かめる）。
`.github/workflows/*.yml` は変えない。新しい検査は `check_windows_contents` の中から呼ぶので、今それを走らせる全部の job（D2 の入口）で走る。自己試験は `check-artifacts.sh --self-test` から `check-dll-imports.sh --self-test` と `build.sh --self-test-vc-runtime` を呼ぶ。`check-artifacts.sh --self-test` を走らせる `package-linux` は、コードに触れた PR（`changes` の `code == 'true'`）で走る。`tools/release/` を変える PR はこれに当たる。`draft.sh --self-test`（`chain`）は全 PR で走り、偽の zip を新しい検査に通す（spec-review R11）。

### D10. まっさらな Windows への実地の確かめは確認バッチに置き、着手を止めない（Q3。推奨・答え待ち）

機械の検査は読み込みの表しか見ない。名前で読み込む DLL の欠けと、D3 の一覧の誤り（Windows に無い名前を一覧に入れた）は、まっさらな Windows に入れるまで見えない。
CH28 の入る確認バッチで、CH21 の PC の相手（まっさらな Sandbox に配る zip を入れる）が回ればそれで確かめる。CH21 がまだ merge されていなければ、本人が一度 Sandbox に入れる。`requires` に CH21 は入れない。
これは Scenario にしない（tasks の「人間の確認待ち」の確認バッチの項目。Scenario「配る zip からのインストールで、2 つのサービスが自動で起きる形で入る」の実地の確かめ）。

### D11. 走っている ST30 との重なりは、後から merge する側が合わせる

ST30 は `win_fixture` に空の exe を 4 つ（`pg_basebackup.exe` など）足し、`pgsql.lock` の `executables` とその上の注記を書き換える。merge の順は決めない。
ST30 が後なら、足す exe を `fake-pe.py` で作る（空のファイルは D2 の検査で落ちる）。CH28 が後なら、`pgsql.lock` の注記を ST30 の形の上で D8 のとおりに直す。申し送りは `docs/handoff/ST30.md`。

### D12（仮）. 自己試験と検査の使い捨ての置き場は、EXIT の trap で消す（code.md R6）

`check-dll-imports.sh` の `check_zip`・`self_test` と `build.sh` の `self_test_vc_runtime` は、使い捨ての置き場の後始末を `RETURN` でなく `EXIT` の trap に置き、置き場の場所は trap を置くときに展開する（関数を抜けた後に `local` の変数は読めない）。`set -e`・`die` で exit しても置き場を残さない。どれも 1 つの process で 1 回だけ呼ばれるので、EXIT で足りる。

- 失わない側: 消すのは試験の使い捨ての置き場だけ。配る中身と検査の判定は変わらない
- 費用: 3 か所の trap の 1 行
- **反転条件**: これらの関数を 1 つの process で複数回呼ぶ形に変わる（EXIT の trap が後の呼び出しで上書きされ、先の置き場が残る）。そのときは RETURN と EXIT の両方に置くか、呼び出し側でまとめて消す

## Risks / Trade-offs

- D3 の一覧は名前からの知識（確かさ 2）。まっさらな Windows に無い名前を一覧に入れていても、機械の検査は通る → D10 の確認バッチで当たる。外れていたら一覧から外し、同梱に足す
- 一覧の基準は Windows 10 と 11 だが、実地で確かめる道は Windows 11 の Sandbox だけ（spec-review R10）。Windows 10 にあるかは名前からの知識のまま残る。一覧の名前は Windows 10 より前からある DLL と `api-ms-win-crt-*`（UCRT。Windows 10 から標準）だけなので、10 で欠ける見込みは低いと読むが、確かめていない
- `objdump` の版で `DLL Name:` の出し方が変わると、名前を 1 つも集められずに通ってしまう恐れ → 読み込みの表を持つはずの exe（`pgsql/bin/postgres.exe`）から 1 つも名前が取れなければ落とす（Task 2.1）
- runner の Visual Studio が上がって VC ランタイムの読み込みが変わると、関係の無い PR の `package-artifacts` が落ちる（Q4 の代償）。落ちたときの直し方を `docs/release.md` に書く
- 起動した後に名前で読み込む DLL は見えない。PostgreSQL の拡張そのもの（`plpgsql.dll` など）の有無は、今の `slim` と既存の検査（`postgres.exe` などの名前）が持つ

## Migration Plan

配った版は無い（GitHub に Release も版のタグも無い。`premises.md` 3 行目）。本人の PC に入っている 0.1.0 は VC ランタイムのある PC なので、配り直さない。次に組んだ zip から `vcruntime140_1.dll` が入る。
