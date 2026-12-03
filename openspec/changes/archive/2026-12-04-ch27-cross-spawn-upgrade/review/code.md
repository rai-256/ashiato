<!-- 処置の判定: re-review -->
# CH27 code-verify（実装の独立検証）

確かめた日: 2026-12-02。HEAD a9bb0cf36、`origin/main` = merge-base = e91015bc8（`git ls-remote` とも一致）。
検証コマンドと破壊試験は、使い捨ての clone（同じ HEAD、`origin/main` を e91015bc8 に固定、node 24.18.0・npm 11.16.0）で走らせた。
コマンドは `evidence.jsonl` の字面から `scripts/quiet-run <名> --` だけを外したもの。この worktree のコードは変えていない。

## 申告と実測

申告: 5/5（Task 1 の 1.1〜1.5 が `[x]`）。検証コマンド 6 本（1.1 / 1.2 が 2 本 / 1.3 / 1.4 / 1.5）。証跡 6 行は全て PASS で、`log_sha256` は手元のログと 6 本とも一致した。

| 項目 | 申告 | 実測 | 判定 |
|---|---|---|---|
| 1.1 lock の差分と版 | PASS | rc=0。base の木では rc=1（`違う鍵: []`） | 一致 |
| 1.2 全体の検査 | PASS | rc=0。出力は minimatch 10.2.6 の 1 行だけ。base の lock では rc=1（cross-spawn と minimatch の 2 行） | 一致 |
| 1.2 `--base` | PASS | rc=0。新しく持ち込んだ 0 件。例外の表の変更なし | 一致 |
| 1.3 npm ci・許諾・lint・vitest・build | PASS | rc=0。56 files / 528 tests | 一致 |
| 1.4 触ったパス | PASS | rc=0 | 一致 |
| 1.5 PR 本文に閉じる語 | PASS | ledger の行は実在し、`pr_body.py` の出力に写った。ただし検証コマンドは、行が無くても PR 本文だけで rc=0 になる | 不一致（R1） |

## R1. 1.5 の検証は、`Ruling:` の行が PR 本文に無くても、PR 本文に載った自分自身のコマンドに当たって rc=0 になる
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/tasks.md（1.5）
- 根拠: clone で ledger を置かずに `python3 scripts/pr_body.py . CH27 -o docs/briefs/CH27-pr.md`（rc=0）を走らせた。生成物の中の一致は 27 行目の証跡の一覧（1.5 のコマンドを backtick で写した行）だけで、`Ruling:` の行は無い。この状態で 1.5 の検証は **rc=0**（`docs/briefs/CH27-pr.md` も消すと rc=2）。GitHub の `/markdown`（gfm）に backtick の行を渡すと issue への参照にならず、この本文では issue #393 は閉じない。tasks 1.5 は「ledger を片付けた後は PR 本文を見る」と言うが、片付けた後の検証は常に通るので何も守らない。いまの木では ledger の行が実在し、下見の出力の 14 行目に写っているので、実害はまだ無い
- kind: technical
- 提案: 行頭を固定する: `bash -c 'grep -qsE "^(- )?Ruling: Closes #393" .superpowers/sdd/ch27-task-1/progress.md docs/briefs/CH27-pr.md'`。ledger を置かずに作った本文で rc=2、ledger を置いて作り、ledger を片付けた後の本文で rc=0 を確かめた
- 処置: fixed 1.5 —— 検証の grep の行頭を固定した（`grep -qsE "^(- )?Ruling: Closes #393" …`。提案どおり）。前のコマンドは必ず通るので `plan_fix.py`（前のコマンドの FAIL の証跡が要る）を使えず、tasks.md を直に直した（CH24 の 0d2ee0cf7 と同じ形）。受け入れ条件は同じで、一致する行は前より少ない（厳しくしただけ）。ledger の `Ruling:` に書いたので PR 本文に写る。使い捨ての clone で: ledger なしで組んだ本文では前のコマンド rc=0・新しいコマンド rc=2、ledger ありで組んで ledger を片付けた後の本文では両方 rc=0（`- Ruling: Closes #393` の行に当たる）。いまの木で `scripts/verify-run 1.5` が PASS
- 判定: ADDRESSED（re-review 1 @498f6b49e72511fcd69f3567ba66283be408f3df）

