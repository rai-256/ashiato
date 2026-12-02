# CH28 spec の独立検査（spec-review。`spec --draft`・第 1 回の先読み）

対象: `openspec/changes/ch28-bundle-vcruntime140-1/`（proposal・specs/distribution/spec.md・design・tasks・premises・provisional.jsonl）・
`docs/changes/CH28.md`・`docs/handoff/ST30.md` の追記。材料に deep.md・deep-questions.json・review/deep.md。
実物は `tools/release/{build,check-artifacts,draft,pgsql}.sh`・`pgsql.lock`・`.github/workflows/ci.yml`、走っている change は
`origin/feat/st30-daily-weekly-backup`・`origin/docs/st30-upstream`・`feat/ch21-trial-use-before-verify` を読んだ。

## 機械の検査

- `openspec validate ch28-bundle-vcruntime140-1 --strict` → `Change 'ch28-bundle-vcruntime140-1' is valid`
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109。CH28 と無関係）
- `python3 scripts/check_scenarios.py . ch28-bundle-vcruntime140-1` → `scenarios: FAIL (担保なし 10 件)`。
  10 件とも CH28 の新しい Scenario で、実装の前なので印が無いのは想定どおり。tasks が 10 件全部に印の置き場を割り当てていることは確かめた
  （1.3 が 7 件・3.1 が 1 件・3.2 が 2 件）。ほかの `[warn]` は既存の台本の印で CH28 と無関係
- `python3 scripts/review_triage.py . ch28-bundle-vcruntime140-1` → `triage: FAIL (2 件)`:
  `deep.md R2: escalated なのに deep.md に R2 が無い`・`deep.md R10: …R10 が無い`。
  review/deep.md の処置は「record で deep.md の Q5 に R2 を記録する」「…Q4 に R10 を記録する」で、答えを受ける段に送られている（R12）
- `python3 scripts/spec_overlap.py candidates . ch28-bundle-vcruntime140-1` → `[]`（`check` も `{"ok": true, "candidates": 0}`）

---

## R1. 実際の直し（組んだ zip に vcruntime140_1.dll がある）を担保する Scenario とタスクの検証が、偽の zip だけで緑になる
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/tasks.md・specs/distribution/spec.md
- 根拠: spec.md:18-21（Scenario「組んだ Windows の配布物は、読み込む DLL が全部そろっている」は WHEN「配る形で組んだ…配布物に」）/
  tasks.md:45（印は `check_artifacts` の Windows の zip の所に置く）/ `check-artifacts.sh:464,583,777,811,849`（自己試験は `win_fixture` の偽の zip を `check_artifacts` に通すので、
  この印は偽の zip でも出る）/ tasks.md:54（3.2 の検証は自己試験の出力にこの印があるかを grep する → 偽の zip で満たされる）/
  tasks.md:61-63（4.2 は「PR の CI の `package-artifacts` が通ることで見る」と書くのに、検証は `check-dll-imports.sh --self-test` rc=0。CI も本物の zip も runner の `objdump` も見ない）/
  CH28.md の完了の判定 4（本物の zip に新しい検査を当てて通る・runner の objdump が PE を読める）を支える検証コマンドがどのタスクにも無い
- kind: technical
- 提案: 4.2 の検証を、PR の CI の `package-artifacts` の job の成功とログの印で見るコマンドにする（例: `gh run view <run> --job <package-artifacts の id> --log | grep -F '== Scenario: 組んだ Windows の配布物は、読み込む DLL が全部そろっている'`。PR の後にしか走らないことを書く）。3.2 の grep を、この Scenario の担保に数えない
- 処置: fixed tasks.md — 3.1 に「自己試験の偽の zip で同じ印が出ても担保に数えない」と書いた。本物の組んだ zip と runner の objdump は Task の手元の検証では見られない（Task agent は push せず、Windows でしか組めない）ので、CH26 の完了の判定 8 と同じく CH28.md の完了の判定 4（merge gate が求める PR の CI の package-artifacts の緑）に置いた。手元で答えられる部分は 4.2 を、本物の PostgreSQL 17.12-1 を組んだ zip に本番の一覧と例外の表を当てる検証に替えた

