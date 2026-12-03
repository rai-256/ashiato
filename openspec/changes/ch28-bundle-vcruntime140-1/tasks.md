# CH28 実装タスク — vcruntime140_1.dll の同梱と、読み込む DLL の欠けの検査

読む順: `proposal.md` → `design.md`（D1〜D11）→ `premises.md` → このファイル → `docs/changes/CH28.md`（依頼の逐語・壊してはいけないもの・完了の判定）→ `tools/release/build.sh` の `windows_notices` と `bundle_vc_runtime` → `tools/release/check-artifacts.sh` の `check_windows_contents` と `self_test` の `win_fixture` → `tools/release/draft.sh` の偽の Windows の zip（2 か所）。

## Global Constraints

- **触ってよいのは `tools/release/build.sh`・`tools/release/check-artifacts.sh`・`tools/release/draft.sh`・`tools/release/pgsql.lock`（注記だけ）・`tools/release/check-dll-imports.sh`（新しい）・`tools/release/fake-pe.py`（新しい）・`tools/release/windows-system-dlls.txt`（新しい）・`tools/release/dll-import-exceptions.txt`（新しい）・`docs/release.md`・`docs/changes/CH28.md`・`docs/handoff/ST30.md`・`openspec/changes/ch28-bundle-vcruntime140-1/**` だけ**（Task 4 の 4.3 が機械で見る）。
  製品のコード（`crates/**`・`collector-android/**`・`web/**`）・`migrations/`・`.github/workflows/*.yml`・`tools/release/pgsql.sh`・`openspec/specs/`・`.harness2` に触れない。workflow に触る理由が出たら手を止め、理由を ledger に書いて A で返す（design D9）
- **`pgsql.lock` は注記だけを直す**。`version`・`url`・`sha256`・`executables`・`dlls`・`license*` の行を変えない（design D8）
- **本物の Microsoft・EDB の DLL や exe を repo に入れない**（試験の材料にもしない。公開の repo の履歴から消せない。Q5・design D6）。偽物は `fake-pe.py` で試験の中で作る
- **読み込みの表を読めない exe・dll を黙って飛ばさない**。`objdump` が PE を読めないときも落とす（design D2・D9）
- `check-dll-imports.sh` と `fake-pe.py` は Linux（`ubuntu-24.04`）で走る。`check-dll-imports.sh` は bash・unzip・`objdump`（GNU binutils）・awk/sed/sort だけ、`fake-pe.py` は python3 の標準ライブラリだけで書く
- 自己試験は、確かめる Scenario ごとに `echo "== Scenario: <名前>"`（`specs/distribution/spec.md` の名前を一字一句）を出してから確かめ、落ちたら rc≠0 で止まる。使い捨てのものは `mktemp -d "${TMPDIR:-/tmp}/…XXXXXX"` の下に作り、`trap` で消す。`/tmp` の固定名に書かない
- **長いコマンドは `scripts/quiet-run`**（`check-artifacts.sh --self-test` は Linux のサーバと APK を組むので数分かかる）

## Task 1: 偽の PE と、読み込む DLL の検査を作る（design D2〜D6・D9）

- [x] 1.1 `tools/release/fake-pe.py` を作る（design D6）: 引数は「出力の場所・`exe` か `dll`・任意の `--text` のファイル・読み込む DLL の名前（0 個以上）」で、読み込みの表に指定の DLL を並べた x86-64 の PE（PE32+。`.idata` の節 1 つで足りる。`premises.md` の最後の行）を書き、`--text` のファイルの中身を末尾に足す。読み込む DLL が 0 個なら読み込みの表を持たない PE を書く。引数が足りなければ使い方を出して rc=2。
  `tools/release/windows-system-dlls.txt`（design D3 の 17 の名前。小文字・1 行 1 つ・頭に `#` の注記で「まっさらな Windows 10 と 11 の System32 にある DLL。VC ランタイムの名前は入れない。足す前にまっさらな Windows で確かめる」）と、`tools/release/dll-import-exceptions.txt`（design D4 の 10 行。タブ区切りの 3 列と頭の注記）を作る。
  検証: `./openspec/changes/ch28-bundle-vcruntime140-1/verify-1.1.sh` rc=0
  （訂正 2026-12-03: 検証の入口を「bash -c 'd=$(mktemp -d "${TMPDIR:-/tmp}/fakepe.XXXXXX"); trap "rm -rf \"$d\"" EXIT; python3 tools/release/fake-pe.py "$d/a.dll" dll VCRUNTIME140.dll VCRUNTIME140_1.dll KERNEL32.dll && test "$(objdump -p "$d/a.dll" | grep -c "DLL Name:")" = 3 && python3 tools/release/fake-pe.py "$d/b.dll" dll && objdump -p "$d/b.dll" >/dev/null && ! grep -iqE "^(vcruntime|msvcp|concrt)" tools/release/windows-system-dlls.txt && test "$(grep -cv "^#" tools/release/dll-import-exceptions.txt)" = 10'」から上の入口に。受け入れ条件は変えない。理由: 例外の表に Q6 の pgxs の 9 行を足した（9aa4f4a83）後、元の鎖の最後の「非注記の行が 10」が成立しない（いまは 19 行。code.md R1）。新しい入口は同じ鎖で、D4 の最初の 10 行（使わない言語の拡張）を pgxs の試験の道具の行と分けて数える 実証: evidence.jsonl 2026-12-03T03:52:30+00:00 FAIL。承認: machine: evidence.jsonl 2026-12-03T03:53:31+00:00 PASS。記録: plan-corrections.md）
