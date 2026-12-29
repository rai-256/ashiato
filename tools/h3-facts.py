#!/usr/bin/env python3
"""PR の事実を GitHub から集めて、本文に貼れる形で出す。合否は決めない。

    python3 tools/h3-facts.py <PR の番号>
    python3 tools/h3-facts.py --self-test

レビューが見た commit だけは、本文の「レビューが見た commit: <番号>」の行から読む（複数あれば最後）。**書いた人の申告**で、
本当に見たかは分からない。
"""
import json
import re
import subprocess
import sys
from pathlib import Path

REPO = "rai-256/ashiato"
SEEN = re.compile(r"レビューが見た commit[*\s]*[:：][*\s`]*([0-9a-f]{7,40})")
# 本体と同じファイルに試験を置く所（crates/installer など）があるので、消した行の中身でも見る
TEST_LINE = re.compile(r"^-.*(#\[(\w+::)?test|#\[cfg\(test\)\]|@Test\b|\bassert\w*[!(.]|(?<!\.)\bexpect\(|\b(it|test)\()", re.M)


def pages(path: str) -> list:
    out = subprocess.run(["gh", "api", "--paginate", "--slurp", f"repos/{REPO}/{path}"], check=True, capture_output=True, text=True)
    return json.loads(out.stdout)


def kind(path: str) -> str:
    """変更したファイルの種類。迷う物は本体に数える（少なく見せない）。"""
    if re.search(r"(_tests?\.rs$|/tests/|/__tests__/|/e2e/|/androidTest/|/src/test/)", path):
        return "試験"
    if path.startswith(("docs/", "openspec/")) or path.endswith(".md"):
        return "文書"
    if path.startswith((".github/", ".githooks/", "tools/", "scripts/")):
        return "道具と検査"
    return "本体"


def sizes(files: list[dict]) -> str:
    total: dict[str, list[int]] = {}
    for f in files:
        t = total.setdefault(kind(f["filename"]), [0, 0, 0])
        for i, n in enumerate((1, f["additions"], f["deletions"])):
            t[i] += n
    return "、".join(f"{k} {n} 個 +{a} −{d}" for k, (n, a, d) in sorted(total.items(), key=lambda x: -x[1][1])) or "なし"


def cut_checks(files: list[dict]) -> str:
    """試験と検査から行を消したファイル。「消した・書き換えた」だけを言う。弱くなったかは中身を読まないと分からない。"""
    names, unknown = [], []
    for f in files:
        if not f["deletions"]:
            continue
        if kind(f["filename"]) in ("試験", "道具と検査") or TEST_LINE.search(f.get("patch") or ""):
            names.append(f["filename"])
        elif "patch" not in f and kind(f["filename"]) == "本体":
            unknown.append(f["filename"])
    return ("、".join(names) or "見つからない（本体と同じファイルの試験は、試験の印か assert のある行だけを見た）") + (f"（差分が大きくて見られない: {'、'.join(unknown)}）" if unknown else "")


def squash(text: str) -> str:
    return re.sub(r"\s", "", text)


def scenarios(specs: dict[str, str]) -> dict[tuple[str, str], tuple[str, str]]:
    """正典の受け入れ条件（`#### Scenario:`）。(ファイル, 空白を除いた名前) → (名前, 空白を除いた中身)。同じ名前が 2 つの正典にある。"""
    return {(path, squash(m[1])): (m[1].strip(), squash(b)) for path, text in specs.items()
            for b in re.split(r"(?m)^(?=#{1,4} )", text) if (m := re.match(r"#### Scenario:[ \t]*(.+)", b))}


def marks(lines: str) -> set[str]:
    """試験の印の名前。echo "== Scenario: 名前" の形があるので、引用符の手前までの形も数える。"""
    names = [line.split("Scenario:", 1)[1] for line in lines.splitlines() if "Scenario:" in line]
    return {squash(n) for n in names} | {squash(re.split("[\"']", n)[0]) for n in names}


def criteria(before: dict[str, str], after: dict[str, str], marked_before: set[str], marked: set[str]) -> str:
    """場面の増減と、印の無い物。印は試験でない行の物も数えるので、試験があるか・中身を見ているかは、読まないと分からない。"""
    old, new = scenarios(before), scenarios(after)
    added = [k for k in new if k not in old]
    changed = [k for k in new if k in old and new[k][1] != old[k][1]]
    gone = [old[k][0] for k in old if k not in new]
    bare = [new[k][0] for k in new if k[1] not in marked and (k in added or k in changed or k[1] in marked_before)]
    size = f"足した {len(added)}・変えた {len(changed)}・消した {len(gone)}" if added or changed or gone else "場面は変えていない"
    return size + (f"（消した: {'、'.join(gone)}）" if gone else "") + "。" + (
        f"**同じ名前の印が無い: {'、'.join(bare)}**" if bare else "足した・変えた物の全部に、同じ名前の印がある（中身を見ているかは別）" if added or changed else "")


