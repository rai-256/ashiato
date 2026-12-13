# CH40 実装タスク — Windows の CI の job に unzip を戻す

読む順: `proposal.md` → `design.md` → このファイル → `docs/changes/CH40.md`（依頼の逐語・壊してはいけないもの・完了の判定）。

軽い路（`lane.json` の `reason: same`）。仕様を持たない change（`.openspec.yaml` の `skip_specs: true`）。
実装の後に、実際の diff が振る舞いの契約に触れていないことを機械が見る（触れると通常の路へ昇格する）。

## Global Constraints

- **触ってよいのは** `tools/release/windows-unzip.sh`（新規）・`tools/release/check-guards.sh`（`ALLOWED_CMDS` に 1 語。design D4）・
  `.github/workflows/ci.yml`・`.github/workflows/number.yml`・`.github/workflows/nightly.yml`・`docs/changes/CH40.md`・
  `openspec/changes/ch40-windows-ci-unzip/**` だけ（グラフが置く `docs/briefs/CH40*` と `.superpowers/` は数えない）
- `tools/release/` のほかのスクリプト（`build.sh`・`install-check.sh`・`backup-install.sh`・`package.sh`・`check-artifacts.sh` など）・製品のコード
  （`crates/`・`web/`・`collector-android/`・`migrations/`）・`openspec/specs/` に触れない。`unzip` の呼び方をスクリプトの側で替えない
- workflow に足すのは、Windows の job 4 つの `windows-unzip.sh` の step（checkout の直後。`shell: bash`。design D1）と、`chain` の job の 1 行（design D5）だけ。
  既存の step の順・中身・`if`・キャッシュの鍵の書き方を変えない
- `C:\msys64\usr\bin` を丸ごと PATH に足さない（design D2）。Chocolatey の `unzip` と 7-Zip を使わない（design D2 の選ばなかった側）
- スクリプトは `gh`・`git`・`curl`・`wget` を呼ばない（`number.yml` から呼ばれる。design D4）。秘密の環境変数を読まない
- 一時ファイルは `mktemp -d` で作り、`trap` で消す（`tools/check-tmp-hygiene.sh` が見る）。`/tmp` の固定名に書かない

## Task 1: unzip を用意するスクリプトと、呼び忘れを落とす検査を置く

- [x] 1.1 `tools/release/windows-unzip.sh` を置く（実行権限つき。冒頭に使い方）。引数なしで design D1〜D3 の用意をし、`--check-workflows [<root>]` で design D5 の検査をし、
  `--self-test` で D5 の自己試験をする。自己試験は場合ごとに `self-test: <名前> ok` の 1 行を出す。場合の名前は
  `workflow-ok`（step を足した形の写しが通る）・`step-missing`（step を消すと落ちる）・`step-moved`（checkout の直後でない位置へ動かすと落ちる）・
  `shell-missing`（shell を消すと落ちる）・`fake-unzip-present`（偽の unzip・zipinfo があれば入れずに rc=0）・`no-unzip-not-windows`（無くて Windows でなければ rc≠0）・
  `dir-ok`（置くフォルダが `unzip.exe`・`zipinfo.exe`・`*.dll` だけなら通る）・`dir-extra-exe`（`sed.exe` を足すと落ちる）。
  `--self-test` は Linux（python3 と yaml がある）で走り、実行環境の Windows の機能（`pacman`・`cygpath`）を呼ばない。
  検証: `bash -c 'out=$(tools/release/windows-unzip.sh --self-test 2>&1) || { printf "%s\n" "$out"; exit 1; }; for c in workflow-ok step-missing step-moved shell-missing fake-unzip-present no-unzip-not-windows dir-ok dir-extra-exe; do grep -qxF "self-test: $c ok" <<<"$out" || { echo "自己試験の場合が無い: $c"; exit 1; }; done'` rc=0
- [x] 1.2 Linux で、`unzip` と `zipinfo` が使えるときは入れずに rc=0 で終わり、見つけた場所をログに出し、`GITHUB_PATH` に何も書かないことを確かめる（D3）。
  検証: `bash -c 'd=$(mktemp -d) || exit 1; trap "rm -rf $d" EXIT; out=$(GITHUB_PATH="$d/gp" tools/release/windows-unzip.sh 2>&1); rc=$?; printf "%s\n" "$out"; test "$rc" -eq 0 && grep -qF "$(command -v unzip)" <<<"$out" && grep -qF "$(command -v zipinfo)" <<<"$out" && ! test -s "$d/gp"'` rc=0
