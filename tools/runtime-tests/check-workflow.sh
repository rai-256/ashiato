#!/usr/bin/env bash
# CH46 D11: 夜間の実行時試験の workflow の形を確かめる。
# 行の字面でなく YAML として読み、権限・起動・job の条件と依存・試験の終了コードの受け渡しを見る（review/code.md R10）。
set -Eeuo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)

die() {
  echo "check-workflow: $*" >&2
  exit 1
}

check_workflow() {
  local workflow=$1
  [[ -f "$workflow" ]] || die "workflow が無い: $workflow"
  command -v python3 >/dev/null || die 'python3 が無い'
  python3 - "$workflow" <<'PY' || exit 1
import re, sys
try:
    import yaml
except ImportError:
    print("check-workflow: python3 の yaml が無い", file=sys.stderr); sys.exit(1)

path = sys.argv[1]
errors = []
def need(cond, msg):
    if not cond:
        errors.append(msg)

class Loader(yaml.SafeLoader):
    pass
# `on:` を真偽値に読ませない
Loader.yaml_implicit_resolvers = {k: [r for r in v if r[0] != "tag:yaml.org,2002:bool"]
                                  for k, v in yaml.SafeLoader.yaml_implicit_resolvers.items()}
try:
    wf = yaml.load(open(path, encoding="utf-8"), Loader=Loader)
except yaml.YAMLError as e:
    print(f"check-workflow: YAML として読めない: {e}", file=sys.stderr); sys.exit(1)
if not isinstance(wf, dict):
    print("check-workflow: workflow の形が違う", file=sys.stderr); sys.exit(1)

need(wf.get("name") == "runtime-nightly", "workflow 名が違う")
on = wf.get("on") or {}
need(isinstance(on, dict), "起動（on）が無い")
on = on if isinstance(on, dict) else {}
need([c.get("cron") for c in (on.get("schedule") or []) if isinstance(c, dict)] == ["0 16 * * *"], "schedule の cron が違う")
pr = on.get("pull_request") or {}
need(isinstance(pr, dict) and set(pr.get("paths") or []) == {"tools/runtime-tests/**", ".github/workflows/runtime-nightly.yml"},
     "pull_request の paths が違う")
push = on.get("push") or {}
need(isinstance(push, dict) and (push.get("branches") or []) == ["runtime-check/**"], "push の branch が違う")
# 全体の権限は contents: read だけ（issues: write は issues の job にだけ置く）
need(wf.get("permissions") == {"contents": "read"}, "全体の権限が contents: read だけでない")

jobs = wf.get("jobs") or {}
tests = {"volume-pc": ("ubuntu-24.04", 60, "tools/runtime-tests/volume-pc.sh"),
         "volume-android": ("ubuntu-24.04", 180, "tools/runtime-tests/volume-android.sh"),
         "volume-android-reach": ("ubuntu-24.04", 60, "tools/runtime-tests/volume-android.sh --rows 2000"),
         "crash-restart": ("windows-latest", 90, "tools/runtime-tests/crash-restart.sh")}
need(set(jobs) == set(tests) | {"issues"}, f"job の並びが違う: {sorted(jobs)}")

def step_texts(job):
    out = []
    for st in job.get("steps") or []:
        if not isinstance(st, dict):
            continue
        out.append(str(st.get("run") or ""))
        w = st.get("with") or {}
        if isinstance(w, dict):
            out.append(str(w.get("script") or ""))
    return out

for name, (runner, minutes, script) in tests.items():
    job = jobs.get(name)
    if not isinstance(job, dict):
        errors.append(f"job が無い: {name}"); continue
    need(job.get("runs-on") == runner, f"{name} が {runner} でない")
    need(job.get("timeout-minutes") == minutes, f"{name} の timeout が {minutes} 分でない")
    # 試験の job は条件で飛ばさず、ほかの job（nightly の plan など）を待たない
    need("if" not in job, f"{name} に job の条件（if）がある")
    need("needs" not in job, f"{name} がほかの job に依存している（needs）")
    need("permissions" not in job, f"{name} に job の権限がある")
    texts = step_texts(job)
    body = "\n".join(texts)
    need(script in body, f"{name} が {script} を呼ばない")
    # 試験の終了コードをそのまま rc のファイルに渡す（rc=0 で上書きしない）
    calls = [t for t in texts if script in t]
    ok = False
    for t in calls:
        after = t.split(script, 1)[1]
        m = re.search(r"rc=(\$\?|\$\{PIPESTATUS\[0\]\})", after)
        if m and not re.search(r"\brc=(?!\$\?|\$\{PIPESTATUS)", after[:m.start()] + after[m.end():]):
            ok = "printf" in after and '"$rc"' in after
    need(ok, f"{name} が試験の終了コードをそのまま渡していない")
    need("report.sh stage" in body, f"{name} が落ちた段の名前を残さない")
    need("GITHUB_STEP_SUMMARY" in body and "xfail.sh list" in body, f"{name} の job summary に結果と xfail の表が無い")
    uses = [st.get("uses", "") for st in job.get("steps") or [] if isinstance(st, dict)]
    need(any(u.startswith("actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02") for u in uses),
         f"{name} が結果を artifact に残さない")

crash = "\n".join(step_texts(jobs.get("crash-restart") or {}))
need("tools/release/package.sh windows" in crash and "--test-build" in crash, "crash-restart が Windows の test-build を組まない")

issues = jobs.get("issues") or {}
need(set(issues.get("needs") or []) == set(tests), "issues の needs が 4 つの試験でない")
need(issues.get("if") == "always() && github.event_name == 'schedule'", "issues の schedule 条件が違う")
need(issues.get("permissions") == {"contents": "read", "issues": "write"}, "issues の権限が contents: read と issues: write でない")
ib = "\n".join(step_texts(issues))
need("report.sh" in ib and " failed " in ib and " not-run " in ib, "issues に failed と not-run の報告が無い")
need('"$stage"' in ib and "/stage" in ib and "nightly \"$url\"" not in ib, "issues が段の名前を試験の結果から渡さない")
for name in tests:
    need(f"runtime-results/{name}/rc" in ib, f"issues が {name} の結果を読まない")
uses = [st.get("uses", "") for st in issues.get("steps") or [] if isinstance(st, dict)]
need(sum(u.startswith("actions/download-artifact@d3f86a106a0bac45b974a628896c90dbdf5c8093") for u in uses) == len(tests),
     "issues が 4 つの試験の結果を取らない")

if errors:
    for e in errors:
        print(f"check-workflow: {e}", file=sys.stderr)
    sys.exit(1)
PY
}

