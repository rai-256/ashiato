# CH28 settle の fix report（第 1 回・2026-12-03）

commit: 9bd45d8a7（コード）・fa49659eb（spec・design・Q7）・1.1 の plan_fix の commit・この report と処置の commit。

## R1（fixed 1.1）
- 1.1 の検証コマンドは、Q6 の 9 行を足した後の木では原理的に成立しない（非注記の行が 19）。`scripts/verify-run 1.1`（旧）→ FAIL を記録し、新しい入口 `./openspec/changes/ch28-bundle-vcruntime140-1/verify-1.1.sh`（同じ鎖。例外の表の行は、`pgsql/lib/pgxs/src/test/` の行を除いて 10 を数える ＝ D4 の最初の 10 行）を `--candidate` で PASS させ、`plan_fix.py … --approved machine` で tasks.md を訂正（plan-corrections.md に記録）。
- 走らせた: `scripts/verify-run 1.1` → `1.1 PASS rc=0 … verify-1.1.sh`。
- R7 の答え（Q7）が「9 行を残さない」なら、新しい入口は 10 行を数えるので Q7 の答えに依らずに成り立つ。

## R2（fixed D2）
- `check-dll-imports.sh`: `objdump -p` のデータの表の `Entry d`（Delay Import Directory）が 0 でない exe・dll を `NG: <場所>: 遅延読み込みの表を持つ（この検査は遅延読み込みの DLL の名前を読めない）` で落とす。名前を読む案は bash/awk で RVA を辿る必要があり壊れやすいので採らず、spec の 1 段落目から「遅延読み込みの表を含む」を外し、IF の行と design D2 に「遅延読み込みの表を持てば落とす」を書いた。code-verify の実測（17.12-1 の slim 0/117・0.1.0 の zip 0/116）で、いまの実物は落ちない。
- `fake-pe.py` に `--delay`（データの表の 13 番に 0 でない場所を書く）を足し、自己試験の「PE として読めない exe か dll があれば落ちる」の下に試しを足した。
- 変異: 判定を `=~ ZZZ` に潰す → `--self-test` rc=1。

## R3（fixed D2）
- `objdump -p` の出力の `file format` が `pei-` で始まらなければ `NG: <場所>: PE として読めない`。
- 自己試験に ELF（`type -P true` の写し）を `pgsql/bin/elf.dll` と `ashiato-server.exe` に置く試しを足した（両方の名前を出力に見る）。
- 変異: `!= pei-*` を `== zzz` に → `--self-test` rc=1。

## R4（fixed D4）
- 例外の表の行の場所は `pgsql/lib/` の下に限る。外の行は `NG: 例外の表の行は pgsql/lib の下に限る: …` で落とし、awk の照合でも効かせない（本物の欠けの NG も出る）。spec の Requirement と design D4 に書いた。本番の表の 19 行は全部 `pgsql/lib/` の下（`grep -v '^#' … | grep -vc '^pgsql/lib/'` = 0）。
- 自己試験: `pgsql/bin/msvcp140.dll	VCRUNTIME140_1.dll` の行を持つ表で、`vcruntime140_1.dll` を抜いた zip が落ち、`pgsql/lib の下に限る` と `pgsql/bin/msvcp140.dll: VCRUNTIME140_1.dll` を示す。
- 変異: stale ループの場所の検査を `if false` に → rc=1。awk の `p ~ /^pgsql\/lib\//` を外す → rc=1。

## R5（fixed 3.1）
- `check-artifacts.sh` の「根の exe が VC ランタイムを読む文字を持てば、今までどおり落ちる」の試しを、`ashiato-server.exe`・`ashiato-setup.exe`・`ashiato-updater.exe` のそれぞれに当てるループにした（どれも `<exe> が VC の実行時の DLL を読む` を grep。通れば die）。
- 走らせた: `scripts/verify-run 3.1`（結果は下の「検証」）。

## R6（fixed D12 仮）
- `check_zip`・`self_test`（check-dll-imports.sh）と `self_test_vc_runtime`（build.sh）の trap を `RETURN` から `EXIT` に替え、置き場の場所は trap を置くときに `printf %q` で展開（関数を抜けた後は local が読めない）。design D12（仮）と provisional.jsonl に載せた。
- 確かめ: `pei-x86-64` を出さない偽の objdump を PATH の先に置いて `--self-test` を落とす → rc=1、`$TMPDIR` の `dllimp*` は前 1・後 1（前からあった他の席の 1 つ）。build.sh の並びから 1 つ抜いて落とす → `ashiato-vc-selftest.*` は前 0・後 0。

## R7（escalated）
- premise。Q6 の答えの逐語の記録が無い。deep.md に Q7（`(未回答)`・loss つき）を足し、`deep-questions-r4.json` と `docs/briefs/CH28-deep-r4.html`（`ask_wizard.py` rc=0）を作った。答えが「今のまま」以外なら、例外の表の 9 行と design D4・spec を直す。

