# CH27 spec-review（成果物どうしの整合）

対象: `openspec/changes/ch27-cross-spawn-upgrade/`（proposal・tasks・deep・.openspec.yaml・lane.json・lane-verdict.json）と `docs/changes/CH27.md`
照らした実物: `web/package.json`・`web/package-lock.json`、`tools/check-vulns.{sh,py}`、`.github/workflows/{ci,release,vulns-nightly}.yml`、`osv-scanner.toml`、正典の `dependency-vulnerability-scan`、`scripts/{evidence,lanes,pr_body,tasks_phase}.py`、グラフの `finish`（`story.py`）、npm の cross-spawn 7.0.6 と 7.1.2 の配布物、osv.dev の勧告、issue #393
前例: `openspec/changes/archive/2026-11-18-ch18-workbox-libs-cpus/`・`2026-11-21-ch25-ci-flake-gradle-cache-clock-test/`
確かめた日: 2026-12-02（HEAD 5317fee62、`origin/main` = merge-base = 61fa53ea5）。軽い路（`lane.json` の `reason: same`）、`skip_specs: true`

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch27-cross-spawn-upgrade --strict` | valid（rc=0。`skip_specs: true` で delta 0 を受ける） |
| `python3 scripts/check_chain.py .` | chain: OK（0 件 / 未回収 0 件 / warn 1 件。warn は FR-109 で、この change と無関係） |
| `python3 scripts/check_scenarios.py . ch27-cross-spawn-upgrade` | scenarios: OK（rc=0。warn は既存の印だけ） |
| `python3 scripts/review_triage.py . ch27-cross-spawn-upgrade` | triage: OK（指摘 0 / 仮決め 0。この review を書く前） |
| `python3 scripts/spec_overlap.py candidates . ch27-cross-spawn-upgrade` | `[]`（0 件） |
| `python3 scripts/evidence.py lint …` / `unverified … --task 1` | `[OK]` / `[]` |
| `python3 scripts/wording.py <proposal・tasks・CH27.md>` | proposal.md:15「台本」の 1 件（R4） |

検証コマンドは `evidence.declared` で取り出した字面を、使い捨ての clone（同じ HEAD、node 24.18.0・npm 11.16.0、`bash -c`）で走らせた（`verify-run` ではないので、項目ごとの `TMPDIR` と作業箱は通っていない）。この worktree の成果物と lock は変えていない。

| 項目 | base の木 | `npm update cross-spawn --package-lock-only …`（tasks の字面）の後 | 壊した木 |
|---|---|---|---|
| 1.1 | rc=1（`違う鍵: []`） | rc=0（lock の差分は 3 行。7.1.2） | ほかの項目を変える・`web/package.json` に 1 バイト足す・`osv-scanner.toml` に 1 バイト足す・cross-spawn を 8.0.0 にする、のどれも rc=1。commit の後も rc=0 |
| 1.2 の 1 本目 | rc=1（cross-spawn と minimatch の 2 行） | rc=0（minimatch の 1 行だけ） | 例外の表の 1 行を期限切れにした base の lock: **rc=0**（R1） |
| 1.2 の 2 本目 | rc=0（新しく持ち込んだ 0 件） | rc=0 | 同じ期限切れの木: rc=1 |
| 1.3 | 走らせていない | rc=0（35 秒） | — |
| 1.4 | rc=0 | rc=0（`npm ci`・build の後。commit の前も後も） | 未追跡の `tools/zz` を置くと rc=1 |
| 1.5 | — | ledger の 1 行から `pr_body.py` が `- Ruling: Closes #393（…）` を出す | — |

