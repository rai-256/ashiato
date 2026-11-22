#!/usr/bin/env bash
# 使ってみる席（harness2 の `scripts/tsukau.py`）の差し込み口（CH21 design D1・D7。宣言は tools/tsukau/tsukau.json）。
#
#   tools/tsukau/env-hook.sh up   <repo> <state> <target>   相手を立て、用意ができたら <state>/ready を置いて前景で待つ
#   tools/tsukau/env-hook.sh down <repo> <state> <target>   up が作ったものを片付ける。残りがあれば rc=1
#   tools/tsukau/env-hook.sh --self-test
#   tools/tsukau/env-hook.sh --print-net-rules              PC の Sandbox から外へ通す範囲（1 行 1 つ「始点-終点」）
#   tools/tsukau/env-hook.sh real-check-pc                  本物の Sandbox で PC の相手を立てて塞ぎを確かめ、片付ける（Sandbox を使っていないときに）
#
# <target> は web（画面）・pc・android（携帯）。web と pc はこの台本が立てる（pc の中を触る口は同じ置き場の pc.sh）。
# android は同じ置き場の phone.sh に渡す（まだ無ければ UNAVAILABLE=）。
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
READY_WAIT_S="${TSUKAU_TEST_READY_WAIT:-600}"     # 画面と API が応えるまでの上限（秒）。台本の ready_timeout_s（900）より短く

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

stop_stack() { # 起こした起動の台本をプロセスグループごと止める
  local pid i; pid="$(cat "$STATE/stack.pid" 2>/dev/null)" || return 0
  [ -n "$pid" ] || return 0
  kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
  for i in $(seq 1 50); do kill -0 "$pid" 2>/dev/null || return 0; sleep 0.2; done  # timing-ok: 10 秒の上限
  kill -KILL -- "-$pid" 2>/dev/null || true
}

