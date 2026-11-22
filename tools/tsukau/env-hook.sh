#!/usr/bin/env bash
# 使ってみる席（harness2 の `scripts/tsukau.py`）の差し込み口（CH21 design D1・D7。宣言は tools/tsukau/tsukau.json）。
#
#   tools/tsukau/env-hook.sh up   <repo> <state> <target>   相手を立て、用意ができたら <state>/ready を置いて前景で待つ
#   tools/tsukau/env-hook.sh down <repo> <state> <target>   up が作ったものを片付ける。残りがあれば rc=1
#   tools/tsukau/env-hook.sh --self-test
#
# <target> は web（画面）・pc・android（携帯）。web はこの台本が立てる。pc・android は同じ置き場の pc.sh・phone.sh に渡す
# （まだ無ければ UNAVAILABLE=）。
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

usage() { sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }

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

  [ "$fail" = 0 ] || { echo "env-hook.sh --self-test: 落ちた" >&2; return 1; }
  echo "env-hook.sh --self-test: 通った"
}

# ---------------------------------------------------------------- 入口

case "${1:-}" in
  --self-test) self_test; exit $? ;;
  up|down) ;;
  *) usage ;;
esac
cmd="$1"; REPO="${2:-}"; STATE="${3:-}"; target="${4:-}"
[ -d "$REPO" ] && [ -d "$STATE" ] && [ -n "$target" ] || usage
REPO="$(cd "$REPO" && pwd)"; STATE="$(cd "$STATE" && pwd)"

case "$target" in
  web) "${cmd}_web" ;;
  pc|android)
    sub="$HOOK_DIR/$([ "$target" = pc ] && echo pc.sh || echo phone.sh)"
    if [ -x "$sub" ]; then exec "$sub" "$cmd" "$REPO" "$STATE" "$target"; fi
    if [ "$cmd" = up ]; then unavailable "$target の相手を立てる台本がまだ無い"; fi
    exit 0 ;;
  *) echo "error: 知らない相手: $target" >&2; exit 2 ;;
esac
