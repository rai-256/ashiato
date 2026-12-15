# CH27 実装タスク — 開発用の cross-spawn を脆弱性の無い版へ上げる

読む順: `proposal.md` → このファイル → `docs/changes/CH27.md`（依頼の逐語・壊してはいけないもの・完了の判定）。

軽い路（`lane.json` の `reason: same`）。仕様を持たない change（`.openspec.yaml` の `skip_specs: true`）。design.md は無い（決めることが無い）。
実装の後に、実際の diff が予定のパスの中にあることを機械が見る（外に触れると通常の路へ昇格する）。

## Global Constraints

- **触ってよいのは `web/package-lock.json`・`docs/changes/CH27.md`・`openspec/changes/ch27-cross-spawn-upgrade/**` だけ**（グラフが置く `docs/briefs/CH27*` と `.superpowers/` は数えない）。
  `web/package.json`・`osv-scanner.toml`・`tools/**`・`.github/**`・製品のコード・`openspec/specs/` に触れない
- **lock は `cross-spawn` を名指しして上げる**: `cd web && npm update cross-spawn --package-lock-only --ignore-scripts --no-audit --no-fund`。
  `npm install cross-spawn@…`（直接の依存に入る）・名指しなしの `npm update`・`npm audit fix`・手での書き換え・`overrides` は使わない
- **全体の検査（`tools/check-vulns.sh`）の rc=0 を目指さない。** minimatch（GHSA-c859-jr93-m5j4）など cross-spawn 以外の勧告が出ても直さず、例外の表にも足さない
- **`Closes #393` を commit の本文に書かない。** 置くのは 1.5 の ledger の行だけ

## Task 1: cross-spawn を上げ、検査と画面のビルドが通ることを確かめる

- [x] 1.1 lock の cross-spawn を上げる（Global Constraints のコマンド）。base の lock との違いが `node_modules/cross-spawn` の `version`・`resolved`・`integrity` だけで、版が 7.1.0 以上の 7.1.x、`web/package.json` と `osv-scanner.toml` が base と同じであることを確かめる。
  直す前の木では次の検証が落ちる（上流が 2026-12-02 に確かめた）。
  検証: `python3 -c 'import json,subprocess as s;b=s.run(["git","merge-base","origin/main","HEAD"],capture_output=True,text=True,check=True).stdout.strip();g=lambda p:s.run(["git","show",b+":"+p],capture_output=True,check=True).stdout;r=lambda p:open(p,"rb").read();P="web/package-lock.json";K="node_modules/cross-spawn";o=json.loads(g(P));n=json.loads(r(P));oc=o["packages"].pop(K);nc=n["packages"].pop(K);assert o==n,"cross-spawn の外が変わった";d={k for k in set(oc)|set(nc) if oc.get(k)!=nc.get(k)};assert d=={"version","resolved","integrity"},"違う鍵: %s" % sorted(d);v=tuple(map(int,nc["version"].split(".")));assert oc["version"]=="7.0.6" and (7,1,0)<=v<(7,2,0),nc["version"];assert nc["resolved"]=="https://registry.npmjs.org/cross-spawn/-/cross-spawn-%s.tgz" % nc["version"];c=[f for f in ("web/package.json","osv-scanner.toml") if g(f)!=r(f)];assert not c,"変わった: %s" % c'` rc=0
- [x] 1.2 全体の検査が最後まで走って cross-spawn を挙げず（rc=1 はほかの依存の勧告でありうるので許す。`error:` で始まる行は、例外の表の問題などで勧告を問い合わせる前に終わった印なので許さない）、PR の検査が新しい勧告なしで通ることを確かめる。
  検証: `scripts/quiet-run vulns -- bash -c 'out=$(tools/check-vulns.sh 2>&1); rc=$?; printf "%s\n" "$out"; test "$rc" -le 1 && ! printf "%s\n" "$out" | grep -qE "^error:|^Traceback|cross-spawn|GHSA-ghv9-86vm-4v8m"'` rc=0
  検証: `scripts/quiet-run vulns-base -- bash -c 'tools/check-vulns.sh --base "$(git merge-base origin/main HEAD)"'` rc=0
- [x] 1.3 画面の依存を lock どおりに入れ直し、入った cross-spawn が lock の版であること、許諾の検査・lint・vitest・ビルドが通ることを確かめる（CI の web の job と同じ順）。
  検証: `scripts/quiet-run web -- env NODE_DISABLE_COMPILE_CACHE=1 bash -c 'set -e; cd web; npm ci; test "$(node -p "require(\"./node_modules/cross-spawn/package.json\").version")" = "$(node -p "require(\"./package-lock.json\").packages[\"node_modules/cross-spawn\"].version")"; ../tools/check-licenses.sh node; npm run lint; npm run test; npm run build'` rc=0
- [x] 1.4 触ったファイルが予定のパスの中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る。`git` が落ちたら落ちる）。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(web/package-lock\.json|docs/changes/CH27\.md|openspec/changes/ch27-cross-spawn-upgrade/|docs/briefs/CH27|\.superpowers/|$)"'` rc=0
- [x] 1.5 実装の PR の本文に issue を閉じる語を載せる。Task の ledger（`.superpowers/sdd/ch27-task-1/progress.md`）に次の 1 行を、逐語で（backtick で囲まずに）置く。`scripts/pr_body.py` が ledger の `Ruling:` の行を PR 本文へ逐語で写す。

  > Ruling: Closes #393（依頼の指定。cross-spawn を修正済みの版へ上げた）

  置いた後に `python3 scripts/pr_body.py . CH27 -o .superpowers/sdd/ch27-task-1/pr-preview.md` を走らせ、出力に `Closes #393` の行があることを自分で確かめる。次の検証は、ledger を片付けた後は `docs/briefs/CH27-pr.md`（PR 本文の元）を見る。
  検証: `bash -c 'grep -qsE "^(- )?Ruling: Closes #393" .superpowers/sdd/ch27-task-1/progress.md docs/briefs/CH27-pr.md'` rc=0