- [x] 1.3 `ci.yml` の `chain` の job の `- run: ./tools/release/windows-build-key.sh --check-workflow` の行の後に
  `- run: ./tools/release/windows-unzip.sh --self-test && ./tools/release/windows-unzip.sh --check-workflows` を 1 行足す。
  検証: `bash -c 'awk "/^  chain:/{f=1;next} f&&/^  [A-Za-z0-9_-]+:/{f=0} f" .github/workflows/ci.yml | grep -qxF -- "      - run: ./tools/release/windows-unzip.sh --self-test && ./tools/release/windows-unzip.sh --check-workflows"'` rc=0

## Task 2: Windows の job 4 つで unzip を用意し、number.yml の守りにスクリプトを足す

- [x] 2.1 `ci.yml` の `package-windows`・`install-windows`、`number.yml` の `build-windows`、`nightly.yml` の `package-windows` の、最初の `actions/checkout` の直後に
  `- run: tools/release/windows-unzip.sh`（`shell: bash`）の step を置く。`tools/release/check-guards.sh` の `ALLOWED_CMDS` に `tools/release/windows-unzip.sh` を足す（ほかは変えない）。
  1 本目は、base の 3 つの workflow（step を足す前）を `--check-workflows` が rc=1 で落とし、4 つの job の名前を出すことを見る（直す前に落ちる側）。
  4 本目は、`check-guards.sh` の差分が `ALLOWED_CMDS` にこの名前 1 つを足しただけであることを見る（禁止の語・使ってよい action・ほかの規則を変えていない）。
  検証: `bash -c 'b=$(git merge-base origin/main HEAD) || exit 1; d=$(mktemp -d) || exit 1; trap "rm -rf $d" EXIT; mkdir -p "$d/.github/workflows"; for f in ci number nightly; do git show "$b:.github/workflows/$f.yml" > "$d/.github/workflows/$f.yml" || exit 1; done; out=$(tools/release/windows-unzip.sh --check-workflows "$d" 2>&1); rc=$?; printf "%s\n" "$out"; test "$rc" -eq 1 || exit 1; for j in package-windows install-windows build-windows; do grep -qF "$j" <<<"$out" || exit 1; done'` rc=0
  検証: `tools/release/windows-unzip.sh --check-workflows` rc=0
  検証: `bash -c 'tools/release/check-guards.sh workflows && tools/release/check-guards.sh --self-test'` rc=0
  検証: `python3 -c 'import re,subprocess as s;b=s.run(["git","merge-base","origin/main","HEAD"],capture_output=True,text=True,check=True).stdout.strip();old=s.run(["git","show",b+":tools/release/check-guards.sh"],capture_output=True,text=True,check=True).stdout;new=open("tools/release/check-guards.sh",encoding="utf-8").read();R=re.compile(r"ALLOWED_CMDS = \{[^}]*\}");mo,mn=R.search(old),R.search(new);assert mo and mn,"ALLOWED_CMDS が無い";assert R.sub("X",old,1)==R.sub("X",new,1),"ALLOWED_CMDS の外が変わった";Q=re.compile(r"\x22([^\x22]*)\x22");so,sn=set(Q.findall(mo.group())),set(Q.findall(mn.group()));assert sn==so|{"tools/release/windows-unzip.sh"} and len(sn)==len(so)+1,"足した語が違う: %s" % sorted(sn^so)'` rc=0
- [x] 2.2 workflow の形を見るほかの検査が今と同じに通ることを確かめる（CI の `chain` の job と同じもの）。
  検証: `bash -c 'set -e; tools/release/windows-build-key.sh --self-test; tools/release/windows-build-key.sh --check-workflow; tools/release/pgsql-prev-lock.sh --self-test; tools/release/pgsql-prev-lock.sh check-workflow; tools/check-ci-ch14-step.sh; tools/check-ci-ch32-concurrency.sh --self-test; tools/check-ci-ch32-concurrency.sh; tools/check-tmp-hygiene.sh --self-test; tools/check-tmp-hygiene.sh'` rc=0
