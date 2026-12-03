## ADDED Requirements

### Requirement: サーバの Windows の配布物は、中の exe と dll が読み込む DLL を、読む側から見える置き場か Windows に持つ

THE SYSTEM SHALL サーバの Windows の配布物（zip）の中の全部の exe と dll について、読み込みの表（`objdump -p` が `DLL Name:` で出すもの）に載った DLL が、読む側から見える置き場の zip の中にあるか、Windows に入っている DLL の一覧（`tools/release/windows-system-dlls.txt` の名前と `api-ms-win-` で始まる名前）にあることを、配布物の検査で確かめる。
読む側から見える置き場は、zip の根の exe なら zip の根、`pgsql/bin` と `pgsql/lib` の直下の exe と dll なら `pgsql/bin`、それ以外の場所の exe と dll なら自分と同じ置き場とする（`pgsql/lib` の dll が `pgsql/lib` にだけある DLL を読めば落とす）。名前は大文字と小文字を区別せずに比べる。
IF 読み込む DLL がそのどちらにも無い THEN THE SYSTEM SHALL 配布物の検査を落とし、読む側の zip の中の場所と、無い DLL の名前を示す。
IF zip の中の exe か dll を `objdump` が PE（`file format pei-`）として読めない、または遅延読み込みの表を持つ（`objdump -p` は遅延読み込みの DLL の名前を出さない）THEN THE SYSTEM SHALL 飛ばさずに配布物の検査を落とし、そのファイルの場所を示す。PE として読めて読み込みの表を持たない dll（ICU のデータの dll など）は、読み込む DLL が無いものとして通す。
IF 検査を走らせる `objdump` が Windows の PE（`pei-x86-64`）を読めない、または zip にある `pgsql/bin/postgres.exe` から読み込む DLL を 1 つも取れない THEN THE SYSTEM SHALL 配布物の検査を落とす。
THE SYSTEM SHALL ashiato が使わない言語の拡張と、PostgreSQL の拡張を作るときの試験の道具（`pgsql/lib/pgxs/src/test/` の exe）が読む、読む側から見える置き場に無い DLL を、例外の表（`tools/release/dll-import-exceptions.txt`。読む側の zip の中の場所・無い DLL の名前・理由）に載った組に限って通し、表に無い組は落とす。例外の表に `pgsql/lib/` の外の場所の行があれば、配布物の検査を落とす（VC ランタイムの欠けを表で隠さない）。
IF 例外の表の拡張が zip にあり、その拡張がもう表の DLL を読まないか、表の DLL が読む側から見える置き場か Windows の一覧にある THEN THE SYSTEM SHALL 古くなった例外として配布物の検査を落とす。zip に無い場所の行は見ない。
THE SYSTEM SHALL Windows に入っている DLL の一覧に、VC ランタイムの DLL（`vcruntime`・`msvcp`・`concrt` で始まる名前。大文字と小文字を区別しない）を載せない。
THE SYSTEM SHALL サーバの Windows の配布物の `pgsql\bin` に、Visual Studio の再頒布の置き場の `vcruntime140.dll`・`vcruntime140_1.dll`・`msvcp140.dll` を入れ、`THIRD-PARTY-NOTICES.txt` の VC ランタイムの節の `files:` の行に、zip の `pgsql\bin` にある VC ランタイムの DLL と同じ名前の集まりを挙げる。

導出元: CH28（CH21 の Sandbox で、`msvcp140.dll` が読む `VCRUNTIME140_1.dll` が zip に無く、まっさらな Windows でインストールが失敗した）。
Windows の一覧の基準は、まっさらな Windows 10 と 11 とする（要件に版の定めは無い）。
起動した後に名前で読み込む DLL（`LoadLibrary`）は読み込みの表に載らないので、この検査の外とする。

#### Scenario: 組んだ Windows の配布物は、読み込む DLL が全部そろっている

- **WHEN** 配る形で組んだサーバの Windows の配布物に、配布物の検査（`tools/release/check-artifacts.sh`）を当てる
- **THEN** 読み込みの検査は通り、`pgsql/bin` に `vcruntime140.dll`・`vcruntime140_1.dll`・`msvcp140.dll` がある

#### Scenario: 読み込む DLL が置き場か Windows の一覧にあれば、名前の大文字と小文字が揺れても通る

- **GIVEN** 読み込みの表の `KERNEL32.dll`・`VCRUNTIME140.dll`・`api-ms-win-crt-runtime-l1-1-0.dll` を、一覧の `kernel32.dll`・zip の `pgsql/bin/vcruntime140.dll`・`api-ms-win-` の規則で満たし、`pgsql/lib` の dll が `pgsql/bin` の DLL を読み、読み込みの表を持たない dll も入れた偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 読み込みの検査は rc=0 で通る

#### Scenario: msvcp140.dll が読む vcruntime140_1.dll を抜いた zip は、検査で落ちる