## R2. 既存の自己試験「宛先の無い更新係」が、新しい検査のあとは別の理由で落ちて緑のまま残る（壊してはいけないもの 2 が守られない）
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/tasks.md
- 根拠: `tools/release/check-artifacts.sh:605`（`cp "$work/stamp" "$bad_windows/ashiato-updater.exe"`。更新係を PE でない文字列のファイルに置き換える）・`:607`（落ちれば通る。落ちた理由を grep しない）/
  tasks.md:43（新しい検査は今の 2 つの名前の検査の位置、つまり更新係の宛先の検査より前に入る）/ spec.md:8・tasks.md:21（読み込みの表を読めない exe は落ちる）→
  この試しは「読み込みの表を読めない」で落ち、宛先の検査を消しても緑になる / tasks 3.2（tasks.md:46-50）は `win_fixture` を偽の PE にすることだけを書き、この置き換えに触れない /
  CH28.md の壊してはいけないもの 2「今の配布物の検査が落とすものは、引き続き落ちる」
- kind: technical
- 提案: 3.2 に「自己試験で exe を置き換える試しは、置き換えた exe も `fake-pe.py` で作り（`--text` で印の文字列を持たせる）、落ちた理由の文言を grep する」を足す。少なくとも `:605-607` の試しは `宛先` の文言で落ちたことを見る。`draft.sh` の偽物にも同じ確かめが要るかを書く
- 処置: fixed tasks.md — 3.1 に、壊した zip の試しで置き換える exe も fake-pe.py で作り、どれも落ちた理由の文言を grep することを書いた

## R3. 合格する側の規則（大文字と小文字・`api-ms-win-`・`pgsql/lib` → `pgsql/bin`）と、`pgsql/lib` の同じ置き場を見ないことに Scenario が無い
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/specs/distribution/spec.md
- 根拠: spec.md:5-6（Requirement の本文だけが「`api-ms-win-` で始まる名前」「`pgsql/bin` と `pgsql/lib` の exe と dll なら `pgsql/bin`」「大文字と小文字を区別せずに比べる」を言う）/
  Scenario「読む DLL が zip にあっても、読む側から見えない置き場なら落ちる」（spec.md:29-33）は根の exe だけを試す。`pgsql/lib` の dll が `pgsql/lib` にだけある DLL を読む形（実装が「自分と同じ置き場」も見てしまう誤り）を落とす Scenario は無い /
  tasks.md:25・29（「そのままの偽の zip は通る」「大文字と小文字の揺れで落ちないことも…確かめる」は印の無い確かめ）
- kind: technical
- 提案: Scenario を 2 つ足す。(a) 「`KERNEL32.dll`・`api-ms-win-crt-…`・`pgsql/lib` の dll が読む `postgres.exe` と `pgsql/bin` の DLL だけを読む偽の zip は通る」、
  (b) 「`pgsql/lib` の dll が `pgsql/lib` にだけある DLL を読むと落ちる」。tasks 1.3 の印つきの確かめに足す
- 処置: fixed specs/distribution/spec.md — Scenario「読み込む DLL が置き場か Windows の一覧にあれば、名前の大文字と小文字が揺れても通る」「pgsql/lib の dll が pgsql/lib にだけある DLL を読むと落ちる」を足し、tasks 1.3 に印の置き場を足した

## R4. 観測できる「落とす / 落とさない」が design と tasks にだけあり、spec に無い（archive で正典から落ちる）
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/design.md・specs/distribution/spec.md
- 根拠:
  - D5（仮）（design.md:63）は古くなった例外を「そのファイルが今は表の DLL を読まない、**または**表の DLL が置き場か一覧にある」で落とすが、spec.md:10 は後ろの条件だけ。前の条件（PostgreSQL を上げて拡張が言語の処理系を読まなくなった。D5 の費用が想定する場面そのもの）は spec に無い。「zip に無い場所の行は見ない」（design.md:64）も spec に無い
  - D9（design.md:104）「`objdump -i` に `pei-x86-64` が無ければ落ちる」と、Risks（design.md:121）・tasks 1.2（tasks.md:23）「`postgres.exe` から読み込みが 1 つも取れなければ落とす」は、design 自身が「黙って通ってしまう」と書く穴を塞ぐ規則なのに、Scenario も自己試験（tasks 1.3 の列挙に無い）も無い
  - D2（design.md:37）・tasks.md:21「それ以外は自分と同じ置き場」は spec.md:6 の定義に無い
  - spec.md:8「読み込みの表を読めない」が、読めるが読み込みを 1 つも持たない PE（資源だけの DLL）を含むかが書かれていない。0.1.1 の zip（`/mnt/c/dev/ashiato2-tsukau-build/out/ashiato-server-0.1.1-windows-x86_64.zip`）を展開し、116 個の exe・dll に `objdump -p` を当てると、全部 rc=0 で、`pgsql/bin/icudt67.dll` の 1 個だけが `DLL Name:` を 1 行も持たない（review/deep.md:108 の「115 個が import を持ち」と合う）。実装が「`DLL Name:` が 0 行 = 読めない」とすると本物の zip が落ちる