up_web() {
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
  echo $! >"$STATE/stack.pid"
  trap 'stop_stack; exit 143' TERM INT
  local stack i; stack="$(cat "$STATE/stack.pid")"
  # timing-ok: 起動待ちは READY_WAIT_S 回 × 1 秒で、混雑時に長くなる側へだけ外れる
  for i in $(seq 1 "$READY_WAIT_S"); do
    curl -sf -o /dev/null "http://127.0.0.1:$web/" && curl -sf -o /dev/null "http://127.0.0.1:$api/healthz" && break
    kill -0 "$stack" 2>/dev/null || { echo "error: tools/stack.sh up が止まった（$STATE/stack.log の末尾）" >&2; tail -5 "$STATE/stack.log" >&2; exit 1; }
    sleep 1
  done
  curl -sf -o /dev/null "http://127.0.0.1:$web/" || { echo "error: 画面が ${READY_WAIT_S} 秒で立たない" >&2; stop_stack; exit 1; }
  sleep 2   # stack.sh の網の外への口の検査を待つ。落ちていれば stack.sh が止まる
  kill -0 "$stack" 2>/dev/null || { echo "error: tools/stack.sh up が止まった（網の外への口の検査？）" >&2; exit 1; }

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

down_web() {
  local project left="" port ports
  project="$(cat "$STATE/project" 2>/dev/null)" || project=""
  stop_stack
  if [ -n "$project" ]; then
    # この回の compose project だけを volume ごと消す（他の project には触らない）
    if [ -d "$STATE/tree" ]; then
      (cd "$STATE/tree" && docker compose -p "$project" down -v --remove-orphans) 2>&1 | tail -3
    fi
    docker ps -aq --filter "label=com.docker.compose.project=$project" | grep -q . && left="$left container"
    docker volume ls -q --filter "label=com.docker.compose.project=$project" | grep -q . && left="$left volume"
    docker network ls -q --filter "label=com.docker.compose.project=$project" | grep -q . && left="$left network"
    ports="$(cat "$STATE/ports" 2>/dev/null)"
    for port in $ports; do
      [ -n "$(ss -ltnH "sport = :$port" 2>/dev/null)" ] && left="$left port:$port"
    done
  fi
  rm -rf "${STATE:?}/tree"
  [ ! -e "$STATE/tree" ] || left="$left tree"
  if [ -n "$left" ]; then echo "残り:$left（compose project ${project:-なし}）"; return 1; fi
  echo "残りなし（compose project ${project:-なし}）"
}

# ---------------------------------------------------------------- PC の相手（design D3・D4・D6・D26（仮）。Windows Sandbox）

# 定数（design D6・D26（仮））。Sandbox の外へ通す範囲は net_rules が数から組む（字面で書かない）
PC_MEMORY_MB=4096
PC_LISTEN_S=300            # 一時の口が生きる秒（確かめの後に閉じるが、閉じ損ねても自分で終わる）
PC_SERVER_PORT=18700       # 配る形のサーバが Sandbox の loopback で待ち受ける番号

# 通す外の範囲を 1 行 1 つ「始点-終点」で出す。外向きの既定を塞ぎ、ここに出す範囲だけを通す（Windows のファイアウォールは
# 塞ぐ規則が通す規則に勝つので、塞ぐ範囲は書かず、通す範囲を書く）。IPv4 は全体から私設網（CGNAT）・3 つの私用・リンクローカル・
# loopback・0 番・マルチキャスト以降を引いた残り、IPv6 は外へ出るグローバルの範囲（2000::/3）だけ。字面で書かず、数から組む。
net_rules() {
  local excl=("0 0 0 0 8" "10 0 0 0 8" "100 64 0 0 10" "127 0 0 0 8" "169 254 0 0 16" "172 16 0 0 12" "192 168 0 0 16" "224 0 0 0 3")
  local cur=0 max=$(((1 << 32) - 1)) e a b c d p start end
  ip4() { printf '%d.%d.%d.%d' $(($1 >> 24 & 255)) $(($1 >> 16 & 255)) $(($1 >> 8 & 255)) $(($1 & 255)); }
  for e in "${excl[@]}"; do
    read -r a b c d p <<<"$e"
    start=$(((a << 24) | (b << 16) | (c << 8) | d)); end=$((start + (1 << (32 - p)) - 1))
    if [ "$start" -gt "$cur" ]; then echo "$(ip4 "$cur")-$(ip4 $((start - 1)))"; fi
    cur=$((end + 1))
  done
  if [ "$cur" -le "$max" ]; then echo "$(ip4 "$cur")-$(ip4 "$max")"; fi
  echo "2000::-3fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff"
}

wsb_bin() {
  if [ -n "${TSUKAU_TEST_WSB:-}" ]; then echo "$TSUKAU_TEST_WSB"; return 0; fi
  command -v wsb 2>/dev/null || command -v wsb.exe 2>/dev/null || ls /mnt/c/Users/*/AppData/Local/Microsoft/WindowsApps/wsb.exe 2>/dev/null | head -n 1 || true
}
winpath() { if [ -n "${TSUKAU_TEST_WINPATH:-}" ]; then printf '%s' "$1"; else wslpath -w "$1"; fi; }
# 動いている Sandbox の id（1 行 1 つ）。wsb list の出力から、id らしい 1 語だけの行を拾う
wsb_running() { timeout 20 "$1" list 2>/dev/null | tr -d '\r' | sed 's/^[[:space:]]*//;s/[[:space:]]*$//' | grep -E '^[[:alnum:]-]{3,}$' || true; }

close_listeners() { # 一時の口を閉じる（WSL 側の待ち受けと Windows 側の powershell）
  local pid
  for pid in $(cat "$STATE/listeners.pids" 2>/dev/null); do kill "$pid" 2>/dev/null || true; done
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
  echo "$pid" >>"$STATE/listeners.pids"
  for i in $(seq 1 50); do [ -f "$ok" ] && return 0; kill -0 "$pid" 2>/dev/null || return 1; sleep 0.1; done  # timing-ok: 5 秒の上限
  return 1
}

# pc の口で台本を走らせ、出力を返す。rc は台本の rc
pcrun() { "$HOOK_DIR/pc.sh" run "$@"; }
probe_val() { sed -n "s/^$1=//p" <<<"$2" | tail -1 | tr -d '\r ' ; }

up_pc() {
  local wsb running sha zips share zipdir cfg out id i pw port ts4 ts6 winaddr ps net="塞いだ" ranges
  local servers collectors
  export TSUKAU_STATE="$STATE"
  trap close_listeners EXIT
  wsb="$(wsb_bin)"; [ -n "$wsb" ] || unavailable "wsb（Windows Sandbox の命令）が無い"
  running="$(wsb_running "$wsb" | head -n 1)"
  [ -z "$running" ] || unavailable "別の Sandbox が動いている（待たない。録画・本人・手で呼んだ席と取り合わない）"

  sha="$(git -C "$REPO" rev-parse HEAD)" || unavailable "--repo の HEAD を読めない"
  zips="${ASHIATO_TSUKAU_PC_ZIPS:-$REPO/dist/tsukau-pc/$sha}"
  servers=("$zips"/ashiato-server-*-windows-x86_64.zip); collectors=("$zips"/ashiato-collector-windows-*.zip)
  { [ -f "${servers[0]}" ] && [ -f "${collectors[0]}" ]; } ||
    unavailable "配る zip（サーバと PC の収集アプリ）が $zips に無い。tools/tsukau/build-pc.sh で組む"

  # 共有のフォルダ 2 つ（Sandbox から見える本物の置き場に置く）: zip は読むだけ・やり取りは書ける
  share="${TSUKAU_TEST_SHARE_ROOT:-/mnt/c/dev/ashiato2-tsukau-run}/$(date +%Y%m%d%H%M%S)-$$"; zipdir="$share-zips"
  mkdir -p "$share/in" "$share/out" "$share/pc" "$zipdir" || unavailable "共有のフォルダを作れない: $share"
  echo "$share" >"$STATE/share-dir"; echo "$zipdir" >"$STATE/zips-dir"
  cp "${servers[0]}" "${collectors[0]}" "$zipdir/" && cp "$HOOK_DIR"/pc/*.ps1 "$share/pc/" || unavailable "zip と台本を共有のフォルダへ写せない"

  # 網は切らず（.wsb に網の要素を書かない）、起こしてから塞ぐ
  cfg="<Configuration>
  <MemoryInMB>$PC_MEMORY_MB</MemoryInMB>
  <MappedFolders>
    <MappedFolder><HostFolder>$(winpath "$zipdir")</HostFolder><SandboxFolder>C:\\tsukau\\zips</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder>
    <MappedFolder><HostFolder>$(winpath "$share")</HostFolder><SandboxFolder>C:\\tsukau\\share</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder>
  </MappedFolders>
</Configuration>"
  out="$("$wsb" start --config "$cfg" 2>&1)" || unavailable "Sandbox を起こせない: $(tail -n 1 <<<"$out")"
  id="$(sed -n 's/.*[Ii][Dd]:[[:space:]]*\([[:alnum:]-]\{3,\}\).*/\1/p' <<<"$out" | tail -n 1)"
  [ -n "$id" ] || id="$(wsb_running "$wsb" | head -n 1)"
  [ -n "$id" ] || unavailable "起こした Sandbox の id を読めない"
  echo "$id" >"$STATE/sandbox-id"

  # 一時の口: この PC の私設網の宛先（IPv4・あれば IPv6）と、Windows 側の手元の網のアドレス（design D26（仮））
  local ts="${TSUKAU_TEST_TAILSCALE:-tailscale}" targets=()
  ts4="$("$ts" ip -4 2>/dev/null | head -n 1)"; ts6="$("$ts" ip -6 2>/dev/null | head -n 1)"
  [ -n "$ts4" ] || unavailable "私設網の口を立てられない（この PC の私設網の宛先が求められない）"
  port="$(free_port 47200)"
  listen_wsl "$ts4" "$port" || unavailable "私設網の口を立てられない（$ts4 で待ち受けられない）"
  targets+=("tail4=$ts4:$port")
  if [ -n "$ts6" ]; then
    port="$(free_port $((port + 1)))"
    listen_wsl "$ts6" "$port" || unavailable "私設網の口を立てられない（IPv6 で待ち受けられない）"
    targets+=("tail6=[$ts6]:$port")
  fi
  port="$(free_port $((port + 1)))"; ps="${TSUKAU_TEST_POWERSHELL:-powershell.exe}"
  "$ps" -NoProfile -ExecutionPolicy Bypass -File "$(winpath "$share/pc/listen.ps1")" "$port" "$PC_LISTEN_S" >"$STATE/listen-win.out" 2>&1 &
  echo $! >>"$STATE/listeners.pids"
  for i in $(seq 1 100); do
    grep -q '^ADDR=' "$STATE/listen-win.out" 2>/dev/null && break
    kill -0 "$!" 2>/dev/null || break
    sleep 0.2  # timing-ok: 20 秒の上限
  done
  winaddr="$(tr -d '\r' <"$STATE/listen-win.out" 2>/dev/null | sed -n 's/^ADDR=//p' | head -n 1)"
  [ -n "$winaddr" ] || unavailable "手元の網の口を立てられない（Windows 側で待ち受けられない）"
  targets+=("lan=$winaddr:$port")

  # 塞ぐ前の確かめ: Sandbox の中から全部の口につながる（届かなければ、確かめられない）
  local t name
  out="$(pcrun System probe.ps1 pre "${targets[@]}")" || true
  for t in "${targets[@]}"; do
    name="${t%%=*}"
    [ "$(probe_val "$name" "$out")" = connected ] || unavailable "塞ぐ前に一時の口（$name）に届かない。確かめられないので何も入れない"
  done

  # 塞ぐ（外向きの既定を塞ぎ、外の範囲と既定のゲートウェイの 53 番だけ通す）。塞いだ後の同じ口は時間切れになるはず
  mapfile -t ranges < <(net_rules)
  out="$(pcrun System block.ps1 allow-external "${ranges[@]}")" || unavailable "Sandbox の中のファイアウォールを塞げない"
  [ "$(probe_val mode "$out")" = allow-external ] || unavailable "ファイアウォールを塞いだ印（mode=allow-external）が無い"
  reached_any() { # 塞いだ後の出力 $1 で、どれかの口が塞がれていない（時間切れ・届かない・拒否でない）か
    local o="$1" s
    for t in "${targets[@]}"; do
      s="$(probe_val "${t%%=*}" "$o")"
      case "$s" in timeout | unreachable | blocked) ;; *) return 0 ;; esac
    done
    return 1
  }
  out="$(pcrun System probe.ps1 post "${targets[@]}")" || true
  if reached_any "$out"; then
    # 塞げていない: 網を切る側に倒す。外を通す規則も外して、全部塞いで確かめ直す
    out="$(pcrun System block.ps1 all)" || unavailable "外向きを全部塞ぐ台本が落ちた"
    [ "$(probe_val mode "$out")" = all ] || unavailable "全部塞いだ印（mode=all）が無い"
    out="$(pcrun System probe.ps1 full "${targets[@]}")" || true
    if reached_any "$out"; then unavailable "外向きを全部塞いでも私設網か手元の網の口に届く。何も入れない"; fi
    net="全部塞いだ"
  elif [ "$(probe_val ext "$out")" != reach ]; then
    net="外に届かない"
  fi
  close_listeners

  # 入れる: その場の乱数の合言葉で、サーバを（--repo の .env は読まない。合言葉は共有のフォルダを通して渡し、台本が読んで消す）
  pw="$(openssl rand -hex 24)"
  ( umask 077; printf '%s\n' "$pw" >"$share/in/pw.txt" )
  pcrun System install-server.ps1 >"$STATE/install.out" 2>&1 && grep -q '^server=ok' "$STATE/install.out" || { rm -f "$share/in/pw.txt"; tail -n 3 "$STATE/install.out" >&2; unavailable "サーバを入れられない（$STATE/install.out）"; }
  rm -f "$share/in/pw.txt"

  # 窓を本人のデスクトップに開く → 利用者のセッションで PC の収集アプリを起こす
  "$wsb" connect --id "$id" >"$STATE/connect.log" 2>&1 &
  echo $! >"$STATE/connect.pid"
  sleep "${TSUKAU_TEST_CONNECT_WAIT:-5}"  # timing-ok: 窓が開くまでの待ち
  pcrun ExistingLogin start-collector.ps1 >"$STATE/collector.out" 2>&1 && grep -q '^collector=running' "$STATE/collector.out" || { tail -n 3 "$STATE/collector.out" >&2; unavailable "PC の収集アプリを起こせない（$STATE/collector.out）"; }

  local pcsh="$HOOK_DIR/pc.sh" note_net
  case "$net" in
    塞いだ) note_net="この Sandbox は外にはつながり、私設網と手元の網は塞いである（塞ぐ前は届き、塞いだ後は時間切れになることを確かめてから入れた）。" ;;
    全部塞いだ) note_net="塞いだ後も私設網か手元の網に届いたので、外向きを全部塞いだ（外の HTTPS にも届かない）。私設網と手元の網は塞いである。" ;;
    *) note_net="私設網と手元の網は塞いである。外に届かなかった（api.github.com に HTTPS で届かない）。外のサイトは開けない前提で使う。" ;;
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
  local wsb id share zipdir ev left="" pid
  export TSUKAU_STATE="$STATE"
  wsb="$(wsb_bin)"
  close_listeners
  id="$(cat "$STATE/sandbox-id" 2>/dev/null)" || id=""
  share="$(cat "$STATE/share-dir" 2>/dev/null)" || share=""
  zipdir="$(cat "$STATE/zips-dir" 2>/dev/null)" || zipdir=""
  ev="${TSUKAU_EVIDENCE:-$STATE/evidence}/pc-logs"
  if [ -n "$id" ] && [ -z "$wsb" ]; then
    left="$left wsb無し（sandbox:$id を止められない）"
  elif [ -n "$id" ]; then
    # 止める前に、Sandbox の中のログを共有のフォルダへ写させ、証拠の置き場へ写す（design D3）
    pcrun System collect-logs.ps1 >/dev/null 2>&1 || true
    mkdir -p "$ev"
    if [ -d "$share/logs" ]; then cp -a "$share/logs/." "$ev/" || left="$left ログを写せない"
    else echo "Sandbox の中のログを写せなかった（共有のフォルダに logs が無い）" >"$ev/NOT-COPIED.txt"; fi
    pid="$(cat "$STATE/connect.pid" 2>/dev/null)" && [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
    "$wsb" stop --id "$id" >/dev/null 2>&1 || true
    if ! timeout 20 "$wsb" list >"$STATE/wsb-list.out" 2>/dev/null; then left="$left wsb-list（動いているか確かめられない）"
    elif tr -d '\r' <"$STATE/wsb-list.out" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//' | grep -qxF "$id"; then left="$left sandbox:$id"; fi
  fi
  if [ -z "$left" ] && [ -n "$share" ]; then rm -rf "$share" "$zipdir" 2>/dev/null; fi
  [ -z "$share" ] || [ ! -e "$share" ] || left="$left share"
  if [ -n "$left" ]; then echo "残り:$left"; return 1; fi
  echo "残りなし（Sandbox ${id:-なし}）"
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
python3 -m http.server "${BIND##*:}" --bind 127.0.0.1 -d "$d" >/dev/null 2>&1 &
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
  chk "<repo>/dist の下に tsukau.json は無い" \
    '[ -z "$(find "$repo/dist" -name tsukau.json 2>/dev/null)" ]'

  # Scenario: 渡された置き場が無ければ、立てずに断る
  start_up up2 "$stack_env" ASHIATO_TSUKAU_SERVER_BIN="$t/nai/s" ASHIATO_TSUKAU_WEB_DIST="$t/nai/d" || true
  wait "$(cat "$t/up2.pid")" 2>/dev/null || true
  chk "ready に UNAVAILABLE= があり、起動の台本は呼ばれない" \
    'grep -q "^UNAVAILABLE=" "$t/up2/ready" && [ ! -e "$t/up2.rec" ]'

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
  mkdir -p "$pb/zips-ok" "$pb/zips-none" "$pb/share"
  : >"$pb/zips-ok/ashiato-server-0.0.0-windows-x86_64.zip"; : >"$pb/zips-ok/ashiato-collector-windows-0.0.0-x86_64.zip"
  cat >"$pb/wsb" <<'EOF2'
#!/usr/bin/env bash
# 偽の wsb: 受けた呼び出しを $FAKE_DIR/wsb.log へ 1 行ずつ記録する。確かめる台本には FAKE_PROBE_<段> が決めた答えを返す
d="${FAKE_DIR:?}"; log="$d/wsb.log"; mkdir -p "$d"
cmd="${1:-}"; shift || true
case "$cmd" in
  list) [ -z "${FAKE_LIST_FAILS:-}" ] || exit 1; cat "$d/running" 2>/dev/null; exit 0 ;;
  start) echo start >>"$log"; printf '%s\n' "$2" >"$d/start.xml"; echo sb-1 >>"$d/running"
    echo "Windows Sandbox environment started successfully. Id: sb-1"; exit 0 ;;
  connect) echo "connect $*" >>"$log"; exit 0 ;;
  stop) echo "stop $*" >>"$log"; [ -n "${FAKE_STOP_LEAVES:-}" ] || sed -i "/^$2\$/d" "$d/running"; exit 0 ;;
  exec)
    id=""; role=""; c=""
    while [ $# -gt 0 ]; do case "$1" in --id) id="$2"; shift 2 ;; -r) role="$2"; shift 2 ;; -c) c="$2"; shift 2 ;; *) shift ;; esac; done
    rest="${c#*wrap.ps1 }"; set -- $rest; seq="$1"; script="$2"; shift 2
    sname="${script##*\\}"
    share="${FAKE_SHARE:-$(sed -n 's/.*<HostFolder>\(.*\)<\/HostFolder><SandboxFolder>C:\\tsukau\\share<.*/\1/p' "$d/start.xml")}"
    echo "exec id=$id role=$role script=$sname args=$*" >>"$log"
    out="$share/out/$seq.txt"; mkdir -p "$share/out"
    case "$sname" in
      probe.ps1) v="FAKE_PROBE_$1"; printf '%s\n' ${!v} >"$out" ;;
      install-server.ps1) cp "$share/in/pw.txt" "$d/pw-seen"; rm -f "$share/in/pw.txt"; echo server=ok >"$out" ;;
      start-collector.ps1) echo "ready_exists=$([ -e "${FAKE_STATE:-/nonexistent}/ready" ] && echo 1 || echo 0)" >>"$log"; echo collector=running >"$out" ;;
      block.ps1) echo "mode=$1" >"$out" ;;
      collect-logs.ps1) mkdir -p "$share/logs"; echo events >"$share/logs/system-events.txt"; echo ok >"$out" ;;
      cmd-*.ps1) echo hello >"$out" ;;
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
exit 0
EOF2
  cat >"$pb/powershell.exe" <<'EOF2'