- **GIVEN** `pgsql/bin/msvcp140.dll` が `VCRUNTIME140.dll` と `VCRUNTIME140_1.dll` を読み込む偽の zip から、`pgsql/bin/vcruntime140_1.dll` を抜く
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/bin/msvcp140.dll` と `VCRUNTIME140_1.dll` を示す

#### Scenario: 読む DLL が zip にあっても、読む側から見えない置き場なら落ちる

- **GIVEN** zip の根の `ashiato-setup.exe` が `libpq.dll` を読み込み、`libpq.dll` は `pgsql/bin` にだけある偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`ashiato-setup.exe` と `libpq.dll` を示す

#### Scenario: pgsql/lib の dll が pgsql/lib にだけある DLL を読むと落ちる

- **GIVEN** `pgsql/lib/plsample.dll` が `libsample.dll` を読み込み、`libsample.dll` は `pgsql/lib` にだけある偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/lib/plsample.dll` と `libsample.dll` を示す

#### Scenario: Windows の一覧にも zip にも無い DLL を読むと落ちる

- **GIVEN** `pgsql/bin/postgres.exe` が、Windows の一覧にも zip にも無い `libnotbundled.dll` を読み込む偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/bin/postgres.exe` と `libnotbundled.dll` を示す

#### Scenario: PE として読めない exe か dll があれば落ちる

- **GIVEN** `pgsql/bin` に、中身が空の dll・PE でない（ELF の）dll・遅延読み込みの表を持つ dll のどれか 1 つを置いた偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、その dll の場所を示す

#### Scenario: objdump が PE を読めなければ、検査は飛ばさずに落ちる

- **GIVEN** `pei-x86-64` を持たない偽の `objdump` を先に見つける PATH
- **WHEN** 通るはずの偽の zip に配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`objdump` が Windows の PE を読めないと示す

#### Scenario: postgres.exe から読み込みが 1 つも取れなければ落ちる

- **GIVEN** `pgsql/bin/postgres.exe` が読み込みの表を持たない偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/bin/postgres.exe` を示す

#### Scenario: 例外の表の拡張は通り、表に無い組は落ちる

- **GIVEN** 試験用の例外の表に (`pgsql/lib/plfake.dll`, `fakelang.dll`) の組だけを載せ、`pgsql/lib/plfake.dll` と表に無い `pgsql/lib/other.dll` がどちらも `fakelang.dll` を読み込む偽の zip
- **WHEN** 試験用の例外の表で配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/lib/other.dll` を示し、`pgsql/lib/plfake.dll` は示さない

#### Scenario: 例外が要らなくなった拡張があれば落ちる

- **GIVEN** 試験用の例外の表に (`pgsql/lib/plfake.dll`, `fakelang.dll`) を載せ、`pgsql/lib/plfake.dll` があって `pgsql/bin/fakelang.dll` も置いた偽の zip と、`pgsql/lib/plfake.dll` がもう `fakelang.dll` を読まない偽の zip
- **WHEN** 試験用の例外の表で、それぞれに配布物の検査を当てる
- **THEN** どちらも 0 でない終了コードで終わり、古くなった例外として `pgsql/lib/plfake.dll` と `fakelang.dll` を示す

#### Scenario: zip に無い拡張の例外の行は見ない

- **GIVEN** 試験用の例外の表に (`pgsql/lib/plfake.dll`, `fakelang.dll`) を載せ、`pgsql/lib/plfake.dll` を持たない偽の zip
- **WHEN** 試験用の例外の表で配布物の検査を当てる
- **THEN** 読み込みの検査は rc=0 で通る

#### Scenario: Windows の一覧は VC ランタイムの名前を持たない

- **WHEN** 検査の自己試験が `tools/release/windows-system-dlls.txt` を読む
- **THEN** 大文字と小文字を区別せずに、`vcruntime`・`msvcp`・`concrt` で始まる名前は 1 つも無い

#### Scenario: 許諾の一覧に zip の VC ランタイムの名前が欠ければ落ちる

- **GIVEN** `pgsql/bin` に `vcruntime140_1.dll` があるのに、`THIRD-PARTY-NOTICES.txt` の VC ランタイムの `files:` の行が `vcruntime140.dll` と `msvcp140.dll` だけを挙げる偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`vcruntime140_1.dll` を示す

#### Scenario: 許諾の一覧が zip に無い VC ランタイムの名前を挙げれば落ちる

- **GIVEN** `THIRD-PARTY-NOTICES.txt` の VC ランタイムの `files:` の行が、zip に無い `pgsql\bin\concrt140.dll` も挙げる偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`concrt140.dll` を示す

#### Scenario: 根の exe が VC ランタイムを読む文字を持てば、今までどおり落ちる

- **GIVEN** zip の根の `ashiato-server.exe` が、読み込みの表には Windows の DLL だけを持ち、中に `VCRUNTIME140.dll` の文字を持つ偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`ashiato-server.exe` が VC の実行時の DLL を読むと示す