- [x] 1.2 `tools/release/check-dll-imports.sh` を作る（引数は zip の場所 1 つ。design D2・D3・D4・D5（仮）・D9）: 始めに `objdump -i` に `pei-x86-64` が無ければ「objdump が Windows の PE を読めない」で落ちる。zip を使い捨ての置き場に展開し、名前が `.exe`・`.dll` で終わる全部のファイル（大文字と小文字を区別しない）に `objdump -p` を当て、`DLL Name:` を集める。
  `objdump` が PE として読めないファイルは `NG: <場所>: PE として読めない` で落とす（読み込みの表を持たない PE は通す）。読む側から見える置き場（根の exe は根、`pgsql/bin`・`pgsql/lib` は `pgsql/bin`。それ以外は自分と同じ置き場）の名前と、Windows の一覧と `api-ms-win-` で始まる名前と照らし（どれも小文字で比べる）、どれにも無ければ例外の表（`ASHIATO_DLL_IMPORT_EXCEPTIONS` があればその場所、無ければ `tools/release/dll-import-exceptions.txt`）の (場所, DLL) の組を見て、無ければ `NG: <場所>: <DLL の名前> が読む側から見える置き場にも Windows の一覧にも無い` を出す。
  例外の表の行で、zip にその場所のファイルがあり、そのファイルがもう表の DLL を読まないか、表の DLL が置き場か一覧にあるものは `NG: 古くなった例外: <場所> <DLL の名前>` を出す（D5（仮）。zip に無い場所の行は見ない）。
  `pgsql/bin/postgres.exe` が zip にあって、その読み込みが 1 つも取れなければ落とす。NG が 1 つでもあれば全部出してから rc=1、無ければ rc=0。
  検証: `bash -c 'd=$(mktemp -d "${TMPDIR:-/tmp}/dllimp.XXXXXX"); trap "rm -rf \"$d\"" EXIT; mkdir -p "$d/z/pgsql/bin" && python3 tools/release/fake-pe.py "$d/z/pgsql/bin/postgres.exe" exe KERNEL32.dll VCRUNTIME140.dll && python3 tools/release/fake-pe.py "$d/z/pgsql/bin/vcruntime140.dll" dll KERNEL32.dll && (cd "$d/z" && zip -qr "$d/ok.zip" .) && tools/release/check-dll-imports.sh "$d/ok.zip" && rm "$d/z/pgsql/bin/vcruntime140.dll" && (cd "$d/z" && zip -qr "$d/ng.zip" .) && ! tools/release/check-dll-imports.sh "$d/ng.zip"'` rc=0