- kind: technical
- 提案: spec.md:10 に「拡張がもう表の DLL を読まない」を足し、Scenario を 1 つ足す（D5 は（仮）のままでよい）。D9 と `postgres.exe` の確かめは Requirement の 1 文と Scenario（自己試験で `objdump` を差し替える・読み込みの無い `postgres.exe`）にする。spec.md:6 に「それ以外は自分と同じ置き場」を足す。spec.md:8 に「読み込みを持たない PE は読めたものとして扱う」を書く
- 処置: fixed specs/distribution/spec.md — D5（仮）の両方の分岐と「zip に無い場所の行は見ない」、objdump が PE を読めない・postgres.exe の読み込みが 0、それ以外の置き場は同じ置き場、読み込みの表を持たない PE は通す（icudt67.dll）を Requirement の文にし、Scenario を 4 本足した。design D2・D6 の表も合わせた

## R5. Scenario「組んだ Windows の配布物は…」が主張を 3 つ束ね、許諾の突き合わせは片方の向きだけを試す
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/specs/distribution/spec.md
- 根拠: spec.md:21（THEN が「読み込みの検査は通り」「`pgsql/bin` に 3 つがある」「`files:` の行は同じ 3 つを挙げる」の 3 つ）/
  design.md:90（D7（仮）は「多い名前・足りない名前を示して落ちる」の 2 方向）・spec.md:64-68（Scenario は zip に多い向きだけ。`files:` にあって zip に無い名前の向きが無い）
- kind: technical
- 提案: 3 つを別の Scenario に割る（または THEN を「`pgsql/bin` に 3 つがある」1 つにし、ほかは既存の Scenario に任せる）。`files:` の行が zip に無い名前を挙げると落ちる Scenario を足す
- 処置: fixed specs/distribution/spec.md — Scenario「組んだ…」の THEN から許諾の行を外し、許諾の突き合わせを両方の向きの 2 本の Scenario にした

## R6. 例外の表を使う Scenario が、本番の表の中身（`perl540.dll`）に結びついている
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/specs/distribution/spec.md・tasks.md
- 根拠: spec.md:49・55（`pgsql/lib/plperl.dll` と `perl540.dll`）/ design.md:33（入口は `check-dll-imports.sh <zip>` と `--self-test` だけで、試験用の表を渡す口が無い）/ tasks.md:27-28（自己試験はこの組で試す → 本番の `dll-import-exceptions.txt` を読む）/
  design.md:67（D5 の費用: PostgreSQL を上げて拡張が言語の処理系を読まなくなったら行を消す）・docs/release.md への手順（tasks.md:59）は PostgreSQL を上げたら表を直すとしている。Perl の版が上がって表の行が `perl542.dll` などに替わると、spec の Scenario の文と自己試験が両方とも書き直しになる
- kind: technical
- 提案: 自己試験は試験用の表と一覧を渡せるようにし（引数か環境変数）、Scenario は本番の表に依らない名前（例: `pgsql/lib/unused_ext.dll` と `notbundled.dll`）にする。本番の表の形（3 列・注記）は別の確かめに置く
- 処置: fixed design.md D4 — 例外の表の置き場を ASHIATO_DLL_IMPORT_EXCEPTIONS で差し替えられるようにし、Scenario と自己試験は試験用の表（plfake.dll・fakelang.dll）で書いた

## R7. Windows の一覧から VC ランタイムを外す確かめが大文字を通す
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/tasks.md
- 根拠: tasks.md:28（「`^(vcruntime|msvcp|concrt)` の行が 0」）/ spec.md:6（名前は大文字と小文字を区別せずに比べる）/ design.md:41（一覧は「小文字の名前」と書くが、小文字であることを見る確かめは tasks に無い）。
  一覧に `VCRUNTIME140_1.dll` と書けば、自己試験は通り、検査は小文字にそろえて比べるので今回の欠けを通す
