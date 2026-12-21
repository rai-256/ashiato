# CH47 spec-review（成果物どうしの整合）

対象: `openspec/changes/ch47-vulns-nightly-vite-minimatch/`（proposal・design・tasks・deep・.openspec.yaml・lane.json・lane-verdict.json）と `docs/changes/CH47.md`
照らした実物: `web/package.json`・`web/package-lock.json`・`osv-scanner.toml`・`tools/check-vulns.{sh,py}`・`tools/check-vulns-issues.py`・`tools/check-licenses.sh`・`.github/workflows/ci.yml`（changes・vulns・web・e2e の job）、
正典 `openspec/specs/dependency-vulnerability-scan/spec.md`、`scripts/{evidence,pr_body,lanes,wording}.py`、`.harness2/scripts/prepare.sh`、osv.dev の勧告 3 件、npm の記録、issue #526・#399・#466、
走っている change のブランチ（`origin/feat/st64-unlabeled-guard-and-owner-migration` a8e3a67c8、`origin/feat/st31-offsite-encrypted-copy`、ch21・ch43・ch45・ch46 のブランチと作業木）
前例: `openspec/changes/archive/2026-12-15-ch41-serde-json-advisory/`（review/spec.md の R1〜R4 の型 —— 絞った検証の置き場・走っている change の書き漏れ・範囲の外の行き先 —— は、この change では起きていないことを確かめた）
確かめた日: 2026-12-20（HEAD f5e2fa610、`origin/main` = merge-base = 9e9dc110b）。軽い路（`reason: same`）、`skip_specs: true`、mode `spec --light`

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch47-vulns-nightly-vite-minimatch --strict` | valid（rc=0。`skip_specs: true` で delta 0 を受ける） |
| `python3 scripts/check_chain.py .` | chain: OK（0 件 / 未回収 0 件 / warn 1 件。warn は FR-109 で、この change と無関係） |
| `python3 scripts/check_scenarios.py . ch47-vulns-nightly-vite-minimatch` | scenarios: OK（rc=0。warn は既存の印だけ） |
| `python3 scripts/review_triage.py . ch47-vulns-nightly-vite-minimatch` | triage: OK（指摘 0 / 仮決め 0。この review を書く前） |
| `python3 scripts/spec_overlap.py candidates . ch47-vulns-nightly-vite-minimatch` | `[]`（0 件） |
| `python3 scripts/evidence.py lint …` / `unverified … --task 1` | `[OK]` / `[]` |
| `python3 scripts/wording.py <proposal・design・tasks・CH47.md>` | 0 件（rc=0） |
| `evidence.declared` で取り出した検証 | 1.1: 1 本、1.2: 2 本、1.3: 2 本（web・e2e）、1.4: 1 本、1.5: 1 本。`絞った検証:` は無く、どの検証も証跡に数えられる |

検証コマンドは `evidence.declared` で取り出した字面を、使い捨ての clone（`/tmp` の下。HEAD f5e2fa610、`origin/main` を 9e9dc110b に置いた。`.harness2` だけこの worktree と同じ先へ張った）で `bash -c` で走らせた
（`verify-run` ではないので、項目ごとの `TMPDIR` と作業箱は通っていない）。この worktree の `web/package-lock.json`・`osv-scanner.toml`・`web/node_modules` は変えていない。clone は確かめた後に消した。

| 項目 | base の木 | tasks の字面どおり（`npm update vite typescript-eslint` と 4 行の削除）の後 | 壊した木 |
|---|---|---|---|
| 1.1 | rc=1（`vite (7, 3, 7)`） | rc=0。lock の差分は proposal の Impact と同じ 16 項目（vite 7.3.8、`@typescript-eslint/*` と `typescript-eslint` 8.76.0、minimatch 11.0.19、brace-expansion 5.1.6、ignore 7.0.18、`@isaacs/nonrecursive-glob-match` 1.1.9 が新しく）。`package.json` は変わらない | 例外の行を残す: rc=1（`例外の行が残っている`）。名指しなしの `npm update`: rc=1（`範囲の外が変わった: [...]`） |
| 1.2 の 1 本目 | — | rc=0（`tools/check-vulns.sh` は出力なしで rc=0） | 例外の行を残す: rc=1（`error: 例外の表: 勧告がもう出ない (GHSA-g3hv-75wg-m249)`） |
| 1.2 の 2 本目 | — | rc=0（`新しく持ち込んだ: 0 件`・`例外の表で足した・変えた行 なし`） | — |
| 参考: `tools/check-vulns.sh nightly <dir>` | — | rc=0、材料なし（依頼の「毎夜相当」を nightly の経路でも確かめた） | — |
| 1.3 の 1 本目（web） | — | rc=0（75 秒）。`npm ci` → vite の版の一致 → 許諾 `255 件を確認 / 不許可 0 件` → `tsc -b` → lint → 単体 `Test Files 66 passed`・`Tests 599 passed` → build | — |
| 1.3 の 2 本目（e2e） | 走らせていない（DB の `.env` と縦串が要り、依頼の指示で省いた） | 走らせていない | — |
| 1.4 | rc=0 | rc=0 | （前例 CH41 と同じ字面の型。壊した木は試していない） |
| 1.5 | rc=1 | ledger の 2 行で rc=0。`pr_body.py . CH47` が `- Ruling: Closes #526（…）`・`- Ruling: Closes #399（…）` を出す | — |
| 参考: `lanes.py diff . CH47 --base 9e9dc110b` | — | `ok: true`、paths は `osv-scanner.toml`・`web/package-lock.json`、席は `security_review`（deps）と `recording`（screen）が付く | — |

proposal の Impact が「本当の木では確かめていない」とした単体テストは、上の 1.3 で本当の木（clone）で 66 本・599 件が通った。

ST64 との順（design D5）は 3 つの場合を試した:

| 場合 | 作り方 | 結果 |
|---|---|---|
| CH47 が先（いまの base） | 上の表 | 1.1・1.2・1.4 が rc=0 |
| ST64 が先に main へ入り、その後に CH47 を実装する | 9e9dc110b に ST64 の `web/package.json`・`web/package-lock.json`・`osv-scanner.toml` を載せた commit を `origin/main` に置き、その上で tasks の手順 | 手順の前から 1.1 は rc=0（tasks の「差分が無いこともある」のとおり）。手順の後の lock の差分は `@typescript-eslint/*`・`typescript-eslint` 8.75.0 → 8.76.0、minimatch 11.0.12 → 11.0.19、brace-expansion・ignore・`@isaacs/nonrecursive-glob-match` 1.1.0 → 1.1.9。例外の表は変わらない。1.1・1.2（2 本）・1.4 が rc=0 |
| CH47 を実装した後に ST64 が main へ入る | CH47 の実装の commit を、ST64 を載せた main と `git merge-tree` で合わせた | `osv-scanner.toml` は自動で合わさる（同じ 4 行の削除）。**`web/package-lock.json` が衝突する**（R1） |

## R1. CH47 の実装の後に ST64 が先に merge されると `web/package-lock.json` が衝突するが、その解き方が書かれていない（D5 は実装の前に ST64 が入った場合しか言っていない）
- 成果物: openspec/changes/ch47-vulns-nightly-vite-minimatch/design.md（D5）・tasks.md（Global Constraints の 5 つ目）
- 根拠: design.md:35-40 と tasks.md:16 は「ST64 が先に main へ入っていても同じ手順でよい」とし、どの順でも成り立つとする。確かめた範囲では、実装の前に ST64 が入る場合は成り立つ（上の表の 2 行目）。
  ところが CH47 の実装の commit と、ST64 を載せた main を `git merge-tree --write-tree --name-only` で合わせると `CONFLICT (content): Merge conflict in web/package-lock.json`（同じ `@typescript-eslint/*`・minimatch の項目の版を、両方が別の値に変える）。`osv-scanner.toml` は自動で合わさる。
  グラフは main への追従を `git rebase -q origin/main` で行い、衝突すると `error: … を origin/main に rebase できない（衝突）。手当てしてから thread を再実行する` で止める（`.harness2/scripts/prepare.sh:49-51`）。手当てする者（人間か直す席）には tasks の Global Constraints しか手掛かりが無く、そこは「lock の手での書き換え」を禁じるだけで、衝突のときにどうするかを言わない。
  ST64 の PR #528 は `OPEN`・draft でない・`MERGEABLE`（`gh pr view 528`）で、CH47 の実装と merge の間に入りうる。
  あわせて proposal.md:56 の「ST64 が先に入れば、この change の lock の差分は `typescript-eslint` 一式の 8.75 → 8.76 だけ」は、実際には minimatch 11.0.12 → 11.0.19・brace-expansion・ignore・`@isaacs/nonrecursive-glob-match` 1.1.0 → 1.1.9 も動く（どれも 1.1 が許す範囲の中なので、検証は落ちない）。
  逆の順（CH47 が先）では ST64 の側が同じ衝突を持つ。ST64 の成果物はこの review の対象外なので、指摘は CH47 の側だけにする
- kind: technical
- 提案: D5 と Global Constraints の 5 つ目に 1 文足す（例:「実装の後に ST64 が main へ入り lock が衝突したら、lock を手で合わせない。`web/package-lock.json` と `osv-scanner.toml` を `origin/main` の版にしてから、同じ `npm update vite typescript-eslint` と D3 の削除（行が残っていれば）をやり直し、1.1〜1.4 を走らせ直す」）。
  proposal.md:56 は「`typescript-eslint` 一式とその下（minimatch など）の版が少し動くだけ」に直す

- 処置: fixed D5
  （design D5 に衝突したときの解き方、tasks の Global Constraints に 1 項目、proposal の Impact の記述を直した）

## 観点 1: deep の決定が正典に写っているか
観点 1: 該当なし（確かめた範囲: deep.md は軽い路の申告の写しだけで、本人の答え・覆した当初案・要件へ戻すものが無い。申告の「互換の範囲で上げる」「上げられない勧告は例外の表」「利用者から見た振る舞いも契約も変えない」は proposal・design・tasks・CH47.md と食い違わない。
申告と依頼の「上げられなければ例外の表」に対し、tasks の Global Constraints:13-14 は「例外の表に足さずに止めて上流へ返す」としているが、vite（osv.dev: `introduced 7.0.0 / fixed 7.3.8`）と minimatch（`introduced 7.4.0 / fixed 11.0.8`）のどちらも範囲の中で直った版に届くことを npm の記録と clone で確かめたので、実際に分かれる場面は無い（前例 CH41 と同じ扱い）。
要件定義書は凍結済みで、この change は要件に触れない。正典 `dependency-vulnerability-scan` の振る舞いは変えない）

## 観点 2: Scenario が検証可能か
観点 2: 該当なし（確かめた範囲: `skip_specs: true` で Scenario を持たない。`same` の軽い路で正典に Scenario を足していないが、依存の勧告で落ちること・もう出ない例外の行を残せないことは正典 `dependency-vulnerability-scan` が既に固定しており（proposal.md:27-29 の説明と合う）、前例 CH41 も同じ形で通っている。壊してはいけないものは tasks 1.1・1.3・1.4 の検証が固定する）

## 観点 3: 置き場の誤り
観点 3: 該当なし（確かめた範囲: design の D1〜D5 は依存の上げ方・例外の表の扱い・issue の閉じ方・検証の形で、製品の観測できる振る舞いを決めるものは無い。`specs/` は無く、Capabilities は「なし」で CH47.md の `capability: []` と合う。仮の決定（`D<n>（仮）`）は無く、どの D にも出所がある）

## 観点 4: tasks が検証を持つか
R1 のほかに該当なし（確かめた範囲:
- 1.1〜1.5 はどれもコマンドと rc を持ち、字面のまま走る（上の表）。1.1 は base で落ち、直した木で通り、例外の行の残し忘れ・名指しなしの `npm update` を落とす。minimatch の判定は lock の全ての minimatch（`node_modules/minimatch` 3.1.5 を含む）を見て、勧告 2 件の範囲の和（7.0.0 以上 11.0.8 未満）で判定する。osv.dev の範囲（GHSA-c859-jr93-m5j4: 7.4.0〜11.0.8、GHSA-g3hv-75wg-m249: 7.0.0〜11.0.1）と合う
- 1.2 の 1 本目は `error:` の行を許さないので、例外の表の問題で問い合わせる前に終わったときも落ちる（実測で確かめた）。`npm (vite|minimatch) ` の字面は `tools/check-vulns.py:477` の出力の形（`{ecosystem} {name} {version} {id} …`）と合う
- 1.3 の順は CI の web の job（`.github/workflows/ci.yml:387-397`: `npm ci` → `check-licenses.sh rust node` → `tsc -b` → lint → test → build）と同じ。許諾の検査が `node` だけなのは、Rust の lock に触れないので足りる。e2e の字面は `docs/testing.md` §4.5 の走らせ方と同じ
- 1.5 の ledger の `Ruling:` は `pr_body.py` が PR 本文へ写す（実測）。前例 CH41 の同じ形で #466 は PR #514 で閉じた（`gh issue view 466`）
- 依存順: Task は 1 つで、1.1（lock と表を変える）が最初、ほかはその後の状態を見る。後の項目が作るものを前の項目が前提にしていない。人間の確認待ちに当たる実機・実データは無い）

## 観点 5: change と CH47.md の整合
観点 5: 該当なし（確かめた範囲: 完了の判定は 6 つとも空でなく、tasks 1.1〜1.5 と対応する（判定 6 の PR の CI の緑は merge gate）。壊してはいけないもの 5 つのうち、`package.json`・lock のほかの項目・例外の表のほかの行は 1.1、画面の振る舞いは 1.3、画面のコード・設定・検査のスクリプト・CI・正典は 1.4 で固定される。
依頼（逐語）の範囲を越える変更は無い。依頼に無い「#399 を閉じる」「GHSA-g3hv-75wg-m249 の行を消す」は、依頼が直す範囲に入れた minimatch の勧告の issue（#399 の本文は GHSA-c859-jr93-m5j4・minimatch 10.2.6 だけ）と、minimatch を上げると正典の「勧告がもう出ない行は残せない」で検査が落ちることから出る、依頼の範囲の中の帰結で、利用者から見た変化を足していない。
proposal・design の事実（勧告 3 件の summary と範囲、`typescript-estree` 8.72.1 が minimatch `^10.2.2`・8.73.0 と 8.76.0 が `^11.0.1`、vite 7.3.8 が npm にある、`@isaacs/nonrecursive-glob-match` 1.1.9 が BlueOak-1.0.0 で `tools/check-licenses.sh:9` の許す一覧にある、毎夜の検査が issue を閉じない（`tools/check-vulns-issues.py` は `issue create`・`issue comment` だけ）、#526・#399 が OPEN）は、osv.dev・npm・gh で確かめて合った）

## 観点 6: 答えが写ったか
観点 6: 該当なし（`spec --answers` ではない。軽い路で問いが無い）

## 観点 7: 走っている change との前提関係
観点 7: 該当なし（spec_overlap.py candidates が 0 件。specs を持たない change。ファイルの重なりは次のとおりで、前提関係ではない:
ST64 は同じ直しを含む（`web/package.json`・`web/package-lock.json`・`osv-scanner.toml`）が、CH47 は ST64 の振る舞いを当てにせず、ST64 が先でも後でも行き着く状態の検証は成り立つ（上の表）。衝突の解き方は R1。
ST31（`origin/feat/st31-offsite-encrypted-copy`）は `osv-scanner.toml` の末尾に RUSTSEC の 3 項目を足すだけで、消す行とは離れており、1.1 は「base から GHSA-g3hv-75wg-m249 を除いたもの」で比べるので順に依らない。
ch21・ch43・ch45・ch46 はブランチ（merge-base からの差分）にも作業木にも、この 3 つのファイルの変更が無い）

## 観点 8: 文
観点 8: 該当なし（確かめた範囲: Requirement・Scenario は無く、新しく書いた proposal・design・tasks・CH47.md を `wording.py`（0 件）と目で読んだ。一般的な技術用語を日常語に言い換えた箇所は無い。tasks の「ledger」「上流へ返す」は下流の agent 向けの手順の文で、人間に見せる文ではない）

## 観点 9: 人間向けの説明
観点 9: 該当なし（`explain.md` が無い。`reason: same` の軽い路は書かない規則）