def git(*args: str, ok: tuple[int, ...] = (0,)) -> str:
    out = subprocess.run(["git", "-C", str(Path(__file__).resolve().parent.parent), *args], capture_output=True, text=True)
    if out.returncode not in ok:
        raise subprocess.CalledProcessError(out.returncode, args, stderr=out.stderr)
    return out.stdout


def pr_criteria(base: str, head: str) -> str:
    def at(commit: str) -> tuple[dict[str, str], set[str]]:
        paths = [p for p in git("ls-tree", "-r", "--name-only", commit, "openspec/specs/").splitlines() if p.endswith("/spec.md")]
        found = git("grep", "-hF", "Scenario:", commit, "--", "crates", "web", "tools", "collector-android", ok=(0, 1))
        return {p: git("show", f"{commit}:{p}") for p in paths}, marks(found)

    try:
        git("fetch", "-q", "--no-tags", "origin", base, head)
        (before, marked_before), (after, marked) = at(base), at(head)
    except subprocess.CalledProcessError as e:
        return f"**見られない**（git: {(e.stderr or '').strip()[:120]}）"
    return criteria(before, after, marked_before, marked)


def ci(runs: list[dict]) -> str:
    """先頭の commit の CI。同じ名前は新しい方だけを見る。合否は required だけで言う。"""
    last = {r["name"]: r for r in sorted(runs, key=lambda r: r["id"])}
    need = last.pop("required", None)
    if not last and not need:
        return "走っていない"
    group: dict[str, list[str]] = {}
    for name, r in sorted(last.items()):
        key = ("走っている" if r["status"] != "completed" else "通った" if r["conclusion"] == "success"
               else "**飛ばした**" if r["conclusion"] in ("skipped", "neutral") else "**通っていない**")
        group.setdefault(key, []).append(name)
    # 走らせ直しの間は、前の required が残る。required は最後に始まるので、それより新しい job があれば途中
    waiting = "走っている" in group or not need or need["status"] != "completed" or any(r["id"] > need["id"] for r in last.values())
    head = "まだ終わっていない" if waiting else "緑" if need["conclusion"] == "success" else "赤"
    return f"{head}（{'／'.join(f'{k}: {", ".join(v)}' for k, v in group.items())}）"


def after_review(body: str, head: str, compare) -> str:
    seen = SEEN.findall(body or "")
    if not seen:
        return "本文に「レビューが見た commit: <番号>」が無いので分からない"
    if head.startswith(seen[-1]):
        return f"なし（本文の申告では {seen[-1][:9]} まで見た）"
    try:
        diff = compare(seen[-1], head)
    except subprocess.CalledProcessError:
        return f"**{seen[-1]} と比べられない**（GitHub に無い commit か、番号の間違い）"
    if diff["status"] != "ahead":
        return f"**{seen[-1]} は今の枝の途中に無い**（枝を作り直したなら、見た中身と同じかを確かめる）"
    names = [f["filename"] for f in diff["files"]]
    more = f" ほか {len(names) - 12} 個" if len(names) > 12 else ""
    more += "。**ファイルが多く、300 個で切れている**" if len(names) >= 300 else ""
    return f"本文の申告では {seen[-1][:9]} まで見た。その後に commit {diff['ahead_by']} つ。{sizes(diff['files'])}（{'、'.join(names[:12])}{more}）"


def report(number: str) -> str:
    pr = pages(f"pulls/{number}")[0]
    head = pr["head"]["sha"]
    files = [f for p in pages(f"pulls/{number}/files?per_page=100") for f in p]
    runs = [r for p in pages(f"commits/{head}/check-runs?per_page=100") for r in p["check_runs"]]
    base = pages(f"compare/{pr['base']['sha']}...{head}")[0]["merge_base_commit"]["sha"]
    return "\n".join([
        f"- 対象の commit: {head[:9]}",
        f"- CI: {ci(runs)}",
        f"- 変更の量: {sizes(files)}",
        f"- 行を消すか書き換えた試験と検査: {cut_checks(files)}",
        f"- 受け入れ条件: {pr_criteria(base, head)}",
        f"- レビューの後の変更: {after_review(pr['body'], head, lambda a, b: pages(f'compare/{a}...{b}')[0])}"])


