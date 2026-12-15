# CH28 深掘りの問いの独立検査（deep-review）

対象: `openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json`（Q1〜Q4。全部 `open`・推奨つき）・`premises.md`。
手順 1〜8 は一覧を見る前にやり直し、その後で突き合わせた。実物の確かめは、0.1.0 の zip（`/mnt/c/dev/ashiato-dist/0.1.0-de49710d1/`）と
0.1.1 の zip（`/mnt/c/dev/ashiato2-tsukau-build/out/ashiato-server-0.1.1-windows-x86_64.zip`。CH21 の `build-pc.sh` が組んだもの）を
使い捨ての置き場に展開し、`objdump -p`（GNU Binutils for Ubuntu 2.46）で全部の exe・dll の `DLL Name:` を集めて行った。指摘は R1〜R11。

## 手順ごとの記録

- 手順 1（要件どうしの衝突）: change なので `satisfies: []`。関係する正典は distribution の Requirement「サーバのインストールは…」
  （`openspec/specs/distribution/spec.md:1173`。「Docker Desktop・WSL・ほかの実行環境を求めない」）と、
  CH26 の Scenario「lock の DLL の一覧は、zip の実行ファイルから辿れる同梱の DLL と一致する」（同 `:4049-4052`。「Windows と VC の実行時の DLL は数えない」）。
  衝突はしない（片方は組んだ zip、片方は EDB の zip を見る）。ただし後者は VC の DLL を意図して外しており、今回の欠けを構造的に見逃す形だった → R4（範囲）。
  VC の DLL を同梱すること・その検査は正典のどの Scenario にも無い → R5
- 手順 2（扉の幅）: change に扉は無い。「ほかの実行環境を求めない」は VC ランタイムを含むと読むほかなく、幅は無い。
  ただし「まっさらな Windows」がどの版か（10 を含むか）は要件にも spec にも無い → R11
- 手順 3（新たに立つ一方通行）: zip に `vcruntime140_1.dll` を足して配る（`exported`）は、ST55 D33（仮）と同じ置き場・同じ条件の再頒布で、新しい扉ではない。
  zip から言語の拡張を外す（Q1 の案 2）は戻せる。公開済みの版は無い（R6）。
  新しく立つのは、試験の偽物のために本物の Microsoft / EDB の DLL を公開の repo に入れる道（`exported`。履歴から消せない）→ R2
- 手順 4（日常）: zip の大きさの差は無視できる（DLL 1 つ）。人の手間は Q3 の案 1（本人が Sandbox に入れる）と、
  Q2 の一覧の手直し（PostgreSQL を上げたとき）。ほかに、runner の Visual Studio が上がって `msvcp140.dll` の読み込みが変わると、
  関係の無い PR の CI が落ちて手で直す手間が出る → R10
- 手順 5（既存コードと要件の突き合わせ）:
  `tools/release/build.sh:164` が写すのは `vcruntime140.dll`・`msvcp140.dll` の 2 つだけで、写した `msvcp140.dll` が `VCRUNTIME140_1.dll` を読む（0.1.1 の zip で `pgsql/bin/msvcp140.dll	VCRUNTIME140_1.dll` を確かめた）。
  `tools/release/check-artifacts.sh:216-219` は名前 2 つを見るだけ。
  `tools/release/pgsql.lock:14-18` の注記「VCRUNTIME140_1.dll is imported only by pgAdmin/StackBuilder files … so build.sh bundles vcruntime140.dll and msvcp140.dll only」は、
  EDB の DLL だけを見た結論で、build.sh が Visual Studio の再頒布の置き場から写す `msvcp140.dll` を見ていない（誤り）→ R4。
  試験の偽物（`check-artifacts.sh:443-452`・`draft.sh:118-126,222-229`）は exe・dll が PE でない → R1