self_test() {
  local work wf rc name
  work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-runtime-workflow-self.XXXXXX")
  trap 'rm -rf "$work"' RETURN
  wf="$root/.github/workflows/runtime-nightly.yml"

  echo '== Scenario: 夜間の組み立てが組まない夜も、夜間の実行時試験は走る'
  check_workflow "$wf"
  # 壊した workflow を 1 つずつ落とす（review/code.md R10）
  mutate() {
    local name=$1; shift
    python3 - "$wf" "$work/$name.yml" "$@" <<'PY'
import sys
src, dst, *pairs = sys.argv[1:]
s = open(src, encoding="utf-8").read()
for old, new in zip(pairs[::2], pairs[1::2]):
    assert old in s, old
    s = s.replace(old, new, 1)
open(dst, "w", encoding="utf-8").write(s)
PY
  }
  mutate missing-job '  volume-pc:
    runs-on: ubuntu-24.04' '  volume-pcx:
    runs-on: ubuntu-24.04'
  mutate if-false '  volume-pc:
    runs-on: ubuntu-24.04' '  volume-pc:
    if: false
    runs-on: ubuntu-24.04'
  mutate top-issues-write 'permissions:
  contents: read

jobs:' 'permissions:
  contents: read
  issues: write

jobs:'
  mutate needs-plan '  crash-restart:
    runs-on: windows-latest' '  crash-restart:
    needs:
      - plan
    runs-on: windows-latest'
  mutate rc-zero '          rc=$?
          set -e
          printf '"'"'%s\n'"'"' "$rc" >"$RUNNER_TEMP/runtime-volume-pc/rc"' '          rc=$?
          rc=0
          set -e
          printf '"'"'%s\n'"'"' "$rc" >"$RUNNER_TEMP/runtime-volume-pc/rc"'
  mutate fixed-stage 'failed "$stage" "$url"' 'failed nightly "$url"'
  mutate no-reach '--rows 2000 >' '>'
  for name in missing-job if-false top-issues-write needs-plan rc-zero fixed-stage no-reach; do
    rc=0
    (check_workflow "$work/$name.yml") >/dev/null 2>&1 || rc=$?
    [[ "$rc" != 0 ]] || die "--self-test が壊した workflow（$name）を通した"
  done
  echo 'OK: runtime workflow self-test'
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then
  self_test
elif [[ $# == 1 ]]; then
  check_workflow "$1"
else
  echo "使い方: $0 <workflow> | --self-test" >&2
  exit 2
fi
