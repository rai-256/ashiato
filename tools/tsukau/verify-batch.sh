#!/usr/bin/env bash
# 確認バッチの前に「使ってみる席」を呼ぶ台本の、範囲と相手を決める部分（CH21 design D2）。
#
#   tools/tsukau/verify-batch.sh <tag>            # 確認バッチの準備が呼ぶ。範囲のある相手ごとに席を呼び、段落を標準出力へ・目録を dist/verify-<tag>/tsukau.json へ
#   tools/tsukau/verify-batch.sh --scopes <tag>   # cwd の確認バッチの作業ツリーから範囲を相手ごとに出す（席は呼ばない）
#   tools/tsukau/verify-batch.sh --print-limits   # 打ち切りの秒数（verify-prep.sh が読む）
#   tools/tsukau/verify-batch.sh --print-seat-path  # 席に渡す PATH（Android の道具の置き場を外したもの）
#   tools/tsukau/verify-batch.sh real-check-seat-path  # 本物の claude -p で、席の Bash で adb と emulator が見つからないことを確かめる
#   tools/tsukau/verify-batch.sh --self-test
#
# --scopes の出力: 相手を web・pc・android の順に、1 行 = <相手> TAB <ID> TAB <head> TAB <ID> <表題>: <何のためか>
#   <head> は PR のいちばん新しいコミット（merge の 2 つ目の親。D10 の突き合わせに使う）。範囲が空の相手は行が無い。
# 範囲は機械で決める。AI に要約させない。同じ木からは同じ出力になる。
set -euo pipefail

PURPOSE_MAX=120
WIN_CWD="${TSUKAU_TEST_WIN_CWD:-/mnt/c}"

