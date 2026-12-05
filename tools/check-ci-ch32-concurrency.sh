#!/usr/bin/env bash
# CH32: main への push の CI は commit ごとの組、PR は ref ごとの組（design D1（仮））。その形が崩れていないかを見る。
#   引数なし      : ${CHECK_CI_CH32_ROOT:-<repo の根>}/.github/workflows/ci.yml を読んで形を確かめる
#   --self-test   : 同じ ci.yml（${CHECK_CI_CH32_ROOT:-<repo の根>}）から写しを作り、良い写しで通り、崩した 7 つの写しで落ちることを確かめる
# 式は解釈せず、字面の一致だけを見る。
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
root="${CHECK_CI_CH32_ROOT:-$here}"

# 良い写しの字面（D1（仮））
GROUP="\${{ github.event_name == 'push' && format('ci-push-{0}', github.sha) || format('ci-{0}', github.ref) }}"
CALL="./tools/check-ci-ch32-concurrency.sh --self-test && ./tools/check-ci-ch32-concurrency.sh"
export GROUP CALL

check() { # $1 = ci.yml のパス。欠けた理由を標準エラーに出して rc=1
  python3 - "$1" <<'PY'
import os, sys, yaml
path = sys.argv[1]
group, call = os.environ["GROUP"], os.environ["CALL"]
doc = yaml.safe_load(open(path, encoding="utf-8"))
errs = []
c = doc.get("concurrency")
if not isinstance(c, dict):
    errs.append("(i) workflow の concurrency が辞書でない")
    c = {}
if c.get("group") != group:
    errs.append("(i) concurrency.group が D1 の字面と一致しない: %r" % (c.get("group"),))
if c.get("cancel-in-progress") is not True:
    errs.append("(ii) cancel-in-progress が true でない: %r" % (c.get("cancel-in-progress"),))
jobs = doc.get("jobs") or {}
for name, j in jobs.items():
    if isinstance(j, dict) and "concurrency" in j:
        errs.append("(iii) job %s が concurrency を持つ" % name)
steps = (jobs.get("chain") or {}).get("steps") or []
runs = [s.get("run") if isinstance(s, dict) else None for s in steps]
hits = [i for i, r in enumerate(runs) if r is not None and r.strip() == call]
if len(hits) != 1:
    errs.append("(iv) chain に検査を呼ぶ段が %d 個ある（ちょうど 1 つが要る）" % len(hits))
else:
    i = hits[0]
    if i == 0 or (runs[i - 1] or "").strip() != "./tools/check-version.sh":
        errs.append("(iv) 検査の段が ./tools/check-version.sh の段のすぐ次にない")
for e in errs:
    print(e, file=sys.stderr)
sys.exit(1 if errs else 0)
PY
}

make_copy() { # $1 = 元の ci.yml, $2 = 出力先, $3 = 崩し方（good も）
  python3 - "$1" "$2" "$3" <<'PY'
import os, sys, yaml
src, dst, mode = sys.argv[1:4]
group, call = os.environ["GROUP"], os.environ["CALL"]
doc = yaml.safe_load(open(src, encoding="utf-8"))
steps = doc["jobs"]["chain"]["steps"]
steps[:] = [s for s in steps if s.get("run") != call]
i = next((n for n, s in enumerate(steps) if s.get("run") == "./tools/check-version.sh"), None)
if i is None:
    sys.exit("自己試験: %s の chain に ./tools/check-version.sh の段が無い（検査の段を置く場所が決まらない）" % src)
steps.insert(i + 1, {"run": call})
doc["concurrency"] = {"group": group, "cancel-in-progress": True}
ref = "ci-${{ github.ref }}"
if mode == "ref-only": doc["concurrency"] = {"group": ref, "cancel-in-progress": True}
elif mode == "ref-no-cancel": doc["concurrency"] = {"group": ref, "cancel-in-progress": False}
elif mode == "d1-no-cancel": doc["concurrency"]["cancel-in-progress"] = False
elif mode == "sha-for-all": doc["concurrency"] = {"group": "ci-${{ github.sha }}", "cancel-in-progress": True}
elif mode == "no-concurrency": del doc["concurrency"]
elif mode == "job-concurrency": doc["jobs"]["chain"]["concurrency"] = {"group": "x", "cancel-in-progress": True}
elif mode == "no-chain-call": del steps[i + 1]
elif mode != "good": sys.exit("unknown mode " + mode)
yaml.safe_dump(doc, open(dst, "w", encoding="utf-8"), allow_unicode=True, sort_keys=False)
PY
}

case "${1:-}" in
  "")
    f="$root/.github/workflows/ci.yml"
    echo "== Scenario: main への push の run は commit ごとの組に入る"
    echo "== Scenario: PR の run は ref ごとの組で、後の push が来れば取り消される"
    echo "== Scenario: job は自分の同時実行の組を持たない"
    echo "== Scenario: 毎回走る job が、形の検査とその自己試験を呼ぶ"
    echo "== Scenario: repo の CI の定義で検査が通る"
    check "$f"
    ;;
  --self-test)
    echo "== Scenario: 同時実行の組の形が崩れた CI の定義では、検査が落ちる"
    work="$(mktemp -d "${TMPDIR:-/tmp}/check-ci-ch32.XXXXXX")"
    trap "rm -rf '$work'" EXIT
    src="$root/.github/workflows/ci.yml"
    make_copy "$src" "$work/good.yml" good
    check "$work/good.yml" || { echo "自己試験: 良い写しで落ちた" >&2; exit 1; }
    for m in ref-only ref-no-cancel d1-no-cancel sha-for-all no-concurrency job-concurrency no-chain-call; do
      make_copy "$src" "$work/$m.yml" "$m"
      cmp -s "$work/good.yml" "$work/$m.yml" && { echo "自己試験: 崩した写し $m が良い写しと同じ" >&2; exit 1; }
      if check "$work/$m.yml" 2>/dev/null; then echo "自己試験: 崩した写し $m で通った" >&2; exit 1; fi
    done
    echo "自己試験 OK"
    ;;
  *)
    echo "使い方: $0 [--self-test]" >&2; exit 2 ;;
esac
