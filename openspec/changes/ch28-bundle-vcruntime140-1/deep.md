# 深掘り（第 1 回）

> 推奨の答えで先に仕様と GO 資料を書いた（2026-10-20 の流れ）。第 1 回の答え（`deep-answers-2.txt`、2026-12-02）で本人の答えに書き換えた。
> Q1〜Q5 は本人が触らなかった（推奨のまま）。補足は無い。仕様への合意（QA）は「合意する」（`agreement.json`）。

### Q1. 検査が見る範囲

- 問い: 新しい検査は zip のどの exe・dll を見るか
- 答え: (推奨のまま: 全部を見て、使わない拡張は例外の表に載せる)

### Q2. Windows に入っている DLL の決め方

- 問い: どの DLL を「Windows に入っている」とみなすか
- 答え: (推奨のまま: 名前の一覧を repo に持ち、一覧に無い名前は落とす)

### Q3. まっさらな Windows での確かめ

- 問い: 本物のまっさらな Windows に入れる確かめを完了の判定に入れるか
- 答え: (推奨のまま: 待たずに進め、確認バッチで CH21 の仕組みが回ればそれで確かめる)

### Q4. 同梱する VC ランタイムの選び方

- 問い: 同梱する VC ランタイムの DLL をどう選ぶか
- 答え: (推奨のまま: 決め打ちの 3 つ（vcruntime140・vcruntime140_1・msvcp140）を写す)
- 出所: review/deep.md R10（runner の Visual Studio が上がると関係の無い PR の CI が落ちる。日常の手間を本人に問う）

### Q5. 自己試験の偽物

- 問い: 検査の自己試験に使う偽の exe・dll をどう用意するか
- 答え: (推奨のまま: 読み込みの表だけを持つ小さな偽物を、試験の中で作る)
- 出所: review/deep.md R2（本物の Microsoft・EDB の DLL を公開の repo に入れる案は、履歴から消せない。案 3 として本人に見せた）

## 下流の第 3 回（Task 4.2 から。`deep-questions-r3.json`・`docs/briefs/CH28-deep-r3.html`）

### Q6. pgxs の試験用 exe の欠け

- 問い: 同梱の `lib/pgxs/src/test/` にある試験用 exe 3 つ（`isolationtester.exe`・`pg_isolation_regress.exe`・`pg_regress.exe`）が `VCRUNTIME140.dll`・`libintl-9.dll`・`libpq.dll` を読む側から見えない置き場で読む（9 件）のを、どう扱うか（例外の表に 9 行足す（推奨）／`slim` で落とす／検査の規則を変える）
- 答え: 例外の表に 9 行足す（推奨の案）。2026-12-03 に本人が決めたと commit 9aa4f4a83・design.md D4 が記す。**本人の答えの逐語の記録は、どのファイルにも無い**（`deep-answers-3.txt` なし）。この行は commit と design の記述から写したもので、逐語ではない。本人の決定を受けた席の記録（ledger `.superpowers/sdd/ch28-task-4/progress.md` の `Ruling:`）は次のとおり: 「4.2 の 9 件は例外の表に 9 行足す（推奨の (a)）。理由は『PostgreSQL の拡張を作るときの試験の道具。ashiato は走らせない』。slim で落とす (b)・検査を緩める (c) は採らない」。これも要約で、本人の発言の逐語ではない。final review で本人の答えを確かめる
- 出所: Task 4.2 の本物の PostgreSQL 17.12-1 での FAIL（`evidence.jsonl` の fp=7f225fc25a）

## settle の第 4 回（review/code.md R7 から。`deep-questions-r4.json`・`docs/briefs/CH28-deep-r4.html`）

### Q7. Q6 の答えの確かめ（例外の表の pgxs の 9 行）

- 問い: Q6（pgxs の試験用 exe 3 つの欠け）の答えを「例外の表に 9 行足す」として確かめてよいか。本人の答えの逐語の記録が無く、9 行と design D4 は席の要約（ledger の `Ruling:`・commit 9aa4f4a83）だけに乗っている
- kind: premise
- loss: 既決の前提（Q6 の答え）が本人の答えとして記録されていない。違っていれば、9 行が本物の欠けを通す（`pgsql/lib/pgxs/src/test/` の 3 つの exe が見えない置き場の DLL を読むのを通す）
- 答え: (未回答)
- 出所: review/code.md R7（code-verify）
