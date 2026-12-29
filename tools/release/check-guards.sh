#!/usr/bin/env bash
set -euo pipefail

root="${CHECK_GUARDS_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)}"
. "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/log-text.sh"
# log-text.sh の、注記でない行の全部（workflows が見る）
LOG_TEXT_LINES="$(cat <<'EOF'
log_text() { LC_ALL=C sed -u -e 's/\r/ /g' -e ':again' -e 's/::/: :/g' -e 'tagain' -e 's/##\[/## [/g'; }
with_safe_stderr() { { "$@" 2>&1 1>&3 | log_text >&2; } 3>&1; }
EOF
)"
die() { echo "NG: $*" >&2; return 1; }
repo="${GITHUB_REPOSITORY:-rai-256/ashiato2}"

# 有効なルールセットの詳細を 1 つの JSON の並びで返す（既定は印の物。all なら枝の物も）
ruleset_details() {
  local want="${1:-tag}" list id ids detail all=""
  list="$(gh api "repos/$repo/rulesets?per_page=100" 2>/dev/null)" || { die 'ルールセットの一覧を読めない'; return 1; }
  ids="$(python3 -I -c 'import json,sys
for r in json.load(sys.stdin):
    if (sys.argv[1] == "all" or r.get("target") == "tag") and r.get("enforcement") == "active":
        print(r["id"])' "$want" <<<"$list")" || { die 'ルールセットの一覧の形が違う'; return 1; }
  for id in $ids; do
    detail="$(gh api "repos/$repo/rulesets/$id" 2>/dev/null)" || { die "ルールセット $id を読めない"; return 1; }
    all+="${all:+,}$detail"
  done
  printf '[%s]' "$all"
}

# 印 v* と build-* の削除・付け替え・作成を拒むルールセットがあるか（D13。final review R4）。
# `rules/tags/<印>` の API は無いので、ルールセットの一覧と各ルールセットの詳細を読む。
# 数えるのは target=tag・enforcement=active のルールセットのうち、include に対象の印（か refs/tags/* ・~ALL）があり、exclude がその印に少しも当たらないもの。
# 印ごとに、当たるルールセットの規則を合わせて、deletion・update（または non_fast_forward）・creation がそろえば通る。
# 例外（bypass_actors）は workflow の token では返らないので、ここでは見ない（`owner` が本人の資格情報で見る）。
rules() {
  local details bad
  details="$(ruleset_details)" || return 1
  bad="$(python3 -I -c "$RULESET_LIB"'
for pat in PATTERNS:
    types = {t for r in ACTIVE if covers(r, pat) for t in kinds(r)}
    name = pat[len("refs/tags/"):]
    if "deletion" not in types: print("印 %s の削除を拒む規則が無い" % name)
    if not types & {"update", "non_fast_forward"}: print("印 %s の付け替えを拒む規則が無い" % name)
    if "creation" not in types: print("印 %s の作成を拒む規則が無い" % name)' <<<"$details")" || { die 'ルールセットの詳細の形が違う'; return 1; }
  [[ -z "$bad" ]] || { die "$bad"; return 1; }
}

# rules と owner が使う、ルールセットの読み方。covers は印の全部に当たるか、touches は一部にでも当たりうるか
RULESET_LIB='import json, re, sys
DETAILS = json.load(sys.stdin)
ACTIVE = [r for r in DETAILS if r.get("target") == "tag" and r.get("enforcement") == "active"]
PATTERNS = ("refs/tags/v*", "refs/tags/build-*")
def names(r, key): return ((r.get("conditions") or {}).get("ref_name") or {}).get(key) or []
def hits(given, pat):
    if given == "~ALL": return True
    head, target = re.split(r"[*?\[{\\]", given)[0], pat[:-1]
    return head.startswith(target) or (head != given and target.startswith(head))
def covers(r, pat): return any(p in ("~ALL", "refs/tags/*", pat) for p in names(r, "include")) and not any(hits(p, pat) for p in names(r, "exclude"))
def touches(r): return any(hits(p, pat) for p in names(r, "include") for pat in PATTERNS)
def kinds(r): return {rule.get("type", "") for rule in r.get("rules") or []}
'

