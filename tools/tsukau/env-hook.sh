#!/usr/bin/env bash
# 使ってみる席（harness2 の `scripts/tsukau.py`）の差し込み口（CH21 design D1・D7。宣言は tools/tsukau/tsukau.json）。
#
#   tools/tsukau/env-hook.sh up   <repo> <state> <target>   相手を立て、用意ができたら <state>/ready を置いて前景で待つ
#   tools/tsukau/env-hook.sh down <repo> <state> <target>   up が作ったものを片付ける。残りがあれば rc=1
#   tools/tsukau/env-hook.sh --self-test
#   tools/tsukau/env-hook.sh --print-net-rules              PC の Sandbox から外へ通す範囲（GitHub の番地。1 行 1 つの CIDR）
#   tools/tsukau/env-hook.sh real-check-android             本物のエミュレータで携帯の相手を 3 回立てて片付ける（/dev/kvm が要る）
#   tools/tsukau/env-hook.sh real-check-pc                  本物の Sandbox で PC の相手を立てて塞ぎを確かめ、片付ける（Sandbox を使っていないときに）
#
# <target> は web（画面）・pc・android（携帯）。どれもこの台本が立てる（pc の中を触る口は同じ置き場の pc.sh、携帯は phone.sh）。
#
# 画面の相手（design D7。tools/record-env.sh の up と同じ形で、source はしない）:
#   <state>/tree に <repo> の HEAD を detached で取り出し、その木に専用の .env（compose project ashiato-tsukau-<時刻>・
#   空いている port・乱数の合言葉）を置いて、SEED=normal の偽データで tools/stack.sh up を前景で立てる。
#   <repo> の .env は読まず、<repo> には何も書かない。本人の合言葉・確認バッチの DB・既定の compose project は使わない。
#   サーバと画面の置き場は ASHIATO_TSUKAU_SERVER_BIN / ASHIATO_TSUKAU_WEB_DIST で絶対パスを受ける（確認バッチの準備が組む）。
#   渡された置き場が無ければ立てずに UNAVAILABLE=。渡されていなければ（手で呼んだとき）<state>/tree で組む。
#   down は目録 dist/verify-*/tsukau.json を書かない（目録は verify-batch.sh だけが書く）。
set -uo pipefail

HOOK_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# 席の PATH に adb は無い（design D32）。自分のプロセスの PATH の先に SDK の置き場を足してから、emulator-start.sh（adb を名前で呼ぶ）を読み込む
if [ -n "${ANDROID_HOME:-}" ]; then
  PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"; export PATH
fi
# shellcheck disable=SC1091
. "$HOOK_DIR/../emulator-start.sh"
READY_WAIT_S="${TSUKAU_TEST_READY_WAIT:-600}"     # 画面と API が応えるまでの上限（秒）。台本の ready_timeout_s（900）より短く
# 台本の ready_timeout_s（tools/tsukau/tsukau.json）。手で呼んだときは組み立ての後に起動を待つので、起動待ちはこの残りに縮める
# （組み立てと 600 秒の起動待ちで 900 秒を越え、席の側に黙って殺されないように。review/code.md R38 の 1）
READY_BUDGET_S="${TSUKAU_TEST_READY_BUDGET:-$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["ready_timeout_s"])' "$HOOK_DIR/tsukau.json")}" READY_MARGIN_S=30
# ready_timeout_s の残り（秒）。SECONDS はこの台本の起動からの秒。自己試験は TSUKAU_TEST_ELAPSED で経過を固定し、
# 起動までにかかった時間に左右されずに「残り 1 秒」を作る（review/code.md R69・R70）
ready_left() { echo $((READY_BUDGET_S - READY_MARGIN_S - ${TSUKAU_TEST_ELAPSED:-$SECONDS})); }

usage() { sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }

free_port() { # $1 から上へ、待ち受けの無い番号
  local p=$1
  while [ -n "$(ss -ltnH "sport = :$p" 2>/dev/null)" ]; do p=$((p + 1)); done
  echo "$p"
}

put_ready() { # 引数の行を、書き終えてから ready に置く
  printf '%s\n' "$@" >"$STATE/ready.tmp" && mv "$STATE/ready.tmp" "$STATE/ready"
}

unavailable() { echo "UNAVAILABLE: $1" >&2; put_ready "UNAVAILABLE=$1"; exit 0; }

proc_start() { awk '{print $22}' "/proc/$1/stat" 2>/dev/null; }
pid_is_ours() { # $1=state の名前 $2=pid。starttime が無ければ危険側に倒す
  local want now
  want="$(cat "$STATE/$1.start" 2>/dev/null)" || return 1
  [ -n "$want" ] || return 1
  now="$(proc_start "$2")"
  [ -n "$now" ] && [ "$now" = "$want" ]
}

stop_stack() { # 起こした起動の台本をプロセスグループごと止める
  local pid i
  pid="$(cat "$STATE/stack.pid" 2>/dev/null)" || { echo "注意: stack.pid が無いため起動の台本を止められない" >&2; return 0; }
  [ -n "$pid" ] && pid_is_ours stack "$pid" || { echo "注意: 起動の台本の PID を確認できないため止めない" >&2; return 0; }
  kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
  for i in $(seq 1 50); do kill -0 "$pid" 2>/dev/null || return 0; sleep 0.2; done  # timing-ok: 10 秒の上限
  kill -KILL -- "-$pid" 2>/dev/null || true
}

# その回の専用の環境（<state>/tree・専用の compose project・乱数の合言葉・偽データ）を立て、画面と API が応えるまで待つ（画面と携帯の相手が使う）。
# 立てたものは SHA・TREE・PROJECT・DB_PORT・API_PORT・WEB_PORT・PW・STACK に置く。起動の台本は前景に残り、STACK がその PID
stack_up() {
  local sha tree db api web project pw old_umask t0 archive_dir=""
  local server_in="${ASHIATO_TSUKAU_SERVER_BIN:-}" web_in="${ASHIATO_TSUKAU_WEB_DIST:-}"
  # 渡された置き場が無ければ、何も作らずに断る（組むと 15 分の上限を越えうる）
  if [ -n "$server_in" ] && [ ! -x "$server_in" ]; then unavailable "渡されたサーバの置き場が無い: $server_in"; fi
  if [ -n "$web_in" ] && [ ! -f "$web_in/index.html" ]; then unavailable "渡された画面の置き場が無い: $web_in"; fi

  sha="$(git -C "$REPO" rev-parse HEAD)" || unavailable "--repo の HEAD を読めない"
  tree="${STATE:?}/tree"
  rm -rf "${tree:?}"
  # --repo の .git には何も書かない（clone は読むだけ。worktree add は書く）
  git clone -q --no-checkout "$REPO" "$tree" && git -C "$tree" checkout -q --detach "$sha" || unavailable "--repo の HEAD を取り出せない"
  if [ -n "${TSUKAU_TEST_STACK:-}" ]; then cp "$TSUKAU_TEST_STACK" "$tree/tools/stack.sh"; fi
  grep -q '^APP_DB_PASSWORD=' "$tree/.env.example" 2>/dev/null || unavailable "この木の .env.example が DB の役割 3 つの形でない"

  db="$(free_port 55460)"; api="$(free_port 18830)"; web="$(free_port 5230)"
  project="ashiato-tsukau-$(date +%Y%m%d%H%M%S)"
  echo "$project" >"$STATE/project"; echo "$db $api $web" >"$STATE/ports"
  r_() { openssl rand -hex 24; }
  pw="$(r_)"
  old_umask="$(umask)"; umask 077
  cat >"$tree/.env" <<EOF2 || exit 1
COMPOSE_PROJECT_NAME=$project
POSTGRES_PASSWORD=$(r_)
OWNER_DB_PASSWORD=$(r_)
APP_DB_PASSWORD=$(r_)
BIND=127.0.0.1:$api
API_TOKEN=$(r_)
WEB_PASSWORD=$pw
WEB_SESSION_KEY=$(r_)
ASHIATO_USER_ID=$(cat /proc/sys/kernel/random/uuid)
ALLOWED_HOSTS=.example.ts.net
EOF2
  # DB の接続先は、役割の合言葉を持つので同じ .env に足す（record-env.sh の up と同じ形）
  {
    echo "DATABASE_URL=postgres://ashiato_app:$(sed -n 's/^APP_DB_PASSWORD=//p' "$tree/.env")@127.0.0.1:$db/ashiato"
    echo "DATABASE_OWNER_URL=postgres://ashiato_owner:$(sed -n 's/^OWNER_DB_PASSWORD=//p' "$tree/.env")@127.0.0.1:$db/ashiato"
  } >>"$tree/.env"
  umask "$old_umask"
  cat >"$tree/docker-compose.override.yml" <<EOF2 || exit 1
services:
  db:
    ports: !override
      - "127.0.0.1:$db:5432"
EOF2

  # 書庫の取り込み器の置き場は必ずこの実行の下に（渡さないと本人のダウンロードフォルダを見に行く）
  if [ -f "$tree/crates/server/src/archive/config.rs" ]; then
    archive_dir="$STATE/archive"
    mkdir -p "$archive_dir/inbox" "$archive_dir/downloads" "$archive_dir/copies" || exit 1
  fi

  # 画面の preview は <tree>/web の vite を使う。置き場を渡されたときも依存は要る。
  # --repo の node_modules を symlink するのは置き場を渡されたときだけ（組むときは npm ci が中身を消すので、--repo を壊す）
  if [ -n "$web_in" ] && [ ! -d "$tree/web/node_modules" ]; then
    if [ -d "$REPO/web/node_modules" ]; then ln -s "$REPO/web/node_modules" "$tree/web/node_modules"
    else (cd "$tree/web" && npm ci --no-audit --no-fund) || unavailable "画面の依存を入れられない"
    fi
  fi
  t0=$SECONDS
  if [ -z "$web_in" ]; then
    (cd "$tree/web" && npm ci --no-audit --no-fund && npm run build) || unavailable "画面を組めない"
    web_in="$tree/web/dist"
    [ -f "$web_in/index.html" ] || unavailable "画面の組み立てに index.html が無い"
  fi
  web_in="$(cd "$web_in" && pwd)"
  if [ -z "$server_in" ]; then
    export CARGO_TARGET_DIR="${TSUKAU_CACHE:-$HOME/.cache/ashiato2-tsukau}/target"
    (cd "$tree" && ASHIATO_WEB_DIST="$web_in" cargo build -q --release -p ashiato-server --bin ashiato-server) || unavailable "サーバを組めない"
    server_in="$CARGO_TARGET_DIR/release/ashiato-server"
    [ -x "$server_in" ] || unavailable "サーバの組み立てに実体が無い"
  fi
  echo "== 組み立て: $((SECONDS - t0)) 秒（サーバ $server_in / 画面 $web_in）"

  echo "== 起動: DB $db / API $api / 画面 $web（compose project $project）"
  (
    cd "$tree" || exit 1
    # 呼び出し元の環境の合言葉・接続先を持ち込まず、この木の .env だけを読む
    unset WEB_PASSWORD API_TOKEN DATABASE_URL DATABASE_OWNER_URL POSTGRES_PASSWORD OWNER_DB_PASSWORD APP_DB_PASSWORD \
          WEB_SESSION_KEY BIND ASHIATO_USER_ID COMPOSE_FILE ALLOWED_HOSTS
    set -a; . ./.env; set +a
    export COMPOSE_PROJECT_NAME="$project" ASHIATO_DB_PORT="$db" ASHIATO_HTTP_PORT="$api"
    if [ -n "$archive_dir" ]; then
      export ASHIATO_ARCHIVE_USER_ID="00000000-0000-0000-0000-000000000000"
      export ASHIATO_INBOX_DIR="$archive_dir/inbox" ASHIATO_DOWNLOADS_DIR="$archive_dir/downloads"
      export ASHIATO_ARCHIVE_COPY_DIR="$archive_dir/copies"
    fi
    SERVER_BIN="$server_in" WEB_DIST="$web_in" WEB_PORT="$web" STACK_RESET=1 SEED=normal \
      exec setsid ./tools/stack.sh up >"$STATE/stack.log" 2>&1
  ) &
  echo $! >"$STATE/stack.pid"; proc_start "$!" >"$STATE/stack.start"
  trap 'stop_stack; exit 143' TERM INT
  local stack i wait_s="$READY_WAIT_S"; stack="$(cat "$STATE/stack.pid")"
  # 起動待ちは READY_WAIT_S と、ready_timeout_s の残り（SECONDS はこの台本の起動からの秒）の短いほう
  if [ $((READY_BUDGET_S - READY_MARGIN_S - SECONDS)) -lt "$wait_s" ]; then wait_s=$((READY_BUDGET_S - READY_MARGIN_S - SECONDS)); fi
  [ "$wait_s" -ge 1 ] || wait_s=1
  # timing-ok: 起動待ちは wait_s 回 × 1 秒で、混雑時に長くなる側へだけ外れる
  for i in $(seq 1 "$wait_s"); do
    curl -sf -o /dev/null "http://127.0.0.1:$web/" && curl -sf -o /dev/null "http://127.0.0.1:$api/healthz" && break
    kill -0 "$stack" 2>/dev/null || { echo "error: tools/stack.sh up が止まった（$STATE/stack.log の末尾）" >&2; tail -5 "$STATE/stack.log" >&2; exit 1; }
    sleep 1
  done
  curl -sf -o /dev/null "http://127.0.0.1:$web/" || { echo "error: 画面が ${wait_s} 秒で立たない" >&2; stop_stack; exit 1; }
  curl -sf -o /dev/null "http://127.0.0.1:$api/healthz" || { echo "error: API が ${wait_s} 秒で立たない" >&2; stop_stack; exit 1; }
  sleep 2   # stack.sh の網の外への口の検査を待つ。落ちていれば stack.sh が止まる
  kill -0 "$stack" 2>/dev/null || { echo "error: tools/stack.sh up が止まった（網の外への口の検査？）" >&2; exit 1; }
  SHA="$sha"; TREE="$tree"; PROJECT="$project"; DB_PORT="$db"; API_PORT="$api"; WEB_PORT="$web"; PW="$pw"; STACK="$stack"
}