- 手順 6（過去の取りこぼし）: `python3 scripts/upstream_misses.py report` の観点を当てた。
  「OS のサービス・コマンドを情報源にする決定は既定の振る舞いを実機で確かめる」→ Q2 の Windows の DLL の一覧（確かさ 2）。Q2 の案 2 が扱っている。
  「構造の検査を新しく作るなら、どの CI の job が毎回走らせるか」→ 実物の zip は `package-artifacts`、自己試験は `package-linux` と `chain`（`draft.sh --self-test`）で走る。偽物とぶつかる → R1。
  「検証コマンドが成立しない（11 件）」の族 → 完了の判定「vcruntime140_1.dll を抜いた zip で落ちる」を Linux の CI で成り立たせる道具が無い → R1・R2。
  「実物の形式・環境が未確認」→ premises の数字は 17.6-1 の zip で、この change が組むのは 17.12-1 → R9。
  「CI 前には実地結果を完了証跡にできない」→ Q3。CH21 の席との関係 → R7。
  「キャッシュや前の成果物を使い回す」→ `windows-build-key.sh` の鍵は `tools/release/build.sh` と runner の ImageVersion を含むので、変えた build.sh は使い回されない。該当なし
- 手順 7（族の網羅）: Q1・Q3 は「読み込む DLL が無い」の族を問う。兄弟は、(a) import table の欠け（Q1）、(b) `LoadLibrary` で名前で読む DLL（Q3）、
  (c) 読む側から見える置き場に無い（名前は zip にあるが別のフォルダ）→ R3、(d) 遅延読み込み（delay import。0.1.1 には 1 つも無いことを確かめた）、
  (e) exe が別の exe を起こす（`initdb`→`postgres`、ST30 の `pg_verifybackup`→`pg_waldump`。名前の検査が既に見る）、
  (f) 何を「Windows」とみなすか（Q2）、その Windows の版（10 を含むか）→ R11。(c) と版が一覧に無い
- 手順 8（前提の確かさ）: 確かさ 4 未満は 3 行（Windows の DLL の一覧 2・runner の objdump 3・`LoadLibrary` 1）。
  どれも `loss` のある決定には載っていない。確かさ 5 の行のうち、Q1・Q2 の数字（拡張 10 個・名前 17 個）は 0.1.0 の zip（PostgreSQL 17.6-1）で測ったもので、
  この change が組む zip（17.12-1）では測っていない → R9。「公開済み」は実物と合わない → R6。CH21 の仕組みの有無の行は main の木についてだけ正しい → R7

A（失う側がある問い）に当たるものは、R2 の 1 つだけ見つけた。失わない側（本物の DLL を入れずに作る PE の偽物、または組んだ実物の zip で確かめる）は
高くつかず範囲の中にあるので、A でなく推奨つきの B か design の制約でよい。Q1〜Q4 の `open` の分類は妥当（どの案も後から組み立てと検査を直せば戻る）。

---

## R1. 新しい読み込みの検査は、自己試験と draft.sh の偽の zip（中身が PE でない exe・空の dll）で必ず落ちる。偽物をどうするかの問いが無い
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: `tools/release/check-artifacts.sh:443-452`（`win_fixture` は組み立ての印の文字列を exe に写し、`: >"$stage/pgsql/bin/vcruntime140.dll"` で空の dll を置く。`:464,583,777,811,849` の 5 か所で使い、`:589-655` の壊した zip もこれを展開して作る）/ `tools/release/draft.sh:118-126` と `:222-229`（同じ形の偽物を作り、`:32`・`:76` の経路で `check-artifacts.sh` を通す）/ `check_windows_contents` は `check_artifacts`（`:333`）から全部の置き場に当たる / 手元で `objdump -p` を空のファイルと文字列だけのファイルに当てると、どちらも rc=1（`file format not recognized`）/ `.github/workflows/ci.yml:563`（`package-linux` が `check-artifacts.sh --self-test`）・`:895`（`chain` が `draft.sh --self-test`。全 PR）/ 走っている ST30 は `win_fixture` に空の `pg_basebackup.exe` など 4 つを足す（`git diff main...feat/st30-daily-weekly-backup -- tools/release/check-artifacts.sh`）
- kind: technical
- 提案: B の問いを足す（または design の D に必ず置く）:「偽物の exe・dll をどう用意するか」。案は (a) 試験の中で import table を持つ最小の PE を作る（依存なしの小さなスクリプト）、(b) 読み込みの検査を別の関数にして実物の zip（`package-artifacts`・release・nightly・number・draft の本物の経路）でだけ当て、自己試験は (a) の PE で検査そのものを試す、(c) PE でないファイルを飛ばす。(c) は実物の zip に読めないファイルが入っても黙って通るので、推奨は「読めない exe・dll は落とす」を前提に (a) か (a)+(b)。ST30 の 4 つの空の exe と、後から merge する側が偽物を合わせることを context に書く
- 処置: fixed deep-questions.json — Q5（偽物の用意を B で問う。推奨は試験の中で読み込みの表を持つ小さな偽物を作る。どの案でも読めない exe・dll は落とす。ST30 の 4 つの空の exe は points に書いた）

