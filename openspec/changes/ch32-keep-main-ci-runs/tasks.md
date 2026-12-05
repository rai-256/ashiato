# CH32 実装タスク — main の CI を後の push で取り消さない

読む順: `proposal.md` → `design.md` → `specs/distribution/spec.md` → このファイル → `docs/changes/CH32.md`（依頼の逐語・壊してはいけないもの・完了の判定）→ `premises.md` → `CLAUDE.md`。

軽い路（`lane.json` の `reason: same`）。正典の Requirement は足すだけ（ADDED）で、既存の Requirement と Scenario は変えない。
実装の後に、実際の diff が予定のパスの中にあることを機械が見る（外に触れると通常の路へ昇格する）。

## Global Constraints

- **触ってよいのは `.github/workflows/ci.yml`・`tools/check-ci-ch32-concurrency.sh`（新しく置く）・`docs/changes/CH32.md`・`openspec/changes/ch32-keep-main-ci-runs/**` だけ**（`lane.json` の予定のパスの中。グラフが置く `docs/briefs/CH32*` と `.superpowers/` は数えない）。
  `tools/release/**`（`version.sh`・`changes.sh`・`check-guards.sh` を含む）・`.github/workflows/number.yml` ほかの workflow・`openspec/specs/`・`docs/testing.md`・製品のコード・`AGENTS.md`・`CLAUDE.md`・`.harness2` には触れない。
  ほかに直したいものに気付いても直さず、PR 本文に挙げる
- **ci.yml で変えるのは 2 か所だけ**: (a) workflow の単位の `concurrency` の `group` の行を design D1（仮）の字面
  `  group: ${{ github.event_name == 'push' && format('ci-push-{0}', github.sha) || format('ci-{0}', github.ref) }}` に置き換える（`cancel-in-progress: true` の行と、その上の注記の行は残す。注記は「main への push は commit ごとの組で取り消さない（CH32）」を足してよい）。
  (b) `chain` の job の `- run: ./tools/check-version.sh` の行の直後に `      - run: ./tools/check-ci-ch32-concurrency.sh --self-test && ./tools/check-ci-ch32-concurrency.sh` を 1 行足す。
  `on`・`permissions`・ほかの job・ほかの段・段の順は変えない。job の単位の `concurrency` を足さない
- 依頼の (2)（`tools/release/version.sh` の、印が無い間の比べる起点の見直し）はしない（design D2（仮））。`version.sh` の自己試験も足さない
- 検査の台本は bash（`set -euo pipefail`）で、YAML は `python3` の `yaml` で読む（`tools/check-ci-ch14-step.sh` と同じ）。偽の CI の定義の写しは `mktemp -d` の中に置き、`trap` で消す（`tools/release/check-guards.sh` の偽の root と同じ書き方。読む先の root を環境変数 `CHECK_CI_CH32_ROOT` で替えられるようにする）

## Task 1: main への push の CI を commit ごとの組にし、その形を検査で固定する

- [ ] 1.1 `tools/check-ci-ch32-concurrency.sh` を置く（実行権を付ける）。
  引数なし: `${CHECK_CI_CH32_ROOT:-<repo の根>}/.github/workflows/ci.yml` を読み、次を全部満たせば rc=0、どれか欠ければ理由を標準エラーに出して rc=1:
  (i) workflow の単位の `concurrency` が辞書で、`group` が design D1（仮）の字面と完全に一致する。(ii) `cancel-in-progress` が `true`（group とは別に比べる）。
  (iii) `jobs` のどの job も `concurrency` を持たない。(iv) `chain` の job の `steps` に `run` が `./tools/check-ci-ch32-concurrency.sh --self-test && ./tools/check-ci-ch32-concurrency.sh` の段がちょうど 1 つあり、それが `run` が `./tools/check-version.sh` の段のすぐ次にある。
  引数なしの動き方は、(i)〜(iv) を確かめる前に順に `echo "== Scenario: main への push の run は commit ごとの組に入る"`・`== Scenario: PR の run は ref ごとの組で、後の push が来れば取り消される`・`== Scenario: job は自分の同時実行の組を持たない`・`== Scenario: 毎回走る job が、形の検査とその自己試験を呼ぶ`、最後に `== Scenario: repo の CI の定義で検査が通る` を出す（`// Scenario:` の印。bash は echo）。
  `--self-test`: 本物の ci.yml の `concurrency` を D1 の字面に置き換え、`chain` に (iv) の段を置いた写し（良い写し）で rc=0 になり、次の 7 つの崩した写しでどれも rc≠0 になることを確かめる。
  始めに `echo "== Scenario: 同時実行の組の形が崩れた CI の定義では、検査が落ちる"` を出す（この Scenario の印は `--self-test` だけが出す）。崩した写しが良い写しと同じなら、その時点で落ちる:
  `ref-only`（`group: ci-${{ github.ref }}`。直す前の形）・`ref-no-cancel`（`group: ci-${{ github.ref }}` と `cancel-in-progress: false`）・`d1-no-cancel`（D1 の字面のまま `cancel-in-progress: false`。(ii) だけで落ちる）・`sha-for-all`（`group: ci-${{ github.sha }}`）・`no-concurrency`（`concurrency` の塊を消す）・`job-concurrency`（`chain` の job に `concurrency: { group: x, cancel-in-progress: true }` を足す）・`no-chain-call`（`chain` から (iv) の段を消す）。
  知らない引数は使い方を出して rc=2。自己試験は本物の ci.yml の今の `concurrency` と `chain` の段に依らずに通る（良い写しを自分で作る）。
  検証: `tools/check-ci-ch32-concurrency.sh --self-test` rc=0
