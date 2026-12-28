#!/usr/bin/env bash
# 公開の repo に出す題を伏せて整える（CH21 design D12）。
#
#   tools/tsukau/public-title.sh [--env <ファイル>] < 題（1 行 1 題）   # 同じ数の行を返す
#   tools/tsukau/public-title.sh --self-test
#
# 伏せる題（当たれば「（題は手元の結果に）」に置き換える）:
#   - この PC の利用者名・ホスト名・私設網の名前（`tailscale status --json` の MagicDNSSuffix。取れなければ飛ばす）
#   - `.env`（既定は cwd の `.env`。`--env` で替える）の 8 字以上の値
#   - ホームや絶対パスの形・メールの形・IPv4 / IPv6 の形
#   - 台本を持つ使い捨ての作業ツリーに題を 1 行ずつ置き、一時の index で stage して
#     `tools/check-private.sh --staged`・`tools/check-secrets.sh --staged` が落とす題
#     （検査を走らせられなければ落ちた扱いになり、全部の題を伏せる）
# 伏せなかった題は、改行を空白・80 字・`@`→「＠」・`#<数字>`→「＃<数字>」にする。
# 確認バッチの作業ツリーには何も置かない。形を写して持たない（検査の側の変更とずれる）。
#
# 試験のための差し込み（本番は渡さない）: TSUKAU_TEST_GITLEAKS_BIN・TSUKAU_TEST_TAILSCALE
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
HIDDEN='（題は手元の結果に）'
MAX_CHARS=80

# 題の読み方（4 か所の python で共通。review/code.md R36 の 1）。改行は \n だけで分ける ——
# 既定の open は単独の \r も改行に変えるので、題の中の \r で行が増え、題と伏せる印の行がずれる
PY_TITLES='
def read_titles(p):
    t = open(p, encoding="utf-8", newline="").read().split("\n")
    if t and t[-1] == "":
        t.pop()
    return t
'

# 私的な名前（1 行 1 語）。利用者名・ホスト名・私設網の名前
private_names() {
  id -un 2>/dev/null || true
  hostname 2>/dev/null || true
  hostname -s 2>/dev/null || true
  local ts="${TSUKAU_TEST_TAILSCALE:-tailscale}"
  command -v "$ts" >/dev/null 2>&1 || return 0
  timeout 5 "$ts" status --json 2>/dev/null | python3 -c '
import json, sys
try:
    print(json.load(sys.stdin).get("MagicDNSSuffix") or "")
except Exception:
    pass' 2>/dev/null || true
}

# $1=題のファイル $2=.env $3=私的な名前のファイル → 題ごとに 0（そのまま）か 1（伏せる）を 1 行ずつ
flag_by_form() {
  { printf '%s\n' "$PY_TITLES"; cat <<'PY'; } | python3 -I - "$1" "$2" "$3"
import re, sys
titles = read_titles(sys.argv[1])
secrets = []
try:
    for ln in open(sys.argv[2], encoding="utf-8", errors="replace"):
        ln = ln.strip()
        if not ln or ln.startswith("#") or "=" not in ln:
            continue
        v = ln.split("=", 1)[1].strip()
        cands = [v]
        if len(v) >= 2 and v[0] in "'\"" and v[0] in v[1:]:
            # 引用した値は閉じる引用符まで（後ろの ` # 注` は値でない）
            cands.append(v[1:v.index(v[0], 1)])
        else:
            # 引用しない値の ` # 注` は行内の注釈（review/code.md R36 の 3）。注釈の前を値とし、全体も伏せる側に残す
            cands.append(re.split(r"\s+#", v, maxsplit=1)[0].strip())
        for c in cands:
            if len(c) >= 8 and c not in secrets:
                secrets.append(c)
except OSError:
    pass
names = [n.strip().lower() for n in open(sys.argv[3], encoding="utf-8") if n.strip()]
path = re.compile(r"(?:^|[^A-Za-z0-9])(?:~/|\$(?:\{HOME\}|HOME)(?=/|$|[^A-Za-z0-9_])|\.local/state(?:/|$)|RESULT\.md(?:$|[^A-Za-z0-9_])|/home/|/mnt/|/Users/|[A-Za-z]:\\|\\\\)")
mail = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}")
ipv4 = re.compile(r"(?<![0-9])[0-9]{1,3}(?:\.[0-9]{1,3}){3}(?![0-9])")
# 圧縮形・展開形の IPv6 を伏せる。ラベル直後の ':' は許す一方、
# 時刻（12:34 / 12:34:56）と Rust のパス（std::fs）は除く。圧縮形は `::` を、
# 展開形は少なくとも 3 個の区切りを必須にして、数値だけの時刻とは区別する。
ipv6 = re.compile(r"(?i)(?<![A-Za-z0-9])(?:(?=[0-9a-f:]*::)(?:[0-9a-f]{0,4}:){2,}[0-9a-f:]*|(?:[0-9a-f]{1,4}:){3,}[0-9a-f:]*)(?![A-Za-z0-9:])")
for t in titles:
    low = t.lower()
    hit = (any(s in t for s in secrets) or any(n in low for n in names)
           or path.search(t) or mail.search(t) or ipv4.search(t) or ipv6.search(t))
    print(1 if hit else 0)
