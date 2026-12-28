<!-- 処置の判定: re-review -->
# CH47 code-verify（ch47-vulns-nightly-vite-minimatch）

確かめた日: 2026-12-20。HEAD 0ec42b56f、`origin/main` = merge-base = a3d99c648。追跡しているファイルは何も変えていない（`git status --porcelain` は検証の前後で同じ。1.3・e2e の実行で `web/node_modules`・`web/dist`・テスト DB は作り直された）。
壊す試験は使い捨ての clone（`/tmp/ch47cv/clone`。`refs/remotes/origin/main` を a3d99c648 に置いた）でやり、終わったら消した。

## 申告: 5/5（Task 1 の 1.1〜1.5 が `[x]`）・検証コマンド一覧

| 項目 | 検証コマンド（tasks.md の字面） | 申告（evidence.jsonl） |
|---|---|---|
| 1.1 | `python3 -c '…'`（lock・package.json・例外の表を base と見比べる） | PASS rc=0 |
| 1.2 | `scripts/quiet-run vulns -- bash -c 'out=$(tools/check-vulns.sh 2>&1); …'` | PASS rc=0 |
| 1.2 | `scripts/quiet-run vulns-base -- bash -c 'tools/check-vulns.sh --base "$(git merge-base origin/main HEAD)"'` | PASS rc=0 |
| 1.3 | `scripts/quiet-run web -- env NODE_DISABLE_COMPILE_CACHE=1 bash -c 'set -e; cd web; npm ci; …; npm run build'` | PASS rc=0 |
| 1.3 | `scripts/quiet-run e2e -- bash -c '…; cd web && npm run test:e2e'` | PASS rc=0（416 passed） |
| 1.4 | `bash -c 'set -o pipefail; base=…; ! printf … \| grep -vE "^(web/package-lock\.json\|…)"'` | PASS rc=0 |
| 1.5 | `bash -c 'f=$(cat .superpowers/sdd/ch47-task-1/progress.md docs/briefs/CH47-pr.md …); grep -qE "^(- )?Ruling: Closes #526" …'` | PASS rc=0 |

tasks.md の base からの差分は `[ ]`→`[x]` の 5 行だけ（検証コマンドの字面は変わっていない。`git diff a3d99c648 HEAD -- tasks.md`）。

## 実測: 一致

| 項目 | 自分で走らせた結果 | 申告と |
|---|---|---|
| 1.1 | rc=0 | 一致 |
| 1.2 全体 | rc=0（出力は空。`.superpowers/sdd/logs/20261220-120550-vulns.log`） | 一致 |
| 1.2 PR | rc=0（「新しく持ち込んだ: 0 件」「例外の表で足した・変えた行: なし」） | 一致 |
| 1.3 web | rc=0（`npm ci` 後の vite 7.3.8 = lock、許諾・tsc・lint（`--max-warnings 0`）・vitest 66 files / 599 tests passed・build。`.superpowers/sdd/logs/20261220-121957-web.log`） | 一致 |
| 1.3 e2e | rc=0（416 passed、12.0m。`.superpowers/sdd/logs/20261220-120541-e2e.log`） | 一致 |
| 1.4 | rc=0 | 一致 |
| 1.5 | rc=0（`progress.md` 1〜2 行目に `Ruling: Closes #526（…）`・`Ruling: Closes #399（…）`。`python3 scripts/pr_body.py . CH47 -o /tmp/ch47cv/pr.md` で出し直した本文の 14〜15 行目に写っている。rc=1 は出力先が repo の外だったことによる `relative_to` の ValueError で、ファイルは書かれた。既存の `pr-preview.md` は 1.5 の `[x]` より前の出力） | 一致 |

## 手 1: 固定値を独立に再計算する