## R1. 1.2 の 1 本目は、勧告を問い合わせなかった rc=1 でも通る。完了の判定 3 の「問い合わせられ（rc が 2 でない）」は実物と違う
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/tasks.md（1.2）・docs/changes/CH27.md（完了の判定 3）
- 根拠: tasks.md:22-23・CH27.md:36。`tools/check-vulns.py:235-252` は、例外の表の行に問題がある（`ExceptionTableError`）と、osv-scanner を走らせる前に `error: 例外の表: …` を出して 1 を返す。捕まえていない例外も Python の rc=1 になる。実測: cross-spawn 7.0.6 のままの lock で例外の表の 1 行を期限切れにすると、出力は `error: 例外の表: 期限切れ (GHSA-2363-cqg2-863c)` だけで、1.2 の 1 本目は rc=0 になった。2 本目（`--base`）は同じ木で rc=1 なので、項目 1.2 全体が通ることはない。ただし 1 本目の証跡は「問い合わせられた上で」を示さない
- kind: technical
- 提案: 1 本目の grep に `^error:` と `^Traceback` を足す（`grep -qE "cross-spawn|GHSA-ghv9-86vm-4v8m|^error:|^Traceback"`）。直した木で rc=0、期限切れの木で rc=1 を確かめた。完了の判定 3 は「rc が 2 でなく、出力に `error:` の行が無い」に直す
- 処置: fixed 1.2

## R2. 1.5 と完了の判定 6 は、機械が見る検証を持たない。「繰り返し走らせられないから」という理由は、生成された PR 本文も見れば消える
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/tasks.md（1.5）・docs/changes/CH27.md（完了の判定 6）
- 根拠: tasks.md:29-・CH27.md:39。1.5 に「検証:」が無く、証跡が残らない（`evidence.declared` は 1.5 から何も取り出さない）。ledger に書き忘れても、字面を変えても、どこも落ちない。`Closes #393` は依頼の完了の判定の 1 つで、落ちると issue #393 が閉じないまま残る。グラフの `finish` は `docs/briefs/CH27-pr.md` を組んで commit した後に ledger を片付ける（`.harness2/graph/harness_graph/story.py:2725-2727`）。`.harness2/scripts/publish.sh:47` はその `docs/briefs/CH27-pr.md` を PR 本文にする。つまり、片付けの前は ledger、後は `docs/briefs/CH27-pr.md` に同じ行がある
- kind: technical
- 提案: 1.5 に次の検証を足す: `bash -c 'grep -qs "Ruling: Closes #393" .superpowers/sdd/ch27-task-1/progress.md docs/briefs/CH27-pr.md'` rc=0。使い捨ての clone で、ledger だけがある・PR 本文だけがある、のどちらでも rc=0、両方無いと rc=2 になった。`pr_body.py` の下見は残してよい。「繰り返し走る検証コマンドにはしない」は消す
- 処置: fixed 1.5

## R3. proposal の「変わったコードは `lib/parse.js` と `lib/util/escape.js`」が、配布物の実物と違う
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/proposal.md（Impact の 2 つ目）
- 根拠: proposal.md:33。npm の 7.0.6 と 7.1.2 の配布物の `diff -r` では、ほかに `lib/util/readShebang.js`（読み取りが失敗してもファイルを閉じる）と `lib/util/resolveCommand.js`（子プロセスの `PATHEXT` を使う）も変わっている（あとは `README.md` と `package.json`）。結論は変わらない。2 つを呼ぶのは `parse.js` の `detectShebang` と `isBatchFile` だけで、どちらも `parseNonShell` の先頭の `if (!isWin) return parsed` より後にある
- kind: technical
- 提案: 変わったコードを 4 つ（`lib/parse.js`・`lib/util/escape.js`・`lib/util/readShebang.js`・`lib/util/resolveCommand.js`）に直し、「どれも Windows のときだけ通る」と書く
- 処置: fixed proposal.md