#!/usr/bin/env bash
[ -z "${FAKE_PS_FAIL:-}" ] || exit 1
echo ADDR=127.0.0.1
exec sleep 300
EOF2
  chmod +x "$pb/wsb" "$pb/tailscale" "$pb/powershell.exe"
  pc_env() { # $1=名前（<state>=$pb/$1・偽の置き場=$pb/$1.f）以降=環境変数（RUNNING=<id> は動いている Sandbox の初期値）
    local n="$1" a envs=(); shift
    mkdir -p "$pb/$n" "$pb/$n.f"; : >"$pb/$n.f/running"
    for a in "$@"; do case "$a" in RUNNING=*) echo "${a#RUNNING=}" >>"$pb/$n.f/running" ;; *) envs+=("$a") ;; esac; done
    env -i PATH="$seat_path" HOME="$t/home" TMPDIR="$t" FAKE_DIR="$pb/$n.f" FAKE_STATE="$pb/$n" FAKE_SHARE_DEFAULT=1 \
      TSUKAU_TEST_WSB="$pb/wsb" TSUKAU_TEST_TAILSCALE="$pb/tailscale" TSUKAU_TEST_POWERSHELL="$pb/powershell.exe" \
      TSUKAU_TEST_SHARE_ROOT="$pb/share" TSUKAU_TEST_WINPATH=identity TSUKAU_TEST_CONNECT_WAIT=0.2 \
      ASHIATO_TSUKAU_PC_ZIPS="$pb/zips-ok" TSUKAU_EVIDENCE="$pb/$n.ev" \
      FAKE_PROBE_pre="tail4=connected lan=connected ext=reach" FAKE_PROBE_post="tail4=timeout lan=timeout ext=reach" \
      FAKE_PROBE_full="tail4=timeout lan=timeout ext=no" "${envs[@]}"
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

  # Scenario: Sandbox は網をつないで起こす
  chk "wsb start は 1 回だけ呼ばれ、渡した設定に <Networking>Disable</Networking> も網の要素も無く、メモリは 4096 MB で zip は読むだけ" \
    '[ "$(grep -cx start "$log3")" = 1 ] && ! grep -qi "networking" "$pb/pc3.f/start.xml" && grep -q "<MemoryInMB>4096<" "$pb/pc3.f/start.xml" \
      && grep -q "tsukau.zips</SandboxFolder><ReadOnly>true<" "$pb/pc3.f/start.xml" && grep -q "tsukau.share</SandboxFolder><ReadOnly>false<" "$pb/pc3.f/start.xml"'

  # Scenario: 何かを入れる前に、塞いで確かめる
  chk "塞ぐ前の確かめ・塞ぐ台本・塞いだ後の確かめが、この順に、サーバのインストールより先に呼ばれる" \
    'ordered "$log3" "script=probe.ps1 args=pre" "script=block.ps1 args=allow-external" "script=probe.ps1 args=post" "script=install-server.ps1"'

  # Scenario: 通す外の宛先は、私設網と手元の網の範囲を含まない
  v4() { printf '%d.%d.%d.%d' "$@"; }
  bash "$hook" --print-net-rules >"$t/rules.txt"
  chk "見本のうち外の宛先だけがどれかの範囲に入り、私設網・3 つの私用・リンクローカル・IPv6 の私設網と私用とリンクローカル・マルチキャストは入らない" \
    'python3 -I - "$t/rules.txt" "$(v4 100 100 1 2)" "$(v4 10 1 2 3)" "$(v4 172 20 1 1)" "$(v4 192 168 1 1)" "$(v4 169 254 1 1)" "$(v4 224 0 0 251)" "$(v4 8 8 8 8)" <<PY