- lock の base からの差分は 16 項目（vite 7.3.7→7.3.8、`typescript-eslint` と `@typescript-eslint/*` 8.72.1→8.76.0、`typescript-estree` の下の minimatch 10.2.6→11.0.19・brace-expansion 5.0.12→5.1.6、`eslint-plugin` の下の ignore 7.0.14→7.0.18、新しく `@isaacs/nonrecursive-glob-match` 1.1.9）。どれも触れてよい項目の中
- 16 項目すべてで、lock の `integrity` と `resolved` が npm registry（`https://registry.npmjs.org/<名前>/<版>` の `dist`）と一致した（python `urllib`。npm の CLI を通していない）
- osv.dev の `/v1/query` を python から直接叩いた: vite 7.3.8 → `[]`、minimatch 11.0.19 → `[]`、minimatch 3.1.5（根の minimatch。変わっていない）→ `[]`。対照として vite 7.3.7 → `GHSA-p4f5-76q4-ffq7`、minimatch 10.2.6 → `GHSA-c859-jr93-m5j4`・`GHSA-g3hv-75wg-m249`
- 再現: clone で base の lock から `npm update vite typescript-eslint --package-lock-only --ignore-scripts` を走らせた結果が、HEAD の `web/package-lock.json` と**バイト単位で同じ**（`cmp` 一致）。tasks の Global Constraints の手順で作られた lock で、手での書き換えは無い
- 申告と一致。指摘なし

## 手 2: ガードをわざと壊す

最後の行（eslint）だけ作業ツリーで stdin から（ファイルは書いていない）、ほかの 10 通りは clone で:

| 壊したもの | 検査 | 結果 |
|---|---|---|
| lock を base（vite 7.3.7・minimatch 10.2.6）へ戻す | `tools/check-vulns.sh` | rc=1、`npm vite 7.3.7 GHSA-p4f5-76q4-ffq7`・`npm minimatch 10.2.6 GHSA-c859-jr93-m5j4`・同 `GHSA-g3hv-75wg-m249` を挙げた |
| `osv-scanner.toml` を base（g3hv の行あり）へ戻す | `tools/check-vulns.sh` | rc=1、`error: 例外の表: 勧告がもう出ない (GHSA-g3hv-75wg-m249)` |
| lock を base へ戻す | 1.1 | `AssertionError: vite (7, 3, 7)` |
| `node_modules/react` の版を書き換える | 1.1 | `AssertionError: 範囲の外が変わった: ['node_modules/react']` |
| `typescript-estree` の下の minimatch を 11.0.7 にする | 1.1 | `AssertionError: minimatch [(…, '11.0.7')]` |
| 例外の表のほかの行の期限を 1 日延ばす | 1.1 | `AssertionError: ほかの例外の行が変わった` |
| `web/package.json` に空白を 1 つ足す | 1.1 / 1.4 | `package.json が変わった` / rc=1（`web/package.json` を挙げた） |
| `web/src/zz.ts` を未追跡で置く | 1.4 | rc=1（`web/src/zz.ts` を挙げた） |
| `origin/main` の ref を消す | 1.4 | rc=1（`fatal: Not a valid object name origin/main`）。緑にならない |
| ledger が無い木 | 1.5 | rc=1 |
| 新しい `typescript-eslint` の lint が空振りしていないか | `printf 'export const x: any = 1;\n' \| npx eslint --stdin --stdin-filename src/stays.ts` | rc=1、`@typescript-eslint/no-explicit-any` で落ちた（ファイルは書いていない） |

