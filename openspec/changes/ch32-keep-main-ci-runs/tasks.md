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
  workflow の単位の `concurrency` が辞書で、`group` が design D1（仮）の字面と完全に一致し、`cancel-in-progress` が `true`。`jobs` のどの job も `concurrency` を持たない。
  `--self-test`: 本物の ci.yml の `concurrency` を D1 の字面に置き換えた写し（良い写し）で rc=0 になり、次の 5 つの崩した写しでどれも rc≠0 になることを確かめる
  （spec の Scenario「同時実行の組の形が崩れた CI の定義では、検査が落ちる」。崩した写しが良い写しと同じなら、その時点で落ちる）:
  `ref-only`（`group: ci-${{ github.ref }}`。今の形）・`ref-no-cancel`（`group: ci-${{ github.ref }}` と `cancel-in-progress: false`）・`sha-for-all`（`group: ci-${{ github.sha }}`）・`no-concurrency`（`concurrency` の塊を消す）・`job-concurrency`（`chain` の job に `concurrency: { group: x, cancel-in-progress: true }` を足す）。
  各 Scenario の前に `echo "== Scenario: <名前>"` を出す（`// Scenario:` の印。bash は echo）。知らない引数は使い方を出して rc=2。
  自己試験は本物の ci.yml の今の `concurrency` に依らずに通る（良い写しを自分で作る）。
  検証: `tools/check-ci-ch32-concurrency.sh --self-test` rc=0
- [ ] 1.2 **ci.yml を直す前に** `scripts/verify-run 1.2` を走らせ、**FAIL を記録する**（必須。今の ci.yml は `group: ci-${{ github.ref }}` なので落ちる。ログの失敗が組の字面の不一致であること —— 台本の誤りでないこと —— を自分で確かめる）。
  その後 Global Constraints の (a) のとおり ci.yml の `group` の行を置き換え、`scripts/verify-run 1.2` で PASS を記録する。
  検証: `tools/check-ci-ch32-concurrency.sh` rc=0
- [ ] 1.3 Global Constraints の (b) のとおり、`chain` の job から検査を呼ぶ行をちょうど 1 つ足す。
  検証: `bash -c 'test "$(awk "/^  chain:/{c=1;next} c&&/^  [A-Za-z0-9_-]+:/{exit} c" .github/workflows/ci.yml | grep -Fxc "      - run: ./tools/check-ci-ch32-concurrency.sh --self-test && ./tools/check-ci-ch32-concurrency.sh")" -eq 1'` rc=0

## Task 2: CI の定義を読む既存の検査が今と同じに通る

- [ ] 2.1 ci.yml を読む既存の検査が、直した ci.yml でも通ることを確かめる（依存の検査の配線・Windows の組み立ての鍵・前の lock の形・番号付けと配る組み立ての守り・ADR の chain の行・CH14 の段・一時フォルダの配線）。
  検証: `bash -c 'set -e; tools/check-vulns-wiring.sh --self-test; tools/check-vulns-wiring.sh; tools/release/windows-build-key.sh --check-workflow; tools/release/pgsql-prev-lock.sh check-workflow; tools/release/check-guards.sh --self-test; tools/release/check-guards.sh workflows; tools/check-adr.sh --self-test; tools/check-adr.sh; tools/check-ci-ch14-step.sh; tools/check-tmp-hygiene.sh; tools/tmp-leak-check.sh --self-test'` rc=0
- [ ] 2.2 ci.yml が YAML として読め、`on`・`permissions`・job の名前の並び・各 job の段の数が base と同じで、段が 1 つ増えたのは `chain` だけであることを確かめる。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; git show "$base:.github/workflows/ci.yml" > "$TMPDIR/base-ci.yml" || exit 1; python3 -c "
import yaml,sys
a=yaml.safe_load(open(sys.argv[1]));b=yaml.safe_load(open(\".github/workflows/ci.yml\"))
on=lambda d:d.get(\"on\",d.get(True))
assert on(a)==on(b) and a[\"permissions\"]==b[\"permissions\"]
assert list(a[\"jobs\"])==list(b[\"jobs\"])
for k in a[\"jobs\"]:
  n=len(a[\"jobs\"][k].get(\"steps\",[])); m=len(b[\"jobs\"][k].get(\"steps\",[]))
  assert m==n+(1 if k==\"chain\" else 0),(k,n,m)
  assert {x:y for x,y in a[\"jobs\"][k].items() if x!=\"steps\"}=={x:y for x,y in b[\"jobs\"][k].items() if x!=\"steps\"},k
" "$TMPDIR/base-ci.yml"'` rc=0

## Task 3: 触ったのが予定のパスだけであることを確かめる

- [ ] 3.1 この change が触ったファイルが予定のパスの中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る。`git` が落ちたら落ちる。完了の判定 5）。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(\.github/workflows/ci\.yml|tools/check-ci-ch32-concurrency\.sh|docs/changes/CH32\.md|openspec/changes/ch32-keep-main-ci-runs/|docs/briefs/CH32|\.superpowers/|$)"'` rc=0

## 人間の確認待ち

- [ ] 4.1 確認バッチで本人に聞く（main の上でしか見えないもの。merge の後に見る）:
  (1) この change の merge の後、main に続けて 2 つ以上の push が来たとき（例: 製品に触れる merge の数分後に archive の文書だけの merge）、前の push の CI の run が `cancelled` でなく最後まで走って終わったか
  （Actions の ci の一覧で、main の push の run の結論を見る。続く push が無かったら「観測できなかった」と答える）。
  (2) 製品に触れる merge（この change の merge 自身も製品に数える。premises P5）の main の run が成功した後に、配布元に `build-*` の印が付いたか。
  付いていなければ、番号付け（number の workflow）の run が走ったか・何で終わったかを書く（(2) が付かないのは、番号付けの組み立ての側の別の不具合のこともある。design D2 の反転条件の材料）