- [x] 1.3 `check-dll-imports.sh --self-test` を作る。`fake-pe.py` で design D6 の表のとおりの偽の zip を組み、`specs/distribution/spec.md` の次の Scenario を、それぞれ印 `== Scenario: <名前>` を出してから確かめる（落ちる側は rc=1 と、THEN が示すと書いた名前が出力にあること、示さないと書いた名前が無いことを見る）:
  「読み込む DLL が置き場か Windows の一覧にあれば、名前の大文字と小文字が揺れても通る」・「msvcp140.dll が読む vcruntime140_1.dll を抜いた zip は、検査で落ちる」・「読む DLL が zip にあっても、読む側から見えない置き場なら落ちる」・「pgsql/lib の dll が pgsql/lib にだけある DLL を読むと落ちる」・「Windows の一覧にも zip にも無い DLL を読むと落ちる」・「PE として読めない exe か dll があれば落ちる」・「objdump が PE を読めなければ、検査は飛ばさずに落ちる」・「postgres.exe から読み込みが 1 つも取れなければ落ちる」・「例外の表の拡張は通り、表に無い組は落ちる」・「例外が要らなくなった拡張があれば落ちる」・「zip に無い拡張の例外の行は見ない」・「Windows の一覧は VC ランタイムの名前を持たない」。
  例外の表の Scenario は、使い捨ての試験用の表を `ASHIATO_DLL_IMPORT_EXCEPTIONS` で渡す（本番の表の中身に依らない。design D4）。objdump の Scenario は、`objdump -i` に `pei-x86-64` を出さない偽の `objdump` を先に置いた PATH で走らせる。
  検証: `scripts/quiet-run dll-imports-self-test -- bash -c 'out=$(tools/release/check-dll-imports.sh --self-test 2>&1) || { printf "%s\n" "$out" | tail -n 40; exit 1; }; for s in "読み込む DLL が置き場か Windows の一覧にあれば、名前の大文字と小文字が揺れても通る" "msvcp140.dll が読む vcruntime140_1.dll を抜いた zip は、検査で落ちる" "読む DLL が zip にあっても、読む側から見えない置き場なら落ちる" "pgsql/lib の dll が pgsql/lib にだけある DLL を読むと落ちる" "Windows の一覧にも zip にも無い DLL を読むと落ちる" "PE として読めない exe か dll があれば落ちる" "objdump が PE を読めなければ、検査は飛ばさずに落ちる" "postgres.exe から読み込みが 1 つも取れなければ落ちる" "例外の表の拡張は通り、表に無い組は落ちる" "例外が要らなくなった拡張があれば落ちる" "zip に無い拡張の例外の行は見ない" "Windows の一覧は VC ランタイムの名前を持たない"; do grep -Fq "== Scenario: $s" <<<"$out" || { echo "印が無い: $s"; exit 1; }; done'` rc=0

## Task 2: VC ランタイムを 3 つ同梱し、許諾の行を同じ並びから書く（design D1・D8）

- [x] 2.1 `tools/release/build.sh` に VC ランタイムの名前の並び `vc_runtime_dlls=(vcruntime140.dll vcruntime140_1.dll msvcp140.dll)` を 1 つ置き、`bundle_vc_runtime` はそれを写し（1 つでも置き場に無ければ今と同じく落ちる）、`windows_notices` の `files:` の行は同じ並びから `pgsql\bin\<名前>` を `, ` でつないで書く（design D1）。
  `bundle_vc_runtime` の上の注釈と `tools/release/pgsql.lock` の VC ランタイムの注記を design D8 のとおりに直す（`pgsql.lock` は注記の行だけ。直した注記は `check-dll-imports.sh` の名前を含む）。
  `build.sh --self-test-vc-runtime` を足す（重い `--self-test` とは別。組み立てはしない）: 使い捨ての置き場に 3 つの名前の空のファイルを置いて `ASHIATO_VC_CRT_DIR` で渡し、`bundle_vc_runtime` が 3 つを写すこと、`windows_notices` を偽の `pgsql`（`LICENSES/postgresql-legalnotice.html` だけ）で書いた `files:` の行が `pgsql\bin\vcruntime140.dll, pgsql\bin\vcruntime140_1.dll, pgsql\bin\msvcp140.dll` であること、置き場から `vcruntime140_1.dll` を消すと `bundle_vc_runtime` が落ちることを見る。
  `check-artifacts.sh --self-test` からもこれを呼ぶ（Task 3。CI の `package-linux` で走る）。
  検証: `tools/release/build.sh --self-test-vc-runtime` rc=0
  検証: `bash -c 'base=$(git merge-base origin/main HEAD); d=$(git diff "$base" -- tools/release/pgsql.lock | grep -E "^[-+][^-+#]" || true); test -z "$d" && grep "^#" tools/release/pgsql.lock | grep -Fq "check-dll-imports.sh" && ! grep -Fq "so build.sh bundles vcruntime140.dll and msvcp140.dll only" tools/release/pgsql.lock'` rc=0

## Task 3: 配布物の検査と自己試験の偽の zip を新しい検査に合わせる（design D2・D6・D7（仮）・D9）