検査の外側:
- repo の中の npm の lock は `web/package-lock.json` だけ（`git ls-files` で `package-lock.json`・`yarn.lock`・`pnpm-lock` を探した）。`tools/check-vulns.sh` は冒頭の注記どおり `web/package-lock.json` を見ている
- 許諾: 1.3 のログ（`20261220-121957-web.log`）で `check-licenses.sh node` は `255 件を確認 / 不許可 0 件`。対象は `web/node_modules` の全部（`tools/check-licenses.sh:178`）で、`npm ci` の `added 255 packages` と数が合う。新しく入った・版が変わった依存は lock で全部 `dev: true`（`@isaacs/nonrecursive-glob-match`・minimatch 11.0.19 は BlueOak-1.0.0、brace-expansion 5.1.6・ignore 7.0.18・vite・typescript-eslint は MIT）で、検査の中で通っている
- `npm ci` の出力の npm audit が `3 vulnerabilities (1 moderate, 2 critical)` を出す。`npm audit --json` で中身は vitest 3.2.7・`@vitest/mocker` 3.2.7・tinypool 1.1.1 の GHSA-82fw-gwwq-j7x9・GHSA-qxg6-89mg-rqv8・GHSA-5gmw-xhrv-c9v3・GHSA-85c8-ppgw-ccpr。3 つとも base と同じ版で、4 件とも `osv-scanner.toml` に `届かない: 画面の開発用依存（試験と組み立て）専用`（期限 2027-02-06）として既にある。この change の範囲（vite・minimatch）の外で、持ち込んだものではない
- 見落としの経路は見つからなかった

## 手 3: Scenario と test を突き合わせる

`python3 scripts/check_scenarios.py . ch47-vulns-nightly-vite-minimatch` → `scenarios: OK`（rc=0。warn 3 件はこの change と関係のない既存の印）。
`skip_specs: true` で、この change は Scenario を持たない。D3 が引く正典の Scenario「勧告がもう出ない行は残せない」は、手 2 で例外の行を戻した複製が `error:` で落ちることで振る舞いを確かめた。
手 3: 該当なし（確かめた範囲: `check_scenarios.py` rc=0、この change の Scenario は 0 件。正典の Scenario「勧告がもう出ない行は残せない」は手 2 で振る舞いを確かめた）。

## 手 4: 本人の決定が test で固定されているか

手 4: 該当なし（確かめた範囲: `deep.md` は軽い路で「本人の答え」が無く、`docs/changes/CH47.md` にも「本人の決定」の節が無い）。
依頼が決めた値のうち、vite の下限（7.3.8）・minimatch の上限（11.0.8）・ほかの例外の行・`package.json` を手 2 で壊し、どれも 1.1 が落ちた。g3hv の行が残ることは `tools/check-vulns.sh` の側で落ちた（1.1 では壊していない）。vite の上限（8 系にしない）は壊していない（1.1 の `<(8,)` を読んだだけ）。

## 手 5: tasks の `[x]` と実体

1.1〜1.5 の検証コマンドはどれも実在し、この作業ツリーで rc=0（上の「実測」の表）。`cargo test --test` の型は使っていない。
1.5 の閉じる語の形 `- Ruling: Closes #<番号>（…）` は、前例の PR #514（CH41）の本文で同じ形のまま `closingIssuesReferences` に #466 が載っていた（`gh pr list --state merged --search …`）。
#526・#399 はどちらも今 OPEN（`gh issue view`）。指摘なし。

## 手 6: 隙間

- ST64（PR #528、OPEN）との衝突: `git merge-tree --write-tree HEAD origin/feat/st64-unlabeled-guard-and-owner-migration` が `CONFLICT (content): Merge conflict in web/package-lock.json`。
  ST64 の lock は vite 7.3.8・`typescript-eslint` 8.75.0・minimatch 11.0.12 で、どちらが先に入っても勧告 2 件は消える側にある。design D5 と tasks の Global Constraints が、この change の側の手順（lock を手で合わせず `origin/main` から `npm update` し直す）を決めている。記録を失う経路ではない
- vite は lock で `dev: true`。e2e の `webServer` は `bash ../tools/stack.sh up`（`web/playwright.config.ts:53-54`）で、新しい vite で組み立てた画面を 416 本が通した（stack.sh が組み立てるか dev server かの中身までは読んでいない）
- 毎夜の検査は issue を閉じない（design D4）ので、PR の閉じる語が残らないと #526・#399 が開いたまま残る経路はあるが、1.5 と前例の PR #514 で塞がれている
- 「捨てたものが復元できない」型の経路は、この change（開発用の依存の lock と例外の表だけ）には見つからなかった。指摘なし