- kind: technical
- 提案: 1.3 の確かめを大文字と小文字を区別しない形にする（`grep -Eic` など）。あわせて一覧の行が小文字であることか、読むときに小文字にそろえることを確かめる
- 処置: fixed specs/distribution/spec.md — 一覧の VC ランタイムの名前の確かめを大文字と小文字を区別しない形にした（Requirement・Scenario・design D3・tasks 1.1）

## R8. tasks の 1.1・1.2・3.1 に検証が無く、3.2 は重い自己試験を quiet-run の外でもう一度走らせる
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/tasks.md
- 根拠: tasks.md:18-19（1.1）・20-23（1.2）・43-45（3.1）に `検証:` の行が無い（`fake-pe.py` の引数不足で rc=2、一覧と表の行数など、1.1 には単独で見られる終了条件がある）/
  3.1 は検査を差し替え、偽の zip を PE にするのは 3.2 なので、3.1 を終えた時点では `check-artifacts.sh --self-test` と `draft.sh --self-test` が両方落ちる（3.1 を単独で閉じる検証が書けない形）/
  tasks.md:54（`bash -c 'out=$(tools/release/check-artifacts.sh --self-test 2>&1); …'`。tasks.md:14 自身が「Linux のサーバと APK を組むので数分かかる」と書く自己試験を、`scripts/quiet-run`（tasks.md:51）の後にもう一度、rc を見ずに走らせる。AGENTS.md「数十秒以上かかるものは `scripts/quiet-run`」）
- kind: technical
- 提案: 1.1・1.2 に単独の検証を書く（1.2 は 1.3 と合わせるなら、1.1〜1.3 を 1 つの Task の検証にまとめると書く）。3.1 と 3.2 は 1 つのタスクにまとめるか、3.1 の終わりを「3.2 と一緒に検証する」と書く。3.2 の印の grep は quiet-run のログ（`.superpowers/sdd/logs/…-artifacts-self-test.log`）に当てる
- 処置: fixed tasks.md — 1.1・1.2 に単独の検証を書き、3.1 と 3.2 を 1 つにまとめ、印の grep は quiet-run の中の 1 回の実行の出力に当て、rc も見る形にした

## R9. `build.sh --self-test-vc-runtime` を走らせる CI の job が無く、`pgsql.lock` の注記の直しは何もしなくても検証が通る
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/tasks.md・design.md
- 根拠: tasks.md:37-38（新しい `build.sh --self-test-vc-runtime`）/ `.github/workflows/ci.yml:562-563`（`build.sh` の自己試験は CI では走らせず、`check-artifacts.sh --self-test` だけ）/ tasks.md:8（workflow は変えない）→ この自己試験は Task 2.1 で一度走るだけ。CH28.md の完了の判定 2 はこれに依る /
  tasks.md:39（`pgsql.lock` の差分に注記以外の行が無いことだけを見る。注記を直さなくても rc=0）。D8（design.md:99）の直しと `build.sh` の注釈の直しを見る確かめが無い
- kind: technical
- 提案: `check-artifacts.sh --self-test` の始めで `build.sh --self-test-vc-runtime` も呼ぶ（`check-dll-imports.sh --self-test` と同じ形。tasks.md:49）。2.1 に「`pgsql.lock` に `VCRUNTIME140_1.dll is imported only by pgAdmin` の文が無い」と「`build.sh` に `vc_runtime_dlls` があり `files:` の行に文字の名前が無い」を grep で見る検証を足す
- 処置: fixed tasks.md 2.1 — check-artifacts.sh --self-test から build.sh --self-test-vc-runtime を呼ぶ（package-linux で走る）。pgsql.lock の検証に、直した注記の grep と古い注記が無いことを足した

## R10. spec は基準を「Windows 10 と 11」とするが、確かめの道は Windows 11 の Sandbox だけ
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/specs/distribution/spec.md・design.md
- 根拠: spec.md:15（「基準の Windows は、まっさらな Windows 10 と 11」）/ design.md:43（D3。一覧が 10 と 11 の System32 にあることは確かさ 2 で、Q3 の確認バッチで当たる）/
  design.md:110・tasks.md:71（確かめは Windows Sandbox だけ）/ CH28.md:20（その Sandbox は Windows 11）。Windows Sandbox が元の PC と同じ版の Windows で起きることは知識（repo の中に出所は無い）→ Windows 10 にあるかを確かめる道がどこにも無い