## R4. 新しく書いた文に、一般的な技術用語の言い換えが残っている（台本・印・組・組み立て）
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/proposal.md（15・17・40・41 行目）
- 根拠: `wording.py` が proposal.md:15 の「検査の台本」を挙げる。読んで拾ったもの: proposal.md:41「印の組み立ての前の全体の検査」（release.yml の、Git タグで走るビルドの前の `vulns` の job）、proposal.md:40「main に既にある組」（依存と勧告の組み合わせ）、proposal.md:17 の「組み立て」（`npm run build`）。正典に「台本」「印」があっても、新しく書く文はふつうの語で書く（`skills/story-upstream/SKILL.md` の「人間に見せる文の書き方」）。重大度は低
- kind: technical
- 提案: 「台本」→「スクリプト」、「印の組み立ての前」→「Git タグでのリリースビルドの前」、「main に既にある組」→「main に既にある勧告」、「組み立て」→「ビルド」
- 処置: fixed proposal.md

## 観点 1: deep の決定が正典に写っているか
観点 1: 該当なし（確かめた範囲: deep.md は軽い路の申告だけで、本人の答え・覆した当初案・要件へ戻すものが無い。申告の「7.0.6 から 7.1 系へ」「ほかの項目は動かない見込み」「web/package.json・eslint・例外の表に触れない」は、proposal・tasks・CH27.md と食い違わない。見込みは実測で裏付いた）

## 観点 2: Scenario が検証可能か
観点 2: 該当なし（確かめた範囲: `skip_specs: true` で Scenario を持たない。正典の `dependency-vulnerability-scan` に「開発用の依存の勧告でも落ちる」が実在し、proposal の引用と字面が一致する。この change で正典の言う振る舞いは変わらない）

## 観点 3: 置き場の誤り
観点 3: 該当なし（確かめた範囲: design.md は無く、D 番号も無い。観測できる振る舞いを決める文は proposal・tasks に無い。Capabilities は「なし」で、`specs/` が無いこと・CH27.md の `capability: []` と一致する）

## 観点 4: tasks が検証を持つか
R1・R2 のほかに該当なし（確かめた範囲: 1.1〜1.4 はコマンドと rc=0 を持ち、1.1 は base で落ち、直した木で通り、壊した 4 通りで落ちる。依存順は 1.1 が最初で正しい。人間の確認待ちに当たる実機・実データは無い。1.3 は CI の web の job にある `npx tsc -b` と許諾の検査の rust の節を持たないが、`npm run build` が `tsc -b && vite build` で同じ型検査を走らせ、Rust の依存は変わらないので、足りている。1.4 の許すパスは `lanes.py` の `bookkeeping` と lane.json の範囲の中）

## 観点 5: change と CH27.md の整合
R1・R2 のほかに該当なし（確かめた範囲: 完了の判定は 6 つとも空でなく、tasks 1.1〜1.5 と対応する。壊してはいけないもの 5 つは 1.1〜1.4 で固定される。依頼（逐語）の範囲を越える変更は無く、欠けは無い。依頼の「check-vulns.sh が cross-spawn で落ちないこと」を rc=0 でなく出力で見る理由（minimatch）は、base と直した木の両方の出力で確かめた。重大度 9.2・7.1.0 で修正・CVE-2026-137199・7.1.0〜7.1.2 に勧告なし・許諾と依存の指定が同じ、は osv.dev と npm で確かめた。`release.yml` の `vulns` は引数なしの全体の検査で、minimatch で落ち続けるという記述と合う。issue #393 は OPEN で cross-spawn のもの。eslint は lock で 9.39.5。proposal の「重なりは無い」: origin/main に入っていない `feat/`・`docs/` のブランチに `web/package.json`・`web/package-lock.json` を触るものは無い。ST30 は `osv-scanner.toml` を触るが、CH27 は触らず、1.1 は分岐点と比べるので衝突も誤検知も無い）

## 観点 6: 答えが写ったか
観点 6: 該当なし（`spec --answers` ではない。軽い路で問いが無い）

## 観点 7: 走っている change との前提関係
観点 7: 該当なし（spec_overlap.py candidates が 0 件）

## 観点 8: 文
R4 のほかに該当なし（確かめた範囲: Requirement・Scenario・design が無いので、proposal・tasks・CH27.md の文を読んだ）
