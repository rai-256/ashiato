# CH47 実装タスク — 毎夜の脆弱性検査を通す（vite・minimatch の勧告）

読む順: `proposal.md` → `design.md` → このファイル → `docs/changes/CH47.md`（依頼の逐語・壊してはいけないもの・完了の判定）。

軽い路（`lane.json` の `reason: same`）。仕様を持たない change（`.openspec.yaml` の `skip_specs: true`）。
実装の後に、実際の diff が予定のパスの中にあることを機械が見る（外に触れると通常の路へ昇格する）。

## Global Constraints

- **触ってよいのは `web/package-lock.json`・`osv-scanner.toml`・`docs/changes/CH47.md`・`openspec/changes/ch47-vulns-nightly-vite-minimatch/**` だけ**（グラフが置く `docs/briefs/CH47*` と `.superpowers/` は数えない）。
  `web/package.json`（予定のパスには入っているが変えない。design D2）・`web/src/**`・`web/e2e/**`・eslint の設定・`tools/**`・`.github/**`・製品のコード・`openspec/specs/` に触れない
- **lock は名指しして上げる**: `web/` で `npm update vite typescript-eslint`。名指しなしの `npm update`・`npm install <名前>@<版>`・`overrides`・`package.json` の書き換え・lock の手での書き換えは使わない（design D1・D2）
- **例外の表は `GHSA-g3hv-75wg-m249` の 1 項目を消すだけ**（design D3）。行を足す・期限を延ばす・ほかの行を消すことはしない。
  GHSA-p4f5-76q4-ffq7・GHSA-c859-jr93-m5j4 が上げた後も出るなら、例外の表に足さずに止めて上流へ返す（範囲の中で直った版に届くことを上流が確かめている）
- **新しい `typescript-eslint` で `npm run lint` が落ち、直しが `web/src/**` などに及ぶなら、直さずに止めて上流へ返す**（design D1 の反転条件）
- **ST64（PR #528）が先に main へ入っていても同じ手順でよい**（design D5）。そのときは lock の差分が小さいか無いこともあり、それで正しい
- **rebase で `web/package-lock.json` が衝突したら、lock を手で合わせない**（ST64 が実装の後に入ったとき。design D5）。`web/package-lock.json` と `osv-scanner.toml` を `origin/main` の版にしてから、
  `npm update vite typescript-eslint` と `GHSA-g3hv-75wg-m249` の削除（行が残っていれば）をやり直し、1.1〜1.4 を走らせ直す
- **`Closes #526`・`Closes #399` を commit の本文に書かない。** 置くのは 1.5 の ledger の行だけ

## Task 1: vite と minimatch を勧告の直った版へ上げ、古くなる例外の行を消し、画面の検査とテストが通ることを確かめる

- [ ] 1.1 `web/` で lock を上げ（Global Constraints のコマンド）、`osv-scanner.toml` から `GHSA-g3hv-75wg-m249` の項目（`[[IgnoredVulns]]` から `reason` までの 4 行）を消す。
  行き着いた lock の vite が 7.3.8 以上の 7 系、lock の中の minimatch がどれも勧告 2 件の影響の範囲（7.0.0 以上 11.0.8 未満）の外、base との差分が触れてよい項目
  （vite・`typescript-eslint`・`@typescript-eslint/` の下・`@isaacs/nonrecursive-glob-match`）の中だけ、`package.json` が base と同じ、
  例外の表が base から `GHSA-g3hv-75wg-m249` を除いたものと同じであることを確かめる（design D5）。
  直す前の木では次の検証が落ちる（上流が 2026-12-20 に確かめた。vite 7.3.7 で落ちる）。
  検証: `python3 -c 'import json,tomllib,subprocess as s;b=s.run(["git","merge-base","origin/main","HEAD"],capture_output=True,text=True,check=True).stdout.strip();g=lambda p:s.run(["git","show",b+":"+p],capture_output=True,check=True).stdout;r=lambda p:open(p,"rb").read();assert g("web/package.json")==r("web/package.json"),"package.json が変わった";o=json.loads(g("web/package-lock.json"))["packages"];n=json.loads(r("web/package-lock.json"))["packages"];ok=lambda k:k in ("node_modules/vite","node_modules/typescript-eslint","node_modules/@isaacs/nonrecursive-glob-match") or k.startswith("node_modules/@typescript-eslint/");d=sorted(k for k in set(o)|set(n) if o.get(k)!=n.get(k) and not ok(k));assert not d,"範囲の外が変わった: %s" % d;V=lambda x:tuple(int(i) for i in x.split("-")[0].split("."));v=V(n["node_modules/vite"]["version"]);assert (7,3,8)<=v<(8,),"vite %s" % (v,);m=[(k,n[k]["version"]) for k in n if k.rsplit("node_modules/",1)[-1]=="minimatch"];assert m;bad=[x for x in m if (7,0,0)<=V(x[1])<(11,0,8)];assert not bad,"minimatch %s" % bad;X="GHSA-g3hv-75wg-m249";oi=tomllib.loads(g("osv-scanner.toml").decode())["IgnoredVulns"];ni=tomllib.loads(r("osv-scanner.toml").decode())["IgnoredVulns"];assert all(x["id"]!=X for x in ni),"例外の行が残っている";assert [x for x in oi if x["id"]!=X]==ni,"ほかの例外の行が変わった"'` rc=0
