# impact-review — ch28-bundle-vcruntime140-1

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium

## R1 — ST30 は「予定」でなく実装が済んでおり、check_windows_contents の同じ場所も触っている（IMP-03 の unknowns が確かめられるのに未確認のまま）
- 対象: impact.findings[IMP-03].unknowns / .derived / impact.dependencies[D4]（E9）
- 種類: 根拠
- 指摘: IMP-03 の unknowns は「ST30 の実装がいま空の exe のままかは確かめていない」とし、E9 は申し送り（docs/handoff/ST30.md:35）の予定文だけを引く。`git diff main...origin/feat/st30-daily-weekly-backup -- tools/release/check-artifacts.sh` を見ると、ST30 は実装済みで、自己試験の win_fixture に `: >"$stage/pgsql/bin/pg_basebackup.exe"` など空の exe を 4 つ（`pg_waldump` を含む）足し、`for missing_tool in …` の試し（`nocrt` の zip を作り直す）も足している。確かめられる事実なので observed にでき、unknowns は要らない。加えて ST30 は `check_windows_contents` の `pgsql/bin/postgres.exe` と `vcruntime140.dll` の検査の間（CH28 が書き換える場所）に `for tool in pg_basebackup …` を足しており、PE の意味の落ち方だけでなく、後から merge する側には同じ行の textual な衝突も起きる。IMP-03 の text・harm.unknown はそれに触れていない。
- 直し方の案: IMP-03 を実物（ST30 の feat の diff）で observed に改め、衝突が texual と意味の両方で起きること、ST30 の 4 つ目の exe（pg_waldump）と `nocrt` の試しも fake-pe.py に替える対象であることを text に書く。
- 処置: fixed: IMP-03 を observed にし、ST30 の作業ブランチの空の exe 4 つ・check_windows_contents の同じ場所の衝突・nocrt と 4 つの exe を外す試しを text に書いた。unknowns を空にし、根拠に E14 を足した

## R2 — Linux の objdump が runner で PE を読めることへの依存が、依存にも IMP にも無い
- 対象: impact.dependencies（欠け）／impact.rules[R5]／impact.coverage.not_examined
- 種類: 依存の見落とし
- 指摘: 新しい検査は `objdump -i` に `pei-x86-64` が無ければ全部落とす（R5。tasks.md:21）。check-artifacts.sh を走らせる場所は PR の `package-artifacts`（ci.yml:820、ubuntu-24.04）、release.yml の publish（ubuntu-24.04）、夜の版（nightly.yml）、ci.yml:563 の package-linux（自己試験）、ci.yml:895 の draft.sh 自己試験の計 5 か所以上で、どれも「runner の objdump が PE を読める」に依る。premises.md の確かさは 3（「CI の runner で同じかは確かめていない」）で、go.json の `not_examined` にも `dependencies` にも出てこない。外れれば関係の無い PR・夜の版・リリース全部が落ちる（IMP-01 と同じ帰結で、起こる前提はこちらの方が単純）。
- 直し方の案: `dependencies` に「runner の objdump が pei-x86-64 を持つ」（holds: unknown、verify は PR の CI の最初の run）を足し、IMP-01 の deps に結ぶか別の IMP にする。
- 処置: fixed: dependencies に D8（runner の objdump が pei-x86-64 を持つ。holds: unknown・verify は PR の CI の最初の run）を足して IMP-01 に結び、IMP-01 の text・derived・unknowns と coverage.not_examined に書いた

## R3 — W1 の「名前の一覧を人が直さなくても欠けが出る」が、同じ資料の bundle.2・IMP-01 と食い違う言い切りになっている
- 対象: go.json walkthroughs[W1].why
- 種類: 言い切り
- 指摘: W1 は「新しい検査は読み込みの表から辿るので、名前の一覧を人が直さなくても欠けが出る」と言う。実際は、Windows の一覧（windows-system-dlls.txt）・例外の表・build.sh の決め打ちの 3 つの並びは、道具の版が上がるたびに人が直す（bundle.2・IMP-01）。「欠けが出る」の範囲（読み込みの表に載る欠け）が落ち、人が直す作業が要らなくなったように読める。
- 直し方の案: 「読み込みの表に載る欠けは、並びを人が思い出さなくても落ちて見える。ただし並びを直すのは人」に限定する。
- 処置: fixed: W1 の why を「読み込みの表に載る欠けは検査で落ちて見える。見つかった名前を並び・一覧・例外の表に足すのは人」に限定した

## R4 — carryover の「本人の PC の 0.1.0 はそのまま使える」の根拠が、主張を支えない
- 対象: impact.situations[carryover].can（basis: observed, evidence E10）／scope（not_examined の更新の項）
- 種類: 根拠
- 指摘: E10 は premises.md:5 の「0.1.0 の zip に VCRUNTIME140_1.dll が無い」という行で、本人の PC が VC ランタイムを持ち 0.1.0 が動いていること、また新しい zip で更新したときに pgsql/bin の置き換えが何をするか（installer は `previous/pgsql` を持つ。main.rs の st58 の試験）は示さない。not_examined は「辿らなかった」と正直だが、`situations[recovery].applies:false` と carryover の「できる」は、辿っていない更新・戻しの経路を前提にしている。
- 直し方の案: carryover は basis を derived（または guess）にして `not_examined` と同じ限定を書き、recovery の `why` に「更新で pgsql/bin に vcruntime140_1.dll が届くかは辿っていない」と書く。
- 処置: fixed: carryover を derived にして「入っている版に触れない」に限定し、更新で届くかは辿っていないと書いた。recovery の why にも同じ限定を書いた

## R5 — D2 の `holds: yes`・E5 は「runner に VC ランタイムがある」を示さない
- 対象: impact.dependencies[D2]
- 種類: 根拠
- 指摘: assumes は「VC ランタイムの入った runner」だが、E5 は ci.yml:746 の `runs-on: windows-latest` の 1 行だけで、VC ランタイムの有無を示さない。根拠は premises/CH21 の経緯（本人の PC と CI は気づけなかった）。さらに install-windows は `package-windows-release`・`test-new`・`test-old` の 3 つの zip を入れるが、`package-artifacts` が検査するのは release の 1 つだけ（ci.yml:835）。新しい検査は test-old・test-new を通らない点が、D3・IMP-01 の「関係の無い PR が落ちる」の範囲と、W1 の「配る前に止まる」の範囲の説明に出ていない。
- 直し方の案: D2 を derived にして経緯を根拠にし、新しい検査が見る zip は release の 1 つだけと scope（excludes か residual）に書く。
- 処置: fixed: D2 を derived にして根拠に経緯（E10）と refs を足した。新しい検査が当たるのは release の zip だけで test-old・test-new は通らないことを scope.residual に書いた（根拠 E16）

## R6 — D7 の affects が自分自身を指して、影響を言っていない
- 対象: impact.dependencies[D7].affects
- 種類: 言い切り
- 指摘: affects が「許諾の突き合わせ（D7）」で、D7 自身（dependency の id と design の D7 が同じ名前）を指す。build.sh の windows_notices が files: の行を書く前提が外れたときに何が落ちる（許諾の一覧の食い違いで検査が落ちる／落ちない）のかが書かれていない。
- 直し方の案: 「files: の行が zip と食い違えば検査が落ちる（R4）」のように、影響を書く。
- 処置: fixed: D7 の affects を「files: の行と zip の VC ランタイムが食い違えば、配布物の検査が落ちる（R4）」にした