PY
}

# $1=題のファイル → commit の検査に落ちた題を 1、通した題を 0 で 1 行ずつ。
# 検査を走らせられないとき（gitleaks を取れない等）は rc≠0 になるので、全部が落ちた扱いになる
flag_by_checks() {
  local tf="$1" n i work idx rc
  n="$(python3 -I -c "$PY_TITLES"'
import sys; print(len(read_titles(sys.argv[1])))' "$tf")"
  # 作業ツリーは題のファイルと同じ一時の置き場（public_title の trap が消す）の下に作る（review/code.md R36 の 2）
  work="$(mktemp -d "$(dirname "$tf")/checks.XXXXXX")"
  mkdir -p "$work/tools" "$work/titles"
  cp "$root/tools/check-private.sh" "$root/tools/check-secrets.sh" "$work/tools/"
  for f in tools/check-private.allow .gitleaks.toml .gitleaksignore; do
    [[ -f "$root/$f" ]] && cp "$root/$f" "$work/$f"
  done
  git -C "$work" init -q 2>/dev/null || true
  idx="$work/.tsukau-index"
  # 題を 1 行ずつファイルにする
  { printf '%s\n' "$PY_TITLES"; cat <<'PY'; } | python3 -I - "$tf" "$work/titles"
import sys
lines = read_titles(sys.argv[1])
for i, t in enumerate(lines):
    open("%s/t%04d.txt" % (sys.argv[2], i), "w", encoding="utf-8").write(t + "\n")
PY
  run_checks() { # $1=stage するもの（titles か 1 つのファイル）
    rm -f "$idx"
    ( cd "$work"
      export GIT_INDEX_FILE="$idx"
      [[ -n "${TSUKAU_TEST_GITLEAKS_BIN:-}" ]] && export GITLEAKS_BIN="$TSUKAU_TEST_GITLEAKS_BIN"
      git add -f -- "$1" >/dev/null 2>&1 || exit 1
      ./tools/check-private.sh --staged >/dev/null 2>&1 || exit 1
      ./tools/check-secrets.sh --staged >/dev/null 2>&1 || exit 1 )
  }
  if run_checks titles; then
    for ((i = 0; i < n; i++)); do echo 0; done
  else
    for ((i = 0; i < n; i++)); do
      rc=0; run_checks "$(printf 'titles/t%04d.txt' "$i")" || rc=$?
      if [[ $rc -eq 0 ]]; then echo 0; else echo 1; fi
    done
  fi
  rm -rf "$work"
}

# $1=題のファイル $2=伏せるか（1 行ずつ。形の検査と commit の検査の論理和）
normalize() {
  { printf '%s\n' "$PY_TITLES"; cat <<'PY'; } | python3 -I - "$1" "$2" "$HIDDEN" "$MAX_CHARS"
import re, sys
titles = read_titles(sys.argv[1])
flags = open(sys.argv[2], encoding="utf-8").read().split()
for t, f in zip(titles, flags):
    if f == "1":
        print(sys.argv[3])
        continue
    t = re.sub(r"[\r\n\t\v\f\u2028\u2029]", " ", t)[: int(sys.argv[4])]
    t = t.replace("@", "＠")
    t = re.sub(r"#([0-9])", r"＃\1", t)
    print(t)
PY
}