## R2. 「今回の欠けで落ちる」自己試験のために、本物の msvcp140.dll などを公開の repo に入れる道が閉じられていない
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: CH28.md:17（「欠けたら落ちる自己試験を置く（今回の欠けで落ちることを確かめる）」）/ 自己試験が走る `package-linux`・`chain` は Linux で、本物の `msvcp140.dll` は Windows の Visual Studio の置き場にしか無い（`build.sh:158-163`）/ `gh repo view --json visibility` → `PUBLIC` / `git ls-files | grep -iE '\.(dll|exe)$'` は 0 件（いまは repo にバイナリを持っていない）/ `build.sh:149` の再頒布の条件は「app-local deployment」で、試験の素材として repo に置くことは含まない
- kind: irreversible
- loss: exported
- 提案: R1 の問いの案に「本物の Microsoft / EDB の DLL を repo に入れる」を挙げ、`irreversible`（公開の repo の履歴に残り、消すには履歴を書き直す）と書いて推奨から外す。失わない側（R1 の (a)、または組んだ実物の zip から `vcruntime140_1.dll` を抜いて `package-artifacts` で落ちることを見る）は安く範囲の中なので、問いにせず design の制約（「本物の DLL を repo に入れない」）に置いてもよい
- 処置: escalated Q5 — 本物の DLL を repo に入れる案を Q5 の案 3 として irreversible・harm つきで本人に見せ、推奨は失わない側（試験の中で作る偽物）にした。record で deep.md の Q5 に R2 を記録する

## R3. 「読み込む DLL が zip にある」を名前だけで見るか、読む側から見える置き場で見るかが決まっていない。名前だけなら、根の exe が VCRUNTIME140.dll を読んでも通る
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: 0.1.1 の zip で、`ashiato-*.exe` は zip の根、VC の DLL は `pgsql/bin` にだけある / `check-artifacts.sh:245-251`（根の 3 つが VC の DLL を読むと落とす `strings` の検査。review N1。根に VC の DLL は無いので、名前だけで「zip にある」と見る検査ではこの欠けを捕まえられない）/ `.cargo/config.toml:1-6`（crt-static で根の exe は VC の DLL を読まない前提）/ `pgsql/lib` の拡張は postgres.exe の置き場（`pgsql/bin`）から依存を探される（例: `pgsql/lib/plpgsql.dll` は `libintl-9.dll` を読み、それは `pgsql/bin` にだけある。0.1.1 で確かめた）/ 0.1.1 では、置き場を分けて見ても新しい欠けは出なかった（lib にだけある DLL を読むものは 0 件、根の exe が読むのは Windows の DLL だけ）
- kind: technical
- 提案: Q1 の context か新しい B の問いで決める:「読む側から見える置き場で探す（根の exe は根、`pgsql/bin` と `pgsql/lib` は `pgsql/bin`）」を推奨にする。名前だけで見る形にするなら、`:245-251` の根の exe の検査を残すことを明記する（依頼の「名前を 2 つ並べる形でなく」で一緒に消されやすい）
- 処置: fixed deep-questions.json — Q1 context（どの案でも読む側から見える置き場で探す・根の exe の今の検査を残す、を聞かない既定として書いた。spec の段で design の D に置く）