- [ ] 1.2 全体の検査が最後まで走って vite・minimatch と勧告 3 件（GHSA-p4f5-76q4-ffq7・GHSA-c859-jr93-m5j4・GHSA-g3hv-75wg-m249）を挙げず
  （rc=1 はほかの依存の新しい勧告でありうるので許す。`error:` で始まる行は、例外の表の問題などで勧告を問い合わせる前に終わった印なので許さない）、
  PR の検査が新しい勧告なしで通ることを確かめる。上流の試行では、全体の検査は rc=0 だった。
  検証: `scripts/quiet-run vulns -- bash -c 'out=$(tools/check-vulns.sh 2>&1); rc=$?; printf "%s\n" "$out"; test "$rc" -le 1 && ! printf "%s\n" "$out" | grep -qE "^error:|^Traceback|npm (vite|minimatch) |GHSA-p4f5-76q4-ffq7|GHSA-c859-jr93-m5j4|GHSA-g3hv-75wg-m249"'` rc=0
  検証: `scripts/quiet-run vulns-base -- bash -c 'tools/check-vulns.sh --base "$(git merge-base origin/main HEAD)"'` rc=0
- [ ] 1.3 画面の許諾・型・lint・単体・組み立て（CI の web の job と同じ順）と e2e が、上げた lock で通ることを確かめる。`npm ci` で入った vite が lock の版と同じであることも見る。
  検証: `scripts/quiet-run web -- env NODE_DISABLE_COMPILE_CACHE=1 bash -c 'set -e; cd web; npm ci; test "$(node -p "require(\"./node_modules/vite/package.json\").version")" = "$(node -p "require(\"./package-lock.json\").packages[\"node_modules/vite\"].version")"; ../tools/check-licenses.sh node; npx tsc -b; npm run lint; npm run test; npm run build'` rc=0
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e'` rc=0
- [ ] 1.4 触ったファイルが予定のパスの中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る。`git` が落ちたら落ちる）。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(web/package-lock\.json|osv-scanner\.toml|docs/changes/CH47\.md|openspec/changes/ch47-vulns-nightly-vite-minimatch/|docs/briefs/CH47|\.superpowers/|$)"'` rc=0
- [ ] 1.5 実装の PR の本文に issue を閉じる語を載せる（design D4）。Task の ledger（`.superpowers/sdd/ch47-task-1/progress.md`）に次の 2 行を、逐語で（backtick で囲まずに）置く。`scripts/pr_body.py` が ledger の `Ruling:` の行を PR 本文へ逐語で写す。

  > Ruling: Closes #526（依頼の指定。vite を勧告の直った版へ上げた）
  > Ruling: Closes #399（minimatch を勧告の直った 11 系へ上げた。依頼の範囲のもう 1 つの勧告の issue）

  置いた後に `python3 scripts/pr_body.py . CH47 -o .superpowers/sdd/ch47-task-1/pr-preview.md` を走らせ、出力に `Closes #526` と `Closes #399` の行があることを自分で確かめる。次の検証は、ledger を片付けた後は `docs/briefs/CH47-pr.md`（PR 本文の元）を見る。
  検証: `bash -c 'f=$(cat .superpowers/sdd/ch47-task-1/progress.md docs/briefs/CH47-pr.md 2>/dev/null); grep -qE "^(- )?Ruling: Closes #526" <<<"$f" && grep -qE "^(- )?Ruling: Closes #399" <<<"$f"'` rc=0