- kind: premise
- 提案: 基準を「まっさらな Windows 11」に絞り、Windows 10 は確かめていないと書く。10 を残すなら、10 で確かめる手段（確認バッチの別の項目など）を tasks に置く
- 処置: rejected: 本人に問う前提の誤りではない。基準（10 と 11）は openspec/changes/ch28-bundle-vcruntime140-1/review/deep.md:120 の聞かない既定で、一覧が外れても後から直せば戻り、失うものは無い。確かめの道が 11 の Sandbox だけで 10 は名前の知識のまま残ることは openspec/changes/ch28-bundle-vcruntime140-1/design.md:123 の節に書いた —— 基準は 10 と 11 のまま、実地で確かめる道は 11 の Sandbox だけで、10 は名前の知識のまま残ることを書いた（一覧は後から直せば戻る。R11 の聞かない既定を変えない）

## R11. 自己試験が「全 PR で走る」は言い過ぎ。`package-linux` はコードに触れた PR だけ
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/proposal.md・design.md
- 根拠: proposal.md:45・design.md:105（「全 PR で走らせる」）/ `.github/workflows/ci.yml:533-535`（`package-linux` は `if: needs.changes.outputs.code == 'true'`）。`chain`（ci.yml:845）は条件なしで走るので、`draft.sh --self-test` 経由の分は全 PR
- kind: technical
- 提案: 「コードに触れた PR の `package-linux` と、全 PR の `chain`（`draft.sh --self-test` 経由）」と書き直す。重大度は低い（検査の台本を変える PR はコードに数えられる）
- 処置: fixed design.md D9 — package-linux はコードに触れた PR で走り、全 PR で走るのは chain の draft.sh だけ、と直した

## R12. deep.md に R2・R10 の記録が無く、`review_triage.py` が落ちている
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep.md
- 根拠: `review_triage.py` → `[FAIL] deep.md R2: escalated なのに deep.md に R2 が無い`・`[FAIL] deep.md R10: …`/ review/deep.md:62・118（処置は「record で deep.md の Q5 / Q4 に記録する」）/ deep.md:20-28（Q4・Q5 に R の記載が無い）
- kind: technical
- 提案: 答えを受ける段（record）で、Q4 に R10、Q5 に R2 を書く。草稿のまま merge の関門に進むと落ちるので、record が書くことを確かめる
- 処置: fixed deep.md — Q4 に review/deep.md R10、Q5 に R2 の出所の行を足した（答え待ちの印には触れていない）

## R13. premises の 17.12-1 の行で、Windows の DLL の数と並べた名前が合わない
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/premises.md
- 根拠: premises.md:8（「Windows の 14 個」と書き、並べた名前は `ADVAPI32`・`bcrypt`・`CRYPT32`・`IPHLPAPI`・`KERNEL32`・`ole32`・`OLEAUT32`・`pdh`・`Secur32`・`SHELL32`・`USER32`・`WLDAP32`・`WS2_32` の 13 個）/
  review/deep.md:111・deep-questions.json の Q2 context（「pgsql の分は 13 個」）/ あわせて、読む側から見える置き場で分けた突き合わせは 0.1.1（17.6-1）でだけ行われ（review/deep.md:66）、17.12-1 の行（premises.md:8）は名前だけで突き合わせている（外れても CI の `package-artifacts` が落とすので影響は小さい）/ `pgsql.lock:19` の `dlls` は `libiconv-2.dll`・`libintl-9.dll` を含み、review/deep.md:108 は 0.1.1 でこの 2 つが `msvcrt.dll` を読むと書く。14 個目が `msvcrt` なら並べ漏れ
- kind: premise
- 提案: 数か名前のどちらかを実物に合わせる。D3 の一覧には `msvcrt.dll` が入っているので検査への影響は無い
- 処置: rejected: 前提の誤りではなく数え違いの字の誤り（openspec/changes/ch28-bundle-vcruntime140-1/premises.md:8 に並べた名前は 13 個で、D3 の一覧は 0.1.0 の実物の 17 個のとおり）。premises.md の「Windows の 14 個」を 13 個に直した。置き場で分けた突き合わせが 17.6-1 だけなのは、外れても CI（tasks 4.2）が落とすので残す