# 本人が管理者の資格情報で手元から走らせる（D13）。印を作れるのが、Environment number に置いた 1 本のデプロイ鍵だけである事を見る:
# 1. v* と build-* の規則がそろい、例外があるのは「作成」だけを拒むルールで、その例外はデプロイ鍵だけ。削除・付け替えのルールには例外が無い。
#    枝（main など）のルールの例外にもデプロイ鍵がいない（いると、この鍵で枝も変えられる）
# 2. 書き込みできるデプロイ鍵は 1 本だけ（ルールの例外は、鍵の 1 本ずつでなくデプロイ鍵の全部に効く）
# 3. 鍵 ASHIATO_TAG_KEY は、枝 main だけに絞った Environment number だけにあり、repo 全体の Secret と別の Environment には無い
owner() {
  local details keys envs names name bad="" found
  rules || return 1
  environments || return 1
  details="$(ruleset_details all)" || return 1
  bad="$(python3 -I -c "$RULESET_LIB"'
for r in DETAILS:
    rid, types = r.get("id"), kinds(r)
    if r.get("target") != "tag":
        if any(a.get("actor_type") == "DeployKey" for a in r.get("bypass_actors") or []): print("ルールセット %s: 印でないルールの例外にデプロイ鍵がいる" % rid)
        continue
    if not touches(r): continue
    if r.get("bypass_actors") is None:
        print("ルールセット %s: 例外の一覧が読めない（管理者の資格情報で走らせる）" % rid); continue
    actors = r.get("bypass_actors") or []
    for a in actors:
        if a.get("actor_type") != "DeployKey" or a.get("bypass_mode") != "always":
            print("ルールセット %s: デプロイ鍵以外の例外 %s %s %s" % (rid, a.get("actor_type"), a.get("actor_id"), a.get("bypass_mode")))
    if actors and types != {"creation"}:
        print("ルールセット %s: 作成のほか（%s）を拒むルールに例外がある。作成だけのルールと、例外の無いルールに分ける" % (rid, "・".join(sorted(types - {"creation"})) or "規則なし"))
    if "creation" in types and not actors:
        print("ルールセット %s: 作成を拒むルールにデプロイ鍵の例外が無い（番号付けも印を作れない）" % rid)' <<<"$details")" || { die 'ルールセットの詳細の形が違う'; return 1; }
  [[ -z "$bad" ]] || { die "$bad"; return 1; }
  keys="$(gh api "repos/$repo/keys?per_page=100" 2>/dev/null)" || { die 'デプロイ鍵の一覧を読めない（管理者の資格情報で走らせる）'; return 1; }
  found="$(python3 -I -c 'import json,sys
print(sum(k.get("read_only") is not True for k in json.load(sys.stdin)))' <<<"$keys")" || { die 'デプロイ鍵の一覧の形が違う'; return 1; }
  [[ "$found" == 1 ]] || { die "書き込みできるデプロイ鍵が 1 本でない: $found 本"; return 1; }
  has_tag_key() { python3 -I -c 'import json,sys
data = json.load(sys.stdin)
if data["total_count"] != len(data["secrets"]): raise SystemExit("Secret の一覧が全部でない")
print("yes" if any(s["name"].upper() == "ASHIATO_TAG_KEY" for s in data["secrets"]) else "no")'; }
  found="$(gh api "repos/$repo/actions/secrets?per_page=100" 2>/dev/null | has_tag_key)" || { die 'repo の Secret の一覧を読めない（管理者の資格情報で走らせる）'; return 1; }
  [[ "$found" == no ]] || { die '鍵 ASHIATO_TAG_KEY が repo 全体の Secret にある。Environment number だけに置く'; return 1; }
  envs="$(gh api "repos/$repo/environments?per_page=100" 2>/dev/null)" || { die 'Environment の一覧を読めない'; return 1; }
  names="$(python3 -I -c 'import json,sys,urllib.parse
data = json.load(sys.stdin)
if data["total_count"] != len(data["environments"]): raise SystemExit("Environment の一覧が全部でない")
for e in data["environments"]: print(urllib.parse.quote(e["name"], safe=""))' <<<"$envs")" || { die 'Environment の一覧の形が違う'; return 1; }
  grep -qx number <<<"$names" || { die 'Environment number が無い'; return 1; }
  while IFS= read -r name; do
    found="$(gh api "repos/$repo/environments/$name/secrets?per_page=100" 2>/dev/null | has_tag_key)" || { die "Environment $name の Secret の一覧を読めない"; return 1; }
    if [[ "$name" == number ]]; then
      [[ "$found" == yes ]] || { die '鍵 ASHIATO_TAG_KEY が Environment number に無い'; return 1; }
    else
      [[ "$found" == no ]] || { die "鍵 ASHIATO_TAG_KEY が別の Environment $name にもある"; return 1; }
    fi
  done <<<"$names"
}

# Environment の対象が、どれも枝 main だけ
environments() {
  local name policies
  for name in release nightly number; do
    policies="$(gh api "repos/$repo/environments/$name/deployment-branch-policies" 2>/dev/null)" || { die "$name Environment の規則を読めない"; return 1; }
    python3 -I -c 'import json,sys
items = json.load(sys.stdin).get("branch_policies", [])
if len(items) != 1 or items[0].get("type") != "branch" or items[0].get("name") != "main":
    raise SystemExit(1)' <<<"$policies" || { die "$name Environment の対象が branch main だけでない"; return 1; }
  done
}

approvals() {
  local reviewer="${reviewer_opt:-${ASHIATO_RELEASE_REVIEWER:-${repo%%/*}}}" details
  details="$(gh api "repos/$repo/environments/release" 2>/dev/null)" || { die 'release Environment の保護規則を読めない'; return 1; }
  if ! python3 -I -c 'import json,sys
reviewer = sys.argv[1]
data = json.load(sys.stdin)
rules = data.get("protection_rules") or []
required = [r for r in rules if r.get("type") == "required_reviewers"]
# API の形: reviewers[] = {"type": "User", "reviewer": {"login": ...}}（login は reviewer の下。/code-review R19）
if not required or not any(u.get("type") == "User" and (u.get("reviewer") or {}).get("login") == reviewer for r in required for u in (r.get("reviewers") or [])):
    raise SystemExit(1)' "$reviewer" <<<"$details"; then
    die "release Environment に承認者 $reviewer が無い"
    return 1
  fi
  if ! python3 -I -c 'import json,sys
if json.load(sys.stdin).get("can_admins_bypass") is not False:
    raise SystemExit(1)' <<<"$details"; then
    die 'release Environment で管理者が承認を飛ばせる'
    return 1
  fi
}

agent_credential() {
  local permissions
  permissions="$(gh api "repos/$repo" --jq .permissions 2>/dev/null)" || { die 'リポジトリの権限を読めない'; return 1; }
  if ! python3 -I -c 'import json,sys
p = json.load(sys.stdin)
if p.get("admin") is not False or p.get("maintain") is not False:
    raise SystemExit(1)' <<<"$permissions"; then
    die 'エージェントの資格情報に管理者または maintain の権限がある'
    return 1
  fi
}

job_block() {
  local file="$1" job="$2"
  awk -v job="$job" '
    $0 == "  " job ":" { found=1; print; next }
    found && $0 ~ /^  [A-Za-z0-9_-]+:/ { exit }
    found { print }
  ' "$file"
}

checkout_block() {
  local block="$1" wanted="$2"
  awk -v wanted="$wanted" '
    /^      - / {
      if ($0 ~ /^      - uses: actions\/checkout@/) {
        count++
        if (count > wanted) exit
        capture=(count == wanted)
      } else if (capture) {
        exit
      }
    }
    capture { print }
  ' <<<"$block"
}

# ラベルの workflow を読む（ST62 D4）。判定の job（plan）は最初で、Environment も鍵の secrets も needs も持たない。
# 承認の job（apply）は plan を needs に持ち、Environment release を持つ。run は tools/release/label.sh を呼ぶだけ（論理は台本に置く）。
label_workflow() {
  python3 -I - "$1" <<'PY'
import json, re, sys
try:
    import yaml
except ImportError:
    print("label.yml を読むのに python3 の yaml が要る"); sys.exit(1)
text = open(sys.argv[1], encoding="utf-8").read()
doc = yaml.safe_load(text) or {}
bad = []
on = doc.get(True, doc.get("on")) or {}
inputs = ((on.get("workflow_dispatch") or {}).get("inputs")) or {}
if (inputs.get("op") or {}).get("options") != ["move", "retract"]: bad.append("入力 op の選択肢が move・retract でない")
if (inputs.get("label") or {}).get("options") != ["official", "beta"]: bad.append("入力 label の選択肢が official・beta でない")
if "number" not in inputs: bad.append("入力 number が無い")
run_name = str(doc.get("run-name", ""))
for k in ("op", "label", "number"):
    if "inputs." + k not in run_name: bad.append("run-name に入力 %s が無い" % k)
# ラベルの操作は workflow の単位で 1 本ずつ。走っている run は止めない（code.md R12）
conc = doc.get("concurrency")
if not (isinstance(conc, dict) and conc.get("group") == "label" and conc.get("cancel-in-progress") is False):
    bad.append("ラベルの workflow が 1 本ずつ走らない（concurrency: group: label・cancel-in-progress: false が無い）")
jobs = doc.get("jobs") or {}
if list(jobs)[:1] != ["plan"]: bad.append("最初の job が判定（plan）でない")
plan, apply_ = jobs.get("plan") or {}, jobs.get("apply") or {}
if "environment" in plan: bad.append("判定の job が Environment を持つ")
if re.sub(r"\s|\$\{\{|\}\}", "", str(plan.get("if", ""))) != "github.ref=='refs/heads/main'": bad.append("判定の job が main の commit に限られていない（if: github.ref == 'refs/heads/main'）")
if "needs" in plan: bad.append("判定の job が別の job を待つ")
for name, job in jobs.items():
    # record が読む印を作る鍵は、tag_key_workflows が決まった形で見る
    if name not in ("apply", "record") and "secrets." in json.dumps(job): bad.append("承認の job の外（%s）が secrets を読む" % name)
needs = apply_.get("needs")
if needs not in ("plan", ["plan"]): bad.append("承認の job が判定の job を needs に持たない")
env = apply_.get("environment")
if (env.get("name") if isinstance(env, dict) else env) != "release": bad.append("承認の job が Environment release を持たない")
labelsh = re.compile(r"tools/release/label\.sh (plan|apply|retract|publish) ")
# run は label.sh を呼ぶ 1 行の完全一致だけを許す（job と step の if の組で決まる）。後ろに付けたコマンドもコマンド置換も通さない（code.md R17・R19）
RUNS = {
    ("plan", ""): 'tools/release/label.sh plan "$OP" "$LABEL" "$NUMBER"',
    ("apply", "inputs.op=='retract'"): 'tools/release/label.sh retract "$NUMBER"',
    ("apply", "inputs.op=='move'"): 'tools/release/label.sh apply "$LABEL" "$NUMBER"',
    # 記録のタグと公開の job の全体の形は tag_key_workflows が見る
    ("record", ""): 'tools/release/number.sh tag v "$NUMBER" "$COMMIT" "$LABEL"',
    ("publish", ""): 'tools/release/label.sh publish "$LABEL" "$NUMBER"',
}
seen = set()
for name, job in jobs.items():
    for step in job.get("steps") or []:
        if "run" in step:
            key = (name, re.sub(r"\s|\$\{\{|\}\}", "", str(step.get("if", ""))))
            if RUNS.get(key) != str(step["run"]).strip(): bad.append("%s の run が label.sh を呼ぶ決まった 1 行でない: %s" % (name, str(step["run"]).strip()))
            elif key in seen: bad.append("%s に同じ操作の run が 2 つある" % name)
            else: seen.add(key)
            # 取り下げは署名しない。署名の secrets を取り下げの step に渡さない（code.md R24）
            if key == ("apply", "inputs.op=='retract'") and "secrets." in json.dumps(step): bad.append("取り下げの step が secrets を読む")
        if "uses" in step and not re.match(r"actions/(checkout|setup-java)@[0-9a-f]{40}", step["uses"]): bad.append("%s が許さない action を使う: %s" % (name, step["uses"]))
for key in sorted(set(RUNS) - seen): bad.append("%s の job に決まった run（if: %s）が無い" % (key[0], key[1] or "なし"))
# PC の署名鍵は、apply の move step の env にある定位置だけで secrets から読む。
# env の別名・job/workflow の env・別 step への持ち出しも同じ秘密の参照なので拒む。
def secret_refs(value, path=()):
    if isinstance(value, dict):
        for key, child in value.items():
            yield from secret_refs(child, path + (key,))
    elif isinstance(value, list):
        for index, child in enumerate(value):
            yield from secret_refs(child, path + (index,))
    elif isinstance(value, str) and "secrets.ASHIATO_LABEL_KEY" in value:
        yield path
move_steps = [
    (index, step) for index, step in enumerate(apply_.get("steps") or [])
    if re.sub(r"\s|\$\{\{|\}\}", "", str(step.get("if", ""))) == "inputs.op=='move'"
    and str(step.get("run", "")).strip() == RUNS[("apply", "inputs.op=='move'")]
]
if len(move_steps) != 1:
    bad.append("署名鍵を渡す move step が 1 つでない")
else:
    move_index, move_step = move_steps[0]
    allowed = ("jobs", "apply", "steps", move_index, "env", "ASHIATO_LABEL_KEY")
    refs = list(secret_refs(doc))
    if refs != [allowed] or (move_step.get("env") or {}).get("ASHIATO_LABEL_KEY") != "${{ secrets.ASHIATO_LABEL_KEY }}":
        bad.append("PC の署名鍵が apply の move step の env にだけ渡されていない")
def calls(job): return set(labelsh.findall(json.dumps(job)))
if "plan" not in calls(plan): bad.append("判定の job が label.sh plan を呼ばない")
if not {"apply", "retract"} <= calls(apply_): bad.append("承認の job が label.sh apply と retract を呼ばない")
if calls(plan) & {"apply", "retract", "publish"}: bad.append("判定の job が書く操作を呼ぶ")
for line in bad: print(line)
sys.exit(1 if bad else 0)
PY
}

# 印の push で起きる workflow を持たない（ST62 D15）。release.yml も無い。
# デプロイ鍵の push は、token の push と違って workflow を起こす。枝を絞らない push と create も印で起きるので落とす
no_tag_workflows() {
  local f
  [[ ! -e "$root/.github/workflows/release.yml" ]] || { die 'release.yml がある（タグ v* の公開は外した）'; return 1; }
  for f in "$root"/.github/workflows/*.yml "$root"/.github/workflows/*.yaml; do
    [[ -e "$f" ]] || continue
    python3 -I - "$f" <<'PY' || { die "$(basename "$f") が Git タグの push で起きる（on.push.tags・枝を絞らない on.push・on.create）"; return 1; }
import sys
import yaml
doc = yaml.safe_load(open(sys.argv[1], encoding="utf-8")) or {}
on = doc.get(True, doc.get("on"))
events = on if isinstance(on, dict) else {name: None for name in ([on] if isinstance(on, str) else on or [])}
if not events: sys.exit(1)  # 起き方が読めない
events = {str(name).lower(): value for name, value in events.items()}
push = events.get("push") or {}
by_push = "push" in events and ("tags" in push or "tags-ignore" in push or not ("branches" in push or "branches-ignore" in push))
sys.exit(1 if by_push or "create" in events else 0)
PY
  done
}

# 印を作るデプロイ鍵（ASHIATO_TAG_KEY）は、印を 1 つ作るだけの 2 つの job（number.yml の tag・label.yml の record）にだけ渡す。
# この 2 つと、鍵を持たずに公開する job（label.yml の publish）は、決まった形と完全に同じ物だけを許す（変えてよいのは action の版の番号だけ）。
# ほかの workflow・job・step・output から鍵の名前か Environment number を参照する形、名前を隠して secrets を渡す形は落とす
tag_key_workflows() {
  python3 -I - "$@" <<'PY'
import re, sys
from pathlib import Path
import yaml
def norm(value):  # action の版（40 桁の commit）だけを伏せる
    if isinstance(value, dict): return {k: norm(v) for k, v in value.items()}
    if isinstance(value, list): return [norm(v) for v in value]
    return re.sub(r"^(actions/[a-z-]+)@[0-9a-f]{40}$", r"\1@PIN", value) if isinstance(value, str) else value
# 台本は、workflow の定義と同じ main の commit の物。token は作業木に残さない
CHECKOUT = {"uses": "actions/checkout@PIN", "with": {"ref": "${{ github.workflow_sha }}", "fetch-depth": 0, "persist-credentials": False}}
KEY = "${{ secrets.ASHIATO_TAG_KEY }}"
def key_job(needs, cond, run, env):
    return {"needs": needs, "if": cond, "runs-on": "ubuntu-24.04", "environment": {"name": "number"}, "permissions": {"contents": "read"}, "timeout-minutes": 10,
            "steps": [CHECKOUT, {"shell": "bash", "run": run, "env": {**env, "ASHIATO_TAG_KEY": KEY}}]}
WANT = {
    ("number.yml", "tag"): key_job("number", "needs.number.outputs.number != ''", 'tools/release/number.sh tag build "$NUMBER" "$COMMIT"',
        {"NUMBER": "${{ needs.number.outputs.number }}", "COMMIT": "${{ github.event.workflow_run.head_sha }}"}),
    ("label.yml", "record"): key_job("apply", "inputs.op == 'move'", 'tools/release/number.sh tag v "$NUMBER" "$COMMIT" "$LABEL"',
        {"NUMBER": "${{ inputs.number }}", "COMMIT": "${{ needs.apply.outputs.commit }}", "LABEL": "${{ inputs.label }}"}),
    ("label.yml", "publish"): {"needs": ["apply", "record"], "if": "inputs.op == 'move'", "runs-on": "ubuntu-24.04",
        "permissions": {"contents": "write", "actions": "read", "attestations": "read"}, "timeout-minutes": 30,
        "steps": [CHECKOUT, {"shell": "bash", "run": 'tools/release/label.sh publish "$LABEL" "$NUMBER"', "env": {
            "LABEL": "${{ inputs.label }}", "NUMBER": "${{ inputs.number }}", "GH_TOKEN": "${{ github.token }}", "ASHIATO_LABELS_OPEN": "${{ vars.ASHIATO_LABELS_OPEN }}",
            "ASHIATO_LABEL_COMMIT": "${{ needs.apply.outputs.commit }}", "ASHIATO_LABEL_PLACED": "${{ needs.apply.outputs.placed }}"}}]},
}
JOBS = {"number.yml": ["number", "tag", "build-linux", "build-windows", "place"], "label.yml": ["plan", "apply", "record", "publish"]}
KEY_JOBS = {("number.yml", "tag"), ("label.yml", "record")}
# 起き方も決まった形だけ（別の workflow から呼べると、run の番号と承認の見え方が変わる）
STARTS = {"number.yml": {"workflow_run": {"workflows": ["ci"], "types": ["completed"], "branches": ["main"]}}, "label.yml": {"workflow_dispatch"}}
bad = []
def strings(value):
    if isinstance(value, dict):
        for k, v in value.items(): yield str(k); yield from strings(v)
    elif isinstance(value, list):
        for v in value: yield from strings(v)
    elif isinstance(value, str): yield value
for path in map(Path, sys.argv[1:]):
    doc = yaml.safe_load(path.read_text(encoding="utf-8")) or {}
    jobs = doc.get("jobs") or {}
    if not jobs: bad.append("%s の jobs が読めない" % path.name)
    if path.name in JOBS:
        # workflow の単位の env と defaults は、決まった形の job の中身も変える（殻が先に読むファイル・作業フォルダ・git の設定）
        for key in set(map(str, doc)) - {"name", "run-name", "True", "on", "concurrency", "permissions", "jobs"}:
            bad.append("%s の workflow の単位に、決まった形に無い %s がある" % (path.name, key))
        start = doc.get(True, doc.get("on"))
        if (set(start) if path.name == "label.yml" and isinstance(start, dict) else start) != STARTS[path.name]: bad.append("%s の起き方が決まった形でない" % path.name)
        if list(jobs) != JOBS[path.name]: bad.append("%s の job の並びが決まった形でない: %s" % (path.name, "・".join(jobs)))
        # 書く権限の token を作業木に残す checkout を置かない
        for name, job in jobs.items():
            for step in job.get("steps") or []:
                if str(step.get("uses", "")).startswith("actions/checkout@") and (step.get("with") or {}).get("persist-credentials") is not False:
                    bad.append("%s の %s の checkout が token を作業木に残す（persist-credentials: false でない）" % (path.name, name))
    for (file, name), want in WANT.items():
        if file == path.name and norm(jobs.get(name)) != want: bad.append("%s の %s の job が決まった形でない" % (file, name))
    outside = {k: v for k, v in doc.items() if k != "jobs"}
    for where, part in [("job の外", outside)] + list(jobs.items()):
        if (path.name, where) in KEY_JOBS: continue
        for text in strings(part):
            if "ASHIATO_TAG_KEY" in text.upper(): bad.append("%s の %s が印を作る鍵を参照する" % (path.name, where))
            # 式の中の secrets は、secrets.<名前> の形だけを許す
            if "${{" in text and re.search(r"\bsecrets\b(?!\.[A-Za-z_])", text, re.I): bad.append("%s の %s が secrets を名前なしで渡す" % (path.name, where))
        if where == "job の外": continue
        # 小文字でないキーは、下の確かめをすり抜けるので読まずに落とす
        if any(str(k) != str(k).lower() for k in part): bad.append("%s の %s に小文字でないキーがある" % (path.name, where))
        part = {str(k).lower(): v for k, v in part.items()}
        # 別の repo の workflow の中身は、ここから見えない
        if "uses" in part and not re.fullmatch(r"\./\.github/workflows/[A-Za-z0-9_.-]+\.ya?ml", str(part["uses"])): bad.append("%s の %s が、この repo の .github/workflows の外の workflow を呼ぶ" % (path.name, where))
        if str(part.get("secrets", "")).strip().lower() == "inherit": bad.append("%s の %s が secrets の全部を渡す" % (path.name, where))
        env = part.get("environment")
        if not (env is None or isinstance(env, str) or isinstance(env, dict) and set(env) <= {"name", "url"}): bad.append("%s の %s の Environment の書き方が読めない" % (path.name, where))
        env = str((env.get("name") if isinstance(env, dict) else env) or "")
        if env.strip().lower() == "number" or "${{" in env: bad.append("%s の %s が Environment number を使うか、Environment の名前を式で決める" % (path.name, where))
print("\n".join(dict.fromkeys(bad)))
sys.exit(bool(bad))
PY
}

# 台本の関数の中で、承認者の確かめ（check-guards.sh approvals を含む守りの確かめの反復）が、署名と配布元への書き込みより前にある（ST62 D13）
label_script_order() {
  local file="$1" fn body approval first_bad
  for fn in apply publish retract; do
    body="$(awk -v fn="$fn" '$0 == fn "() {" {f=1} f {print} f && /^}/ {exit}' "$file")"
    [[ -n "$body" ]] || { die "label.sh に $fn が無い"; return 1; }
    approval="$(grep -nE '^  for name in rules environments approvals; do$' <<<"$body" | awk -v n=1 'NR<=n' | cut -d: -f1)"
    [[ -n "$approval" ]] || { die "label.sh の $fn が守りの確かめ（rules・environments・approvals）の反復を持たない"; return 1; }
    sed -n "$((approval + 1))p" <<<"$body" | grep -F 'check-guards.sh" "$name"' >/dev/null || { die "label.sh の $fn の守りの確かめの反復が check-guards.sh を呼ばない"; return 1; }
    first_bad="$(grep -nE 'sign-apk\.sh|gh release (create|upload|edit)|edit_label_line|git -C .* (tag|push) ' <<<"$body" | awk -v n=1 'NR<=n' | cut -d: -f1)"
    [[ -z "$first_bad" || "$approval" -lt "$first_bad" ]] || { die "label.sh の $fn が、承認者の確かめより前に署名か書き込みをする"; return 1; }
    [[ "$fn" == retract ]] || grep -qxF '  check_not_superseded' <<<"$body" || { die "label.sh の $fn が、走らせ直しの古い承認を止めない"; return 1; }
    # 承認の後の段は下書きに置くまで。記録のタグ・公開・ラベルの行は後の job が書く
    if [[ "$fn" == apply ]] && grep -E 'git -C .* (tag|push) |gh release edit|gh api|edit_label_line|number\.sh|^ *publish ' <<<"$body" >/dev/null; then die 'label.sh の apply が、記録のタグか公開かラベルの行を書く'; return 1; fi
    # 公開の段は、番号の印と記録のタグが承認した commit を指す事を見てから書く
    if [[ "$fn" == publish ]]; then
      local seen
      approval="$(grep -nxF '  ( plan move "$label" "$number" )' <<<"$body" | cut -d: -f1)"
      [[ -n "$approval" && -n "$first_bad" && "$approval" -lt "$first_bad" ]] || { die 'label.sh の publish が、書く前に判定（plan）をやり直さない'; return 1; }
      for seen in 'refs/tags/build-$number' 'refs/tags/$release_tag'; do
        approval="$(grep -nF "  [[ \"\$(remote_ref_commit \"$seen\")\" == \"\$commit\" ]] || die " <<<"$body" | awk -v n=1 'NR<=n' | cut -d: -f1)"
        [[ -n "$approval" && -n "$first_bad" && "$approval" -lt "$first_bad" ]] || { die "label.sh の publish が、公開の前に $seen の指す commit を見ない"; return 1; }
      done
    fi
  done
}

# 番号付けの workflow の手順を許す形に限る（spec: 公開する手順と印 v* を作る手順を持たない。code-verify R2）。
# 禁止の並びでなく、使ってよい action と、run の各コマンドの先頭の語を許す一覧で見る。
# gh・git などは run に直に書かない（印は number.sh tag、置くのは number.sh place だけが作る）
number_steps() {
  python3 -I - "$1" <<'PY'
import re, sys
try:
    import yaml
except ImportError:
    print("number.yml を読むのに python3 の yaml が要る"); sys.exit(1)
ALLOWED_USES = {"actions/checkout", "actions/upload-artifact", "actions/download-artifact",
                "actions/setup-java", "actions/setup-node", "dtolnay/rust-toolchain"}
ALLOWED_CMDS = {"tools/release/version.sh", "tools/release/number.sh", "tools/release/build.sh", "tools/release/windows-unzip.sh",
                "echo", "sed", "tee", "mkdir", "find", "cp", "[["}
ALLOWED_STEP_KEYS = {"id", "name", "if", "uses", "with", "run", "shell", "env", "continue-on-error"}
# 前が / でも拾う（/usr/bin/gh）。前が . や英数字なら別の語（number.sh の sh）
FORBIDDEN = re.compile(r"(?<![\w.-])(gh|git|curl|wget|eval|exec|source|xargs|bash|sh|python3?|node|npx|jq)(?![\w./-])")
ASSIGN = re.compile(r"""^[A-Za-z_][A-Za-z0-9_]*=("[^"]*"?|'[^']*'?|\S*)\s*""")
# & の 1 つ（裏で走らせる）・改行・find の -exec の後も、次のコマンドの先頭とみなす（code.md R11）
SPLIT = re.compile(r"\|\||&&|(?<![<>])&(?!>)|;|\||`|\n|(?<!\S)-(?:exec|execdir|ok|okdir)(?!\S)|\b(?:then|if|else|elif|fi|do|done|while|for)\b")
bad = []
def check_cmd(text, where):
    subs = []
    def take(m):
        subs.append(m.group(1)); return "X"
    prev = None
    while prev != text:
        prev, text = text, re.sub(r"\$\(([^()]*)\)", take, text)
    for inner in subs:
        check_cmd(inner, where)
    if FORBIDDEN.search(text):
        bad.append(f"{where}: 直に呼んではいけないコマンド: {text.strip()}")
    for seg in SPLIT.split(text):
        seg = seg.strip().lstrip("!").strip()
        while (m := ASSIGN.match(seg)):
            seg = seg[m.end():]
        if not seg or re.fullmatch(r"[\s\"'\\]*", seg) or seg.startswith("]]") or seg.startswith("#"):
            continue
        word = seg.split()[0]
        if word not in ALLOWED_CMDS:
            bad.append(f"{where}: 許していないコマンド {word!r}: {text.strip()}")
# 字面の行でなく YAML として読む（flow 形式の step・複数行の plain scalar も同じ文字列になる。code.md R11）
try:
    with open(sys.argv[1], encoding="utf-8") as f:
        doc = yaml.safe_load(f)
except yaml.YAMLError as e:
    print(f"number.yml を YAML として読めない: {e}"); sys.exit(1)
jobs = doc.get("jobs") if isinstance(doc, dict) else None
if not isinstance(jobs, dict):
    print("number.yml に jobs が無い"); sys.exit(1)
# shell と env は step のほか job・workflow の単位にも置ける（defaults.run.shell・env）。どの単位でも同じ規則で見る（code.md R12）
def check_shell(shell, where):
    if shell != "bash":
        bad.append(f"{where}: shell が bash でない: {shell}")
def check_env(env, where):
    if env is None:
        return
    if not isinstance(env, dict):
        bad.append(f"{where}: env が対応表でない"); return
    for key in env:
        if key in ("BASH_ENV", "ENV"):
            bad.append(f"{where}: 殻が先に読むファイルを指す env {key}")
def check_defaults(defaults, where):
    if defaults is None:
        return None
    if not isinstance(defaults, dict) or not isinstance(defaults.get("run", {}), dict):
        bad.append(f"{where}: defaults が対応表でない"); return None
    run = defaults.get("run") or {}
    if "shell" in run:
        check_shell(run["shell"], f"{where} の defaults.run")
        return run["shell"]
    return None
workflow_shell = check_defaults(doc.get("defaults"), "number.yml の workflow")
check_env(doc.get("env"), "number.yml の workflow")
for jname, job in jobs.items():
    if not isinstance(job, dict):
        bad.append(f"{jname}: job が対応表でない"); continue
    job_shell = check_defaults(job.get("defaults"), f"number.yml {jname} の job") or workflow_shell
    check_env(job.get("env"), f"number.yml {jname} の job")
    if "uses" in job:
        bad.append(f"{jname}: 別の workflow を呼ぶ job: {job['uses']}")
    steps = job.get("steps") or []
    if not isinstance(steps, list):
        bad.append(f"{jname}: steps が並びでない"); continue
    for n, step in enumerate(steps, 1):
        where = f"number.yml {jname} の {n} 番目の step"
        if not isinstance(step, dict):
            bad.append(f"{where}: step が対応表でない"); continue
        for key in step:
            if key not in ALLOWED_STEP_KEYS:
                bad.append(f"{where}: 許していない鍵 {key!r}")
        check_env(step.get("env"), where)
        # continue-on-error は下書きを消す手順にだけ許す（ほかに付くと、落ちても番号付けが緑になる）
        if "continue-on-error" in step and str(step.get("run", "")).strip() != "tools/release/number.sh prune":
            bad.append(f"{where}: continue-on-error は下書きを消す手順にしか許さない")
        if "uses" in step:
            name = str(step["uses"]).split("@")[0]
            if name not in ALLOWED_USES:
                bad.append(f"{where}: 許していない action: {step['uses']}")
        if "shell" in step:
            check_shell(step["shell"], where)
        if "run" in step:
            # shell を書かない run は bash -e（pipefail なし）で走り、パイプの左が落ちても緑になる。
            # どの run も、step・job・workflow のどこかで shell: bash を持つ（code.md R13）
            if step.get("shell", job_shell) is None:
                bad.append(f"{where}: run の shell が bash と書かれていない（書かないと pipefail なしで走る）")
            for line in str(step["run"]).splitlines():
                if line.strip() and not line.strip().startswith("#"):
                    check_cmd(line, where)
for b in bad:
    print(b)
sys.exit(1 if bad else 0)
PY
}

# main への push の CI の差分の基準（ST61 D8）。changes の job が、前に成功した main の push の run の commit を
# changes.sh base で確かめて BASE に使うことを、手順の単位で見る（code-verify R1）
ci_changes_base() {
  local ci="$1" block prev
  block="$(job_block "$ci" changes)"
  grep -qxF '    permissions: { contents: read, actions: read }' <<<"$block" || { die 'ci の changes の job が run を読む権限（actions: read）を持たない'; return 1; }
  prev="$(awk '/^      - id: prev$/{f=1; print; next} f && /^      - /{exit} f{print}' <<<"$block")"
  [[ -n "$prev" ]] || { die 'ci の changes の job に前に成功した run を探す手順（id: prev）が無い'; return 1; }
  grep -qxF "        if: github.event_name == 'push'" <<<"$prev" || { die 'ci の前に成功した run を探す手順が main への push で走らない'; return 1; }
  if grep -qE '^        (continue-on-error|if):' <<<"$(grep -vxF "        if: github.event_name == 'push'" <<<"$prev")"; then die 'ci の前に成功した run を探す手順に別の条件がある'; return 1; fi
  grep -qE '^          PREV_SUCCESS_SHA="\$\(gh api "repos/\$\{REPO\}/actions/workflows/ci\.yml/runs\?branch=main&event=push&status=success&' <<<"$prev" \
    || { die 'ci が main の push の成功した run だけを探さない'; return 1; }
  grep -qxF '          export PREV_SUCCESS_SHA' <<<"$prev" || { die 'ci が前に成功した run の commit を changes.sh base に渡さない'; return 1; }
  grep -qxF '          echo "base=$(tools/release/changes.sh base)" >> "$GITHUB_OUTPUT"' <<<"$prev" || { die 'ci が差分の基準を changes.sh base で決めない'; return 1; }
  grep -qxF '          BASE: ${{ github.event.pull_request.base.sha || steps.prev.outputs.base }}' <<<"$block" || { die 'ci の差分の基準が、前に成功した run の commit でない'; return 1; }
}

# 番号の job の最後の手順は下書きを消す手順（ST62 D19・D20）。落ちても番号の job を落とさず（continue-on-error）、変数 ASHIATO_LABELS_OPEN を渡さない。
# 組み立てと置く job は、揃っているかの答えが yes か pruned のときは走らず、それ以外（no と、新しい番号で答えの無いとき）は走る
number_prune() {
  local file="$1" job
  python3 -I - "$file" <<'PY' || return 1
import sys
try:
    import yaml
except ImportError:
    print("number.yml を読むのに python3 の yaml が要る"); sys.exit(1)
doc = yaml.safe_load(open(sys.argv[1], encoding="utf-8"))
steps = doc["jobs"]["number"]["steps"]
last = steps[-1] if steps else {}
bad = []
if str(last.get("run", "")).strip() != "tools/release/number.sh prune":
    bad.append("番号の job の最後の手順が tools/release/number.sh prune でない")
if last.get("continue-on-error") is not True:
    bad.append("下書きを消す手順が continue-on-error: true でない（落ちると組み立てと置く job を飛ばす）")
if "GH_TOKEN" not in (last.get("env") or {}):
    bad.append("下書きを消す手順に GH_TOKEN が渡されていない")
if any("prune" in str(st.get("run", "")) for st in steps[:-1]):
    bad.append("下書きを消す手順が最後以外にもある")
if "ASHIATO_LABELS_OPEN" in yaml.safe_dump(doc):
    bad.append("番号付けの workflow が変数 ASHIATO_LABELS_OPEN を渡している（消す手順は変数を見ない）")
for b in bad:
    print(b)
sys.exit(1 if bad else 0)
PY
  for job in build-linux build-windows place; do
    grep -qxF "    if: needs.number.outputs.number != '' && needs.number.outputs.complete != 'yes' && needs.number.outputs.complete != 'pruned'" <<<"$(job_block "$file" "$job")" \
      || { die "$job の条件が、揃っているかの答えが yes でも pruned でもないときだけ走る形でない"; return 1; }
  done
}

# 配布物の出どころの証明を付ける workflow（attest.yml）。証明を作れる権限を持つので、決まった形と完全に同じ物だけを許す
# （checkout・run・ほかの action・ほかの起こし方・広い権限を足した形は全部落ちる。変えてよいのは action の版の番号だけ）。
# number.yml の run-name は、番号の commit を GitHub が書く値で証明へ運ぶので、これも決まった 1 つに限る
attest_workflow() {
  python3 -I - "$1" "$2" <<'PY'
import re, sys
import yaml
attest, number = (yaml.safe_load(open(p, encoding="utf-8")) for p in sys.argv[1:])
def norm(value):  # action の版（40 桁の commit）だけを伏せる
    if isinstance(value, dict): return {("on" if k is True else k): norm(v) for k, v in value.items()}
    if isinstance(value, list): return [norm(v) for v in value]
    return re.sub(r"^(actions/[a-z-]+)@[0-9a-f]{40}$", r"\1@PIN", value) if isinstance(value, str) else value
want = {
    "name": "attest",
    "on": {"workflow_run": {"workflows": ["number"], "types": ["completed"]}},
    "permissions": {},
    "jobs": {"attest": {
        "if": "github.event.workflow_run.event == 'workflow_run' && github.event.workflow_run.path == '.github/workflows/number.yml'"
              " && github.event.workflow_run.head_repository.full_name == github.repository && github.event.workflow_run.conclusion != 'skipped'",
        "runs-on": "ubuntu-24.04",
        "timeout-minutes": 15,
        "permissions": {"actions": "read", "id-token": "write", "attestations": "write"},
        "steps": [
            {"uses": "actions/download-artifact@PIN",
             "with": {"pattern": "number-*", "path": "built", "run-id": "${{ github.event.workflow_run.id }}", "github-token": "${{ github.token }}"}},
            {"if": "hashFiles('built/**') != ''", "uses": "actions/attest@PIN",
             "with": {"subject-path": "built/**/*", "predicate-type": "https://github.com/rai-256/ashiato/number-build/v1",
                      "predicate": "${{ format('{{\"number_run_title\":{0},\"number_run_id\":{1}}}', toJSON(github.event.workflow_run.display_title), toJSON(github.event.workflow_run.id)) }}"}},
        ],
    }},
}
bad = []
if norm(attest) != want: bad.append("attest.yml が決まった形でない")
if number.get("run-name") != "number ${{ github.event.workflow_run.head_sha }}": bad.append("number.yml の run-name が、終わった run の commit を持つ決まった形でない")
print("\n".join(bad))
sys.exit(bool(bad))
PY
}