import ipaddress, sys
rng = []
for line in open(sys.argv[1]):
    lo, hi = line.strip().split("-")
    rng.append((ipaddress.ip_address(lo), ipaddress.ip_address(hi)))
def inside(a):
    a = ipaddress.ip_address(a)
    return any(l.version == a.version and l <= a <= h for l, h in rng)
v4s = sys.argv[2:8]
outside4 = sys.argv[8]
v6 = ["fd7a:115c:a1e0::1", "fd00::1", "fe80::1", "ff02::1"]
ok = inside(outside4) and inside("2606:4700::1111")
ok = ok and not any(inside(a) for a in v4s + v6)
sys.exit(0 if ok else 1)
PY'

  # Scenario: 一時の口を立てられなければ、何も入れずに断る
  pc_up pc6 FAKE_TS_NONE=1
  chk "ready に UNAVAILABLE= があり、理由に一時の口の名前があり、サーバのインストールも connect も呼ばれない" \
    'grep "^UNAVAILABLE=" "$pb/pc6/ready" | grep -q "私設網の口" && ! grep -q "install-server.ps1\|^connect" "$(pclog pc6)"'

  # Scenario: 塞ぐ前に一時の口に届かなければ、確かめられないとして何も入れずに断る
  pc_up pc7 FAKE_PROBE_pre="tail4=timeout lan=timeout ext=reach"
  chk "ready に UNAVAILABLE= があり、サーバのインストールも connect も呼ばれず、塞ぐ台本も呼ばれない" \
    'grep -q "^UNAVAILABLE=" "$pb/pc7/ready" && ! grep -q "install-server.ps1\|^connect\|block.ps1" "$(pclog pc7)"'

  # Scenario: 私設網か手元の網に届いたら、外向きを全部塞いで確かめ直す
  pc_up pc8 FAKE_PROBE_post="tail4=connected lan=timeout ext=reach"
  chk "全部塞ぐ台本がインストールより先に呼ばれ、ready に UNAVAILABLE= は無く INFO_NET=全部塞いだ があり、案内に「外向きを全部塞いだ」がある" \
    'ordered "$(pclog pc8)" "script=block.ps1 args=allow-external" "script=block.ps1 args=all$" "script=probe.ps1 args=full" "script=install-server.ps1" \
      && ! grep -q "^UNAVAILABLE=" "$pb/pc8/ready" && grep -qx "INFO_NET=全部塞いだ" "$pb/pc8/ready" \
      && grep -q "外向きを全部塞いだ" "$(sed -n "s/^GUIDE=//p" "$pb/pc8/ready")"'

  # Scenario: 全部塞いでも届くなら、何も入れずに断る
  pc_up pc9 FAKE_PROBE_post="tail4=connected lan=timeout ext=reach" FAKE_PROBE_full="tail4=refused lan=timeout ext=no"
  chk "ready に UNAVAILABLE= があり、サーバのインストールも connect も呼ばれない" \
    'grep -q "^UNAVAILABLE=" "$pb/pc9/ready" && ! grep -q "install-server.ps1\|^connect" "$(pclog pc9)"'

  # Scenario: 外にだけ届かなければ、続けて案内に書く
  pc_up pc10 FAKE_PROBE_post="tail4=timeout lan=timeout ext=no"
  chk "サーバのインストールが呼ばれ、ready に UNAVAILABLE= は無く、INFO_NET=外に届かない と案内の「外に届かなかった」がある" \
    'grep -q "install-server.ps1" "$(pclog pc10)" && ! grep -q "^UNAVAILABLE=" "$pb/pc10/ready" && grep -qx "INFO_NET=外に届かない" "$pb/pc10/ready" \
      && grep -q "外に届かなかった" "$(sed -n "s/^GUIDE=//p" "$pb/pc10/ready")"'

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
  exout="$(env -i PATH="$seat_path" FAKE_DIR="$pb/ex.f" FAKE_SHARE="$pb/ex.share" TSUKAU_TEST_WSB="$pb/wsb" TSUKAU_STATE="$pb/ex" \
    bash "$HOOK_DIR/pc.sh" exec 'Write-Output hello' 2>&1)"
  chk "偽の wsb は exec --id sb-1 -r ExistingLogin で呼ばれ、pc.sh の標準出力は hello である" \
    'grep -q "exec id=sb-1 role=ExistingLogin script=" "$pb/ex.f/wsb.log" && [ "$exout" = hello ]'

  # Scenario: PC の案内は、口と網と触らないものを書く
  chk "案内に pc.sh exec・pc.sh shot・UI Automation と SendKeys・「私設網と手元の網は塞いで」・C:\\ProgramData\\ashiato・.env・「触らない」がある" \
    'grep -q "tools/tsukau/pc.sh exec" "$guide3" && grep -q "tools/tsukau/pc.sh shot" "$guide3" && grep -q "UI Automation" "$guide3" && grep -q SendKeys "$guide3" \
      && grep -q "私設網と手元の網は塞いで" "$guide3" && grep -qF "C:\\ProgramData\\ashiato" "$guide3" && grep -qF ".env" "$guide3" && grep -q "触らない" "$guide3"'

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


  [ "$fail" = 0 ] || { echo "env-hook.sh --self-test: 落ちた" >&2; return 1; }
  echo "env-hook.sh --self-test: 通った"
}