- [x] 3.1 `tools/release/check-artifacts.sh` の `check_windows_contents` で、決め打ちの 2 つの名前の検査（`for crt in vcruntime140.dll msvcp140.dll`）を `"$root/tools/release/check-dll-imports.sh" "$archive"` の呼び出しに替える（落ちたら出力を示して die）。
  `THIRD-PARTY-NOTICES.txt` の `== Microsoft Visual C++ Runtime` の節の `files:` の行から `pgsql\bin\<名前>` を集め、zip の `pgsql/bin` の `vcruntime`・`msvcp`・`concrt` で始まる DLL の名前の集まりと比べ、違えば多い名前・足りない名前を示して落とす（design D7（仮））。根の 3 つの exe の `strings` の検査（VC ランタイムの文字）は残す。
  実物の置き場を見る `check_artifacts` の Windows の zip の所で、今の印の後に `echo '== Scenario: 組んだ Windows の配布物は、読み込む DLL が全部そろっている'` を出し、zip の `pgsql/bin` に `vcruntime140.dll`・`vcruntime140_1.dll`・`msvcp140.dll` があることを見る（無ければ名前を示して落ちる）。この Scenario を担保するのは本物の zip を通す PR の CI の `package-artifacts`（完了の判定 4）で、自己試験の偽の zip で同じ印が出ても担保に数えない。
  自己試験の `win_fixture` を、`fake-pe.py` で design D6 の表のとおりの偽物を作る形にする（今の印の文字列・更新係の宛先は `--text` か作った後の `printf >>` で持たせる。`THIRD-PARTY-NOTICES.txt` の VC ランタイムの節に、3 つの名前の `files:` の行を書く）。
  壊した zip の試し（試験の差し込み・宛先の無い更新係・GitHub API だけの更新係・試験用設定ファイル・許諾の見出し など）は、置き換える exe も `fake-pe.py` で作り（`cp "$work/stamp" …/ashiato-updater.exe` のような PE でない置き換えをしない）、どれも落ちた理由の文言を出力から grep する（新しい検査の「PE として読めない」で落ちて緑のまま残らないように。spec-review R2）。
  今の「VC の実行時の DLL が無い zip は落ちる（review R28）」の試しを、`pgsql/bin/vcruntime140_1.dll` を抜いた zip が `check_windows_contents` で落ち、出力に `VCRUNTIME140_1.dll` があることに替える。
  「許諾の一覧に zip の VC ランタイムの名前が欠ければ落ちる」・「許諾の一覧が zip に無い VC ランタイムの名前を挙げれば落ちる」・「根の exe が VC ランタイムを読む文字を持てば、今までどおり落ちる」を印つきで足す（最後のものは今の「根の実行ファイルが VC の実行時の DLL を読めば落ちる（review N1）」の試しに印を付ける）。
  自己試験の始めに `"$root/tools/release/check-dll-imports.sh" --self-test` と `"$root/tools/release/build.sh" --self-test-vc-runtime` を呼ぶ。
  `tools/release/draft.sh` の偽の Windows の zip（2 か所。今は空の dll と文字列の exe）も同じ偽物にする（`fake-pe.py` を呼ぶ。中身の表は `win_fixture` とそろえる）。
  検証: `scripts/quiet-run artifacts-self-test -- bash -c 'out=$(tools/release/check-artifacts.sh --self-test 2>&1) || { printf "%s\n" "$out" | tail -n 40; exit 1; }; for s in "許諾の一覧に zip の VC ランタイムの名前が欠ければ落ちる" "許諾の一覧が zip に無い VC ランタイムの名前を挙げれば落ちる" "根の exe が VC ランタイムを読む文字を持てば、今までどおり落ちる"; do grep -Fq "== Scenario: $s" <<<"$out" || { echo "印が無い: $s"; exit 1; }; done'` rc=0
  絞った検証: `tools/release/check-dll-imports.sh --self-test` rc=0
  検証: `scripts/quiet-run draft-self-test -- tools/release/draft.sh --self-test` rc=0

## Task 4: 手順の文書と、本物の PostgreSQL での確かめと、触ったファイルの範囲（design D1・D3・D9・D11）

- [x] 4.1 `docs/release.md` の配布物の検査の段落（「配布物は `tools/release/check-artifacts.sh` で確認し…」）の後に、読み込む DLL の検査（`tools/release/check-dll-imports.sh`）が何を見るかと、落ちたときの直し方を足す:
  VC ランタイムの名前が出たら `build.sh` の `vc_runtime_dlls` に足す／Windows の DLL の名前が出たら、まっさらな Windows 10・11 にあることを確かめてから `windows-system-dlls.txt` に足す（VC ランタイムの名前は足さない）／使わない拡張なら `dll-import-exceptions.txt` に理由つきで足す／古くなった例外は行を消す。PostgreSQL や Visual Studio を上げた PR で落ちることがある、とも書く。
  検証: `bash -c 'grep -Fq "check-dll-imports.sh" docs/release.md && grep -Fq "windows-system-dlls.txt" docs/release.md && grep -Fq "dll-import-exceptions.txt" docs/release.md && grep -Fq "vc_runtime_dlls" docs/release.md'` rc=0
