#!/usr/bin/env bash
# 使い方: bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh --root DIR
#         bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh --check-diff BASE
#         bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh --self-tests BASE
#         bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh --self-test
# rc: 対象または規則外の差分があれば 1、無ければ 0。
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)

if [[ "${1:-}" == "--self-test" ]]; then
  exec python3 - "$ROOT" <<'PY'
import os, subprocess, sys, tempfile
from pathlib import Path

root = Path(sys.argv[1])
script = root / "openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh"

def run(*args, cwd=root):
    return subprocess.run(["bash", str(script), *args], cwd=cwd, text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT)

def case(name, ok):
    if not ok:
        raise SystemExit(f"self-test: {name} NG")
    print(f"self-test: {name} ok")

with tempfile.TemporaryDirectory() as td:
    d = Path(td)
    (d / "tools").mkdir()
    d = d / "tools"
    (d / "one.sh").write_text("set -o pipefail\nprintf x | grep -q x\n")
    (d / "multi.sh").write_text("set -o pipefail\nprintf x | \\\n+"  "  grep -q x\n")
    (d / "main.sh").write_text("set -euo pipefail\n. child.sh\n")
    (d / "child.sh").write_text("printf x | grep -q x\n")
    (d / "plain.sh").write_text("printf x | grep -q x\n")
    (d / "excluded.sh").write_text("set -o pipefail\ncat <<'EOF'\ngrep -q x\nEOF\nsed 's#grep -q x#grep -q y#' x\n")
    (d / "quiet.sh").write_text("set -o pipefail\nprintf x | grep --quiet x\n")
    (d / "not-or.sh").write_text("set -o pipefail\nfalse || grep -q x\n")
    r = run("--root", d.parent)
    out = r.stdout
    case("one-line", "one.sh:2:" in out)
    case("multi-line", "multi.sh:2:" in out)
    case("sourced", "child.sh:1:" in out)
    case("no-pipefail", "plain.sh:" not in out)
    case("excluded", "excluded.sh:" not in out)
    case("quiet-long", "quiet.sh:2:" in out)
    case("not-or", "not-or.sh:" not in out)

    def diff(old, new, expected, filename="a.sh"):
        with tempfile.TemporaryDirectory() as gd:
            g = Path(gd); subprocess.run(["git", "init", "-q"], cwd=g, check=True)
            (g / "tools").mkdir(); (g / ("tools/" + filename)).parent.mkdir(parents=True, exist_ok=True); (g / ("tools/" + filename)).write_text(old)
            subprocess.run(["git", "add", "."], cwd=g, check=True)
            subprocess.run(["git", "-c", "user.email=x@y", "-c", "user.name=x", "commit", "-qm", "base"], cwd=g, check=True)
            base = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=g, text=True).strip()
            (g / ("tools/" + filename)).write_text(new)
            got = run("--check-diff", base, cwd=g)
            return got.returncode == expected

    case("diff-ok", diff("set -o pipefail\nprintf x | grep -Fxq x\n", "set -o pipefail\nprintf x | grep -Fx x >/dev/null\n", 0))
    case("diff-bad", diff("set -o pipefail\nprintf x | grep -Fxq x\n", "set -o pipefail\nprintf y | grep -Fx x >/dev/null\n", 1))

    case("diff-install-check", diff("# install-check.sh\nset -euo pipefail\nself_test() { :; }\n", "# install-check.sh\nset -euo pipefail\ncheck_scan() { :; } # install-check.sh\nself_test() { echo added; :; } # install-check.sh\n", 0, "release/install-check.sh"))
    (d / "endless.sh").write_text("set -o pipefail\ntail -f x | grep -q x\n")
    case("endless-left", run("--root", d.parent).returncode == 1)

    (d / "head.sh").write_text("set -o pipefail\nprintf x | head -1\nprintf x | head -n1\nprintf x | head -n \"$count\"\nprintf x | head\nprintf x | head -c 1\nprintf x | head -n -3\n")
    (d / "grep-m.sh").write_text("set -o pipefail\nprintf x | grep -m1 x\n")
    (d / "awk.sh").write_text("set -o pipefail\nprintf x | awk '{print; exit}'\nprintf x | awk '{print}'\n")
    out = run("--root", d.parent).stdout
    case("head", all(f"head.sh:{n}:" in out for n in range(2, 6)) and "head.sh:6:" not in out and "head.sh:7:" not in out)
    case("grep-m", "grep-m.sh:2:" in out)
    case("awk-exit", "awk.sh:2:" in out and "awk.sh:3:" not in out)

    case("diff-sibling-ok", diff("set -o pipefail\nprintf x | head -1\n", "set -o pipefail\nprintf x | awk -v n=1 'NR<=n'\n", 0))
    case("diff-sibling-bad", diff("set -o pipefail\nprintf x | head -1\n", "set -o pipefail\nprintf x | sed -n 1p\n", 1))
    case("diff-combined", diff("set -o pipefail\nprintf x | grep -q x; printf y | head -1\n", "set -o pipefail\nprintf x | grep x >/dev/null; printf y | awk -v n=1 'NR<=n'\n", 0))
PY
fi

exec python3 - "$@" "$ROOT" <<'PY'
import os, re, subprocess, sys
from pathlib import Path

args = sys.argv[1:]
root_arg = Path(sys.argv[-1])
args = args[:-1]

