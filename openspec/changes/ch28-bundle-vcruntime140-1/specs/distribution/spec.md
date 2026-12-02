## ADDED Requirements

### Requirement: サーバの Windows の配布物は、中の exe と dll が読み込む DLL を、読む側から見える置き場か Windows に持つ

THE SYSTEM SHALL サーバの Windows の配布物（zip）の中の全部の exe と dll について、読み込みの表に載った DLL が、読む側から見える置き場の zip の中にあるか、Windows に入っている DLL の一覧（`tools/release/windows-system-dlls.txt` の名前と `api-ms-win-` で始まる名前）にあることを、配布物の検査で確かめる。
読む側から見える置き場は、zip の根の exe なら zip の根、`pgsql/bin` と `pgsql/lib` の exe と dll なら `pgsql/bin` とする。名前は大文字と小文字を区別せずに比べる。
IF 読み込む DLL がそのどちらにも無い THEN THE SYSTEM SHALL 配布物の検査を落とし、読む側の zip の中の場所と、無い DLL の名前を示す。
IF zip の中の exe か dll の読み込みの表を読めない THEN THE SYSTEM SHALL 飛ばさずに配布物の検査を落とし、読めないファイルの場所を示す。
THE SYSTEM SHALL ashiato が使わない言語の拡張が読む zip に無い DLL を、例外の表（`tools/release/dll-import-exceptions.txt`。拡張の zip の中の場所・無い DLL の名前・理由）に載った組に限って通し、表に無い組は落とす。
IF 例外の表の拡張が zip にあり、その拡張の載った DLL が今は読む側から見える置き場か Windows の一覧にある THEN THE SYSTEM SHALL 古くなった例外として配布物の検査を落とす。
THE SYSTEM SHALL Windows に入っている DLL の一覧に、VC ランタイムの DLL（`vcruntime`・`msvcp`・`concrt` で始まる名前）を載せない。
THE SYSTEM SHALL サーバの Windows の配布物の `pgsql\bin` に、Visual Studio の再頒布の置き場の `vcruntime140.dll`・`vcruntime140_1.dll`・`msvcp140.dll` を入れ、`THIRD-PARTY-NOTICES.txt` の VC ランタイムの節の `files:` の行に、zip の `pgsql\bin` にある VC ランタイムの DLL と同じ名前の集まりを挙げる。

導出元: CH28（CH21 の Sandbox で、`msvcp140.dll` が読む `VCRUNTIME140_1.dll` が zip に無く、まっさらな Windows でインストールが失敗した）。
基準の Windows は、まっさらな Windows 10 と 11 とする（要件に版の定めは無い）。
起動した後に名前で読み込む DLL（`LoadLibrary`）は読み込みの表に載らないので、この検査の外とする。

#### Scenario: 組んだ Windows の配布物は、読み込む DLL が全部そろっている

- **WHEN** 配る形で組んだサーバの Windows の配布物に、配布物の検査（`tools/release/check-artifacts.sh`）を当てる
- **THEN** 読み込みの検査は通り、`pgsql/bin` に `vcruntime140.dll`・`vcruntime140_1.dll`・`msvcp140.dll` があり、`THIRD-PARTY-NOTICES.txt` の VC ランタイムの `files:` の行は同じ 3 つを挙げる

#### Scenario: msvcp140.dll が読む vcruntime140_1.dll を抜いた zip は、検査で落ちる

- **GIVEN** `pgsql/bin/msvcp140.dll` が `VCRUNTIME140.dll` と `VCRUNTIME140_1.dll` を読み込む偽の zip から、`pgsql/bin/vcruntime140_1.dll` を抜く
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/bin/msvcp140.dll` と `VCRUNTIME140_1.dll` を示す

#### Scenario: 読む DLL が zip にあっても、読む側から見えない置き場なら落ちる

- **GIVEN** zip の根の `ashiato-setup.exe` が `libpq.dll` を読み込み、`libpq.dll` は `pgsql/bin` にだけある偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`ashiato-setup.exe` と `libpq.dll` を示す

#### Scenario: Windows の一覧にも zip にも無い DLL を読むと落ちる

- **GIVEN** `pgsql/bin/postgres.exe` が、Windows の一覧にも zip にも無い `libnotbundled.dll` を読み込む偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/bin/postgres.exe` と `libnotbundled.dll` を示す

#### Scenario: 読み込みの表を読めない exe か dll があれば落ちる

- **GIVEN** `pgsql/bin` に中身が空の dll を置いた偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、その dll の場所を示す

#### Scenario: 例外の表の拡張は通り、表に無い組は落ちる

- **GIVEN** 例外の表に載った `pgsql/lib/plperl.dll` が `perl540.dll` を読み込み、表に載っていない `pgsql/lib/other.dll` も `perl540.dll` を読み込む偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`pgsql/lib/other.dll` を示し、`pgsql/lib/plperl.dll` は示さない

#### Scenario: 例外が要らなくなった拡張があれば落ちる

- **GIVEN** 例外の表に載った `pgsql/lib/plperl.dll` があり、`pgsql/bin` に `perl540.dll` も置いた偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、古くなった例外として `pgsql/lib/plperl.dll` と `perl540.dll` を示す

#### Scenario: Windows の一覧は VC ランタイムの名前を持たない

- **WHEN** 検査の自己試験が `tools/release/windows-system-dlls.txt` を読む
- **THEN** `vcruntime`・`msvcp`・`concrt` で始まる名前は 1 つも無い

#### Scenario: 許諾の一覧の VC ランタイムの名前が zip の DLL と違えば落ちる

- **GIVEN** `pgsql/bin` に `vcruntime140_1.dll` があるのに、`THIRD-PARTY-NOTICES.txt` の VC ランタイムの `files:` の行が `vcruntime140.dll` と `msvcp140.dll` だけを挙げる偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`vcruntime140_1.dll` を示す

#### Scenario: 根の exe が VC ランタイムを読む文字を持てば、今までどおり落ちる

- **GIVEN** zip の根の `ashiato-server.exe` が、読み込みの表には Windows の DLL だけを持ち、中に `VCRUNTIME140.dll` の文字を持つ偽の zip
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`ashiato-server.exe` が VC の実行時の DLL を読むと示す
