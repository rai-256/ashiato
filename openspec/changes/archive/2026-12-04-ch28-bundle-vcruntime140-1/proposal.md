# CH28 — サーバの Windows の zip に vcruntime140_1.dll を同梱し、読み込む DLL の欠けを検査で落とす

> 軽い路の申告は「当たらない」（`lane-verdict.json` の `entry`）で、通常の路（深掘りから）を通る。依頼（`docs/changes/CH28.md` の逐語）の何を・なぜ・どこまでは本人の依頼として扱う。
> 第 1 回の深掘り（Q1〜Q5）は答え待ちで、この仕様は推奨の答えで先に書いた（`deep.md`）。

## Why

CH21 の本物の Sandbox（まっさらな Windows 11、VC++ ランタイム未導入）で、配る形のサーバの zip を `ashiato-setup.exe install` で入れると、
`initdb.exe` が 0xC0000135（DLL が見つからない）で落ち、インストールが失敗した。
同梱の `pgsql/bin/msvcp140.dll`（`tools/release/build.sh` が Visual Studio の再頒布の置き場から写す）が `VCRUNTIME140_1.dll` を読み込むが、zip に入っていない（`premises.md` 1〜4 行目。確かさ 5）。
本人の PC と CI の Windows には VC ランタイムが入っているので見えなかった。

今の検査（`tools/release/check-artifacts.sh` の `check_windows_contents`）は、決め打ちの 2 つの名前（`vcruntime140.dll`・`msvcp140.dll`）が zip にあるかしか見ない。
同じ種類の欠けは、名前の一覧を人が直さない限り、次も本物の Windows に入れるまで見えない。

## What Changes

- `tools/release/build.sh`: VC ランタイムの同梱を 3 つ（`vcruntime140.dll`・`vcruntime140_1.dll`・`msvcp140.dll`）にする。許諾の一覧（`THIRD-PARTY-NOTICES.txt`）の `files:` の行も同じ 3 つを、同じ 1 つの名前の並びから書く（design D1）。VC ランタイムの注記を実物に合わせて直す（D8）
- `tools/release/check-dll-imports.sh`（新しい）: zip の中の全部の exe・dll の読み込みの表（`objdump -p` の `DLL Name:`）を読み、読み込む DLL が「読む側から見える置き場の zip の中」か「Windows に入っている DLL の一覧」にあることを見る。無ければ、読む側と DLL の名前を示して落ちる。読み込みの表を読めない exe・dll は落とす。`--self-test` を持つ（D2〜D6）
- `tools/release/windows-system-dlls.txt`（新しい）: Windows に入っている DLL の名前の一覧（D3）。`tools/release/dll-import-exceptions.txt`（新しい）: ashiato が使わない言語の拡張（Perl・Python・Tcl・XSLT の 10 個）と、PostgreSQL の試験の道具（`lib/pgxs/src/test/` の 3 つ）が読む、読む側から見える置き場に無い DLL の例外の表（D4）
- `tools/release/fake-pe.py`（新しい）: 自己試験の偽の exe・dll（読み込みの表と、印の文字列を持つ小さな PE）を作る（D6）
- `tools/release/check-artifacts.sh`: `check_windows_contents` の決め打ちの 2 つの名前の検査を、新しい検査の呼び出しと許諾の `files:` の行の突き合わせに替える。根の 3 つの exe が VC ランタイムを読まないことを見る今の検査は残す（D7）。自己試験の偽の zip（`win_fixture`）を、読み込みの表を持つ偽物にする
- `tools/release/draft.sh`: 自己試験の偽の Windows の zip（2 か所）を、同じ偽物にする
- `tools/release/pgsql.lock`: VC ランタイムの注記（「VCRUNTIME140_1.dll は pgAdmin だけが読む」）を直す。`version`・`url`・`sha256`・`executables`・`dlls` は変えない（D8）
- `docs/release.md`: 配布物の検査の段落に、読み込む DLL の検査と、PostgreSQL や Visual Studio を上げて検査が落ちたときの直し方（一覧・例外の表・`build.sh` の名前の並び）を足す
- `docs/changes/CH28.md`: front matter の capability・価値・壊してはいけないもの・完了の判定

**変えないもの**: 製品のコード（`crates/**`・`collector-android`・`web`）・移行・`.github/workflows/*.yml`（新しい検査は今の `check_windows_contents` を通る job でそのまま走る）・`tools/release/pgsql.sh`（`slim` が写すもの）・同梱の PostgreSQL の版と DLL の一覧・Linux の配布物と PC の収集アプリと APK の検査・正典の既存の Requirement の文言（CH26 の「lock の DLL の一覧は…（Windows と VC の実行時の DLL は数えない）」を含む）。

## Capabilities

### New Capabilities

なし。

### Modified Capabilities

- `distribution`: 新しい Requirement「サーバの Windows の配布物は、中の exe と dll が読み込む DLL を、読む側から見える置き場か Windows に持つ」を足す（ADDED）。
  既存の Requirement は変えない（走っている ST30 が「サーバのインストールは…」「サーバの Windows の配布物は…」を MODIFIED で書き換えるので、ぶつからないよう別の Requirement にする）。
  `docs/changes/CH28.md` の front matter の `capability` を `[distribution]` にする。

## Impact

- 配る物: サーバの Windows の zip の `pgsql/bin` に `vcruntime140_1.dll` が 1 つ増え、`THIRD-PARTY-NOTICES.txt` の VC ランタイムの `files:` の行が 3 つになる。ほかの配布物は変わらない
- CI: 新しい検査は `check_windows_contents` を呼ぶ全部の job（`ci.yml` の `package-artifacts`、`release.yml`・`nightly.yml`・`number.yml`・`draft.sh` の配布物の検査。どれも `ubuntu-24.04`）で走り、`objdump`（GNU binutils）の `pei-x86-64` の読み取りに依る。自己試験は `package-linux`（`check-artifacts.sh --self-test`）と `chain`（`draft.sh --self-test`）で全 PR に走る
- 走っている change との重なり:
  - **ST30**（`feat/st30-daily-weekly-backup`）: `check-artifacts.sh` の `win_fixture` に空の exe を 4 つ足し、`pgsql.lock` の `executables` とその上の注記を書き換える。後から merge する側が合わせる —— ST30 が後なら、足す exe を `fake-pe.py` で作る（空のファイルは新しい検査で落ちる）。CH28 が後なら、`pgsql.lock` の注記を ST30 の形の上に書き直す。申し送りは `docs/handoff/ST30.md`
  - **CH21**（`feat/ch21-trial-use-before-verify`）: `tools/release/` を変えた change を確認バッチの PC の相手（まっさらな Sandbox に配る zip を入れる）の範囲に入れる（CH21 の design D2）。CH21 が先に merge されれば、CH28 の入る確認バッチで AI が Sandbox に入れて確かめる（Q3 の推奨）。ファイルは重ならない
  - **CH27**: 重ならない
