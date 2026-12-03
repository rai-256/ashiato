# CH28 仮で進めた決定の確かめ

## D5
- 判定: 確か
- 根拠: (1) 失わない: D5 が変えるのは検査の落とし方だけで、データ・配る中身・外に出すものには触れない。例外の表（`tools/release/dll-import-exceptions.txt`。design.md D4）は repo の文字の入力で、行を足し引きすれば戻る。例外は (場所, DLL) の組で効く（design.md D4）ので、zip に無い場所の行を見なくても、表に無いファイルの欠けを通すことはない。`uncaptured` / `discarded` / `exported` / `rewrite-all` のどれにも当たらない。(2) 費用: 中身は `check-dll-imports.sh`（新しく作る。tasks.md:21-23）の中の数行と、自己試験の 1 本（specs/distribution/spec.md:82）。触ってよいパスの中に収まり（tasks.md:7）、依頼の「壊してはいけないもの」（docs/changes/CH28.md 1〜4）にも触れない。docs/requirements.md は変えない（CH28 は `satisfies: []`）。代償は design.md D5 の「PostgreSQL を上げたときに一度落ちる」だけで、直し方は docs/release.md に書く（tasks.md:58）。(3) `follows` は無い。(4) `rests_on` は空だが、D5 は D2（読む側から見える置き場）・D3（Windows の一覧。Q2）・D4（例外の表。Q1）の上に立っている。Q1・Q2 は本人が推奨のまま答えていて（deep-answers-2.txt）、D2〜D4 は仮ではない。仮の決定に乗っているわけではないので、判定は変えない。ただし土台を辿れるように、台帳では `rests_on: [D4, Q1, D3, Q2]` とするのが正しい形。

## D7
- 判定: 確か
- 根拠: (1) 失わない: D7 は `check_windows_contents`（tools/release/check-artifacts.sh:207）に突き合わせを 1 つ足すだけ。`THIRD-PARTY-NOTICES.txt` の中身（外に出るもの）は D1 が決めていて、D7 は読むだけ。EDB の `pgsql/bin` に `vcruntime`・`msvcp`・`concrt` で始まる DLL は無い（tools/release/pgsql.lock の `dlls=` に無い。premises.md 4 行目でも、手で足すまで zip に無かった）。だから突き合わせる相手は build.sh が写すものだけで、正しく組めば落ちない。外すときは検査を消すだけで済む。(2) 費用: check-artifacts.sh に十数行と自己試験の 2 本（specs/distribution/spec.md:95-105）。draft.sh の偽の zip 2 か所（tools/release/draft.sh:128・235）は今、`files:` の行の無い見出しだけを書いている。D7 を入れると、ここにも 3 つの名前の `files:` の行が要る。tasks.md:50 の「`win_fixture` とそろえる」がこれを含むとまでは書いていないが、`draft.sh --self-test` が検証コマンドにある（tasks.md:53）ので、書き忘れれば落ちて気づく。範囲と要件の本文は越えない。(3) `follows` は無い。(4) `rests_on` は空だが、D7 は D1（名前の並びを 1 つにして許諾の行も同じ並びから書く。Q4）の上に立っている。Q4 は本人が推奨のまま答えていて（deep-answers-2.txt）、D1 は仮ではない。判定は変えない。台帳では `rests_on: [D1, Q4]` とするのが正しい形。
