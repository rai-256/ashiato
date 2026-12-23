#!/usr/bin/env python3
"""CI が、資格情報マネージャ（winsvc）と AI の衛星を Windows の job で確かめることを見る（ST27 tasks 10.1）。

  - 実機の job（collector-windows-runtime）が 2 つの試験を走らせ、0 本を緑にしない
  - クロスの clippy の job（collector-windows）が ashiato-ai-satellite を見る
  - 2 つの job を走らせる旗 windows が、2 つの crate だけを変えた PR でも立つ

job と `run: |` の塊は字下げで読む（stdlib だけ）。コメントの行は数えない。
"""
import re
import subprocess
import sys
from pathlib import Path

CI = Path(__file__).resolve().parent.parent / ".github/workflows/ci.yml"
PATHS = ("crates/ai-satellite/src/lib.rs", "crates/winsvc/src/credential.rs")


def jobs(text):
    """job の名前 → その行（コメントと空行を除く）。"""
    out, name = {}, None
    for line in text.split("\njobs:\n", 1)[1].splitlines():
        if re.match(r"\S", line):
            break
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if m := re.match(r"  ([\w-]+):\s*$", line):
            name = m.group(1)
            out[name] = []
        elif name:
            out[name].append(line)
    return out


def commands(lines):
    """job の `run:` のコマンドの行。`run: |` は、`run` より深い字下げの行が続く間。"""
    out, depth = [], None
    for line in lines:
        indent = len(line) - len(line.lstrip())
        if depth is not None and indent > depth:
            out.append(line.strip())
            continue
        depth = None
        if m := re.match(r"(\s*(?:- )?)run:\s*(.*)$", line):
            if m.group(2) in ("|", "|-", ">", ">-"):
                depth = len(m.group(1))
            else:
                out.append(m.group(2).strip())
    return out


def main():
    all_jobs = jobs(CI.read_text(encoding="utf-8"))
    fails = []
    for job in ("collector-windows", "collector-windows-runtime"):
        if not any(re.match(r"    if: needs\.changes\.outputs\.windows == 'true'\s*$", ln) for ln in all_jobs.get(job, [])):
            fails.append(f"job {job} が無いか、旗 windows で走らない")

    runtime = commands(all_jobs.get("collector-windows-runtime", []))
    for command in ("cargo test -p ashiato-winsvc --lib st27_cred_", "cargo test -p ashiato-ai-satellite"):
        at = next((i for i, ln in enumerate(runtime) if re.match(re.escape(command) + r"(\s|$)", ln)), None)
        if at is None:
            fails.append(f"collector-windows-runtime が `{command}` を走らせない")
            continue
        # 次の cargo までの間で、走った本数が 1 以上であることを確かめて落とす
        rest = runtime[at + 1:]
        end = next((i for i, ln in enumerate(rest) if ln.startswith("cargo ")), len(rest))
        if not any("[1-9]\\d* passed" in ln and "-notmatch" in ln and "exit 1" in ln for ln in rest[:end]):
            fails.append(f"`{command}` が 0 本でも緑になる")

    if not any(ln.startswith("cargo clippy ") and "-p ashiato-ai-satellite " in ln
               and "--target x86_64-pc-windows-gnu" in ln and ln.endswith("-D warnings")
               for ln in commands(all_jobs.get("collector-windows", []))):
        fails.append("collector-windows の clippy が ashiato-ai-satellite を見ない")

    flags = [m.group(1) for ln in commands(all_jobs.get("changes", []))
             if (m := re.match(r"has '([^']+)' && echo \"windows=true\"", ln))]
    if len(flags) != 1:
        fails.append(f"旗 windows を立てる行がちょうど 1 つではない（{len(flags)}）")
    for path in PATHS if len(flags) == 1 else ():
        # ci.yml の has と同じ grep -E で当てる
        if subprocess.run(["grep", "-qE", flags[0]], input=path + "\n", text=True).returncode != 0:
            fails.append(f"旗 windows が {path} だけの変更で立たない（{flags[0]}）")

    if fails:
        print("error: CI の Windows の確かめが欠けている:\n" + "\n".join("  - " + f for f in fails))
        return 1
    print("check-ci-ai-satellite: OK")
    return 0


sys.exit(main())