- [x] 4.2 本番の Windows の一覧と例外の表を、本物の同梱の PostgreSQL（`pgsql.lock` の 17.12-1）に当てる（design D3・D4）: `tools/release/pgsql.sh fetch` で落として展開し、`slim` した `pgsql` に、`fake-pe.py` で作った VC ランタイムの 3 つ（`msvcp140.dll` は `VCRUNTIME140.dll`・`VCRUNTIME140_1.dll`・`KERNEL32.dll`・`api-ms-win-crt-runtime-l1-1-0.dll`、`vcruntime140_1.dll` は `VCRUNTIME140.dll`・`KERNEL32.dll`、`vcruntime140.dll` は `KERNEL32.dll` を読む。`premises.md` の 1 行目の実物の形）を `bin` に足し、根に Windows の DLL だけを読む偽の exe を 3 つ置いた zip を組み、本番の表（環境変数を渡さない）で `check-dll-imports.sh` が通ることを見る。
  一覧に無い名前で落ちたら、その名前がまっさらな Windows 10・11 の System32 にある DLL かを公式の文書で確かめてから一覧に足し、`premises.md` に行を足す。VC ランタイムや第三者の DLL なら一覧に足さず、手を止めて ledger に書いて A で返す。
  組んだ本物のサーバの Windows の zip（根の Rust の exe と Visual Studio の置き場の VC ランタイムの実物を含む）と runner の `objdump` は、PR の CI の `package-artifacts` が見る（完了の判定 4。merge gate は PR の CI の緑を要る）。
  検証: `scripts/quiet-run pgsql-imports -- bash -c 'set -e; d=$(mktemp -d "${TMPDIR:-/tmp}/pgimp.XXXXXX"); trap "rm -rf \"$d\"" EXIT; z=$(tools/release/pgsql.sh fetch "$d/cache"); unzip -q "$z" -d "$d/x"; mkdir -p "$d/w"; tools/release/pgsql.sh slim "$d/x" "$d/w/pgsql"; f=tools/release/fake-pe.py; python3 $f "$d/w/pgsql/bin/msvcp140.dll" dll VCRUNTIME140.dll VCRUNTIME140_1.dll KERNEL32.dll api-ms-win-crt-runtime-l1-1-0.dll; python3 $f "$d/w/pgsql/bin/vcruntime140_1.dll" dll VCRUNTIME140.dll KERNEL32.dll; python3 $f "$d/w/pgsql/bin/vcruntime140.dll" dll KERNEL32.dll; for e in ashiato-server ashiato-setup ashiato-updater; do python3 $f "$d/w/$e.exe" exe KERNEL32.dll ws2_32.dll; done; (cd "$d/w" && zip -qr "$d/real.zip" .); tools/release/check-dll-imports.sh "$d/real.zip"'` rc=0
- [x] 4.3 触ったファイルが Global Constraints の範囲だけであることを見る。
  検証: `bash -c 'base=$(git merge-base origin/main HEAD); bad=$(git diff --name-only "$base" HEAD | grep -vE "^(tools/release/(build|check-artifacts|check-dll-imports|draft)\.sh|tools/release/(fake-pe\.py|pgsql\.lock|windows-system-dlls\.txt|dll-import-exceptions\.txt)|docs/release\.md|docs/changes/CH28\.md|docs/handoff/ST30\.md|docs/briefs/CH28[^/]*|openspec/changes/ch28-bundle-vcruntime140-1/.*)$" || true); test -z "$bad" || { echo "$bad"; exit 1; }'` rc=0


## 人間の確認待ち（確認バッチ。PR が main に入った後）

Scenario ではない —— 完了の判定の実地の確かめ（design D10）。正典の Scenario「配る zip からのインストールで、2 つのサービスが自動で起きる形で入る」を、VC ランタイムの無いまっさらな Windows で見る。

- [ ] 5.1 **まっさらな Windows に配る zip を入れる**（Q3・D10）: CH28 の入った main で組んだサーバの Windows の zip を、VC ランタイムの入っていないまっさらな Windows Sandbox で `ashiato-setup.exe install` し、`initdb.exe` が 0xC0000135 で落ちずにインストールが終わり、`ashiato-db`・`ashiato-server` のサービスが動いていること。
  CH21 が先に merge されていれば、確認バッチの PC の相手（`tools/tsukau/env-hook.sh real-check-pc`）がこれを行い、その結果で代える。CH21 がまだなら本人が一度 Sandbox に入れる。
  落ちたら、落ちた DLL の名前で design D3 の一覧か D1 の名前の並びを直す change を立てる