## R4. 範囲の問い（Q4）が、ついでに直すもの（pgsql.lock の誤った注記・build.sh の注釈・CH26 の Scenario の「VC は数えない」）を決めていない
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: `tools/release/pgsql.lock:14-18`（「VCRUNTIME140_1.dll is imported only by pgAdmin/StackBuilder files … so build.sh bundles vcruntime140.dll and msvcp140.dll only」。premises.md の 1 行目（確かさ 5）と 0.1.1 の `pgsql/bin/msvcp140.dll → VCRUNTIME140_1.dll` で誤り）/ `tools/release/build.sh:152-154`（「ICU は MSVCP140.dll も」までで止まる注釈）/ `openspec/specs/distribution/spec.md:4051`（「Windows と VC の実行時の DLL は数えない」）と、その Scenario の確かめが `openspec/changes/archive/2026-11-30-ch26-nightly-vulns-cleanup/check-ch26.sh:135` の `VC = re.compile(...)` で VC を辿らない形 / lane.json の paths には `tools/release/pgsql.lock` が入っている / 走っている ST30 も `pgsql.lock` の `executables`（`:11`）とその上の注記を書き換える（`git diff main...feat/st30-daily-weekly-backup -- tools/release/pgsql.lock`）
- kind: technical
- 提案: 問いにはせず、design で「この change で直す」を決めてよい（失うものは無い）。直す範囲として、lock の注記（VC の DLL の出所は EDB でなく Visual Studio の置き場で、その `msvcp140.dll` が `VCRUNTIME140_1.dll` を読む）、build.sh の注釈を挙げる。CH26 の Scenario の「VC は数えない」は、新しい検査が組んだ zip で VC も含めて見るなら直さなくてよいと design に書く。ST30 と同じ数行を触るので、後から merge する側が合わせることを書く
- 処置: fixed deep-questions.json — Q4 の context に、どの案でも pgsql.lock と build.sh の誤った注記を直すこと・ST30 と同じ数行は後から merge する側が合わせることを聞かない既定として書いた。CH26 の Scenario の「VC は数えない」は、新しい検査が組んだ zip で VC も見るので直さない（spec の段の design に置く）

## R5. VC の DLL を同梱すること・新しい読み込みの検査が、正典のどの Scenario にも無い。CH28 の capability は空
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: `grep -n "VC\|vcruntime\|実行時の DLL" openspec/specs/distribution/spec.md` → `:4051`（CH26 の「数えない」）だけ / `check-artifacts.sh:215-219` の VC の検査は Scenario「Windows の配布物にインストーラと PostgreSQL が入り、管理画面は入らない」（spec `:1808-1811`）の印の下にあるが、その THEN に VC の DLL は無い（ST55 D33（仮）だけが根拠）/ `docs/changes/CH28.md:4-6`（`capability: []`）/ lane-verdict.json（「正典の Scenario『配る zip からのインストールで…』に当たる」）
- kind: technical
- 提案: 問いは要らない。spec の段への申し送りとして、`capability: [distribution]` にし、「zip の exe・dll が読む DLL は、Windows の DLL か、読む側から見える置き場の zip の中にある」と「VC の DLL を抜いた zip は検査で落ちる」の Scenario を足すことを deep.md に残す（印が無いと `check_scenarios.py` が新しい検査を守らない）
- 処置: fixed deep-questions.json — Q1 の context に、正典 distribution へ Scenario を 2 つ足すことを書いた（spec の段で capability を distribution にする）

## R6. Q4 の前提「公開済みの 0.1.0・0.1.1」が実物と合わない。GitHub に Release も版のタグも無いので、この問いは要らない
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: `gh api repos/rai-256/ashiato/releases --jq length` → `0` / `gh api repos/rai-256/ashiato/tags` → `st50-pre-rebase` だけ（`v0.1.0`・`v0.1.1` は無い）/ `/mnt/c/dev/ashiato-dist/0.1.0-de49710d1/HANDOFF-claude.md`（「main の commit de49710d1 を CI が組んだ版 0.1.0」を本人の PC に入れる依頼。公開でなく CI の成果物）/ 0.1.1 の zip は CH21 の `build-pc.sh` の置き場（`/mnt/c/dev/ashiato2-tsukau-build/out/`）にある手元の組み立て / Q4 の points「公開中の zip」・context「公開済みの zip は変えない（…取得済みのものと食い違う）」・premises.md の 3 行目「配った 0.1.0」
- kind: premise
- 提案: Q4 を外す（不要）。入っているのは VC ランタイムのある本人の PC だけで、配り直す相手がいない。残すなら「公開済み」を「本人の PC に入れた 0.1.0（CI の成果物）と、CH21 の試しで組んだ 0.1.1」に直し、案 2 を「最初の公開をこの change に含めるか」と言い直す（その場合は docs/release.md §6 の本人の手順の外の話になる）
- 処置: fixed deep-questions.json — Q4「配った版の扱い」を外した。premises.md の 3 行目も「本人の PC に入れた 0.1.0・Release は 0 件」に直した

