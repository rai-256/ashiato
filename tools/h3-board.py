#!/usr/bin/env python3
"""harness3 の管理盤。GitHub と手元の作業フォルダを読んで 1 ページに並べるだけ（書き込まない・状態を持たない）。

    python3 tools/h3-board.py              http://127.0.0.1:8795
    python3 tools/h3-board.py --self-test

判断とマージは GitHub と会話でする。ここから操作はしない。
"""
import datetime as dt
import html
import json
import os
import re
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OWNER, NAME = "rai-256", "ashiato"
PORT = int(os.environ.get("H3_BOARD_PORT", "8795"))
QUERY = """
query($o:String!,$n:String!){repository(owner:$o,name:$n){
  open:pullRequests(states:OPEN,first:50,orderBy:{field:UPDATED_AT,direction:DESC}){nodes{...pr
    body mergeable commits(last:1){nodes{commit{statusCheckRollup{contexts(first:80){nodes{
      __typename ... on CheckRun{name status conclusion startedAt}}}}}}}}}
  merged:pullRequests(states:MERGED,first:40,orderBy:{field:UPDATED_AT,direction:DESC}){nodes{...pr mergedAt}}
  issues(states:OPEN,labels:["harness3","着手待ち"],first:30){nodes{number title url}}}}
fragment pr on PullRequest{number title url isDraft headRefName isCrossRepository updatedAt}
"""
NOTHING = re.compile(r"(今は|特に)?(なし|無し|ない|無い|ありません)([。（(].*)?")
SIGNATURE = re.compile(r"^(---+|🤖.*|https://claude\.ai/code/\S+)\s*$", re.M)


def waiting_on_me(body: str) -> str:
    """PR の本文の「本人待ち」の節。何も無ければ空。書き方が揺れても、迷ったら出す（聞いているのに黙るのが一番困る）。"""
    body = re.sub(r"<!--.*?-->", "", (body or "").replace("\r", ""), flags=re.S)
    m = re.search(r"^[ \t]*(#*)[-*\s]*本人待ち(.*)$", body, flags=re.M)
    if not m:
        return ""
    level = len(m[1])       # 小見出しは節の中身。同じか上の見出しで終わる（見出しでない書き方なら、次の見出しで終わる）
    rest = re.split(rf"^#{{1,{level or 6}}}\s", body[m.end():], maxsplit=1, flags=re.M)[0]
    text = "\n".join([m[2].strip("*:： \t"), SIGNATURE.split(rest)[0].strip()]).strip()
    text = re.sub(r"^[-*]\s+", "", text, flags=re.M)
    return "" if not text or NOTHING.fullmatch(text) else text


def checks(pr: dict) -> tuple[str, str]:
    """(green|red|running|none, 説明)。合否は required だけで決める。"""
    commit = pr["commits"]["nodes"][0]["commit"] if pr["commits"]["nodes"] else {}
    runs = [c for c in ((commit.get("statusCheckRollup") or {}).get("contexts") or {}).get("nodes", [])
            if c.get("__typename") == "CheckRun"]
    runs = list({c["name"]: c for c in sorted(runs, key=lambda c: c["startedAt"] or "9")}.values())     # 走らせ直しは新しい方
    if not runs:
        return "none", "検査はまだ始まっていない"
    failed = [c["name"] for c in runs if c["conclusion"] in ("FAILURE", "TIMED_OUT", "CANCELLED", "STARTUP_FAILURE")
              and c["name"] != "required"]
    required = [c for c in runs if c["name"] == "required" and c["status"] == "COMPLETED"]
    if required and required[-1]["conclusion"] == "SUCCESS":
        return "green", "検査は緑"
    if failed or required:
        return "red", "検査が赤: " + "、".join(failed or ["required"])
    done = sum(c["status"] == "COMPLETED" for c in runs)
    starts = [c["startedAt"] for c in runs if c["startedAt"]]
    return "running", f"検査中 {done}/{len(runs)}" + (f"・始まって {age(min(starts))}" if starts else "")


def classify(pr: dict) -> dict:
    state, note = checks(pr)
    me = waiting_on_me(pr["body"])
    session = re.search(r"https://claude\.ai/code/session_[A-Za-z0-9]+", pr["body"] or "")
    item = {**pr, "note": note, "session": session.group(0) if session else None, "ask": "", "mine": True}
    if me:
        return {**item, "badge": "答える", "ask": me}
    if state == "red":
        return {**item, "badge": "検査が赤", "mine": False, "prompt": f"harness3 の PR #{pr['number']} の検査が赤です。原因を調べて直してください。"}
    if pr["mergeable"] == "CONFLICTING":
        return {**item, "badge": "衝突", "mine": False, "prompt": f"harness3 の PR #{pr['number']} が main と衝突しています。解いてください。"}
    if pr["isDraft"]:
        return {**item, "badge": "作っている", "mine": False, "prompt": f"harness3 の PR #{pr['number']} の続きを進めてください。PR の本文と枝を読んでから始めてください。"}
    if state == "green" and pr["mergeable"] == "MERGEABLE":
        return {**item, "badge": "マージできる"}
    if state == "green":
        return {**item, "badge": "衝突を確認中", "mine": False}
    return {**item, "badge": "検査待ち", "mine": False}