- [x] 2.3 workflow の差分が足した step と行だけであることを確かめる（既存の step も、workflow の上の段の `on`・`env`・`permissions`・`concurrency`・`defaults` も変えていない）。
  3 つの workflow を YAML として読み、`windows-unzip.sh` を含む step を除いた文書全体が base と同じこと、用意の step を持つ job がちょうど 4 つで、
  どれも最初の `actions/checkout` の次の step が `run: tools/release/windows-unzip.sh`・`shell: bash` であることを見る。
  検証: `python3 -c 'import subprocess as s,yaml;b=s.run(["git","merge-base","origin/main","HEAD"],capture_output=True,text=True,check=True).stdout.strip();N=("ci","number","nightly");drop=lambda st:[x for x in st if "windows-unzip.sh" not in str(x.get("run",""))];norm=lambda d:dict(d,jobs={k:(dict(v,steps=drop(v.get("steps") or [])) if isinstance(v,dict) else v) for k,v in d["jobs"].items()});D={n:yaml.safe_load(open(".github/workflows/%s.yml" % n,encoding="utf-8")) for n in N};bad=[n for n in N if norm(yaml.safe_load(s.run(["git","show","%s:.github/workflows/%s.yml" % (b,n)],capture_output=True,text=True,check=True).stdout))!=norm(D[n])];assert not bad,"windows-unzip.sh の step の外が変わった: %s" % bad;W={("ci","package-windows"),("ci","install-windows"),("number","build-windows"),("nightly","package-windows")};found={(n,k) for n in N for k,j in D[n]["jobs"].items() for x in (j.get("steps") or []) if str(x.get("run","")).strip()=="tools/release/windows-unzip.sh"};assert found==W,"用意の step を持つ job が違う: %s" % sorted(found^W);nxt=lambda st:st[1+next(i for i,x in enumerate(st) if str(x.get("uses","")).startswith("actions/checkout"))];off=[w for w in sorted(W) if not (str(nxt(D[w[0]]["jobs"][w[1]]["steps"]).get("run","")).strip()=="tools/release/windows-unzip.sh" and nxt(D[w[0]]["jobs"][w[1]]["steps"]).get("shell")=="bash")];assert not off,"checkout の直後に shell: bash の用意の step が無い: %s" % off'` rc=0
- [x] 2.4 触ったファイルが Global Constraints の中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る）。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(tools/release/windows-unzip\.sh|tools/release/check-guards\.sh|\.github/workflows/(ci|number|nightly)\.yml|docs/changes/CH40\.md|openspec/changes/ch40-windows-ci-unzip/|docs/briefs/CH40|\.superpowers/|$)"'` rc=0

## 人間の確認待ち

- [ ] 3.1 この change の PR の CI（`gh pr checks` で run の番号を引く）で、`package-windows`・`install-windows`・`package-artifacts`（配布物の中身を見る `check-artifacts.sh`）が緑になり、
  `package-windows` のログの `windows-unzip.sh` の step に、`objdump` で DLL を調べられた記録、Git Bash の形の場所での probe の成功、入れた `unzip` の版（または見つけた場所）と、置いたフォルダの DLL を含む中身の一覧（`*.exe` は `unzip.exe`・`zipinfo.exe` だけ）が出ている
  （design D2 の仮を確かめる。落ちたら D2 の反転条件の症状に沿って替え、run の番号を D2 に書き足す）。AI が CI の記録で確かめる。済みの条件:
  `gh run view <run> --json jobs --jq '[.jobs[]|select(.name=="package-windows" or .name=="install-windows" or .name=="package-artifacts")|.conclusion]|(length==3 and all(.=="success"))'` が `true`、
  かつ `gh run view <run> --log --job <package-windows の job の id> | grep -E 'UnZip|Info-ZIP'` が 1 行以上。
  > 物理: deploy
- [ ] 3.2 merge の後、main の push の CI の run で `package-windows`・`install-windows`・`package-artifacts` が緑になり（3.1 と同じ `--jq` が `true`）、
  続く `number.yml` の run（`gh run list --workflow number.yml --limit 1`）で `build-windows` が `success`、番号付きの組み立てが下書きのリリースに置かれる
  （`gh release list` にその番号の下書きがある）。AI が main の CI と `number.yml` の run の記録で確かめる。
  > 物理: deploy