## R7. Q3 の案 2 の代償「CH21 が終わるまで実装が始まらない」は誤り。CH21 が merge されていれば、CH28 の入る確認バッチで CH21 の席が自動で Sandbox に入れる。この道が案に無い
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: `git show feat/ch21-trial-use-before-verify:tools/tsukau/env-hook.sh` の `:8`・`:983`（`real-check-pc` は CH21 の feat に 2026-12-02 の commit b98464dae で既にある。今回の欠けもこれで見つけた。0.1.1 の zip が `build-pc.sh` の置き場にある）/ `openspec/changes/ch21-trial-use-before-verify/design.md:49`（`tools/release/` を変えたものは PC の相手に入れる。配る zip の中身が変わるから）・proposal の「PC の相手: まっさらな Windows Sandbox … 配る形のサーバの zip を入れ」/ CH28.md の front matter は `requires: []`（待つ形にするなら requires で着手を止めることになるが、確かめだけを後ろに置くなら着手は止めない）/ `docs/testing.md:81-91`・`:198-205`（人間の確認に置けるのは機械が再現できない物理だけ。手順書は正しさのテストではない）
- kind: premise
- 提案: Q3 の points の「real-check-pc はまだこの repo に無い」を「main には無いが CH21 の作業ブランチにあり、今回の欠けもそれで見つけた」に直す。案 2 の代償を「CH21 が CH28 より先に merge されないと、確認バッチで席が回らない（着手は止めない）」に直し、「待たずに進め、確認バッチで CH21 の席が回ればそれで代え、回らなければ本人が Sandbox に入れる」を案に足す。推奨の案 1 は、docs/testing.md の「人間の確認は機械が再現できないものだけ」に対して、Sandbox は CH21 で機械が再現できることを context に書く
- 処置: fixed deep-questions.json — Q3（points を「CH21 の作業ブランチにある」に直し、案を「待たずに進め、確認バッチで CH21 の仕組みが回ればそれで確かめる」（推奨）・requires にする・機械だけ、に組み直した。docs/testing.md との関係を context に書いた。premises.md の最後の行も直した）

## R8. Q1 の案 3（exe から辿れる分だけ見る）の代償が足りない。ashiato が毎日使う `pgsql/lib/plpgsql.dll` が exe から辿れず、検査から外れる
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: `grep -rli plpgsql migrations/ | wc -l` → 27（移行の関数・トリガーが `LANGUAGE plpgsql`。PostgreSQL はこれを `pgsql/lib/plpgsql.dll` から名前で読み込む）/ 0.1.1 の zip で `pgsql/lib/plpgsql.dll` は `postgres.exe`・`libintl-9.dll`・`VCRUNTIME140.dll` と api-ms-win-crt を読む（今回と同じ VC の DLL の族）/ どの exe の import table にも `plpgsql.dll` は無い / initdb も `CREATE EXTENSION plpgsql` で読み込む（知識。実物で見ていない）/ Q1 の points「拡張の dll は起動時には読み込まれず、使うときに…読み込む」・案 3 の代償「拡張が新しく足りない DLL を読むようになっても気づけない」
- kind: premise
- 提案: 案 3 の代償を「ashiato の移行とトリガーが毎日使う `plpgsql.dll`（と initdb が読み込む lib の DLL）の依存も見ない。それらが VC の DLL を新しく読むようになっても通る」に直す。points の 3 つ目に「使っていない 10 個のほかに、ashiato が使う lib の DLL（plpgsql）がある」を足す
- 処置: fixed deep-questions.json — Q1（案 3 の代償に plpgsql.dll を見ないことを書き、points に plpgsql は zip の中で足りていることを足した）