## 手 1: 固定値の独立再計算
手 1: 該当なし（確かめた範囲: npm の registry から配布物を取り、python の `hashlib` で sha512 を計算した。7.1.2 = `sha512-8BPK2r+sKWC8…tDEOgPg==`、7.0.6 も、lock の新旧の `integrity` と全桁一致。registry の 7.x の最新は 7.1.2（dist-tag `7x`）、deprecated でない。osv.dev は 7.0.6 に GHSA-ghv9-86vm-4v8m、7.1.2 に 0 件）

## 手 2: ガードを壊す
R1 のほかに該当なし（確かめた範囲: 1.1 は、base の lock・eslint の項目の変更・`web/package.json` に 1 バイト・`osv-scanner.toml` に 1 バイト・版を 8.0.0、の 5 通りとも rc=1。1.2 の 1 本目は base の lock で rc=1、例外の表の期限切れで 2 本とも rc=1。1.4 は未追跡の `tools/zz`・`web/src/App.tsx` の変更のどちらも rc=1。`integrity` を 1 字変えると、1.1 は値を見ないので rc=0 だが、1.3 の `npm ci` が EINTEGRITY で落ちる）

## 手 3: Scenario と test
手 3: 該当なし（確かめた範囲: `check_scenarios.py . ch27-cross-spawn-upgrade` は OK・rc=0。`skip_specs: true` で、この change の Scenario は 0 件）

## 手 4: 本人の決定
手 4: 該当なし（確かめた範囲: deep.md は軽い路の申告だけで本人の答えが無い。依頼の「7.1 系」「ほかの依存は動かさない」「例外の表に足さない」は、手 2 のとおり 1.1 が固定している）

## 手 5: tasks の `[x]` と実体
R1 のほかに該当なし（確かめた範囲: 6 本とも実在するコマンドで、5 本は clone で rc=0。1.5 の ledger は gitignore されていて clone に入らないので、同じ ledger を写して確かめた。commit の本文に閉じる語は無い）

## 手 6: 隙間
手 6: 該当なし（確かめた範囲: 記録を扱うコードに触れない。`git diff --stat origin/main...HEAD` の `web/` は lock の 3 行だけ。使うのは eslint だけで、`npm ls cross-spawn --omit=dev --all` は空。同じ commit・同じパスで cross-spawn 7.0.6 と 7.1.2 を入れてビルドした `dist/` の 2 ファイルは sha256 が一致した。配布物の `lib` の差は 4 ファイルで、呼び出しは `parseNonShell` 先頭の `if (!isWin) return` より後。全体の検査が minimatch で rc=1 のままなのは、proposal と CH27.md に書かれた既知の範囲外）

## 手 7: 機械が承認した訂正
手 7: 該当なし（確かめた範囲: `plan_fix.py pending` が `[]`）

## code-verify の結論
- 結論: 申告と実測が不一致（1 件。R1）。cross-spawn の更新そのもの（1.1〜1.4）は一致
- 確かめた範囲: 検証コマンド 6 本の再実行、integrity の独立再計算、1.1〜1.5 の破壊試験、osv.dev と registry の照会、7.0.6 と 7.1.2 のビルド結果の比較、PR 本文の生成
- 見ていない範囲: Windows 上の eslint の実行、web/e2e と CI の実行、`verify-run` と作業箱を通した再実行、merge で issue #393 が実際に閉じること（`Ruling:` の行の `#393` が issue への参照になることまでは GitHub の描画で見た）

## security review（e91015b..db8a8fd）