## R14. 文: design に「台本」があり、spec の「読み込みの表」は遅延読み込みを含むかが読めない
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/design.md・specs/distribution/spec.md
- 根拠: `python3 scripts/wording.py …/spec.md …/design.md` → `design.md:31: 「台本」→ スクリプト` /
  spec.md:5・16（「読み込みの表」。インポートテーブルの言い換え）と design.md:34（「遅延読み込みの表も、`objdump` が同じ形で出すものは同じに扱う」）。spec からは遅延読み込み（delay-load import）が検査の範囲かが決まらない
- kind: technical
- 提案: design.md:31 を「スクリプト」にする。spec の初出を「読み込みの表（インポートテーブル）」とし、遅延読み込みの表を含むか含まないかを 1 文で書く（`LoadLibrary` を外す spec.md:16 と並べる）。重大度は低い

---
- 処置: fixed design.md — design の「台本」をスクリプトにし、spec の読み込みの表に遅延読み込みの表を含むと書いた

## 観点ごとの記録

- 観点 1（deep の決定が正典に写っているか）: Q1〜Q5 の推奨を 1 件ずつ当てた。Q1（全部を見て例外の表）→ spec.md:5・9・Scenario 6・7、design D2・D4。
  Q2（一覧を持ち、無い名前は落とす）→ spec.md:5・7・11・Scenario 4・8、D3。Q3（待たずに進め、確認バッチ）→ D10・tasks 5.1・CH28.md の完了の判定 6（Scenario にしないのは D10 のとおり）。
  Q4（決め打ちの 3 つ）→ spec.md:12・Scenario 1、D1。Q5（偽物を試験の中で作る・本物を入れない）→ D6・tasks の Global Constraints・CH28.md の壊してはいけないもの 4・tasks 4.3 のパスの許可（`.dll` を許さない）。
  当初案を覆したもの・要件へ戻すもの・数値の決定は無い。推奨と食い違う Scenario は見つからなかった。D5（仮）と spec の食い違いは R4
- 観点 2: R3・R5・R6、spec にあって Scenario に無い文は R3・R4
- 観点 3: R4。spec の `tools/release/…` のパスは正典にも前例がある（`openspec/specs/distribution/spec.md:4036-4047`）ので挙げない。
  proposal の Capabilities（`distribution`）・`specs/distribution/`・CH28.md の `capability: [distribution]` は一致する
- 観点 4: R1・R2・R8・R9。依存の順（1 → 2 → 3 → 4）は、3 が 1 の `fake-pe.py`・`check-dll-imports.sh` を使う形で正しい。人間の確認待ち（5.1）はそう書かれている
- 観点 5（change）: `docs/changes/CH28.md` の完了の判定は空でなく、deep の推奨・specs と合う（判定 4 を支える検証の欠けは R1、判定 2 は R9）。
  壊してはいけないもの 1・3・4 は tasks 2.1 の lock の差分と 4.3 のパスの許可が見る。2 は既存の自己試験が担うが R2 の穴がある。
  依頼（逐語）を越える分（古くなった例外 D5・許諾の突き合わせ D7）は（仮）で design と provisional.jsonl にある。欠けているものは無い
- 観点 6: 該当なし（`spec --draft`。答えはまだ無い）
- 観点 8: R14

## 観点 7: 走っている change との前提関係

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

参考（Requirement の重なりではなく、ファイルの重なり）: ST30 は `check-artifacts.sh` の `win_fixture` に空の exe を 4 つ足し、`pgsql.lock` の `executables` とその上の注記を書き換える（`git diff origin/main...origin/feat/st30-daily-weekly-backup`）。
ST30 の delta は正典の「サーバの Windows の配布物は…」を書き換え、CH28 は別の Requirement を足すだけで、互いの振る舞いを当てにしていない。後から merge する側が合わせる形（design D11・`docs/handoff/ST30.md`）で足り、どちらの順でも先に入った側を壊したときは CI の自己試験が落ちる。
CH21 は確認バッチの確かめにだけ関わり（D10。CH21 が後でも本人が入れる道がある）、`feat/ch21-trial-use-before-verify` の `tools/tsukau` は `check-artifacts.sh` も `objdump` も呼ばない。CH27 は重ならない。