- [ ] 1.2 **ci.yml を直す前に** `scripts/verify-run 1.2` を走らせ、**FAIL を記録する**（必須。今の ci.yml は `group: ci-${{ github.ref }}` で、`chain` に (iv) の段も無いので落ちる。ログの失敗が組の字面の不一致であること —— スクリプトの誤りでないこと —— を自分で確かめる）。
  その後 Global Constraints の (a)・(b) のとおり ci.yml の `group` の行を置き換え、`chain` に段を 1 つ足し、`scripts/verify-run 1.2` で PASS を記録する。
  検証: `tools/check-ci-ch32-concurrency.sh` rc=0
- [ ] 1.3 `chain` の job から検査を呼ぶ行がちょうど 1 つであることを、検査のスクリプトとは別に確かめる。
  検証: `bash -c 'test "$(awk "/^  chain:/{c=1;next} c&&/^  [A-Za-z0-9_-]+:/{exit} c" .github/workflows/ci.yml | grep -Fxc "      - run: ./tools/check-ci-ch32-concurrency.sh --self-test && ./tools/check-ci-ch32-concurrency.sh")" -eq 1'` rc=0

## Task 2: CI の定義を読む既存の検査が今と同じに通る

- [ ] 2.1 ci.yml を読む既存の検査が、直した ci.yml でも通ることを確かめる（依存の検査の配線・Windows の組み立ての鍵・前の lock の形・番号付けと配る組み立ての守り・ADR の chain の行・CH14 の段・一時フォルダの配線）。
  検証: `bash -c 'set -e; tools/check-vulns-wiring.sh --self-test; tools/check-vulns-wiring.sh; tools/release/windows-build-key.sh --check-workflow; tools/release/pgsql-prev-lock.sh check-workflow; tools/release/check-guards.sh --self-test; tools/release/check-guards.sh workflows; tools/check-adr.sh --self-test; tools/check-adr.sh; tools/check-ci-ch14-step.sh; tools/check-tmp-hygiene.sh; tools/tmp-leak-check.sh --self-test'` rc=0
- [ ] 2.2 ci.yml が YAML として読め、base と比べて違うのは workflow の単位の `concurrency` と、`chain` の job に足した 1 段だけであることを確かめる（完了の判定 4）。
  最上位のキーの集合と、`concurrency` と `jobs` のほかの値・job の名前の並び・`chain` のほかの job の全部・`chain` の `steps` のほかのキーが base と同じで、
  `chain` の `steps` は base の `steps` に 1 段を足したもの、その段は `./tools/check-version.sh` の段のすぐ次にある。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; git show "$base:.github/workflows/ci.yml" > "$TMPDIR/base-ci.yml" || exit 1; python3 -c "
import yaml,sys
a=yaml.safe_load(open(sys.argv[1]));b=yaml.safe_load(open(\".github/workflows/ci.yml\"))
assert set(a)==set(b),(set(a)^set(b))
for k in a:
  if k not in (\"concurrency\",\"jobs\"): assert a[k]==b[k],k
assert list(a[\"jobs\"])==list(b[\"jobs\"])
for k in a[\"jobs\"]:
  if k!=\"chain\": assert a[\"jobs\"][k]==b[\"jobs\"][k],k
ja=a[\"jobs\"][\"chain\"];jb=b[\"jobs\"][\"chain\"]
assert {x:y for x,y in ja.items() if x!=\"steps\"}=={x:y for x,y in jb.items() if x!=\"steps\"}
sa=ja[\"steps\"];sb=jb[\"steps\"]
cmd=\"./tools/check-ci-ch32-concurrency.sh --self-test && ./tools/check-ci-ch32-concurrency.sh\"
i=[n for n,x in enumerate(sb) if x.get(\"run\")==cmd]
assert len(i)==1,i
i=i[0]
assert sb[:i]+sb[i+1:]==sa
assert i>0 and sb[i-1].get(\"run\")==\"./tools/check-version.sh\"
" "$TMPDIR/base-ci.yml"'` rc=0

## Task 3: 触ったのが予定のパスだけであることを確かめる

- [ ] 3.1 この change が触ったファイルが予定のパスの中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る。`git` が落ちたら落ちる。完了の判定 5）。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(\.github/workflows/ci\.yml|tools/check-ci-ch32-concurrency\.sh|docs/changes/CH32\.md|openspec/changes/ch32-keep-main-ci-runs/|docs/briefs/CH32|\.superpowers/|$)"'` rc=0

## 人間の確認待ち

- [ ] 4.1 確認バッチで本人に聞く（main の上でしか見えないもの。merge の後に見る）:
  (1) この change の merge の後、main に続けて 2 つ以上の push が来たとき（例: 製品に触れる merge の数分後に archive の文書だけの merge）、前の push の CI の run が `cancelled` でなく最後まで走って終わったか
  （Actions の ci の一覧で、main の push の run の結論を見る。あわせて、後の push の run が前の run の終わりを待たずに始まったか —— 後の run の開始の時刻が前の run の終了の時刻より前か —— を見る。続く push が無かったら「観測できなかった」と答える）。
  (2) 製品に触れる merge（この change の merge 自身も製品に数える。premises P5）の main の run が成功した後に、配布元に `build-*` の印が付いたか。
  付いていなければ、番号付け（number の workflow）の run が走ったか・何で終わったかを書く（(2) が付かないのは、番号付けの組み立ての側の別の不具合のこともある。design D2 の反転条件の材料）