def self_test() -> None:
    def f(name: str, a: int = 1, d: int = 0) -> dict:
        return {"filename": name, "additions": a, "deletions": d}

    def r(i: int, name: str, result: str | None = "success", status: str = "completed") -> dict:
        return {"id": i, "name": name, "conclusion": result, "status": status}

    def ahead(_a: str, _b: str) -> dict:
        return {"status": "ahead", "ahead_by": 1, "files": [f("crates/a.rs")]}

    assert [kind(p) for p in ("crates/server/src/a_tests.rs", "web/src/__tests__/a.ts", "docs/a.md", "tools/a.sh", "crates/server/src/a.rs", "migrations/a.sql")] \
        == ["試験", "試験", "文書", "道具と検査", "本体", "本体"]
    assert sizes([f("crates/a.rs", 5, 2), f("docs/a.md")]) == "本体 1 個 +5 −2、文書 1 個 +1 −0"
    assert ci([]) == "走っていない"
    assert ci([r(1, "rust"), r(2, "web", "skipped"), r(3, "required")]) == "緑（通った: rust／**飛ばした**: web）"
    assert ci([r(1, "rust", "failure"), r(2, "required", "failure")]) == "赤（**通っていない**: rust）"
    assert ci([r(1, "rust", "failure"), r(2, "required", "failure"), r(3, "rust"), r(4, "required")]) == "緑（通った: rust）"
    assert ci([r(1, "rust")]).startswith("まだ終わっていない")      # required が無い間は、緑と言わない
    assert ci([r(1, "rust", None, "in_progress"), r(2, "required", None, "queued")]) == "まだ終わっていない（走っている: rust）"
    assert ci([r(1, "rust", None, "in_progress"), r(2, "required")]).startswith("まだ終わっていない")   # 走らせ直しの途中
    assert ci([r(1, "changes"), r(2, "required"), r(3, "changes")]).startswith("まだ終わっていない")   # 次の job が現れる前
    inner = {**f("crates/installer/src/a.rs", 0, 2), "patch": "@@\n-    #[test]\n-    fn a() {}"}
    assert cut_checks([inner, f("tools/check-a.sh", 0, 1), f("crates/b_tests.rs", 3)]) == "crates/installer/src/a.rs、tools/check-a.sh"
    assert cut_checks([{**f("crates/a.rs", 1, 1), "patch": "-let a = 1;\n+assert!(a)"}]) .startswith("見つからない")
    assert "見られない: crates/a.rs" in cut_checks([f("crates/a.rs", 1, 1)])

    one = "### R\n#### Scenario: 前から ある\n- **THEN** 0 件\n"
    two = one.replace("0 件", "5 件") + "#### Scenario: 足した\n- **THEN** 出る\n\n### 次\n"
    both = marks('// Scenario: 前からある\necho "== Scenario: 足した"')
    assert criteria({"a": one}, {"a": one}, set(), set()) == "場面は変えていない。"      # 前から印が無い物は出さない
    assert criteria({"a": one}, {"a": two}, both, both).startswith("足した 1・変えた 1・消した 0。足した・変えた物の全部")
    assert criteria({"a": one}, {"a": two}, both, marks("// Scenario: 足したもの")).endswith("印が無い: 前から ある、足した**")
    assert criteria({"a": one}, {"a": one}, both, set()).endswith("印が無い: 前から ある**")      # 印だけを消した
    assert criteria({"a": one, "b": one}, {"a": one}, both, both) == "足した 0・変えた 0・消した 1（消した: 前から ある）。"

    def gone(_a: str, _b: str) -> dict:
        raise subprocess.CalledProcessError(1, "gh")

    assert "比べられない" in after_review("**レビューが見た commit**: 1111111", "abcdef1234", gone)
    assert "分からない" in after_review("", "abcdef1234", ahead)
    assert after_review("レビューが見た commit: abcdef1", "abcdef1234", ahead).startswith("なし")
    assert "crates/a.rs" in after_review("レビューが見た commit: abcdef1\nレビューが見た commit: `2222222`", "abcdef1234", ahead)
    assert "途中に無い" in after_review("レビューが見た commit: 1111111", "abcdef1234", lambda a, b: {"status": "diverged"})
    print("ok: h3-facts の自己試験")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    self_test() if sys.argv[1] == "--self-test" else print(report(sys.argv[1]))