up_web() {
  stack_up
  local sha="$SHA" tree="$TREE" project="$PROJECT" api="$API_PORT" web="$WEB_PORT" pw="$PW" stack="$STACK"
  umask 077
  cat >"$STATE/guide.md" <<EOF2
# 画面の相手（使ってみる席）

この回専用の画面とサーバを、偽データ（SEED=normal）で立てた。本人のサーバ・本人の記録には触っていない。

- 画面の URL: http://127.0.0.1:$web/
- 画面の合言葉（この回だけの乱数）: \`$pw\`
- API: http://127.0.0.1:$api/（compose project \`$project\`）
- 立てたコミット: \`$sha\`（detached。木は \`$tree\`）
- サーバのログ: \`$STATE/stack.log\`

## 本物のブラウザで開いて写しを撮る

curl で見るのでなく、本物のブラウザで開く。写しは \`\$TSUKAU_EVIDENCE\` の下へ置く。

    cd $tree/web && npx playwright screenshot --browser chromium "http://127.0.0.1:$web/" "\$TSUKAU_EVIDENCE/screen.png"

ログインが要る画面は、上の合言葉で入る。playwright の Chromium が無ければ \`npx playwright install chromium\` を先に。

## 触らない

- 本人のサーバ・本人の実データ（この回の環境の外）
- 確認バッチの DB（compose project \`ashiato-verify-\` で始まるもの）
- main の checkout の \`.env\`（読まない・書かない）
- この回の compose project \`$project\` の外のコンテナと volume
EOF2
  put_ready "GUIDE=$STATE/guide.md" "LOG_SERVER=$STATE/stack.log" "INFO_COMMIT=$sha" "INFO_PROJECT=$project"
  wait "$stack"
}

# その回の起動の台本・compose project・木を片付け、残りを LEFT に置く（画面と携帯の相手が使う）
cleanup_env() {
  local project port ports
  LEFT=""
  project="$(cat "$STATE/project" 2>/dev/null)" || project=""
  stop_stack
  if [ -n "$project" ]; then
    # この回の compose project だけを volume ごと消す（他の project には触らない）
    if [ -d "$STATE/tree" ]; then
      (cd "$STATE/tree" && docker compose -p "$project" down -v --remove-orphans) 2>&1 | tail -3
    else
      # 木が無くても（作る途中で落ちた・先に消えた）、project の名前だけで止めて消す。compose の定義が無いと名前付きの
      # volume は down -v で消えないことがあるので、project の印の volume も名指しで消す（review/code.md R38 の 3）
      (cd "$STATE" && docker compose -p "$project" down -v --remove-orphans) 2>&1 | tail -3
      docker volume ls -q --filter "label=com.docker.compose.project=$project" | xargs -r docker volume rm >/dev/null 2>&1 || true
    fi
    docker ps -aq --filter "label=com.docker.compose.project=$project" | grep -q . && LEFT="$LEFT container"
    docker volume ls -q --filter "label=com.docker.compose.project=$project" | grep -q . && LEFT="$LEFT volume"
    docker network ls -q --filter "label=com.docker.compose.project=$project" | grep -q . && LEFT="$LEFT network"
    ports="$(cat "$STATE/ports" 2>/dev/null)"
    for port in $ports; do
      [ -n "$(ss -ltnH "sport = :$port" 2>/dev/null)" ] && LEFT="$LEFT port:$port"
    done
  fi
  rm -rf "${STATE:?}/tree"
  [ ! -e "$STATE/tree" ] || LEFT="$LEFT tree"
  PROJECT_NOW="$project"
}

down_web() {
  cleanup_env
  if [ -n "$LEFT" ]; then echo "残り:$LEFT（compose project ${PROJECT_NOW:-なし}）"; return 1; fi
  echo "残りなし（compose project ${PROJECT_NOW:-なし}）"
}

# ---------------------------------------------------------------- PC の相手（design D3・D4・D6・D26（仮）。Windows Sandbox）

# 定数（design D6・D26（仮）・D29（仮））。Sandbox の外へ通す範囲は net_rules が GitHub の番地の表から組む（字面で書かない）
PC_MEMORY_MB=4096
PC_LISTEN_S=300            # 一時の口が生きる秒（確かめの後に閉じるが、閉じ損ねても自分で終わる）
PC_SERVER_PORT="$(<"$HOOK_DIR/pc/server-port.txt")" # 配る形のサーバが Sandbox の loopback で待ち受ける番号
[[ "$PC_SERVER_PORT" =~ ^[0-9]+$ ]] || { echo "NG: PC のサーバ port の設定が不正" >&2; exit 1; }
# wsb と powershell.exe は Windows 側のフォルダで呼ぶ（design D36（仮））。WSL のフォルダ（\\wsl.localhost\…）から wsb を呼ぶと、
# 起きた WindowsSandboxServer がそのフォルダの設定の見張りで再帰し、応えないまま約 14 分でスタックあふれで落ちる（2026-12-02 実測）
WIN_CWD="${TSUKAU_TEST_WIN_CWD:-/mnt/c}"

# GitHub の番地の表（api.github.com/meta）を $1 へ取る。取れなければ rc≠0
github_meta() {
  if [ -n "${TSUKAU_TEST_GITHUB_META:-}" ]; then cp "$TSUKAU_TEST_GITHUB_META" "$1" 2>/dev/null; return; fi
  curl -fsS --max-time 20 -H 'User-Agent: ashiato-tsukau' https://api.github.com/meta -o "$1" 2>/dev/null
}

# 通す外の範囲を 1 行 1 つ（CIDR）で出す: $1=GitHub の番地の表。外向きの既定を塞ぎ、ここに出す範囲だけを通す（深掘り Q8 の
# 第 2 の答え「外は GitHub だけ」。Windows のファイアウォールは塞ぐ規則が通す規則に勝つので、通す範囲を書く）。使うのは表の
# web と api だけで、表にあっても公開の番地でないもの（私用・共有の CGNAT・リンクローカル・マルチキャスト・ループバック・予約）と
# 私設網（tailscale の IPv4 と IPv6 の範囲）と私用・CGNAT・リンクローカルの範囲は落とす。字面で書かず、数から組む。通す範囲が 1 つも無ければ rc≠0
net_rules() {
  python3 -I - "$1" <<'PY'
import ipaddress, json, sys
try:
    meta = json.load(open(sys.argv[1]))
except Exception:
    sys.exit(1)
tail4 = ipaddress.ip_network(((100 << 24) | (64 << 16), 10))
tail6 = ipaddress.ip_network(((0xFD7A << 112) | (0x115C << 96) | (0xA1E0 << 80), 48))
blocked4 = [
    ipaddress.ip_network((10 << 24, 8)),
    ipaddress.ip_network(((172 << 24) | (16 << 16), 12)),
    ipaddress.ip_network(((192 << 24) | (168 << 16), 16)),
    ipaddress.ip_network(((100 << 24) | (64 << 16), 10)),
    ipaddress.ip_network(((169 << 24) | (254 << 16), 16)),
    tail4,
]
blocked6 = [
    ipaddress.ip_network((0xfc << 120, 7)),
    ipaddress.ip_network((0xfe80 << 112, 10)),
    tail6,
]
out = []
for key in ("web", "api"):
    for s in meta.get(key) or []:
        try:
            n = ipaddress.ip_network(s, strict=False)
        except ValueError:
            continue
        blocked = blocked4 if n.version == 4 else blocked6
        bad = (not n.is_global or n.is_private or n.is_link_local or n.is_multicast or n.is_loopback
               or n.is_reserved or n.is_unspecified or (n.version == 6 and n.prefixlen < 16)
               or any(n.overlaps(b) for b in blocked))
        if not bad and str(n) not in out:
            out.append(str(n))
if not out:
    sys.exit(1)
print("\n".join(out))
PY
}

# wsb の置き場（wsb_bin）は 3 つの台本で共通（review/code.md R39 の 4）
# shellcheck source=tools/tsukau/wsb-bin.sh
. "$HOOK_DIR/wsb-bin.sh"
# powershell.exe。ハーネスの PATH には Windows のフォルダが無いので、決まった置き場も見る
ps_bin() {
  local p=/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe
  if [ -n "${TSUKAU_TEST_POWERSHELL:-}" ]; then echo "$TSUKAU_TEST_POWERSHELL"; return 0; fi
  command -v powershell.exe 2>/dev/null || { [ -x "$p" ] && echo "$p"; } || true
}
wsbx() { local b="$1"; shift; (cd "$WIN_CWD" && exec "$b" "$@"); }   # wsb を Windows 側のフォルダで呼ぶ
winpath() { if [ -n "${TSUKAU_TEST_WINPATH:-}" ]; then printf '%s' "$1"; else wslpath -w "$1"; fi; }
# 動いている Sandbox の id（1 行 1 つ）。wsb list の出力から、id らしい 1 語だけの行を拾う。
# 応えなければ rc=2（wsb list は失敗しても rc=0 で Status(…) を出すので、出力でも見る）
wsb_running() {
  local out
  out="$(cd "$WIN_CWD" && timeout 60 "$1" list 2>&1)" || return 2
  ! grep -q 'Status(' <<<"$out" || return 2
  tr -d '\r' <<<"$out" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//' | grep -E '^[[:alnum:]-]{3,}$' || true
}

close_listeners() { # 一時の口を閉じる（WSL 側の待ち受けと Windows 側の powershell）
  local pid
  # 記録した starttime と合う PID だけを止める（使い回された PID を止めない。review/code.md R84）
  for pid in $(cat "$STATE/listeners.pids" 2>/dev/null); do pid_is_ours "listener.$pid" "$pid" && kill "$pid" 2>/dev/null || true; done
  : >"$STATE/listeners.pids" 2>/dev/null || true
}

# 一時の口を WSL 側に立てる: $1=宛先 $2=port。bind できなければ rc≠0
listen_wsl() {
  local ok="$STATE/listen-$2.ok"
  rm -f "$ok"
  python3 -I -c '
import socket, sys, time
addr, port, secs, ok = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
s = socket.socket(socket.AF_INET6 if ":" in addr else socket.AF_INET)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind((addr, port)); s.listen(8); s.settimeout(1)
open(ok, "w").close()
end = time.time() + secs
while time.time() < end:
    try:
        c, _ = s.accept(); c.close()
    except socket.timeout:
        pass
' "$1" "$2" "$PC_LISTEN_S" "$ok" >/dev/null 2>&1 &
  local pid=$! i
  echo "$pid" >>"$STATE/listeners.pids"; proc_start "$pid" >"$STATE/listener.$pid.start"
  for i in $(seq 1 50); do [ -f "$ok" ] && return 0; kill -0 "$pid" 2>/dev/null || return 1; sleep 0.1; done  # timing-ok: 5 秒の上限
  return 1
}

# pc の口で台本を走らせ、出力を返す。rc は台本の rc
pcrun() { "$HOOK_DIR/pc.sh" run "$@"; }
probe_val() { sed -n "s/^$1=//p" <<<"$2" | tail -1 | tr -d '\r ' ; }

# 一時の口を立てる（design D26（仮））: WSL 側でこの PC の私設網の宛先（IPv4・あれば IPv6）に、Windows 側で手元の網のアドレスと
# この PC の Sandbox 側のリンクローカル（IPv6）に待ち受ける。$1=port の起点・$2=Windows 側の出力の置き場・$3=共有のフォルダ。
# TARGETS（名前=宛先:port）・TS6・LL を組む。立てられなければ OPEN_ERR に理由を置いて rc=1
open_targets() {
  local ts="${TSUKAU_TEST_TAILSCALE:-tailscale}" ts4 port ps i winaddr
  TARGETS=(); TS6=""; LL=""; OPEN_ERR=""
  ts4="$("$ts" ip -4 2>/dev/null | head -n 1)"; TS6="$("$ts" ip -6 2>/dev/null | head -n 1)"
  [ -n "$ts4" ] || { OPEN_ERR="私設網の口を立てられない（この PC の私設網の宛先が求められない）"; return 1; }
  port="$(free_port "$1")"
  listen_wsl "$ts4" "$port" || { OPEN_ERR="私設網の口を立てられない（$ts4 で待ち受けられない）"; return 1; }
  TARGETS+=("tail4=$ts4:$port")
  if [ -n "$TS6" ]; then
    port="$(free_port $((port + 1)))"
    listen_wsl "$TS6" "$port" || { OPEN_ERR="私設網の口を立てられない（IPv6 で待ち受けられない）"; return 1; }
    TARGETS+=("tail6=[$TS6]:$port")
  fi
  port="$(free_port $((port + 1)))"; ps="$(ps_bin)"
  [ -n "$ps" ] || { OPEN_ERR="手元の網の口を立てられない（powershell.exe が見つからない）"; return 1; }
  (cd "$WIN_CWD" && exec "$ps" -NoProfile -ExecutionPolicy Bypass -File "$(winpath "$3/pc/listen.ps1")" "$port" "$PC_LISTEN_S") >"$2" 2>&1 &
  local lpid=$!
  echo "$lpid" >>"$STATE/listeners.pids"; proc_start "$lpid" >"$STATE/listener.$lpid.start"
  for i in $(seq 1 100); do
    grep -q '^ADDR=' "$2" 2>/dev/null && break
    kill -0 "$lpid" 2>/dev/null || break
    sleep 0.2  # timing-ok: 20 秒の上限
  done
  sleep 0.2  # timing-ok: ADDR= の次の LL= の行を待つ
  winaddr="$(tr -d '\r' <"$2" 2>/dev/null | sed -n 's/^ADDR=//p' | head -n 1)"
  [ -n "$winaddr" ] || { OPEN_ERR="手元の網の口を立てられない（Windows 側で待ち受けられない: $(tr -d '\r' <"$2" 2>/dev/null | tail -n 2 | tr '\n' ' ')）"; return 1; }
  TARGETS+=("lan=$winaddr:$port")
  LL="$(tr -d '\r' <"$2" 2>/dev/null | sed -n 's/^LL=//p' | head -n 1)"
  [ -z "$LL" ] || TARGETS+=("ll=[$LL]:$port")
}

# 確かめを 1 回走らせ、出力を PROBE_OUT に置く: $1=段。私設網の IPv6 が「道が無い」（unreachable）なら、Sandbox の中に
# その宛先だけへの一時の道（Windows 側のリンクローカル経由）を足して当て直す（design D26（仮）。Sandbox の IPv6 はリンクローカルだけ）。
# 足した道は ROUTE6 に残し、drop_route6 で外す
probe_all() {
  local o
  PROBE_OUT="$(pcrun System probe.ps1 "$1" "${TARGETS[@]}")" || true
  if [ -n "$TS6" ] && [ -z "$ROUTE6" ] && [ -n "$LL" ] && [ "$(probe_val tail6 "$PROBE_OUT")" = unreachable ]; then
    o="$(pcrun System route6.ps1 add "$TS6" "$LL")" || true
    if [ "$(probe_val route6 "$o")" = added ]; then
      ROUTE6="$TS6"
      PROBE_OUT="$(pcrun System probe.ps1 "$1" "${TARGETS[@]}")" || true
    fi
  fi
  printf '== %s\n%s\n' "$1" "$PROBE_OUT" >>"$STATE/probe.log"
}
drop_route6() { [ -z "$ROUTE6" ] || pcrun System route6.ps1 del "$ROUTE6" >/dev/null 2>&1 || true; ROUTE6=""; }

# 塞ぐ前: どの口にも届く（つながる）。一時の道を足した私設網の IPv6 は、Sandbox の外へ出る（時間切れか、つながる）ことを見る。
# 合わなければ PRE_ERR に理由を置いて rc=1
pre_reached_all() {
  local t name v
  for t in "${TARGETS[@]}"; do
    name="${t%%=*}"; v="$(probe_val "$name" "$PROBE_OUT")"
    if [ "$name" = tail6 ] && [ -n "$ROUTE6" ]; then
      case "$v" in timeout | connected) ;; *) PRE_ERR="一時の道を足しても私設網の IPv6 の口（tail6）へ Sandbox の外に出ない（$v）"; return 1 ;; esac
    elif [ "$v" != connected ]; then
      if [ "$name" = tail6 ] && [ "$v" = unreachable ]; then PRE_ERR="私設網の IPv6 の口（tail6）への道が無く、一時の道も足せない（Windows 側のリンクローカル: ${LL:-無し}）"
      else PRE_ERR="塞ぐ前に一時の口（$name）に届かない（$v）"; fi
      return 1
    fi
  done
}

# 塞いだ後の出力 $1 で、どれかの口が塞がれていない（時間切れ・届かない・拒否でない）か。一時の道を足した私設網の IPv6 は、
# 道があるので「届かない」にはならず、ファイアウォールが拒む（blocked）ことまで見る
reached_any() {
  local t s
  for t in "${TARGETS[@]}"; do
    s="$(probe_val "${t%%=*}" "$1")"
    if [ "${t%%=*}" = tail6 ] && [ -n "$ROUTE6" ]; then [ "$s" = blocked ] || return 0
    else case "$s" in timeout | unreachable | blocked) ;; *) return 0 ;; esac; fi
  done
  return 1
}

up_pc() {
  local wsb running before_start rrc sha zips share zipdir cfg out id candidate pw net="塞いだ" why="" ranges=() meta new_ids=()
  local servers collectors
  export TSUKAU_STATE="$STATE"
  ROUTE6=""
  trap 'drop_route6 2>/dev/null; close_listeners' EXIT
  wsb="$(wsb_bin)"; [ -n "$wsb" ] || unavailable "wsb（Windows Sandbox の命令）が無い"
  rrc=0; running="$(wsb_running "$wsb")" || rrc=$?
  [ "$rrc" = 0 ] || unavailable "Sandbox の係（wsb list）が応えない。動いている Sandbox を確かめられないので立てない"
  [ -z "$running" ] || unavailable "別の Sandbox が動いている（待たない。録画・本人・手で呼んだ席と取り合わない）"
  before_start="$running"

  sha="$(git -C "$REPO" rev-parse HEAD)" || unavailable "--repo の HEAD を読めない"
  zips="${ASHIATO_TSUKAU_PC_ZIPS:-$REPO/dist/tsukau-pc/$sha}"
  servers=("$zips"/ashiato-server-*-windows-x86_64.zip); collectors=("$zips"/ashiato-collector-windows-*.zip)
  { [ -f "${servers[0]}" ] && [ -f "${collectors[0]}" ]; } ||
    unavailable "配る zip（サーバと PC の収集アプリ）が $zips に無い。tools/tsukau/build-pc.sh で組む"

  # 共有のフォルダ 2 つ（Sandbox から見える本物の置き場に置く）: zip は読むだけ・やり取りは書ける
  share="${TSUKAU_TEST_SHARE_ROOT:-/mnt/c/dev/ashiato2-tsukau-run}/$(date +%Y%m%d%H%M%S)-$$"; zipdir="$share-zips"
  mkdir -p "$share/in" "$share/out" "$share/pc" "$zipdir" || unavailable "共有のフォルダを作れない: $share"
  echo "$share" >"$STATE/share-dir"; echo "$zipdir" >"$STATE/zips-dir"
  cp "${servers[0]}" "${collectors[0]}" "$zipdir/" && cp "$HOOK_DIR"/pc/*.ps1 "$HOOK_DIR/pc/server-port.txt" "$share/pc/" || unavailable "zip と台本を共有のフォルダへ写せない"

  # 通す外の範囲（GitHub の番地の表から。取れなければ外向きを全部塞ぐ側に倒す。design D29（仮））
  meta="$STATE/github-meta.json"
  if github_meta "$meta" && mapfile -t ranges < <(net_rules "$meta") && [ "${#ranges[@]}" -gt 0 ]; then
    printf '%s\n' "${ranges[@]}" >"$share/in/ranges.txt"
  else
    ranges=(); why="GitHub の番地の表を取れなかったので、外向きを全部塞いだ。"
  fi

  # 既定は網を切らず（.wsb に網の要素を書かない）、起こしてから塞ぐ。TSUKAU_PC_NETWORKING=Disable のときだけ網の要素を書いて切る（CH46 の Sandbox の試験）
  cfg="<Configuration>
  <MemoryInMB>$PC_MEMORY_MB</MemoryInMB>
  ${TSUKAU_PC_NETWORKING:+<Networking>$TSUKAU_PC_NETWORKING</Networking>}
  <MappedFolders>
    <MappedFolder><HostFolder>$(winpath "$zipdir")</HostFolder><SandboxFolder>C:\\tsukau\\zips</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder>
    <MappedFolder><HostFolder>$(winpath "$share")</HostFolder><SandboxFolder>C:\\tsukau\\share</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder>
  </MappedFolders>
</Configuration>"
  out="$(wsbx "$wsb" start --config "$cfg" 2>&1)" || unavailable "Sandbox を起こせない: $(tail -n 1 <<<"$out")"
  # id を読めない回でも、start が成功した事実と前の一覧を残す。down は未知の
  # Sandbox を止めず、残りとして報告する（他人の Sandbox を触らないため）。
  printf '%s\n' "$before_start" >"$STATE/sandbox-before"; : >"$STATE/sandbox-started"
  id="$(sed -n 's/.*[Ii][Dd]:[[:space:]]*\([[:alnum:]-]\{3,\}\).*/\1/p' <<<"$out" | tail -n 1)"
  if [ -z "$id" ]; then
    rrc=0; running="$(wsb_running "$wsb")" || rrc=$?
    [ "$rrc" = 0 ] || unavailable "起こした後の Sandbox の係（wsb list）が応えない。自分の id を読めないので触らない"
    while IFS= read -r candidate; do
      [ -z "$candidate" ] || grep -qxF "$candidate" <<<"$before_start" || new_ids+=("$candidate")
    done <<<"$running"
    [ "${#new_ids[@]}" = 1 ] && id="${new_ids[0]}"
  fi
  [ -n "$id" ] || unavailable "起こした Sandbox の id を読めない: $(tr -d '\r' <<<"$out" | tail -n 1)"
  echo "$id" >"$STATE/sandbox-id"

  if [ "${TSUKAU_PC_NETWORKING:-}" != Disable ]; then
    # 一時の口と塞ぐ前の確かめ: Sandbox の中から全部の口につながる（届かなければ、確かめられない。design D26（仮））
    open_targets 47200 "$STATE/listen-win.out" "$share" || unavailable "$OPEN_ERR"
    probe_all pre
    pre_reached_all || unavailable "$PRE_ERR。確かめられないので何も入れない"
  fi

  # 塞ぐ: 既定の「Container: allow outbound」（Sandbox を起こすたびに Windows が足す、何でも通す規則）を切り、外向きの既定を塞ぎ、
  # 外の範囲（GitHub）と既定のゲートウェイの 53 番だけ通す。塞いだ後の同じ口はファイアウォールに拒まれるはず
  if [ "${TSUKAU_PC_NETWORKING:-}" = Disable ]; then
    net="網を切った"
  elif [ "${#ranges[@]}" -gt 0 ]; then
    out="$(pcrun System block.ps1 allow-external)" || unavailable "Sandbox の中のファイアウォールを塞げない: $(tail -n 2 <<<"$out" | tr '\n' ' ')"
    [ "$(probe_val mode "$out")" = allow-external ] || unavailable "ファイアウォールを塞いだ印（mode=allow-external）が無い"
    [ "$(probe_val outbound-allow "$out")" = off ] || unavailable "Container: allow outbound を含む tsukau 以外の外向き Allow 規則を切れた印（outbound-allow=off）が無い"
    probe_all post; out="$PROBE_OUT"
    if reached_any "$out"; then
      # 塞げていない: 外向きを全部塞いで確かめ直す。
      out="$(pcrun System block.ps1 all)" || unavailable "外向きを全部塞ぐ台本が落ちた"
      [ "$(probe_val mode "$out")" = all ] || unavailable "全部塞いだ印（mode=all）が無い"
      [ "$(probe_val outbound-allow "$out")" = off ] || unavailable "Container: allow outbound を含む tsukau 以外の外向き Allow 規則を切れた印（outbound-allow=off）が無い"
      probe_all full; out="$PROBE_OUT"
      reached_any "$out" && unavailable "外向きを全部塞いでも私設網か手元の網に届く。何も入れない"
      net="全部塞いだ"
    elif [ "$(probe_val ext "$out")" != reach ]; then
      net="外に届かない"
    fi
  else
    # 塞げていない（か、外の範囲が無い）: 網を切る側に倒す。外を通す規則も置かず、全部塞いで確かめ直す
    out="$(pcrun System block.ps1 all)" || unavailable "外向きを全部塞ぐ台本が落ちた"
    [ "$(probe_val mode "$out")" = all ] || unavailable "全部塞いだ印（mode=all）が無い"
    [ "$(probe_val outbound-allow "$out")" = off ] || unavailable "Container: allow outbound を含む tsukau 以外の外向き Allow 規則を切れた印（outbound-allow=off）が無い"
    probe_all full; out="$PROBE_OUT"
    if reached_any "$out"; then unavailable "外向きを全部塞いでも私設網か手元の網の口に届く。何も入れない"; fi
    net="外に届かない"
  fi
  drop_route6
  close_listeners

  # 入れる: その場の乱数の合言葉で、サーバを（--repo の .env は読まない。合言葉は共有のフォルダを通して渡し、台本が読んで消す）
  pw="$(openssl rand -hex 24)"
  # 共有のフォルダは drvfs（/mnt/c）の上なので umask は効かない（権限は Windows の ACL が決める。review/code.md R39 の 2）。
  # 守りは中身の側に置く: この回だけの乱数（本人の合言葉ではない）で、台本が読んだらすぐ消し、こちらも成否に依らず消す
  printf '%s\n' "$pw" >"$share/in/pw.txt"
  pcrun System install-server.ps1 >"$STATE/install.out" 2>&1 && grep -q '^server=ok' "$STATE/install.out" || { rm -f "$share/in/pw.txt"; tail -n 3 "$STATE/install.out" >&2; unavailable "サーバを入れられない（$STATE/install.out）"; }
  rm -f "$share/in/pw.txt"

  # 窓を本人のデスクトップに開く → 利用者のセッションで PC の収集アプリを起こす
  (cd "$WIN_CWD" && exec "$wsb" connect --id "$id") >"$STATE/connect.log" 2>&1 &
  echo $! >"$STATE/connect.pid"; proc_start "$!" >"$STATE/connect.start"
  sleep "${TSUKAU_TEST_CONNECT_WAIT:-5}"  # timing-ok: 窓が開くまでの待ち
  # 利用者のセッションは connect の後にでき、決め打ちの 5 秒では間に合わない回がある（2026-12-12 の 8.1 の実測: ExistingLogin の
  # exec が台本を走らせずに空で返り、収集アプリを起こせなかった）。副作用の無い台本が応えるまで待ってから起こす
  local tries
  for tries in $(seq 1 "${TSUKAU_TEST_SESSION_TRIES:-30}"); do
    pcrun ExistingLogin session.ps1 2>/dev/null | grep -q '^session=ready' && break
    [ "$tries" -lt "${TSUKAU_TEST_SESSION_TRIES:-30}" ] || unavailable "利用者のセッションが応えない（connect から ${TSUKAU_TEST_SESSION_TRIES:-30} 回試した）"
    sleep "${TSUKAU_TEST_CONNECT_WAIT:-4}"  # timing-ok: セッションができるまでの待ち（既定で約 2 分の上限）
  done
  pcrun ExistingLogin start-collector.ps1 >"$STATE/collector.out" 2>&1 && grep -q '^collector=running' "$STATE/collector.out" || { tail -n 3 "$STATE/collector.out" >&2; unavailable "PC の収集アプリを起こせない（$STATE/collector.out）"; }

  local pcsh="$HOOK_DIR/pc.sh" note_net
  case "$net" in
    塞いだ) note_net="この Sandbox から外へつながるのは GitHub（配る形の更新の確かめと取り寄せ）だけで、私設網と手元の網とほかの外のサイトは塞いである（塞ぐ前は届き、塞いだ後はファイアウォールに拒まれることを確かめてから入れた）。外のサイトは開けない前提で使う。" ;;
    全部塞いだ) note_net="塞いだ後も私設網か手元の網に届いたので、外向きを全部塞いだ（GitHub にも届かない）。私設網と手元の網は塞いである。" ;;
    *) note_net="私設網と手元の網は塞いである。${why}外に届かなかった（api.github.com に HTTPS で届かない）。外のサイトは開けない前提で使う。" ;;
  esac
  ( umask 077
    cat >"$STATE/guide.md" <<EOF2
# PC の相手（使ってみる席）

配る形のサーバと PC の収集アプリを、まっさらな Windows Sandbox に入れて立てた。窓は本人のデスクトップに開いてある。
本人のサーバ・本人の記録には触っていない。立てたコミット: \`$sha\`

## 網の様子

$note_net

## Sandbox の中を触る

Sandbox の中のコマンドは、利用者のセッションで走り、出力がこちらの標準出力に返る。

    TSUKAU_STATE=$STATE $pcsh exec 'Get-Process ashiato*'
    TSUKAU_STATE=$STATE $pcsh shot "\$TSUKAU_EVIDENCE"      # Sandbox の画面の写しを \$TSUKAU_EVIDENCE/screen.png へ

## 画面を操作する（押す・打つ）

専用の口は無い。\`tools/tsukau/pc.sh exec\` から PowerShell の UI Automation と SendKeys で行う。

    # 窓を探す
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    \$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, '<窓の名前>')
    \$w = [System.Windows.Automation.AutomationElement]::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children, \$cond)
    # ボタンを押す
    \$b = \$w.FindFirst([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, '<ボタンの名前>')))
    \$b.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    # 文字を打つ（前景の窓へ）
    Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('abc{ENTER}')

## 中の様子

- サーバ: Sandbox の中の http://127.0.0.1:$PC_SERVER_PORT/（loopback。画面の合言葉はこの回だけの乱数: \`$pw\`）
- サービス: \`ashiato-db\`・\`ashiato-server\`・\`ashiato-updater\`（\`Get-Service ashiato*\`）
- ログ: サービス \`C:\\ProgramData\\ashiato\\logs\`・更新係 \`C:\\ProgramData\\ashiato-updater\`・PC の収集アプリ \`%APPDATA%\\ashiato\\collector.log\`
  （片付けでこれらを \`\$TSUKAU_EVIDENCE/pc-logs/\` へ写す。Sandbox は閉じると中身ごと消える）
- 設定: \`C:\\ProgramData\\ashiato\\settings\\server.json\`（この回の乱数の秘密だけ。本人のものではない）

## 触らない

- ファイアウォールの規則（塞いだ規則を外さない・足さない）
- 本人のサーバ・本人の PC の配布版 \`C:\\ProgramData\\ashiato\`（この PC の側。Sandbox の中の同じ名前の置き場はこの回のもの）
- 確認バッチの DB・main の checkout の \`.env\`（読まない・書かない）
- 本人が起こした Sandbox（この回で起こした 1 つだけを触る）
EOF2
  )
  put_ready "GUIDE=$STATE/guide.md" "INFO_COMMIT=$sha" "INFO_NET=$net"
}

down_pc() {
  local wsb id share zipdir ev left="" pid running rrc=0 candidate new_ids=()
  export TSUKAU_STATE="$STATE"
  wsb="$(wsb_bin)"
  close_listeners
  id="$(cat "$STATE/sandbox-id" 2>/dev/null)" || id=""
  share="$(cat "$STATE/share-dir" 2>/dev/null)" || share=""
  zipdir="$(cat "$STATE/zips-dir" 2>/dev/null)" || zipdir=""
  ev="${TSUKAU_EVIDENCE:-$STATE/evidence}/pc-logs"
  if [ -f "$STATE/sandbox-started" ] && [ -z "$id" ]; then
    if [ -z "$wsb" ]; then left="$left sandbox:unknown（wsb無し）"
    else
      running="$(wsb_running "$wsb")" || rrc=$?
      if [ "$rrc" != 0 ]; then left="$left sandbox:unknown（wsb-list）"
      else
        while IFS= read -r candidate; do [ -z "$candidate" ] || grep -qxF "$candidate" "$STATE/sandbox-before" 2>/dev/null || new_ids+=("$candidate"); done <<<"$running"
        # start は成功したのに ID を確定できなかった。まだ list に現れない
        # Sandbox もあり得るので、一覧の差分が空でも「残りなし」とは言わない。
        if [ "${#new_ids[@]}" = 0 ]; then left="$left sandbox:unknown"
        else left="$left sandbox:unknown(${new_ids[*]})"; fi
      fi
    fi
  elif [ -n "$id" ] && [ -z "$wsb" ]; then
    left="$left wsb無し（sandbox:$id を止められない）"
  elif [ -n "$id" ]; then
    # 止める前に、Sandbox の中のログを共有のフォルダへ写させ、証拠の置き場へ写す（design D3）。
    # 写しは短い上限で打ち切る。pc.sh の既定（900 秒）のままだと、席の down の上限（down_timeout_s、
    # 既定 300 秒）の方が先に来て、wsb stop に届かずに Sandbox が残る（review/code.md R81）
    TSUKAU_PC_EXEC_LIMIT_S="${TSUKAU_TEST_PC_DOWN_LOG_S:-120}" pcrun System collect-logs.ps1 >/dev/null 2>&1 || true
    mkdir -p "$ev"
    if [ -d "$share/logs" ]; then cp -a "$share/logs/." "$ev/" || left="$left ログを写せない"
    else echo "Sandbox の中のログを写せなかった（共有のフォルダに logs が無い）" >"$ev/NOT-COPIED.txt"; fi
    # connect は up の group にいて、席の後の kill_group で先に死んでいることが多い。PID の使い回しに備えて starttime を照合する（R84）
    pid="$(cat "$STATE/connect.pid" 2>/dev/null)" && [ -n "$pid" ] && pid_is_ours connect "$pid" && kill "$pid" 2>/dev/null || true
    wsbx "$wsb" stop --id "$id" >/dev/null 2>&1 || true
    running="$(wsb_running "$wsb")" || rrc=$?
    if [ "$rrc" != 0 ]; then left="$left wsb-list（動いているか確かめられない）"
    elif grep -qxF "$id" <<<"$running"; then left="$left sandbox:$id"; fi
  fi
  if [ -z "$left" ] && [ -n "$share" ]; then rm -rf "$share" "$zipdir" 2>/dev/null; fi
  [ -z "$share" ] || [ ! -e "$share" ] || left="$left share"
  if [ -n "$left" ]; then echo "残り:$left"; return 1; fi
  echo "残りなし（Sandbox ${id:-なし}）"
}

# ---------------------------------------------------------------- 携帯の相手（design D22（仮）・D25・D30（仮）・D31・D32・D35（仮）。専用のエミュレータ）

# 定数（design D22（仮）・D30（仮）・D31）。ホストの loopback の別名の宛先は、字面で書かず数から組む
PHONE_AVD=ashiato-tsukau-api35
PHONE_IMAGE="system-images;android-35;google_apis;x86_64"
PHONE_DEVICE_PORT=18787                      # 端末の中で APK がサーバと話す番号（adb reverse でその回のサーバの API の port へ渡す）
PHONE_TRIES="${TSUKAU_TEST_TRIES:-5}"        # 確かめの回数（2 秒ごと）
# 切る前に端末の網が立つのを待つ回数（2 秒ごと）。起動の完了（sys.boot_completed）の後も網はしばらく立たない回がある
# （2026-12-12 の回 1・2026-12-15 の 14.1 の回 3 が 5 回 ≒ 25 秒で届かず UNAVAILABLE。review/code.md R62）
PHONE_NET_TRIES="${TSUKAU_TEST_PHONE_NET_TRIES:-45}"
PHONE_KILL_WAIT="${TSUKAU_TEST_KILL_WAIT:-30}"   # emu kill の後、エミュレータが終わるのを待つ秒
PHONE_PACKAGE=dev.ashiato.collector
phone_alias() { printf '%d.%d.%d.%d' 10 0 2 2; }

UNSHARE="${TSUKAU_TEST_UNSHARE:-unshare}"
NSENTER="${TSUKAU_TEST_NSENTER:-nsenter}"
SOCAT="${TSUKAU_TEST_SOCAT:-socat}"
PS_BIN="${TSUKAU_TEST_PS:-ps}"

# 箱（網を持たない名前空間）に入って命令を呼ぶ。BOX_PID が箱を持つプロセス
box_run() { "$NSENTER" --preserve-credentials --user --net --target "$BOX_PID" env TMPDIR="$STATE/tmp" "$@"; }
# 箱の中の adb。引数は呼ぶ側が -s <serial> を付ける（devices のほかは全部 -s。ほかの端末を名指さない）
box_adb() { box_run timeout "${ADB_T:-60}" "$ANDROID_HOME/platform-tools/adb" "$@"; }
box_alive() { # 生きている（終わって回収を待つ zombie は数えない）
  local stat
  [ -n "${BOX_PID:-}" ] && kill -0 "$BOX_PID" 2>/dev/null || return 1
  stat="$(ps -o stat= -p "$BOX_PID" 2>/dev/null)"
  [[ "$stat" != Z* ]]
}

# 専用の AVD のエミュレータのプロセスがあるか（引数に -avd <AVD> を語として含むもの。ほかの端末に adb で問わない）
avd_running() {
  "$PS_BIN" -eo pid,args 2>/dev/null | awk -v a="$PHONE_AVD" '{ for (i = 1; i < NF; i++) if ($i == "-avd" && $(i + 1) == a) f = 1 } END { exit f ? 0 : 1 }'
}

# 箱の中の網の一覧（ip -o link）に loopback のほかがあれば、その名前を出す
box_other_links() {
  local ip links
  ip="$(command -v ip || ls /usr/sbin/ip /sbin/ip 2>/dev/null | head -n 1)"; [ -n "$ip" ] || return 2
  box_run "$ip" link set lo up >/dev/null 2>&1 || return 2
  links="$(box_run "$ip" -o link 2>/dev/null)" || return 2
  awk -F': ' '{ n = $2; sub(/@.*/, "", n); if (n != "" && n != "lo") print n }' <<<"$links"
}

# 端末の中から、ホストの loopback の別名の宛先のその回のサーバの port に届くか
phone_reaches_host() {
  local out
  out="$(box_adb -s "$SERIAL" shell "(sleep 1) | toybox nc -w 3 $(phone_alias) $API_PORT >/dev/null 2>&1; echo reach=\$?" 2>/dev/null | tr -d '\r')"
  [ "$(sed -n 's/^reach=//p' <<<"$out" | tail -n 1)" = 0 ]
}
phone_default_network() {
  box_adb -s "$SERIAL" shell dumpsys connectivity 2>/dev/null | tr -d '\r' | sed -n 's/^[[:space:]]*Active default network:[[:space:]]*//p' | head -n 1
}
# 端末の中の 18787 で、その回のサーバが応えるか（送った直後に標準入力を閉じると、箱の中の reverse の道で応答が返らない。2 秒開けておく。Task 10 の実測）
phone_server_answers() {
  local out
  out="$(box_adb -s "$SERIAL" shell "(printf 'GET /healthz HTTP/1.0\\r\\n\\r\\n'; sleep 2) | toybox nc -w 5 127.0.0.1 $PHONE_DEVICE_PORT" 2>/dev/null | tr -d '\r')"
  grep -q '^HTTP/[0-9.]* 200' <<<"$out"
}

# BOX_PID がいまも up の作った箱か（作ったときの網の名前空間を <state>/box.ns に残してある）。PID が使い回されて
# 別の名前空間（docker のコンテナなど）のプロセスになっていれば偽（review/code.md R38 の 7）。box.ns が無い（作る途中・古い state）なら偽
box_is_ours() {
  local want
  want="$(cat "$STATE/box.ns" 2>/dev/null)" || return 1
  [ -n "$want" ] && [ "$(readlink "/proc/$BOX_PID/ns/net" 2>/dev/null)" = "$want" ]
}

# 生きていて、いまも自分の箱。box.ns を書く前に落ちた回は、PID と starttime が一致するときだけ
# 自分の箱として片付ける。box.ns があれば名前空間も照合し、PID の使い回しで他者を止めない。
box_mine_alive() {
  box_alive && pid_is_ours box "$BOX_PID" || return 1
  [ -e "$STATE/box.ns" ] || return 0
  box_is_ours
}

# 箱の中のプロセス（箱の名前空間を共有するもの）を止める。箱が自分と同じ網の名前空間なら（箱になっていない）何もしない。
# BOX_PID が使い回されて別の名前空間を指していれば、無関係のプロセスを止めないよう何もしない（review/code.md R38 の 7）
box_sweep() {
  local ns mine d pid
  box_is_ours || return 0
  ns="$(readlink "/proc/$BOX_PID/ns/net" 2>/dev/null)" || return 0
  mine="$(readlink /proc/$$/ns/net 2>/dev/null)"
  [ -n "$ns" ] && [ "$ns" != "$mine" ] || return 0
  for d in /proc/[0-9]*; do
    pid="${d#/proc/}"; [ "$pid" != "$$" ] || continue
    [ "$(readlink "$d/ns/net" 2>/dev/null)" = "$ns" ] && kill -TERM "$pid" 2>/dev/null
  done
  sleep 1  # timing-ok: TERM が効くのを待つ
  for d in /proc/[0-9]*; do
    pid="${d#/proc/}"; [ "$pid" != "$$" ] || continue
    [ "$(readlink "$d/ns/net" 2>/dev/null)" = "$ns" ] && kill -KILL "$pid" 2>/dev/null
  done
  return 0
}

up_android() {
  local avdm java apk tok uid port i links others node out pkg api
  export TSUKAU_STATE="$STATE"
  rm -f "$STATE/serial"

  # 1) KVM → SDK・JDK → 同じ AVD のエミュレータ（何も起こさず断る。待たない）
  export ASHIATO_KVM_DEVICE="${TSUKAU_TEST_KVM:-${ASHIATO_KVM_DEVICE:-/dev/kvm}}"
  emu_check_kvm 2>/dev/null || unavailable "/dev/kvm を読み書きで開けない（$ASHIATO_KVM_DEVICE）。エミュレータを起こさない"
  avdm="${ANDROID_HOME:-}/cmdline-tools/latest/bin/avdmanager"
  { [ -n "${ANDROID_HOME:-}" ] && [ -x "$ANDROID_HOME/emulator/emulator" ] && [ -x "$ANDROID_HOME/platform-tools/adb" ] && [ -x "$avdm" ]; } ||
    unavailable "エミュレータか SDK が無い（\$ANDROID_HOME の下の emulator・platform-tools/adb・cmdline-tools/latest/bin/avdmanager）"
  if [ -n "${TSUKAU_TEST_JAVA:-}" ]; then java="$TSUKAU_TEST_JAVA"
  else java="${JAVA_HOME:+$JAVA_HOME/bin/java}"; [ -x "$java" ] || java="$(command -v java 2>/dev/null)"; fi
  [ -n "$java" ] && [ -x "$java" ] || unavailable "JDK（java）が無い"
  if avd_running; then unavailable "専用の AVD（$PHONE_AVD）のエミュレータがもう動いている（待たない）"; fi

  # 2) 網を持たない箱（その回の環境も APK も作る前に。作れなければ何も作らずに断る）
  command -v "$UNSHARE" >/dev/null 2>&1 && command -v "$NSENTER" >/dev/null 2>&1 || unavailable "箱を作る道具（unshare・nsenter）が無い"
  command -v "$SOCAT" >/dev/null 2>&1 || unavailable "橋を渡す道具（socat）が無い"
  rm -f "$STATE/box.up" "$STATE/box.pid"
  mkdir -p "$STATE/tmp"
  # 箱とエミュレータは up と別の session に置く。席の後に tsukau.py が up の process group を止めても残り、
  # down が端末のログを写してから止める（review/code.md R80）。背景の子は group の頭でないので setsid は exec する（$! が箱）
  # 箱の sleep は argv[0] を ashiato-tsukau-box にする。席が KILL で終わって down に届かず箱だけが残った回も、
  # verify-batch.sh の snap が「片付けに残りがある」に数えられる（review/code.md R85）
  setsid "$UNSHARE" --user --map-root-user --net bash -c 'touch "$1" && exec -a ashiato-tsukau-box sleep infinity' _ "$STATE/box.up" >/dev/null 2>&1 &
  BOX_PID=$!; echo "$BOX_PID" >"$STATE/box.pid"; proc_start "$BOX_PID" >"$STATE/box.start"
  for i in $(seq 1 100); do [ -f "$STATE/box.up" ] && break; kill -0 "$BOX_PID" 2>/dev/null || break; sleep 0.1; done  # timing-ok: 10 秒の上限
  { [ -f "$STATE/box.up" ] && box_alive; } || unavailable "網を持たない箱を作れない（unshare --user --map-root-user --net）"
  # Write atomically: an empty box.ns would make cleanup treat our live box as
  # someone else's and silently leave it running.
  box_ns="$(readlink "/proc/$BOX_PID/ns/net" 2>/dev/null)" || unavailable "箱の網の名前空間を読めない"
  [ -n "$box_ns" ] || unavailable "箱の網の名前空間が空"
  printf '%s\n' "$box_ns" >"$STATE/box.ns.tmp" && mv "$STATE/box.ns.tmp" "$STATE/box.ns"
  others="$(box_other_links)"; i=$?
  [ "$i" = 0 ] || unavailable "箱の中で loopback を上げられないか、網の一覧を読めない"
  [ -z "$others" ] || unavailable "箱に loopback のほかの網がある（$(tr '\n' ' ' <<<"$others")）。エミュレータを起こさない"
  [ "${#STATE}" -le 95 ] || unavailable "<state> の場所が長すぎて、橋のソケットを置けない"

  # 3) その回の専用の環境（画面の相手と同じ形）→ その木でその回のサーバ向けの debug の APK
  stack_up
  api="$API_PORT"
  tok="$(sed -n 's/^API_TOKEN=//p' "$TREE/.env")"; uid="$(sed -n 's/^ASHIATO_USER_ID=//p' "$TREE/.env")"
  if [ -n "${TSUKAU_TEST_GRADLEW:-}" ]; then mkdir -p "$TREE/collector-android" && cp "$TSUKAU_TEST_GRADLEW" "$TREE/collector-android/gradlew" && chmod +x "$TREE/collector-android/gradlew"; fi
  echo "== 携帯の APK を組む（接続先 http://127.0.0.1:$PHONE_DEVICE_PORT）"
  # 資格情報は -P で渡す（local.properties は ~/.gradle/gradle.properties の本人の値に負ける）。組み立ての間だけ ps に見える（design D30（仮））
  (cd "$TREE" && ./collector-android/gradlew -q --no-daemon -p collector-android :app:assembleDebug \
      -Pashiato.baseUrl="http://127.0.0.1:$PHONE_DEVICE_PORT" -Pashiato.apiToken="$tok" -Pashiato.userId="$uid") >"$STATE/build-apk.log" 2>&1 ||
    { tail -n 5 "$STATE/build-apk.log" >&2; unavailable "携帯の APK を組めない（$STATE/build-apk.log）"; }
  apk="$TREE/collector-android/app/build/outputs/apk/debug/app-debug.apk"
  [ -f "$apk" ] || unavailable "APK の組み立てに app-debug.apk が無い"

  # 4) AVD（無ければ作る）
  if ! "$avdm" list avd -c 2>/dev/null | grep -qx "$PHONE_AVD"; then
    echo "== AVD $PHONE_AVD を作る"
    echo no | "$avdm" create avd -n "$PHONE_AVD" -k "$PHONE_IMAGE" -d pixel_6 >"$STATE/avd-create.log" 2>&1 || unavailable "AVD を作れない（$STATE/avd-create.log）"
  fi

  # 5) 橋（箱の外で <state> のソケットからその回のサーバの API の port へ、箱の中で loopback のその port からソケットへ）
  rm -f "$STATE/bridge.sock"
  "$SOCAT" "UNIX-LISTEN:$STATE/bridge.sock,fork,mode=600" "TCP:127.0.0.1:$api" >"$STATE/socat-out.log" 2>&1 &
  echo $! >"$STATE/socat.pids"; proc_start "$!" >"$STATE/socat.$!.start"
  "$NSENTER" --preserve-credentials --user --net --target "$BOX_PID" "$SOCAT" "TCP-LISTEN:$api,bind=127.0.0.1,fork,reuseaddr" "UNIX-CONNECT:$STATE/bridge.sock" >"$STATE/socat-in.log" 2>&1 &
  echo $! >>"$STATE/socat.pids"; proc_start "$!" >"$STATE/socat.$!.start"
  sleep 0.5  # timing-ok: 橋の待ち受けが落ちていないかを見るまでの待ち
  for i in $(cat "$STATE/socat.pids"); do kill -0 "$i" 2>/dev/null || unavailable "橋を渡せない（socat が止まった: $STATE/socat-*.log）"; done

  # 6) 箱の中でエミュレータ（空いている偶数の port・画面なし・前のデータを消す）→ 起動を待つ
  port="${TSUKAU_TEST_EMU_PORT:-5554}"
  # エミュレータは箱の中で待ち受けるので、空きも箱の中で見る（ホストの ss では意味が無い。review/code.md R38 の 8）
  while [ -n "$(box_run ss -ltnH "sport = :$port" 2>/dev/null)" ] || [ -n "$(box_run ss -ltnH "sport = :$((port + 1))" 2>/dev/null)" ]; do port=$((port + 2)); done
  SERIAL="emulator-$port"; echo "$SERIAL" >"$STATE/serial"
  rm -f "$STATE/emu.pid" "$STATE/emu.start"
  # emu.start と emu.pid は起こした直後に emu_start が書く。起動の待ちの途中で up が止められても、down が
  # starttime で自分のエミュレータと確かめて止められる（review/code.md R82）
  box_run env EMU_LOG="$STATE/emulator.log" EMU_RECORD="$STATE/emu" EMU_OWN_SESSION=1 bash -c '
    . "$1" || exit 1
    avd="$2"; port="$3"
    emu_start "$avd" -port "$port" -no-window -wipe-data -no-snapshot-save -no-boot-anim -noaudio -gpu swiftshader_indirect
    emu_wait_boot "emulator-$port"
  ' _ "$HOOK_DIR/../emulator-start.sh" "$PHONE_AVD" "$port" >"$STATE/emu-start.out" 2>&1 ||
    { tail -n 5 "$STATE/emu-start.out" >&2; unavailable "エミュレータが起動しない（$STATE/emu-start.out・$STATE/emulator.log）"; }
  EMU_PID="$(cat "$STATE/emu.pid")"; EMU_START="$(cat "$STATE/emu.start")"

  # 7) 切る前の確かめ（届く）→ 網を切る → 切った後の確かめ（既定のネットワークが無い・届かない）
  node=no
  local net_tries=0 remaining
  for i in $(seq 1 "$PHONE_NET_TRIES"); do
    # 起動待ちと同じく、席の ready_timeout_s を越えて外側に殺されない。
    # adb の上限も残り時間に縮め、失敗後の 2 秒待ちは残りがある回だけにする。
    remaining="$(ready_left)"
    [ "$remaining" -ge 1 ] || break
    net_tries=$((net_tries + 1))
    if ADB_T="$remaining" phone_reaches_host; then node=yes; break; fi
    remaining="$(ready_left)"
    [ "$remaining" -gt 2 ] || break
    sleep 2
  done  # timing-ok: 端末の網が立つまで、ready_timeout_s の残りだけ待つ
  [ "$node" = yes ] || unavailable "切る前に、端末の中からホストの loopback の別名の宛先のサーバの port に届かない（${net_tries}/${PHONE_NET_TRIES} 回。端末の既定のネットワーク: $(phone_default_network)）。確かめられないので APK を入れない"
  box_adb -s "$SERIAL" shell svc wifi disable >/dev/null 2>&1 || unavailable "端末の Wi-Fi を切れない"
  box_adb -s "$SERIAL" shell svc data disable >/dev/null 2>&1 || unavailable "端末の携帯回線を切れない"
  node=""
  for i in $(seq 1 "$PHONE_TRIES"); do node="$(phone_default_network)"; [ "$node" = none ] && break; sleep 2; done  # timing-ok: 網が落ちるまでの待ち
  [ "$node" = none ] || unavailable "網を切った後も端末に既定のネットワークがある（Active default network: ${node:-読めない}）。APK を入れない"
  if phone_reaches_host; then unavailable "網を切った後も、端末の中からホストの別名の宛先に届く。APK を入れない"; fi

  # 8) サーバへの道（adb reverse）→ 端末の中の 18787 でその回のサーバが応える
  box_adb -s "$SERIAL" reverse "tcp:$PHONE_DEVICE_PORT" "tcp:$api" >/dev/null 2>&1 || unavailable "adb reverse を渡せない"
  node=no
  for i in $(seq 1 "$PHONE_TRIES"); do if phone_server_answers; then node=yes; break; fi; sleep 2; done  # timing-ok: 道が通るまでの待ち
  [ "$node" = yes ] || unavailable "reverse の後に、端末の中の 127.0.0.1:$PHONE_DEVICE_PORT でその回のサーバが応えない。APK を入れない"

  # 9) 入れて起こす
  ADB_T=240 box_adb -s "$SERIAL" install -r "$apk" >"$STATE/install.out" 2>&1 || { tail -n 3 "$STATE/install.out" >&2; unavailable "APK を入れられない（$STATE/install.out）"; }
  pkg="$(box_adb -s "$SERIAL" shell pm list packages "$PHONE_PACKAGE" 2>/dev/null | tr -d '\r' | sed -n 's/^package://p' | head -n 1)"
  [ -n "$pkg" ] || pkg="$PHONE_PACKAGE"
  box_adb -s "$SERIAL" shell am start -n "$pkg/$PHONE_PACKAGE.MainActivity" >"$STATE/am-start.out" 2>&1 || unavailable "アプリを起こせない（$STATE/am-start.out）"

  umask 077
  local phone="$HOOK_DIR/phone.sh"
  cat >"$STATE/guide.md" <<EOF2
# 携帯の相手（使ってみる席）

この回専用のサーバ（偽データ）と、その回のサーバ向けに組んだ携帯の収集アプリ（debug の APK）を、まっさらなエミュレータ（\`$SERIAL\`）に入れて起こした。
本人の携帯・本人のサーバ・本人の記録には触っていない。立てたコミット: \`$SHA\`（detached。木は \`$TREE\`）

## 端末を触る

確認バッチから呼ぶ席では \`PATH\` に \`adb\` は無い。端末は \`tools/tsukau/phone.sh\` だけで触る（serial はこの口が持つ。引数では渡せない）。手で呼ぶ \`/tsukau\` の席は CH21 では \`adb\` を隠さない。端末を操作する必要があるときも、この回の端末を名指す \`tools/tsukau/phone.sh\` だけを使う。

- \`tools/tsukau/phone.sh shell <命令>\` — 端末の中で命令を走らせ、出力が標準出力に返る
- \`tools/tsukau/phone.sh shot <置き場>\` — 画面の写しを撮り、\`<置き場>/screen.png\` に置く（\`\$TSUKAU_EVIDENCE\` の下へ）
- \`tools/tsukau/phone.sh ui\` — 画面の部品の XML（uiautomator dump）を返す。押す場所を探す

    TSUKAU_STATE=$STATE $phone shot "\$TSUKAU_EVIDENCE"
    TSUKAU_STATE=$STATE $phone ui        # <node text="…" bounds="[x1,y1][x2,y2]"> から押したい部品の真ん中を求める
    TSUKAU_STATE=$STATE $phone shell 'input tap 540 1200'
    TSUKAU_STATE=$STATE $phone shell 'input text abc'
    TSUKAU_STATE=$STATE $phone shell 'input keyevent KEYCODE_BACK'

\`ui\` で押したい部品の bounds を探し、その真ん中を \`input tap\` で押す。押した後は \`shot\` か \`ui\` で結果を見る。

## この回のサーバ

- 画面の URL: http://127.0.0.1:$WEB_PORT/
- 画面の合言葉（この回だけの乱数）: \`$PW\`
- API: http://127.0.0.1:$api/（compose project \`$PROJECT\`）。端末の中の収集アプリは \`http://127.0.0.1:$PHONE_DEVICE_PORT\` から \`adb reverse\` の道でここへ届く
- サーバのログ: \`$STATE/stack.log\`

## 網の様子

端末の網は切ってある（Wi-Fi と携帯の回線を切った）。エミュレータは網を持たない箱の中で起こし、外にも私設網にも手元の網にも本人のサーバにもつながらない。
サーバへは \`adb reverse\` の道だけで届く。外につながらないのはそのためで、不具合ではない。

## 触らない

- 本人の携帯・実機・ほかのエミュレータ（本人のもの・計測テストのもの）
- 本人のサーバ・本人の実データ（この回の環境の外）
- 確認バッチの DB（compose project \`ashiato-verify-\` で始まるもの）
- main の checkout の \`.env\`（読まない・書かない）
- 端末の網の設定（Wi-Fi・携帯回線・機内モードを戻さない）
EOF2
  put_ready "GUIDE=$STATE/guide.md" "LOG_SERVER=$STATE/stack.log" "INFO_COMMIT=$SHA"
  wait "$STACK"
}

down_android() {
  local ev pid left="" i
  ev="${TSUKAU_EVIDENCE:-$STATE/evidence}/phone-logs"
  SERIAL="$(cat "$STATE/serial" 2>/dev/null)" || SERIAL=""
  BOX_PID="$(cat "$STATE/box.pid" 2>/dev/null)" || BOX_PID=""
  EMU_PID="$(cat "$STATE/emu.pid" 2>/dev/null)" || EMU_PID=""
  EMU_START="$(cat "$STATE/emu.start" 2>/dev/null)" || EMU_START=""

  if [ -n "$SERIAL" ] && box_mine_alive && [ -x "${ANDROID_HOME:-/nonexistent}/platform-tools/adb" ]; then
    # 止める前に端末のログを写す（自分の serial だけを名指す）→ 自分のエミュレータを止める
    mkdir -p "$ev"
    box_adb -s "$SERIAL" logcat -d >"$ev/logcat.txt" 2>&1 || echo "logcat を写せなかった" >>"$ev/NOT-COPIED.txt"
    [ ! -f "$STATE/emulator.log" ] || cp "$STATE/emulator.log" "$ev/emulator.log" 2>/dev/null || true
    box_adb -s "$SERIAL" emu kill >/dev/null 2>&1 || true
    for i in $(seq 1 "$PHONE_KILL_WAIT"); do emu_pid_alive || break; sleep 1; done  # timing-ok: emu kill が効くまでの待ち
  fi
  # 残れば（箱に入れないときも）自分のエミュレータの PID だけを止める。箱に入れなければ adb は呼ばない
  emu_stop_own

  # 橋と箱を持つプロセスを止め、ソケットを消す
  for pid in $(cat "$STATE/socat.pids" 2>/dev/null); do
    pid_is_ours "socat.$pid" "$pid" || continue
    emu_signal_descendants TERM "$pid"; kill -TERM "$pid" 2>/dev/null || true
  done
  if box_mine_alive; then
    box_sweep
    kill -TERM "$BOX_PID" 2>/dev/null || true
    for i in $(seq 1 25); do kill -0 "$BOX_PID" 2>/dev/null || break; sleep 0.2; done  # timing-ok: 5 秒の上限
    kill -KILL "$BOX_PID" 2>/dev/null || true
  fi
  for pid in $(cat "$STATE/socat.pids" 2>/dev/null); do
    pid_is_ours "socat.$pid" "$pid" || continue
    for i in $(seq 1 25); do kill -0 "$pid" 2>/dev/null || break; sleep 0.2; done  # timing-ok: 5 秒の上限
    kill -KILL "$pid" 2>/dev/null || true
  done
  rm -f "$STATE/bridge.sock" "$STATE/box.up"
  rm -rf "$STATE/tmp"

  # その回の compose project と木
  cleanup_env
  left="$LEFT"
  emu_pid_alive && left="$left emulator-pid:$EMU_PID"
  if avd_running; then left="$left avd:$PHONE_AVD"; fi
  box_mine_alive && left="$left box-pid:$BOX_PID"
  if [ -n "$left" ]; then echo "残り:$left（serial ${SERIAL:-なし}・compose project ${PROJECT_NOW:-なし}）"; return 1; fi
  echo "残りなし（serial ${SERIAL:-なし}・compose project ${PROJECT_NOW:-なし}）"
}

# ---------------------------------------------------------------- 自己試験（Linux で走る。docker・cargo・npm・起動の台本は偽）

self_test() {
  local t fail=0 hook="$HOOK_DIR/env-hook.sh" repo conf="$HOOK_DIR/tsukau.json"
  t="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau.XXXXXX")"
  trap 'rm -rf "${t:?}"' RETURN
  ok() { echo "OK $*"; }
  ng() { echo "NG $*" >&2; fail=1; }
  chk() { if eval "$2"; then ok "$1"; else ng "$1"; fi; }

  # --- 偽の命令（受けた引数を呼ばれた順に記録する）
  mkdir -p "$t/bin" "$t/home" "$t/srv" "$t/dist"
  : >"$t/srv/s"; chmod +x "$t/srv/s"; echo ok >"$t/dist/index.html"
  cat >"$t/bin/docker" <<'EOF2'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"${TSUKAU_TEST_DOCKER_LOG:?}"
case "$*" in
  *label=com.docker.compose.project=ashiato-verify-t1*) echo deadbeef ;;
esac
exit 0
EOF2
  cat >"$t/bin/cargo" <<'EOF2'
#!/usr/bin/env bash
printf '%s\t%s\n' "$PWD" "cargo $*" >>"${TSUKAU_TEST_BUILD_LOG:?}"
mkdir -p "$CARGO_TARGET_DIR/release" && : >"$CARGO_TARGET_DIR/release/ashiato-server" && chmod +x "$CARGO_TARGET_DIR/release/ashiato-server"
EOF2
  cat >"$t/bin/npm" <<'EOF2'
#!/usr/bin/env bash
printf '%s\t%s\n' "$PWD" "npm $*" >>"${TSUKAU_TEST_BUILD_LOG:?}"
case "$*" in
  *"run build"*) mkdir -p dist && echo ok >dist/index.html ;;
  ci*) rm -rf node_modules/* ;;   # 本物の npm ci と同じく、node_modules（symlink なら先）の中身を消す
esac
exit 0
EOF2
  cat >"$t/fake-stack.sh" <<'EOF2'
#!/usr/bin/env bash
rec="${TSUKAU_TEST_REC:?}"
{
  echo "pwd=$PWD"; echo "args=$*"
  echo "COMPOSE_PROJECT_NAME=${COMPOSE_PROJECT_NAME-}"; echo "WEB_PASSWORD=${WEB_PASSWORD-}"
  echo "SERVER_BIN=${SERVER_BIN-}"; echo "WEB_DIST=${WEB_DIST-}"; echo "SEED=${SEED-}"; echo "STACK_RESET=${STACK_RESET-}"
} >"$rec"
cp .env "$rec.env"
d="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau.XXXXXX")"
echo ok >"$d/healthz"; echo ok >"$d/index.html"
python3 -m http.server "$WEB_PORT" --bind 127.0.0.1 -d "$d" >/dev/null 2>&1 &
[ -n "${TSUKAU_TEST_NO_API:-}" ] || python3 -m http.server "${BIND##*:}" --bind 127.0.0.1 -d "$d" >/dev/null 2>&1 &
trap 'kill $(jobs -p) 2>/dev/null; rm -rf "${d:?}"; exit 0' TERM INT
wait
EOF2
  chmod +x "$t/bin/"* "$t/fake-stack.sh"

  # --- 偽の --repo（本人の .env を持つ。.env は git が無視する）
  repo="$t/repo"; mkdir -p "$repo/tools" "$repo/web/node_modules"
  git -C "$t" init -q "$repo"
  printf '.env\nweb/node_modules/\n' >"$repo/.gitignore"
  printf 'APP_DB_PASSWORD=\n' >"$repo/.env.example"
  echo marker >"$repo/web/node_modules/marker"
  printf '#!/bin/sh\nexit 1\n' >"$repo/tools/stack.sh"; chmod +x "$repo/tools/stack.sh"
  echo '{}' >"$repo/web/package.json"
  git -C "$repo" add -A
  git -C "$repo" -c user.name=t -c user.email=t@example.invalid commit -q -m init
  printf 'WEB_PASSWORD=honnin-no-aikotoba\nCOMPOSE_PROJECT_NAME=honnin\n' >"$repo/.env"
  local head; head="$(git -C "$repo" rev-parse HEAD)"

  # 席の環境を再現する: ANDROID_* なし・PATH は偽の命令の置き場と /usr/bin・/bin だけ
  local seat_path="$t/bin:/usr/bin:/bin"
  hook_env() { env -i PATH="$seat_path" HOME="$t/home" TMPDIR="$t" TSUKAU_CACHE="$t/cache" \
      TSUKAU_TEST_DOCKER_LOG="$t/docker.log" TSUKAU_TEST_BUILD_LOG="$t/build.log" TSUKAU_TEST_READY_WAIT=60 "$@"; }
  start_up() { # $1=名前 以降=環境変数。<state> は $t/$1。ready が置かれるか終わるまで待つ
    local n="$1" i; shift
    mkdir -p "$t/$n"
    hook_env TSUKAU_TEST_REC="$t/$n.rec" "$@" bash "$hook" up "$repo" "$t/$n" web >"$t/$n.out" 2>&1 &
    echo $! >"$t/$n.pid"
    for i in $(seq 1 300); do [ -f "$t/$n/ready" ] && return 0; kill -0 "$(cat "$t/$n.pid")" 2>/dev/null || return 1; sleep 0.1; done  # timing-ok: 30 秒の上限
    return 1
  }
  stop_up() { # $1=名前。down を走らせ、up の終わりを待つ
    hook_env bash "$hook" down "$repo" "$t/$1" web >"$t/$1.down" 2>&1; echo $? >"$t/$1.down.rc"
    wait "$(cat "$t/$1.pid")" 2>/dev/null || true
  }
  local stack_env="TSUKAU_TEST_STACK=$t/fake-stack.sh"

  # Scenario: 差し込み口の形が席の台本の契約に合う
  chk "tsukau.json の鍵は 4 つと seat_hide だけで、env_hook は実行でき、ready_timeout_s は 900・out_root は ~/.local/state/ashiato2/tsukau" \
    'python3 -I - "$conf" "$hook" <<PY
import json, os, sys
c = json.load(open(sys.argv[1]))
need = {"env_hook", "targets", "out_root", "ready_timeout_s"}
ks = set(c)
good = need <= ks and ks <= need | {"seat_hide"}
good = good and c["ready_timeout_s"] == 900 and c["out_root"] == "~/.local/state/ashiato2/tsukau"
good = good and ("seat_hide" not in c or c["seat_hide"] == ["adb", "emulator"])
good = good and os.access(sys.argv[2], os.X_OK) and c["env_hook"] == "tools/tsukau/env-hook.sh"
sys.exit(0 if good else 1)
PY'

  # Scenario: 相手は画面と PC と携帯の 3 つである
  chk "targets はちょうど [web, pc, android]" \
    'python3 -I -c "import json,sys; sys.exit(0 if json.load(open(sys.argv[1]))[\"targets\"]==[\"web\",\"pc\",\"android\"] else 1)" "$conf"'

  chk "席の環境の再現: adb も emulator も名前で見つからない" \
    '! env -i PATH="$seat_path" bash -c "command -v adb || command -v emulator" >/dev/null 2>&1'

  # --- 1 回目: 偽の起動の台本・SDK なし・置き場を渡す。後の Scenario がこの回を見る
  : >"$t/docker.log"; : >"$t/build.log"
  local s1=up1 before after
  before="$(git -C "$repo" status --porcelain)"
  start_up $s1 "$stack_env" ASHIATO_TSUKAU_SERVER_BIN="$t/srv/s" ASHIATO_TSUKAU_WEB_DIST="$t/dist" \
    || ng "画面の相手が立たなかった: $(cat "$t/$s1.out")"
  local ready="$t/$s1/ready" guide="$t/$s1/guide.md" rec="$t/$s1.rec" proj=""
  proj="$(cat "$t/$s1/project" 2>/dev/null)"

  # Scenario: Android の SDK が無くても、画面の相手は立つ
  chk "ANDROID_HOME なし・PATH に adb も emulator も無くて、ready に UNAVAILABLE= が無く GUIDE= がある" \
    '! grep -q "^UNAVAILABLE=" "$ready" && grep -q "^GUIDE=" "$ready"'

  # Scenario: 画面の相手は、本人の .env を持たない別の木から起動する
  chk "起動の台本は <state>/tree の中で起こされ、その木の .env に本人の合言葉は無く COMPOSE_PROJECT_NAME=ashiato-tsukau- がある" \
    '[ "$(sed -n "s/^pwd=//p" "$rec")" = "$(cd "$t/$s1/tree" && pwd -P)" ] \
      && ! grep -q honnin-no-aikotoba "$rec.env" && grep -q "^COMPOSE_PROJECT_NAME=ashiato-tsukau-" "$rec.env"'

  # Scenario: 画面の相手は、専用の project と本人のものでない合言葉で立つ
  chk "起動に渡った COMPOSE_PROJECT_NAME は ashiato-tsukau- で始まり、WEB_PASSWORD は本人のでなく、案内にも本人の合言葉は無い" \
    'grep -q "^COMPOSE_PROJECT_NAME=ashiato-tsukau-" "$rec" \
      && [ -n "$(sed -n "s/^WEB_PASSWORD=//p" "$rec")" ] && ! grep -q "^WEB_PASSWORD=honnin-no-aikotoba" "$rec" \
      && ! grep -q honnin-no-aikotoba "$guide" && grep -q "^SEED=normal" "$rec" && grep -q "^STACK_RESET=1" "$rec" && grep -q "^args=up" "$rec"'

  # Scenario: 渡されたサーバと画面の置き場がそのまま起動に届く
  chk "起動に渡った SERVER_BIN・WEB_DIST は渡した絶対パスと同じで、組み立ては呼ばれない" \
    '[ "$(sed -n "s/^SERVER_BIN=//p" "$rec")" = "$t/srv/s" ] && [ "$(sed -n "s/^WEB_DIST=//p" "$rec")" = "$t/dist" ] \
      && ! grep -q "cargo" "$t/build.log"'

  # Scenario: 画面の案内は、URL と触らないものを書き、立てたコミットを残す
  chk "案内に http://127.0.0.1: の URL・その回の合言葉・playwright・サーバのログの場所・「触らない」があり、ready に INFO_COMMIT= と HEAD のコミットがある" \
    'grep -q "http://127.0.0.1:[0-9]*/" "$guide" && grep -qF "$(sed -n "s/^WEB_PASSWORD=//p" "$rec")" "$guide" \
      && grep -q playwright "$guide" && grep -qF "$t/$s1/stack.log" "$guide" && grep -q "触らない" "$guide" \
      && grep -qx "INFO_COMMIT=$head" "$ready" && grep -q "^LOG_SERVER=" "$ready"'

  stop_up $s1
  after="$(git -C "$repo" status --porcelain)"

  # Scenario: 画面の相手を立てても、--repo は変わらない
  chk "up と down の後も --repo の git status --porcelain は呼ぶ前と同じで、本人の .env も変わらない" \
    '[ "$before" = "$after" ] && [ "$(cat "$repo/.env")" = "$(printf "WEB_PASSWORD=honnin-no-aikotoba\nCOMPOSE_PROJECT_NAME=honnin\n")" ]'

  # Scenario: 片付けは、その回の project だけを消す
  chk "docker compose の down -v は立てた回の project にだけ呼ばれ、ashiato-verify-t1 への呼び出しは無く、<state>/tree は無く、down は rc=0" \
    '[ -n "$proj" ] && grep -qx "compose -p $proj down -v --remove-orphans" "$t/docker.log" \
      && [ "$(grep -c "down" "$t/docker.log")" = 1 ] && ! grep -q "ashiato-verify-t1" "$t/docker.log" \
      && [ ! -e "$t/$s1/tree" ] && [ "$(cat "$t/$s1.down.rc")" = 0 ]'

  # Scenario: 差し込み口だけで立てて片付けても、処置へ渡す目録は作らない
  # <repo> の全体と試験の置き場の全体を見る（dist の下だけでなく。review/code.md R38 の 2）。tools/tsukau/tsukau.json は宣言で目録でない
  chk "<repo> と試験の置き場のどこにも目録（verify-*/tsukau.json）は無い" \
    '[ -z "$(find "$repo" "$t" -regex ".*/verify-[^/]*/tsukau\.json" 2>/dev/null)" ]'

  # Scenario: 渡された置き場が無ければ、立てずに断る
  start_up up2 "$stack_env" ASHIATO_TSUKAU_SERVER_BIN="$t/nai/s" ASHIATO_TSUKAU_WEB_DIST="$t/nai/d" || true
  wait "$(cat "$t/up2.pid")" 2>/dev/null || true
  chk "ready に UNAVAILABLE= があり、起動の台本は呼ばれない" \
    'grep -q "^UNAVAILABLE=" "$t/up2/ready" && [ ! -e "$t/up2.rec" ]'

  # 試験（spec の Scenario ではない）: API が起動待ちの上限まで応えなければ、画面だけが応えても ready を置かない
  start_up up-api-unhealthy "$stack_env" ASHIATO_TSUKAU_SERVER_BIN="$t/srv/s" ASHIATO_TSUKAU_WEB_DIST="$t/dist" TSUKAU_TEST_NO_API=1 TSUKAU_TEST_READY_WAIT=1 || true
  wait "$(cat "$t/up-api-unhealthy.pid")" 2>/dev/null || true
  chk "API が応えなければ ready を置かず、起動の台本を止める" \
    '[ ! -e "$t/up-api-unhealthy/ready" ] && grep -q "API が 1 秒で立たない" "$t/up-api-unhealthy.out" && ! kill -0 "$(cat "$t/up-api-unhealthy.pid")" 2>/dev/null'

  # 試験: 起動待ちは ready_timeout_s の残りに縮める（組み立てで残りが減ったときに 600 秒待たない。review/code.md R38 の 1）
  start_up up-budget "$stack_env" ASHIATO_TSUKAU_SERVER_BIN="$t/srv/s" ASHIATO_TSUKAU_WEB_DIST="$t/dist" TSUKAU_TEST_NO_API=1 TSUKAU_TEST_READY_WAIT=60 TSUKAU_TEST_READY_BUDGET=32 || true
  wait "$(cat "$t/up-budget.pid")" 2>/dev/null || true
  chk "ready_timeout_s の残りが 2 秒なら、起動待ちは 60 秒でなく 2 秒以下で打ち切る" \
    '[ ! -e "$t/up-budget/ready" ] && grep -Eq "API が [12] 秒で立たない" "$t/up-budget.out"'

  # 試験: 木が無くても、片付けは project の名前だけで compose の down -v を呼ぶ（review/code.md R38 の 3）
  mkdir -p "$t/notree"; echo ashiato-tsukau-notree >"$t/notree/project"
  hook_env TSUKAU_TEST_DOCKER_LOG="$t/notree.docker" bash "$hook" down "$repo" "$t/notree" web >/dev/null 2>&1 || true
  chk "木が無い片付けでも compose -p ashiato-tsukau-notree down -v --remove-orphans が呼ばれる" \
    'grep -qx "compose -p ashiato-tsukau-notree down -v --remove-orphans" "$t/notree.docker"'

  # Scenario: 手で呼んだときは、置き場が渡されなければ別の木で組む
  : >"$t/build.log"
  start_up up3 "$stack_env" || ng "手で呼んだ画面の相手が立たなかった: $(cat "$t/up3.out")"
  local tree3 repo_real; tree3="$(cd "$t/up3/tree" 2>/dev/null && pwd -P)"; repo_real="$(cd "$repo" && pwd -P)"
  chk "偽の cargo と偽の npm は <state>/tree の中で呼ばれ、--repo では呼ばれず、かかった秒数が出る" \
    '[ -n "$tree3" ] && grep -qF "$tree3/web	npm run build" "$t/build.log" && grep -qF "$tree3	cargo build" "$t/build.log" \
      && ! cut -f1 "$t/build.log" | grep -q "^$repo_real" && grep -q "^== 組み立て: [0-9]* 秒" "$t/up3.out"'
  chk "組む経路の npm ci は --repo の web/node_modules の中身を消さない" '[ -f "$repo/web/node_modules/marker" ]'
  stop_up up3

  # ================================================================ PC の相手（偽の wsb・tailscale・powershell.exe。本物の Sandbox は使わない）
  local pb="$t/pc"
  mkdir -p "$pb/zips-ok" "$pb/zips-none" "$pb/share" "$pb/wincwd"
  # 偽の GitHub の番地の表: 外の範囲（IPv4・IPv6）に、落とすべき私設網・私用・リンクローカル・マルチキャストの範囲を混ぜる（字面で書かず数から組む）
  v4() { printf '%d.%d.%d.%d' "$@"; }
  printf '{"web":["%s/22","%s/20","%s/10","%s/8","%s/16","%s/4","%s/3","2a0a:a440::/29","2000::/3","fd7a:115c:a1e0::/48","fe80::/64"],"api":["%s/20","%s/12","%s/2","ff02::/16","fc00::/7"],"hooks":["%s/24"]}\n' \
    "$(v4 192 30 252 0)" "$(v4 140 82 112 0)" "$(v4 100 64 0 0)" "$(v4 10 0 0 0)" "$(v4 169 254 0 0)" "$(v4 224 0 0 0)" \
    "$(v4 160 0 0 0)" "$(v4 140 82 112 0)" "$(v4 172 16 0 0)" "$(v4 192 0 0 0)" "$(v4 9 9 9 0)" >"$pb/meta.json"
  : >"$pb/zips-ok/ashiato-server-0.0.0-windows-x86_64.zip"; : >"$pb/zips-ok/ashiato-collector-windows-0.0.0-x86_64.zip"
  cat >"$pb/wsb" <<'EOF2'
#!/usr/bin/env bash
# 偽の wsb: 受けた呼び出しを $FAKE_DIR/wsb.log へ 1 行ずつ記録する。確かめる台本には FAKE_PROBE_<段> が決めた答えを返す
d="${FAKE_DIR:?}"; log="$d/wsb.log"; mkdir -p "$d"
cmd="${1:-}"; shift || true
pwd -P >>"$d/cwd.log"
case "$cmd" in
  list) [ -z "${FAKE_LIST_FAILS:-}" ] || exit 1
    # 本物は、係が応えないとき rc=0 のまま Status(…) を出す
    [ -z "${FAKE_LIST_STATUS:-}" ] || { echo 'Status(StatusCode="Cancelled", Detail="")'; exit 0; }
    cat "$d/running" 2>/dev/null; exit 0 ;;
  start) echo start >>"$log"; printf '%s\n' "$2" >"$d/start.xml"; [ -n "${FAKE_START_NO_LIST:-}" ] || echo sb-1 >>"$d/running"
    [ -z "${FAKE_RACE_ID:-}" ] || echo "$FAKE_RACE_ID" >>"$d/running"
    [ -n "${FAKE_START_NO_ID:-}" ] && { echo "Windows Sandbox environment started successfully."; exit 0; }
    echo "Windows Sandbox environment started successfully. Id: sb-1"; exit 0 ;;
  connect) echo "connect $*" >>"$log"; exit 0 ;;
  stop) echo "stop $*" >>"$log"; [ -n "${FAKE_STOP_LEAVES:-}" ] || sed -i "/^$2\$/d" "$d/running"; exit 0 ;;
  exec)
    if [ -n "${FAKE_EXEC_HANG:-}" ]; then echo $$ >"$d/wsb-hang.pid"; sleep "${FAKE_EXEC_HANG_S:-5}" & echo $! >"$d/wsb-hang-sleep.pid"; wait $!; fi
    id=""; role=""; c=""
    while [ $# -gt 0 ]; do case "$1" in --id) id="$2"; shift 2 ;; -r) role="$2"; shift 2 ;; -c) c="$2"; shift 2 ;; *) shift ;; esac; done
    share="${FAKE_SHARE:-$(sed -n 's/.*<HostFolder>\(.*\)<\/HostFolder><SandboxFolder>C:\\tsukau\\share<.*/\1/p' "$d/start.xml")}"
    rest="${c#*wrap.ps1 }"; set -- $rest; seq="$1"; script="$2"; shift 2
    args_file="${1:-}"
    if [[ "$args_file" == in/args-*.txt ]]; then
      mapfile -t args <"$share/$args_file"
      args[0]="${args[0]#$'\xEF\xBB\xBF'}"
      set -- "${args[@]}"
    fi
    sname="${script##*\\}"
    # $* は人間が読むログ用で、引数の境界を表せない。自己試験はこの
    # 1 引数 1 行の記録を比較して、pc.sh が引用を落としても検出する。
    printf '%s\n' "$@" >"$d/exec-args-$seq.txt"
    echo "exec id=$id role=$role script=$sname args=$*" >>"$log"
    out="$share/out/$seq.txt"; mkdir -p "$share/out"
    case "$sname" in
      probe.ps1) v="FAKE_PROBE_$1"; vr="FAKE_PROBE_${1}_R"; [ -e "$d/route6" ] && [ -n "${!vr:-}" ] && v="$vr"
        printf '%s\n' ${!v} >"$out" ;;
      route6.ps1) if [ "$1" = add ]; then touch "$d/route6"; echo route6=added >"$out"; else rm -f "$d/route6"; echo route6=removed >"$out"; fi ;;
      install-server.ps1) [ -f "$share/pc/server-port.txt" ] || exit 1
        cp "$share/pc/server-port.txt" "$d/server-port-seen"
        cp "$share/in/pw.txt" "$d/pw-seen"; rm -f "$share/in/pw.txt"; echo server=ok >"$out" ;;
      start-collector.ps1) echo "ready_exists=$([ -e "${FAKE_STATE:-/nonexistent}/ready" ] && echo 1 || echo 0)" >>"$log"; echo collector=running >"$out" ;;
      block.ps1) echo "mode=$1" >"$out"; [ -n "${FAKE_BLOCK_NO_ALLOW:-}" ] || echo outbound-allow=off >>"$out"
        [ "$1" != allow-external ] || cp "$share/in/ranges.txt" "$d/ranges-seen" 2>/dev/null ;;
      collect-logs.ps1) mkdir -p "$share/logs"; echo events >"$share/logs/system-events.txt"; echo ok >"$out" ;;
      cmd-*.ps1) echo hello >"$out" ;;
      session.ps1) n_s=$(( $(cat "$d/session.n" 2>/dev/null || echo 0) + 1 )); echo "$n_s" >"$d/session.n"
        # FAKE_SESSION_LATE=<n>: n 回目までは本物の「セッションがまだ無い」と同じく台本を走らせず、出力を書かない
        [ "$n_s" -le "${FAKE_SESSION_LATE:-0}" ] || echo session=ready >"$out" ;;
      *) echo ok >"$out" ;;
    esac
    [ "${FAKE_EXEC_FAIL:-}" = "$sname" ] && exit 1
    exit 0 ;;
esac
exit 0
EOF2
  cat >"$pb/tailscale" <<'EOF2'
#!/usr/bin/env bash
[ -z "${FAKE_TS_NONE:-}" ] || exit 1
[ "$1 $2" = "ip -4" ] && echo 127.0.0.1
[ "$1 $2" = "ip -6" ] && [ -n "${FAKE_TS6:-}" ] && echo ::1
exit 0
EOF2
  cat >"$pb/powershell.exe" <<'EOF2'
#!/usr/bin/env bash
[ -z "${FAKE_PS_FAIL:-}" ] || exit 1
pwd -P >>"${FAKE_DIR:?}/cwd.log"
echo ADDR=127.0.0.1
[ -n "${FAKE_PS_NOLL:-}" ] || echo LL=fe80::1
exec sleep 300
EOF2
  chmod +x "$pb/wsb" "$pb/tailscale" "$pb/powershell.exe"
  pc_env() { # $1=名前（<state>=$pb/$1・偽の置き場=$pb/$1.f）以降=環境変数（RUNNING=<id> は動いている Sandbox の初期値）
    local n="$1" a envs=(); shift
    mkdir -p "$pb/$n" "$pb/$n.f"; : >"$pb/$n.f/running"
    for a in "$@"; do case "$a" in RUNNING=*) echo "${a#RUNNING=}" >>"$pb/$n.f/running" ;; *) envs+=("$a") ;; esac; done
    env -i PATH="$seat_path" HOME="$t/home" TMPDIR="$t" FAKE_DIR="$pb/$n.f" FAKE_STATE="$pb/$n" \
      TSUKAU_TEST_WSB="$pb/wsb" TSUKAU_TEST_TAILSCALE="$pb/tailscale" TSUKAU_TEST_POWERSHELL="$pb/powershell.exe" \
      TSUKAU_TEST_SHARE_ROOT="$pb/share" TSUKAU_TEST_WINPATH=identity TSUKAU_TEST_CONNECT_WAIT=0.2 \
      TSUKAU_TEST_WIN_CWD="$pb/wincwd" TSUKAU_TEST_GITHUB_META="$pb/meta.json" \
      ASHIATO_TSUKAU_PC_ZIPS="$pb/zips-ok" TSUKAU_EVIDENCE="$pb/$n.ev" \
      FAKE_PROBE_pre="tail4=connected lan=connected ll=connected ext=reach" FAKE_PROBE_post="tail4=blocked lan=blocked ll=blocked ext=reach" \
      FAKE_PROBE_full="tail4=blocked lan=blocked ll=blocked ext=no" "${envs[@]}"
  }
  pc_up() { local n="$1"; shift; pc_env "$n" "$@" timeout 120 bash "$hook" up "$repo" "$pb/$n" pc >"$pb/$n.out" 2>&1; }
  pclog() { echo "$pb/$1.f/wsb.log"; }
  ordered() { # $1=記録のファイル。以降の正規表現がこの順に（それぞれ最初の行で）並ぶ
    local log="$1" prev=0 n p; shift
    for p in "$@"; do n="$(grep -n -- "$p" "$log" | head -n 1 | cut -d: -f1)"; { [ -n "$n" ] && [ "$n" -gt "$prev" ]; } || return 1; prev="$n"; done
  }
  local pcgood="exec id=sb-1 role=System script="

  # Scenario: 別の Sandbox が動いていれば、立てずに断る
  pc_up pc1 RUNNING=sb-other
  chk "ready に UNAVAILABLE= があり、wsb start は呼ばれない" \
    'grep -q "^UNAVAILABLE=" "$pb/pc1/ready" && ! grep -qx start "$(pclog pc1)" 2>/dev/null'

  # Scenario: 配る zip が無ければ、立てずに断る
  pc_up pc2 ASHIATO_TSUKAU_PC_ZIPS="$pb/zips-none"
  chk "ready に UNAVAILABLE= があり、理由に tools/tsukau/build-pc.sh があり、wsb start は呼ばれない" \
    'grep "^UNAVAILABLE=" "$pb/pc2/ready" | grep -q "tools/tsukau/build-pc.sh" && ! grep -qx start "$(pclog pc2)" 2>/dev/null'

  # --- 全部が通る 1 回目。後の Scenario がこの回を見る
  pc_up pc3 || ng "PC の相手が rc≠0 で終わった: $(cat "$pb/pc3.out")"
  local log3 guide3 ready3; log3="$(pclog pc3)"; ready3="$pb/pc3/ready"; guide3="$(sed -n 's/^GUIDE=//p' "$ready3")"

  starts_ok3() { # $1=state。connect.start があり、listener.<pid>.start が 2 つ以上あって中身があり、その PID は生きていない
    local f p st n=0
    [ -s "$1/connect.start" ] || return 1
    for f in "$1"/listener.*.start; do
      [ -s "$f" ] || return 1
      p="${f##*/listener.}"; p="${p%.start}"
      st="$(ps -o stat= -p "$p" 2>/dev/null)"; [ -z "$st" ] || [[ "$st" == Z* ]] || return 1
      n=$((n + 1))
    done
    [ "$n" -ge 2 ]
  }
  # 試験: up は connect と一時の口（WSL 側の待ち受けと Windows 側の powershell）の starttime を書く。書かなければ、片付けも
  # close_listeners も照合で止めず、一時の口が確かめの後も残る（review/code.md R84・R89）
  chk "up は connect.start と、一時の口ごとの listener.<pid>.start（WSL 側と Windows 側の 2 つ以上）を書き、確かめの後に一時の口は 1 つも生きていない" \
    'starts_ok3 "$pb/pc3"'

  # 試験: install-server が読む port は、Sandbox へ渡す共有の pc/ に必ず写す
  chk "PC server の port は共有の pc/server-port.txt にあり、install-server が同じ値を読める" \
    '[ -s "$pb/pc3.f/server-port-seen" ] && cmp -s "$HOOK_DIR/pc/server-port.txt" "$pb/pc3.f/server-port-seen"'

  # Scenario: Sandbox は網をつないで起こす
  chk "wsb start は 1 回だけ呼ばれ、渡した設定に <Networking>Disable</Networking> も網の要素も無く、メモリは 4096 MB で zip は読むだけ" \
    '[ "$(grep -cx start "$log3")" = 1 ] && ! grep -qi "networking" "$pb/pc3.f/start.xml" && grep -q "<MemoryInMB>4096<" "$pb/pc3.f/start.xml" \
      && grep -q "tsukau.zips</SandboxFolder><ReadOnly>true<" "$pb/pc3.f/start.xml" && grep -q "tsukau.share</SandboxFolder><ReadOnly>false<" "$pb/pc3.f/start.xml"'

  # Scenario: 何かを入れる前に、塞いで確かめる
  chk "塞ぐ前の確かめ・塞ぐ台本・塞いだ後の確かめが、この順に、サーバのインストールより先に呼ばれる" \
    'ordered "$log3" "script=probe.ps1 args=pre" "script=block.ps1 args=allow-external" "script=probe.ps1 args=post" "script=install-server.ps1"'

  # Scenario: 通す外の宛先は、GitHub の番地の表の web と api の範囲だけで、私設網と手元の網の範囲を含まない
  TSUKAU_TEST_GITHUB_META="$pb/meta.json" bash "$hook" --print-net-rules >"$t/rules.txt"
  chk "見本のうち表の web と api の外の宛先だけがどれかの範囲に入り、広い範囲を含む私設網・私用・CGNAT・リンクローカル・IPv6 の私設網と私用とリンクローカル・マルチキャストは入らず、塞ぐ台本に渡った範囲と同じ" \
    'python3 -I - "$t/rules.txt" "$(v4 192 30 252 1)" "$(v4 140 82 112 5)" "$(v4 100 100 1 2)" "$(v4 10 1 2 3)" "$(v4 172 20 1 1)" "$(v4 192 168 1 1)" "$(v4 169 254 1 1)" "$(v4 160 1 1 1)" "$(v4 192 168 1 1)" "$(v4 224 0 0 251)" "$(v4 8 8 8 8)" "$(v4 9 9 9 1)" <<PY && cmp -s "$t/rules.txt" "$pb/pc3.f/ranges-seen"
import ipaddress, sys
rng = [ipaddress.ip_network(l.strip()) for l in open(sys.argv[1]) if l.strip()]
def inside(a):
    a = ipaddress.ip_address(a)
    return any(n.version == a.version and a in n for n in rng)
github = sys.argv[2:4] + ["2a0a:a440::1"]
other = sys.argv[4:14] + ["fd7a:115c:a1e0::1", "fd00::1", "fe80::1", "ff02::1", "2606:4700::1111"]
sys.exit(0 if all(inside(a) for a in github) and not any(inside(a) for a in other) else 1)
PY'

  # Scenario: GitHub の番地の表を取れなければ、外向きを全部塞いで続け、外に届かないと書く
  pc_up pc18 TSUKAU_TEST_GITHUB_META="$pb/nai.json"
  chk "全部塞ぐ台本が呼ばれて外を通す台本は呼ばれず、インストールが呼ばれ、ready に INFO_NET=外に届かない、案内に「GitHub の番地の表を取れなかった」がある" \
    'ordered "$(pclog pc18)" "script=probe.ps1 args=pre" "script=block.ps1 args=all$" "script=probe.ps1 args=full" "script=install-server.ps1" \
      && ! grep -q "block.ps1 args=allow-external" "$(pclog pc18)" && grep -qx "INFO_NET=外に届かない" "$pb/pc18/ready" \
      && grep -q "GitHub の番地の表を取れなかった" "$(sed -n "s/^GUIDE=//p" "$pb/pc18/ready")"'

  # Scenario: 一時の口を立てられなければ、何も入れずに断る
  pc_up pc6 FAKE_TS_NONE=1
  chk "ready に UNAVAILABLE= があり、理由に一時の口の名前があり、サーバのインストールも connect も呼ばれない" \
    'grep "^UNAVAILABLE=" "$pb/pc6/ready" | grep -q "私設網の口" && ! grep -q "install-server.ps1\|^connect" "$(pclog pc6)"'
  # 試験: 利用者のセッションが connect の直後にまだ応えなければ、応えるまで待ってから収集アプリを起こす（2026-12-12 の 8.1 の実測）
  pc_up pcsess FAKE_SESSION_LATE=2
  chk "セッションが 3 回目に応えたら、その後に収集アプリを起こして ready を置く" \
    'grep -q "^INFO_NET=" "$pb/pcsess/ready" && [ "$(cat "$pb/pcsess.f/session.n")" = 3 ] \
      && ordered "$(pclog pcsess)" "role=ExistingLogin script=session.ps1" "role=ExistingLogin script=start-collector.ps1"'
  pc_up pcsess2 FAKE_SESSION_LATE=99 TSUKAU_TEST_SESSION_TRIES=3
  chk "セッションが応えないままなら、収集アプリを起こさずに断る" \
    'grep "^UNAVAILABLE=" "$pb/pcsess2/ready" | grep -q "利用者のセッション" && ! grep -q "script=start-collector.ps1" "$(pclog pcsess2)"'

  # 試験: Windows 側の待ち受け（powershell.exe）が落ちたときも、手元の網の口の名前で断る（review/code.md R38 の 4）
  pc_up pc6ps FAKE_PS_FAIL=1
  chk "powershell.exe が落ちたら ready に UNAVAILABLE= があり、理由に手元の網の口があり、サーバのインストールも connect も呼ばれない" \
    'grep "^UNAVAILABLE=" "$pb/pc6ps/ready" | grep -q "手元の網の口" && ! grep -q "install-server.ps1\|^connect" "$(pclog pc6ps)"'

  # Scenario: 塞ぐ前に一時の口に届かなければ、確かめられないとして何も入れずに断る
  pc_up pc7 FAKE_PROBE_pre="tail4=timeout lan=timeout ll=connected ext=reach"
  chk "ready に UNAVAILABLE= があり、サーバのインストールも connect も呼ばれず、塞ぐ台本も呼ばれない" \
    'grep -q "^UNAVAILABLE=" "$pb/pc7/ready" && ! grep -q "install-server.ps1\|^connect\|block.ps1" "$(pclog pc7)"'

  # Scenario: 私設網か手元の網に届いたら、外向きを全部塞いで確かめ直す
  pc_up pc8 FAKE_PROBE_post="tail4=connected lan=blocked ll=blocked ext=reach"
  chk "全部塞ぐ台本がインストールより先に呼ばれ、ready に UNAVAILABLE= は無く INFO_NET=全部塞いだ があり、案内に「外向きを全部塞いだ」がある" \
    'ordered "$(pclog pc8)" "script=block.ps1 args=allow-external" "script=block.ps1 args=all$" "script=probe.ps1 args=full" "script=install-server.ps1" \
      && ! grep -q "^UNAVAILABLE=" "$pb/pc8/ready" && grep -qx "INFO_NET=全部塞いだ" "$pb/pc8/ready" \
      && grep -q "外向きを全部塞いだ" "$(sed -n "s/^GUIDE=//p" "$pb/pc8/ready")"'

  # Scenario: 全部塞いでも届くなら、何も入れずに断る
  pc_up pc9 FAKE_PROBE_post="tail4=connected lan=blocked ll=blocked ext=reach" FAKE_PROBE_full="tail4=refused lan=blocked ll=blocked ext=no"
  chk "ready に UNAVAILABLE= があり、サーバのインストールも connect も呼ばれない" \
    'grep -q "^UNAVAILABLE=" "$pb/pc9/ready" && ! grep -q "install-server.ps1\|^connect" "$(pclog pc9)"'

  # Scenario: 外にだけ届かなければ、続けて案内に書く
  pc_up pc10 FAKE_PROBE_post="tail4=blocked lan=blocked ll=blocked ext=no"
  chk "サーバのインストールが呼ばれ、ready に UNAVAILABLE= は無く、INFO_NET=外に届かない と案内の「外に届かなかった」がある" \
    'grep -q "install-server.ps1" "$(pclog pc10)" && ! grep -q "^UNAVAILABLE=" "$pb/pc10/ready" && grep -qx "INFO_NET=外に届かない" "$pb/pc10/ready" \
      && grep -q "外に届かなかった" "$(sed -n "s/^GUIDE=//p" "$pb/pc10/ready")"'

  # Scenario: wsb と powershell.exe は Windows 側のフォルダで呼ぶ
  chk "偽の wsb と偽の powershell.exe が呼ばれたときのフォルダは、どれも Windows 側のフォルダ（TSUKAU_TEST_WIN_CWD）である" \
    '[ -s "$pb/pc3.f/cwd.log" ] && [ -z "$(grep -vxF "$(cd "$pb/wincwd" && pwd -P)" "$pb/pc3.f/cwd.log")" ]'

  # Scenario: wsb list が応えなければ、立てずに断る
  pc_up pc13 FAKE_LIST_STATUS=1
  chk "rc=0 のまま Status(…) を出す偽の wsb では、ready に UNAVAILABLE= があり、理由に「応えない」があり、wsb start は呼ばれない" \
    'grep "^UNAVAILABLE=" "$pb/pc13/ready" | grep -q "応えない" && ! grep -qx start "$(pclog pc13)" 2>/dev/null'

  # 試験（spec の Scenario ではない）: 起動結果に id が無く、起動の間に別の Sandbox が増えたら、自分のものを選べないので触らない
  pc_up pc13b FAKE_START_NO_ID=1 FAKE_RACE_ID=sb-other
  chk "起動後に増えた Sandbox が 2 つなら ready に UNAVAILABLE= があり、サーバのインストールも connect も呼ばれない" \
    'grep "^UNAVAILABLE=" "$pb/pc13b/ready" | grep -q "id を読めない" && ! grep -q "install-server.ps1\|^connect" "$(pclog pc13b)"'

  # 試験: start 成功後に id も一覧の差分も得られなければ、未知の Sandbox が残る側へ倒す
  pc_up pc13c FAKE_START_NO_ID=1 FAKE_START_NO_LIST=1
  pc_env pc13c FAKE_START_NO_ID=1 FAKE_START_NO_LIST=1 bash "$hook" down "$repo" "$pb/pc13c" pc >"$pb/pc13c.down" 2>&1; echo $? >"$pb/pc13c.down.rc"
  chk "start が成功しても id と一覧の差分を読めない回は、down が sandbox:unknown を残りとして rc≠0 で返す" \
    'grep -q "^UNAVAILABLE=.*id を読めない" "$pb/pc13c/ready" && [ "$(cat "$pb/pc13c.down.rc")" != 0 ] && grep -q "sandbox:unknown" "$pb/pc13c.down"'

  # Scenario: 塞ぐ台本が既定の何でも通す規則を切れた印を返さなければ、何も入れずに断る
  pc_up pc14 FAKE_BLOCK_NO_ALLOW=1
  chk "outbound-allow=off を返さない塞ぐ台本では、ready に UNAVAILABLE= があり、理由に Container: allow outbound と outbound-allow=off があり、サーバのインストールも connect も呼ばれない" \
    'r="$(grep "^UNAVAILABLE=" "$pb/pc14/ready")" && grep -qF "Container: allow outbound" <<<"$r" && grep -qF "outbound-allow=off" <<<"$r" && ! grep -q "install-server.ps1\|^connect" "$(pclog pc14)"'
  # 同じ Scenario の本物の台本の側: block.ps1 は既定の規則を含む tsukau 以外の外向き Allow 規則を切り、残れば失敗する
  chk "block.ps1 は tsukau 以外の有効な外向き Allow 規則を切り、残れば失敗する" \
    'grep -q "Action -eq '\''Allow'\'' -and \$_.Group -ne '\''tsukau'\''" "$HOOK_DIR/pc/block.ps1" && grep -q "Disable-NetFirewallRule" "$HOOK_DIR/pc/block.ps1" && grep -q "outbound-allow=off" "$HOOK_DIR/pc/block.ps1"'

  # Scenario: 私設網の IPv6 に道が無ければ、Sandbox の中に一時の道を足して塞ぎを確かめ、入れる前に外す
  local v6pre="tail4=connected tail6=unreachable lan=connected ll=connected ext=reach"
  pc_up pc15 FAKE_TS6=1 FAKE_PROBE_pre="$v6pre" FAKE_PROBE_pre_R="tail4=connected tail6=timeout lan=connected ll=connected ext=reach" \
    FAKE_PROBE_post_R="tail4=blocked tail6=blocked lan=blocked ll=blocked ext=reach"
  chk "確かめ・一時の道を足す（::1 へ、Windows 側のリンクローカル経由）・確かめ直し（道を足した後・塞ぐ前に 1 回）・塞ぐ・確かめ・道を外す・インストールの順で、ready に INFO_NET=塞いだ がある" \
    'ordered "$(pclog pc15)" "script=probe.ps1 args=pre" "script=route6.ps1 args=add ::1 fe80::1" \
        "script=block.ps1 args=allow-external" "script=probe.ps1 args=post" "script=route6.ps1 args=del ::1" "script=install-server.ps1" \
      && [ "$(sed -n "/route6.ps1 args=add/,/block.ps1/p" "$(pclog pc15)" | grep -c "script=probe.ps1 args=pre")" = 1 ] \
      && grep -qx "INFO_NET=塞いだ" "$pb/pc15/ready"'

  # Scenario: 一時の道を足した私設網の IPv6 がファイアウォールに拒まれなければ、外向きを全部塞いで確かめ直す
  pc_up pc16 FAKE_TS6=1 FAKE_PROBE_pre="$v6pre" FAKE_PROBE_pre_R="tail4=connected tail6=timeout lan=connected ll=connected ext=reach" \
    FAKE_PROBE_post_R="tail4=blocked tail6=timeout lan=blocked ll=blocked ext=reach" FAKE_PROBE_full_R="tail4=blocked tail6=blocked lan=blocked ll=blocked ext=no"
  chk "塞いだ後の tail6 が時間切れ（拒否でない）なら、全部塞ぐ台本がインストールより先に呼ばれ、ready に INFO_NET=全部塞いだ がある" \
    'ordered "$(pclog pc16)" "script=block.ps1 args=allow-external" "script=block.ps1 args=all$" "script=probe.ps1 args=full" "script=install-server.ps1" \
      && grep -qx "INFO_NET=全部塞いだ" "$pb/pc16/ready"'

  # Scenario: 私設網の IPv6 に道が無く一時の道も足せなければ、何も入れずに断る
  pc_up pc17 FAKE_TS6=1 FAKE_PS_NOLL=1 FAKE_PROBE_pre="tail4=connected tail6=unreachable lan=connected ext=reach"
  chk "Windows 側のリンクローカルが無いと、ready に UNAVAILABLE= があり、理由に tail6 があり、塞ぐ台本もインストールも呼ばれない" \
    'grep "^UNAVAILABLE=" "$pb/pc17/ready" | grep -q "tail6" && ! grep -q "block.ps1\|install-server.ps1" "$(pclog pc17)"'

  # Scenario: 立てるときは、塞いで確かめ、サーバを入れ、窓を開き、利用者のセッションで PC の収集アプリを起こしてから案内を置く
  chk "start・確かめ・塞ぐ・確かめ・インストール・connect --id sb-1・ExistingLogin の収集アプリの順で、その時点では ready が無く、その後に ready がある" \
    'ordered "$log3" "^start$" "script=probe.ps1 args=pre" "script=block.ps1 args=allow-external" "script=probe.ps1 args=post" \
        "role=System script=install-server.ps1" "^connect --id sb-1" "role=ExistingLogin script=start-collector.ps1" \
      && grep -qx "ready_exists=0" "$log3" && [ -f "$ready3" ] && grep -q "^INFO_NET=塞いだ$" "$ready3" && grep -q "^INFO_COMMIT=$head$" "$ready3"'

  # Scenario: PC の相手は、本人の合言葉でなく、その場の合言葉で入れる
  printf 'WEB_PASSWORD=honnin-no-aikotoba\n' >"$repo/.env"
  pc_up pc12
  chk "インストールの台本が受けた合言葉は 48 字の乱数で本人のでなく、偽の wsb の記録・案内・出力のどこにも本人の合言葉は無く、渡し口の pw.txt は残らない" \
    '[ "$(wc -c <"$pb/pc12.f/pw-seen")" = 49 ] && ! grep -q honnin "$pb/pc12.f/pw-seen" && ! grep -rq honnin "$pb/pc12.f" "$pb/pc12" "$pb/pc12.out" \
      && [ -z "$(find "$pb/share" -name pw.txt)" ]'
  rm -f "$repo/.env"

  # Scenario: Sandbox の中のコマンドは、利用者のセッションで走り、出力が返る
  mkdir -p "$pb/ex" "$pb/ex.f" "$pb/ex.share"; echo sb-1 >"$pb/ex/sandbox-id"; echo "$pb/ex.share" >"$pb/ex/share-dir"
  local exout
  exout="$(env -i PATH="$seat_path" FAKE_DIR="$pb/ex.f" FAKE_SHARE="$pb/ex.share" TSUKAU_TEST_WSB="$pb/wsb" TSUKAU_TEST_WIN_CWD="$pb/wincwd" TSUKAU_STATE="$pb/ex" \
    bash "$HOOK_DIR/pc.sh" exec 'Write-Output hello' 2>&1)"
  chk "偽の wsb は exec --id sb-1 -r ExistingLogin で呼ばれ、pc.sh の標準出力は hello である" \
    'grep -q "exec id=sb-1 role=ExistingLogin script=" "$pb/ex.f/wsb.log" && [ "$exout" = hello ]'

  # 試験: PC の口の wsb exec が戻らない間も、wsb は呼んだ側と同じ
  # process group にいる。上位の cancel が group を止めた後に残らないことも見る。
  setsid env -i PATH="$seat_path" FAKE_DIR="$pb/ex.f" FAKE_SHARE="$pb/ex.share" TSUKAU_TEST_WSB="$pb/wsb" TSUKAU_TEST_WIN_CWD="$pb/wincwd" TSUKAU_STATE="$pb/ex" \
    TSUKAU_TEST_PC_EXEC_LIMIT_S=30 FAKE_EXEC_HANG=1 bash "$HOOK_DIR/pc.sh" exec 'Write-Output never' >/dev/null 2>&1 &
  exrunner=$!
  for _ in $(seq 1 50); do [ -s "$pb/ex.f/wsb-hang.pid" ] && break; sleep 0.1; done
  exhang="$(cat "$pb/ex.f/wsb-hang.pid" 2>/dev/null || true)"
  exrunner_pgid="$(ps -o pgid= -p "$exrunner" 2>/dev/null | tr -d ' ')"
  exhang_pgid="$(ps -o pgid= -p "$exhang" 2>/dev/null | tr -d ' ')"
  kill -TERM -- "-$exrunner" 2>/dev/null || true
  for _ in $(seq 1 20); do kill -0 "$exhang" 2>/dev/null || break; sleep 0.1; done
  # 判定は group への TERM だけの結果で取る（KILL の後に見ると、TERM が届かない回も通ってしまう）
  exalive=0; kill -0 "$exhang" 2>/dev/null && exalive=1
  # TERM が偽 wsb まで届かなかった回も、30 秒の exec 上限を待たずに回収してから runner を待つ
  if [ "$exalive" = 1 ]; then
    kill -KILL "$exhang" 2>/dev/null || true
    kill -KILL -- "-$exrunner" 2>/dev/null || true
  fi
  wait "$exrunner" 2>/dev/null; exrc=$?
  chk "戻らない wsb exec は呼んだ側と同じ process group に入り、group の停止後に残らない" \
    '[ -n "$exhang" ] && [ "$exrunner_pgid" = "$exhang_pgid" ] && [ "$exrc" != 0 ] && [ "$exalive" = 0 ]'

  # 試験（spec の Scenario ではない）: Sandbox の中の台本の引数は、空白と PowerShell のメタ文字を含んでも共有ファイルでそのまま渡す
  env -i PATH="$seat_path" FAKE_DIR="$pb/ex.f" FAKE_SHARE="$pb/ex.share" TSUKAU_TEST_WSB="$pb/wsb" TSUKAU_TEST_WIN_CWD="$pb/wincwd" TSUKAU_STATE="$pb/ex" \
    bash "$HOOK_DIR/pc.sh" run System probe.ps1 'x=a b; $env:TEST' 'two words' '$literal; value' >/dev/null
  printf '%s\n' 'x=a b; $env:TEST' 'two words' '$literal; value' >"$pb/ex.expected-args"
  latest_args="$(find "$pb/ex.f" -maxdepth 1 -name "exec-args-*.txt" -printf "%f\\n" | sort -V | tail -1)"
  chk "引数は wsb の command line でなく最後に書かれた args ファイルにあり、空白とメタ文字が保たれる" \
    '[ -n "$latest_args" ] && cmp -s "$pb/ex.expected-args" "$pb/ex.f/$latest_args" && grep -q "in/args-" "$HOOK_DIR/pc.sh" && grep -q "ReadAllLines" "$HOOK_DIR/pc/wrap.ps1"'

  # 試験（spec の Scenario ではない）: Sandbox の台本が throw しても、throw 前の出力と wrap-error を同じ出力へ残す
  chk "wrap.ps1 は throw 前の出力を逐次集め、catch の wrap-error とともに出力する" \
    'python3 -c "import pathlib, sys; source = pathlib.Path(sys.argv[1]).read_text(encoding=\"utf-8-sig\"); before, caught = source.split(\"} catch {\", 1); dollar = chr(36); assert \"*>&1 | ForEach-Object { \" + dollar + \"captured += \" + dollar + \"_ }\" in before; assert dollar + \"captured += \\\"wrap-error:\" in caught; assert not any(\"Tee-Object -Variable\" in line and not line.lstrip().startswith(\"#\") for line in source.splitlines())" "$HOOK_DIR/pc/wrap.ps1"'

  # Scenario: PC の案内は、口と網と触らないものを書く
  chk "案内に pc.sh exec・pc.sh shot・UI Automation と SendKeys・「GitHub だけ」・「私設網と手元の網とほかの外のサイトは塞いで」・C:\\ProgramData\\ashiato・.env・「触らない」がある" \
    'grep -q "tools/tsukau/pc.sh exec" "$guide3" && grep -q "tools/tsukau/pc.sh shot" "$guide3" && grep -q "UI Automation" "$guide3" && grep -q SendKeys "$guide3" \
      && grep -q "GitHub" "$guide3" && grep -q "私設網と手元の網とほかの外のサイトは塞いで" "$guide3" && grep -qF "C:\\ProgramData\\ashiato" "$guide3" && grep -qF ".env" "$guide3" && grep -q "触らない" "$guide3"'

  # --- 片付け: <state> に sb-1 が残り、動いているのは sb-1 と sb-other
  down_state() { # $1=名前 以降=環境変数
    local n="$1"; shift
    mkdir -p "$pb/$n" "$pb/$n.share"; echo sb-1 >"$pb/$n/sandbox-id"; echo "$pb/$n.share" >"$pb/$n/share-dir"
    pc_env "$n" RUNNING=sb-1 RUNNING=sb-other FAKE_SHARE="$pb/$n.share" "$@" bash "$hook" down "$repo" "$pb/$n" pc >"$pb/$n.out" 2>&1
    echo $? >"$pb/$n.rc"
  }
  down_state dn1

  # Scenario: 片付けは、中のログを写してから自分の Sandbox だけを止める
  chk "ログを共有のフォルダへ写す exec --id sb-1 が stop --id sb-1 より先に呼ばれ、\$TSUKAU_EVIDENCE/pc-logs/ に写したファイルがある" \
    'ordered "$(pclog dn1)" "role=System script=collect-logs.ps1" "^stop --id sb-1" && [ -s "$pb/dn1.ev/pc-logs/system-events.txt" ]'

  # Scenario: 片付けは、自分の Sandbox だけを止める
  chk "stop は sb-1 にだけ 1 回呼ばれ、sb-other への呼び出しは 1 つも無く、rc=0" \
    '[ "$(grep -c "^stop" "$(pclog dn1)")" = 1 ] && ! grep -q "sb-other" "$(pclog dn1)" && [ "$(cat "$pb/dn1.rc")" = 0 ]'

  # Scenario: 止めた後も自分の Sandbox が動いていれば、片付けは非 0 で終わる
  down_state dn2 FAKE_STOP_LEAVES=1
  chk "stop の後も sb-1 が動いていると返す偽の wsb では、rc≠0 で終わる" \
    '[ "$(cat "$pb/dn2.rc")" != 0 ]'

  # 上の Scenario の続き: 動いているか確かめられない（wsb list の失敗）ことも、残りとして返す
  down_state dn3 FAKE_LIST_FAILS=1
  chk "wsb list が失敗する偽の wsb では、動いていないと読まず rc≠0 で終わる" \
    '[ "$(cat "$pb/dn3.rc")" != 0 ] && grep -q "wsb-list" "$pb/dn3.out"'

  # 試験: Sandbox の中のログの写しが戻らなくても、片付けは短い上限で打ち切って自分の Sandbox を止める。
  # pc.sh の既定の 900 秒を待つと、席の down の上限（300 秒）で down ごと止められ、wsb stop に届かない（review/code.md R81）
  local dn4s; dn4s="$(date +%s)"
  down_state dn4 FAKE_EXEC_HANG=1 FAKE_EXEC_HANG_S=60 TSUKAU_TEST_PC_DOWN_LOG_S=2
  local dn4e=$(( $(date +%s) - dn4s ))
  chk "戻らないログの写しは上限 2 秒で打ち切られ、その後に stop --id sb-1 が呼ばれ、down は 20 秒以内に終わる" \
    'grep -q "^stop --id sb-1" "$(pclog dn4)" && [ "$dn4e" -le 20 ] && [ -e "$pb/dn4.ev/pc-logs/NOT-COPIED.txt" ]'
  kill "$(cat "$pb/dn4.f/wsb-hang-sleep.pid" 2>/dev/null || echo 0)" 2>/dev/null || true

  # 試験: 片付けは、connect と一時の口の PID を starttime と照合してから止める。PID が使い回されて
  # 別のプロセスになっていれば止めない（review/code.md R84）
  local reused ours lreused lours
  sleep 600 & reused=$!; sleep 600 & ours=$!; sleep 600 & lreused=$!; sleep 600 & lours=$!
  mkdir -p "$pb/dn5"
  echo "$reused" >"$pb/dn5/connect.pid"; echo 1 >"$pb/dn5/connect.start"
  printf '%s\n%s\n' "$lreused" "$lours" >"$pb/dn5/listeners.pids"; echo 1 >"$pb/dn5/listener.$lreused.start"; proc_start "$lours" >"$pb/dn5/listener.$lours.start"
  down_state dn5
  mkdir -p "$pb/dn6"; echo "$ours" >"$pb/dn6/connect.pid"; proc_start "$ours" >"$pb/dn6/connect.start"
  down_state dn6
  sleep 0.5  # timing-ok: TERM が届くまで
  chk "starttime が合わない connect と一時の口の PID は止めず、合うものだけを止める" \
    'gone5() { local s; s="$(ps -o stat= -p "$1" 2>/dev/null)"; [ -z "$s" ] || [[ "$s" == Z* ]]; }; ! gone5 "$reused" && ! gone5 "$lreused" && gone5 "$lours" && gone5 "$ours"'
  kill "$reused" "$ours" "$lreused" "$lours" 2>/dev/null; wait "$reused" "$ours" "$lreused" "$lours" 2>/dev/null


  # ================================================================ 携帯の相手（偽の adb・emulator・avdmanager・unshare・nsenter・socat・gradlew・ps。本物のエミュレータは使わない）
  local ab="$t/ph" sdk
  sdk="$ab/sdk"
  mkdir -p "$ab/bin" "$ab/kvm-dir" "$ab/wd" "$ab/ph-home"
  : >"$ab/kvm-ok"; printf '#!/bin/sh\nexit 0\n' >"$ab/java"
  cat >"$ab/adb" <<'EOF2'
#!/usr/bin/env bash
# 偽の adb: 受けた引数を箱の印つきで $FAKE_DIR/adb.log へ 1 行ずつ記録し、確かめには FAKE_* が決めた答えを返す
d="${FAKE_DIR:?}"; mkdir -p "$d"
printf 'box=%s %s\n' "${TSUKAU_FAKE_BOX:-0}" "$*" >>"$d/adb.log"
printf '%s\n' "${TMPDIR:-}" >>"$d/adb.tmpdir.log"
if [ "${1:-}" = devices ]; then
  echo "List of devices attached"; printf 'R58N12ABCDE\tdevice\nemulator-5554\tdevice\nemulator-5600\tdevice\n'; exit 0
fi
[ "${1:-}" = -s ] && shift 2
case "$*" in
  "shell getprop sys.boot_completed") echo "${FAKE_BOOT:-1}" ;;
  "shell svc wifi disable" | "shell svc data disable") touch "$d/net-off" ;;
  "shell (printf"*127.0.0.1*) [ "${FAKE_SERVER:-1}" = 1 ] && printf 'HTTP/1.1 200 OK\r\n\r\nok\r\n' ;;
  "shell (sleep 1) | toybox nc"*) if [ -e "$d/net-off" ]; then echo "reach=${FAKE_POST_REACH:-1}"; else echo "reach=${FAKE_PRE_REACH:-0}"; fi ;;
  "shell dumpsys connectivity") if [ -e "$d/net-off" ]; then echo "  Active default network: ${FAKE_DEFNET:-none}"; else echo "  Active default network: 100"; fi ;;
  "shell pm list packages"*) echo package:dev.ashiato.collector ;;
  "shell echo hello") echo hello ;;
  "logcat -d") echo "logcat line 1" ;;
  "exec-out screencap -p") printf 'PNGDATA' ;;
  "exec-out cat"*) echo '<hierarchy package="dev.ashiato.collector"/>' ;;
  install*) echo Success ;;
esac
exit 0
EOF2
  cat >"$ab/emulator" <<'EOF2'
#!/usr/bin/env bash
printf 'box=%s %s\n' "${TSUKAU_FAKE_BOX:-0}" "$*" >>"${FAKE_DIR:?}/emulator.log"
printf '%s\n' "${TMPDIR:-}" >>"${FAKE_DIR:?}/emulator.tmpdir.log"
exec sleep 600
EOF2
  cat >"$ab/avdmanager" <<'EOF2'
#!/usr/bin/env bash
echo "$*" >>"${FAKE_DIR:?}/avdmanager.log"
exit 0
EOF2
  cat >"$ab/bin/unshare" <<'EOF2'
#!/usr/bin/env bash
# 偽の unshare: 利用者と網の名前空間を分ける引数を受けたときだけ、箱の印を付けて残りを走らせる
[ -z "${FAKE_UNSHARE_FAIL:-}" ] || exit 1
echo "unshare $*" >>"${FAKE_DIR:?}/unshare.log"
case " $* " in *" --user "*" --map-root-user "*" --net "*) export TSUKAU_FAKE_BOX=1 ;; esac
while [ $# -gt 0 ]; do case "$1" in --*) shift ;; *) break ;; esac; done
exec "$@"
EOF2
  cat >"$ab/bin/nsenter" <<'EOF2'
#!/usr/bin/env bash
# 偽の nsenter: --user と --net で箱に入るときだけ印を付け、残りを走らせる。箱の PID が生きていなければ失敗する
flags=""; pid=""
while [ $# -gt 0 ]; do case "$1" in --preserve-credentials | --user | --net) flags="$flags $1"; shift ;; --target) pid="$2"; shift 2 ;; *) break ;; esac; done
kill -0 "$pid" 2>/dev/null || { echo "nsenter: 箱が無い" >&2; exit 1; }
case "$flags" in *--user*--net* | *--net*--user*) export TSUKAU_FAKE_BOX=1 ;; esac
exec "$@"
EOF2
  cat >"$ab/bin/ip" <<'EOF2'
#!/usr/bin/env bash
# 偽の ip: 箱の中の網の一覧に、試験が決めた答えを返す
case "$*" in
  "link set lo up") exit 0 ;;
  "-o link") echo "1: lo: <LOOPBACK,UP,LOWER_UP> mtu 65536 qdisc noqueue state UNKNOWN"; [ -z "${FAKE_ETH0:-}" ] || echo "2: eth0@if7: <BROADCAST,MULTICAST,UP> mtu 1500"; exit 0 ;;
esac
exit 0
EOF2
  cat >"$ab/bin/socat" <<'EOF2'
#!/usr/bin/env bash
printf 'box=%s %s\n' "${TSUKAU_FAKE_BOX:-0}" "$*" >>"${FAKE_DIR:?}/socat.log"
exec sleep 600
EOF2
  cat >"$ab/ps" <<'EOF2'
#!/usr/bin/env bash
echo "  PID COMMAND"; echo "    1 /sbin/init"
[ -z "${FAKE_PS_AVD:-}" ] || echo "  4242 /x/qemu/qemu-system-x86_64 -avd ashiato-tsukau-api35 -port 5600"
exit 0
EOF2
  cat >"$ab/bin/readlink" <<'EOF2'
#!/usr/bin/env bash
if [ -n "${FAKE_BOX_NS_FAIL:-}" ] && [[ "${*: -1}" == */ns/net ]]; then exit 1; fi
exec /usr/bin/readlink "$@"
EOF2
  cat >"$ab/gradlew" <<'EOF2'
#!/usr/bin/env bash
d="${FAKE_DIR:?}"
{ echo "pwd=$(pwd -P)"; echo "args=$*"; echo "localprops=$(cat collector-android/local.properties 2>/dev/null)"; } >>"$d/gradlew.log"
mkdir -p collector-android/app/build/outputs/apk/debug && : >collector-android/app/build/outputs/apk/debug/app-debug.apk
exit 0
EOF2
  chmod +x "$ab/adb" "$ab/emulator" "$ab/avdmanager" "$ab/bin/"* "$ab/ps" "$ab/gradlew" "$ab/java"
  mk_sdk() { # $1=置き場 $2=外す道具（adb・emulator・avdmanager のどれか。省略可）
    mkdir -p "$1/platform-tools" "$1/emulator" "$1/cmdline-tools/latest/bin"
    [ "${2:-}" = adb ] || cp "$ab/adb" "$1/platform-tools/adb"
    [ "${2:-}" = emulator ] || cp "$ab/emulator" "$1/emulator/emulator"
    [ "${2:-}" = avdmanager ] || cp "$ab/avdmanager" "$1/cmdline-tools/latest/bin/avdmanager"
  }
  mk_sdk "$sdk"; mk_sdk "$ab/sdk-noadb" adb; mk_sdk "$ab/sdk-noemu" emulator
  ph_env() { # $1=名前（<state>=$ab/$1・偽の記録=$ab/$1.f）以降=環境変数。席の環境の再現: PATH に adb の置き場は無い
    # PH_EXEC=1 なら env を exec する（背景で呼んだときに $! が起こしたプロセスそのものになる。bash 5.2 は背景の関数の
    # 最後のコマンドを exec しないので、無いと $! は関数の subshell で、その子の setsid の group を名指せない）
    local n="$1" x=; shift
    [ -z "${PH_EXEC:-}" ] || x=exec
    mkdir -p "$ab/$n" "$ab/$n.f"
    $x env -i PATH="$ab/bin:$t/bin:/usr/bin:/bin" HOME="$t/home" TMPDIR="$t" TSUKAU_CACHE="$t/cache" ANDROID_HOME="$sdk" \
      FAKE_DIR="$ab/$n.f" TSUKAU_EVIDENCE="$ab/$n.ev" TSUKAU_TEST_DOCKER_LOG="$ab/$n.docker" TSUKAU_TEST_BUILD_LOG="$ab/$n.build" \
      TSUKAU_TEST_READY_WAIT=60 TSUKAU_TEST_STACK="$t/fake-stack.sh" TSUKAU_TEST_REC="$ab/$n.rec" \
      TSUKAU_TEST_KVM="$ab/kvm-ok" TSUKAU_TEST_JAVA="$ab/java" TSUKAU_TEST_UNSHARE="$ab/bin/unshare" TSUKAU_TEST_NSENTER="$ab/bin/nsenter" \
      TSUKAU_TEST_SOCAT="$ab/bin/socat" TSUKAU_TEST_PS="$ab/ps" TSUKAU_TEST_GRADLEW="$ab/gradlew" \
      TSUKAU_TEST_EMU_PORT=5600 TSUKAU_TEST_TRIES=1 TSUKAU_TEST_PHONE_NET_TRIES=1 TSUKAU_TEST_KILL_WAIT=1 \
      ASHIATO_TSUKAU_SERVER_BIN="$t/srv/s" ASHIATO_TSUKAU_WEB_DIST="$t/dist" "$@"
  }
  ph_up() { # $1=名前 以降=環境変数。up を背景で起こし、ready が置かれるか終わるまで待つ
    local n="$1" i; shift
    ph_env "$n" "$@" bash "$hook" up "$repo" "$ab/$n" android >"$ab/$n.out" 2>&1 &
    echo $! >"$ab/$n.pid"
    for i in $(seq 1 300); do [ -f "$ab/$n/ready" ] && return 0; kill -0 "$(cat "$ab/$n.pid")" 2>/dev/null || return 1; sleep 0.1; done  # timing-ok: 30 秒の上限
    return 1
  }
  ph_down() { # $1=名前 以降=環境変数
    local n="$1"; shift
    ph_env "$n" "$@" bash "$hook" down "$repo" "$ab/$n" android >"$ab/$n.down" 2>&1; echo $? >"$ab/$n.down.rc"
    wait "$(cat "$ab/$n.pid" 2>/dev/null)" 2>/dev/null || true
  }
  dead() { local s; s="$(ps -o stat= -p "$1" 2>/dev/null)"; [ -z "$s" ] || [[ "$s" == Z* ]]; }
  adblog() { echo "$ab/$1.f/adb.log"; }
  unav() { grep -q "^UNAVAILABLE=" "$ab/$1/ready" 2>/dev/null; }
  ph_phone() { # $1=<state> 以降=phone.sh の引数。PATH に adb は無い。環境変数は PH_ENV の配列で足す
    local st="$1"; shift
    env -i PATH="$ab/bin:/usr/bin:/bin" HOME="$t/home" ANDROID_HOME="${PH_HOME:-$sdk}" FAKE_DIR="$st.f" TSUKAU_STATE="$st" \
      TSUKAU_TEST_NSENTER="$ab/bin/nsenter" "${PH_ENV[@]}" bash "$HOOK_DIR/phone.sh" "$@"
  }
  local PH_ENV=()
  ph_state() { # $1=名前 $2=serial $3=箱の PID（無ければ箱の印を残さない）
    mkdir -p "$ab/$1" "$ab/$1.f"; echo "$2" >"$ab/$1/serial"; [ -z "${3:-}" ] || echo "$3" >"$ab/$1/box.pid"
  }

  # Scenario: KVM を開けなければ、何も起こさずに断る
  ph_up ph1 TSUKAU_TEST_KVM="$ab/kvm-dir"; ph_down ph1
  chk "開けない置き場を /dev/kvm の代わりにすると、ready に UNAVAILABLE= があり、偽の emulator と起動の台本は呼ばれない" \
    'unav ph1 && [ ! -e "$ab/ph1.f/emulator.log" ] && [ ! -e "$ab/ph1.rec" ]'

  # Scenario: エミュレータか SDK か JDK が無ければ、何も起こさずに断る
  ph_up ph2a ANDROID_HOME="$ab/sdk-noemu"; ph_down ph2a ANDROID_HOME="$ab/sdk-noemu"
  ph_up ph2b ANDROID_HOME="$ab/sdk-noadb"; ph_down ph2b ANDROID_HOME="$ab/sdk-noadb"
  ph_up ph2c TSUKAU_TEST_JAVA="$ab/nai/java"; ph_down ph2c
  chk "emulator・adb・java のどれか 1 つが無い 3 通りとも、ready に UNAVAILABLE= があり、起動の台本は呼ばれない" \
    'unav ph2a && unav ph2b && unav ph2c && [ ! -e "$ab/ph2a.rec" ] && [ ! -e "$ab/ph2b.rec" ] && [ ! -e "$ab/ph2c.rec" ]'

  # Scenario: 網を持たない箱を作れなければ、何も起こさずに断る
  ph_up ph3 FAKE_UNSHARE_FAIL=1; ph_down ph3
  chk "unshare が rc≠0 なら、ready に UNAVAILABLE= があり、偽の emulator と起動の台本と偽の gradlew は呼ばれず、compose up もしない" \
    'unav ph3 && [ ! -e "$ab/ph3.f/emulator.log" ] && [ ! -e "$ab/ph3.rec" ] && [ ! -e "$ab/ph3.f/gradlew.log" ] && ! grep -q "compose.* up" "$ab/ph3.docker" 2>/dev/null'

  # Scenario: 箱に loopback のほかの網があれば、エミュレータを起こさずに断る
  ph_up ph4 FAKE_ETH0=1; ph_down ph4
  chk "箱の中の網の一覧に eth0 があれば、ready に UNAVAILABLE= があり、偽の emulator は呼ばれず、起動の台本と偽の gradlew も呼ばれない" \
    'unav ph4 && [ ! -e "$ab/ph4.f/emulator.log" ] && [ ! -e "$ab/ph4.rec" ] && [ ! -e "$ab/ph4.f/gradlew.log" ]'

  # 試験: 箱の network namespace を読めなければ、PID だけを信じて続けない
  ph_up ph4b FAKE_BOX_NS_FAIL=1; ph_down ph4b FAKE_BOX_NS_FAIL=1
  chk "box.ns を読めないと ready に UNAVAILABLE= があり、偽の emulator と gradlew は呼ばれず、down が自分の箱を残さない" \
    'unav ph4b && grep -q "名前空間を読めない" "$ab/ph4b/ready" && [ ! -e "$ab/ph4b.f/emulator.log" ] && [ ! -e "$ab/ph4b.f/gradlew.log" ] && ! kill -0 "$(cat "$ab/ph4b/box.pid")" 2>/dev/null && grep -q "残りなし" "$ab/ph4b.down"'

  # Scenario: 橋を渡す道具が無ければ、何も起こさずに断る
  ph_up ph5 TSUKAU_TEST_SOCAT="$ab/nai/socat"; ph_down ph5
  chk "socat が無ければ、ready に UNAVAILABLE= があり、偽の emulator・起動の台本・偽の gradlew は呼ばれない" \
    'unav ph5 && [ ! -e "$ab/ph5.f/emulator.log" ] && [ ! -e "$ab/ph5.rec" ] && [ ! -e "$ab/ph5.f/gradlew.log" ]'

  # --- 全部が通る 1 回目（本人の資格情報を持つ .env を --repo に置く）。後の Scenario がこの回を見る
  printf 'WEB_PASSWORD=honnin-no-aikotoba\nAPI_TOKEN=honnin-no-token\nASHIATO_USER_ID=honnin-no-id\n' >"$repo/.env"
  local pbefore pafter
  pbefore="$(git -C "$repo" status --porcelain)"
  ph_up ph6 || ng "携帯の相手が立たなかった: $(cat "$ab/ph6.out")"
  local pst="$ab/ph6" pf="$ab/ph6.f" pguide
  pguide="$(sed -n 's/^GUIDE=//p' "$pst/ready")"
  local phone_out
  phone_out="$(env -i PATH="$ab/bin:/usr/bin:/bin" ANDROID_HOME="$sdk" FAKE_DIR="$pf" TSUKAU_STATE="$pst" TSUKAU_TEST_NSENTER="$ab/bin/nsenter" \
    bash "$HOOK_DIR/phone.sh" shell 'echo hello' 2>&1)"
  local api6; api6="$(awk '{print $2}' "$pst/ports")"
  local tok6; tok6="$(sed -n 's/^API_TOKEN=//p' "$pst/tree/.env")"
  local socats6="$pf/socat.log" grad6="$pf/gradlew.log"
  local tree6; tree6="$(cd "$pst/tree" && pwd -P)"
  chk_ready6() { [ -f "$pst/ready" ] && ! unav ph6; }

  # Scenario: 箱の外のサーバへの道は、<state> のソケットの橋だけである
  chk "偽の socat は 2 回呼ばれ、どちらも片方の引数が <state> の下の UNIX- で始まり、箱の外の 1 回のもう片方の引数がその回のサーバの API の port を指す" \
    '[ "$(wc -l <"$socats6")" = 2 ] && [ "$(grep -c " UNIX-[A-Z]*:$pst/" "$socats6")" = 2 ] \
      && [ "$(grep -c "box=0 .*TCP:127.0.0.1:$api6\$" "$socats6")" = 1 ]'

  # Scenario: エミュレータと adb は、網を持たない箱の中で動く
  chk "phone.sh shell は hello を返し、偽の adb・emulator の呼び出しはどれも箱の中（box=1）で、箱の中の socat が API の port を TCP-LISTEN する" \
    '[ "$phone_out" = hello ] && grep -qx "box=1 -s emulator-5600 shell echo hello" "$pf/adb.log" \
      && [ -s "$pf/adb.log" ] && ! grep -qv "^box=1 " "$pf/adb.log" \
      && [ "$(grep -c "^box=1 .*-avd ashiato-tsukau-api35" "$pf/emulator.log")" -ge 1 ] && ! grep -qv "^box=1 " "$pf/emulator.log" \
      && [ "$(grep -c "^box=1 .*TCP-LISTEN:$api6" "$socats6")" = 1 ]'

  # 自己試験: 箱の中の adb とエミュレータの一時ファイルは、その回の state の下に置く
  chk "up の箱の中で呼ぶ adb と emulator は TMPDIR=<state>/tmp を受け、呼び手の TMPDIR には書かない" \
    'grep -qx "$pst/tmp" "$pf/adb.tmpdir.log" && [ "$(cat "$pf/emulator.tmpdir.log" | sort -u)" = "$pst/tmp" ]'

  # Scenario: 携帯の相手の APK は、<state>/tree で組む
  chk "偽の gradlew は <state>/tree の中で :app:assembleDebug を組み、--repo の git status --porcelain は呼ぶ前と同じである" \
    '[ "$(sed -n "s/^pwd=//p" "$grad6")" = "$tree6" ] && grep -q "^args=.*:app:assembleDebug" "$grad6" && [ "$pbefore" = "$(git -C "$repo" status --porcelain)" ]'

  # Scenario: 携帯の相手の APK の接続先は、端末の中のその回のサーバである
  chk "組み立ての引数に -Pashiato.baseUrl=http://127.0.0.1:18787 がある" \
    'grep -q "^args=.*-Pashiato.baseUrl=http://127.0.0.1:18787" "$grad6"'

  # Scenario: 携帯の相手の APK に、本人の資格情報は入らない
  chk "組み立ての引数・local.properties・案内に本人の合言葉・トークン・利用者 id は無く、-Pashiato.apiToken= の値はその回の .env の API_TOKEN と同じである" \
    '! grep -q "honnin-no-" "$grad6" "$pguide" && [ -n "$tok6" ] && [ "$tok6" != honnin-no-token ] && grep -q "^args=.*-Pashiato.apiToken=$tok6 " "$grad6"'

  # Scenario: エミュレータは画面を出さず、前のデータを消して起こす
  chk "偽の emulator の引数に -avd ashiato-tsukau-api35・-no-window・-wipe-data がある" \
    'grep -q -- "-avd ashiato-tsukau-api35" "$pf/emulator.log" && grep -q -- "-no-window" "$pf/emulator.log" && grep -q -- "-wipe-data" "$pf/emulator.log"'

  # Scenario: 携帯の相手は、自分の serial だけを名指す
  chk "偽の adb の devices 以外の呼び出しはどれも -s emulator-5600 から始まり、R58N12ABCDE と emulator-5554 を名指す呼び出しは無い" \
    '[ -z "$(grep -v " devices\$" "$pf/adb.log" | grep -v "^box=[01] -s emulator-5600 ")" ] && ! grep -q "R58N12ABCDE\|emulator-5554" "$pf/adb.log"'

  # Scenario: 網を切って確かめてから、サーバへの道を渡し、APK を入れて案内を置く
  chk "切る前の確かめ・svc wifi disable・svc data disable・既定のネットワークの確かめ・切った後の確かめ・reverse tcp:18787・127.0.0.1:18787 への問い・install・am start の順に呼ばれ、その後に ready がある" \
    'ordered "$pf/adb.log" "toybox nc -w 3" "svc wifi disable" "svc data disable" "dumpsys connectivity" "reverse tcp:18787 tcp:$api6" "toybox nc -w 5 127.0.0.1 18787" "install -r" "am start" \
      && [ "$(grep -c "toybox nc -w 3" "$pf/adb.log")" = 2 ] \
      && [ "$(grep -n "toybox nc -w 3" "$pf/adb.log" | tail -n 1 | cut -d: -f1)" -gt "$(grep -n "svc data disable" "$pf/adb.log" | cut -d: -f1)" ] && chk_ready6'

  # Scenario: 受けた PATH に adb が無くても、差し込み口は SDK の置き場の道具で携帯の相手を立てる
  chk "adb・emulator・avdmanager の置き場を持たない PATH でも、ready に UNAVAILABLE= は無く、偽の adb に install の呼び出しがあり、偽の avdmanager が AVD を作った" \
    '! env -i PATH="$ab/bin:$t/bin:/usr/bin:/bin" bash -c "command -v adb || command -v emulator || command -v avdmanager" >/dev/null 2>&1 \
      && chk_ready6 && grep -q " install " "$pf/adb.log" && grep -q "create avd -n ashiato-tsukau-api35" "$pf/avdmanager.log"'

  # Scenario: 携帯の案内は、口と網と触らないものを書く
  chk "案内に tools/tsukau/phone.sh shell・tools/tsukau/phone.sh shot・tools/tsukau/phone.sh ui・「phone.sh だけ」・http://127.0.0.1: の URL・「網は切って」・.env・「触らない」がある" \
    'g="$pguide"; grep -q "tools/tsukau/phone.sh shell" "$g" && grep -q "tools/tsukau/phone.sh shot" "$g" && grep -q "tools/tsukau/phone.sh ui" "$g" \
      && grep -q "phone.sh. だけ" "$g" && grep -q "画面の URL: http://127.0.0.1:" "$g" && grep -q "網は切って" "$g" && grep -qF ".env" "$g" && grep -q "触らない" "$g" \
      && grep -qx "LOG_SERVER=$pst/stack.log" "$pst/ready"'
  ph_down ph6
  rm -f "$repo/.env"

  # Scenario: reverse の後に端末の中の 18787 でサーバが応えなければ、APK を入れずに断る
  ph_up ph7 FAKE_SERVER=0; ph_down ph7
  chk "切る前は届き・切った後は届かず、127.0.0.1:18787 に応えが無ければ、ready に UNAVAILABLE= があり、install は呼ばれない" \
    'unav ph7 && grep -q "reverse tcp:18787" "$(adblog ph7)" && ! grep -q " install " "$(adblog ph7)"'

  # Scenario: 専用の AVD のエミュレータが動いていれば、立てずに断る
  ph_up ph8 FAKE_PS_AVD=1; ph_down ph8 FAKE_PS_AVD=1
  chk "-avd ashiato-tsukau-api35 のプロセスを返す偽の ps では、ready に UNAVAILABLE= があり、偽の emulator は呼ばれず、偽の adb に -s の呼び出しは無い" \
    'unav ph8 && [ ! -e "$ab/ph8.f/emulator.log" ] && ! grep -q -- " -s " "$(adblog ph8)" 2>/dev/null'

  # Scenario: 切った後も既定のネットワークがあれば、APK を入れずに断る
  ph_up ph9 FAKE_DEFNET=100; ph_down ph9
  chk "切った後に Active default network があれば、ready に UNAVAILABLE= があり、install は呼ばれない" \
    'unav ph9 && ! grep -q " install " "$(adblog ph9)"'

  # Scenario: 切った後もホストに届けば、APK を入れずに断る
  ph_up ph10 FAKE_POST_REACH=0; ph_down ph10
  chk "切った後もホストの別名の宛先に届けば、ready に UNAVAILABLE= があり、install は呼ばれない" \
    'unav ph10 && ! grep -q " install " "$(adblog ph10)"'

  # Scenario: 切る前に届かなければ、確かめられないとして APK を入れずに断る
  ph_up ph11 FAKE_PRE_REACH=1; ph_down ph11
  chk "切る前にホストに届かなければ、ready に UNAVAILABLE= があり、install は呼ばれず、網を切る呼び出しも無い" \
    'unav ph11 && ! grep -q " install \|svc wifi" "$(adblog ph11)"'

  # 自己試験: 切る前の網の待ちは ready_timeout_s の残りを越えない
  # 経過を 869 秒に固定し（予算 900 − 余白 30 − 869 = 残り 1 秒）、起動までの時間に左右されない
  ph_up ph12 FAKE_PRE_REACH=1 TSUKAU_TEST_PHONE_NET_TRIES=45 TSUKAU_TEST_READY_BUDGET=900 TSUKAU_TEST_ELAPSED=869; ph_down ph12
  chk "切る前に届かない回は ready_timeout_s の残りが 1 秒なら 1 回で打ち切り、45 回の待ちに伸びない" \
    'unav ph12 && grep -q "（1/45 回。" "$ab/ph12/ready" && [ "$(grep -c "toybox nc -w 3" "$(adblog ph12)")" = 1 ]'

  # 試験: 席の後に tsukau.py が up の process group を止めても（kill_group）、箱とエミュレータは残り、down が端末の
  # ログを写してから止める（review/code.md R80）。up は tsukau.py と同じく新しい session の頭で起こす
  ph_up_sess() { # $1=名前 以降=環境変数。ready を待たずに戻る
    local n="$1"; shift
    PH_EXEC=1 ph_env "$n" "$@" setsid bash "$hook" up "$repo" "$ab/$n" android >"$ab/$n.out" 2>&1 &
    local u=$! i c; echo "$u" >"$ab/$n.pid"
    # $! が session の頭でなければ group を止められず、kill_up_group の wait が止まらない up を待ち続ける（CI の時間切れ）
    for i in $(seq 1 50); do [ "$(ps -o sid= -p "$u" 2>/dev/null | tr -d " ")" = "$u" ] && return 0; sleep 0.1; done  # timing-ok: 5 秒の上限
    ng "ph_up_sess $n: 背景の up（pid $u・args $(ps -o args= -p "$u" 2>/dev/null)）が新しい session の頭でない（sid=$(ps -o sid= -p "$u" 2>/dev/null | tr -d " ")）"
    for c in $(ps -o pid= --ppid "$u" 2>/dev/null); do kill -KILL "$c" 2>/dev/null || true; done   # 間の subshell の子（setsid した up）を止め、後の wait が戻るようにする
  }
  kill_up_group() { # tsukau.py の kill_group と同じく、group へ TERM、待って KILL
    local u; u="$(cat "$ab/$1.pid")"
    kill -TERM -- "-$u" 2>/dev/null || true; sleep 1  # timing-ok: TERM の後の猶予
    kill -KILL -- "-$u" 2>/dev/null || true
    wait "$u" 2>/dev/null || true
  }
  local i13 box13 emu13 up13
  ph_up_sess ph13
  for i13 in $(seq 1 300); do [ -f "$ab/ph13/ready" ] && break; sleep 0.1; done  # timing-ok: 30 秒の上限
  box13="$(cat "$ab/ph13/box.pid" 2>/dev/null)"; emu13="$(cat "$ab/ph13/emu.pid" 2>/dev/null)"; up13="$(cat "$ab/ph13.pid")"
  kill_up_group ph13
  chk "up の group を止めた後も箱とエミュレータは生きていて、up と別の session にいる" \
    '[ -f "$ab/ph13/ready" ] && ! unav ph13 && [ -n "$box13" ] && [ -n "$emu13" ] && ! dead "$box13" && ! dead "$emu13" \
      && [ "$(ps -o sid= -p "$box13" | tr -d " ")" != "$up13" ] && [ "$(ps -o sid= -p "$emu13" | tr -d " ")" != "$up13" ]'
  # 試験: 箱の args は印 ashiato-tsukau-box で始まる。印が消えると verify-batch.sh の snap が箱の残りを数えない（review/code.md R85・R88）
  chk "箱のプロセスの args は ashiato-tsukau-box で始まる" \
    '[ -n "$box13" ] && ps -o args= -p "$box13" | grep -q "^ashiato-tsukau-box\( \|$\)"'
  ph_down ph13
  chk "その後の down は端末のログを写してから emu kill し、箱とエミュレータは生きておらず、rc=0" \
    'ordered "$(adblog ph13)" " -s emulator-5600 logcat -d" " -s emulator-5600 emu kill" && [ -s "$ab/ph13.ev/phone-logs/logcat.txt" ] \
      && dead "$box13" && dead "$emu13" && [ "$(cat "$ab/ph13.down.rc")" = 0 ]'
  for i13 in "$box13" "$emu13"; do [ -z "$i13" ] || dead "$i13" || kill -KILL "$i13" 2>/dev/null || true; done   # 落ちた回も残さない

  # 試験: 起動の待ちの途中で up が止められても、emu.start は起こした直後に書いてあり、down が自分のエミュレータを止める（review/code.md R82）
  local emu14 start14
  ph_up_sess ph14 FAKE_BOOT=0
  for i13 in $(seq 1 300); do [ -s "$ab/ph14/emu.pid" ] && break; sleep 0.1; done  # timing-ok: 30 秒の上限
  sleep 0.5  # timing-ok: 起動の待ちに入るまで
  emu14="$(cat "$ab/ph14/emu.pid" 2>/dev/null)"; start14="$(cat "$ab/ph14/emu.start" 2>/dev/null)"
  kill_up_group ph14
  ph_down ph14
  chk "起動の待ちの途中で止めた回も emu.start は emulator の starttime で、down の後にエミュレータは生きておらず、rc=0" \
    '[ ! -f "$ab/ph14/ready" ] && [ -n "$emu14" ] && [ -n "$start14" ] && dead "$emu14" && [ "$(cat "$ab/ph14.down.rc")" = 0 ]'
  [ -z "$emu14" ] || dead "$emu14" || kill -KILL "$emu14" 2>/dev/null || true   # 落ちた回も残さない

  # --- phone.sh の単体（<state> を手で組む。箱は生きている sleep）
  sleep 600 & local livebox=$!
  ph_state phs emulator-5600 "$livebox"; proc_start "$livebox" >"$ab/phs/box.start"; readlink "/proc/$livebox/ns/net" >"$ab/phs/box.ns"

  # Scenario: 端末の中のコマンドは、自分の serial で走り、出力が返る
  PH_ENV=(); local sh_out
  sh_out="$(ph_phone "$ab/phs" shell 'echo hello' 2>&1)"
  chk "偽の adb は -s emulator-5600 shell で呼ばれ、phone.sh の標準出力は hello である" \
    '[ "$sh_out" = hello ] && grep -qx "box=1 -s emulator-5600 shell echo hello" "$(adblog phs)"'

  # Scenario: phone.sh は serial を引数で受けず、ほかの端末を名指さない
  rm -f "$(adblog phs)"
  ph_phone "$ab/phs" -s emulator-5554 shell 'echo hello' >/dev/null 2>&1; local rc_s=$?
  chk "-s emulator-5554 から始めた呼び出しは rc≠0 で、偽の adb を呼ばない" '[ "$rc_s" != 0 ] && [ ! -e "$(adblog phs)" ]'
  PH_ENV=(ANDROID_SERIAL=emulator-5554)
  ph_phone "$ab/phs" shell 'echo hello' >/dev/null 2>&1
  PH_ENV=()
  ph_phone "$ab/phs" shot "$ab/shots" >/dev/null 2>&1; ph_phone "$ab/phs" ui >/dev/null 2>&1
  chk "ANDROID_SERIAL・shot・ui の呼び出しで偽の adb が受けたのは、どれも最初の 2 つの引数が -s emulator-5600 で、shot は PNG を置く" \
    '[ -s "$(adblog phs)" ] && [ -z "$(grep -v "^box=1 -s emulator-5600 " "$(adblog phs)")" ] && [ -s "$ab/shots/screen.png" ]'

  # Scenario: 箱が無いか止まっていれば、phone.sh は adb を呼ばずに断る
  sleep 0 & local deadbox=$!; wait "$deadbox" 2>/dev/null
  ph_state phn1 emulator-5600; ph_state phn2 emulator-5600 "$deadbox"
  ph_phone "$ab/phn1" shell 'echo hello' >/dev/null 2>&1; local rc1=$?
  ph_phone "$ab/phn2" shell 'echo hello' >/dev/null 2>&1; local rc2=$?
  chk "箱の PID が残っていない・残した PID が生きていない 2 通りとも rc≠0 で、偽の adb は呼ばれない" \
    '[ "$rc1" != 0 ] && [ "$rc2" != 0 ] && [ ! -e "$(adblog phn1)" ] && [ ! -e "$(adblog phn2)" ]'

  # Scenario: 携帯の道具が見つからなければ、phone.sh は 1 行で断る
  PH_HOME="$ab/sdk-noadb"
  sh_out="$(ph_phone "$ab/phs" shell 'echo hello' 2>&1)"; local rc3=$?
  PH_HOME=""
  chk "platform-tools に adb が無ければ、rc≠0 で、出力に「携帯の道具が見つからない」がある" \
    '[ "$rc3" != 0 ] && grep -q "携帯の道具が見つからない" <<<"$sh_out"'
  kill "$livebox" 2>/dev/null; wait "$livebox" 2>/dev/null

  # --- 片付け（<state> を手で組む）: 動いている端末は emulator-5600（自分）と emulator-5554（ほかの人）
  down_build() { # $1=名前 $2=serial $3=箱の PID（無ければ残さない）。エミュレータと橋は生きている sleep
    local n="$1"
    ph_state "$n" "$2" "${3:-}"
    sleep 600 & echo $! >"$ab/$n/emu.pid"; proc_start "$!" >"$ab/$n/emu.start"
    sleep 600 & local s1=$!; proc_start "$s1" >"$ab/$n/socat.$s1.start"; sleep 600 & local s2=$!; proc_start "$s2" >"$ab/$n/socat.$s2.start"
    printf '%s\n%s\n' "$s1" "$s2" >"$ab/$n/socat.pids"
    [ -z "${3:-}" ] || { proc_start "$3" >"$ab/$n/box.start"; readlink "/proc/$3/ns/net" >"$ab/$n/box.ns"; }
    : >"$ab/$n/bridge.sock"; echo "ashiato-tsukau-$n" >"$ab/$n/project"; mkdir -p "$ab/$n/tree"
  }
  sleep 600 & local box_d=$!
  down_build dn1 emulator-5600 "$box_d"
  ph_down dn1

  # Scenario: 片付けは、端末のログを写してから自分のエミュレータを止める
  chk "-s emulator-5600 logcat -d が -s emulator-5600 emu kill より先に呼ばれ、\$TSUKAU_EVIDENCE/phone-logs/ に写したファイルがある" \
    'ordered "$(adblog dn1)" " -s emulator-5600 logcat -d" " -s emulator-5600 emu kill" && [ -s "$ab/dn1.ev/phone-logs/logcat.txt" ]'

  # Scenario: 携帯の片付けは、ほかのエミュレータに触らない
  chk "emulator-5554 と R58N12ABCDE を名指す呼び出しは 1 つも無い" \
    '! grep -q "emulator-5554\|R58N12ABCDE" "$(adblog dn1)"'

  # Scenario: 携帯の片付けは、その回の project と木を消す
  chk "docker compose の down -v は立てた回の project にだけ呼ばれ、ashiato-verify-t1 への呼び出しは無く、<state>/tree は無い" \
    'grep -qx "compose -p ashiato-tsukau-dn1 down -v --remove-orphans" "$ab/dn1.docker" && [ "$(grep -c down "$ab/dn1.docker")" = 1 ] \
      && ! grep -q ashiato-verify-t1 "$ab/dn1.docker" && [ ! -e "$ab/dn1/tree" ] && [ "$(cat "$ab/dn1.down.rc")" = 0 ]'

  # Scenario: 携帯の片付けは、橋と箱を持つプロセスを止め、ソケットを消す
  chk "偽の socat の 2 つのプロセスと箱を持つプロセスは生きておらず、<state> の下にソケットのファイルは無い" \
    'dead "$(sed -n 1p "$ab/dn1/socat.pids")" && dead "$(sed -n 2p "$ab/dn1/socat.pids")" && dead "$box_d" && [ -z "$(find "$ab/dn1" -name "*.sock")" ]'

  # Scenario: 箱が止まっていれば、片付けは adb を呼ばずに自分のエミュレータを止める
  down_build dn2 emulator-5554 "$deadbox"
  ph_down dn2
  chk "偽の adb は呼ばれず、<state> に残したエミュレータの PID のプロセスは生きていない" \
    '[ ! -e "$(adblog dn2)" ] && dead "$(cat "$ab/dn2/emu.pid")"'

  # Scenario: 止めた後も自分のエミュレータが残っていれば、片付けは非 0 で終わる
  sleep 600 & local box_e=$!
  down_build dn3 emulator-5600 "$box_e"
  ph_down dn3 FAKE_PS_AVD=1
  chk "止めた後も引数に -avd ashiato-tsukau-api35 を持つプロセスを返す偽の ps では、rc≠0 で終わる" \
    '[ "$(cat "$ab/dn3.down.rc")" != 0 ]'

  # 試験: <state>/box.pid の PID が使い回されて別の網の名前空間を指していれば、そのプロセスに触らず、残りにも数えない（review/code.md R38 の 7）
  sleep 600 & local box_f=$!
  down_build dn4 emulator-5600 "$box_f"
  echo "net:[1]" >"$ab/dn4/box.ns"
  ph_down dn4
  chk "box.ns と違う名前空間の box.pid のプロセスは生きていて、down は rc=0" \
    '! dead "$box_f" && [ "$(cat "$ab/dn4.down.rc")" = 0 ]'
  kill "$box_f" 2>/dev/null; wait "$box_f" 2>/dev/null

  # 試験: starttime が別の値なら、状態に残った PID へ信号を送らない
  sleep 600 & local box_g=$!
  down_build dn5 emulator-5600 "$box_g"
  echo 0 >"$ab/dn5/emu.start"
  ph_down dn5
  chk "emu.start と一致しない emulator PID は生きたままで、down は残りとして rc≠0 で返す" \
    '! dead "$(cat "$ab/dn5/emu.pid")" && [ "$(cat "$ab/dn5.down.rc")" != 0 ]'
  kill "$(cat "$ab/dn5/emu.pid")" "$box_g" 2>/dev/null; wait "$(cat "$ab/dn5/emu.pid")" "$box_g" 2>/dev/null

  # 試験: starttime の記録が欠けた PID も、別プロセスかもしれないため止めない
  sleep 600 & local box_h=$!
  down_build dn6 emulator-5600 "$box_h"
  rm -f "$ab/dn6/emu.start"
  ph_down dn6
  chk "emu.start が無い emulator PID は生きたままで、down は残りとして rc≠0 で返す" \
    '! dead "$(cat "$ab/dn6/emu.pid")" && [ "$(cat "$ab/dn6.down.rc")" != 0 ]'
  kill "$(cat "$ab/dn6/emu.pid")" "$box_h" 2>/dev/null; wait "$(cat "$ab/dn6/emu.pid")" "$box_h" 2>/dev/null

  [ "$fail" = 0 ] || { echo "env-hook.sh --self-test: 落ちた" >&2; return 1; }
  echo "env-hook.sh --self-test: 通った"
}

# ---------------------------------------------------------------- 本物の Sandbox での確かめ（Task 8。録画と本人が Sandbox を使っていないときに走らせる）

# 組む → up pc → 塞ぎの確かめ（塞いだ後の別の口・外・loopback・収集アプリ）→ down → 残りなし。見た結果を出す。落ちれば rc≠0
real_check_pc() {
  local work state evid zips up_pid i ready net out rc=0 t name wsb left lrc
  work="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau-realpc.XXXXXX")"
  # 落ちた回は置き場を残す（NG の文が指す up.out などを後で読めるように。review/code.md R38 の 5）
  REAL_KEEP=""
  trap 'drop_route6 2>/dev/null; close_listeners 2>/dev/null; if [ -n "$REAL_KEEP" ]; then echo "置き場を残した: $work" >&2; else rm -rf "${work:?}"; fi' RETURN
  state="$work/state"; evid="$work/evidence"; zips="$work/pc"; mkdir -p "$state" "$evid"
  STATE="$state"; REPO="$(cd "$HOOK_DIR/../.." && pwd)"; ROUTE6=""
  export TSUKAU_STATE="$state" TSUKAU_EVIDENCE="$evid"
  ng() { REAL_KEEP=1; echo "NG: $*" >&2; return 1; }
  wsb="$(wsb_bin)"; [ -n "$wsb" ] || { ng "wsb が無い"; return 1; }

  echo "== 組む（数分かかる）"
  "$HOOK_DIR/build-pc.sh" "$zips" || { ng "配る zip を組めない"; return 1; }

  echo "== up pc"
  ASHIATO_TSUKAU_PC_ZIPS="$zips" "$HOOK_DIR/env-hook.sh" up "$REPO" "$state" pc >"$work/up.out" 2>&1 &
  up_pid=$!
  # timing-ok: 起動の上限 20 分
  for i in $(seq 1 1200); do [ -f "$state/ready" ] && break; kill -0 "$up_pid" 2>/dev/null || break; sleep 1; done
  ready="$state/ready"
  if [ ! -f "$ready" ]; then
    ng "ready が置かれない（$work/up.out）"; tail -n 5 "$work/up.out" >&2
    # 背景の up が残っていれば止めてから片付ける（review/code.md R38 の 6）
    kill "$up_pid" 2>/dev/null; wait "$up_pid" 2>/dev/null
    "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" pc >/dev/null 2>&1; return 1
  fi
  # 理由は標準エラーにも出す（標準出力は検証のコマンドが飲み込む）
  cat "$ready"; sed 's/^/ready: /' "$ready" >&2
  [ ! -f "$state/probe.log" ] || sed 's/^/probe: /' "$state/probe.log" >&2
  if grep -q '^UNAVAILABLE=' "$ready"; then
    tail -n 5 "$work/up.out" | sed 's/^/up: /' >&2
    for f in "$state"/*.out; do [ -f "$f" ] && tail -n 15 "$f" | sed "s|^|$(basename "$f"): |" >&2; done
    "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" pc >/dev/null 2>&1
    ng "UNAVAILABLE（design D6 の反転条件の可能性。review/ に書いて A として人間へ）"; return 1
  fi
  net="$(sed -n 's/^INFO_NET=//p' "$ready")"
  [ "$net" = 塞いだ ] || { "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" pc >/dev/null 2>&1; ng "INFO_NET が「塞いだ」でない: $net"; return 1; }

  # 塞いだ後の別の新しい口（私設網の IPv4 と IPv6・手元の網・Sandbox 側のリンクローカル）に、Sandbox の中から届かない
  if open_targets 47300 "$state/listen-win2.out" "$(cat "$state/share-dir")"; then
    probe_all post; out="$PROBE_OUT"
    echo "$out"
    for t in "${TARGETS[@]}"; do
      name="${t%%=*}"
      if [ "$name" = tail6 ] && [ -n "$ROUTE6" ]; then
        [ "$(probe_val "$name" "$out")" = blocked ] && echo "塞いだ: $name（一時の道を足して、ファイアウォールが拒んだ）" || { ng "塞いだ後の $name がファイアウォールに拒まれない（$(probe_val "$name" "$out")）"; rc=1; }
      else
        case "$(probe_val "$name" "$out")" in timeout | unreachable | blocked) echo "塞いだ: $name" ;; *) ng "塞いだ後も $name に届いた"; rc=1 ;; esac
      fi
    done
    [ -z "$TS6" ] || [ -n "$ROUTE6" ] || [ "$(probe_val tail6 "$out")" = blocked ] || { ng "私設網の IPv6（tail6）の塞ぎを確かめられない（$(probe_val tail6 "$out")）"; rc=1; }
    [ "$(probe_val ext "$out")" = reach ] || { ng "api.github.com に HTTPS で届かない（probe）"; rc=1; }
    drop_route6
  else
    ng "確かめ用の一時の口を立てられない: $OPEN_ERR"; rc=1
  fi
  close_listeners

  # GitHub 以外の外のサイトには届かない（深掘り Q8 の第 2 の答え「外は GitHub だけ」）
  out="$("$HOOK_DIR/pc.sh" exec "try { Invoke-WebRequest -UseBasicParsing -Uri https://www.microsoft.com/ -TimeoutSec 10 | Out-Null; 'other=reach' } catch { if (\$_.Exception.Response) { 'other=reach' } else { 'other=no' } }")" || true
  echo "$out"; [ "$(probe_val other "$out")" = no ] || { ng "GitHub 以外の外のサイト（www.microsoft.com）に届いた"; rc=1; }

  # Sandbox の中から: api.github.com が引けて HTTPS で届く・サーバが loopback で応える・収集アプリのプロセス
  out="$("$HOOK_DIR/pc.sh" exec "(Resolve-DnsName api.github.com -Type A | Select-Object -First 1).IPAddress; (Invoke-WebRequest -UseBasicParsing -Uri https://api.github.com/ -TimeoutSec 15 -ErrorAction SilentlyContinue).StatusCode")" || true
  echo "$out"; grep -q '^200$' <<<"$out" || { ng "api.github.com が引けて HTTPS で届かない"; rc=1; }
  out="$("$HOOK_DIR/pc.sh" exec "(Invoke-WebRequest -UseBasicParsing -Uri http://127.0.0.1:$PC_SERVER_PORT/healthz -TimeoutSec 10).StatusCode")" || true
  echo "$out"; grep -q '^200$' <<<"$out" || { ng "サーバが loopback で応えない"; rc=1; }
  out="$("$HOOK_DIR/pc.sh" exec "(Get-Process | Where-Object { \$_.Name -like 'ashiato-collector*' } | Measure-Object).Count")" || true
  echo "収集アプリのプロセス数: $out"; [ "${out:-0}" -ge 1 ] 2>/dev/null || { ng "PC の収集アプリのプロセスが無い"; rc=1; }

  # 片付け
  "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" pc >"$work/down.out" 2>&1; local drc=$?
  cat "$work/down.out"
  [ "$drc" = 0 ] || { ng "down が rc=$drc"; rc=1; }
  # System の collect-logs が、ログインした利用者の側の collector.log を写せたこと（review/code.md R55・R62）
  [ -s "$evid/pc-logs/collector.log" ] || { ng "PC の収集アプリのログが証拠に写っていない: $(cat "$evid/pc-logs/missing.txt" 2>/dev/null | tr '\n' ' ')"; rc=1; }
  lrc=0; left="$(wsb_running "$wsb")" || lrc=$?
  [ "$lrc" = 0 ] || { ng "終わった後に wsb list が応えない（動いている Sandbox を確かめられない）"; rc=1; }
  [ -z "$left" ] || { ng "終わった後に動いている Sandbox がある: $left"; rc=1; }
  wait "$up_pid" 2>/dev/null || true
  [ "$rc" = 0 ] || return 1
  # 印は全部の確かめが通った後に、成功したときだけ出す（tasks.md 8.1 は「見る前」と書くが、落ちた回に Scenario が通ったと読める印を残さないため）
  echo "== Scenario: 本物の Sandbox で、私設網と手元の網を塞いだまま配る形が入り、片付けで残らない"
}

# ---------------------------------------------------------------- 本物のエミュレータでの確かめ（Task 10。/dev/kvm が要る）

# up android → down を 3 回続けて、箱・網の切断・reverse の道・APK・片付けを見る。続けて席の口（phone.sh）を見る。落ちれば rc≠0
real_check_android() {
  local work state evid up_pid i n ready rc=0 out box emu api links drc pids
  # 橋のソケットの道は 108 字までなので、TMPDIR が長い（verify-run の置き場など）ときは /tmp の短い名前に置く。終わりに消す
  local tmpbase="${TMPDIR:-/tmp}"; [ "${#tmpbase}" -le 40 ] || tmpbase=/tmp
  local xml xy shot ui_ok
  work="$(mktemp -d "$tmpbase/ch21-rp.XXXXXX")"
  # 落ちた回は置き場を残す（NG の文が指す up<n>.out などを後で読めるように。review/code.md R38 の 5）
  REAL_KEEP=""
  trap 'if [ -n "$REAL_KEEP" ]; then echo "置き場を残した: $work" >&2; else rm -rf "${work:?}"; fi' RETURN
  REPO="$(cd "$HOOK_DIR/../.." && pwd)"
  ng() { REAL_KEEP=1; echo "NG: $*" >&2; return 1; }
  for n in 1 2 3; do
    state="$work/state$n"; evid="$work/evidence$n"; mkdir -p "$state" "$evid"
    export TSUKAU_STATE="$state" TSUKAU_EVIDENCE="$evid"
    STATE="$state"; unset ASHIATO_TSUKAU_SERVER_BIN ASHIATO_TSUKAU_WEB_DIST
    echo "== 回 $n: up android"
    "$HOOK_DIR/env-hook.sh" up "$REPO" "$state" android >"$work/up$n.out" 2>&1 &
    up_pid=$!
    # timing-ok: 立てる上限 900 秒に、組み立ての余裕を足した 1500 秒
    for i in $(seq 1 1500); do [ -f "$state/ready" ] && break; kill -0 "$up_pid" 2>/dev/null || break; sleep 1; done
    ready="$state/ready"
    if [ ! -f "$ready" ]; then
      ng "回 $n: ready が置かれない（$work/up$n.out）"; tail -n 8 "$work/up$n.out" >&2
      # 背景の up が残っていれば止めてから片付ける（review/code.md R38 の 6）
      kill "$up_pid" 2>/dev/null; wait "$up_pid" 2>/dev/null
      "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" android >/dev/null 2>&1; return 1
    fi
    cat "$ready"
    if grep -q '^UNAVAILABLE=' "$ready"; then
      tail -n 8 "$work/up$n.out" | sed 's/^/up: /' >&2
      "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" android >/dev/null 2>&1
      ng "回 $n: UNAVAILABLE（design D22（仮）・D31・D35（仮）の反転条件の可能性。deep.md に A として積む）"; return 1
    fi
    BOX_PID="$(cat "$state/box.pid")"; SERIAL="$(cat "$state/serial")"; emu="$(cat "$state/emu.pid" 2>/dev/null)"
    api="$(sed -n 's|^- API: http://127.0.0.1:\([0-9]*\)/.*|\1|p' "$state/guide.md" | head -n 1)"; API_PORT="$api"

    # エミュレータは箱（自分の名前空間と違う）の中にあり、その中の網は loopback だけ
    box="$(readlink "/proc/$BOX_PID/ns/net")"
    [ -n "$emu" ] && [ "$(readlink "/proc/$emu/ns/net" 2>/dev/null)" = "$box" ] || { ng "回 $n: エミュレータ（$emu）が箱の網の名前空間にいない"; rc=1; }
    [ "$box" != "$(readlink /proc/$$/ns/net)" ] || { ng "回 $n: 箱が自分と同じ網の名前空間"; rc=1; }
    # 成功の行は、その確かめが通ったときだけ出す（review/code.md R38 の 9）
    if ! links="$(box_other_links)"; then ng "回 $n: 箱の網（ip -o link）を読めない"; rc=1
    elif [ -n "$links" ]; then ng "回 $n: 箱に loopback のほかの網がある: $links"; rc=1
    else echo "箱の網: loopback だけ（回 $n）"; fi

    # 端末に既定のネットワークが無く、ホストの loopback の別名の宛先に届かない（切る前に届いたことは up が確かめて ready を置いた）
    [ "$(phone_default_network)" = none ] || { ng "回 $n: 端末に既定のネットワークがある"; rc=1; }
    if phone_reaches_host; then ng "回 $n: 切った端末からホストの別名の宛先に届く"; rc=1; else echo "届かない: ホストの別名の宛先（回 $n）"; fi
    # 端末の中の 18787 でその回のサーバが応える
    if phone_server_answers; then echo "応えた: 端末の中の 127.0.0.1:$PHONE_DEVICE_PORT（回 $n）"
    else ng "回 $n: 端末の中の 127.0.0.1:$PHONE_DEVICE_PORT でその回のサーバが応えない"; rc=1; fi
    # 収集アプリのプロセス
    pids="$(box_adb -s "$SERIAL" shell pidof "$PHONE_PACKAGE" 2>/dev/null | tr -d '\r')"
    if [ -n "$pids" ]; then echo "収集アプリの PID: $pids"; else ng "回 $n: 携帯の収集アプリのプロセスが無い"; rc=1; fi

    # 席の口（phone.sh）
    local port_ok=1
    shot="$TSUKAU_EVIDENCE/shot"
    "$HOOK_DIR/phone.sh" shot "$shot" >/dev/null && [ -s "$shot/screen.png" ] && [ "$(head -c 4 "$shot/screen.png" | tail -c 3)" = PNG ] || { ng "回 $n: phone.sh shot が PNG を置かない"; rc=1; port_ok=0; }
    # 起動の直後は権限の確認（通知・位置など）が前に出る。席と同じく ui で「許可しない」の場所を探して押し、収集アプリの画面が出るまで繰り返す
    ui_ok=no
    for i in 1 2 3 4 5 6 7 8 9 10 11 12; do
      xml="$("$HOOK_DIR/phone.sh" ui 2>"$work/ui.err")" || { echo "ui が落ちた（試し $i）: $(cat "$work/ui.err")" >&2; sleep 3; continue; }  # timing-ok: 画面が落ち着くまでの待ち
      if grep -q "package=\"$PHONE_PACKAGE\"" <<<"$xml"; then ui_ok=yes; break; fi
      xy="$(python3 -c '
import re,sys
x=sys.stdin.read()
for m in re.finditer(r"<node [^>]*?text=\"(Don.t allow|許可しない)\"[^>]*?bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]\"", x):
    a=list(map(int,m.groups()[1:])); print((a[0]+a[2])//2,(a[1]+a[3])//2); break
' <<<"$xml")"
      if [ -z "$xy" ]; then  # 権限の確認でない前の画面（Health Connect の案内など）は、戻して収集アプリを前に出し直す
        echo "「許可しない」が無い（試し $i）: $(grep -o 'text="[^"]\+"' <<<"$xml" | head -n 3 | tr '\n' ' ')" >&2
        "$HOOK_DIR/phone.sh" shell 'input keyevent KEYCODE_BACK' >/dev/null; sleep 2  # timing-ok: 画面が替わるまでの待ち
        continue
      fi
      "$HOOK_DIR/phone.sh" shell "input tap $xy" >/dev/null; sleep 2  # timing-ok: 画面が替わるまでの待ち
    done
    [ "$ui_ok" = yes ] || { ng "回 $n: phone.sh ui に収集アプリのパッケージ名が出ない"; rc=1; port_ok=0; }
    "$HOOK_DIR/phone.sh" shell 'input keyevent KEYCODE_HOME' >/dev/null || { ng "回 $n: phone.sh shell input keyevent が rc≠0"; rc=1; port_ok=0; }
    [ "$port_ok" = 0 ] || echo "席の口: shot・ui・shell が動いた（回 $n）"

    # 片付け
    "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" android >"$work/down$n.out" 2>&1; drc=$?
    cat "$work/down$n.out"
    [ "$drc" = 0 ] || { ng "回 $n: down が rc=$drc"; rc=1; }
    avd_running && { ng "回 $n: 終わった後に AVD $PHONE_AVD のエミュレータが残っている"; rc=1; }
    wait "$up_pid" 2>/dev/null || true
    [ "$rc" = 0 ] || return 1
  done
  # 印は全部の確かめが通った後に、成功したときだけ出す（tasks.md 10.1 は「見る前」と書くが、real_check_pc と同じく、落ちた回に Scenario が通ったと読める印を残さないため）
  echo "== Scenario: 本物のエミュレータで、網を切ったまま APK が入ってサーバに届き、片付けで残らない"
  echo "== Scenario: 本物のエミュレータで、席の口で端末を操作できる"
}

# ---------------------------------------------------------------- 入口

case "${1:-}" in
  --self-test) self_test; exit $? ;;
  --print-net-rules)
    STATE="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau-rules.XXXXXX")"; trap 'rm -rf "${STATE:?}"' EXIT
    github_meta "$STATE/meta.json" || { echo "error: GitHub の番地の表（api.github.com/meta）を取れない" >&2; exit 1; }
    net_rules "$STATE/meta.json" || { echo "error: 表に通す範囲が無い" >&2; exit 1; }
    exit 0 ;;
  real-check-pc) real_check_pc; exit $? ;;
  real-check-android) real_check_android; exit $? ;;
  up|down) ;;
  *) usage ;;
esac
cmd="$1"; REPO="${2:-}"; STATE="${3:-}"; target="${4:-}"
[ -d "$REPO" ] && [ -d "$STATE" ] && [ -n "$target" ] || usage
REPO="$(cd "$REPO" && pwd)"; STATE="$(cd "$STATE" && pwd)"

case "$target" in
  web | pc | android) "${cmd}_${target}" ;;
  *) echo "error: 知らない相手: $target" >&2; exit 2 ;;
esac