見た経路:
- `web/package-lock.json` の `resolved` → npm registry → `npm ci` → `web/node_modules/cross-spawn`: 名前は同じ（取り違えでない）、配布元は registry.npmjs.org。tarball の sha512 は lock の `integrity` と一致。公開者は 7.0.6 と同じ（公開は 2026-11-29。provenance の attestation は新旧とも無い）。`npm audit signatures` は 254 件とも署名が有効（4）
- 配布物 → 中身: 入った 9 ファイルは tarball と一致し、うち index.js・`lib/` の 5 ファイル・package.json は GitHub の tag v7.1.2 と 1 バイトも違わない。難読化・通信・新しいファイル読み書きの追加は無い（4）
- `npm ci` → 入れるときに走る script: 7.1.1 から増えた `prepare: husky` は registry からの導入では走らない。偽の `husky` を PATH の先頭に置いて `npm ci`（script を止める指定なし）を走らせ、呼ばれなかった（4）
- 依存と権限: `dependencies`（path-key・shebang-command・which）と engines は 7.0.6 と同じ。新しく入る package は 0 件（4）
- eslint → cross-spawn → 子プロセス（Linux と CI の ubuntu）: `eslint/bin/eslint.js:149,164`・`lib/cli.js:303`・`lib/shared/runtime-info.js:13` だけが呼ぶ。`--init`・`--mcp`・`--env-info`・formatter や plugin の案内の口で、`npm run lint` が扱う記録の中身は無い（2）
- cross-spawn → cmd.exe（Windows のときだけ）: 変更は cmd.exe への escape の強化。`process.platform` を win32 に差し替えた `parse('npm', …)` で `%PATH%` が `%%cd:~,%PATH%%cd:~,%` に、`&` が `^&` になることを見た（本物の cmd.exe では走らせていない）（3）
- lock → 配布する画面（`web/dist`）: `npm ls cross-spawn --omit=dev --all` は空で、`dist/assets/*.js` に cross-spawn の名は 0 件（4）
- `evidence.jsonl`・`lane-verdict.json`・`tasks.md` → 公開される repo: 合言葉・token・接続文字列・記録の中身は無い（全行の `summary` と差分の追加行を見た）（3）
安全の決め手: 差分で変わるのは開発用の cross-spawn 1 つだけで、その中身は上流の tag と一致し、入れるときに何も実行されず、Linux では引数を触らず shell も通さずに渡す —— 確かさ 4。使い捨ての場所で `npm ci` の後、`diff -r node_modules/cross-spawn <tarball>` が same、偽の husky の印は作られず、`sync('printf',['%s|','$(id)','a;id'])` の出力が `$(id)|a;id|`（展開されない。rc=0）
見ていない範囲: 本物の Windows の cmd.exe での escape（製品も CI の Windows の job も eslint を走らせない）。差分が触れていない既存の依存。認可・外から届く入力・待ち受けは差分が触れていない

指摘なし

## /code-review（e91015b..25d1791）

見た: Claude Code の組み込みの `/code-review`（3 件）。写しは scripts/code_review_record.py

## R2. 1.5 の検証は、PR 本文に `Ruling:` の行が無くても rc=0 になる。固定していない grep が、PR 本文の証跡の一覧に写った 1.5 のコマンド自身の `Ruling: Closes #393` に当たるため（review/code.md の R1 と同じ。未処置）。Fix: 行頭を固定し、`grep -qsE "^(- )?Ruling: Closes #393"` にして証跡を取り直す。
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/tasks.md:32
- 根拠: ledger（.superpowers/sdd/ch27-task-1/progress.md）が片付いた後、または worktree の作り直しで失われた後に PR 本文を作ると、`Ruling:` の行は消える。残る一致は backtick で囲まれたコマンドだけで、GitHub は閉じる語として扱わない。それでも 1.5 は PASS になり、merge しても issue #393 は開いたまま残る。いまの木では行が実在し、pr-preview.md の 14 行目に写っている。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.5 —— R1 と同じ直し（行頭を固定した grep。tasks.md 1.5）。証跡は `scripts/verify-run 1.5` で取り直した（PASS）
- 判定: ADDRESSED（re-review 1 @498f6b49e72511fcd69f3567ba66283be408f3df）

## R3. この変更を merge しても vulns-nightly は落ち続ける。1.2 の証跡のとおり、`tools/check-vulns.sh` は minimatch 10.2.6（GHSA-c859-jr93-m5j4、重大度 5.4）を挙げ、rc=1 になる。Fix: この change では直さない（依頼の範囲外と明記済み）。minimatch を扱う issue か change があるかを確かめ、無ければ起こす。
- 成果物: web/package-lock.json:2543
- 根拠: PR の merge で #393 が閉じた後も、次の夜間検査は minimatch で赤になる。CH27 の「価値」に書かれた「検査が毎晩同じ勧告で落ち続けると、新しい勧告に気付きにくくなる」状態は解消しない。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: この change の範囲の外で、既に経路がある。依頼（docs/changes/CH27.md の「依頼（逐語）」）は cross-spawn だけを上げると決めており、tasks.md の Global Constraints は「minimatch など cross-spawn 以外の勧告が出ても直さず、例外の表にも足さない」、proposal.md の「範囲の外」は vulns-nightly が minimatch で rc=1 のままと明記している。minimatch の issue はまだ無い（`gh issue list --state all --label 脆弱性` に minimatch は無い）が、勧告 GHSA-c859-jr93-m5j4 の公開は 2026-12-01T18:06Z（osv.dev の `published`）で、最後の夜間検査（run 46587124612、2026-12-01T06:00Z）より後。夜間検査は落ちた依存ごとに issue を立てる（`.github/workflows/vulns-nightly.yml` の `issues` の job → `tools/check-vulns.sh file-issues`。同じ依存の issue が開いていれば立て直さない）ので、次の夜に minimatch の issue が機械で立つ。手で立てると重なる
- 判定: ADDRESSED（re-review 1 @498f6b49e72511fcd69f3567ba66283be408f3df）