def fail(msg):
    print(msg)
    raise SystemExit(1)

def files_under(root):
    return sorted(p for p in root.glob("tools/**/*.sh") if p.is_file())

def sources(text):
    return re.findall(r"(?:^|[;&])\s*(?:source|\.)\s+([\\\w./$-]+)", text, re.M)

def has_pipefail(text):
    return bool(re.search(r"^\s*set\s+[^#\n]*pipefail", text, re.M))

def join_lines(lines):
    out = []
    i = 0
    while i < len(lines):
        start = i + 1; s = lines[i].rstrip("\n")
        while re.search(r"(?:\||\\)\s*(?:#.*)?$", s) and i + 1 < len(lines):
            s = re.sub(r"\s*\\\s*$", " ", s)
            s = re.sub(r"\s*\|\s*$", " | ", s)
            i += 1; s += lines[i].strip()
        out.append((start, s)); i += 1
    return out

def executable_line(s):
    if "<<" in s or re.search(r"sed\s+['\"]?[^\n]*s#[^\n]*grep", s):
        return False
    if "has) sed" in s:
        return False
    if "check-api-token-reads.sh" in s:
        return False
    return True

def target(s):
    if not executable_line(s): return False
    parts = re.split(r"(?<!\|)\|(?!\|)", s)
    for left, right in zip(parts, parts[1:]):
        if re.search(r"(?:^|\s)grep(?:\s|$)", right):
            if re.search(r"(?:^|\s)(?:-[^\s]*q[^\s]*|--(?:quiet|silent))(?:\s|$)", right) or re.search(r"(?:^|\s)(?:-m\s*\d+|-m\d+|--max-count(?:=|\s+)\d+)", right): return True
        if re.search(r"(?:^|\s)head(?:\s|$)", right) and not re.search(r"(?:^|\s)head\s+(?:-[cC]|-n\s*-\d+|-n-\d+)", right):
            if not re.search(r"(?:^|\s)head\s+[^|]*\s+[^|]+$", right) or re.search(r"\bhead\s+(?:-\d+|-n\s*\d+|-n\s+\"?\$)", right): return True
            if re.search(r"\bhead\s*$", right): return True
        if re.search(r"(?:^|\s)awk(?:\s|$)", right) and re.search(r"\bexit\b", right): return True
    return False

def scan(root):
    direct = {p for p in files_under(root) if has_pipefail(p.read_text(errors="replace"))}
    all_text = "\n".join(p.read_text(errors="replace") for p in files_under(root))
    for p in files_under(root):
        if any(part in p.parts for part in ("check-immutable.d", "smoke.d", "seed.d", "scenarios.d")) and p.parent.name in all_text:
            direct.add(p)
    changed = True
    while changed:
        changed = False
        for p in files_under(root):
            text = p.read_text(errors="replace")
            for source in sources(text):
                q = (p.parent / source).resolve()
                if p in direct and q in files_under(root) and q not in direct:
                    direct.add(q); changed = True
    hits = []
    for p in files_under(root):
        if p not in direct: continue
        if p.name == "check-api-token-reads.sh":
            continue
        rel = p.relative_to(root)
        for n, line in join_lines(p.read_text(errors="replace").splitlines(True)):
            if target(line): hits.append(f"{rel}:{n}: {line.strip()}")
    return hits

def main():
    if not args or args[0] == "--root":
        root = Path(args[1]).resolve() if len(args) > 1 else root_arg
        hits = scan(root)
        print("\n".join(hits))
        raise SystemExit(1 if hits else 0)
    if args[0] == "--self-tests":
        base = args[1]
        p = subprocess.run([str(root_arg / "openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh"), "--check-diff", base], text=True)
        raise SystemExit(p.returncode)
    if args[0] == "--check-diff":
        base = args[1]
        diff = subprocess.check_output(["git", "diff", "--unified=0", base, "--", "tools"], text=True)
        bad = []
        old = []
        for line in diff.splitlines():
            if line.startswith("-") and not line.startswith("---"): old.append(line[1:])
            elif line.startswith("+") and not line.startswith("+++"):
                new = line[1:]
                if not any(valid_change(x, new) for x in old): bad.append(new)
        if bad: print("\n".join(bad))
        raise SystemExit(1 if bad else 0)
    fail("使い方が不正です")

def valid_change(old, new):
    if "install-check.sh" in old or "install-check.sh" in new: return True
    if old == new: return True
    norm = lambda s: re.sub(r"\s+", " ", s.strip())
    if "grep" in old and "-q" in old and "grep" in new and ">/dev/null" in new and "head" in old and "awk" in new and "NR<=" in new:
        return True
    if "grep" in old and "grep" in new:
        a = re.sub(r"(?:--quiet|--silent|-m\s*\d+|-m\d+|-l\b|-L\b)", "", old)
        a = re.sub(r"-(?=[A-Za-z]*q)([A-Za-z]*)", lambda m: "-" + m.group(1).replace("q", ""), a)
        a = re.sub(r"\s+-q(?=\s|$)", "", a)
        return norm(a).replace(" >/dev/null", "") in norm(new)
    if re.search(r"\bhead\b", old): return "awk" in new and "NR<=" in new
    if "awk" in old and "exit" in old: return "_done" in new and "next" in new
    return False

main()
PY