def age(iso: str) -> str:
    minutes = int((dt.datetime.now(dt.timezone.utc) - dt.datetime.fromisoformat(iso.replace("Z", "+00:00"))).total_seconds() // 60)
    return f"{minutes} 分" if minutes < 60 else f"{minutes // 60} 時間" if minutes < 2880 else f"{minutes // 1440} 日"


def run(*cmd: str, cwd: Path = ROOT) -> str:
    return subprocess.run(cmd, cwd=cwd, check=True, capture_output=True, text=True, timeout=40).stdout


def local_only(merged: set[str]) -> list[dict]:
    """手元の h3/ の作業フォルダのうち、GitHub にまだ無い変更を持つ物。読めないフォルダは、読めないと出す。"""
    out = []
    for block in run("git", "worktree", "list", "--porcelain").split("\n\n"):
        path, branch = re.search(r"^worktree (.+)$", block, re.M), re.search(r"^branch refs/heads/(.+)$", block, re.M)
        if not path or not Path(path[1]).is_dir():
            continue
        at, name = Path(path[1]), branch[1] if branch else ""
        if not (name.startswith("h3/") or (not name and "-h3-" in at.name)):
            continue
        try:
            dirty = len(run("git", "status", "--porcelain", cwd=at).splitlines())
            ahead = int(run("git", "rev-list", "--count", "HEAD", "--not", "--remotes=origin", cwd=at))
        except (subprocess.SubprocessError, OSError):
            out.append({"branch": name or "枝の外", "path": at.name, "note": "作業フォルダを読めない"})
            continue
        if dirty or (ahead and name not in merged):     # 1 つにまとめて入った枝の commit は、もう main にある
            out.append({"branch": name or "枝の外（rebase の途中など）", "path": at.name,
                        "note": f"GitHub にまだ無い変更: commit 前のファイル {dirty}・未送信の commit {ahead}"})
    return out


def not_started(issues: list[dict], prs: list[dict]) -> list[dict]:
    """開いている PR の依頼（題か本文で最初に出る番号）は、始まっているので候補から外す（二重に始めない）。"""
    first = (re.search(r"#(\d+)", f"{p['title']} {p['body']}") for p in prs)
    named = {int(m[1]) for m in first if m}
    return [i for i in issues if i["number"] not in named]


def collect() -> dict:
    repo = json.loads(run("gh", "api", "graphql", "-f", f"query={QUERY}", "-f", f"o={OWNER}", "-f", f"n={NAME}"))["data"]["repository"]

    def ours(p: dict) -> bool:      # 公開の repo なので、よその fork の PR は出さない
        return p["headRefName"].startswith("h3/") and not p["isCrossRepository"]
    prs = [classify(p) for p in repo["open"]["nodes"] if ours(p)]
    merged = sorted((p for p in repo["merged"]["nodes"] if ours(p)), key=lambda p: p["mergedAt"], reverse=True)
    return {"prs": prs, "merged": merged[:8], "issues": not_started(repo["issues"]["nodes"], prs), "local": local_only({p["headRefName"] for p in merged}), "at": time.time()}


CSS = """
:root{--bg:#f6f7f5;--p:#fff;--i:#1d2622;--s:#55625c;--l:#d5dcd8;--a:#0b6b57;--ab:#e2f0ec;--w:#8a4b00;--wb:#fbeeda;--r:#9b2c2c;--rb:#f9e5e4}
@media(prefers-color-scheme:dark){:root{--bg:#141a18;--p:#1c2421;--i:#e6ece9;--s:#a3b1ab;--l:#35413c;--a:#6fcdb5;--ab:#1d3a33;--w:#f0bd78;--wb:#3b2c17;--r:#f2a5a0;--rb:#412322}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--i);font:16px/1.7 "Hiragino Sans","Noto Sans JP","Yu Gothic UI",Meiryo,sans-serif}
main{max-width:820px;margin:0 auto;padding:22px 16px 60px}h1{font-size:1.3rem;margin:0}h2{font-size:1.05rem;margin:30px 0 8px}
.s{color:var(--s);font-size:.86rem;margin:2px 0}ul{list-style:none;margin:0;padding:0;border:1px solid var(--l);border-radius:8px;background:var(--p)}
li{padding:12px 14px;border-top:1px solid var(--l)}li:first-child{border-top:0}.t{font-weight:600;overflow-wrap:anywhere}
a{color:var(--a)}.b{display:inline-block;border-radius:4px;padding:0 8px;margin-right:8px;font-size:.82rem;font-weight:600;background:var(--ab);color:var(--a)}
.b.w{background:var(--wb);color:var(--w)}.b.r{background:var(--rb);color:var(--r)}.q{white-space:pre-wrap;overflow-wrap:anywhere;margin:8px 0;padding:8px 12px;border-radius:6px;background:var(--wb)}
.o{display:flex;flex-wrap:wrap;gap:6px 18px;align-items:center;margin-top:6px}.o a,.o button{min-height:36px;display:inline-flex;align-items:center;font:inherit;font-size:.9rem}
button{border:1px solid var(--l);border-radius:6px;background:var(--bg);color:var(--i);padding:0 12px;cursor:pointer}.e{color:var(--s)}.err{border-radius:8px;padding:10px 14px;background:var(--rb);color:var(--r);margin-top:12px}
:focus-visible{outline:2px solid var(--a);outline-offset:2px}
"""
JS = """
document.addEventListener('click',function(e){var b=e.target.closest('button[data-p]');if(!b)return;var t=b.dataset.p;
function ok(){var o=b.textContent;b.textContent='写した';setTimeout(function(){b.textContent=o},1500)}
function old(){var a=document.createElement('textarea');a.value=t;document.body.appendChild(a);a.select();if(document.execCommand('copy'))ok();a.remove()}
if(navigator.clipboard)navigator.clipboard.writeText(t).then(ok,old);else old()});
"""


def render(d: dict | None, error: str = "") -> str:
    e = lambda s: html.escape(str(s), quote=True)       # noqa: E731

    def copy(text: str, label: str) -> str:
        return f'<button type="button" data-p="{e(text)}">{e(label)}</button>'

    def section(title: str, rows: list[str], empty: str) -> str:
        return f"<h2>{e(title)}</h2>" + (f"<ul>{''.join(rows)}</ul>" if rows else f'<p class="e">{e(empty)}</p>')

    def pr_row(p: dict) -> str:
        tone = "r" if p["badge"] in ("検査が赤", "衝突") else "w" if p["mine"] else ""
        links = [f'<a href="{e(p["url"])}">PR を開く</a>']
        if p["session"]:
            links.append(f'<a href="{e(p["session"])}">会話を開く</a>')
        if p.get("prompt"):
            links.append(copy(p["prompt"], "頼む文を写す"))
        ask = f'<div class="q">{e(p["ask"])}</div>' if p["ask"] else ""
        return (f'<li><div class="t"><span class="b {tone}">{e(p["badge"])}</span>#{p["number"]} {e(p["title"])}</div>'
                f'<p class="s">{e(p["note"])}・{e(age(p["updatedAt"]))}前に更新</p>{ask}<div class="o">{"".join(links)}</div></li>')
    body = ""
    if error:
        body += f'<p class="err">最新を読めなかった。{"下は前に読めた時の物。" if d else ""}<br>{e(error)}</p>'
    if d:
        mine, rest = [p for p in d["prs"] if p["mine"]], [p for p in d["prs"] if not p["mine"]]
        body += section("あなたの番", [pr_row(p) for p in mine], "いま待っている物はありません。")
        body += section("進んでいる", [pr_row(p) for p in rest] + [
            f'<li><div class="t"><span class="b">この PC だけ</span>{e(w["branch"])}</div>'
            f'<p class="s">{e(w["note"])}（{e(w["path"])}）</p></li>'
            for w in d["local"]], "進んでいる題はありません。")
        body += section("次に始める候補", [
            f'<li><div class="t">#{i["number"]} {e(i["title"])}</div><div class="o"><a href="{e(i["url"])}">issue を開く</a>'
            + copy(f"harness3 で、issue #{i['number']} を進めてください。最初に、今の main でも当てはまるかを確かめてください。", "始める文を写す") + "</div></li>"
            for i in d["issues"]], "着手待ちの issue はありません。")
        body += section("最近 main に入った物", [
            f'<li><a href="{e(p["url"])}">#{p["number"]}</a> {e(p["title"])} <span class="s">{e(age(p["mergedAt"]))}前</span></li>' for p in d["merged"]], "まだありません。")
        stamp = f"{dt.datetime.fromtimestamp(d['at']):%H:%M:%S} に読んだ・1 分ごとに更新"
    else:
        stamp = "まだ一度も読めていない"
    return (f'<!doctype html><html lang="ja"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
            f'<meta http-equiv="refresh" content="60"><title>harness3 の管理盤</title><style>{CSS}</style></head><body><main>'
            f'<h1>harness3 の管理盤</h1><p class="s">{e(stamp)}</p>{body}</main><script>{JS}</script></body></html>')


LOCK, LAST = threading.Lock(), {"data": None, "error": "", "tried": 0.0}


def page() -> str:
    with LOCK:
        if time.time() - LAST["tried"] > 20:
            LAST["tried"] = time.time()
            try:
                LAST.update(data=collect(), error="")
            except Exception as ex:     # noqa: BLE001  読めない事を画面に出す（黙って古い物を見せない）
                LAST["error"] = f"{type(ex).__name__}: {(getattr(ex, 'stderr', '') or str(ex))[-300:]}"
        return render(LAST["data"], LAST["error"])


class Handler(BaseHTTPRequestHandler):
    def do_GET(self) -> None:
        found = self.path.split("?")[0] == "/"
        out = (page() if found else "not found").encode()
        self.send_response(200 if found else 404)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(out)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(out)

    def log_message(self, *_: object) -> None:
        pass


def self_test() -> None:
    now = dt.datetime.now(dt.timezone.utc).isoformat()

    def pr(body: str = "", draft: bool = False, runs: tuple = (), mergeable: str = "MERGEABLE") -> dict:
        nodes = [{"__typename": "CheckRun", "name": n, "status": "COMPLETED" if c else "IN_PROGRESS", "conclusion": c, "startedAt": now} for n, c in runs]
        return {"number": 1, "title": "<b>題</b>", "url": "https://x/", "isDraft": draft, "headRefName": "h3/a", "isCrossRepository": False, "updatedAt": now,
                "body": body, "mergeable": mergeable, "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": nodes}} if runs else None}}]}}
    green, red = (("web", "SUCCESS"), ("required", "SUCCESS")), (("web", "FAILURE"), ("required", "FAILURE"))
    for want, mine, given in [
        ("マージできる", True, pr(runs=green)),
        ("検査が赤", False, pr(runs=red)),
        ("検査が赤", False, pr(runs=(("web", "FAILURE"), ("rust", None)))),
        ("検査待ち", False, pr(runs=(("web", "SUCCESS"), ("rust", None)))),
        ("検査待ち", False, pr()),
        ("検査待ち", False, pr(runs=(*green, ("required", None)))),
        ("衝突を確認中", False, pr(runs=green, mergeable="UNKNOWN")),
        ("衝突", False, pr(runs=green, mergeable="CONFLICTING")),
        ("作っている", False, pr("## 本人待ち\nなし\n\n## 次\n試す", draft=True)),
        ("作っている", False, pr("## 本人待ち\n<!-- あれば書く -->\n", draft=True)),
        ("答える", True, pr("## 決めた事\nx\n\n## 本人待ち\n- 並びを変えてよいか\n\n## 次\ny", draft=True)),
        ("答える", True, pr("**本人待ち**: 色はどちらか", draft=True, runs=red)),
    ]:
        got = classify(given)
        assert (got["badge"], got["mine"]) == (want, mine), (want, got["badge"], given["body"])
    assert [i["number"] for i in not_started([{"number": 57}, {"number": 575}, {"number": 580}], [pr("依頼 #575。次は #580")])] == [57, 580]
    assert waiting_on_me("## 決めた事\nx\n\n## 本人待ち\n- 並びを変えてよいか\n\n## 次\ny") == "並びを変えてよいか"
    sign = "\n\n🤖 Generated with [Claude Code](https://x)\n\nhttps://claude.ai/code/session_1"
    for nothing in ("## 本人待ち\nなし" + sign, "## 本人待ち\nなし（承認済み）", "## 本人待ち\n今はなし", "## 本人待ち\nありません。", "本人待ち: なし", "## 本人待ち" + sign, "## 次\nx"):
        assert waiting_on_me(nothing) == "", nothing
    for asked in ("## 本人待ち\n### 色\n赤か青か" + sign, "## 本人待ち（1 件）\n赤か青か", "## 本人待ち:\n赤か青か", "## **本人待ち**\n赤か青か", "**本人待ち**\n- 赤か青か", "本人待ち:\n- 色\n- 赤か青か\n\n## 次\ny"):
        got = waiting_on_me(asked)
        assert "赤か青か" in got and "session_" not in got and "y" not in got, (asked, got)
    data = {"prs": [classify(pr(runs=green))], "merged": [], "issues": [{"number": 2, "title": '"><script>x', "url": "https://x/"}], "local": [], "at": time.time()}
    out = render(data, "読めない")
    assert "<b>題" not in out and "<script>x" not in out and "最新を読めなかった" in out
    assert "まだ一度も読めていない" in render(None, "x")
    print("OK: h3-board の self-test")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    elif sys.argv[1:]:
        sys.exit(__doc__)
    else:
        print(f"http://127.0.0.1:{PORT}", flush=True)
        ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