## R4. この branch の commit 7 本のうち、本文に理由があるのは ae9d39478 だけ。証跡を足した 7bac122e3 の本文は Co-Authored-By だけで、640cb4e3f・23a58c8eb・a9bb0cf36・db8a8fdf1・25d1791cb の本文は空。Fix: 本文に理由を 1 行足す。グラフが機械で作る commit なら、生成側で本文を付けるか、規約に例外を書く。
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/evidence.jsonl:1
- 根拠: /home/yosis/dev/ashiato2-ch27/CLAUDE.md の「## git」にある規則「コミットは `feat:` / `fix:` / `docs:` / `chore:` + 日本語 1 行、本文に「なぜ」。」に反する。該当する例は、`docs(ch27): Task 1 の検証の証跡を置く`（7bac122e3）の本文に理由が無いこと。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: escalated —— `deep.md` 下流・第 1 回 Q1（loss: discarded）。問いは `deep-questions-r1.json` / `docs/briefs/CH27-deep-r1.html`。履歴は書き換えないので settle の席では直さない。グラフが作った本文の空の commit（640cb4e3f・23a58c8eb・a9bb0cf36・db8a8fdf1・25d1791cb）は本人の決定済み（harness2#278「過去の commit は書き換えない」・作る側を直す）で、問いは Task agent の commit 7bac122e3 だけ。**答え（2026-12-02）**: 推奨のまま「そのまま merge する（書き直さない）」（`deep.md` 下流・第 1 回 Q1、`deep-answers-1.txt`）→ 履歴も成果物も変えない。7bac122e3 の理由は直前の ae9d39478 の本文と tasks.md の検証の節で読める

## final review（40d9a9c..2733ab8）

見た: SDD の final reviewer（`code-reviewer.md`）。review package `.superpowers/sdd/tasks/review-40d9a9c8d..2733ab878.diff`。
製品の差分は `web/package-lock.json` の cross-spawn の 3 行だけで、今の HEAD で 1.1・1.4・1.5 を走らせ直して rc=0。
rebase で base が e91015bc8 → 40d9a9c8d に動いたが、その間の差分は `web/`・`osv-scanner.toml`・`tools/check-*`・`.github/` に触れないので、1.2・1.3 の証跡の中身は有効と見た。
Task の ledger（`.superpowers/sdd/ch27-task-1/progress.md`・`task-1-findings.md`）はこの worktree に無く、deferred-minor・parked・⚠️ は確かめられない（Task は 1 つ・後の 3 席が全体を独立に見直し済み）。`Ruling: Closes #393` は `docs/briefs/CH27-pr.md` に残り、`scripts/pr_body.py` が前の本文から引き継ぐ。
Critical・Important は無し。Minor 2 件。

## R5. deep.md と deep-questions-r1.json が、rebase 後の枝に無い commit を名指ししている
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/deep.md、openspec/changes/ch27-cross-spawn-upgrade/deep-questions-r1.json
- 根拠: deep.md 143・147〜148 行目と deep-questions-r1.json 62〜66・77・81・98 行目の 7bac122e3・ae9d39478・640cb4e3f などは、どれも HEAD の祖先でない（`git merge-base --is-ancestor`）。今の履歴では 7bac122e3 → a025bdd46、ae9d39478 → 238753567。推奨の選択肢の得「枝の commit の番号が変わらず、グラフの記録とずれない」（deep-questions-r1.json:98）は、その後の rebase で成り立たなくなった。本人の答えの決め手（理由は直前の commit で読める・手間が無い）は今も成り立つので、答えは覆さず聞き直しも要らない。後から履歴を読む人が辿れないことだけが残る
- kind: technical
- 提案: deep.md の下流・第 1 回 Q1 の近くに「rebase 後は a025bdd46（旧 7bac122e3）・238753567（旧 ae9d39478）」と対応を 1 行足す。deep-questions-r1.json は問いの記録なので変えない
- 処置: fixed deep.md —— deep.md の下流・第 1 回 Q1 の末尾に「rebase 後の番号」の行を足した（7bac122e3 → a025bdd46、ae9d39478 → 238753567、640cb4e3f → f845abdd4 ほか、族の行が名指しする 7 個すべて。題で突き合わせ、`git merge-base --is-ancestor` で新番号が HEAD の祖先であることを確かめた）。deep-questions-r1.json は問いの記録なので提案どおり変えない
- 判定: ADDRESSED（re-review 2 @497ee1f26f831bea8bf9a08e2fdfec533abc3e36）