## R8（fixed D1）
- `build.sh --print-vc-runtime-dlls`（`vc_runtime_dlls` を 1 行 1 つで出す）を足し、`check_artifacts` の有無のループ・`win_fixture`・`draft.sh` の `fake_windows_tree` と `VC_FILES_LINE` がそれを読む。偽の zip は、3 つの実物の形の偽物の後に、並びに足された名前を `KERNEL32.dll` だけを読む偽の dll として置き、許諾の行も並びから作る（D7 の突き合わせと合う）。
- `build.sh --self-test-vc-runtime`: 偽の CRT の置き場と期待する `files:` の行を並びから作る。Q4 の 3 つが並びにあることは別に見る（抜く変異は落ち続ける）。
- 確かめ: 並びから `vcruntime140_1.dll` を抜く → `NG: VC ランタイムを写していない: vcruntime140_1.dll（vc_runtime_dlls に無い）` rc=1。`concrt140.dll` を足す → rc=0（指摘の筋書きは通るようになった）。

## R9（fixed D7）
- 比べる前に空の行を落とし（`grep -v '^$'`）、`files:` の行から名前が 1 つも取れなければ `THIRD-PARTY-NOTICES.txt の VC ランタイムの節に files: の行（pgsql\bin\<名前>）が無い` で落とす。
- 自己試験に `files:` の行を消した zip が落ち、出力に `files: の行` があることを足した（「許諾の一覧に zip の VC ランタイムの名前が欠ければ落ちる」の後）。

## R10（fixed D9）
- `objdump -i` の出力を変数に取ってから `grep -q`（パイプの SIGPIPE を避ける）。偽の objdump の試し（「objdump が PE を読めなければ…」）は通り続ける。

## R11（fixed D4）
- 再現: 本番の 3 列の表を CRLF にした写しでは、0.1.0 相当の偽の zip（plperl.dll が perl540.dll を読む）が **rc=0 で通り、指摘の筋書きは再現しなかった**（CR は 3 列目の理由に付く）。2 列の行（理由なし）の CRLF では `NG: … perl540.dll …` と `NG: 古くなった例外` が出て再現した。
- 直し: awk の照合で `sub(/\r$/, "")`、read のループで `place`・`edll` の末尾の CR を落とす。自己試験に 2 列・CRLF の試験用の表で例外が効く試しを足した。
- 変異: awk の `sub` を外す → rc=1。read の CR 落としを外す → rc=1。

## 検証
- `scripts/verify-run 1.1` PASS（新しい入口 `verify-1.1.sh`。旧コマンドは同じ木で FAIL を記録してから plan_fix）
- `scripts/verify-run 1.2` PASS 10s・`1.3` PASS 25s（12 の印）・`2.1` PASS（2 本）・`4.1` PASS・`4.3` PASS（触ったファイルは範囲の中）
- `scripts/verify-run 4.2` PASS 93s（本物の PostgreSQL 17.12-1 の slim・本番の表。R3/R2/R4 の直しの後も通る ＝ 本物の EDB の exe・dll は全部 `pei-`・遅延読み込みなし・例外の 19 行は全部 `pgsql/lib/` の下）
- `scripts/verify-run 3.1 --focused` PASS（`check-dll-imports.sh --self-test` 17s・`draft.sh --self-test` 94s）→ `scripts/verify-run 3.1` PASS 833s（`check-artifacts.sh --self-test` と 3 つの印）
- `python3 scripts/review_triage.py . ch28-bundle-vcruntime140-1 --no-verdict` → triage: OK rc=0
- 見ていない: PR の CI の `package-artifacts`（本物の組んだ Windows の zip・runner の objdump）。PR がまだ無い

## 答えの後の見直し（R7）
- deep.md Q7 の答え: 「例外の表に 9 行足す（今のまま）」。逐語は `deep-answers-3.txt` の 2〜4 行目（Q6・Q7）
- 照合: `grep -c pgxs/src/test tools/release/dll-import-exceptions.txt` → 9。design D4 の「試験の道具も載せる」の段は deep.md Q6・Q7 を名指しし、答えと同じ中身。成果物は変えない
- R7 の処置は escalated のまま（premise。答えは脇に書き添えた）

# settle（final review の R12〜R19）

## R12（fixed D3）
- 再現: 自己試験に「本番の一覧を CRLF にした写しを `ASHIATO_WINDOWS_SYSTEM_DLLS` で渡すと通る」試しを先に足して走らせた → `NG: pgsql/bin/vcruntime140.dll: KERNEL32.dll が…無い` などで落ちた（指摘どおり）。
- 直し: 一覧を読むループで `line="${line%$'\r'}"`。一覧の置き場は `ASHIATO_WINDOWS_SYSTEM_DLLS` で差し替えられるようにした（既定は今までどおり `windows-system-dlls.txt`）。直した後は `check-dll-imports.sh --self-test` rc=0。