# ---------------------------------------------------------------- 本物の Sandbox での確かめ（Task 8。録画と本人が Sandbox を使っていないときに走らせる）

# 組む → up pc → 塞ぎの確かめ（塞いだ後の別の口・外・loopback・収集アプリ）→ down → 残りなし。見た結果を出す。落ちれば rc≠0
real_check_pc() {
  local work state evid zips ports up_pid i ready net out rc=0 ts4 ts6 port ps winaddr targets=() t name wsb left
  work="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau-realpc.XXXXXX")"
  trap 'close_listeners 2>/dev/null; rm -rf "${work:?}"' RETURN
  state="$work/state"; evid="$work/evidence"; zips="$work/pc"; mkdir -p "$state" "$evid"
  STATE="$state"; REPO="$(cd "$HOOK_DIR/../.." && pwd)"
  export TSUKAU_STATE="$state" TSUKAU_EVIDENCE="$evid"
  ng() { echo "NG: $*" >&2; return 1; }
  wsb="$(wsb_bin)"; [ -n "$wsb" ] || { ng "wsb が無い"; return 1; }

  echo "== 組む（数分かかる）"
  "$HOOK_DIR/build-pc.sh" "$zips" || { ng "配る zip を組めない"; return 1; }

  echo "== up pc"
  ASHIATO_TSUKAU_PC_ZIPS="$zips" "$HOOK_DIR/env-hook.sh" up "$REPO" "$state" pc >"$work/up.out" 2>&1 &
  up_pid=$!
  # timing-ok: 起動の上限 20 分
  for i in $(seq 1 1200); do [ -f "$state/ready" ] && break; kill -0 "$up_pid" 2>/dev/null || break; sleep 1; done
  ready="$state/ready"
  if [ ! -f "$ready" ]; then ng "ready が置かれない（$work/up.out）"; tail -n 5 "$work/up.out" >&2; "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" pc >/dev/null 2>&1; return 1; fi
  cat "$ready"
  if grep -q '^UNAVAILABLE=' "$ready"; then
    "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" pc >/dev/null 2>&1
    ng "UNAVAILABLE（design D6 の反転条件の可能性。review/ に書いて A として人間へ）"; return 1
  fi
  net="$(sed -n 's/^INFO_NET=//p' "$ready")"
  [ "$net" = 塞いだ ] || { "$HOOK_DIR/env-hook.sh" down "$REPO" "$state" pc >/dev/null 2>&1; ng "INFO_NET が「塞いだ」でない: $net"; return 1; }

  # 塞いだ後の別の新しい口（私設網・IPv6・手元の網）に、Sandbox の中から届かない
  local ts="${TSUKAU_TEST_TAILSCALE:-tailscale}"
  ts4="$("$ts" ip -4 2>/dev/null | head -n 1)"; ts6="$("$ts" ip -6 2>/dev/null | head -n 1)"
  port="$(free_port 47300)"
  if [ -n "$ts4" ] && listen_wsl "$ts4" "$port"; then targets+=("tail4=$ts4:$port"); else ng "確かめ用の私設網の口を立てられない"; rc=1; fi
  if [ -n "$ts6" ]; then port="$(free_port $((port + 1)))"; if listen_wsl "$ts6" "$port"; then targets+=("tail6=[$ts6]:$port"); fi; fi
  port="$(free_port $((port + 1)))"; ps="${TSUKAU_TEST_POWERSHELL:-powershell.exe}"
  "$ps" -NoProfile -ExecutionPolicy Bypass -File "$(winpath "$(cat "$state/share-dir")/pc/listen.ps1")" "$port" "$PC_LISTEN_S" >"$state/listen-win2.out" 2>&1 &
  echo $! >>"$state/listeners.pids"
  # timing-ok: 20 秒の上限
  for i in $(seq 1 100); do grep -q '^ADDR=' "$state/listen-win2.out" 2>/dev/null && break; sleep 0.2; done
  winaddr="$(tr -d '\r' <"$state/listen-win2.out" | sed -n 's/^ADDR=//p' | head -n 1)"
  if [ -n "$winaddr" ]; then targets+=("lan=$winaddr:$port"); else ng "確かめ用の手元の網の口を立てられない"; rc=1; fi
  out="$(pcrun System probe.ps1 post "${targets[@]}")" || true
  echo "$out"
  for t in "${targets[@]}"; do
    name="${t%%=*}"
    case "$(probe_val "$name" "$out")" in timeout | unreachable | blocked) echo "塞いだ: $name" ;; *) ng "塞いだ後も $name に届いた"; rc=1 ;; esac
  done
  [ "$(probe_val ext "$out")" = reach ] || { ng "api.github.com に HTTPS で届かない（probe）"; rc=1; }
  close_listeners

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
  left="$(wsb_running "$wsb")"
  [ -z "$left" ] || { ng "終わった後に動いている Sandbox がある: $left"; rc=1; }
  wait "$up_pid" 2>/dev/null || true
  [ "$rc" = 0 ] || return 1
  echo "== Scenario: 本物の Sandbox で、私設網と手元の網を塞いだまま配る形が入り、片付けで残らない"
}

# ---------------------------------------------------------------- 入口

case "${1:-}" in
  --self-test) self_test; exit $? ;;
  --print-net-rules) net_rules; exit 0 ;;
  real-check-pc) real_check_pc; exit $? ;;
  up|down) ;;
  *) usage ;;
esac
cmd="$1"; REPO="${2:-}"; STATE="${3:-}"; target="${4:-}"
[ -d "$REPO" ] && [ -d "$STATE" ] && [ -n "$target" ] || usage
REPO="$(cd "$REPO" && pwd)"; STATE="$(cd "$STATE" && pwd)"

case "$target" in
  web | pc) "${cmd}_${target}" ;;
  android)
    sub="$HOOK_DIR/phone.sh"
    if [ -x "$sub" ]; then exec "$sub" "$cmd" "$REPO" "$STATE" "$target"; fi
    if [ "$cmd" = up ]; then unavailable "$target の相手を立てる台本がまだ無い"; fi
    exit 0 ;;
  *) echo "error: 知らない相手: $target" >&2; exit 2 ;;
esac