# $1=tag。確認バッチ <tag> に入れる merge を古い順に「<merge> TAB <head の枝名>」で出す
batch_merges() {
  local tag="$1" log sha subj
  # git の失敗（origin/main が無い・木でない）は握りつぶさず、呼び出し元へ rc≠0 で返す
  log="$(git log --merges --first-parent --reverse --format='%H%x09%s' origin/main..HEAD)" || return 1
  while IFS=$'\t' read -r sha subj; do
    [[ -z "$sha" ]] && continue
    if [[ "$subj" =~ ^verify:\ \#[0-9]+\ (.+)\ を確認バッチ\ (.+)\ に入れる$ ]] && [[ "${BASH_REMATCH[2]}" == "$tag" ]]; then
      printf '%s\t%s\n' "$sha" "${BASH_REMATCH[1]}"
    fi
  done <<<"$log"
}

# $1=ファイル名 → 数えない（試験の置き場）なら 0
is_test_path() {
  case "$1" in
    web/src/__tests__/*|crates/tests/*|crates/*/tests/*|crates/*/*/tests/*|*_tests.rs) return 0 ;;
    collector-android/app/src/test/*|collector-android/app/src/androidTest/*) return 0 ;;
  esac
  return 1
}

# stdin=ファイル名 → 入れる相手（web pc android のうち該当するもの）を 1 行 1 相手で出す
targets_of() {
  local f web=0 pc=0 android=0
  while IFS= read -r f; do
    [[ -z "$f" ]] && continue
    is_test_path "$f" && continue
    case "$f" in
      web/src/*|web/index.html|web/public/*) web=1 ;;
      crates/*|migrations/*|tools/release/*) pc=1 ;;
      collector-android/*) android=1 ;;
    esac
  done
  ((web)) && echo web
  ((pc)) && echo pc
  ((android)) && echo android
  return 0
}

# $1=ID（ST12 / CH21） → 「<ID> <表題>[: <何のためか>]」。文書が無ければ ID だけ
scope_text() {
  local id="$1" doc
  case "$id" in
    ST*) doc="docs/stories/$id.md" ;;
    *) doc="docs/changes/$id.md" ;;
  esac
  python3 -I - "$id" "$doc" "$PURPOSE_MAX" <<'PY'
import re, sys
id_, doc, mx = sys.argv[1], sys.argv[2], int(sys.argv[3])
try:
    # 非 UTF-8 の文書でも範囲を落とさない（壊れた字は置き換える。review/code.md R37 の 1）
    text = open(doc, encoding="utf-8", errors="replace").read()
except OSError:
    print(id_)
    raise SystemExit
lines = text.split("\n")
title = ""
if lines and lines[0].strip() == "---":
    for ln in lines[1:]:
        if ln.strip() == "---":
            break
        m = re.match(r"title:\s*(.*)$", ln)
        if m:
            title = m.group(1).strip().strip("\"'")
            break
purpose = ""
in_val = False
para = []
def first_para(p):
    return p[0].strip() if p and not p[0].lstrip().startswith((">", "（")) else ""
for ln in lines + [""]:
    if re.match(r"##\s+価値\s*$", ln):
        in_val, para = True, []
        continue
    if in_val and re.match(r"##\s", ln):
        break
    if not in_val:
        continue
    if ln.strip() == "":
        purpose = first_para(para)
        if purpose:
            break
        para = []
    else:
        para.append(ln)
head = id_ + (" " + title if title else "")
print(head + (": " + purpose[:mx] if purpose else ""))
PY
}

scopes() {
  local tag="$1" sha branch head id t text merges names targets
  local -A seen=()
  local rows=""
  git rev-parse --verify -q origin/main >/dev/null ||
    { echo "verify-batch.sh: origin/main が無い、または git の木ではない（範囲を決められない）" >&2; return 1; }
  merges="$(batch_merges "$tag")" || return 1
  while IFS=$'\t' read -r sha branch; do
    [[ -z "$sha" ]] && continue
    # Story と change のブランチ（feat/st<NN>-・feat/ch<NN>-。ID は 2 桁）だけ（review/code.md R37 の 2）
    [[ "$branch" =~ ^feat/(st|ch)([0-9]{2})- ]] || continue
    id="$(printf '%s%s' "${BASH_REMATCH[1]}" "${BASH_REMATCH[2]}" | tr '[:lower:]' '[:upper:]')"
    head="$(git rev-parse "$sha^2")"
    text="$(scope_text "$id")"
    names="$(git diff --name-only "$sha^1" "$sha")"
    targets="$(targets_of <<<"$names")"
    while IFS= read -r t; do
      [[ -z "$t" ]] && continue
      rows+="$t"$'\t'"$id"$'\t'"$head"$'\t'"$text"$'\n'
    done <<<"$targets"
  done <<<"$merges"
  local want
  for want in web pc android; do
    while IFS=$'\t' read -r t id head text; do
      [[ "$t" == "$want" ]] || continue
      [[ -n "${seen[$t/$id]:-}" ]] && continue
      seen[$t/$id]=1
      printf '%s\t%s\t%s\t%s\n' "$t" "$id" "$head" "$text"
    done <<<"$rows"
  done
}


# ---- 席を呼ぶ（design D8〜D11・D14・D21・D27・D32・D33） ----

# 定数（design D8・D27・D5（仮））
SEAT_MINUTES=10 SEAT_TOKENS=200000          # 毎回
RECHECK_MINUTES=5 RECHECK_TOKENS=100000     # 直した後の確かめ直し
TERM_S=1860 KILL_S=360                      # 立てる上限 900 + 席 600 + 片付け 300 + 60 で SIGTERM、さらに 360 秒待って止める
BUILD_LIMIT_S=2400 TOTAL_LIMIT_S=9360       # PC の組み立て・準備の内側の合計（組み立て + 3 つの相手の 2,220 秒ずつ + 300）
PREP_LIMIT_S=9960                           # 外側: 内側の合計 + 作業ツリー・初期化・片付けの余白 600
TSUKAU_AVD=ashiato-tsukau-api35
# 伏せた題と確かめ直しの範囲の頭。ここだけで決め、python（PYLIB）へは py() が環境で渡す（review/code.md R37 の 5）
HIDDEN_TITLE='（題は手元の結果に）'
RECHECK_PREFIX='直した違和感が直ったか: '

SELF="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"
SELF_ROOT="$(cd "$(dirname "$SELF")/../.." && pwd)"

target_word() { case "$1" in web) echo 画面 ;; pc) echo PC ;; android) echo 携帯 ;; esac; }

# 席に渡す PATH: $ANDROID_HOME と $ANDROID_SDK_ROOT の下の置き場を外す（ほかの並びは変えない。空の変数は数えない。D32）
seat_path() {
  local -a bases=() parts=() out=()
  local b p drop=0
  for b in "${ANDROID_HOME:-}" "${ANDROID_SDK_ROOT:-}"; do
    b="${b%/}"
    [[ -n "$b" ]] && bases+=("$b")
  done
  if ((${#bases[@]} == 0)); then printf '%s\n' "$PATH"; return 0; fi
  IFS=: read -r -a parts <<<"$PATH"
  for p in "${parts[@]}"; do
    local hit=0
    for b in "${bases[@]}"; do
      if [[ "$p" == "$b" || "$p" == "$b"/* ]]; then hit=1; break; fi
    done
    if ((hit)); then drop=1; else out+=("$p"); fi
  done
  if ((drop == 0)); then printf '%s\n' "$PATH"; return 0; fi
  local IFS=:
  printf '%s\n' "${out[*]}"
}

# $1=PATH → その PATH で adb か emulator が名前で見つかれば、見つかった置き場を出して rc=0
seat_tools_found() {
  local c p found=1
  for c in adb emulator; do
    p="$(PATH="$1"; hash -r; command -v "$c" 2>/dev/null || true)"
    if [[ -n "$p" ]]; then echo "$c=$p"; found=0; fi
  done
  return "$found"
}

# 立てたものの一覧（Sandbox・専用 AVD のエミュレータ・携帯の網を持たない箱・compose project）。増えたかを呼ぶ前後の差で見る（D8・D22（仮））
# wsb の置き場（wsb_bin）は 3 つの台本で共通（review/code.md R39 の 4）
# shellcheck source=tools/tsukau/wsb-bin.sh
. "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/wsb-bin.sh"
snap() {
  local wsb
  wsb="$(wsb_bin)"
  {
    if [[ -n "$wsb" ]]; then
      (cd "$WIN_CWD" && timeout 20 "$wsb" list 2>/dev/null) | grep -Eo '[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}' | sed 's/^/wsb:/' || true
    fi
    "${TSUKAU_TEST_PS:-ps}" -eo pid,args 2>/dev/null \
      | awk -v avd="$TSUKAU_AVD" '{ pid=$1; $1=""; if ($0 ~ ("(^|[ \t])-avd[ \t]+" avd "([ \t]|$)")) print "avd:" pid; else if ($0 ~ /^[ \t]*ashiato-tsukau-box([ \t]|$)/) print "box:" pid }' || true
    "${TSUKAU_TEST_DOCKER:-docker}" compose ls --all --quiet 2>/dev/null | grep '^ashiato-tsukau-' | sed 's/^/compose:/' || true
  } | LC_ALL=C sort -u
}

# 表と JSON の組み立て（stdlib のみ）
read -r -d '' PYLIB <<'PY' || true
import json, os, sys, argparse, re

OK = ("done", "time", "tokens")
ORDER = ("web", "pc", "android")
WORD = {"web": "画面", "pc": "PC", "android": "携帯"}
HEAD = "使ってみる席（AI が利用者として使ってみた結果。人間の確認ではない）"
RECHECK_PREFIX = os.environ["TSUKAU_RECHECK_PREFIX"]
HIDDEN_TITLE_FALLBACK = os.environ["TSUKAU_HIDDEN_TITLE"]
STOP_OK_TEXT = {"done": "席が自分で終えた", "time": "時間を使い切った", "tokens": "token を使い切った"}
STOP_BAD_TEXT = {"crashed": "席が途中で落ちた", "env_failed": "相手を立てられなかった", "interrupted": "中断した"}


def rd(path, default=None):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def rows_of(path):
    out = []
    try:
        for ln in open(path, encoding="utf-8").read().split("\n"):
            if ln:
                id_, head, text = (ln.split("\t", 2) + ["", ""])[:3]
                out.append((id_, head, text))
    except OSError:
        pass
    return out


def public_candidate_id(value):
    return value if isinstance(value, str) and re.fullmatch(r"C[0-9]{1,4}", value) else "C?"


def title_of(id_, text):
    if text.startswith(RECHECK_PREFIX):
        return text[len(RECHECK_PREFIX):]
    t = text
    if t == id_:
        return ""
    if t.startswith(id_ + " "):
        t = t[len(id_) + 1:]
    i = t.find(": ")
    return t[:i] if i >= 0 else t


def cmd_filter_tried(a):
    recs = []
    try:
        for ln in open(a.tried, encoding="utf-8"):
            try:
                r = json.loads(ln)
            except ValueError:
                continue
            if isinstance(r, dict):
                recs.append(r)
    except OSError:
        pass
    kept, earlier = [], []
    for id_, head, text in rows_of(a.rows):
        hit = None
        for r in recs:
            if (r.get("target") == a.target and r.get("id") == id_ and r.get("head") == head
                    and r.get("stop") in OK):
                hit = r
        if hit is None:
            kept.append("\t".join((id_, head, text)))
        else:
            # 過去の実行結果の自由文は公開の段落へ再掲しない。候補の
            # 件数と ID だけなら、安全に「伏せた題」として示せる。
            cands = []
            try:
                res = rd(os.path.join(hit.get("run") or "", "result.json"), {})
                for c in res.get("candidates", []) if isinstance(res, dict) else []:
                    if isinstance(c, dict) and isinstance(c.get("id"), str):
                        cands.append({"id": public_candidate_id(c["id"])})
            except (OSError, TypeError):
                pass
            earlier.append({"id": id_, "tag": hit.get("tag"), "run": hit.get("run"), "cands": cands})
    open(a.keep, "w", encoding="utf-8").write("".join(k + "\n" for k in kept))
    json.dump(earlier, open(a.earlier, "w", encoding="utf-8"), ensure_ascii=False)


def cmd_append_tried(a):
    from datetime import datetime
    os.makedirs(os.path.dirname(a.tried), exist_ok=True)
    at = datetime.now().astimezone().isoformat(timespec="seconds")
    with open(a.tried, "a", encoding="utf-8") as f:
        for id_, head, _ in rows_of(a.rows):
            f.write(json.dumps({"target": a.target, "id": id_, "head": head, "tag": a.tag,
                                "run": a.run or None, "stop": a.stop, "at": at}, ensure_ascii=False) + "\n")


def cmd_parse(a):
    last = None
    try:
        lines = [ln for ln in open(a.out, encoding="utf-8", errors="replace").read().split("\n") if ln.strip()]
        last = json.loads(lines[-1]) if lines else None
    except (OSError, ValueError):
        last = None
    if not isinstance(last, dict) or not isinstance(last.get("stop"), str):
        print("null")
        return
    cnt = last.get("count")
    run = last.get("run")
    clean = last.get("cleanup")
    print(json.dumps({"stop": last["stop"], "count": cnt if isinstance(cnt, int) and not isinstance(cnt, bool) else 0,
                      "run": run if isinstance(run, str) and run.startswith("/") else None,
                      "cleanup": clean if isinstance(clean, str) else None}, ensure_ascii=False))


def cmd_cands(a):
    res = rd(os.path.join(a.run, "result.json"), {})
    cands = res.get("candidates") if isinstance(res, dict) else None
    for c in cands if isinstance(cands, list) else []:
        if isinstance(c, dict) and isinstance(c.get("id"), str) and isinstance(c.get("title"), str):
            t = " ".join(c["title"].split())
            print(public_candidate_id(c["id"]) + "\t" + t)


def cmd_status(a):
    last = rd(a.last, None) if a.last else None
    rows = rows_of(a.rows)
    cands = []
    pubs = open(a.pub, encoding="utf-8").read().split("\n") if a.pub and os.path.exists(a.pub) else []
    try:
        raw = [ln.split("\t", 1) for ln in open(a.cands, encoding="utf-8").read().split("\n") if ln]
    except OSError:
        raw = []
    for i, r in enumerate(raw):
        cands.append({"id": r[0], "title": pubs[i] if i < len(pubs) else HIDDEN_TITLE_FALLBACK})
    st = {"kind": a.kind, "rc": a.rc, "timed": a.timed == "1", "leftover": a.leftover == "1", "last": last,
          "scope": [{"id": i, "title": title_of(i, t)} for i, _, t in rows],
          "earlier": rd(a.earlier, []), "recheck": rd(a.recheck, []), "cands": cands}
    json.dump(st, open(os.path.join(a.work, a.target + ".status.json"), "w", encoding="utf-8"), ensure_ascii=False)



def called_text(st):
    last, timed = st.get("last"), st.get("timed")
    stop = last.get("stop") if isinstance(last, dict) else None
    if st.get("rc") == 2 or stop is None:
        return ("時間の上限で打ち切った" if timed else "席を呼べなかった"), "not_run"
    if stop in OK:
        n = last.get("count", 0)
        text = STOP_OK_TEXT[stop] + "。違和感の候補 %d 件" % n
        c = st.get("cands") or []
        if c:
            text += "（" + "／".join("%s %s" % (x["id"], x["title"]) for x in c) + "）"
        return text, "ran"
    if timed:
        return "時間の上限で打ち切った", "not_run"
    if stop in STOP_BAD_TEXT:
        return STOP_BAD_TEXT[stop], "not_run"
    return "席を呼べなかった", "not_run"


def cmd_render(a):
    paras = [HEAD]
    targets = []
    for t in ORDER:
        w = WORD[t]
        st = rd(os.path.join(a.work, t + ".status.json"), None) or {"kind": "nocall"}
        kind = st["kind"]
        last = st.get("last") if isinstance(st.get("last"), dict) else None
        if kind == "empty":
            text, state = "回さなかった（この回に%sを変えたものが無い）" % (" PC " if w == "PC" else w), "skipped"
        elif kind == "nonew":
            text, state = "回さなかった（この回に新しく入った%sのものが無い）" % (" PC " if w == "PC" else w), "skipped"
        elif kind == "norecheck":
            text, state = "回さなかった（直した候補が無い）", "skipped"
        elif kind == "zip":
            text, state = "配る zip を組めず、回さなかった", "not_run"
        elif kind == "called":
            text, state = called_text(st)
        else:
            text, state = "席を呼べなかった", "not_run"
        leftover = bool(st.get("leftover")) or (last is not None and isinstance(last.get("cleanup"), str)
                                                 and last["cleanup"] not in ("", "済み"))
        if kind == "called" and leftover:
            text += "。片付けに残りがある"
        # 席が終えた回（state が ran）だけ「確かめ直した」と書く（落ちた・呼べなかった回は書かない。review/code.md R37 の 3）
        if st.get("recheck") and kind == "called" and state == "ran":
            text += "。直した候補を確かめ直した"
        earlier_has_candidates = False
        if st.get("earlier"):
            shown = []
            for e in st["earlier"]:
                cands = e.get("cands") if isinstance(e.get("cands"), list) else []
                earlier_has_candidates = earlier_has_candidates or bool(cands)
                titles = "／".join("%s %s" % (c["id"], HIDDEN_TITLE_FALLBACK)
                                  for c in cands if isinstance(c, dict) and isinstance(c.get("id"), str))
                detail = "候補 %d 件" % len(cands)
                if titles:
                    detail += "（%s）" % titles
                shown.append("%s（%s、%s）" % (e["id"], e["tag"], detail))
            text += "。前の回で試した: " + "、".join(shown)
        if ((kind == "called" and last is not None and (last.get("count") or 0) > 0)
                or earlier_has_candidates):
            text += "。候補の本文は手元の目録から確認し、直す・本人に聞く・違和感の issue にする"
        paras.append("%s: %s" % (w, text))
        scope = [] if kind in ("empty", "nonew", "norecheck") else st.get("scope", [])
        targets.append({"target": t, "state": state, "scope": scope,
                        "run": last.get("run") if last else None,
                        "earlier": st.get("earlier", []), "recheck": st.get("recheck", [])})
    json.dump({"v": 1, "tag": a.tag, "targets": targets}, open(a.json, "w", encoding="utf-8"),
              ensure_ascii=False, indent=2)
    sys.stdout.write("\n\n".join(paras) + "\n")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("filter-tried"); p.set_defaults(f=cmd_filter_tried)
    for k in ("tried", "target", "rows", "keep", "earlier"):
        p.add_argument(k)
    p = sub.add_parser("append-tried"); p.set_defaults(f=cmd_append_tried)
    for k in ("tried", "target", "rows", "tag", "run", "stop"):
        p.add_argument(k)
    p = sub.add_parser("parse"); p.set_defaults(f=cmd_parse); p.add_argument("out")
    p = sub.add_parser("cands"); p.set_defaults(f=cmd_cands); p.add_argument("run")
    p = sub.add_parser("status"); p.set_defaults(f=cmd_status)
    for k in ("work", "target", "kind", "rc", "timed", "leftover", "last", "rows", "earlier", "recheck", "cands", "pub"):
        p.add_argument(k)
    p.set_defaults(rc=0)
    p = sub.add_parser("render"); p.set_defaults(f=cmd_render)
    for k in ("work", "tag", "json"):
        p.add_argument(k)
    a = ap.parse_args()
    if hasattr(a, "rc"):
        a.rc = int(a.rc)
    a.f(a)


main()
PY

py() { TSUKAU_HIDDEN_TITLE="$HIDDEN_TITLE" TSUKAU_RECHECK_PREFIX="$RECHECK_PREFIX" python3 -I -c "$PYLIB" "$@"; }

# 題（1 行 1 題）を公開の題の台本に通す。台本が落ちるか行数が合わなければ全部伏せる（D12・D28）
public_titles() { # $1=題のファイル → 標準出力に同じ行数
  local n out
  n="$(wc -l <"$1")"
  if out="$(cd "$PWD" && "$SELF_ROOT/tools/tsukau/public-title.sh" <"$1" 2>>"$LOG")" && [[ "$(printf '%s\n' "$out" | wc -l)" -eq "$n" ]]; then
    printf '%s\n' "$out"
  else
    local i
    for ((i = 0; i < n; i++)); do echo "$HIDDEN_TITLE"; done
  fi
}

log() { printf '%s\n' "$*" >>"$LOG"; }

drop_wt() {
  [[ -n "${WT:-}" ]] || return 0
  git worktree remove --force "$WT" >>"$LOG" 2>&1 || true
  rm -rf "$WT"
  git worktree prune >>"$LOG" 2>&1 || true
  WT=""
}

batch_cleanup() {
  drop_wt
  [[ -n "${WORK:-}" ]] && rm -rf "$WORK"
  return 0
}

# $1=相手 $2=種別（empty nonew norecheck zip nocall）— 席を呼ばない記録
put_status() { py status "$WORK" "$1" "$2" 0 0 0 "" "$WORK/$1.keep" "$WORK/$1.earlier.json" "$WORK/$1.recheck.json" "" ""; }

# 確かめ直しの範囲（D27）: $1=相手 → $WORK/$1.keep（id TAB "" TAB 範囲の行）と $WORK/$1.recheck.json
recheck_scope() {
  python3 -I - "$TSUKAU_RECHECK" "$1" "$WORK/$1.keep" "$WORK/$1.recheck.json" "$RECHECK_PREFIX" <<'PY'
import json, os, sys
src, target, keep, recheck, prefix = sys.argv[1:6]
try:
    items = json.load(open(src, encoding="utf-8")).get("items", [])
except (OSError, ValueError, AttributeError) as e:
    print("TSUKAU_RECHECK が読めない: %s" % e, file=sys.stderr)
    sys.exit(3)
rows, done = [], []
for it in items if isinstance(items, list) else []:
    if not isinstance(it, dict) or it.get("target") != target:
        continue
    run, id_ = it.get("run"), it.get("id")
    title = None
    try:
        res = json.load(open(os.path.join(run, "result.json"), encoding="utf-8"))
        for c in res.get("candidates", []):
            if c.get("id") == id_ and isinstance(c.get("title"), str):
                title = " ".join(c["title"].split())
    except (OSError, ValueError, AttributeError, TypeError):
        pass
    if title is None:
        print("確かめ直しの項目の題を引けない: %s %s" % (run, id_), file=sys.stderr)
        continue
    rows.append("%s\t\t%s%s" % (id_, prefix, title))
    done.append({"id": id_, "run": run})
open(keep, "w", encoding="utf-8").write("".join(r + "\n" for r in rows))
json.dump(done, open(recheck, "w", encoding="utf-8"), ensure_ascii=False)
PY
}

# 席を相手 1 つ分呼ぶ。$1=相手
do_target() {
  local t="$1" W minutes tokens
  W="$(target_word "$t")"
  local keep="$WORK/$t.keep" earlier="$WORK/$t.earlier.json" recheck="$WORK/$t.recheck.json"
  echo '[]' >"$earlier"; echo '[]' >"$recheck"; : >"$keep"

  if [[ -n "${TSUKAU_RECHECK:-}" ]]; then
    minutes=$RECHECK_MINUTES tokens=$RECHECK_TOKENS
    if ! recheck_scope "$t" 2>>"$LOG"; then put_status "$t" nocall; return 0; fi
    [[ -s "$keep" ]] || { put_status "$t" norecheck; return 0; }
  else
    minutes=$SEAT_MINUTES tokens=$SEAT_TOKENS
    # 範囲を決められなかった回は、範囲を空のまま「呼べなかった」にする（仮の行を目録に載せない。review/code.md R37 の 4）
    if [[ -n "${SC_FAILED:-}" ]]; then put_status "$t" nocall; return 0; fi
    awk -F'\t' -v t="$t" '$1 == t' <<<"$SC" | cut -f2- >"$WORK/$t.rows" || true
    [[ -s "$WORK/$t.rows" ]] || { put_status "$t" empty; return 0; }
    py filter-tried "$OUT_ROOT/verify-index/tried.jsonl" "$t" "$WORK/$t.rows" "$keep" "$earlier" 2>>"$LOG" || cp "$WORK/$t.rows" "$keep"
    [[ -s "$keep" ]] || { put_status "$t" nonew; return 0; }
  fi

  if [[ -n "$SEAT_BLOCK" ]]; then put_status "$t" nocall; return 0; fi

  local -a env_args=()
  case "$t" in
    web | android) env_args+=("ASHIATO_TSUKAU_SERVER_BIN=$DIST/ashiato-server" "ASHIATO_TSUKAU_WEB_DIST=$DIST/web") ;;
    pc)
      if [[ -z "$ZIP_STATE" ]]; then
        if timeout --foreground "$BUILD_LIMIT_S" "${TSUKAU_TEST_BUILD_PC:-$SELF_ROOT/tools/tsukau/build-pc.sh}" "$DIST/tsukau-pc" >>"$LOG" 2>&1; then
          ZIP_STATE=ok
        else
          ZIP_STATE=fail
          log "配る zip を組めなかった（build-pc.sh が rc≠0）"
        fi
      fi
      if [[ "$ZIP_STATE" != ok ]]; then put_status "$t" zip; return 0; fi
      env_args+=("ASHIATO_TSUKAU_PC_ZIPS=$DIST/tsukau-pc")
      ;;
  esac

  # 使い捨ての作業ツリー（D9）
  WT="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau-wt.XXXXXX")"
  if ! git worktree add --detach "$WT" HEAD >>"$LOG" 2>&1; then
    log "作業ツリーを作れなかった"; drop_wt; put_status "$t" nocall; return 0
  fi
  if ! python3 "${TSUKAU_TEST_INIT_PY:-$SELF_ROOT/.harness2/scripts/init.py}" --worktree "$WT" >>"$LOG" 2>&1 || [[ ! -e "$WT/.harness2" ]]; then
    log "harness2 を繋げなかった（init.py --worktree）"; drop_wt; put_status "$t" nocall; return 0
  fi

  local scope out="$WORK/$t.out" before after rc=0 timed=0 leftover=0
  scope="$(cut -f3 "$keep")"
  before="$(snap)"
  # 外側の監督役がこの batch の process group へ TERM を渡せるよう、timeout は
  # 自分だけの process group を作らない。これで前面実行中でも cleanup が遅れない。
  env PATH="$SEAT_PATH" "${env_args[@]}" "$TIMEOUT" --foreground -k "${TSUKAU_TEST_KILL_S:-$KILL_S}" "${TSUKAU_TEST_TERM_S:-$TERM_S}" \
    "$PY" "${TSUKAU_TEST_TSUKAU_PY:-$WT/scripts/tsukau.py}" run --repo "$WT" --scope "$scope" --target "$t" \
    --minutes "$minutes" --tokens "$tokens" --label "verify-$TAG" >"$out" 2>"$WORK/$t.err" </dev/null || rc=$?
  { echo "== $t: rc=$rc（--minutes $minutes --tokens $tokens）"; cat "$WORK/$t.err"; echo "-- stdout"; cat "$out"; } >>"$LOG"
  if ((rc == 124 || rc == 137)); then
    timed=1
    after="$(snap)"
    if [[ -n "$(LC_ALL=C comm -13 <(printf '%s\n' "$before") <(printf '%s\n' "$after"))" ]]; then leftover=1; fi
  fi
  drop_wt

  py parse "$out" >"$WORK/$t.last.json"
  local run stop
  run="$(python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); print((d or {}).get("run") or "")' "$WORK/$t.last.json" 2>/dev/null)" || run=""
  stop="$(python3 -I -c 'import json,sys; d=json.load(open(sys.argv[1])); print((d or {}).get("stop") or "")' "$WORK/$t.last.json" 2>/dev/null)" || stop=""
  : >"$WORK/$t.cands"; : >"$WORK/$t.pub"
  if [[ -n "$run" && "$stop" != "" ]]; then
    py cands "$run" >"$WORK/$t.cands" 2>>"$LOG" || : >"$WORK/$t.cands"
    if [[ -s "$WORK/$t.cands" ]]; then
      cut -f2 "$WORK/$t.cands" >"$WORK/$t.titles"
      public_titles "$WORK/$t.titles" >"$WORK/$t.pub" || true
    fi
  fi
  # 席が終えたものは試した記録へ（確かめ直しは足さない。D21）
  if [[ -z "${TSUKAU_RECHECK:-}" && ( "$stop" == done || "$stop" == time || "$stop" == tokens ) ]]; then
    py append-tried "$OUT_ROOT/verify-index/tried.jsonl" "$t" "$keep" "$TAG" "$run" "$stop" 2>>"$LOG" || log "試した記録へ足せなかった"
  fi
  py status "$WORK" "$t" called "$rc" "$timed" "$leftover" "$WORK/$t.last.json" "$keep" "$earlier" "$recheck" "$WORK/$t.cands" "$WORK/$t.pub"
}

# 確認バッチの準備の入口。どの道でも rc=0 で段落を出す
batch() {
  set +e
  TAG="$1"
  DIST="$PWD/dist/verify-$TAG"
  mkdir -p "$DIST"
  LOG="$DIST/tsukau.log"
  : >"$LOG" 2>/dev/null || LOG=/dev/null
  OUT_ROOT="${TSUKAU_TEST_OUT_ROOT:-$HOME/.local/state/ashiato2/tsukau}"
  WORK="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau-work.XXXXXX")"
  WT=""
  trap batch_cleanup EXIT
  trap 'exit 143' TERM HUP
  trap 'exit 130' INT
  PY="$(command -v python3)"
  TIMEOUT="$(command -v timeout)"
  ZIP_STATE=""
  SEAT_PATH="$(seat_path)"
  SEAT_BLOCK=""
  local found
  if found="$(seat_tools_found "$SEAT_PATH")"; then
    SEAT_BLOCK=1
    log "席の PATH から adb を外せない（外した後も名前で見つかる）: $(printf '%s' "$found" | tr '\n' ' ')"
  fi

  SC="" SC_FAILED=""
  if [[ -z "${TSUKAU_RECHECK:-}" ]]; then
    local sc_rc=0
    SC="$("$SELF" --scopes "$TAG" 2>>"$LOG")" || sc_rc=$?
    if ((sc_rc != 0)); then
      log "範囲を決められなかった（--scopes が rc=$sc_rc）"
      SEAT_BLOCK=1 SC_FAILED=1 SC=""
    fi
  fi

  local t
  for t in web pc android; do
    do_target "$t" || put_status "$t" nocall
  done
  py render "$WORK" "$TAG" "$DIST/tsukau.json"
  return 0
}

# 本物の席の Bash で adb と emulator が名前で見つからないことを、本物の claude -p で確かめる（design D32・review/spec.md R34）
real_check_seat_path() {
  local seat out rc=0 note prem="$SELF_ROOT/openspec/changes/ch21-trial-use-before-verify/premises.md"
  local rev="$SELF_ROOT/openspec/changes/ch21-trial-use-before-verify/review/seat-path-real-check.md"
  local cwd claude_bin gitp
  seat="$(seat_path)"
  claude_bin="$(command -v claude)" || { echo "NG: claude が無い" >&2; return 1; }
  cwd="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau-real.XXXXXX")"
  # 本物の claude -p は $TMPDIR/claude-<uid> を残すので、TMPDIR を消す置き場の中に向ける（review/code.md R37 の 7）
  mkdir -p "$cwd/tmp"
  out="$(cd "$cwd" && PATH="$seat" TMPDIR="$cwd/tmp" timeout 300 "$claude_bin" -p --model "${TSUKAU_REAL_MODEL:-haiku}" \
    --permission-mode "${HARNESS_PERMISSION_MODE:-auto}" \
    'Bash で次の 1 行をそのまま 1 回だけ走らせ、出た出力を一字も変えずに最後の返事として返してください（説明は要りません）: command -v adb; command -v emulator; command -v git' \
    2>&1 </dev/null)" || rc=$?
  rm -rf "$cwd"
  if ((rc != 0)); then echo "NG: 本物の席（claude -p）が rc=$rc で終わった: $out" >&2; return 1; fi
  echo "== Scenario: 本物の席の Bash で、adb と emulator が名前で見つからない"
  printf '%s\n' "$out"
  if grep -Eq '/(adb|emulator)([^[:alnum:]_-]|$)' <<<"$out"; then
    mkdir -p "$(dirname "$rev")"
    {
      echo "# 席の Bash で adb か emulator が名前で見つかった（design D32 の反転条件）"
      echo
      echo "$(date +%F): \`verify-batch.sh real-check-seat-path\` が渡した PATH でも、本物の席の Bash で次が出た。席の Bash が PATH を足し戻す道を調べ、外し方を本人に聞く（A）。"
      echo
      echo '```'
      printf '%s\n' "$out"
      echo '```'
    } >"$rev"
    echo "NG: 席の Bash で adb か emulator が名前で見つかった（$rev に書いた。A として人間へ）" >&2
    return 1
  fi
  gitp="$(grep -Eo '/[^[:space:]`]*/git' <<<"$out" | head -1)"
  if [[ -z "$gitp" ]]; then
    echo "NG: 席の Bash の出力に git の置き場が無い（確かめられない）: $out" >&2
    return 1
  fi
  note="【real-check-seat-path $(date +%F): 本物の席の Bash（claude -p）で adb と emulator は見つからず、git は $gitp で見つかった】"
  python3 -I - "$prem" "$note" <<'PY'
import re, sys
path, note = sys.argv[1:3]
lines = open(path, encoding="utf-8").read().split("\n")
for i, ln in enumerate(lines):
    if ln.startswith("| この PC で `adb` と `emulator`"):
        cells = ln.split(" | ")
        # 結果の欄は後ろから 2 つ目の手前（… | 結果 | 種類 | 確かさ |）
        k = len(cells) - 3
        cells[k] = re.sub(r"【real-check-seat-path[^】]*】", "", cells[k]).rstrip() + " " + note
        lines[i] = " | ".join(cells)
        break
else:
    sys.exit("premises.md に該当の行が無い")
open(path, "w", encoding="utf-8").write("\n".join(lines))
PY
}

# ---- 自己試験 ----
T_FAIL=0
check() { # $1=名前 $2=期待 $3=実際
  if [[ "$2" == "$3" ]]; then echo "ok: $1"; else
    echo "NG: $1"; echo "  期待: $2" | sed 's/\t/<TAB>/g'; echo "  実際: $3" | sed 's/\t/<TAB>/g'; T_FAIL=1
  fi
}

# $1=置き場 → origin/main を持つ木を作る（文書は main に置く）
mk_tree() {
  local d="$1"
  git init -q -b main "$d"
  git -C "$d" config user.email t@example.invalid
  git -C "$d" config user.name t
  git -C "$d" config commit.gpgsign false
  mkdir -p "$d/docs/stories" "$d/docs/changes"
  printf 'dist/\n.env\n' >"$d/.gitignore"
  printf -- '---\nid: ST12\ntitle: 1 日の画面\n---\n\n# ST12\n\n## 価値\n\n本人として、1 日の動きを 1 枚で見たい。なぜなら、続かないから。\n\n## 次\n\nx\n' >"$d/docs/stories/ST12.md"
  printf -- '---\nid: CH31\ntitle: 並びを直す\n---\n\n## 価値\n\n（`hx change` の依頼の逐語。…）\n\n## 依頼\n\nx\n' >"$d/docs/changes/CH31.md"
  printf -- '---\nid: CH33\ntitle: 並び\n---\n\n## 価値\n\n> 第 1 回の答えで…\n\n本人として、並びを読みたい。\n' >"$d/docs/changes/CH33.md"
  echo base >"$d/README"
  git -C "$d" add -A
  git -C "$d" commit -q -m base
  git -C "$d" update-ref refs/remotes/origin/main HEAD
  git -C "$d" checkout -q -b batch
}

# $1=木 $2=head の枝名 $3=PR 番号 $4..=変えるファイル
mk_merge() {
  local d="$1" br="$2" pr="$3" f
  shift 3
  git -C "$d" checkout -q -b "$br" origin/main
  for f in "$@"; do
    mkdir -p "$d/$(dirname "$f")"
    echo "$br" >>"$d/$f"
  done
  git -C "$d" add -A
  git -C "$d" commit -q -m "feat: $br"
  git -C "$d" checkout -q batch
  git -C "$d" merge -q --no-ff -m "verify: #$pr $br を確認バッチ t1 に入れる" "$br"
}

# $1=相手 → --scopes のその相手の行の「ID 全文」だけ
ids_of() { printf '%s\n' "$SC" | awk -F'\t' -v t="$1" '$1==t{print $2}' | paste -sd' ' -; }
texts_of() { printf '%s\n' "$SC" | awk -F'\t' -v t="$1" '$1==t{print $4}' | paste -sd'|' -; }

test_scopes() {
  local t="$1" d
  local self="$SELF"

  # Scenario: 画面のファイルだけを変えた Story は、画面の相手の範囲に入る
  d="$t/a"; mk_tree "$d"
  mk_merge "$d" feat/st12-day-view 11 web/src/DayView.tsx
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "画面の範囲" "ST12 1 日の画面: 本人として、1 日の動きを 1 枚で見たい。なぜなら、続かないから。" "$(texts_of web)"
  check "PC と携帯は空" "|" "$(texts_of pc)|$(texts_of android)"
  check "head は PR のいちばん新しいコミット" "$(git -C "$d" rev-parse feat/st12-day-view)" "$(printf '%s\n' "$SC" | awk -F'\t' '$1=="web"{print $3}')"

  # Scenario: 画面の入口と公開のファイルを変えたものも、画面の相手の範囲に入る
  d="$t/b"; mk_tree "$d"
  mk_merge "$d" feat/ch34-a 12 web/index.html
  mk_merge "$d" feat/ch35-b 13 web/public/icon.svg
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "画面は CH34・CH35" "CH34 CH35" "$(ids_of web)"
  check "PC は空" "" "$(ids_of pc)"

  # Scenario: サーバか PC のアプリか配る形の組み立てを変えたものは、PC の相手の範囲に入る
  d="$t/c"; mk_tree "$d"
  mk_merge "$d" feat/ch30-x 14 crates/updater/src/lib.rs
  mk_merge "$d" feat/st40-y 15 migrations/202611200000_x.sql
  mk_merge "$d" feat/ch32-v 16 tools/release/build.sh
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "PC は CH30・ST40・CH32" "CH30 ST40 CH32" "$(ids_of pc)"
  check "画面と携帯は空" "|" "$(ids_of web)|$(ids_of android)"

  # Scenario: 携帯の収集アプリを変えたものは、携帯の相手の範囲に入る
  d="$t/d"; mk_tree "$d"
  mk_merge "$d" feat/st41-p 17 collector-android/app/src/main/kotlin/dev/ashiato/collector/A.kt
  mk_merge "$d" feat/ch36-q 18 collector-android/app/build.gradle.kts
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "携帯は ST41・CH36" "ST41 CH36" "$(ids_of android)"
  check "画面と PC は空" "|" "$(ids_of web)|$(ids_of pc)"

  # Scenario: 両方を変えたものは、両方の範囲に入る
  d="$t/e"; mk_tree "$d"
  mk_merge "$d" feat/st20-z 19 web/src/App.tsx crates/server/src/lib.rs
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "画面と PC の両方に ST20" "ST20|ST20" "$(ids_of web)|$(ids_of pc)"

  # Scenario: 文書や道具だけ・試験だけを変えたものは、どの範囲にも入らない
  d="$t/f"; mk_tree "$d"
  mk_merge "$d" feat/ch40-a 20 docs/testing.md tools/verify-prep.sh
  mk_merge "$d" feat/ch41-b 21 web/e2e/a.spec.ts web/src/__tests__/a.test.ts
  mk_merge "$d" feat/ch42-c 22 crates/server/src/stay_tests.rs crates/collector-windows/tests/runtime_windows.rs
  mk_merge "$d" feat/ch43-d 23 collector-android/app/src/test/kotlin/A.kt collector-android/app/src/androidTest/kotlin/B.kt
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "どの範囲も空" "" "$SC"

  # Scenario: 価値の節の注記と引用は飛ばし、無ければ表題だけを範囲に書く
  d="$t/g"; mk_tree "$d"
  mk_merge "$d" feat/ch31-w 24 web/src/App.tsx
  mk_merge "$d" feat/ch33-u 25 web/src/B.tsx
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "注記・引用を飛ばす" "CH31 並びを直す|CH33 並び: 本人として、並びを読みたい。" "$(texts_of web)"

  # 試験: 非 UTF-8 の文書でも範囲を出し、ID は feat/ の 2 桁だけを数える（review/code.md R37 の 1・2）
  d="$t/h2"; mk_tree "$d"
  printf -- '---\nid: CH37\ntitle: \xff\xfe壊れた題\n---\n' >"$d/docs/changes/CH37.md"
  mk_merge "$d" feat/ch37-bad 26 web/src/C.tsx
  mk_merge "$d" fix/st12-q 27 web/src/D.tsx
  mk_merge "$d" feat/st123-r 28 web/src/E.tsx
  SC="$(cd "$d" && "$self" --scopes t1 2>/dev/null)" || SC="rc≠0"
  check "非 UTF-8 の文書の CH37 だけが画面の範囲に入る（fix/st12-・st123- は数えない）" "CH37" "$(ids_of web)"

  # Scenario: 同じ木から 2 度求めると、同じ範囲になる
  d="$t/e"
  check "2 度とも同じ" "$(cd "$d" && "$self" --scopes t1 | sha256sum)" "$(cd "$d" && "$self" --scopes t1 | sha256sum)"
  d="$t/g"
  check "2 度とも同じ（文書つき）" "$(cd "$d" && "$self" --scopes t1 | sha256sum)" "$(cd "$d" && "$self" --scopes t1 | sha256sum)"

  # 別の回の merge は入れない
  d="$t/h"; mk_tree "$d"
  git -C "$d" checkout -q -b feat/st12-x origin/main; echo a >"$d/web.txt"; mkdir -p "$d/web/src"; echo a >"$d/web/src/X.tsx"
  git -C "$d" add -A; git -C "$d" commit -q -m x; git -C "$d" checkout -q batch
  git -C "$d" merge -q --no-ff -m "verify: #9 feat/st12-x を確認バッチ t0 に入れる" feat/st12-x
  check "別の tag は入れない" "" "$(cd "$d" && "$self" --scopes t1)"

  # origin/main が無い木・git の木でない所では、空を出さず rc≠0 で止まる
  d="$t/i"; mkdir -p "$d"; git init -q -b main "$d"
  local rc=0
  (cd "$d" && "$self" --scopes t1 >/dev/null 2>&1) || rc=$?
  check "origin/main が無ければ rc≠0" "1" "$rc"
  rc=0
  (cd "$t" && GIT_DIR="$t/no-such-git-dir" "$self" --scopes t1 >/dev/null 2>&1) || rc=$?
  check "git の木でなければ rc≠0" "1" "$rc"

}

# ---- 席を呼ぶ部分の自己試験（偽の台本・偽の命令。本物の Sandbox・エミュレータ・docker・claude を使わない） ----

# $1=置き場 → 偽の命令を置く。偽の台本は受けた引数と環境を記録し、答えは環境変数のつまみで決める
mk_fakes() {
  local fk="$1"
  mkdir -p "$fk/bin"
  cat >"$fk/tsukau.py" <<'PYF'
#!/usr/bin/env python3
import json, os, shutil, signal, sys, time

a = sys.argv[1:]


def opt(n):
    return a[a.index(n) + 1] if n in a else None


repo, target, label = opt("--repo"), opt("--target"), opt("--label") or "x"
env = os.environ.get
rec = {"argv": a, "path": env("PATH"), "which_adb": shutil.which("adb"), "which_emulator": shutil.which("emulator"),
       "has_harness2": os.path.exists(os.path.join(repo, ".harness2")),
       "has_env": os.path.exists(os.path.join(repo, ".env")),
       "server_bin": env("ASHIATO_TSUKAU_SERVER_BIN"), "web_dist": env("ASHIATO_TSUKAU_WEB_DIST"),
       "pc_zips": env("ASHIATO_TSUKAU_PC_ZIPS")}
with open(env("FAKE_LOG"), "a") as f:
    f.write(json.dumps(rec, ensure_ascii=False) + "\n")
for k in ("FAKE_LEAVE_DOCKER", "FAKE_LEAVE_PS", "FAKE_LEAVE_BOX", "FAKE_LEAVE_OTHER"):
    if env(k):
        open(env(k), "w").close()
if env("FAKE_SCRIBBLE"):
    open(os.path.join(repo, "scribble.txt"), "w").write("x")
mode = env("FAKE_MODE", "")
if mode == "silent":
    sys.exit(2)
titles = json.loads(env("FAKE_TITLES", "[]"))
run = os.path.join(env("FAKE_OUT_ROOT"), "%s-%s" % (label, target))
os.makedirs(run, exist_ok=True)
cands = [{"id": "C%d" % (i + 1), "title": t, "evidence": env("FAKE_EVIDENCE", "")} for i, t in enumerate(titles)]
with open(os.path.join(run, "candidates.jsonl"), "w") as f:
    for c in cands:
        f.write(json.dumps(c, ensure_ascii=False) + "\n")
json.dump({"v": 1, "candidates": cands}, open(os.path.join(run, "result.json"), "w"), ensure_ascii=False)


def emit(stop, cleanup):
    print("使ってみた結果: " + run + "/RESULT.md")
    print(json.dumps({"v": 1, "stop": stop, "count": len(titles), "titles": titles, "run": run, "cleanup": cleanup},
                     ensure_ascii=False))
    sys.stdout.flush()


stop = env("FAKE_STOP", "done")
cleanup = env("FAKE_CLEANUP", "済み")
if mode == "garbage":
    print("使ってみた結果: " + run + "/RESULT.md")
    print("これは JSON でない")
    sys.exit(3)
if mode in ("term_exit", "term_done"):
    def on_term(_s, _f):
        open(env("FAKE_TERM_MARK"), "w").close()
        time.sleep(1)
        emit("interrupted" if mode == "term_exit" else "done", cleanup)
        os._exit(3 if mode == "term_exit" else 0)
    signal.signal(signal.SIGTERM, on_term)
    while True:
        time.sleep(0.1)
if mode == "hang":
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    while True:
        time.sleep(0.1)
emit(stop, cleanup)
sys.exit(int(env("FAKE_RC")) if env("FAKE_RC", "") else (0 if stop in ("done", "time", "tokens") else 3))
PYF
  cat >"$fk/init.py" <<'PYF'
#!/usr/bin/env python3
import os, sys
# 受けた引数を記録する（review/code.md R37 の 6）
if os.environ.get("FAKE_OUT_ROOT"):
    with open(os.environ["FAKE_OUT_ROOT"] + ".init-args", "a", encoding="utf-8") as f:
        f.write("\t".join(sys.argv[1:]) + "\n")
rc = int(os.environ.get("FAKE_INIT_RC", "0"))
if rc == 0:
    os.makedirs(os.path.join(sys.argv[2], ".harness2"), exist_ok=True)
sys.exit(rc)
PYF
  cat >"$fk/build-pc.sh" <<'SHF'
#!/usr/bin/env bash
# 受けた引数を記録する（review/code.md R37 の 6）
if [[ -n "${FAKE_OUT_ROOT:-}" ]]; then (IFS=$'\t'; printf '%s\n' "$*") >>"$FAKE_OUT_ROOT.build-args"; fi
[[ "${FAKE_BUILD_RC:-0}" == 0 ]] || exit 1
mkdir -p "$1"; : >"$1/ashiato-server-x-windows-x86_64.zip"; : >"$1/ashiato-collector-windows-x.zip"
SHF
  cat >"$fk/docker" <<'SHF'
#!/usr/bin/env bash
if [[ -n "${FAKE_LEAVE_DOCKER:-}" && -e "$FAKE_LEAVE_DOCKER" ]]; then echo ashiato-tsukau-x; fi
SHF
  cat >"$fk/ps" <<'SHF'
#!/usr/bin/env bash
echo "  PID COMMAND"
if [[ -n "${FAKE_LEAVE_PS:-}" && -e "$FAKE_LEAVE_PS" ]]; then echo "4242 /x/qemu-system-x86_64 -avd ashiato-tsukau-api35 -port 5580 -no-window"; fi
if [[ -n "${FAKE_LEAVE_BOX:-}" && -e "$FAKE_LEAVE_BOX" ]]; then echo "4244 ashiato-tsukau-box infinity"; fi
# 打ち切りの後にだけ現れる、こちらが立てていないもの（印の無い sleep infinity・ほかの AVD）。数えないことを見る（review/code.md R88）
if [[ -n "${FAKE_LEAVE_OTHER:-}" && -e "$FAKE_LEAVE_OTHER" ]]; then echo "4246 sleep infinity"; echo "4247 /x/qemu-system-x86_64 -avd ashiato-api35 -port 5556"; fi
echo "4245 sleep infinity"
echo "4243 /x/qemu-system-x86_64 -avd ashiato-api35 -port 5554"
SHF
  cat >"$fk/wsb" <<'SHF'
#!/usr/bin/env bash
if [[ -n "${FAKE_WSB_CWD_LOG:-}" ]]; then pwd -P >>"$FAKE_WSB_CWD_LOG"; fi
exit 0
SHF
  cat >"$fk/bin/gh" <<'SHF'
#!/usr/bin/env bash
echo "$*" >>"${FAKE_GH_LOG:-/dev/null}"
SHF
  chmod +x "$fk/tsukau.py" "$fk/init.py" "$fk/build-pc.sh" "$fk/docker" "$fk/ps" "$fk/wsb" "$fk/bin/gh"
}

# 偽の Android SDK（偽の adb・emulator・avdmanager）。$1=置き場
mk_sdk() {
  local sdk="$1" f
  mkdir -p "$sdk/platform-tools" "$sdk/emulator" "$sdk/cmdline-tools/latest/bin"
  for f in platform-tools/adb emulator/emulator cmdline-tools/latest/bin/avdmanager; do
    printf '#!/usr/bin/env bash\nexit 0\n' >"$sdk/$f"; chmod +x "$sdk/$f"
  done
}

reset_case() { # 偽の台本のつまみを初期値に戻し、この場面の置き場を新しくする
  unset FAKE_STOP FAKE_MODE FAKE_RC FAKE_CLEANUP FAKE_TITLES FAKE_EVIDENCE FAKE_SCRIBBLE FAKE_INIT_RC FAKE_BUILD_RC \
    FAKE_LEAVE_DOCKER FAKE_LEAVE_PS FAKE_LEAVE_BOX FAKE_LEAVE_OTHER FAKE_TERM_MARK FAKE_WSB_CWD_LOG VB_PATH VB_ANDROID_HOME VB_SDK_ROOT VB_RECHECK VB_TERM VB_KILL VB_WIN_CWD
  CASE_N=$((CASE_N + 1))
  OUTR="$T/home/someone/.local/state/ashiato2/tsukau-$CASE_N"
  FAKE_LOG="$T/calls-$CASE_N.jsonl"
  FAKE_GH_LOG="$T/gh-$CASE_N.log"
  mkdir -p "$OUTR"
  export FAKE_LOG FAKE_GH_LOG
}

# $1=木 $2=tag → VB_OUT・VB_RC・VB_ERR。偽の置き場と試験の口だけを渡して本番の台本を走らせる
vb() {
  local d="$1" tag="$2"
  local -a e=(env -u ANDROID_HOME -u ANDROID_SDK_ROOT -u TSUKAU_RECHECK
    "PATH=${VB_PATH:-$FAKEBIN:/usr/bin:/bin}" "TMPDIR=$T/tmp"
    "TSUKAU_TEST_TSUKAU_PY=$FK/tsukau.py" "TSUKAU_TEST_INIT_PY=$FK/init.py" "TSUKAU_TEST_BUILD_PC=$FK/build-pc.sh"
    "TSUKAU_TEST_WSB=$FK/wsb" "TSUKAU_TEST_DOCKER=$FK/docker" "TSUKAU_TEST_PS=$FK/ps"
    "TSUKAU_TEST_OUT_ROOT=$OUTR" "FAKE_OUT_ROOT=$OUTR" "FAKE_WSB_CWD_LOG=${FAKE_WSB_CWD_LOG:-}"
    "TSUKAU_TEST_TERM_S=${VB_TERM:-30}" "TSUKAU_TEST_KILL_S=${VB_KILL:-5}")
  [[ -n "${VB_WIN_CWD:-}" ]] && e+=("TSUKAU_TEST_WIN_CWD=$VB_WIN_CWD")
  [[ -n "${VB_ANDROID_HOME:-}" ]] && e+=("ANDROID_HOME=$VB_ANDROID_HOME")
  [[ -n "${VB_SDK_ROOT:-}" ]] && e+=("ANDROID_SDK_ROOT=$VB_SDK_ROOT")
  [[ -n "${VB_RECHECK:-}" ]] && e+=("TSUKAU_RECHECK=$VB_RECHECK")
  VB_RC=0
  VB_OUT="$(cd "$d" && "${e[@]}" "$SELF" "$tag" 2>"$T/vb.err")" || VB_RC=$?
  VB_ERR="$(cat "$T/vb.err")"
}

# JSON の読み（試験用。式の中の d は JSON、L は JSONL の行の配列）
jv() { python3 -I -c 'import json,sys
d=json.load(open(sys.argv[1]))
v=eval(sys.argv[2])
print(v if isinstance(v,str) else json.dumps(v,ensure_ascii=False))' "$1" "$2" 2>/dev/null; }
jl() { python3 -I -c 'import json,sys
L=[json.loads(x) for x in open(sys.argv[1]) if x.strip()]
v=eval(sys.argv[2])
print(v if isinstance(v,str) else json.dumps(v,ensure_ascii=False))' "$1" "$2" 2>/dev/null; }
ncalls() { if [[ -f "$FAKE_LOG" ]]; then jl "$FAKE_LOG" 'len(L)'; else echo 0; fi; }
jarg() { jl "$FAKE_LOG" "L[$1]['argv'][L[$1]['argv'].index('$2')+1]"; }   # $1=何回目 $2=引数の名前
para() { printf '%s\n' "$VB_OUT" | grep -E "^$1: " | head -1 || true; }   # $1=画面|PC|携帯
tj() { jv "$1/dist/verify-$2/tsukau.json" "$3"; }                           # $1=木 $2=tag $3=式

# 「書く」Scenario が共通で見ること: 段落に手元のパスと片付けのログの名前が出ない
no_leak() { # $1=名前
  local w ok=1
  for w in /home/ RESULT.md .local/state logs/env-down.log 'down rc='; do
    if grep -qF -- "$w" <<<"$VB_OUT"; then ok=0; echo "  段落に出てはいけない「$w」が出た"; fi
  done
  check "$1: 段落に手元のパスと片付けのログの名前が無い" "1" "$ok"
}

mk_branch() { # $1=木 $2=枝 $3..=変えるファイル（origin/main から切って commit し、元の枝へ戻る）
  local d="$1" br="$2" f cur
  shift 2
  cur="$(git -C "$d" rev-parse --abbrev-ref HEAD)"
  git -C "$d" checkout -q -b "$br" origin/main
  for f in "$@"; do mkdir -p "$d/$(dirname "$f")"; echo "$br" >>"$d/$f"; done
  git -C "$d" add -A
  git -C "$d" commit -q -m "feat: $br"
  git -C "$d" checkout -q "$cur"
}
mk_bat() { # $1=木 $2=tag $3..="<枝>:<PR>" → origin/main から切った確認バッチの枝へ merge して、その枝にいる
  local d="$1" tag="$2" x
  shift 2
  git -C "$d" checkout -q -b "batch-$tag" origin/main
  for x in "$@"; do
    git -C "$d" merge -q --no-ff -m "verify: #${x##*:} ${x%%:*} を確認バッチ $tag に入れる" "${x%%:*}"
  done
}
# 1 つの場面の木: $1=木 $2=tag $3..="<枝>:<PR>:<ファイル>"
mk_case() {
  local d="$1" tag="$2" x br pr f
  shift 2
  mk_tree "$d"
  local -a merges=()
  for x in "$@"; do
    br="${x%%:*}"; x="${x#*:}"; pr="${x%%:*}"; f="${x#*:}"
    mk_branch "$d" "$br" "$f"
    merges+=("$br:$pr")
  done
  mk_bat "$d" "$tag" "${merges[@]}"
}

test_seat() {
  local d w before after repo pair stop text prev rk run1 run30 n30
  FAKEBIN="$T/fake/bin"; FK="$T/fake"
  mk_fakes "$FK"
  mkdir -p "$T/tmp"
  CASE_N=0
  if [[ -n "$(PATH=/usr/bin:/bin; hash -r; command -v adb; command -v emulator)" ]]; then
    echo "NG: この PC の /usr/bin か /bin に adb か emulator がある（席の PATH から外せない。自己試験は /usr/bin:/bin だけの PATH を前提にする）"
    T_FAIL=1
  fi
  local WEB="feat/st12-w:11:web/src/A.tsx" PC="feat/st13-p:12:crates/server/src/a.rs" AND="feat/st14-a:13:collector-android/app/A.kt"

  # Scenario: 範囲のある相手だけを、決まった時間と token で呼ぶ
  reset_case; d="$T/s1"; mk_case "$d" t1 "$WEB"
  vb "$d" t1
  check "rc=0" "0" "$VB_RC"
  check "席の台本は 1 回" "1" "$(ncalls)"
  check "引数 --target・--minutes・--tokens・--label" "web 10 200000 verify-t1" \
    "$(jarg 0 --target) $(jarg 0 --minutes) $(jarg 0 --tokens) $(jarg 0 --label)"
  check "PC の呼び出しは無い" "0" "$(jl "$FAKE_LOG" 'sum(1 for x in L if "pc" in x["argv"])')"
  no_leak "範囲のある相手だけ"

  # Scenario: 席を呼ぶ作業ツリーは確認バッチの作業ツリーと別で、harness2 が繋がり、.env が無い
  reset_case; d="$T/s2"; mk_case "$d" t1 "$WEB"
  echo 'SECRET=abcdefgh' >"$d/.env"
  vb "$d" t1
  w="$(cd "$d" && pwd)"
  check "--repo は確認バッチの作業ツリーと違う" "1" "$([[ -n "$(jarg 0 --repo)" && "$(jarg 0 --repo)" != "$w" ]] && echo 1 || echo 0)"
  check ".harness2 があり .env は無い" "True False" "$(jl "$FAKE_LOG" 'str(L[0]["has_harness2"])+" "+str(L[0]["has_env"])')"
  check "init.py は --worktree <席の作業ツリー> の 2 つで呼ばれる" "--worktree"$'\t'"$(jarg 0 --repo)" "$(cat "$OUTR.init-args" 2>/dev/null)"

  # Scenario: 席が作業ツリーを書き換えても、確認バッチの作業ツリーは変わらず、使い捨ての作業ツリーは消える
  reset_case; d="$T/s3"; mk_case "$d" t1 "$WEB"
  before="$(git -C "$d" status --porcelain)"
  export FAKE_SCRIBBLE=1
  vb "$d" t1
  after="$(git -C "$d" status --porcelain)"
  repo="$(jarg 0 --repo)"
  check "確認バッチの作業ツリーは変わらない" "$before" "$after"
  check "使い捨ての作業ツリーは消えた" "0" "$([[ -e "$repo" ]] && echo 1 || echo 0)"
  check "git worktree list に無い" "0" "$(git -C "$d" worktree list | grep -cF -- "$repo" || true)"

  # Scenario: 席を呼ぶ PATH には Android の道具の置き場が無く、adb が名前で見つからない
  reset_case; d="$T/s4"; mk_case "$d" t1 "$WEB" "$PC" "$AND"
  mk_sdk "$T/sdk4"
  export VB_ANDROID_HOME="$T/sdk4"
  VB_PATH="$T/sdk4/platform-tools:$T/sdk4/emulator:$T/sdk4/cmdline-tools/latest/bin:$FAKEBIN:/usr/bin:/bin"
  vb "$d" t1
  check "3 回呼ばれた" "3" "$(ncalls)"
  check "どの回も PATH は ほかの置き場が同じ順で残る" "[\"$FAKEBIN:/usr/bin:/bin\"]" "$(jl "$FAKE_LOG" 'sorted(set(x["path"] for x in L))')"
  check "adb と emulator は名前で見つからない" "[\"None/None\"]" "$(jl "$FAKE_LOG" 'sorted(set(str(x["which_adb"])+"/"+str(x["which_emulator"]) for x in L))')"

  # Scenario: Android の道具の置き場の外にも adb があれば、どの相手の席も呼ばない
  reset_case; d="$T/s5"; mk_case "$d" t1 "$WEB" "$AND"
  mk_sdk "$T/sdk5"; mkdir -p "$T/out5"; printf '#!/usr/bin/env bash\nexit 0\n' >"$T/out5/adb"; chmod +x "$T/out5/adb"
  export VB_ANDROID_HOME="$T/sdk5"
  VB_PATH="$T/sdk5/platform-tools:$T/out5:$FAKEBIN:/usr/bin:/bin"
  vb "$d" t1
  check "rc=0" "0" "$VB_RC"
  check "席の台本は呼ばれない" "0" "$(ncalls)"
  check "画面は席を呼べなかった" "画面: 席を呼べなかった" "$(para 画面)"
  check "携帯は席を呼べなかった" "携帯: 席を呼べなかった" "$(para 携帯)"
  check "目録の web と android は not_run" "not_run not_run" "$(tj "$d" t1 'd["targets"][0]["state"]+" "+d["targets"][2]["state"]')"
  check "tsukau.log に理由がある" "1" "$(grep -c '席の PATH から adb を外せない' "$d/dist/verify-t1/tsukau.log")"
  check "段落と目録に理由は無い" "0" "$(printf '%s\n' "$VB_OUT" | cat - "$d/dist/verify-t1/tsukau.json" | grep -c '席の PATH から adb を外せない' || true)"
  no_leak "外にも adb"

  # Scenario: Android の道具の置き場の外に emulator だけがあっても、どの相手の席も呼ばない
  reset_case; d="$T/s6"; mk_case "$d" t1 "$WEB"
  mk_sdk "$T/sdk6"; mkdir -p "$T/out6"; printf '#!/usr/bin/env bash\nexit 0\n' >"$T/out6/emulator"; chmod +x "$T/out6/emulator"
  export VB_ANDROID_HOME="$T/sdk6"
  VB_PATH="$T/sdk6/platform-tools:$T/sdk6/emulator:$T/out6:$FAKEBIN:/usr/bin:/bin"
  vb "$d" t1
  check "rc=0 で席の台本は呼ばれない" "0 0" "$VB_RC $(ncalls)"
  check "画面は席を呼べなかった" "画面: 席を呼べなかった" "$(para 画面)"

  # Scenario: ANDROID_SDK_ROOT だけが指す置き場の道具も、席の PATH から外す
  reset_case; d="$T/s7"; mk_case "$d" t1 "$WEB"
  mk_sdk "$T/sdk7a"; mk_sdk "$T/sdk7b"
  export VB_ANDROID_HOME="$T/sdk7a" VB_SDK_ROOT="$T/sdk7b"
  VB_PATH="$T/sdk7b/platform-tools:$FAKEBIN:/usr/bin:/bin"
  vb "$d" t1
  check "席の台本は 1 回" "1" "$(ncalls)"
  check "PATH から ANDROID_SDK_ROOT の下は外れ、adb は見つからない" "$FAKEBIN:/usr/bin:/bin None" \
    "$(jl "$FAKE_LOG" 'L[0]["path"]+" "+str(L[0]["which_adb"])')"

  # Scenario: Android の SDK が無い環境では、席の PATH を変えずに画面の席を呼ぶ
  reset_case; d="$T/s8"; mk_case "$d" t1 "$WEB"
  vb "$d" t1
  check "席の台本は 1 回で PATH は準備の環境のまま" "1 $FAKEBIN:/usr/bin:/bin" "$(ncalls) $(jl "$FAKE_LOG" 'L[0]["path"]')"

  # Scenario: 画面の相手には、準備が組んだ置き場を絶対パスで渡す
  reset_case; d="$T/s9"; mk_case "$d" t1 "$WEB"
  vb "$d" t1
  w="$(cd "$d" && pwd)"
  check "サーバと画面の置き場" "$w/dist/verify-t1/ashiato-server $w/dist/verify-t1/web" "$(jl "$FAKE_LOG" 'L[0]["server_bin"]+" "+L[0]["web_dist"]')"

  # Scenario: 携帯の相手にも、準備が組んだサーバと画面の置き場を絶対パスで渡す
  reset_case; d="$T/s10"; mk_case "$d" t1 "$AND"
  vb "$d" t1
  w="$(cd "$d" && pwd)"
  check "携帯で 1 回だけ" "1 android" "$(ncalls) $(jarg 0 --target)"
  check "サーバと画面の置き場" "$w/dist/verify-t1/ashiato-server $w/dist/verify-t1/web" "$(jl "$FAKE_LOG" 'L[0]["server_bin"]+" "+L[0]["web_dist"]')"

  # Scenario: PC の相手には、組んだ配る zip の置き場を絶対パスで渡す
  reset_case; d="$T/s11"; mk_case "$d" t1 "$PC"
  vb "$d" t1
  w="$(cd "$d" && pwd)"
  check "PC の zip の置き場" "pc $w/dist/verify-t1/tsukau-pc" "$(jarg 0 --target) $(jl "$FAKE_LOG" 'L[0]["pc_zips"]')"
  check "build-pc.sh は置き場 1 つで 1 回呼ばれる" "$w/dist/verify-t1/tsukau-pc" "$(cat "$OUTR.build-args" 2>/dev/null)"

  # Scenario: harness2 を繋げなければ、席を呼ばずに「席を呼べなかった」と書く
  reset_case; d="$T/s12"; mk_case "$d" t1 "$WEB"
  export FAKE_INIT_RC=1
  vb "$d" t1
  check "席の台本は呼ばれない" "0" "$(ncalls)"
  check "画面の段落" "画面: 席を呼べなかった" "$(para 画面)"
  check "目録の web は not_run" "not_run" "$(tj "$d" t1 'd["targets"][0]["state"]')"
  check "作業ツリーは残らない" "1" "$(git -C "$d" worktree list | wc -l)"
  no_leak "harness2 を繋げない"

  # Scenario: 配る zip を組めなければ、PC の席は呼ばず、画面の席は呼ぶ
  reset_case; d="$T/s13"; mk_case "$d" t1 "$WEB" "$PC"
  export FAKE_BUILD_RC=1
  vb "$d" t1
  check "席は web で 1 回だけ" "1 web" "$(ncalls) $(jarg 0 --target)"
  check "PC の段落" "PC: 配る zip を組めず、回さなかった" "$(para PC)"

  # Scenario: 時間の上限で打ち切り、片付けの間は待つ
  reset_case; d="$T/s14"; mk_case "$d" t1 "$WEB"
  export FAKE_MODE=term_exit FAKE_TERM_MARK="$T/term14"
  VB_TERM=2; VB_KILL=10
  vb "$d" t1
  check "rc=0" "0" "$VB_RC"
  check "偽の席の台本は SIGTERM を受けて最後の行を出してから終わった" "1" "$([[ -e "$T/term14" ]] && echo 1 || echo 0)"
  check "画面の段落" "画面: 時間の上限で打ち切った" "$(para 画面)"
  no_leak "時間の上限"

  # Scenario: 打ち切った後に立てたものが残っていれば、片付けに残りがあると書く
  reset_case; d="$T/s15"; mk_case "$d" t1 "$WEB"
  export FAKE_MODE=hang FAKE_LEAVE_DOCKER="$T/mark15"
  VB_TERM=1; VB_KILL=1
  vb "$d" t1
  check "画面の段落" "画面: 時間の上限で打ち切った。片付けに残りがある" "$(para 画面)"
  no_leak "docker の残り"

  # Scenario: 打ち切った後に専用の AVD のエミュレータが残っていれば、片付けに残りがあると書く
  reset_case; d="$T/s16"; mk_case "$d" t1 "$AND"
  export FAKE_MODE=hang FAKE_LEAVE_PS="$T/mark16"
  VB_TERM=1; VB_KILL=1
  vb "$d" t1
  check "携帯の段落" "携帯: 時間の上限で打ち切った。片付けに残りがある" "$(para 携帯)"
  # 打ち切りの後にだけ現れる、印の無い sleep infinity とほかの AVD のエミュレータは数えない（review/code.md R88）
  reset_case; d="$T/s16b"; mk_case "$d" t1 "$AND"
  export FAKE_MODE=hang FAKE_LEAVE_OTHER="$T/mark16b"
  VB_TERM=1; VB_KILL=1
  vb "$d" t1
  check "ほかの AVD のエミュレータと印の無い sleep infinity は残りに数えない" "携帯: 時間の上限で打ち切った" "$(para 携帯)"
  # 試験: 席が KILL で終わり、エミュレータは無く携帯の網を持たない箱だけが残っても、片付けに残りがあると書く（review/code.md R85）。
  # 印の無い sleep infinity を数えないことは s16b が見る
  reset_case; d="$T/s16c"; mk_case "$d" t1 "$AND"
  export FAKE_MODE=hang FAKE_LEAVE_BOX="$T/mark16c"
  VB_TERM=1; VB_KILL=1
  vb "$d" t1
  check "携帯の箱だけが残った段落" "携帯: 時間の上限で打ち切った。片付けに残りがある" "$(para 携帯)"

  # Scenario: 打ち切りの秒数は、立てる上限・席の時間・片付けの和で決まる
  check "--print-limits" "term_s=1860 kill_s=360 build_s=2400 total_s=9360 prep_s=9960" "$("$SELF" --print-limits | paste -sd' ')"

  # Scenario: 打ち切った後でも、最後の行が読めて席が終えていれば結果を写す
  reset_case; d="$T/s18"; mk_case "$d" t1 "$WEB"
  export FAKE_MODE=term_done FAKE_TERM_MARK="$T/term18" FAKE_TITLES='["並びがおかしい"]'
  VB_TERM=2; VB_KILL=10
  vb "$d" t1
  check "画面の段落" "1" "$(para 画面 | grep -c '^画面: 席が自分で終えた。違和感の候補 1 件' || true)"
  check "目録の web は ran" "ran" "$(tj "$d" t1 'd["targets"][0]["state"]')"

  # Scenario: 目録は相手ごとの状態と範囲と実行のフォルダを持つ
  reset_case; d="$T/s19"; mk_case "$d" t1 "feat/st12-day-view:11:web/src/DayView.tsx"
  vb "$d" t1
  check "targets の順" "web pc android" "$(tj "$d" t1 '" ".join(x["target"] for x in d["targets"])')"
  check "web は ran・ST12・run・earlier 空" "ran ST12 $OUTR/verify-t1-web []" \
    "$(tj "$d" t1 'd["targets"][0]["state"]+" "+d["targets"][0]["scope"][0]["id"]+" "+d["targets"][0]["run"]+" "+json.dumps(d["targets"][0]["earlier"])')"
  check "pc と android は skipped で run は null" "skipped skipped None None" \
    "$(tj "$d" t1 'd["targets"][1]["state"]+" "+d["targets"][2]["state"]+" "+str(d["targets"][1]["run"])+" "+str(d["targets"][2]["run"])')"

  # Scenario: 目録は git が無視する場所にあり、候補の本文を持たない
  reset_case; d="$T/s20"; mk_case "$d" t1 "$WEB"
  export FAKE_TITLES='["並びがおかしい"]' FAKE_EVIDENCE='画面の写し a.png'
  vb "$d" t1
  check "git が無視する" "0" "$(git -C "$d" check-ignore -q dist/verify-t1/tsukau.json && echo 0 || echo 1)"
  check "目録に根拠は無い" "0" "$(grep -c '画面の写し a.png' "$d/dist/verify-t1/tsukau.json" || true)"
  check "段落にも根拠は無い" "0" "$(printf '%s\n' "$VB_OUT" | grep -c '画面の写し a.png' || true)"

  # Scenario: 席を呼ぶ台本は、作業ツリーを直さず issue も作らない
  reset_case; d="$T/s21"; mk_case "$d" t1 "$WEB"
  export FAKE_TITLES='["並びがおかしい"]'
  before="$(git -C "$d" status --porcelain; git -C "$d" rev-parse HEAD)"
  vb "$d" t1
  after="$(git -C "$d" status --porcelain; git -C "$d" rev-parse HEAD)"
  check "偽の gh は呼ばれない" "0" "$([[ -s "$FAKE_GH_LOG" ]] && echo 1 || echo 0)"
  check "作業ツリーと HEAD は変わらない" "$before" "$after"

  # Scenario: 席が終えた相手は、件数と番号つきの題を手順書に載せる
  reset_case; d="$T/s22"; mk_case "$d" t1 "$WEB"
  export FAKE_TITLES='["更新の確認が赤いまま","設定の言葉が分からない"]'
  vb "$d" t1
  check "頭の段落" "使ってみる席（AI が利用者として使ってみた結果。人間の確認ではない）" "$(printf '%s\n' "$VB_OUT" | head -1)"
  check "段落は空行で分かれる" "3" "$(printf '%s\n' "$VB_OUT" | grep -c '^$' || true)"
  check "画面の段落の件数と番号つきの題" "画面: 席が自分で終えた。違和感の候補 2 件（C1 更新の確認が赤いまま／C2 設定の言葉が分からない）。候補の本文は手元の目録から確認し、直す・本人に聞く・違和感の issue にする" "$(para 画面)"

  # Scenario: 席が終えた相手の段落に、手元のパスは出ない
  no_leak "席が終えた相手"

  # Scenario: 止まり方ごとに決まった文言だけを書く
  for pair in 'time:時間を使い切った' 'tokens:token を使い切った' 'crashed:席が途中で落ちた' 'env_failed:相手を立てられなかった' 'interrupted:中断した'; do
    stop="${pair%%:*}"; text="${pair#*:}"
    reset_case; d="$T/s23-$stop"; mk_case "$d" t1 "$WEB"
    export FAKE_STOP="$stop" FAKE_CLEANUP='残りあり（down rc=1。logs/env-down.log）'
    vb "$d" t1
    if [[ "$stop" == time || "$stop" == tokens ]]; then
      check "$stop の文言と残り" "画面: $text。違和感の候補 0 件。片付けに残りがある" "$(para 画面)"
    else
      check "$stop の文言と残り" "画面: $text。片付けに残りがある" "$(para 画面)"
    fi
    no_leak "止まり方 $stop"
  done
  reset_case; d="$T/s23-silent"; mk_case "$d" t1 "$WEB"
  export FAKE_MODE=silent
  vb "$d" t1
  check "rc=2 で何も出さない台本" "画面: 席を呼べなかった" "$(para 画面)"
  reset_case; d="$T/s23-garbage"; mk_case "$d" t1 "$WEB"
  export FAKE_MODE=garbage
  vb "$d" t1
  check "最後の行が JSON でない台本" "画面: 席を呼べなかった" "$(para 画面)"
  no_leak "最後の行が読めない"
  # 試験: 非 0（2 でない）で終わっても最後の行が読めれば、その止まり方で書く（review/code.md R37 の 8）
  reset_case; d="$T/s23-rc1"; mk_case "$d" t1 "$WEB"
  export FAKE_RC=1 FAKE_TITLES='["並びがおかしい"]'
  vb "$d" t1
  check "rc=1 で最後の行が done の台本" "画面: 席が自分で終えた。違和感の候補 1 件" "$(para 画面 | sed 's/（.*//')"
  check "rc=1 で最後の行が done の台本の目録は ran" "ran" "$(tj "$d" t1 'd["targets"][0]["state"]')"
  reset_case; d="$T/s23-noscript"; mk_case "$d" t1 "$WEB"
  VB_OUT="$(cd "$d" && env "PATH=$FAKEBIN:/usr/bin:/bin" "TMPDIR=$T/tmp" "TSUKAU_TEST_TSUKAU_PY=$T/no-such.py" "TSUKAU_TEST_INIT_PY=$FK/init.py" \
    "TSUKAU_TEST_WSB=$FK/wsb" "TSUKAU_TEST_DOCKER=$FK/docker" "TSUKAU_TEST_PS=$FK/ps" "TSUKAU_TEST_OUT_ROOT=$OUTR" "$SELF" t1 2>/dev/null)"
  check "台本が無い" "画面: 席を呼べなかった" "$(para 画面)"

  # Scenario: 携帯の段落は「携帯: 」で始まり、画面・PC・携帯の順に並ぶ
  reset_case; d="$T/s24"; mk_case "$d" t1 "$WEB" "$AND"
  vb "$d" t1
  check "頭の後に 画面・PC・携帯" "使ってみる席 画面 PC 携帯" \
    "$(printf '%s\n' "$VB_OUT" | grep -v '^$' | sed -E 's/^(使ってみる席|画面|PC|携帯).*/\1/' | paste -sd' ')"
  check "携帯の段落" "携帯: 席が自分で終えた。違和感の候補 0 件" "$(para 携帯)"

  # Scenario: 範囲が空の相手は、回さなかったと書く
  reset_case; d="$T/s25"; mk_case "$d" t1 "feat/ch40-a:11:docs/testing.md" "feat/ch41-b:12:tools/x.sh"
  vb "$d" t1
  check "席の台本は呼ばれない" "0" "$(ncalls)"
  check "3 つの回さなかった" "回さなかった（この回に画面を変えたものが無い） 回さなかった（この回に PC を変えたものが無い） 回さなかった（この回に携帯を変えたものが無い）" \
    "$(printf '%s\n' "$VB_OUT" | grep -o '回さなかった（この回に[^）]*）' | paste -sd' ')"
  no_leak "範囲が空"

  # Scenario: 席の段落の題は、公開の題の台本を通したものである
  reset_case; d="$T/s26"; mk_case "$d" t1 "$WEB"
  export FAKE_TITLES='["/home/someone/x が開けない","並びがおかしい"]'
  vb "$d" t1
  check "題は伏せたものと整えたもの" "画面: 席が自分で終えた。違和感の候補 2 件（C1 （題は手元の結果に）／C2 並びがおかしい）。候補の本文は手元の目録から確認し、直す・本人に聞く・違和感の issue にする" "$(para 画面)"
  check "出力に /home/someone は無い" "0" "$(printf '%s\n' "$VB_OUT" | grep -c '/home/someone' || true)"

  # --- 前の回で試したものを外す（design D10・D21） ---
  reset_case; d="$T/s27"; mk_case "$d" t1 "feat/st12-day-view:11:web/src/DayView.tsx"
  export FAKE_TITLES='["前の回の候補"]'
  FAKE_WSB_CWD_LOG="$T/wsb-cwd"; VB_WIN_CWD="$T/win"; mkdir -p "$VB_WIN_CWD"
  mk_branch "$d" feat/st13-b web/src/B.tsx
  vb "$d" t1
  run1="$(tj "$d" t1 'd["targets"][0]["run"]')"
  : >"$FAKE_LOG"
  mk_bat "$d" t2 feat/st12-day-view:11 feat/st13-b:12
  vb "$d" t2
  # Scenario: 前の回で試したものは外し、新しく入ったものだけを範囲にする
  check "席の台本は web で 1 回" "1 web" "$(ncalls) $(jarg 0 --target)"
  check "--scope は ST13 だけ（ST12 は無い）" "1 0" "$(jarg 0 --scope | grep -c '^ST13' || true) $(jarg 0 --scope | grep -c 'ST12' || true)"
  check "画面の段落に前の回で試した" "1" "$(para 画面 | grep -c '前の回で試した: ST12（t1、' || true)"
  check "前の回の候補の件数と伏せた題を手順書に残す" "1" "$(para 画面 | grep -c 'ST12（t1、候補 1 件（C1 （題は手元の結果に）））' || true)"
  check "Sandbox の残りを調べる wsb は Windows 側のフォルダで呼ぶ" "0" "$(grep -vcxF "$(cd "$VB_WIN_CWD" && pwd -P)" "$FAKE_WSB_CWD_LOG" || true)"
  check "目録の earlier" "ST12 t1" "$(tj "$d" t2 'd["targets"][0]["earlier"][0]["id"]+" "+d["targets"][0]["earlier"][0]["tag"]')"
  # Scenario: 目録の earlier の run は、前の回で席を呼んだ実行のフォルダである
  check "earlier の run は t1 の目録の run と同じ" "$run1" "$(tj "$d" t2 'd["targets"][0]["earlier"][0]["run"]')"
  # Scenario: 新しく入ったものが無ければ、呼ばずに回さなかったと書く
  : >"$FAKE_LOG"
  mk_bat "$d" t2n feat/st12-day-view:11
  vb "$d" t2n
  check "席の台本は呼ばれない" "0" "$(ncalls)"
  check "回さなかったで始まり、前の回で試したがある" "1 1" \
    "$(para 画面 | grep -c '^画面: 回さなかった（この回に新しく入った画面のものが無い）' || true) $(para 画面 | grep -c '前の回で試した: ST12（t1、' || true)"
  check "前の回の候補だけでも処置の案内がある" "1" "$(para 画面 | grep -c '候補の本文は手元の目録から確認し、直す・本人に聞く・違和感の issue にする' || true)"
  check "目録は skipped で earlier に t1" "skipped t1" "$(tj "$d" t2n 'd["targets"][0]["state"]+" "+d["targets"][0]["earlier"][0]["tag"]')"
  no_leak "新しく入ったものが無い"
  # Scenario: main が進んだだけでは、呼び直さない
  git -C "$d" checkout -q main; echo more >"$d/MORE"; git -C "$d" add -A; git -C "$d" commit -q -m "main advance"
  git -C "$d" update-ref refs/remotes/origin/main HEAD
  : >"$FAKE_LOG"
  mk_bat "$d" t3 feat/st12-day-view:11
  vb "$d" t3
  check "席の台本は呼ばれない" "0" "$(ncalls)"
  # Scenario: PR のコミットが変われば、新しく入ったものとして呼び直す
  git -C "$d" checkout -q feat/st12-day-view; echo more >>"$d/web/src/DayView2.tsx"; git -C "$d" add -A; git -C "$d" commit -q -m "feat: pr more"
  git -C "$d" checkout -q batch-t3
  : >"$FAKE_LOG"
  mk_bat "$d" t4 feat/st12-day-view:11
  vb "$d" t4
  check "席の台本が 1 回で --scope に ST12" "1 1" "$(ncalls) $(jarg 0 --scope | grep -c 'ST12' || true)"

  # Scenario: 前の回が落ちていたら、試していないものとして呼び直す
  reset_case; d="$T/s28"; mk_case "$d" t1 "feat/st12-day-view:11:web/src/DayView.tsx"
  export FAKE_STOP=env_failed
  vb "$d" t1
  unset FAKE_STOP
  : >"$FAKE_LOG"
  mk_bat "$d" t2 feat/st12-day-view:11
  vb "$d" t2
  check "席の台本が 1 回で --scope に ST12" "1 1" "$(ncalls) $(jarg 0 --scope | grep -c 'ST12' || true)"

  # --- 確かめ直し（design D27） ---
  reset_case; d="$T/s29"; mk_case "$d" t1 "$WEB"
  prev="$OUTR/prev-web"; mkdir -p "$prev"
  printf '{ここは壊れた行\n{"id":"C1","title":"設定の言葉が分からない"}\n{"id":"C2","title":"並びがおかしい"}\n' >"$prev/candidates.jsonl"
  printf '%s\n' '{"candidates":[{"id":"C1","title":"設定の言葉が分からない"},{"id":"C2","title":"並びがおかしい"}]}' >"$prev/result.json"
  rk="$T/recheck29.json"; printf '{"items":[{"target":"web","run":"%s","id":"C2"}]}\n' "$prev" >"$rk"
  # Scenario: 確かめ直しは、直した候補の題だけを範囲に、5 分と 10 万で呼ぶ
  export VB_RECHECK="$rk"
  vb "$d" t5
  check "席は web で 1 回" "1 web" "$(ncalls) $(jarg 0 --target)"
  check "5 分と 10 万" "5 100000" "$(jarg 0 --minutes) $(jarg 0 --tokens)"
  check "--scope は直した候補の題だけ" "直した違和感が直ったか: 並びがおかしい" "$(jarg 0 --scope)"
  # Scenario: 確かめ直しは、試した記録で外さず足しもせず、目録に直した候補を書く
  reset_case; d="$T/s30"; mk_case "$d" t1 "$WEB"
  export FAKE_TITLES='["設定の言葉が分からない","並びがおかしい"]'
  vb "$d" t1
  run30="$(tj "$d" t1 'd["targets"][0]["run"]')"
  n30="$(wc -l <"$OUTR/verify-index/tried.jsonl")"
  : >"$FAKE_LOG"
  rk="$T/recheck30.json"; printf '{"items":[{"target":"web","run":"%s","id":"C2"}]}\n' "$run30" >"$rk"
  export VB_RECHECK="$rk"
  vb "$d" t5
  check "席は 1 回だけ（試した記録で外さない）" "1" "$(ncalls)"
  check "目録の recheck" "C2" "$(tj "$d" t5 'd["targets"][0]["recheck"][0]["id"]')"
  check "段落に直した候補を確かめ直した" "1" "$(para 画面 | grep -c '直した候補を確かめ直した' || true)"
  check "試した記録の行の数は変わらない" "$n30" "$(wc -l <"$OUTR/verify-index/tried.jsonl")"
  no_leak "確かめ直し"
  # 試験: 確かめ直しで席が途中で落ちたら「確かめ直した」と書かない（review/code.md R37 の 3）
  reset_case; d="$T/s30b"; mk_case "$d" t1 "$WEB"
  prev="$OUTR/prev-web"; mkdir -p "$prev"
  printf '%s\n' '{"candidates":[{"id":"C2","title":"並びがおかしい"}]}' >"$prev/result.json"
  rk="$T/recheck30b.json"; printf '{"items":[{"target":"web","run":"%s","id":"C2"}]}\n' "$prev" >"$rk"
  export VB_RECHECK="$rk" FAKE_STOP=crashed
  vb "$d" t5
  unset FAKE_STOP
  check "落ちた確かめ直しの段落は「確かめ直した」を付けない" "0 1" \
    "$(para 画面 | grep -c '直した候補を確かめ直した' || true) $(para 画面 | grep -c '席が途中で落ちた' || true)"
  unset VB_RECHECK
  # 試験: 範囲を決められなかった回は、3 つとも呼べなかったと書き、目録の範囲は空（仮の行を載せない。review/code.md R37 の 4）
  reset_case; d="$T/s30c"; mk_case "$d" t1 "$WEB"
  git -C "$d" update-ref -d refs/remotes/origin/main
  vb "$d" t1
  check "範囲を決められない回は席を呼ばない" "0" "$(ncalls)"
  check "範囲を決められない回の段落" "画面: 席を呼べなかった" "$(para 画面)"
  check "範囲を決められない回の目録の範囲は空" "[] [] []" \
    "$(tj "$d" t1 'd["targets"][0]["scope"]') $(tj "$d" t1 'd["targets"][1]["scope"]') $(tj "$d" t1 'd["targets"][2]["scope"]')"
  # Scenario: 確かめ直しで項目の無い相手は、回さなかったと書く
  reset_case; d="$T/s31"; mk_case "$d" t1 "$WEB" "$PC"
  prev="$OUTR/prev-web"; mkdir -p "$prev"
  printf '%s\n' '{"candidates":[{"id":"C2","title":"並びがおかしい"}]}' >"$prev/result.json"
  rk="$T/recheck31.json"; printf '{"items":[{"target":"web","run":"%s","id":"C2"}]}\n' "$prev" >"$rk"
  export VB_RECHECK="$rk"
  vb "$d" t5
  check "pc は呼ばれない" "1 web" "$(ncalls) $(jarg 0 --target)"
  check "PC の段落" "PC: 回さなかった（直した候補が無い）" "$(para PC)"
  check "目録の pc は skipped" "skipped" "$(tj "$d" t5 'd["targets"][1]["state"]')"
}

# 確認バッチの準備（tools/verify-prep.sh）の、席を呼ぶ部分（CH21 Task 5）。注釈で挟んだ部分だけを切り出して走らせる
test_prep() {
  local prep part d rc lim n_before
  prep="$(dirname "$SELF")/../verify-prep.sh"
  part="$T/prep-part.sh"
  sed -n '/^# ---- 使ってみる席（CH21）/,/^# ---- 使ってみる席の終わり/p' "$prep" >"$part"
  # $1=置き場 $2=偽の台本の本文 $3=上限の秒数（空なら既定） $4=KILL までの猶予（既定 1）
  # $5=スイッチ（on=入れる（既定）/ off=置かない / dir=フォルダで置く / link=木の中のファイルを指す symlink で置く /
  # dirlink=置き場のフォルダを木の中のフォルダを指す symlink にし、木の中に通常のファイルで置く）。
  # HOME は置き場の下の一時のフォルダ。準備の部分の標準出力と標準エラーは $1/prep.out に、走らせた subshell の PID は $1/prep.pid に、
  # rc は $1/prep.rc に残す。挟んだ部分を抜けて先へ進んだら $1/after を置く（止められた準備が先へ進まないことを見る）
  run_part() {
    local d="$1" sw="${5:-on}" h="$1/home"
    mkdir -p "$d/tools/tsukau" "$d/dist/verify-t" "$h"
    case "$sw" in
      on) mkdir -p "$h/.local/state/ashiato2/tsukau"; : >"$h/.local/state/ashiato2/tsukau/verify-batch.on" ;;
      dir) mkdir -p "$h/.local/state/ashiato2/tsukau/verify-batch.on" ;;
      link) mkdir -p "$h/.local/state/ashiato2/tsukau"; : >"$d/tools/tsukau/verify-batch.on"
            ln -s "$d/tools/tsukau/verify-batch.on" "$h/.local/state/ashiato2/tsukau/verify-batch.on" ;;
      dirlink) mkdir -p "$h/.local/state/ashiato2"; : >"$d/tools/tsukau/verify-batch.on"
               ln -s "$d/tools/tsukau" "$h/.local/state/ashiato2/tsukau" ;;
    esac
    printf '#!/usr/bin/env bash\n%s\n' "$2" >"$d/tools/tsukau/verify-batch.sh"
    chmod +x "$d/tools/tsukau/verify-batch.sh"
    printf '既存の段落\n' >"$d/dist/verify-t/manifest.md"
    PREP_RC=0
    rm -f "$d/after" "$d/prep.rc"
    ( cd "$d"; set -euo pipefail; tag=t; out=dist/verify-t
      if [[ -n "$3" ]]; then
        export TSUKAU_TEST_PREP_LIMIT_S="$3" TSUKAU_TEST_PREP_KILL_S="${4:-1}"
      fi
      export HOME="$h"
      echo "$BASHPID" >prep.pid
      source "$part"
      echo after >after ) >"$d/prep.out" 2>&1 || PREP_RC=$?
    echo "$PREP_RC" >"$d/prep.rc"
  }
  d="$T/prep1"
  # Scenario: 席の呼び出しが落ちても、準備の rc は 0 のまま
  run_part "$d" 'exit 1' ""
  check "rc=0" "0" "$PREP_RC"
  check "呼べなかった段落が足される" "1" "$(grep -c '^使ってみる席: 呼べなかった' "$d/dist/verify-t/manifest.md" || true)"
  check "既存の段落は先頭に残る" "既存の段落" "$(head -1 "$d/dist/verify-t/manifest.md")"
  d="$T/prep2"
  # Scenario: 席の呼び出しが終わらなくても、上限で打ち切って準備を続ける
  start="$(date +%s)"
  run_part "$d" 'trap "" TERM; timeout --foreground 20 bash -c '\''echo $$ >inner.pid; trap "" TERM; while :; do sleep 1; done'\''' 2
  elapsed="$(( $(date +%s) - start ))"
  check "rc=0（上限で打ち切った）" "0" "$PREP_RC"
  check "打ち切ったので呼べなかった段落" "1" "$(grep -c '^使ってみる席: 呼べなかった' "$d/dist/verify-t/manifest.md" || true)"
  check "TERM を無視する内側の timeout も KILL で片付ける" "1" "$((elapsed <= 5))"
  # 経過秒だけでは、監督役が KILL を送らず timeout の -k が監督役だけを止めた回も通る。その回は verify-batch の孫が残る
  # （review/code.md R77）。監督役が session ごと KILL したことを、孫（TERM を無視する内側の bash）が残らないことで見る
  local inner="" j
  inner="$(cat "$d/inner.pid" 2>/dev/null || true)"
  for j in $(seq 1 20); do [[ -n "$inner" ]] && kill -0 "$inner" 2>/dev/null || break; sleep 0.1; done
  check "TERM を無視する席の孫も、上限の後に session ごと KILL されて残らない" "1 0" \
    "$([[ -n "$inner" ]] && echo 1 || echo 0) $([[ -n "$inner" ]] && kill -0 "$inner" 2>/dev/null && echo 1 || echo 0)"
  [[ -z "$inner" ]] || kill -KILL "$inner" 2>/dev/null || true
  # 上の Scenario の別の形（印は上の 1 つだけ）—— TERM ですぐ終わる子なら、外側の KILL（上限 2 + 猶予 20 秒）を待たずに終わる。
  # 監督役がハンドラの中で wait すると非再入の lock で回収できず、KILL まで戻らない（final の R28）
  d="$T/prep2b"
  start="$(date +%s)"
  run_part "$d" 'sleep 100' 2 20
  elapsed="$(( $(date +%s) - start ))"
  check "rc=0（TERM で打ち切った）" "0" "$PREP_RC"
  check "TERM で終わる子は、外側の KILL を待たずに片付く" "1" "$((elapsed <= 8))"
  # 同じ Scenario の別の形（印は上の 1 つだけ）—— 上限で verify-batch とその前面の内側 timeout の子の両方に TERM が届き、
  # batch の片付け（trap）が走る。監督役が TERM でなく KILL を送ると trap が走らず落ちる（re-review 7 の R29）
  d="$T/prep2c"
  run_part "$d" 'trap "echo batch-term > batch-term; exit 143" TERM; timeout --foreground 20 bash -c '\''trap "echo inner-term > inner-term; exit 0" TERM; while :; do sleep 1; done'\''' 2 20
  check "rc=0（上限で打ち切った・片付けつき）" "0" "$PREP_RC"
  check "上限で verify-batch へ TERM が届く（片付けが走る）" "batch-term" "$(cat "$d/batch-term" 2>/dev/null || true)"
  check "上限で内側の timeout の子へも TERM が届く" "inner-term" "$(cat "$d/inner-term" 2>/dev/null || true)"
  d="$T/prep3"
  run_part "$d" 'echo "画面: 試した（件数 1）"' ""
  check "席の段落が空行を挟んで足される" $'既存の段落\n\n画面: 試した（件数 1）' "$(cat "$d/dist/verify-t/manifest.md")"
  # 偽の verify-batch.sh は呼ばれたら called に 1 行書き、段落を出す
  ncalled() { if [[ -f "$1/called" ]]; then wc -l <"$1/called"; else echo 0; fi; }
  fake_seat='echo called >>called; echo "偽の席の段落"'
  # Scenario: スイッチが無ければ、確認バッチの準備は席を呼ばず、回さなかったと 1 段落だけ書く
  d="$T/prep4"
  run_part "$d" "$fake_seat" "" "" off
  check "rc=0（切）" "0" "$PREP_RC"
  check "席は呼ばれない" "0" "$(ncalled "$d")"
  check "回さなかった段落だけが既存の後に足される" $'既存の段落\n\n使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）' "$(cat "$d/dist/verify-t/manifest.md")"
  check "ホームのパスと verify-batch.on を書かない" "0" "$(grep -c "verify-batch.on\|$d/home" "$d/dist/verify-t/manifest.md" || true)"
  check "標準出力と標準エラーにもホームのパスと verify-batch.on を出さない（切）" "0" "$(grep -c "verify-batch.on\|$d/home" "$d/prep.out" || true)"
  # Scenario: スイッチを入れたときだけ、確認バッチの準備は席を呼ぶ
  d="$T/prep5"
  run_part "$d" "$fake_seat" "" "" on
  check "rc=0（入）" "0" "$PREP_RC"
  check "席はちょうど 1 回呼ばれる" "1" "$(wc -l <"$d/called")"
  check "偽の段落が足され、回さなかったは無い" "1 0" "$(grep -c '^偽の席の段落' "$d/dist/verify-t/manifest.md") $(grep -c '回さなかった' "$d/dist/verify-t/manifest.md" || true)"
  check "標準出力と標準エラーにもホームのパスと verify-batch.on を出さない（入）" "0" "$(grep -c "verify-batch.on\|$d/home" "$d/prep.out" || true)"
  # Scenario: 確認バッチの木にスイッチの名前のファイルがあっても、手元のホームに無ければ席を呼ばない
  d="$T/prep6"
  mkdir -p "$d/tools/tsukau" "$d/.local/state/ashiato2/tsukau"
  : >"$d/tools/tsukau/verify-batch.on"; : >"$d/.local/state/ashiato2/tsukau/verify-batch.on"
  run_part "$d" "$fake_seat" "" "" off
  check "木のファイルでは呼ばれない" "0" "$(ncalled "$d")"
  check "回さなかった段落がある" "1" "$(grep -c '^使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）' "$d/dist/verify-t/manifest.md" || true)"
  # Scenario: スイッチの置き場がファイルでなければ、切ったままとして扱う
  d="$T/prep7"
  run_part "$d" "$fake_seat" "" "" dir
  check "rc=0（フォルダ）" "0" "$PREP_RC"
  check "フォルダでは呼ばれない" "0" "$(ncalled "$d")"
  check "回さなかった段落がある（フォルダ）" "1" "$(grep -c '^使ってみる席: 回さなかった' "$d/dist/verify-t/manifest.md" || true)"
  # Scenario: ホームのスイッチが確認バッチの木の中のファイルを指す symlink なら、切ったままとして扱う
  d="$T/prep8"
  run_part "$d" "$fake_seat" "" "" link
  check "rc=0（symlink）" "0" "$PREP_RC"
  check "symlink では呼ばれない" "0" "$(ncalled "$d")"
  check "回さなかった段落がある（symlink）" "1" "$(grep -c '^使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）' "$d/dist/verify-t/manifest.md" || true)"
  # 上の Scenario の別の形（印は上の 1 つだけ）—— 置き場のフォルダが木の中を指す symlink で、その先は通常のファイル。
  # ファイルの名前だけを -L で見ると入ってしまう（review/code.md R79）
  d="$T/prep8b"
  run_part "$d" "$fake_seat" "" "" dirlink
  check "rc=0（フォルダの symlink）" "0" "$PREP_RC"
  check "フォルダの symlink では呼ばれない" "0" "$(ncalled "$d")"
  check "回さなかった段落がある（フォルダの symlink）" "1" "$(grep -c '^使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）' "$d/dist/verify-t/manifest.md" || true)"
  # 外から準備だけが止められても、席の呼び出しを上限まで残さない（review/code.md R76）。上限 60 秒・猶予 20 秒で
  # 終わらない偽の席を起こし、準備の subshell の PID だけへ TERM を送る。trap が timeout → 監督役 → 席へ渡し、
  # 席の片付け（trap）が走って数秒で終わる。trap が無ければ準備だけが死に、席は上限の 60 秒まで残る
  d="$T/prep9"
  start="$(date +%s)"
  run_part "$d" 'echo $$ >seat.pid; trap "echo batch-term > batch-term; exit 143" TERM; while :; do sleep 1; done' 60 20 &
  local bg=$! i
  for i in $(seq 1 100); do [[ -s "$d/seat.pid" && -s "$d/prep.pid" ]] && break; sleep 0.1; done
  kill -TERM "$(cat "$d/prep.pid")"
  wait "$bg" || true
  elapsed="$(( $(date +%s) - start ))"
  check "準備への TERM が席へ届き、片付けが走る" "batch-term" "$(cat "$d/batch-term" 2>/dev/null || true)"
  check "準備への TERM で席は数秒で終わる" "1" "$((elapsed <= 10))"
  check "席のプロセスは残らない" "0" "$(kill -0 "$(cat "$d/seat.pid")" 2>/dev/null && echo 1 || echo 0)"
  check "止められた準備は呼べなかった段落を書いてから止まる" "1" "$(grep -c '^使ってみる席: 呼べなかった' "$d/dist/verify-t/manifest.md" || true)"
  # 段落を書いた後に先へ進むと、止められた回が rc=0 の「出来た」になる（review/code.md R78）
  check "止められた準備は 128+TERM で終わり、挟んだ部分の先へ進まない" "143 0" \
    "$(cat "$d/prep.rc" 2>/dev/null || echo none) $([[ -e "$d/after" ]] && echo 1 || echo 0)"
  # Scenario: 準備の外側の上限は、内側の合計より片付けの余白 600 秒だけ長い
  lim="$(grep -o 'TSUKAU_TEST_PREP_LIMIT_S:-[0-9]*' "$part" | head -1 | sed 's/.*:-//')"
  check "既定の上限 = total_s + 600" "$(( $("$SELF" --print-limits | sed -n 's/^total_s=//p') + 600 ))" "$lim"
  # Scenario: 席の段落は、既存の段落の後に足すだけ
  n_before="$(grep -n 'cat > "\$out/manifest.md"' "$prep" | head -1 | cut -d: -f1)"
  check "挟んだ部分は manifest.md を書く行より後" "1" "$([[ -n "$n_before" && "$(grep -n '^# ---- 使ってみる席（CH21）' "$prep" | head -1 | cut -d: -f1)" -gt "$n_before" ]] && echo 1 || echo 0)"
  check "挟んだ部分の manifest.md への書き込みは >> だけ" "0" "$(grep -E '(^|[^>])>[[:space:]]*"?\$out/manifest\.md' "$part" | wc -l)"
  check "run.sh・ashiato-server・app-debug.apk・web/ を書かない" "0" "$(grep -cE 'run\.sh|ashiato-server|app-debug\.apk|\$out/web' "$part" || true)"
}