## R13（fixed 3.1）
- `sed -i '/^== rustls /d'` の試しに `grep -Fq 'rustls の見出しが無い' … || die "…別の理由で落ちた: $output"` を足した。
- PostgreSQL の許諾の見出し・THIRD-PARTY-NOTICES.txt の欠けの 2 つの試しの die の文言を中身に合わせた（「PostgreSQL の許諾の見出しの無い依存一覧を通した」「THIRD-PARTY-NOTICES.txt の無い zip を通した」）。

## R14（fixed 3.1）
- 前置きを「Windows の zip の読み込む DLL の検査で落ちた: $dll_out」にした。旧文言を grep する箇所は repo に無い（`grep -rn '読み込む DLL が欠けている'` 0 件。review/ を除く）。

## R15（fixed 4.1）
- docs/release.md に「名前で選べない落ち方」の箇条を足した: 見えない置き場（見える置き場の定義・`vc_runtime_dlls` では pgxs から見えない）、PE でない・遅延読み込み、例外の表の行が `pgsql/lib/` の外、objdump が PE を読めない。

## R16（fixed D2）
- spec.md 6 行目を「`pgsql/bin` と `pgsql/lib` の直下の exe と dll なら `pgsql/bin`」にした（実装の `visible_dir` と同じ読み）。

## R17（fixed 1.3）
- `shows "objdump が Windows の PE を読めない"` にした。変異: 本体の文言を「objdump は PE を扱えない」に変えると自己試験が `出力に objdump が Windows の PE を読めない が無い` で落ちた（戻した）。

## R18（fixed 1.3）
- 偽の objdump の台本で本物のパスを `%q` で埋めるようにした。自己試験は通る。

## R19（fixed 2.1）
- stderr を `err` に取り、`VC の実行時の DLL が無い: $crt/vcruntime140_1.dll` が出ることを確かめる。変異: `bundle_vc_runtime` の die の文言を変えると `NG: vcruntime140_1.dll の欠け以外の理由で落ちた: …` rc=1（戻した）。

## 検証
- `scripts/verify-run 1.3` PASS・`2.1` PASS（2 本）・`4.1` PASS・`4.3` PASS（触ったファイルは範囲の中）
- `python3 scripts/review_triage.py . ch28-bundle-vcruntime140-1 --no-verdict` → triage: OK rc=0
- `scripts/quiet-run artifacts-self-test -- tools/release/check-artifacts.sh --self-test` rc=0 803s（R13 の grep・R14 の前置き・R12 の直しを含む。全文 `.superpowers/sdd/logs/20261203-132526-artifacts-self-test.log`）。`scripts/verify-run 3.1` の証跡は取り直していない

## settle（final review 2 回目の R20〜R23）

- R20（fixed D2）: design.md D2 の「読む側から見える置き場」を「`pgsql/bin` と `pgsql/lib` の直下の exe・dll は `pgsql/bin`（下の階層は含めない）」に、同じ D2 の「外の exe・dll」の箇条を「直下の外（`pgsql/lib/pgxs/src/test/…` の exe を含む）」に直した。check-dll-imports.sh の `visible_dir` の注釈にも「直下」と「下の階層は自分と同じ置き場」を足した。コードの振る舞いは変えていない
- R21（fixed 4.1）: docs/release.md の「例外の表の行は pgsql/lib の下に限る」の直し方を「行を消し、欠けた DLL を同梱して直す。Windows の一覧に足してよいのは、まっさらな Windows 10・11 の System32 にあると確かめたときだけ」に直した
- R22（fixed D3）: `ASHIATO_WINDOWS_SYSTEM_DLLS` の読み込みの前に「自己試験用の差し替え口・CI と台本は設定しない」の注釈を足した。`grep -rn ASHIATO_WINDOWS_SYSTEM_DLLS tools .github` は check-dll-imports.sh の注釈・読み込み・自己試験の 3 行だけ。security review の節は別の席の記録なので書き換えていない
- R23（fixed D3）: 一覧の読み込みで CR に加えて前後の空白を落とす（`line="${line#"${line%%[![:space:]]*}"}"; line="${line%"${line##*[![:space:]]}"}"`）。自己試験の CRLF の一覧の試しを、各行の末尾に「空白・タブ・CR」を付けた一覧に変えた
  - `bash tools/release/check-dll-imports.sh --self-test` → `OK: check-dll-imports self-test` rc=0
  - 変異: 空白を落とす行を消すと、自己試験が rc=1（`NG: pgsql/bin/vcruntime140.dll: KERNEL32.dll が読む側から見える置き場にも Windows の一覧にも無い` ほか）。戻して rc=0
- 検証: `scripts/verify-run` 1.3・3.1・4.1・4.2・4.3 を全体で PASS（evidence.jsonl。3.1 は final review の勧めで `--focused` の後に全体を取り直した）