## 手 7: 機械が承認した検証コマンドの訂正

手 7: 該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/ch47-vulns-nightly-vite-minimatch` → `[]`）。

## 指摘

なし（R は 0 件）。

## code-verify の結論
- 結論: 申告と実測が一致（指摘 0 件）
- 確かめた範囲: tasks 1.1〜1.5 の検証 7 本をこの作業ツリーで全部走らせた（e2e 416 本・vitest 599 本を含む）。lock の変わった 16 項目を npm registry の integrity と osv.dev で照合し、base から `npm update vite typescript-eslint` で同じバイト列になることを再現。check-vulns・1.1・1.4・1.5 を clone で 10 通りに壊して全部 rc≠0、lint が新しい `typescript-eslint` の規則で実際に落ちることを stdin で確認。許諾の検査が新しい依存を数えていること、`npm ci` の npm audit の 3 件が base からある既存の例外の行であることを確認。ST64 との衝突の形を `git merge-tree` で確認
- 見ていない範囲: GitHub 上の PR の CI（merge gate が見る）、PR がまだ無いので閉じる語で #526・#399 が実際に閉じるかどうか（前例の PR #514 の形で代わりに確かめた）、vite の上限（8 系）を 1.1 で壊す試験、`tools/stack.sh` が e2e 用の画面をどう組み立てるかの中身

## security review（a3d99c6..f4ffcd8）

見た経路:
- `web/package-lock.json` の変わった 16 項目 → `npm ci` で開発機・CI に入る: 全部 `dev: true`、`resolved` は `https://registry.npmjs.org/`、`hasInstallScript` 無し、integrity は 16/16 が `npm view <名前>@<版> dist.integrity` と一致（4）
- 新しく入る `@isaacs/nonrecursive-glob-match@1.1.9`（minimatch 11 の依存）: 依存 0、保守者は minimatch と同じ `isaacs`、repo は `github.com/isaacs/nonrecursive-glob-match`、install/preinstall/postinstall の script 無し —— 名前の取り違えではない（4）
- 配る画面の実行時の依存（`dev` でない項目）: `react` `react-dom` `scheduler` の 3 つだけで、差分に入っていない（4）
- vite 7.3.7 → 7.3.8 → 待ち受け: `web/vite.config.ts` と `web/package.json` は差分に無く、`server`/`preview` の proxy・`allowedHosts` は不変。`tools/stack.sh:148` の `vite preview --host 127.0.0.1` も不変（2）
- `osv-scanner.toml` から `GHSA-g3hv-75wg-m249` の 1 項目を削除 → 例外が消えるだけで検査が厳しくなる方向。lock の minimatch は `11.0.19`（typescript-estree の下）と `3.1.5`（最上位）で、勧告の範囲（7.0.0 以上 11.0.1 未満）の外。`tools/check-vulns.sh --base a3d99c648` → `新しく持ち込んだ: 0 件` / `例外の表で足した・変えた行 なし` / rc=0（4）
- 記録の中身（URL・題名・位置・本文）に触れるコード・ログ・テストの出力の差分: 無い（`git diff --stat` が lock・toml・openspec の文書だけ）（2）

安全の決め手: 差分が変えるのは開発用の依存の版だけで、それは全部 npm registry の正規の tarball（integrity 一致・install script 無し）であり、配る画面の実行時の依存と待ち受けの設定は 1 行も変わらない —— 確かさ 4。base の lock と新しい lock を node で突き合わせ、変わった項目ごとに `dev`/`resolved`/`hasInstallScript` を出し、`npm view` の integrity と比べた（`match 16 mismatch 0`、`non-dev: react react-dom scheduler`）。
見ていない範囲: 上がった版の tarball の中身そのもの（registry の integrity と保守者の一致までで、ソースの差分は読んでいない）、GitHub 上の CI

指摘なし

## /code-review（a3d99c6..46de7bd）

見た: Claude Code の組み込みの `/code-review`（0 件）。写しは scripts/code_review_record.py

指摘なし
