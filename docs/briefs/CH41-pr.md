# CH41 —— 毎夜の脆弱性検査を通す（serde_json の勧告）

change: `openspec/changes/ch41-serde-json-advisory/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）: なし

全 Task の ledger の `Ruling:`（逐語）:
- Ruling: Closes #466（依頼の指定。serde_json を勧告の直った版へ上げた）

## Task

1 Task のうち、埋めた Task は 1 本。
残した項目は無い。

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `python3 -c 'import subprocess as s,tomllib;b=s.run(["git","merge-base","origin/main","HEAD"],capture_output=True,text=True,check=True).stdout.strip();g=lambda p:s.run(["git","show",b+":"+p],capture_output=True,check=True).stdout;r=lambda p:open(p,"rb").read();L=lambda x:tomllib.loads(x.decode())["package"];o=L(g("Cargo.lock"));n=L(r("Cargo.lock"));os_=[p for p in o if p["name"]!="serde_json"];ns=[p for p in n if p["name"]!="serde_json"];assert sorted(map(str,os_))==sorted(map(str,ns)),"serde_json の外が変わった";oj=[p for p in o if p["name"]=="serde_json"];nj=[p for p in n if p["name"]=="serde_json"];assert len(oj)==1 and len(nj)==1,(oj,nj);oj,nj=oj[0],nj[0];d={x for x in set(oj)|set(nj) if oj.get(x)!=nj.get(x)};assert d=={"version","checksum"},"違う鍵: %s" % sorted(d);v=tuple(map(int,nj["version"].split(".")));assert oj["version"]=="1.0.151" and (1,0,157)<=v<(1,1,0),nj["version"];c=[f for f in ("Cargo.toml","osv-scanner.toml") if g(f)!=r(f)];assert not c,"変わった: %s" % c'` → rc=0（PASS・head 6d56a76）
- 1.2 `scripts/quiet-run vulns -- bash -c 'out=$(tools/check-vulns.sh 2>&1); rc=$?; printf "%s\n" "$out"; test "$rc" -le 1 && ! printf "%s\n" "$out" | grep -qE "^error:|^Traceback|serde_json|RUSTSEC-2026-0649|RUSTSEC-2026-0650|RUSTSEC-2026-0659"'` → rc=0（PASS・head 6d56a76）
- 1.2 `scripts/quiet-run vulns-base -- bash -c 'tools/check-vulns.sh --base "$(git merge-base origin/main HEAD)"'` → rc=0（PASS・head 6d56a76）
- 1.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets --locked -- -D warnings && scripts/quiet-run all -- cargo test --workspace --locked'` → rc=0（PASS・head 030eab9）
- 1.3 `scripts/quiet-run openapi -- tools/check-openapi.sh` → rc=0（PASS・head 030eab9）
- 1.3 `tools/check-licenses.sh rust` → rc=0（PASS・head 030eab9）
- 1.4 `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(Cargo\.lock|docs/changes/CH41\.md|openspec/changes/ch41-serde-json-advisory/|docs/briefs/CH41|\.superpowers/|$)"'` → rc=0（PASS・head 6d56a76）
- 1.5 `bash -c 'grep -qsE "^(- )?Ruling: Closes #466" .superpowers/sdd/ch41-task-1/progress.md docs/briefs/CH41-pr.md'` → rc=0（PASS・head 6d56a76）

## レビュー（`review/code.md`）

- 指摘 1 件（rejected 1）
- 処置の re-review: 1 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