## R9. premises の数字（拡張 10 個・Windows の DLL 17 個・全部で 116 個）は PostgreSQL 17.6-1 の zip で測ったもので、この change が組む 17.12-1 の zip では測っていない
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/premises.md
- 根拠: 0.1.0・0.1.1 の zip の `THIRD-PARTY-NOTICES.txt` は `version: 17.6-1` / `tools/release/pgsql.lock:2`（`version=17.12-1`。CH26 の 624fd76c8、2026-11-25）/ `git show de49710d1:tools/release/pgsql.lock` の `dlls` は `libwinpthread-1.dll` を含み、いまの `:19` は含まず `zlib1.dll` を含む（`msvcrt.dll` を読むのは 0.1.1 では `libiconv-2`・`libintl-9`・`libwinpthread-1`）/ CH28.md:16 の「0.1.1。main と同じ組み立て」も PostgreSQL の版では合わない / 0.1.1 で数え直した結果は premises と同じ（115 個が import を持ち、無い名前は拡張の 4 つと VC 1 つと Windows の 17 個）
- kind: premise
- 提案: premises の 3〜5 行目に「17.6-1 の zip で測った」と書き、17.12-1 の zip（`tools/release/pgsql.sh fetch` で落とせる。CH26 の review/code.md:40 は同じ zip で VC の DLL だけを引き直している）で拡張の名前（perl・python・tcl の版）と Windows の DLL の名前を測り直す行を足す。Q1 の例外の表と Q2 の一覧の中身はこの測り直しに依る、と Q1・Q2 の context に書く
- 処置: fixed premises.md — 17.12-1 を `tools/release/pgsql.sh fetch`・`slim` で落として測り直した行を足した（拡張の 10 個と VCRUNTIME140_1 の欠けは同じ、pgsql の分の Windows の名前は 13 個）。Q1・Q2 の points と context も合わせた

## R10. 同梱する VC の DLL を決め打ちの名前で写すか、読み込みから決めるかの問いが無い。runner の Visual Studio が上がると、関係の無い PR の CI が新しい検査で落ちる
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: `tools/release/build.sh:160-166`（runner の Visual Studio の置き場のうち最新の `Microsoft.VC14*.CRT` から、決め打ちの名前を写す。版は lock で固定していない）/ `tools/release/windows-build-key.sh` の冒頭（鍵に ImageVersion を入れる。runner の像が変わると組み直す）/ premises.md の 2 行目（同じ置き場に `concrt140`・`msvcp140_1`・`_2` なども並ぶ）
- kind: daily
- 提案: B の問いを足す（または design の D に置く）:「VC の DLL をどう選ぶか」。案は (a) 決め打ちの 3 つ（依頼のとおり。新しい読み込みが出たら CI が落ち、人が build.sh を直す）、(b) 置き場の中から、zip の exe・dll が読む名前だけを写す、(c) 置き場の全部を写す。THIRD-PARTY-NOTICES の `files:` の行（`build.sh:147`）と、それが写した DLL と合っているかを検査が見るかも同じ問いで決める
- 処置: escalated Q4 — VC ランタイムの選び方を Q4（後から変えられる問い・推奨は依頼どおりの決め打ちの 3 つ）として本人に問う。record で deep.md の Q4 に R10 を記録する

## R11. Q2 の「Windows に入っている」がどの Windows の版を指すかが決まっていない（族の兄弟）
- 成果物: openspec/changes/ch28-bundle-vcruntime140-1/deep-questions.json
- 根拠: Q2 の context「まっさらな Windows 11 の System32」/ `grep -n "Windows 10\|Windows 11" docs/requirements.md openspec/specs/distribution/spec.md` は 0 件（対応する Windows の版は要件にも spec にも無い）/ 0.1.1 の zip の DLL は `api-ms-win-crt-*`（UCRT）を読む
- kind: technical
- 提案: Q2 の context に「一覧は Windows 10 と 11 のまっさらな System32 にあるものとする（要件に版の定めは無い）」のように基準の版を 1 行で書く。問いを足す必要は無い（後から一覧を直せば戻る）
- 処置: fixed deep-questions.json — Q2 context（基準を Windows 10 と 11 のまっさらな状態とした。聞かない既定）