public_title() { # 標準入力の題 → 標準出力
  local env_file="$PWD/.env" tmp
  # 明示した --env が読めない・未知の引数は、秘密を含む題をそのまま出さないよう rc≠0 で止める（D12）
  if [[ $# -gt 0 ]]; then
    if [[ "$1" == "--env" && $# -eq 2 && -f "$2" && -r "$2" ]]; then
      env_file="$2"
    else
      echo "public-title: 引数が不正か --env のファイルを読めない: $*" >&2
      return 2
    fi
  fi
  tmp="$(mktemp -d "${TMPDIR:-/tmp}/tsukau-title.XXXXXX")"
  trap 'rm -rf "$tmp"' RETURN
  trap 'rm -rf "${tmp:-}"' EXIT
  cat > "$tmp/titles"
  [[ -s "$tmp/titles" ]] || return 0
  private_names > "$tmp/names"
  flag_by_form "$tmp/titles" "$env_file" "$tmp/names" > "$tmp/f1"
  flag_by_checks "$tmp/titles" > "$tmp/f2"
  paste -d' ' "$tmp/f1" "$tmp/f2" | awk '{print ($1 == 1 || $2 == 1) ? 1 : 0}' > "$tmp/flags"
  normalize "$tmp/titles" "$tmp/flags"
}

self_test() {
  local t fail=0 out n rc_a
  t="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau.XXXXXX")"
  trap 'rm -rf "$t"' RETURN
  ok() { echo "OK $*"; }
  ng() { echo "NG $*" >&2; fail=1; }
  count_of() { grep -cxF -- "$1" <<<"$2" || true; }
  # この試験の cwd には .env を置かない（既定の .env を読まない）
  mkdir -p "$t/cwd"
  local user host; user="$(id -un)"; host="$(hostname)"

  # Scenario: 私的な形を含む題は伏せる
  out="$(cd "$t/cwd" && printf '%s\n' '/home/someone/x が開けない' '/mnt/c/x で止まる' '/Users/a/x が無い' \
      '\\srv\share が見えない' 'C:\Users\a で落ちる' 'a@example.com に送れない' '~/.local/state/ashiato2/tsukau/run/RESULT.md を見る' '$HOME/.local/state/ashiato2/tsukau を見る' 'fd7a:115c:a1e0::2 に届いた' 'fe80::1 に届いた' 'addr:fe80::1 に届いた' 'IPv6:fd7a:115c:a1e0::2 に届いた' 'fe80:: を見る' '2001:db8:1:2:3:4:5:6 に届いた' 'fd7a:115c:a1e0:ab12:4843:cd96:6258:1234 に届いた' 'addr:2001:db8:aa:1:211:22ff:fe33:4455 に届いた' '並びがおかしい' "$host のサーバが落ちる" \
    | "$root/tools/tsukau/public-title.sh")"
  n="$(wc -l <<<"$out")"
  if [[ "$n" -eq 18 && "$(count_of "$HIDDEN" "$out")" -eq 17 && "$(count_of '並びがおかしい' "$out")" -eq 1 ]] \
     && ! grep -qF -e "$host" -e '/home/someone' -e '/mnt/c' -e '/Users/a' -e '\\srv' -e 'C:\Users\a' -e 'a@example.com' -e '~/.local/state' -e '$HOME/.local/state' -e 'fd7a:115c:a1e0::2' -e 'fe80::1' -e 'addr:fe80::1' -e 'IPv6:fd7a:115c:a1e0::2' -e 'fe80:: を見る' -e '2001:db8:1:2:3:4:5:6' -e 'fd7a:115c:a1e0:ab12:4843:cd96:6258:1234' -e 'addr:2001:db8:aa:1:211:22ff:fe33:4455' <<<"$out"; then
    ok 私的な形の題を伏せた
  else ng "私的な形の題の出力が違う: $out"; fi

  # IPv6 の形は伏せるが、時刻や言語の名前空間は伏せない。
  out="$(cd "$t/cwd" && printf '%s\n' '12:34 に画面を開く' '12:34:56 に失敗する' '16:9 の写し' 'std::fs が失敗する' '${HOME}/x を見る' '$HOME を見る' \
    | "$root/tools/tsukau/public-title.sh")"
  if [[ "$(sed -n '1,4p' <<<"$out")" == $'12:34 に画面を開く\n12:34:56 に失敗する\n16:9 の写し\nstd::fs が失敗する' \
        && "$(sed -n '5,6p' <<<"$out")" == "$HIDDEN"$'\n'"$HIDDEN" ]]; then
    ok IPv6 と似た題を誤って伏せず HOME の形は伏せた
  else ng "IPv6 と HOME の形の出力が違う: $out"; fi

  # Scenario: 利用者名と .env の値を含む題は伏せる
  mkdir -p "$t/envcwd"
  printf 'WEB_PASSWORD=honnin-no-aikotoba\nSHORT=abc\n' > "$t/envcwd/.env"
  out="$(cd "$t/envcwd" && printf '%s\n' 'honnin-no-aikotoba で入れない' "$user のホームが見えない" '並びがおかしい' \
    | "$root/tools/tsukau/public-title.sh")"
  n="$(wc -l <<<"$out")"
  if [[ "$n" -eq 3 && "$(count_of "$HIDDEN" "$out")" -eq 2 && "$(count_of '並びがおかしい' "$out")" -eq 1 ]] \
     && ! grep -qF -e 'honnin-no-aikotoba' -e "$user" <<<"$out"; then
    ok 利用者名と .env の値の題を伏せた
  else ng "利用者名と .env の値の題の出力が違う: $out"; fi
  # .env の引用しない値の後ろの行内の注釈（` # 注`）は値に入れない（review/code.md R36 の 3）
  printf 'TOKEN=inline-secret-value # 注\nQUOTED="quoted-secret-value" # 注\n' > "$t/envcwd/.env.inline"
  out="$(cd "$t/cwd" && printf '%s\n' 'inline-secret-value が漏れる' 'quoted-secret-value が漏れる' '並びがおかしい' \
    | "$root/tools/tsukau/public-title.sh" --env "$t/envcwd/.env.inline")"
  [[ "$out" == "$HIDDEN"$'\n'"$HIDDEN"$'\n''並びがおかしい' ]] && ok .env の行内の注釈を除いた値の題を伏せた || ng ".env の行内の注釈で値が素通しになる: $out"
  # 題の中の単独の \r で行が増えない（2 行の入力は 2 行で返り、\r は空白になる。review/code.md R36 の 1）
  out="$(cd "$t/cwd" && printf 'a\rb が落ちる\n並びがおかしい\n' | "$root/tools/tsukau/public-title.sh")"
  [[ "$out" == $'a b が落ちる\n並びがおかしい' ]] && ok 題の中の単独の CR で行が増えない || ng "単独の CR で行がずれる: $out"
  # --env で別のファイルを指しても読む（処置が別の cwd で呼ぶ）
  out="$(cd "$t/cwd" && printf '%s\n' 'honnin-no-aikotoba で入れない' | "$root/tools/tsukau/public-title.sh" --env "$t/envcwd/.env")"
  [[ "$out" == "$HIDDEN" ]] && ok --env の値の題を伏せた || ng "--env が効かない: $out"
  # 明示した --env が無い・未知の引数なら、題を 1 行も出さず rc≠0
  out="$(cd "$t/cwd" && printf '%s\n' 'honnin-no-aikotoba で入れない' | "$root/tools/tsukau/public-title.sh" --env "$t/no-such.env" 2>/dev/null)" && rc_a=0 || rc_a=$?
  [[ $rc_a -ne 0 && -z "$out" ]] && ok --env が読めなければ止めた || ng "--env が読めないのに止まらない（rc=$rc_a）: $out"
  out="$(cd "$t/cwd" && printf '%s\n' '並びがおかしい' | "$root/tools/tsukau/public-title.sh" --unknown 2>/dev/null)" && rc_a=0 || rc_a=$?
  [[ $rc_a -ne 0 && -z "$out" ]] && ok 未知の引数で止めた || ng "未知の引数で止まらない（rc=$rc_a）: $out"
  # 私設網の名前（取れれば）
  printf '#!/usr/bin/env bash\necho '"'"'{"MagicDNSSuffix":"tail-zz1.example"}'"'"'\n' > "$t/tailscale"; chmod +x "$t/tailscale"
  out="$(cd "$t/cwd" && printf '%s\n' 'tail-zz1.example が引けない' '並びがおかしい' \
    | TSUKAU_TEST_TAILSCALE="$t/tailscale" "$root/tools/tsukau/public-title.sh")"
  [[ "$out" == "$HIDDEN"$'\n'"並びがおかしい" ]] && ok 私設網の名前の題を伏せた || ng "私設網の名前の題の出力が違う: $out"

  # Scenario: 検査を走らせられなければ、全部の題を伏せる
  out="$(cd "$t/cwd" && printf '%s\n' '並びがおかしい' '設定の言葉が分からない' \
    | TSUKAU_TEST_GITLEAKS_BIN="$t/no-such-dir/gitleaks" "$root/tools/tsukau/public-title.sh")"
  [[ "$out" == "$HIDDEN"$'\n'"$HIDDEN" ]] && ok 検査を走らせられず全部伏せた || ng "検査を走らせられないのに伏せていない: $out"

  # Scenario: 伏せた後の題は、確認バッチの commit の検査を通る
  local a b ip tsn secret
  a=$((100 + 1 - 1)); b=$((60 + 4))                       # 私設網の IPv4 の形を実行時に組む
  ip="$a.$b.$((1 + 2)).$((3 + 4))"
  tsn="tail$((7 * 111))ab.ts"".net"   # 字面を commit の検査に当てないよう分けて持つ
  secret="token ghp_$(printf 'Ab1Cd2Ef3Gh4Ij5Kl6Mn7Op8Qr9St0Uv1Wx2')"
  out="$(cd "$t/cwd" && printf '%s\n' "$ip につながらない" "$tsn が引けない" "$secret が見える" '並びがおかしい' \
    | "$root/tools/tsukau/public-title.sh")"
  mkdir -p "$t/wt/tools"
  cp "$root/tools/check-private.sh" "$root/tools/check-secrets.sh" "$t/wt/tools/"
  git -C "$t/wt" init -q
  printf '%s\n' "$out" > "$t/wt/out.txt"
  local rc=0
  ( cd "$t/wt" && export GIT_INDEX_FILE="$t/wt/.idx" \
      && git add -f out.txt && ./tools/check-private.sh --staged >/dev/null 2>&1 && ./tools/check-secrets.sh --staged >/dev/null 2>&1 ) || rc=$?
  n="$(wc -l <<<"$out")"
  if [[ $rc -eq 0 && "$n" -eq 4 && "$(count_of "$HIDDEN" "$out")" -eq 3 ]]; then
    ok 伏せた後の題は commit の検査を通った
  else ng "伏せた後の題が commit の検査を通らない（rc=$rc）: $out"; fi
  # 検査の側だけが落とす形（私設網のホスト名・秘密の形）は、検査の台本が伏せている
  [[ "$(sed -n 2p <<<"$out")" == "$HIDDEN" && "$(sed -n 3p <<<"$out")" == "$HIDDEN" ]] \
    && ok 検査の台本が落とす形を伏せた || ng "私設網のホスト名か秘密の形の題が伏せられていない: $out"

  # Scenario: 題は 1 行に整え、通知の形を替える
  local long; long="$(python3 -I -c 'print("".join(chr(0x3041 + (i * 7) % 80) for i in range(100)))')"
  out="$(cd "$t/cwd" && printf '%s\n' '@media の指定が 効かない #12 と同じ' "$long" | "$root/tools/tsukau/public-title.sh")"
  expected_long="$(LONG="$long" python3 -I -c 'import os; print(os.environ["LONG"][:80])')"
  if [[ "$(sed -n 1p <<<"$out")" == '＠media の指定が 効かない ＃12 と同じ' && "$(sed -n 2p <<<"$out")" == "$expected_long" \
        && "$(wc -l <<<"$out")" -eq 2 ]] && ! grep -qE '@|#12' <<<"$out"; then
    ok 題を 1 行に整え通知の形を替えた
  else ng "整形の出力が違う: $out"; fi

  [[ $fail -eq 0 ]] && echo "OK public-title の自己試験" || { echo "NG public-title の自己試験" >&2; return 1; }
}

case "${1:-}" in
  --self-test) self_test ;;
  *) public_title "$@" ;;
esac