## R6. evidence.jsonl の `head` が、どれも今の HEAD の祖先でない
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/evidence.jsonl
- 根拠: evidence.jsonl 2〜7 行目の `head`（ae9d39478・d5c4eaf47）は rebase 前の commit で、今の枝に無い。R5 のとおり中身は今の木でも有効で、merge gate も咎めていない。証跡の新しさを head の祖先関係で見る検査があれば落ちる
- kind: technical
- 提案: 要るなら `scripts/verify-run` で今の HEAD の証跡を取り直す。gate が通るなら記録だけでよい
- 処置: fixed evidence.jsonl —— `scripts/verify-run 1.1〜1.5 --change ch27-cross-spawn-upgrade` で今の HEAD（1b02e97e9。R5 の deep.md の commit）の証跡を取り直した。evidence.jsonl の 8〜13 行目に 6 行（1.2 は 2 本）、どれも PASS・`head` は HEAD の祖先。古い行は追記型の記録なので消さない
- 判定: ADDRESSED（re-review 2 @497ee1f26f831bea8bf9a08e2fdfec533abc3e36）

## final review（40d9a9c..bed2723）

見た: SDD の final reviewer（`code-reviewer.md`）。review package `.superpowers/sdd/tasks/review-40d9a9c8d..bed272313.diff`（20 commit）。2 回目。
R5・R6 の直しを独立に確かめた: deep.md 22 行目の旧番号 7 個は題で新番号と一致し、新番号はすべて HEAD の祖先。evidence.jsonl 8〜13 行目は PASS・`head`=1b02e97e9（HEAD の祖先）で、そこから HEAD までの差分は記録だけ。base から origin/main（caec66689）までの差分は `web/`・`osv-scanner.toml`・`tools/`・`.github/` に触れない。
Task の ledger（`.superpowers/sdd/ch27-task-1/progress.md`・`task-1-findings.md`）はこの worktree に無く、deferred-minor・parked・⚠️ は確かめられない。
deep.md 20 行目（Q1 の推奨）の「書き直すと evidence.jsonl の `head` がもう無い commit を指す」は、その後の rebase で書き直さなくても起きたが、問いを出した当時の記録で 22 行目が補っているので指摘にしない。
Critical・Important は無し。Minor 1 件。

## R7. R5 の「根拠」が名指しする deep.md の行番号が実在しない
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/review/code.md（R5 の「根拠」）
- 根拠: R5 の根拠は「deep.md 143・147〜148 行目」を挙げるが、openspec/changes/ch27-cross-spawn-upgrade/deep.md は 22 行しか無い（`wc -l`）。旧番号 7bac122e3・ae9d39478 が出るのは 16・20・21 行目（`grep -n`）。処置と判定には影響しないが、後から記録を辿る人が該当箇所を見つけられない
- kind: technical
- 提案: R5 の根拠の行番号を「deep.md 16・20・21 行目」に直す（任意。処置・判定の行は変えない）
- 処置: rejected: 指摘の事実は再現した（R5 を足した 901b4cdca の時点でも deep.md は 21 行で、`git show 901b4cdca:openspec/changes/ch27-cross-spawn-upgrade/deep.md | grep -n 7bac122e3` は 16・20・21 行目。143・147〜148 行目は当時から無い）。ただし提案の直し方は R5 の commit 済みの「根拠」を書き換えることで、規則で禁じられている（scripts/review_triage.py:312 `altered` が R を足した commit の版と「成果物」「根拠」を比べ、変わっていれば FAIL）。正しい行番号はこの R7 の根拠に残っており、R5 の直後に読めるので、後から辿る人は R7 で該当箇所に着ける。直さない
- 判定: ADDRESSED（re-review 3 @265693f6de52e4df2c3908cc0959610bb19fe167）
