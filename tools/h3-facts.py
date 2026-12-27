#!/usr/bin/env python3
"""PR の事実を GitHub から集めて、本文に貼れる形で出す（自己申告でなく、記録から書くため）。合否は決めない。

    python3 tools/h3-facts.py <PR の番号>
    python3 tools/h3-facts.py --self-test

レビューが見た commit は、本文の「レビューが見た commit: <番号>」の行から読む（複数あれば最後）。
"""
import json
import re
import subprocess
import sys

REPO = "rai-256/ashiato"
SEEN = re.compile(r"レビューが見た commit[:：]\s*`?([0-9a-f]{7,40})")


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
    head = "まだ終わっていない" if not need or need["status"] != "completed" else "緑" if need["conclusion"] == "success" else "赤"
    return f"{head}（{'／'.join(f'{k}: {", ".join(v)}' for k, v in group.items())}）"


def after_review(body: str, head: str, compare) -> str:
    seen = SEEN.findall(body or "")
    if not seen:
        return "本文に「レビューが見た commit: <番号>」が無いので分からない"
    if head.startswith(seen[-1]):
        return "なし（レビューは先頭の commit を見ている）"
    diff = compare(seen[-1], head)
    if diff["status"] != "ahead":
        return f"**{seen[-1]} は今の枝の途中に無い**（枝を作り直したなら、見た中身と同じかを確かめる）"
    names = [f["filename"] for f in diff["files"]]
    more = f" ほか {len(names) - 12} 個" if len(names) > 12 else ""
    return f"commit {diff['ahead_by']} つ。{sizes(diff['files'])}（{'、'.join(names[:12])}{more}）"


def report(number: str) -> str:
    pr = pages(f"pulls/{number}")[0]
    head = pr["head"]["sha"]
    files = [f for p in pages(f"pulls/{number}/files?per_page=100") for f in p]
    runs = [r for p in pages(f"commits/{head}/check-runs?per_page=100") for r in p["check_runs"]]
    # 「書き換えた」だけを言う。弱くなったかは中身を読まないと分からない
    old = [f["filename"] for f in files if kind(f["filename"]) == "試験" and f["deletions"]]
    return "\n".join([
        f"- 対象の commit: {head[:9]}",
        f"- CI: {ci(runs)}",
        f"- 変更の量: {sizes(files)}",
        f"- 既存の行を消すか書き換えた試験のファイル: {'、'.join(old) or 'なし'}",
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
    assert "分からない" in after_review("", "abcdef1234", ahead)
    assert after_review("レビューが見た commit: abcdef1", "abcdef1234", ahead).startswith("なし")
    assert "crates/a.rs" in after_review("レビューが見た commit: abcdef1\nレビューが見た commit: `2222222`", "abcdef1234", ahead)
    assert "途中に無い" in after_review("レビューが見た commit: 1111111", "abcdef1234", lambda a, b: {"status": "diverged"})
    print("ok: h3-facts の自己試験")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    self_test() if sys.argv[1] == "--self-test" else print(report(sys.argv[1]))