self_test() {
  local t
  t="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau.XXXXXX")"
  trap 'rm -rf "$t"' EXIT
  T="$t"
  test_scopes "$t"
  test_seat
  test_prep
  trap - EXIT
  rm -rf "$t"
  if ((T_FAIL)); then echo "verify-batch --self-test: 失敗"; exit 1; fi
  echo "verify-batch --self-test: ok"
}

case "${1:-}" in
  --self-test) self_test ;;
  --scopes)
    [[ -n "${2:-}" ]] || { echo "使い方: verify-batch.sh --scopes <tag>" >&2; exit 2; }
    scopes "$2" ;;
  --print-limits)
    printf 'term_s=%s\nkill_s=%s\nbuild_s=%s\ntotal_s=%s\nprep_s=%s\n' "$TERM_S" "$KILL_S" "$BUILD_LIMIT_S" "$TOTAL_LIMIT_S" "$PREP_LIMIT_S" ;;
  --print-seat-path) seat_path ;;
  real-check-seat-path) real_check_seat_path ;;
  -*|"") echo "使い方: verify-batch.sh <tag> | --scopes <tag> | --print-limits | --print-seat-path | real-check-seat-path | --self-test" >&2; exit 2 ;;
  *) batch "$1"; exit 0 ;;
esac
