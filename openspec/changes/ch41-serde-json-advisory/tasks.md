# CH41 実装タスク — 毎夜の脆弱性検査を通す（serde_json の勧告）

読む順: `proposal.md` → このファイル → `docs/changes/CH41.md`（依頼の逐語・壊してはいけないもの・完了の判定）。

軽い路（`lane.json` の `reason: same`）。仕様を持たない change（`.openspec.yaml` の `skip_specs: true`）。design.md は無い（決めることが無い）。
実装の後に、実際の diff が予定のパスの中にあることを機械が見る（外に触れると通常の路へ昇格する）。

## Global Constraints

- **触ってよいのは `Cargo.lock`・`docs/changes/CH41.md`・`openspec/changes/ch41-serde-json-advisory/**` だけ**（グラフが置く `docs/briefs/CH41*` と `.superpowers/` は数えない）。
  `Cargo.toml`（workspace と各 crate）・`osv-scanner.toml`・`tools/**`・`.github/**`・製品のコード・`openspec/specs/` に触れない。
  `osv-scanner.toml` は予定のパスに入っているが、3 件の勧告はどれも 1.0.157 で直っているので触れない（上げられない勧告が出たら、触れる前に止めて上流へ返す）
- **lock は `serde_json` を名指しして上げる**: `cargo update -p serde_json`。名指しなしの `cargo update`・`--precise` での別の版の指定・`Cargo.toml` の書き換え・手での lock の書き換えは使わない
- **全体の検査（`tools/check-vulns.sh`）の rc=0 を目指さない。** minimatch（GHSA-c859-jr93-m5j4）など serde_json 以外の勧告が出ても直さず、例外の表にも足さない
- **`Closes #466` を commit の本文に書かない。** 置くのは 1.5 の ledger の行だけ

## Task 1: serde_json を上げ、検査とテストが通ることを確かめる

- [ ] 1.1 lock の serde_json を上げる（Global Constraints のコマンド）。base の lock との違いが serde_json の項目の `version`・`checksum` だけで、版が 1.0.157 以上の 1.0.x、`Cargo.toml` と `osv-scanner.toml` が base と同じであることを確かめる。
  直す前の木では次の検証が落ちる（上流が 2026-12-11 に確かめた）。
  検証: `python3 -c 'import subprocess as s,tomllib;b=s.run(["git","merge-base","origin/main","HEAD"],capture_output=True,text=True,check=True).stdout.strip();g=lambda p:s.run(["git","show",b+":"+p],capture_output=True,check=True).stdout;r=lambda p:open(p,"rb").read();L=lambda x:tomllib.loads(x.decode())["package"];o=L(g("Cargo.lock"));n=L(r("Cargo.lock"));os_=[p for p in o if p["name"]!="serde_json"];ns=[p for p in n if p["name"]!="serde_json"];assert sorted(map(str,os_))==sorted(map(str,ns)),"serde_json の外が変わった";oj=[p for p in o if p["name"]=="serde_json"];nj=[p for p in n if p["name"]=="serde_json"];assert len(oj)==1 and len(nj)==1,(oj,nj);oj,nj=oj[0],nj[0];d={x for x in set(oj)|set(nj) if oj.get(x)!=nj.get(x)};assert d=={"version","checksum"},"違う鍵: %s" % sorted(d);v=tuple(map(int,nj["version"].split(".")));assert oj["version"]=="1.0.151" and (1,0,157)<=v<(1,1,0),nj["version"];c=[f for f in ("Cargo.toml","osv-scanner.toml") if g(f)!=r(f)];assert not c,"変わった: %s" % c'` rc=0
- [ ] 1.2 全体の検査が最後まで走って serde_json を挙げず（rc=1 はほかの依存の勧告でありうるので許す。`error:` で始まる行は、例外の表の問題などで勧告を問い合わせる前に終わった印なので許さない）、PR の検査が新しい勧告なしで通ることを確かめる。
  検証: `scripts/quiet-run vulns -- bash -c 'out=$(tools/check-vulns.sh 2>&1); rc=$?; printf "%s\n" "$out"; test "$rc" -le 1 && ! printf "%s\n" "$out" | grep -qE "^error:|^Traceback|serde_json|RUSTSEC-2026-0649|RUSTSEC-2026-0650|RUSTSEC-2026-0659"'` rc=0
  検証: `scripts/quiet-run vulns-base -- bash -c 'tools/check-vulns.sh --base "$(git merge-base origin/main HEAD)"'` rc=0
- [ ] 1.3 Rust の整形・lint・全テスト（本物の DB）・API の契約・許諾の検査が、上げた lock で通ることを確かめる（CI の rust の job と同じ順）。lock がそのまま使われたこと（`--locked`）も見る。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets --locked -- -D warnings && scripts/quiet-run all -- cargo test --workspace --locked'` rc=0
  検証: `scripts/quiet-run openapi -- tools/check-openapi.sh` rc=0
  検証: `tools/check-licenses.sh rust` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server --locked st42_contract_ && test "$(cargo test -p ashiato-server st42_contract_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0
- [ ] 1.4 触ったファイルが予定のパスの中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る。`git` が落ちたら落ちる）。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(Cargo\.lock|docs/changes/CH41\.md|openspec/changes/ch41-serde-json-advisory/|docs/briefs/CH41|\.superpowers/|$)"'` rc=0
- [ ] 1.5 実装の PR の本文に issue を閉じる語を載せる。Task の ledger（`.superpowers/sdd/ch41-task-1/progress.md`）に次の 1 行を、逐語で（backtick で囲まずに）置く。`scripts/pr_body.py` が ledger の `Ruling:` の行を PR 本文へ逐語で写す。

  > Ruling: Closes #466（依頼の指定。serde_json を勧告の直った版へ上げた）

  置いた後に `python3 scripts/pr_body.py . CH41 -o .superpowers/sdd/ch41-task-1/pr-preview.md` を走らせ、出力に `Closes #466` の行があることを自分で確かめる。次の検証は、ledger を片付けた後は `docs/briefs/CH41-pr.md`（PR 本文の元）を見る。
  検証: `bash -c 'grep -qsE "^(- )?Ruling: Closes #466" .superpowers/sdd/ch41-task-1/progress.md docs/briefs/CH41-pr.md'` rc=0