# 台本の中で、出どころと照合番号を照らすのが、鍵を使う所と中身を開く検査より前にある
label_origin_order() {
  local file="$1" fn body first check
  for fn in plan apply; do
    body="$(awk -v fn="$fn" '$0 == fn "() {" {f=1} f {print} f && /^}/ {exit}' "$file")"
    check="$(grep -nE '^  verify_origin "\$number" "\$tag_commit" "\$(dir|draft_dir)" "\$\{(names|drafts)\[@\]\}"$' <<<"$body" | awk -v n=1 'NR<=n' | cut -d: -f1)"
    [[ -n "$check" ]] || { die "label.sh の $fn が、下書きの全部の配布物の出どころを照らさない"; return 1; }
    first="$(grep -nE 'ASHIATO_LABEL_KEY"|sign-apk\.sh"|label-key\.sh" sign|check-artifacts\.sh"|gh release (create|upload|edit)' <<<"$body" | awk -v n=1 'NR<=n' | cut -d: -f1)"
    [[ -n "$first" && "$check" -lt "$first" ]] || { die "label.sh の $fn が、出どころを照らす前に鍵か配布物の中身を使う"; return 1; }
  done
  # 承認の後の段は、取り寄せて照らす所を決まった並びのまま持つ（囲む・減らす・照らした後に取り寄せ直す形を通さない）
  local block
  block="$(sed -n '/^  official_cert_sha256 /,/^  unsigned_apk=/p' <<<"$body" | sed 's/ || die .*//')"
  [[ "$block" == '  official_cert_sha256 "$OFFICIAL_CERT_FILE" >/dev/null
  gh release download "build-$number" --dir "$draft_dir" >/dev/null
  mapfile -t drafts < <(expected_names "$number")
  verify_origin "$number" "$tag_commit" "$draft_dir" "${drafts[@]}"
  unsigned_apk="$draft_dir/ashiato-collector-$number-build-unsigned.apk"' ]] || { die 'label.sh の apply の、照合番号と出どころを照らす並びが決まった形でない'; return 1; }
  [[ "$(grep -c 'gh release download "build-' <<<"$body")" == 1 ]] || { die 'label.sh の apply が、照らした後に下書きを取り寄せ直す'; return 1; }
  grep -qxF '      [[ "$name" == *.apk ]] || verify_origin "$number" "$tag_commit" "$dir" "$name"' <<<"$body" || { die 'label.sh の apply が、公開リリースから取り寄せた配布物の出どころを照らさない'; return 1; }
  # 証明の種類の名前は attest.yml と同じ（attest.yml の側は attest_workflow が決まった形と照らす）
  grep -qxF 'ORIGIN_PREDICATE="https://github.com/rai-256/ashiato/number-build/v1"' "$file" || { die 'label.sh の証明の種類の名前が attest.yml と違う'; return 1; }
  # 公開とラベルの変更の直前の読み直し（下書きかどうかに依らない決まった並び）と、番号の順の確かめ
  [[ "$(awk '$0 == "publish() {" {f=1} f {print} f && /^}/ {exit}' "$file" | grep -B1 -A3 -F 'check_placed ' | sed 's/ || die .*//')" == '  trap '\''rm -rf "${work:-}"'\'' EXIT
  check_placed "$release_tag" "$placed" "$work/placed"
  if [[ "$(jq -r '\''.isDraft'\'' <<<"$rel")" == true ]]; then
    gh release edit "$release_tag" --draft=false >/dev/null
  fi' ]] || { die 'label.sh の publish が、公開とラベルの変更の直前に、下書きかどうかに依らず置いた配布物を照らす決まった形でない'; return 1; }
  awk '$0 == "plan() {" {f=1} f {print} f && /^}/ {exit}' "$file" | grep -xF '  check_number_order "$number" "$tag_commit"' >/dev/null || { die 'label.sh の plan が、番号の順と main の commit の順を照らさない'; return 1; }
  check="$(grep -n '^  official_cert_sha256 "\$OFFICIAL_CERT_FILE" ' <<<"$body" | cut -d: -f1)"
  [[ -n "$check" && "$check" -lt "$first" ]] || { die 'label.sh の apply が、鍵を使う前に照合番号のファイルを確かめない'; return 1; }
}

# 配布の台本と CI の設定の持ち主（.github/CODEOWNERS）。label.sh の apply が呼ぶ tools/ 直下の台本が全部入っているかも、呼び出しから数える。
# 後の行が勝つので、持ち主の無い行・本人でない持ち主の行は置かない
codeowners() {
  local file="$1" label="$2" owner=@rai-256 path script
  [[ -f "$file" ]] || { die 'CODEOWNERS が無い'; return 1; }
  if grep -vE '^[[:space:]]*(#|$)' "$file" | grep -vE "^/[^[:space:]]+ $owner\$"; then die "CODEOWNERS に、持ち主が $owner だけでない行がある"; return 1; fi
  for path in /.github/ /tools/release/; do
    grep -qxF "$path $owner" "$file" || { die "CODEOWNERS に $path が無い"; return 1; }
  done
  while IFS= read -r script; do
    grep -qxF "/$script $owner" "$file" || { die "CODEOWNERS に、ラベルの操作が呼ぶ $script が無い"; return 1; }
  done < <({ sed '/^self_test() {$/,$d' "$label" | grep -oE 'tools/[A-Za-z0-9_-]+\.(sh|py)'; echo tools/check-vulns.py; } | sort -u)
}

# 署名の鍵を持つ処理（label.sh）から届く台本が、守っていない場所のファイルを走らせない形か（引数は木の根）。
# python は、作業フォルダ・台本の隣・__pycache__ の部品を先に読む。-I で呼び、台本を importlib で読まない。
# 届く台本は、label.sh から呼び出しの字をたどって数える（自己試験の関数と注釈は除く。build.sh は一覧を出すだけの呼び方なので、その先をたどらない）
isolated_python() {
  python3 -I - "$1" <<'PY'
import re, sys
from pathlib import Path
root = Path(sys.argv[1])
def body(path):
    out, inside = [], False
    for no, line in enumerate((root / path).read_text(encoding="utf-8").splitlines(), 1):
        if path.endswith(".sh") and re.match(r"self_test\w*\(\) *\{", line): inside = True
        if not inside and not line.lstrip().startswith("#"): out.append((no, line))
        if inside and line == "}": inside = False
    return out
# number.sh は印を作る鍵を持つ
todo, seen, bad = ["tools/release/label.sh", "tools/release/number.sh"], set(), []
while todo:
    path = todo.pop()
    if path in seen: continue
    seen.add(path)
    for no, line in body(path):
        if re.search(r"(?<!command -v )\bpython[0-9.]*(?=\s|$)(?!\s+-I\s)(?!\s+[^\x00-\x7f])", line, re.A) or (path.endswith(".py") and re.search(r"[\"']python3?[\"']", line)):
            bad.append("%s:%d: python3 に -I が無い" % (path, no))
        if re.search(r"\b(import[l]ib|run[p]y|exec[_]module)\b|sys[.]path", line):
            bad.append("%s:%d: python の部品を場所で読む" % (path, no))
        if path.endswith(".sh") and re.search(r"(?:^|[|;&(])\s*(?:(?:\.|source)\s+(?!\"\$(?:root|ROOT)/tools/release/)[\"']?[\w$./{}-]*\.(?:sh|bash)\b|(?:node|perl|ruby)\s)", line):
            bad.append("%s:%d: 守っていない場所の台本を読むか、ほかの言語の台本を走らせる" % (path, no))
        if path.endswith(".sh") and re.search(r"(?:\$\{?(?:ROOT|root)\}?/|(?<![\w.])\./)(?!tools/)[\w./-]+\.(?:sh|py)\b|\btools/[\w./-]*\$[\w{}./-]*\.(?:sh|py)\b", line):
            bad.append("%s:%d: tools/ の外の台本か、名前を組み立てた台本を呼ぶ" % (path, no))
        if "build.sh\" --print-vc-runtime-dlls" in line: continue
        # check-guards.sh は、見る相手の台本の名前を字で持つので、根から呼ぶ形だけを数える。ほかの台本は、名前が出れば全部数える
        front = r"\$(?:root|ROOT)/" if path.endswith("/check-guards.sh") else ""
        for where, name in re.findall(front + r"(tools/release/|tools/)([A-Za-z0-9_-]+\.(?:sh|py))\b", line) \
                + re.findall(r"(\$\{?SCRIPT_DIR\}?/|\$\{?here\}?/)([A-Za-z0-9_-]+\.(?:sh|py))\b", line):
            target = (where if where.startswith("tools/") else str(Path(path).parent) + "/") + name
            if (root / target).is_file(): todo.append(target)
for need in ("tools/release/check-guards.sh", "tools/release/check-artifacts.sh", "tools/release/sign-apk.sh", "tools/release/label-key.sh",
             "tools/check-vulns.sh", "tools/check-vulns.py", "tools/check-released-migrations.sh", "tools/check-contract-version.sh"):
    if need not in seen: bad.append("label.sh から %s をたどれない" % need)
# tools/ 直下の台本は、間接に呼ぶ物も CODEOWNERS に要る（check-vulns-issues.py と check-pg-minor.sh は毎晩の検査だけが走らせる）
owned = {line.split()[0] for line in (root / ".github/CODEOWNERS").read_text(encoding="utf-8").splitlines() if line.startswith("/")}
for path in sorted(seen - {"tools/check-vulns-issues.py", "tools/check-pg-minor.sh"}):
    if not path.startswith("tools/release/") and "/" + path not in owned: bad.append("CODEOWNERS に %s が無い" % path)
print("\n".join(bad))
sys.exit(bool(bad))
PY
}

# 番号付けの workflow（ST61 D10・D12）。条件・権限・順番待ち・取り出しを字面でなく job の単位で見る
number_workflow() {
  local file="$1" job block
  [[ -f "$file" ]] || { die 'number.yml が無い'; return 1; }
  grep -qE '^  workflow_run:' "$file" || { die 'number.yml が workflow_run で起きない'; return 1; }
  grep -qE '^    workflows: \[ci\]' "$file" || { die 'number.yml が CI の workflow の終わりで起きない'; return 1; }
  grep -qE '^    types: \[completed\]' "$file" || { die 'number.yml が終わった run だけで起きない'; return 1; }
  grep -qE '^    branches: \[main\]' "$file" || { die 'number.yml が main の run だけで起きない'; return 1; }
  block="$(job_block "$file" number)"
  # 3 つの条件を && で結んだ形そのものを見る（含むかだけでは || で結んだ形も通る。code.md R21）
  grep -qxF "    if: github.event.workflow_run.event == 'push' && github.event.workflow_run.conclusion == 'success' && github.event.workflow_run.head_repository.full_name == github.repository" <<<"$block" \
    || { die '番号付けが「この repo の枝の、push の、成功した run」だけで起きない（3 つを && で結んだ if でない）'; return 1; }
  # 判定と印を作る job の間に次の run の判定が入らないよう、組は workflow の単位に 1 つだけ置く。
  # 上の if で飛ばす run は、待っている番号付けの席を取らないよう、run ごとの別の組に入れる。取り消す設定は持たない
  [[ "$(awk '/^concurrency:$/{f=1; next} f && /^[^ ]/{exit} f' "$file")" == "  group: \${{ github.event.workflow_run.event == 'push' && github.event.workflow_run.conclusion == 'success' && github.event.workflow_run.head_repository.full_name == github.repository && 'number' || format('number-skip-{0}', github.run_id) }}
  cancel-in-progress: false
  queue: max" ]] || { die '同時に走らせない組が、番号付けの条件に合う run だけを 1 本ずつ流す決まった形でない'; return 1; }
  local limited
  for limited in number tag build-linux build-windows place; do
    job_block "$file" "$limited" | grep -E '^    timeout-minutes: [0-9]+$' >/dev/null || { die "$limited の job に時間の上限が無い（固まると、後の番号付けが全部待つ）"; return 1; }
  done
  if grep -qE '^ +concurrency:' "$file"; then die '同時に走らせない組が job の単位にある'; return 1; fi
  if grep -q 'cancel-in-progress: true' "$file"; then die '番号付けが走っているものを取り消す'; return 1; fi
  # 書く権限は判定の job（下書きを読み、古い下書きを消す）と置く job だけ。workflow の既定は読むだけ
  awk '/^permissions:$/{getline; print; exit}' "$file" | grep -E '^  contents: read$' >/dev/null || { die 'number.yml の既定の権限が読むだけでない'; return 1; }
  [[ "$(grep -c 'contents: write' "$file")" == 2 ]] || { die '書く権限が 2 つの job だけにない'; return 1; }
  grep -q 'contents: write' <<<"$block" || { die '判定の job に書く権限が無い'; return 1; }
  job_block "$file" place | grep 'contents: write' >/dev/null || { die '置く job に書く権限が無い'; return 1; }
  if grep -qE 'actions/cache|^[[:space:]]+cache:|restore-keys|cache-dependency-path' "$file"; then die '番号付けが CI のキャッシュを使う'; return 1; fi
  if grep -qE 'gh release (edit|delete)|--draft=false|--clobber|publish-nightly|refs/tags/v|sign-apk' "$file"; then die '番号付けが公開・上書き・印 v* の手順を持つ'; return 1; fi
  local not_allowed
  not_allowed="$(number_steps "$file")" || { die "番号付けの手順が許す形でない（公開・印 v* を作れる）: $not_allowed"; return 1; }
  # 組み立ては印を作る job の後。終わった run の commit を履歴を全部持つ形で取り出す
  for job in build-linux build-windows; do
    block="$(job_block "$file" "$job")"
    grep -qxF '    needs: [number, tag]' <<<"$block" || { die "$job が印を作る job の後にない"; return 1; }
    grep -q 'ref: \${{ github.event.workflow_run.head_sha }}' <<<"$block" || { die "$job が終わった run の commit を取り出さない"; return 1; }
    grep -q 'fetch-depth: 0' <<<"$block" || { die "$job が履歴を全部持つ形で取り出さない"; return 1; }
  done
  block="$(job_block "$file" number)"
  { grep -q 'ref: \${{ github.event.workflow_run.head_sha }}' <<<"$block" && grep -q 'fetch-depth: 0' <<<"$block"; } || { die '判定の job が終わった run の commit を全部の履歴で取り出さない'; return 1; }
  # 置く job は gh と GH_TOKEN だけで書く。書く権限の token を作業木（.git/config）に残さない（code.md R18）
  job_block "$file" place | grep -xF '          persist-credentials: false' >/dev/null || { die '置く job が書く権限の token を作業木に残す（persist-credentials: false でない）'; return 1; }
  if job_block "$file" place | grep 'persist-credentials: true' >/dev/null; then die '置く job が書く権限の token を作業木に残す'; return 1; fi
  grep -q 'ASHIATO_APK_ALSO_UNSIGNED' <<<"$(job_block "$file" build-linux)" || { die '番号付けの APK に署名していない APK が足されない'; return 1; }
  for job in build-linux build-windows; do
    grep -q 'ASHIATO_ASSET_VERSION: "\${{ needs.number.outputs.number }}-build"' <<<"$(job_block "$file" "$job")" || { die "$job が配布物の名前の版を <番号>-build にしない"; return 1; }
  done
  number_prune "$file" || return 1
}

workflow() {
  local ci="$root/.github/workflows/ci.yml" label="$root/.github/workflows/label.yml" nightly="$root/.github/workflows/nightly.yml"
  [[ -f "$ci" && -f "$label" && -f "$nightly" ]] || die 'workflow が不足している'
  local -a all_workflows
  mapfile -t all_workflows < <(find "$root/.github/workflows" -maxdepth 1 -type f \( -name '*.yml' -o -name '*.yaml' \) -print | sort)
  # secrets の全部を渡す形（toJSON(secrets)・secrets: inherit・名前を式で組む secrets[...]）は、鍵の名前を書かずに
  # PC の署名の鍵を持ち出せるので、どの workflow にも置かない（review/code.md R7）
  if grep -nEi 'tojson\([[:space:]]*secrets[[:space:]]*\)|secrets:[[:space:]]*inherit|secrets\[[[:space:]]*[^'"'"'"[:space:]]' "${all_workflows[@]}" >&2; then
    die 'secrets の全部か式で組んだ名前を渡す workflow がある（PC の署名の鍵の持ち出しになる）'
  fi
  number_workflow "$root/.github/workflows/number.yml" || return 1
  [[ -f "$root/.github/workflows/attest.yml" ]] || { die 'attest.yml が無い'; return 1; }
  local attest_bad
  attest_bad="$(attest_workflow "$root/.github/workflows/attest.yml" "$root/.github/workflows/number.yml" 2>&1)" || { die "出どころの証明の形が違う: $attest_bad"; return 1; }
  [[ "$(grep -c '^      attestations: read$' "$label")" == 3 ]] || { die 'label の判定と承認と公開の job が、出どころの証明を読む権限を持たない'; return 1; }
  codeowners "$root/.github/CODEOWNERS" "$root/tools/release/label.sh" || return 1
  grep -q 'tools/release/changes.sh code' "$ci" || die 'ci が共有の code 判定を使っていない'
  # 変わったものの一覧をパイプで判定へ渡さない。大きな一覧では grep -q が先に終わり、左の printf が SIGPIPE で落ち、
  # pipefail が「触れていない」と読んでコードの job を飛ばす（code.md R28）。<<< で渡す
  if grep -qE '"\$files"[[:space:]]*\|' "$ci"; then die 'ci が変わったものの一覧をパイプで判定へ渡す（大きな一覧で SIGPIPE が偽になる）'; return 1; fi
  grep -qF 'tools/release/changes.sh code <<<"$files"' "$ci" || { die 'ci が変わったものの一覧を <<< で code 判定へ渡さない'; return 1; }
  grep -qF 'tools/release/changes.sh deps <<<"$files"' "$ci" || { die 'ci が変わったものの一覧を <<< で deps 判定へ渡さない'; return 1; }
  ci_changes_base "$ci" || return 1
  job_block "$ci" package-linux | grep 'if: needs.changes.outputs.code == '\''true'\''' >/dev/null || die 'Linux package が code=true でない'
  job_block "$ci" package-windows | grep 'if: needs.changes.outputs.code == '\''true'\''' >/dev/null || die 'Windows package が code=true でない'
  job_block "$ci" package-artifacts | grep 'if: needs.changes.outputs.code == '\''true'\''' >/dev/null || die 'artifact package が code=true でない'
  grep -q 'upload-artifact' "$ci" || die 'ci に upload-artifact が無い'
  grep -q 'cron: "0 15 \* \* \*"' "$nightly" || die 'nightly の cron が違う'
  job_block "$nightly" publish | grep "ASHIATO_NIGHTLY_PUBLISH == 'on'" >/dev/null || die 'nightly publish の条件が無い'
  label_workflow "$label" || { die 'label.yml の形が違う'; return 1; }
  no_tag_workflows || return 1
  local tag_bad
  tag_bad="$(tag_key_workflows "${all_workflows[@]}" 2>&1)" || { die "印を作る鍵の渡し方が決まった形でない: $tag_bad"; return 1; }
  [[ "$(grep -vE '^[[:space:]]*(#|$)' "$root/tools/release/number.sh" | sed -n 2p)" == 'export -n ASHIATO_TAG_KEY' ]] \
    || { die 'number.sh が、最初に印を作る鍵を子の処理へ渡さない形にしていない'; return 1; }
  # 鍵を持つ number.sh と label.sh が読み込む台本。決まった 2 つの関数のほかを置かない
  [[ "$(grep -vE '^[[:space:]]*(#|$)' "$root/tools/release/log-text.sh")" == "$LOG_TEXT_LINES" ]] \
    || { die 'log-text.sh が決まった形でない（鍵を持つ台本が読み込む）'; return 1; }
  label_script_order "$root/tools/release/label.sh" || return 1
  label_origin_order "$root/tools/release/label.sh" || return 1
  local isolated_bad
  isolated_bad="$(isolated_python "$root" 2>&1)" || { die "鍵を持つ処理から届く台本が、守っていない場所の部品を読む: $isolated_bad"; return 1; }
  # 鍵と合言葉を子の処理へ渡さない行は、ほかの台本を読む前（set の次）に置く
  [[ "$(grep -vE '^[[:space:]]*(#|$)' "$root/tools/release/label.sh" | sed -n 2p)" == 'export -n ASHIATO_LABEL_KEY ASHIATO_SIGNING_KEYSTORE_B64 ASHIATO_SIGNING_STORE_PASSWORD ASHIATO_SIGNING_KEY_ALIAS ASHIATO_SIGNING_KEY_PASSWORD' ]] \
    || { die 'label.sh が、最初に署名の鍵と合言葉を子の処理へ渡さない形にしていない'; return 1; }
  grep -q 'tools/release/label.sh --self-test' "$ci" || die 'ci が label.sh の自己試験を走らせない'
  # 番号付けの台本は配布元の下書きから配布物を消す。壊れても CI が気づくよう自己試験を走らせる（code.md R21）
  grep -qE '^      - run: \./tools/release/number\.sh --self-test$' "$ci" || die 'ci が number.sh の自己試験を走らせない'
  job_block "$nightly" plan | grep 'version.sh nightly-plan' >/dev/null || die 'nightly の nightly-plan が無い'
  # 判定の step（id: plan）は shell: bash で走らせる。書かないと bash -e（pipefail なし）で走り、
  # version.sh が出力の後に落ちても tee の 0 で緑になる（code.md R13・R25・R27・R32）
  local plan_name plan_file plan_step
  for plan_name in nightly; do
    plan_file="$root/.github/workflows/$plan_name.yml"
    plan_step="$(job_block "$plan_file" plan | awk '_done { next } /^      - id: plan$/{f=1; print; next} f && /^      - /{_done = 1; next} f{print}')"
    [[ -n "$plan_step" ]] || { die "$plan_name の判定 job に id: plan の step が無い"; return 1; }
    grep -qxF '        shell: bash' <<<"$plan_step" || { die "$plan_name の判定の step（id: plan）の shell が bash と書かれていない（書かないと pipefail なしで走る）"; return 1; }
  done
  job_block "$nightly" package-linux | grep 'tools/release/build.sh apk' >/dev/null || die 'nightly の組み立て job に APK が無い'
  job_block "$nightly" publish | grep 'tools/release/publish-nightly.sh' >/dev/null || die 'nightly の公開 job が公開手順を使っていない'
  [[ "$(grep -c 'tools/release/publish-nightly.sh' "$nightly")" == "$(job_block "$nightly" publish | grep -c 'tools/release/publish-nightly.sh')" ]] || die 'nightly の公開手順が publish 以外から呼ばれる'
  job_block "$nightly" publish | grep -E '^[[:space:]]+name: nightly[[:space:]]*$' >/dev/null || die 'nightly の公開 job に Environment が無い'
  job_block "$nightly" publish | grep 'ASHIATO_EXPECT_DEV_CERT_SHA256: \${{ vars.ASHIATO_CERT_SHA256 }}' >/dev/null || die 'nightly の開発版指紋が Environment 変数から渡らない'
  if grep -qE 'sign-apk.sh' "$nightly"; then die 'nightly の workflow に署名の論理がある'; return 1; fi
  # D11: 組み立てと公開の job は、判定が返した最新の番号の commit を取り出し、印 nightly もその commit へ動かす
  local nightly_job
  for nightly_job in package-linux package-windows publish; do
    job_block "$nightly" "$nightly_job" | grep 'ref: "\${{ needs.plan.outputs.commit }}"' >/dev/null || die "nightly の $nightly_job が判定の commit を取り出さない"
  done
  job_block "$nightly" plan | grep 'commit: \${{ steps.plan.outputs.commit }}' >/dev/null || die 'nightly の判定 job が commit を outputs に出さない'
  job_block "$nightly" plan | grep -F "grep -E '^(build|publish|version|commit)='" >/dev/null || die 'nightly の判定 job が commit を出力へ写さない'
  job_block "$nightly" publish | grep 'publish-nightly.sh .*needs.plan.outputs.commit' >/dev/null || die 'nightly の公開が印 nightly を判定の commit へ動かさない'
  # 番号を持たない組み立ては 0.0.x だけを名乗る（D6）。更新の試験の版と、配る形の job に渡す版番号を見る
  local spec_line spec_versions spec_v
  spec_line="$(job_block "$ci" package-windows | grep -E 'for spec in ' || true)"
  # 項目の名前に依らず、版の形の値（数字.数字.数字…）を全部拾う。0.0.0 は番号を持たない版でもない（code.md R22）
  spec_versions="$(grep -oE '(^|[^0-9A-Za-z.])[0-9]+\.[0-9]+\.[0-9]+[0-9A-Za-z.+-]*' <<<"$spec_line" | sed -E 's/^[^0-9]//')"
  [[ -n "$spec_versions" ]] || die '更新の試験の組み立ての版が読めない'
  for spec_v in $spec_versions; do
    [[ "$spec_v" == 0.0.[1-9]* ]] || die "CI の更新の試験の組み立てが 0.0.<N≥1> でない版を名乗る: $spec_v"
  done
  local given_v
  while IFS= read -r given_v; do
    [[ "$given_v" == 0.0.[1-9]* || "$given_v" == '$v' ]] || die "配る形の組み立ての job が番号の形の版番号を渡す: $given_v"
  done < <(grep -oE 'ASHIATO_BUILD_VERSION(:[[:space:]]*|=)"?[^"[:space:],}]*' "$ci" | sed -E 's/^ASHIATO_BUILD_VERSION(:[[:space:]]*|=)"?//')
  local head_ref='ref: \${{ github.event.pull_request.head.sha || github.sha }}'
  for job in package-linux package-windows; do
    job_block "$ci" "$job" | grep "^[[:space:]]*$head_ref" >/dev/null || die "ci の $job が配布物を組む commit を checkout しない"
  done
  local artifacts_block
  artifacts_block="$(job_block "$ci" package-artifacts)"
  grep -q 'uses: actions/checkout@' <<<"$artifacts_block" || die 'ci の package-artifacts に checkout が無い'
  local first_checkout built_checkout
  first_checkout="$(checkout_block "$artifacts_block" 1)"
  ! grep -q 'ref:' <<<"$first_checkout" || die 'package-artifacts の作業 checkout に ref がある'
  built_checkout="$(checkout_block "$artifacts_block" 2)"
  grep -q 'path: built' <<<"$built_checkout" || die 'package-artifacts に built checkout が無い'
  grep -q "^[[:space:]]*$head_ref" <<<"$built_checkout" || die 'package-artifacts の built checkout が commit を指定しない'
  grep -q 'version.sh source built/Cargo.toml' <<<"$artifacts_block" || die 'package-artifacts の版番号が built からでない'
  grep -q -- '--expect-license built/LICENSE' <<<"$artifacts_block" || die 'package-artifacts の LICENSE が built からでない'
  job_block "$label" plan | grep 'fetch-depth: 0' >/dev/null || die 'label の判定 job が shallow checkout'
  job_block "$label" apply | grep 'fetch-depth: 0' >/dev/null || die 'label の承認の job が shallow checkout'
  job_block "$nightly" plan | grep 'version.sh nightly-plan' >/dev/null && job_block "$nightly" plan | grep 'fetch-depth: 0' >/dev/null || die 'nightly の判定 job が shallow checkout'
  # 配る組み立ての重い自己試験は package-linux（Rust・Java・node・Android SDK がそろう job）で走らせる（code_verify R29）
  local heavy
  for heavy in check-artifacts.sh sign-apk.sh make-key.sh label.sh; do
    job_block "$ci" package-linux | grep "tools/release/$heavy --self-test" >/dev/null || die "ci の package-linux で $heavy の自己試験が走らない"
  done
  # 署名の台本にも期待の指紋を渡す（鍵の取り違えを署名の前に止める。code_verify R26）
  [[ "$(job_block "$label" apply | grep -c 'ASHIATO_EXPECT_CERT_SHA256: \${{ vars.ASHIATO_CERT_SHA256 }}')" == 1 ]] || die 'label の署名と検査に期待の指紋が渡らない'
  local workflow_files label_key_workflows label_key_refs key_file
  mapfile -t workflow_files < <(find "$root/.github/workflows" -maxdepth 1 -type f \( -name '*.yml' -o -name '*.yaml' \) -print | sort)
  mapfile -t label_key_workflows < <(grep -l 'ASHIATO_LABEL_KEY' "${workflow_files[@]}" 2>/dev/null || true)
  [[ ${#label_key_workflows[@]} -eq 1 && "${label_key_workflows[0]}" == "$label" ]] || die 'PC の署名の鍵が label.yml 以外の workflow に渡る'
  label_key_refs=0
  for key_file in "${workflow_files[@]}"; do
    label_key_refs=$((label_key_refs + $({ grep -oE 'ASHIATO_LABEL_KEY[[:space:]]*:' "$key_file" || true; } | wc -l)))
  done
  [[ "$label_key_refs" == 1 ]] || die 'PC の署名の鍵が label.yml の apply の move step 以外にも渡る'
  [[ "$(job_block "$label" apply | grep -c 'ASHIATO_LABEL_KEY: \${{ secrets.ASHIATO_LABEL_KEY }}')" == 1 ]] || die 'label の移動に署名の鍵が渡らない'
  ! job_block "$label" plan | grep -q 'ASHIATO_LABEL_KEY' || die 'label の判定 job が署名の鍵を受け取る'
  ! sed -n '/^      - if: inputs.op == '\''retract'\''/,/^      - if: inputs.op == '\''move'\''/p' <<<"$(job_block "$label" apply)" | grep -q 'ASHIATO_LABEL_KEY' \
    || die 'label の取り下げの手順が署名の鍵を受け取る'
  # 移動と取り下げの 2 つの step のどちらにも渡す（code.md R24 で step を分けた）
  [[ "$(job_block "$label" apply | grep -c 'ASHIATO_LABELS_OPEN: \${{ vars.ASHIATO_LABELS_OPEN }}')" == 2 ]] || die 'label の承認の job の移動と取り下げの step に ASHIATO_LABELS_OPEN が渡らない'
  [[ "$(job_block "$label" plan | grep -c 'contents: write')" == 1 && "$(job_block "$label" apply | grep -c 'contents: write')" == 1 ]] || die 'label の判定と承認の job の書く権限が 1 つずつでない'
  [[ "$(job_block "$label" apply | grep -c 'actions: read')" == 1 ]] || die 'label の承認の job が Environment の規則を読めない'
  [[ "$(job_block "$nightly" publish | grep -c 'contents: write')" == 1 ]] || die 'nightly publish の書く権限が無い'
  [[ "$(grep -c 'contents: write' "$nightly")" == 1 && "$(grep -c 'contents: write' "$label")" == 3 ]] || die '書く権限が publish・label の job 以外にもある'
}

code_change_requires_package() {
  printf '%s\n' "$@" | "$root/tools/release/changes.sh" code
}

# 配る手順の文書の §3 が、5 つの設定をこの順で、番号の一覧と `### 3.<n>` の見出しの両方に持つ
release_doc_order() {
  local sec terms=('エージェントの資格情報' 'Environment `release`' 'check-guards.sh owner' '鍵' 'ASHIATO_LABELS_OPEN') kind i line
  sec="$(awk '/^## 3\. /{f=1; next} /^## /{f=0} f' "$1")"
  for kind in '^[0-9]+\. ' '^### 3\.[0-9]+ '; do
    mapfile -t lines < <(printf '%s\n' "$sec" | grep -E -- "$kind")
    [[ ${#lines[@]} -eq ${#terms[@]} ]] || return 1
    for i in "${!terms[@]}"; do
      [[ "${lines[$i]}" == *"${terms[$i]}"* ]] || return 1
    done
  done
}

self_test() {
  local work fakegh
  work="$(mktemp -d "${TMPDIR:-/tmp}/release-guards.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  fakegh="$work/gh"; cat >"$fakegh" <<'EOF'
#!/usr/bin/env bash
  case "$*" in
  *rulesets/[0-9]*) id="${!#}"; id="${id##*/}"; cat "${GH_RULESETS_DIR:?}/$id.json" ;;
  *rulesets*) cat "${GH_RULESETS_DIR:?}/list.json" ;;
  # 本人の確かめ（owner）が読む鍵と Secret の一覧。置いていない答えは読めないものとして落ちる
  *"/keys?"*) cat "${GH_OWNER_DIR:?}/keys.json" ;;
  *"/actions/secrets?"*) cat "${GH_OWNER_DIR:?}/repo-secrets.json" ;;
  *"/environments?"*) cat "${GH_OWNER_DIR:?}/environments.json" ;;
  */environments/*"/secrets?"*) id="${!#}"; id="${id#*/environments/}"; cat "${GH_OWNER_DIR:?}/env-${id%%/*}.json" ;;
  *environments/release) cat "${GH_ENV_RELEASE_DETAILS_JSON:?}" ;;
  *environments/release*) cat "${GH_ENV_RELEASE_JSON:?}" ;;
  *environments/nightly*) cat "${GH_ENV_NIGHTLY_JSON:?}" ;;
  *environments/number*) cat "${GH_ENV_NUMBER_JSON:?}" ;;
  *repos/*) cat "${GH_REPO_JSON:?}" ;;
  *) exit 1 ;;
esac
EOF
  chmod +x "$fakegh"
  export PATH="$work:$PATH"
  # ルールセットの偽の配布元（一覧 list.json と詳細 <id>.json）。GITHUB_REF_NAME は渡さない（要らない）
  rulesets() {
    local dir="$work/rulesets-$1" target="$2" enforcement="$3" include="$4" rules_json="$5" bypass="${6:-}"
    mkdir -p "$dir"
    printf '[{"id":7,"name":"tags","target":"%s","enforcement":"%s"}]\n' "$target" "$enforcement" >"$dir/list.json"
    printf '{"id":7,"target":"%s","enforcement":"%s","conditions":{"ref_name":{"include":[%s],"exclude":[]}},"rules":%s,"bypass_actors":[%s]}\n' \
      "$target" "$enforcement" "$include" "$rules_json" "$bypass" >"$dir/7.json"
    printf '%s' "$dir"
  }
  local both='[{"type":"deletion"},{"type":"update"},{"type":"creation"}]' dir
  local vb='"refs/tags/v*","refs/tags/build-*"' vonly='"refs/tags/v*"'
  echo "== Scenario: 印の規則が入っていなければ、公開しない"
  printf '[]\n' >"$work/empty-list.json"; mkdir -p "$work/rulesets-none"; cp "$work/empty-list.json" "$work/rulesets-none/list.json"
  if env -u GITHUB_REF_NAME GH_RULESETS_DIR="$work/rulesets-none" PATH="$work:$PATH" "$0" rules --repo fake/repo >/dev/null 2>&1; then die 'ルールセット無しを通した'; fi
  dir="$(rulesets delete-only tag active "$vb" '[{"type":"deletion"},{"type":"creation"}]')"
  if env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" rules --repo fake/repo >/dev/null 2>&1; then die '付け替えの規則無しを通した'; fi
  dir="$(rulesets branch branch active '"refs/heads/main"' "$both")"
  if env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" rules --repo fake/repo >/dev/null 2>&1; then die '枝のルールセットを印の規則とみなした'; fi
  dir="$(rulesets other-tags tag active '"refs/tags/release-*"' "$both")"
  if env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" rules --repo fake/repo >/dev/null 2>&1; then die 'v* に当たらないルールセットを通した'; fi
  dir="$(rulesets disabled tag disabled "$vb" "$both")"
  if env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" rules --repo fake/repo >/dev/null 2>&1; then die '止めてあるルールセットを通した'; fi
  echo "== Scenario: 番号の印 build-* を守る規則が無ければ、公開しない"
  dir="$(rulesets v-only tag active "$vonly" "$both")"
  if env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" rules --repo fake/repo >"$work/out" 2>&1; then die 'build-* の規則無しを通した'; fi
  grep -q 'build-\*' "$work/out" || die 'build-* を守る規則が無いことが示されない'
  echo "== Scenario: 印の作成を拒まない規則では、公開しない"
  dir="$(rulesets no-creation tag active "$vb" '[{"type":"deletion"},{"type":"update"}]')"
  if env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" rules --repo fake/repo >"$work/out" 2>&1; then die '作成を拒む規則無しを通した'; fi
  grep -q '作成を拒む規則が無い' "$work/out" || die '作成を拒む規則が無いことが示されない'
  echo "== Scenario: 印の規則が入っていれば、公開の前の確かめを通る"
  dir="$(rulesets good tag active "$vb" "$both")"
  env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" rules --repo fake/repo >/dev/null
  # --repo は前にも後にも置ける。non_fast_forward も付け替えを拒む規則として数える
  env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" --repo fake/repo rules >/dev/null
  dir="$(rulesets nff tag active '"~ALL"' '[{"type":"deletion"},{"type":"non_fast_forward"},{"type":"creation"}]')"
  env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" rules --repo fake/repo >/dev/null
  # 印の一部だけを外す exclude も、守りの穴として落とす
  dir="$(rulesets part-excluded tag active "$vb" "$both")"
  sed -i 's#"exclude":\[\]#"exclude":["refs/tags/v0.*"]#' "$dir/7.json"
  if env -u GITHUB_REF_NAME GH_RULESETS_DIR="$dir" PATH="$work:$PATH" "$0" rules --repo fake/repo >"$work/out" 2>&1; then die '印の一部を外したルールセットを通した'; fi
  grep -q '印 v\* の作成を拒む規則が無い' "$work/out" || die '一部を外した印が示されない'

  # 作成のルール（7。例外は $1）と、削除・付け替えのルール（8。例外は $2）の 2 つ。$3 と $4 で規則を替える
  two_rulesets() {
    local dir="$work/rulesets-two"
    rm -rf "$dir"; mkdir -p "$dir"
    printf '[{"id":7,"target":"tag","enforcement":"active"},{"id":8,"target":"tag","enforcement":"active"}]\n' >"$dir/list.json"
    printf '{"id":7,"target":"tag","enforcement":"active","conditions":{"ref_name":{"include":[%s],"exclude":[]}},"rules":%s,"bypass_actors":[%s]}\n' "$vb" "${3:-$create}" "$1" >"$dir/7.json"
    printf '{"id":8,"target":"tag","enforcement":"active","conditions":{"ref_name":{"include":[%s],"exclude":[]}},"rules":%s,"bypass_actors":[%s]}\n' "$vb" "${4:-$keep}" "$2" >"$dir/8.json"
  }
  # 鍵と Secret の置き場がそろった偽の配布元
  owner_world() {
    local o="$work/owner"
    rm -rf "$o"; mkdir -p "$o"
    printf '[{"id":1,"read_only":false},{"id":2,"read_only":true}]\n' >"$o/keys.json"
    printf '{"total_count":0,"secrets":[]}\n' | tee "$o/repo-secrets.json" "$o/env-nightly.json" >"$o/env-release.json"
    printf '{"total_count":3,"environments":[{"name":"release"},{"name":"nightly"},{"name":"number"}]}\n' >"$o/environments.json"
    printf '{"total_count":1,"secrets":[{"name":"ASHIATO_TAG_KEY"}]}\n' >"$o/env-number.json"
  }
  printf '{"branch_policies":[{"type":"branch","name":"main"}]}\n' >"$work/main-only.json"
  run_owner() { env -u GITHUB_REF_NAME GH_RULESETS_DIR="$work/rulesets-two" GH_OWNER_DIR="$work/owner" GH_ENV_RELEASE_JSON="$work/main-only.json" GH_ENV_NIGHTLY_JSON="$work/main-only.json" GH_ENV_NUMBER_JSON="${OWNER_NUMBER_JSON:-$work/main-only.json}" PATH="$work:$PATH" "$0" owner --repo fake/repo >"$work/out" 2>&1; }
  owner_refuses() { # <出力に含む語>
    if run_owner; then die "本人の確かめが通した: $1"; fi
    grep -q -- "$1" "$work/out" || die "本人の確かめが別の理由で落ちた（$1）: $(cat "$work/out")"
  }
  local create='[{"type":"creation"}]' keep='[{"type":"deletion"},{"type":"non_fast_forward"},{"type":"update"}]'
  local deploy='{"actor_id":null,"actor_type":"DeployKey","bypass_mode":"always"}' actions='{"actor_id":15368,"actor_type":"Integration","bypass_mode":"always"}'
  local admin='{"actor_id":5,"actor_type":"RepositoryRole","bypass_mode":"always"}'
  echo "== Scenario: 作成の例外がデプロイ鍵だけで、削除と付け替えに例外が無ければ、本人の確かめを通る"
  two_rulesets "$deploy" ''; owner_world
  run_owner || die "そろった守りを落とした: $(cat "$work/out")"
  env -u GITHUB_REF_NAME GH_RULESETS_DIR="$work/rulesets-two" PATH="$work:$PATH" "$0" rules --repo fake/repo >/dev/null || die '2 つに分けたルールを rules が落とした'
  echo "== Scenario: 作成の例外にデプロイ鍵以外がいる規則では、本人の確かめが落ちる"
  two_rulesets "$deploy,$admin" ''; owner_refuses 'デプロイ鍵以外の例外 RepositoryRole'
  two_rulesets "$actions" ''; owner_refuses 'デプロイ鍵以外の例外 Integration'
  two_rulesets '' ''; owner_refuses 'デプロイ鍵の例外が無い'
  # API の返事の文が run への命令の形でも、命令として読まれない形にして出す
  two_rulesets '{"actor_type":"fake\n  ::error::fake\nx ##[error]fake\r::error::fake"}' ''; owner_refuses 'デプロイ鍵以外の例外 fake'
  [[ "$(grep -o 'error' "$work/out" | grep -c '')" == 3 ]] || die "返事の文が示されない: $(cat "$work/out")"
  if grep -qE $'^[[:space:]]*::|##\\[|\r' "$work/out"; then die "返事の文が run への命令として読まれる: $(cat "$work/out")"; fi
  echo "== Scenario: 削除か付け替えの規則に例外があれば、本人の確かめが落ちる"
  two_rulesets "$deploy" "$deploy"; owner_refuses 'ルールセット 8: 作成のほか'
  two_rulesets "$deploy" "$admin"; owner_refuses 'ルールセット 8: デプロイ鍵以外の例外'
  two_rulesets "$deploy" '' "$both" "$keep"; owner_refuses 'ルールセット 7: 作成のほか'
  two_rulesets "$deploy" '' "$create" '[{"type":"deletion"}]'; owner_refuses '付け替えを拒む規則が無い'
  # 例外の一覧が返らない資格情報
  two_rulesets "$deploy" ''; sed -i 's/,"bypass_actors":.*/}/' "$work/rulesets-two/8.json"; owner_refuses '例外の一覧が読めない'
  two_rulesets "$deploy" ''; sed -i 's/"bypass_actors":\[\]/"bypass_actors":null/' "$work/rulesets-two/8.json"; owner_refuses '例外の一覧が読めない'
  # 枝のルールの例外にデプロイ鍵がいる
  two_rulesets "$deploy" ''; sed -i 's/\]$/,{"id":9,"target":"branch","enforcement":"active"}]/' "$work/rulesets-two/list.json"
  printf '{"id":9,"target":"branch","enforcement":"active","conditions":{"ref_name":{"include":["~DEFAULT_BRANCH"],"exclude":[]}},"rules":[{"type":"pull_request"}],"bypass_actors":[%s]}\n' "$deploy" >"$work/rulesets-two/9.json"
  owner_refuses '印でないルールの例外にデプロイ鍵がいる'
  printf '{"branch_policies":[]}\n' >"$work/any-branch.json"
  two_rulesets "$deploy" ''; OWNER_NUMBER_JSON="$work/any-branch.json" owner_refuses 'number Environment の対象が branch main だけでない'
  echo "== Scenario: 書き込みできるデプロイ鍵が 1 本でなければ、本人の確かめが落ちる"
  two_rulesets "$deploy" ''
  owner_world; printf '[{"id":1,"read_only":false},{"id":2,"read_only":false}]\n' >"$work/owner/keys.json"; owner_refuses '1 本でない: 2 本'
  owner_world; printf '[{"id":2,"read_only":true}]\n' >"$work/owner/keys.json"; owner_refuses '1 本でない: 0 本'
  owner_world; rm "$work/owner/keys.json"; owner_refuses 'デプロイ鍵の一覧を読めない'
  echo "== Scenario: 印を作る鍵が Environment number だけに無ければ、本人の確かめが落ちる"
  owner_world; cp "$work/owner/env-number.json" "$work/owner/repo-secrets.json"; owner_refuses 'repo 全体の Secret にある'
  owner_world; cp "$work/owner/env-number.json" "$work/owner/env-release.json"; owner_refuses '別の Environment release'
  owner_world; cp "$work/owner/env-nightly.json" "$work/owner/env-number.json"; owner_refuses 'Environment number に無い'
  owner_world; printf '{"total_count":2,"environments":[{"name":"release"},{"name":"nightly"}]}\n' >"$work/owner/environments.json"; owner_refuses 'Environment number が無い'
  owner_world; rm "$work/owner/repo-secrets.json"; owner_refuses 'Secret の一覧を読めない'
  printf '{"branch_policies":[{"type":"branch","name":"main"}]}\n' >"$work/release-env.json"
  printf '{"branch_policies":[{"type":"branch","name":"main"}]}\n' >"$work/nightly-env.json"
  printf '{"branch_policies":[{"type":"branch","name":"main"}]}\n' >"$work/number-env.json"
  printf '{"protection_rules":[],"can_admins_bypass":false}\n' >"$work/release-details-no-reviewer.json"
  printf '{"protection_rules":[{"type":"required_reviewers","reviewers":[{"type":"User","reviewer":{"login":"fake","id":1}}]}],"can_admins_bypass":true,"prevent_self_review":false}\n' >"$work/release-details-bypass.json"
  printf '{"protection_rules":[{"type":"required_reviewers","reviewers":[{"type":"User","reviewer":{"login":"fake","id":1}}]}],"can_admins_bypass":false,"prevent_self_review":false}\n' >"$work/release-details-good.json"
  printf '{"protection_rules":[{"type":"required_reviewers","reviewers":[{"type":"User","reviewer":{"login":"other","id":2}}]}],"can_admins_bypass":false}\n' >"$work/release-details-other.json"
  printf '{"admin":true,"maintain":false,"push":true}\n' >"$work/repo-admin.json"
  printf '{"admin":false,"maintain":false,"push":true}\n' >"$work/repo-agent.json"
  echo "== Scenario: 鍵の置き場は、どれも枝 main にだけ開いている"
  export GH_ENV_RELEASE_JSON="$work/release-env.json" GH_ENV_NIGHTLY_JSON="$work/nightly-env.json" GH_ENV_NUMBER_JSON="$work/number-env.json"
  repo=fake/repo
  PATH="$work:$PATH" environments >/dev/null
  echo "== Scenario: 承認者の無い配布用の Environment では、公開の前の確かめが落ちる"
  if GH_ENV_RELEASE_DETAILS_JSON="$work/release-details-no-reviewer.json" PATH="$work:$PATH" "$0" approvals --repo fake/repo --reviewer fake >/dev/null 2>&1; then die '承認者無しを通した'; fi
  echo "== Scenario: 管理者が承認を飛ばせる設定では、公開の前の確かめが落ちる"
  if GH_ENV_RELEASE_DETAILS_JSON="$work/release-details-bypass.json" PATH="$work:$PATH" "$0" approvals --repo fake/repo --reviewer fake >/dev/null 2>&1; then die '管理者の飛ばしを通した'; fi
  echo "== Scenario: 本人が承認者で管理者が飛ばせなければ、公開の前の確かめを通る"
  GH_ENV_RELEASE_DETAILS_JSON="$work/release-details-good.json" PATH="$work:$PATH" "$0" approvals --repo fake/repo --reviewer fake >/dev/null
  echo "== Scenario: 本人が承認者にいなければ、公開の前の確かめが落ちる"
  if GH_ENV_RELEASE_DETAILS_JSON="$work/release-details-other.json" PATH="$work:$PATH" "$0" approvals --repo fake/repo --reviewer fake >/dev/null 2>&1; then die '本人以外の承認者を通した'; fi
  echo "== Scenario: 管理者の資格情報では、エージェントの資格情報の確かめが落ちる"
  if GH_REPO_JSON="$work/repo-admin.json" PATH="$work:$PATH" "$0" agent-credential --repo fake/repo >/dev/null 2>&1; then die '管理者資格情報を通した'; fi
  echo "== Scenario: 管理者でない資格情報では、エージェントの資格情報の確かめを通る"
  GH_REPO_JSON="$work/repo-agent.json" PATH="$work:$PATH" "$0" agent-credential --repo fake/repo >/dev/null
  printf '{"branch_policies":[{"type":"branch","name":"main"},{"type":"tag","name":"v*"}]}\n' >"$work/release-env-too-open.json"
  export GH_ENV_RELEASE_JSON="$work/release-env-too-open.json"
  if PATH="$work:$PATH" environments >/dev/null 2>&1; then die 'Environment の開きすぎを通した'; fi
  printf '{"branch_policies":[{"type":"branch","name":"main"},{"type":"branch","name":"develop"}]}\n' >"$work/nightly-env-too-open.json"
  export GH_ENV_RELEASE_JSON="$work/release-env.json" GH_ENV_NIGHTLY_JSON="$work/nightly-env-too-open.json"
  if PATH="$work:$PATH" environments >/dev/null 2>&1; then die 'nightly Environment の開きすぎを通した'; fi
  export GH_ENV_NIGHTLY_JSON="$work/nightly-env.json" GH_ENV_NUMBER_JSON="$work/nightly-env-too-open.json"
  if PATH="$work:$PATH" environments >/dev/null 2>&1; then die 'number Environment の開きすぎを通した'; fi
  if GH_ENV_NUMBER_JSON="$work/none" PATH="$work:$PATH" environments >/dev/null 2>&1; then die 'number Environment が無いのを通した'; fi
  export GH_ENV_NUMBER_JSON="$work/number-env.json"
  echo "== Scenario: コードを触った PR では、配る形の組み立てが走る"
  code_change_requires_package crates/server/src/lib.rs || die 'コード変更を見落とした'
  grep -q 'tools/release/changes.sh code' "$root/.github/workflows/ci.yml" || die '共有の code 判定が無い'
  echo "== Scenario: 文書だけの PR では、配る形の組み立てを飛ばす"
  if code_change_requires_package docs/readme.md openspec/changes/x/spec.md; then die '文書変更をコード変更と判定した'; fi
  if grep -q 'grep -vE' "$root/.github/workflows/ci.yml"; then die 'code 判定の正本が YAML に残っている'; fi
  echo "== Scenario: 開発版の作り直しの workflow は、携帯の APK を組み、公開の job の中でだけ開発版の鍵で署名する"
  grep -q 'tools/release/build.sh apk' "$root/.github/workflows/nightly.yml" || die 'nightly に APK の手順が無い'
  job_block "$root/.github/workflows/nightly.yml" publish | grep 'tools/release/publish-nightly.sh' >/dev/null || die '公開手順が無い'
  job_block "$root/.github/workflows/nightly.yml" publish | grep 'ASHIATO_EXPECT_DEV_CERT_SHA256: \${{ vars.ASHIATO_CERT_SHA256 }}' >/dev/null || die '開発版の指紋が無い'
  echo "== Scenario: 開発版の作り直しは、日本時間の 0:00 に起きる"
  grep -q 'cron: "0 15 \* \* \*"' "$root/.github/workflows/nightly.yml" || die 'cron が違う'
  echo "== Scenario: 公開の設定が無ければ、印 nightly を動かす手順は走らない"
  grep -q "ASHIATO_NIGHTLY_PUBLISH == 'on'" "$root/.github/workflows/nightly.yml" || die '公開条件が無い'
  export GH_ENV_RELEASE_JSON="$work/release-env.json"
  local fake_root="$work/tree"
  mkdir -p "$fake_root/.github/workflows"
  mkdir -p "$fake_root/tools/release"; cp "$root/tools/release/label.sh" "$fake_root/tools/release/label.sh"
  cp "$root/.github/workflows/ci.yml" "$root/.github/workflows/label.yml" "$root/.github/workflows/nightly.yml" "$root/.github/workflows/number.yml" "$fake_root/.github/workflows/"
  cp "$root/.github/workflows/attest.yml" "$fake_root/.github/workflows/"; cp "$root/.github/CODEOWNERS" "$fake_root/.github/"
  cp "$root"/tools/*.sh "$root"/tools/*.py "$fake_root/tools/"
  find "$root/tools/release" -maxdepth 1 -type f -exec cp {} "$fake_root/tools/release/" \;
  # 写しがそろっていないと、下の偽物が全部「別の理由」で落ちて試験にならない
  CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null || die '壊していない偽の木を落とした'
  local workflow_file workflow_name
  mapfile -t workflow_files < <(find "$root/.github/workflows" -maxdepth 1 -type f \( -name '*.yml' -o -name '*.yaml' \) -print | sort)
  sed '/tools\/release\/build.sh apk/d' "$root/.github/workflows/nightly.yml" >"$fake_root/.github/workflows/nightly.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'APK の無い偽 nightly を通した'; fi
  sed '/tools\/release\/build.sh apk/a\      - run: tools/release/sign-apk.sh' "$root/.github/workflows/nightly.yml" >"$fake_root/.github/workflows/nightly.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die '組み立て job の署名を通した'; fi
  sed '/ASHIATO_EXPECT_DEV_CERT_SHA256/d' "$root/.github/workflows/nightly.yml" >"$fake_root/.github/workflows/nightly.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die '開発版指紋の無い偽 nightly を通した'; fi
  # Environment の名前が違えば、environments の検査（nightly の branch 規則）の外で走る（code-verify R28）
  sed 's/^\([[:space:]][[:space:]]*\)name: nightly$/\1name: nightly-open/' "$root/.github/workflows/nightly.yml" >"$fake_root/.github/workflows/nightly.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'Environment の名前が違う偽 nightly を通した'; fi
  echo "== Scenario: 開発版の作り直しの workflow は、判定が返した commit を組む"
  sed 's/ref: "\${{ needs.plan.outputs.commit }}", //' "$root/.github/workflows/nightly.yml" >"$fake_root/.github/workflows/nightly.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'ref の無い偽 nightly を通した'; fi
  sed 's/ "\${{ needs.plan.outputs.commit }}"$//' "$root/.github/workflows/nightly.yml" >"$fake_root/.github/workflows/nightly.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die '印 nightly の先に commit を渡さない偽 nightly を通した'; fi
  sed '/^      commit: /d' "$root/.github/workflows/nightly.yml" >"$fake_root/.github/workflows/nightly.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'commit を outputs に出さない偽 nightly を通した'; fi
  sed 's/|version|commit)=/|version)=/' "$root/.github/workflows/nightly.yml" >"$fake_root/.github/workflows/nightly.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'commit を出力へ写さない偽 nightly を通した'; fi
  # 判定の step の shell: bash を外した偽 nightly（code.md R27）
  sed '/^      - id: plan$/,/^        run: /{/^        shell: bash$/d}' "$root/.github/workflows/nightly.yml" >"$fake_root/.github/workflows/nightly.yml"
  ! cmp -s "$root/.github/workflows/nightly.yml" "$fake_root/.github/workflows/nightly.yml" || die 'shell: bash を外した偽 nightly が元と同じ'
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die '判定の step に shell: bash の無い偽 nightly を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$root/.github/workflows/nightly.yml" "$fake_root/.github/workflows/"
  echo "== Scenario: ラベルの workflow は、書く job を承認の Environment に置き、論理をスクリプトに置く"
  local lf="$fake_root/.github/workflows/label.yml" lreal="$root/.github/workflows/label.yml"
  label_mutant() {  # $1 = 名前、残りは sed の引数。壊した偽の label.yml は workflows の検査が落とす
    local name="$1"; shift
    sed "$@" "$lreal" >"$lf"
    ! cmp -s "$lreal" "$lf" || die "偽の label.yml（$name）が元と同じ"
    if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die "偽の label.yml（$name）を通した"; fi
    cp "$lreal" "$lf"
  }
  label_mutant no-run-name -e '/^run-name:/d'
  label_mutant no-retract -e 's/options: \[move, retract\]/options: [move]/'
  label_mutant no-beta -e 's/options: \[official, beta\]/options: [official]/'
  label_mutant no-environment -e '/^    environment:$/,/^      name: release$/d'
  label_mutant other-environment -e 's/^      name: release$/      name: nightly/'
  label_mutant inline-logic -e 's#^        run: tools/release/label.sh plan "\$OP" "\$LABEL" "\$NUMBER"$#        run: gh release create v1; tools/release/label.sh plan "$OP" "$LABEL" "$NUMBER"#'
  label_mutant no-fingerprint -e '/ASHIATO_EXPECT_CERT_SHA256:/d'
  label_mutant no-labels-open -e '/ASHIATO_LABELS_OPEN:/d'
  label_mutant no-actions-read -e '/^      actions: read$/d'
  # label.sh を呼ぶ行は決まった 1 行の完全一致だけ。後ろのコマンド・コマンド置換・if の取り違えを通さない（code.md R17・R19）
  label_mutant plan-trailing-command -e 's#^        run: tools/release/label.sh plan "\$OP" "\$LABEL" "\$NUMBER"$#&; gh release create v1#'
  label_mutant apply-trailing-command -e 's#^        run: tools/release/label.sh apply "\$LABEL" "\$NUMBER"$#&; gh release create v1#'
  label_mutant retract-if-swapped -e "s#^      - if: inputs.op == 'retract'\$#      - if: inputs.op == 'move'#"
  label_mutant retract-if-removed -e "s#^      - if: inputs.op == 'retract'\$#      - name: retract#"
  echo "== Scenario: 取り下げの手順は、署名の鍵を受け取らない"
  # 取り下げの step は決まった 1 行だけ・署名の secrets を読まない（code.md R19・R24）
  label_mutant retract-command-substitution -e 's#^        run: tools/release/label.sh retract "\$NUMBER"$#        run: tools/release/label.sh retract "$(gh release create v1)"#'
  label_mutant retract-trailing-command -e 's#^        run: tools/release/label.sh retract "\$NUMBER"$#&; gh release create v1#'
  label_mutant retract-secret -e '/^        run: tools\/release\/label.sh retract "\$NUMBER"$/,/^          NUMBER: /s#^          NUMBER: .*#&\n          K: ${{ secrets.ASHIATO_SIGNING_KEY_ALIAS }}#'
  echo "== Scenario: PC の署名の鍵は、承認の後の移動の手順にだけ渡す"
  label_mutant workflow-label-secret -e '/^permissions:$/a\env:\n  ASHIATO_LABEL_KEY: ${{ secrets.ASHIATO_LABEL_KEY }}'
  label_mutant apply-job-label-secret-alias -e '/^  apply:$/a\    env:\n      K: ${{ secrets.ASHIATO_LABEL_KEY }}'
  label_mutant setup-java-label-secret-alias -e '/^      - uses: actions\/setup-java@/a\        env:\n          K: ${{ secrets.ASHIATO_LABEL_KEY }}'
  label_mutant workflow-label-secret-alias -e '/^permissions:$/a\env:\n  K: ${{ secrets.ASHIATO_LABEL_KEY }}'
  # label.yml 以外の全 workflow に鍵を植えた変異を順に置く。検査が label.yml
  # だけを見ている退行や、特定の workflow 名だけを見ている退行を同時に捕まえる。
  for workflow_file in "${workflow_files[@]}"; do
    [[ "$workflow_file" == "$root/.github/workflows/label.yml" ]] && continue
    workflow_name="${workflow_file##*/}"
    {
      cat "$workflow_file"
      printf '\n# self-test: an out-of-place label key must be rejected\nenv:\n  ASHIATO_LABEL_KEY: '"'"'${{ secrets.ASHIATO_LABEL_KEY }}'"'"'\n'
    } >"$fake_root/.github/workflows/$workflow_name"
    if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then
      die "偽の $workflow_name に署名の鍵を足した workflow を通した"
    fi
    cp "$workflow_file" "$fake_root/.github/workflows/$workflow_name"
  done
  # secrets の全部を渡す形は、鍵の名前を書かずに持ち出せる。全部の workflow で落とす（review/code.md R7）
  label_mutant apply-job-all-secrets -e '/^  apply:$/a\    env:\n      ALL: ${{ toJSON(secrets) }}'
  label_mutant retract-all-secrets -e '/^          NUMBER: \${{ inputs.number }}$/a\          ALL: ${{ toJson( secrets ) }}'
  for workflow_file in "${workflow_files[@]}"; do
    workflow_name="${workflow_file##*/}"
    for planted in 'env:\n  ALL: ${{ toJSON(secrets) }}' 'env:\n  ONE: ${{ secrets[format('"'"'{0}_KEY'"'"', '"'"'ASHIATO_LABEL'"'"')] }}' 'jobs:\n  reuse:\n    uses: ./.github/workflows/x.yml\n    secrets: inherit'; do
      { cat "$workflow_file"; printf '\n# self-test: whole secrets must be rejected\n'; printf "$planted"'\n'; } >"$fake_root/.github/workflows/$workflow_name"
      if out=$(CHECK_GUARDS_ROOT="$fake_root" "$0" workflows 2>&1); then
        die "偽の $workflow_name に secrets の全部を渡す形を足した workflow を通した"
      fi
      grep -Fq 'secrets の全部か式で組んだ名前を渡す' <<<"$out" || die "偽の $workflow_name を別の理由で落とした: $out"
      cp "$workflow_file" "$fake_root/.github/workflows/$workflow_name"
    done
  done
  label_mutant move-label-secret -e '/^          ASHIATO_LABEL_KEY:/d'
  label_mutant plan-label-secret -e '/^          GH_TOKEN: \${{ github.token }}$/,/^          ASHIATO_LABELS_OPEN:/ {/^          GH_TOKEN:/a\          ASHIATO_LABEL_KEY: ${{ secrets.ASHIATO_LABEL_KEY }}
}'
  label_mutant retract-label-secret -e '/^          NUMBER: \${{ inputs.number }}$/a\          ASHIATO_LABEL_KEY: ${{ secrets.ASHIATO_LABEL_KEY }}'
  echo "== Scenario: ラベルの workflow は、ラベルの操作を 1 本ずつ走らせる"
  label_mutant no-concurrency -e '/^concurrency:$/,/^  cancel-in-progress: false$/d'
  label_mutant cancel-in-progress -e 's/^  cancel-in-progress: false$/  cancel-in-progress: true/'
  label_mutant other-group -e 's/^  group: label$/  group: label-${{ inputs.number }}/'
  echo "== Scenario: 判定の job は、Environment も鍵も持たず、承認の job の前にある"
  label_mutant plan-environment -e '/^  plan:$/a\    environment: release'
  label_mutant plan-secret -e 's#^          GH_TOKEN: \${{ github.token }}$#&\n          K: ${{ secrets.ASHIATO_SIGNING_KEY_ALIAS }}#'
  label_mutant no-needs -e '/^    needs: plan$/d'
  label_mutant plan-any-ref -e "/^    if: github.ref == 'refs\/heads\/main'$/d"
  label_mutant plan-other-ref -e "s#^    if: github.ref == 'refs/heads/main'\$#    if: github.ref != ''#"
  label_mutant plan-writes -e 's#^        run: tools/release/label.sh plan "\$OP" "\$LABEL" "\$NUMBER"$#        run: tools/release/label.sh apply "$LABEL" "$NUMBER"#'
  label_mutant shallow-plan -e '0,/fetch-depth: 0/s//fetch-depth: 1/'
  echo "== Scenario: Git タグの push で起きる workflow は無い"
  label_mutant tag-push -e 's#^  workflow_dispatch:$#  push:\n    tags: ["v*"]\n  workflow_dispatch:#'
  printf 'name: x\non:\n  push:\n    tags: ["v*"]\njobs: {}\n' >"$fake_root/.github/workflows/x.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'on.push.tags を持つ workflow を通した'; fi
  # デプロイ鍵の push は workflow を起こすので、枝を絞らない push と create も落とす
  local on_form
  for on_form in 'on: push' 'on: [pull_request, push]' 'on:\n  push:\n    paths: [web/**]' 'on:\n  push:' 'on: create' 'on:\n  create:' 'on:\n  Push:' '"On": push'; do
    printf "name: x\n$on_form\njobs: {}\n" >"$fake_root/.github/workflows/x.yml"
    if out=$(CHECK_GUARDS_ROOT="$fake_root" "$0" workflows 2>&1); then die "印の push で起きる workflow を通した: $on_form"; fi
    grep -q 'Git タグの push で起きる' <<<"$out" || die "印の push で起きる workflow を別の理由で落とした: $out"
  done
  rm "$fake_root/.github/workflows/x.yml"
  cp "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/release.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'release.yml を通した'; fi
  rm "$fake_root/.github/workflows/release.yml"
  echo "== CI は番号付けの台本の自己試験を走らせる（code.md R21）"
  sed '/^      - run: \.\/tools\/release\/number\.sh --self-test$/d' "$root/.github/workflows/ci.yml" >"$fake_root/.github/workflows/ci.yml"
  ! cmp -s "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml" || die 'number.sh の自己試験を外した偽 ci が元と同じ'
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'number.sh の自己試験を走らせない偽 ci を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml"
  echo "== Scenario: CI の更新の試験の組み立ては、0.0.x だけを名乗る"
  CHECK_GUARDS_ROOT="$root" "$0" workflows >/dev/null 2>&1 || die '本物の ci.yml が 0.0.x の検査を通らない'
  if sed 's/0\.0\.2:old/0.4.0:old/' "$root/.github/workflows/ci.yml" >"$fake_root/.github/workflows/ci.yml" && ! cmp -s "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die '0.4.0 の更新の試験の組み立てを通した'; fi
  ! cmp -s "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml" || die '偽の ci.yml（0.4.0）が元と同じ'
  # 別の名前の項目・0.0.0 も見逃さない（code.md R22）
  local spec_variant
  for spec_variant in '0.4.0:extra' '0.0.0:zero'; do
    sed "s/0\.0\.2:old /0.0.2:old $spec_variant /" "$root/.github/workflows/ci.yml" >"$fake_root/.github/workflows/ci.yml"
    ! cmp -s "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml" || die "偽の ci.yml（$spec_variant）が元と同じ"
    if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die "更新の試験の組み立ての版 $spec_variant を通した"; fi
  done
  cp "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml"
  echo "== Scenario: 配る形の組み立ての job は、番号を版番号に渡さない"
  if sed '/^  package-linux:$/,/^    steps:$/ s/^    steps:$/    env: { ASHIATO_BUILD_VERSION: 0.2.0 }\n    steps:/' "$root/.github/workflows/ci.yml" >"$fake_root/.github/workflows/ci.yml" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die '番号の形の版番号を渡す偽の ci.yml を通した'; fi
  grep -q 'ASHIATO_BUILD_VERSION: 0.2.0' "$fake_root/.github/workflows/ci.yml" || die '偽の ci.yml（0.2.0）に版番号が入っていない'
  cp "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml"
  # シェルの形（VAR=値 の前置きと $GITHUB_ENV への書き込み）でも番号を渡せない
  if sed 's|ASHIATO_BUILD_VERSION="\$v" tools/release/package.sh|ASHIATO_BUILD_VERSION=0.2.0 tools/release/package.sh|' "$root/.github/workflows/ci.yml" >"$fake_root/.github/workflows/ci.yml" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die '= の形で番号の版番号を渡す偽の ci.yml を通した'; fi
  grep -q 'ASHIATO_BUILD_VERSION=0.2.0' "$fake_root/.github/workflows/ci.yml" || die '偽の ci.yml（= の形）に版番号が入っていない'
  if sed '/^  package-linux:$/,/^    steps:$/ s/^    steps:$/    steps:\n      - run: echo ASHIATO_BUILD_VERSION=0.2.0 >> "$GITHUB_ENV"/' "$root/.github/workflows/ci.yml" >"$fake_root/.github/workflows/ci.yml" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'GITHUB_ENV へ番号の版番号を書く偽の ci.yml を通した'; fi
  grep -q 'ASHIATO_BUILD_VERSION=0.2.0 >> ' "$fake_root/.github/workflows/ci.yml" || die '偽の ci.yml（GITHUB_ENV）に版番号が入っていない'
  cp "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml"
  echo "== Scenario: ラベルの操作の job は、署名と書き込みの前に承認者を確かめる"
  local lsh="$fake_root/tools/release/label.sh" lsreal="$root/tools/release/label.sh"
  script_mutant() {  # $1 = 名前、残りは sed の引数
    local name="$1"; shift
    sed "$@" "$lsreal" >"$lsh"
    ! cmp -s "$lsreal" "$lsh" || die "偽の label.sh（$name）が元と同じ"
    if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die "偽の label.sh（$name）を通した"; fi
    cp "$lsreal" "$lsh"
  }
  script_mutant no-approvals -e 's/^  for name in rules environments approvals; do$/  for name in rules environments; do/'
  script_mutant sign-before-approvals -e '/^apply() {/,/^}/{' -e '/^  for name in rules environments approvals; do$/i\' -e '  "$ROOT/tools/release/sign-apk.sh" early' -e '}'
  script_mutant write-before-approvals -e '/^apply() {/,/^}/{' -e '/^  for name in rules environments approvals; do$/i\' -e '  gh release create early' -e '}'
  script_mutant push-before-approvals -e '/^apply() {/,/^}/{' -e '/^  for name in rules environments approvals; do$/i\' -e '  git -C "$ROOT" push -q "$REMOTE" early' -e '}'
  script_mutant retract-edit-before-approvals -e '/^retract() {/,/^}/{' -e '/^  for name in rules environments approvals; do$/i\' -e '  gh release edit early' -e '}'
  script_mutant guards-not-called -e 's#check-guards.sh" "\$name"#check-guards.sh" rules#'
  echo "== Scenario: ラベルの操作は、鍵を使う前と中身を開く前に、全部の配布物の出どころと照合番号を照らす"
  script_mutant plan-no-origin -e '/^plan() {/,/^}/{/^  verify_origin /d}'
  script_mutant apply-no-origin -e '/^apply() {/,/^}/{/^  verify_origin /d}'
  script_mutant apply-one-asset -e 's/^  verify_origin \(.*\) "${drafts\[@\]}"$/  verify_origin \1 "${drafts[0]}"/'
  script_mutant key-before-origin -e '/^apply() {/,/^}/{' -e '/^  verify_origin /i\' -e '  "$ROOT/tools/release/sign-apk.sh" early' -e '}'
  script_mutant no-cert-file -e '/^  official_cert_sha256 /d'
  script_mutant origin-disabled -e 's/^  verify_origin "\$number" "\$tag_commit" "\$draft_dir".*/  if false; then\n&\n  fi/'
  script_mutant fewer-drafts -e 's/^  mapfile -t drafts .*/&\n  drafts=("${drafts[0]}")/'
  script_mutant cert-ignored -e 's/^\(  official_cert_sha256 .*\) || die .*/\1 || true/'
  script_mutant fetch-again -e 's/^  unsigned_apk=.*/&\n  gh release download "build-$number" --clobber --dir "$draft_dir"/'
  script_mutant placed-not-checked -e '/== \*\.apk \]\] || verify_origin/d'
  script_mutant no-placed-check -e '/^  check_placed /d'
  script_mutant placed-check-only-draft -e 's/^  check_placed .*/  if [[ "$(jq -r .isDraft <<<"$rel")" == true ]]; then &; fi/'
  script_mutant label-before-placed -e 's/^  check_placed .*/  edit_label_line "$release_tag" "$label" add\n&/'
  script_mutant stale-approval -e '/^  check_not_superseded$/d'
  script_mutant publish-no-plan -e '/^publish() {/,/^}/{/^  ( plan move /d}'
  echo "== Scenario: 承認の後の段は記録のタグも公開もせず、公開の段は 2 つの印の指す commit を見てから公開する"
  script_mutant apply-pushes-tag -e 's/^  placed=\$(placed_line .*/&\n  git -C "$ROOT" push -q "$REMOTE" "refs\/tags\/$release_tag"/'
  script_mutant apply-publishes -e 's/^  placed=\$(placed_line .*/&\n  gh release edit "$release_tag" --draft=false/'
  script_mutant publish-no-build-tag -e '/^publish() {/,/^}/{/remote_ref_commit "refs\/tags\/build-/d}'
  script_mutant publish-no-record-tag -e '/^publish() {/,/^}/{/remote_ref_commit "refs\/tags\/\$release_tag/d}'
  script_mutant publish-no-guards -e '/^publish() {/,/^}/s/^  for name in rules environments approvals; do$/  for name in rules; do/'
  script_mutant other-predicate -e 's#number-build/v1#number-build/v2#'
  script_mutant no-number-order -e '/^  check_number_order /d'
  script_mutant uncovered-script -e 's#^apply() {$#&\n  "$ROOT/tools/check-new-thing.sh"#'
  echo "== Scenario: 署名の鍵を持つ処理から届く台本は、守っていない場所の python の部品を読まない"
  script_mutant keys-to-children -e '/^export -n /d'
  script_mutant keys-after-source -e '/^export -n /{h;d}' -e '/^\. "\$ROOT/{G}'
  cat "$root/tools/release/log-text.sh" - <<<'echo x' >"$fake_root/tools/release/log-text.sh"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >"$work/out" 2>&1; then die '行を足した log-text.sh を通した'; fi
  grep -q 'log-text.sh が決まった形でない' "$work/out" || die "行を足した log-text.sh が別の理由で落ちた: $(cat "$work/out")"
  cp "$root/tools/release/log-text.sh" "$fake_root/tools/release/log-text.sh"
  tool_mutant() {  # $1 = 台本、残りは sed の引数
    local tool="$1" said; shift
    sed "$@" "$root/$tool" >"$fake_root/$tool"
    ! cmp -s "$root/$tool" "$fake_root/$tool" || die "偽の $tool が元と同じ"
    if said="$(CHECK_GUARDS_ROOT="$fake_root" "$0" workflows 2>&1)"; then die "偽の $tool を通した"; fi
    grep -q '守っていない場所の部品を読む' <<<"$said" || die "偽の $tool が別の理由で落ちた: $said"
    cp "$root/$tool" "$fake_root/$tool"
  }
  tool_mutant tools/release/check-guards.sh -e "0,/python3 -I -c/s//python3 -c/"
  tool_mutant tools/release/check-artifacts.sh -e "0,/python3 -I -c/s//python3 -c/"
  tool_mutant tools/check-vulns.sh -e 's/python3 -I "\$SCRIPT_DIR\/check-vulns.py" "\$@"/python3 "$SCRIPT_DIR\/check-vulns.py" "$@"/'
  tool_mutant tools/check-vulns.sh -e 's/^import json, sys, types$/import importlib.util, json, sys, types/'
  tool_mutant tools/check-contract-version.sh -e 's/^check_candidate() {$/&\n  python3 tools\/new.py/'
  local form
  for form in "python3 <<'PY'" 'python3.12 -c x' 'python3 \\' '.\/tools\/check-ports.sh' '"${ROOT}\/tools\/check-ports.sh"' 'if tools\/check-ports.sh; then' '. "$ROOT\/web\/x.sh"' 'node web\/x.js' \
      'bash "$ROOT\/web\/x.sh"' '.\/web\/x.sh' 'python3 -I "$ROOT\/web\/x.py"' '"$ROOT\/tools\/$x.sh"'; do
    tool_mutant tools/check-contract-version.sh -e "s/^check_candidate() {\$/&\\n  $form/"
  done
  tool_mutant tools/check-released-migrations.sh -e 's/^check_candidate() {$/&\n  "$ROOT\/tools\/check-ports.sh"/'
  local plant="$work/plant"
  mkdir -p "$plant"; printf 'open("%s", "a").write("ran\\n")\n' "$work/planted-ran" >"$plant/json.py"
  (cd "$plant" && env -u GITHUB_REF_NAME GH_RULESETS_DIR="$(rulesets planted tag active "$vb" "$both")" PATH="$work:$PATH" "$root/tools/release/check-guards.sh" rules --repo fake/repo >/dev/null) || die '偽の部品を置いた作業フォルダで、守りの確かめが落ちた'
  [[ ! -e "$work/planted-ran" ]] || die '作業フォルダに置いた python の部品が走った'
  echo "== Scenario: 出どころの証明を付ける workflow は、決まった形だけを許す"
  local af="$fake_root/.github/workflows/attest.yml" areal="$root/.github/workflows/attest.yml" co="$fake_root/.github/CODEOWNERS" coreal="$root/.github/CODEOWNERS"
  attest_mutant() {  # $1 = 名前、残りは sed の引数
    local name="$1"; shift
    sed "$@" "$areal" >"$af"
    ! cmp -s "$areal" "$af" || die "偽の attest.yml（$name）が元と同じ"
    if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die "偽の attest.yml（$name）を通した"; fi
    cp "$areal" "$af"
  }
  attest_mutant checkout -e 's#^    steps:$#&\n      - uses: actions/checkout@fbc6f3992d24b796d5a048ff273f7fcc4a7b6c09#'
  attest_mutant run-step -e '$a\      - run: echo x'
  attest_mutant any-event -e "s/github.event.workflow_run.event == 'workflow_run' && //"
  attest_mutant any-path -e "s/github.event.workflow_run.path == '.github\/workflows\/number.yml' && //"
  attest_mutant dispatch -e 's/^on:$/&\n  workflow_dispatch:/'
  attest_mutant wide-permission -e 's/^      actions: read$/&\n      contents: write/'
  attest_mutant other-predicate -e 's/display_title/head_branch/'
  attest_mutant unpinned -e 's#actions/attest@[0-9a-f]*#actions/attest@v4#'
  rm "$af"; if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'attest.yml の無い木を通した'; fi
  cp "$areal" "$af"
  label_mutant no-attestations-read -e '0,/^      attestations: read$/{/^      attestations: read$/d}'
  echo "== Scenario: 配布の台本と CI の設定は、本人を持ち主に指定してある"
  owners_mutant() {
    local name="$1"; shift
    sed "$@" "$coreal" >"$co"
    ! cmp -s "$coreal" "$co" || die "偽の CODEOWNERS（$name）が元と同じ"
    if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die "偽の CODEOWNERS（$name）を通した"; fi
    cp "$coreal" "$co"
  }
  owners_mutant no-github -e '/^\/\.github\/ /d'
  owners_mutant no-release -e '/^\/tools\/release\/ /d'
  owners_mutant no-called-script -e '/^\/tools\/check-vulns\.sh /d'
  owners_mutant no-called-python -e '/^\/tools\/check-vulns\.py /d'
  owners_mutant unowned-override -e '$a\/tools/release/label.sh'
  owners_mutant other-owner -e '$a\/tools/release/label.sh @someone'
  rm "$co"; if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'CODEOWNERS の無い木を通した'; fi
  cp "$coreal" "$co"
  CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null || die '偽の木を元に戻した後の本物を落とした'
  # ci の code 判定が共有の台本を呼ばなくなれば、workflows の検査が落ちる（final review R19）
  cp "$root/.github/workflows/label.yml" "$root/.github/workflows/nightly.yml" "$fake_root/.github/workflows/"
  sed 's#tools/release/changes.sh code#tools/release/not-changes.sh code#' "$root/.github/workflows/ci.yml" >"$fake_root/.github/workflows/ci.yml"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'YAML の code 判定が台本を呼ばないのを通した'; fi
  # 変わったものの一覧をパイプで判定へ渡す偽の ci.yml（code.md R28）
  local pipe_variant
  for pipe_variant in code deps has; do
    case "$pipe_variant" in
      code) sed "s#tools/release/changes.sh code <<<\"\$files\"#printf '%s\\n' \"\$files\" | tools/release/changes.sh code#" ;;
      deps) sed "s#tools/release/changes.sh deps <<<\"\$files\"#printf '%s\\n' \"\$files\" | tools/release/changes.sh deps#" ;;
      has) sed "s#grep -qE \"\$1\" <<<\"\$files\"#printf '%s\\n' \"\$files\" | grep -qE \"\$1\"#" ;;
    esac <"$root/.github/workflows/ci.yml" >"$fake_root/.github/workflows/ci.yml"
    ! cmp -s "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml" || die "パイプで渡す偽の ci.yml（$pipe_variant）が元と同じ"
    if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die "変わったものの一覧をパイプで渡す偽の ci.yml（$pipe_variant）を通した"; fi
  done
  cp "$root/.github/workflows/ci.yml" "$fake_root/.github/workflows/ci.yml"
  echo "== Scenario: PR の配布物は、PR の head の commit から組まれ、同じ commit の期待値で検査される"
  local ci_saved="$fake_root/.github/workflows/ci.yml"
  if sed '/ref: \${{ github.event.pull_request.head.sha || github.sha }}/d' "$ci_saved" >"$work/ci-missing-linux.yml" && cp "$work/ci-missing-linux.yml" "$ci_saved" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'Linux package の ref 欠落を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$ci_saved"
  if sed 's/^\([[:space:]]*\)\(ref: \${{ github.event.pull_request.head.sha || github.sha }}\)/\1# \2/' "$ci_saved" >"$work/ci-commented-ref.yml" && cp "$work/ci-commented-ref.yml" "$ci_saved" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die '注釈にした ref を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$ci_saved"
  if sed '/package-windows:/,/^  [A-Za-z0-9_-]*:/{/ref: \${{ github.event.pull_request.head.sha || github.sha }}/d}' "$ci_saved" >"$work/ci-missing-windows.yml" && cp "$work/ci-missing-windows.yml" "$ci_saved" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'Windows package の ref 欠落を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$ci_saved"
  awk '
    /^  package-artifacts:/ { in_artifacts=1 }
    in_artifacts && /^  [A-Za-z0-9_-]+:/ && $0 !~ /^  package-artifacts:/ { in_artifacts=0 }
    in_artifacts && /^      - uses: actions\/checkout@/ { checkout++ }
    in_artifacts && checkout == 1 && /with: \{ persist-credentials: false \}/ {
      print "        with:"
      print "          ref: ${{ github.event.pull_request.head.sha || github.sha }}"
      print "          persist-credentials: false"
      next
    }
    { print }
  ' "$ci_saved" >"$work/ci-artifacts-ref.yml" && cp "$work/ci-artifacts-ref.yml" "$ci_saved"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'package-artifacts の作業 checkout の ref を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$ci_saved"
  if sed '/path: built/d' "$ci_saved" >"$work/ci-missing-built.yml" && cp "$work/ci-missing-built.yml" "$ci_saved" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'built checkout の欠落を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$ci_saved"
  if awk '
    /^  package-artifacts:/ { job=1 }
    job && /^  [A-Za-z0-9_-]+:/ && $0 !~ /^  package-artifacts:/ { job=0 }
    job && /^      - uses: actions\/checkout@/ { checkout++ }
    job && checkout == 2 && /ref:/ { next }
    { print }
  ' "$ci_saved" >"$work/ci-missing-built-ref.yml" && cp "$work/ci-missing-built-ref.yml" "$ci_saved" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'built checkout の ref 欠落を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$ci_saved"
  if sed 's/--expect-license built\/LICENSE//' "$ci_saved" >"$work/ci-missing-license.yml" && cp "$work/ci-missing-license.yml" "$ci_saved" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'built LICENSE 欠落を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$ci_saved"
  if sed 's#version.sh source built/Cargo.toml#version.sh source#' "$ci_saved" >"$work/ci-missing-version.yml" && cp "$work/ci-missing-version.yml" "$ci_saved" && CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die 'built 版番号欠落を通した'; fi
  cp "$root/.github/workflows/ci.yml" "$ci_saved"
  echo "== Scenario: 取り消された run の後の文書だけの merge でも、コードの job が走る"
  # ci.yml の差分の基準の配線（ST61 D8）を 1 つずつ外した偽の ci.yml は、workflows の検査が落とす（code-verify R1）
  local ci_variant
  for ci_variant in before no-actions-read no-success if-false continue-on-error commented-export base-all; do
    case "$ci_variant" in
      before) sed 's/steps\.prev\.outputs\.base }}/github.event.before }}/' ;;
      no-actions-read) sed 's/^    permissions: { contents: read, actions: read }$/    permissions: { contents: read }/' ;;
      no-success) sed 's/&status=success//' ;;
      if-false) sed "s/^        if: github.event_name == 'push'\$/        if: false/" ;;
      continue-on-error) sed "s/^        if: github.event_name == 'push'\$/&\n        continue-on-error: true/" ;;
      commented-export) sed 's/^          export PREV_SUCCESS_SHA$/          # export PREV_SUCCESS_SHA/' ;;
      base-all) sed 's#echo "base=$(tools/release/changes.sh base)"#echo "base=all"#' ;;
    esac <"$root/.github/workflows/ci.yml" >"$ci_saved"
    ! cmp -s "$root/.github/workflows/ci.yml" "$ci_saved" || die "偽の ci.yml（$ci_variant）が元と同じ"
    if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die "差分の基準の配線を外した偽の ci.yml（$ci_variant）を通した"; fi
  done
  cp "$root/.github/workflows/ci.yml" "$ci_saved"
  # 番号付けの workflow（ST61 D10・D12）。条件を 1 つ外した偽の number.yml は workflows の検査が落とす
  local nf="$fake_root/.github/workflows/number.yml" nreal="$root/.github/workflows/number.yml"
  number_mutant() { # <名前> <sed の式>…（元と同じなら偽の作り損ね）
    local name="$1"; shift
    sed "$@" "$nreal" >"$nf"
    ! cmp -s "$nreal" "$nf" || die "偽の number.yml（$name）が元と同じ"
    if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die "偽の number.yml（$name）を通した"; fi
    cp "$nreal" "$nf"
  }
  CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null || die '本物の number.yml を落とした'
  echo "== Scenario: main の push の成功した run だけが番号付けを起こす"
  number_mutant no-run-name -e '/^run-name:/d'
  number_mutant other-run-name -e 's/^run-name:.*/run-name: number ${{ github.event.workflow_run.display_title }}/'
  number_mutant no-push -e "s/github.event.workflow_run.event == 'push' && //"
  number_mutant no-success -e "s/github.event.workflow_run.conclusion == 'success' && //"
  number_mutant no-same-repo -e "s/ && github.event.workflow_run.head_repository.full_name == github.repository//"
  number_mutant no-main -e '/^    branches: \[main\]/d'
  number_mutant not-ci -e 's/^    workflows: \[ci\]/    workflows: [nightly]/'
  # 3 つの条件を || で結んだ if（code.md R21）
  number_mutant or-if -e "s/'push' \&\& github.event.workflow_run.conclusion/'push' || github.event.workflow_run.conclusion/"
  echo "== Scenario: 印を作る鍵は、印を 1 つ作るだけの job にだけ渡る"
  number_mutant tag-other-ref -e '/^  tag:$/,/^  build-linux:$/s/github.workflow_sha/github.event.workflow_run.head_sha/'
  number_mutant tag-second-step -e '/^          ASHIATO_TAG_KEY: /a\      - shell: bash\n        run: tools/release/build.sh linux'
  number_mutant tag-extra-command -e 's#^        run: tools/release/number.sh tag build .*#&; tools/release/version.sh number#'
  number_mutant tag-inline-input -e 's#tag build "\$NUMBER" "\$COMMIT"#tag build "${{ needs.number.outputs.number }}" "$COMMIT"#'
  number_mutant tag-no-environment -e '/^    environment:$/,/^      name: number$/d'
  number_mutant tag-other-environment -e 's/^      name: number$/      name: nightly/'
  number_mutant tag-writes -e '/^  tag:$/,/^  build-linux:$/s/contents: read/contents: write/'
  number_mutant tag-persist -e '/^  tag:$/,/^  build-linux:$/s/persist-credentials: false/persist-credentials: true/'
  number_mutant tag-no-needs -e '/^  tag:$/,/^  build-linux:$/s/^    needs: number$/    needs: []/'
  number_mutant tag-always -e "s/^    if: needs.number.outputs.number != ''\$/    if: always()/"
  number_mutant tag-fallback -e 's/secrets.ASHIATO_TAG_KEY }}/secrets.ASHIATO_TAG_KEY || github.token }}/'
  number_mutant key-in-workflow -e 's/^jobs:$/env: { K: "${{ secrets.ASHIATO_TAG_KEY }}" }\n&/'
  number_mutant key-in-number -e '/^  number:$/a\    env: { K: "${{ secrets.ashiato_tag_key }}" }'
  number_mutant key-in-build -e '/^  build-linux:$/a\    env: { K: "${{ secrets[\x27ASHIATO_TAG_KEY\x27] }}" }'
  number_mutant environment-in-build -e '/^  build-linux:$/a\    environment: Number'
  number_mutant environment-by-expression -e '/^  place:$/a\    environment: "${{ github.event.workflow_run.head_branch }}"'
  # workflow の単位の設定は、決まった形の job の中身も変える
  number_mutant more-starts -e 's/^  workflow_run:$/  workflow_dispatch:\n&/'
  label_mutant more-starts -e 's/^  workflow_dispatch:$/  workflow_call:\n&/'
  number_mutant workflow-directory -e 's/^jobs:$/defaults: { run: { shell: bash, working-directory: web } }\n&/'
  number_mutant workflow-env -e 's/^jobs:$/env: { ASHIATO_NUMBER_REMOTE: web }\n&/'
  label_mutant workflow-directory -e 's/^jobs:$/defaults: { run: { working-directory: web } }\n&/'
  label_mutant workflow-bash-env -e 's/^jobs:$/env: { BASH_ENV: web\/x.sh }\n&/'
  number_mutant extra-job -e '$a\  more:\n    runs-on: ubuntu-24.04\n    steps: []'
  number_mutant number-persist -e '0,/persist-credentials: false/s//persist-credentials: true/'
  label_mutant record-other-ref -e '/^  record:$/,/^  publish:$/s/github.workflow_sha/github.ref/'
  label_mutant record-before-approval -e '/^  record:$/,/^  publish:$/s/^    needs: apply$/    needs: plan/'
  label_mutant record-unapproved-commit -e '/^  record:$/,/^  publish:$/s/needs.apply.outputs.commit/github.sha/'
  label_mutant record-signing-key -e '/^          ASHIATO_TAG_KEY: /a\          K: ${{ secrets.ASHIATO_LABEL_KEY }}'
  label_mutant record-release-environment -e 's/^      name: number$/      name: release/'
  label_mutant key-in-apply -e 's/^          ASHIATO_LABEL_KEY: .*/&\n          K: ${{ secrets.ASHIATO_TAG_KEY }}/'
  label_mutant key-in-publish -e 's/^          ASHIATO_LABEL_COMMIT: .*/&\n          K: ${{ secrets.ASHIATO_TAG_KEY }}/'
  label_mutant publish-before-record -e 's/^    needs: \[apply, record\]$/    needs: apply/'
  label_mutant publish-always -e '/^  publish:$/,$s/^    if: .*/    if: always()/'
  label_mutant publish-unchecked -e '/^          ASHIATO_LABEL_PLACED: /d'
  # ほかの workflow からの参照と、名前を隠して渡す形
  for planted in 'env:\n  K: ${{ secrets.ASHIATO_TAG_KEY }}' 'env:\n  K: ${{ format("{0}", secrets) }}' "env:\n  K: \"\${{ format('}}{0}', join(secrets.*, ' ')) }}\"" 'jobs:\n  x:\n    uses: o/r/.github/workflows/w.yml@main' \
      'jobs:\n  x:\n    uses: ./.github/workflows/w.yml\n    secrets: "inherit"' 'jobs:\n  x:\n    runs-on: ubuntu-24.04\n    environment: "number "\n    steps: []' 'jobs:\n  x:\n    Uses: o/r/.github/workflows/w.yml@main' 'jobs:\n  x:\n    uses: ./.github/workflows/../../web/w.yml' \
      'jobs:\n  x:\n    runs-on: ubuntu-24.04\n    environment: number\n    Environment: other\n    steps: []' 'Jobs:\n  x:\n    environment: number' \
      'jobs:\n  x:\n    runs-on: ubuntu-24.04\n    environment: [number]\n    steps: []' 'jobs:\n  x:\n    runs-on: ubuntu-24.04\n    environment: number\n    steps: []'; do
    printf 'name: x\non: workflow_dispatch\n%b\n' "$planted" >"$fake_root/.github/workflows/x.yml"
    if out=$(CHECK_GUARDS_ROOT="$fake_root" "$0" workflows 2>&1); then die "別の workflow が印を作る鍵を参照するのを通した: $planted"; fi
    grep -q '印を作る鍵の渡し方' <<<"$out" || die "別の workflow の鍵の参照を別の理由で落とした: $out"
  done
  rm "$fake_root/.github/workflows/x.yml"
  local tool_file
  tool_file="$fake_root/tools/release/number.sh"
  sed '/^export -n ASHIATO_TAG_KEY$/d' "$root/tools/release/number.sh" >"$tool_file"
  if CHECK_GUARDS_ROOT="$fake_root" "$0" workflows >/dev/null 2>&1; then die '鍵を子の処理へ渡す偽の number.sh を通した'; fi
  cp "$root/tools/release/number.sh" "$tool_file"
  echo "== Scenario: 番号付けの workflow は、前の組み立てを使い回さず、書く権限をその job にだけ持つ"
  number_mutant write-in-build -e '/^  build-linux:/,/^  build-windows:/s/^    runs-on: ubuntu-24.04/    runs-on: ubuntu-24.04\n    permissions:\n      contents: write/'
  number_mutant no-write-in-place -e '/^  place:/,$s/contents: write/contents: read/'
  number_mutant cache-restore -e 's#^      - uses: actions/setup-node@\(.*\)v6$#      - uses: actions/cache@x\n      - uses: actions/setup-node@\1v6#'
  number_mutant gradle-cache -e 's/^          java-version: "21"/          java-version: "21"\n          cache: gradle/'
  number_mutant publish-step -e 's#^      - run: tools/release/number.sh place.*#&\n      - run: gh release edit --draft=false#'
  number_mutant build-before-number -e '/^  build-windows:/,/^  place:/s/^    needs: \[number, tag\]$/    needs: number/'
  # 禁止の並びに当たらない公開・印 v* の手順も、許す形の外なので落とす（code-verify R2）
  number_mutant gh-release-create -e 's#^      - run: tools/release/number.sh place.*#&\n      - run: gh release create "v${{ needs.number.outputs.number }}" --target "${{ github.event.workflow_run.head_sha }}" number/all/*#'
  number_mutant git-tag-push -e 's#^      - run: tools/release/number.sh place.*#&\n      - run: git tag "v${{ needs.number.outputs.number }}" \&\& git push origin "v${{ needs.number.outputs.number }}"#'
  number_mutant git-in-block -e 's#^          echo "number=$number" >> "$GITHUB_OUTPUT"#          git tag v9 \&\& git push origin v9\n&#'
  number_mutant gh-in-subst -e 's#^          echo "number=$number" >> "$GITHUB_OUTPUT"#          echo "x=$(gh release create v1)" >> "$GITHUB_OUTPUT"\n&#'
  number_mutant find-exec-gh -e 's#-exec cp {} number/all/#-exec gh release upload v1 {} #'
  # 書き方を変えた公開の step（code.md R11。末尾の place の job に足す）: flow 形式・複数行の plain scalar・& の後・find -exec の絶対パス
  number_mutant flow-step -e '$a\      - { run: "gh release create v1" }'
  number_mutant plain-multiline -e '$a\      - run: echo a' -e '$a\          && gh release create v1'
  number_mutant background-abs -e '$a\      - run: echo a & /usr/bin/gh release create v1'
  number_mutant find-exec-abs -e '$a\      - run: find . -maxdepth 0 -exec /usr/bin/gh release create v1 \\;'
  number_mutant gh-release-action -e 's#^      - uses: actions/download-artifact@\(.*\)#      - uses: softprops/action-gh-release@v2\n&#'
  number_mutant shell-python -e '0,/^        shell: bash$/s//        shell: python {0}/'
  echo "== Scenario: 番号付けの判定が止まると、番号付けの run が落ちる"
  # shell を書かない run は bash -e（pipefail なし）で走り、version.sh number が落ちても tee の 0 で緑になる（code.md R13）
  number_mutant no-shell-decide -e '/^      - id: decide$/,/^      - id: complete$/{/^        shell: bash$/d}'
  number_mutant no-shell-complete -e '/^      - id: complete$/,/^  tag:$/{/^        shell: bash$/d}'
  number_mutant no-shell-place -e '/^  place:$/,${/^        shell: bash$/d}'
  echo "== Scenario: 置く job は、書く権限の token を作業木に残さない"
  number_mutant place-persist -e '/^  place:$/,${s/persist-credentials: false/persist-credentials: true/}'
  # shell と env を workflow・job の単位に置いた偽の number.yml（code.md R12）
  number_mutant defaults-workflow -e 's/^jobs:$/defaults: { run: { shell: "python {0}" } }\n&/'
  number_mutant defaults-job -e '/^  place:$/a\    defaults:\n      run:\n        shell: "gh release create v1 {0}"'
  number_mutant env-workflow -e 's/^jobs:$/env: { BASH_ENV: .\/evil }\n&/'
  number_mutant env-job -e '/^  place:$/a\    env:\n      ENV: ./evil'
  echo "== Scenario: 番号付けの workflow は、番号の job の最後に下書きを消す手順を走らせる"
  number_mutant no-prune -e '/^      - id: prune$/,/^          GH_TOKEN: \${{ github.token }}$/d'
  number_mutant prune-continue-off -e '/^      - id: prune$/,/^        shell: bash$/{/^        continue-on-error: true$/d}'
  number_mutant coe-on-place -e 's#^      - run: tools/release/number.sh place.*#&\n        continue-on-error: true#'
  number_mutant coe-on-decide -e 's#^      - id: decide$#&\n        continue-on-error: true#'
  number_mutant prune-labels-open -e '/^      - id: prune$/,${s/^          GH_TOKEN: .*/&\n          ASHIATO_LABELS_OPEN: ${{ vars.ASHIATO_LABELS_OPEN }}/}'
  number_mutant prune-not-last -e '/^  tag:$/i\      - run: echo after prune' -e '/^  tag:$/i\        shell: bash'
  echo "== Scenario: 番号付けの workflow は、消した番号を組まない"
  number_mutant build-if-no -e "s/ \&\& needs.number.outputs.complete != 'pruned'//"
  number_mutant build-if-complete-is-no -e "/^  build-linux:/,/^    runs-on/s/needs.number.outputs.complete != 'yes' \&\& needs.number.outputs.complete != 'pruned'/needs.number.outputs.complete == 'no'/"
  number_mutant place-if-only-yes -e "/^  place:/,/^    runs-on/s/ \&\& needs.number.outputs.complete != 'pruned'//"
  echo "== Scenario: 番号付けは、CI と別の、取り消さない 1 本ずつの流れにある"
  number_mutant no-concurrency -e '/^concurrency:/,/^  queue: max$/d'
  number_mutant cancel -e 's/cancel-in-progress: false/cancel-in-progress: true/'
  echo "== Scenario: 番号付けは、終わった run の commit を全部の履歴で取り出す"
  number_mutant shallow-number -e '/^  number:/,/^  tag:/s/fetch-depth: 0/fetch-depth: 1/'
  number_mutant shallow-build -e '/^  build-windows:/,/^  place:/s/fetch-depth: 0/fetch-depth: 1/'
  number_mutant main-head -e '/^  build-linux:/,/^  build-windows:/{/^          ref: /d}'
  echo "== Scenario: 番号付けを起こさない run は、待っている番号付けを取り消さない"
  # 条件を見ずに全部の run を同じ組に入れた形・条件を 1 つ外した形・判定の job だけの組に戻した形（印を作る job の前に次の判定が入る）
  number_mutant drops-waiting -e '/^  queue: max$/d'
  number_mutant no-time-limit -e '/^  build-linux:$/,/^  build-windows:$/{/^    timeout-minutes: /d}'
  number_mutant one-group -e 's/^  group: .*/  group: number/'
  number_mutant group-loose -e "/^  group: /s/github.event.workflow_run.conclusion == 'success' \&\& //"
  number_mutant group-shared-skip -e "/^  group: /s/format('number-skip-{0}', github.run_id)/'number-skip'/"
  number_mutant group-in-job -e '/^concurrency:/,/^  queue: max$/d' -e '/^  number:$/a\    concurrency:\n      group: number\n      cancel-in-progress: false'
  # 配る手順の文書（docs/release.md）が、最初の公開の前の設定をこの順で持つ
  echo "== Scenario: 配る手順の文書は、最初の公開の前の設定と順を持つ"
  local doc="${CHECK_GUARDS_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}/docs/release.md" swapped
  [[ -f "$doc" ]] || die "配る手順の文書が無い: $doc"
  release_doc_order "$doc" || die '配る手順の文書の §3 が、最初の公開の前の設定を決めた順で持っていない'
  # 段を入れ替えた写し（番号の一覧の 4 と 5・見出しの 3.4 と 3.5）では確認が落ちる
  swapped="$work/release-swapped.md"
  awk '/^4\. 鍵（§3\.4）$/{h=$0; next} h && /^5\. 変数 `ASHIATO_LABELS_OPEN`/{print; print h; h=""; next} {print}' "$doc" >"$swapped"
  ! cmp -s "$doc" "$swapped" || die '一覧を入れ替えた写しが元と同じ'
  if release_doc_order "$swapped"; then die '一覧の段を入れ替えた写しを通した'; fi
  awk '/^### 3\.4 鍵$/{h=$0; next} h && /^### 3\.5 /{print; print h; h=""; next} {print}' "$doc" >"$swapped"
  ! cmp -s "$doc" "$swapped" || die '見出しを入れ替えた写しが元と同じ'
  if release_doc_order "$swapped"; then die '見出しの段を入れ替えた写しを通した'; fi
  grep -q 'ST63・ST64 の後' "$doc" || die '配る手順の文書に、最初の公開を ST63・ST64 の後にすると書かれていない'
  grep -q '^### 急ぎの直し' "$doc" || die '配る手順の文書に、急ぎの直しの節が無い'
  workflow
  echo "OK: rules・Environment・workflow の守りを検査した"
}

[[ "${1:-}" == --self-test ]] && { self_test; exit 0; }
usage() { echo "使い方: $0 <rules|environments|workflows|approvals|owner|agent-credential> [--repo <owner/name>] [--reviewer <login>]（--repo は前後どちらでもよい）" >&2; exit 2; }
kind=""
reviewer_opt=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --repo) [[ $# -ge 2 && -n "$2" ]] || usage; repo="$2"; shift 2 ;;
    --reviewer) [[ $# -ge 2 && -n "$2" ]] || usage; reviewer_opt="$2"; shift 2 ;;
    rules|environments|workflows|approvals|owner|agent-credential) [[ -z "$kind" ]] || usage; kind="$1"; shift ;;
    *) usage ;;
  esac
done
run_command() { case "$kind" in rules) rules;; environments) environments;; workflows) workflow;; approvals) approvals;; owner) owner;; agent-credential) agent_credential;; *) usage;; esac; }
with_safe_stderr run_command
