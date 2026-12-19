#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
. "$root/tools/ports.sh"
# 環境ファイルの名前は、読む側（ci.yml の rust の job・tasks.md の検証・--self-test）と同じ 1 つに固定する（review R74）。
# 並走する worktree は $TMPDIR が別（ハーネスが worktree ごとに渡す）。同じ $TMPDIR で別の port の環境が既にあれば、
# 上書きせずに断り、down も自分の port の環境しか消さない（review R68）。置き場（work_root）は port ごと
env_file="${TMPDIR:-/tmp}/st31-offsite.env"
work_root="${ASHIATO_ST31_OFFSITE_ROOT:-${TMPDIR:-/tmp}/st31-offsite-${ASHIATO_REST_PORT}}"
data_dir="$work_root/data"
container="ashiato-st31-rest-server-${ASHIATO_REST_PORT}"
password="${ASHIATO_ST31_REST_PASSWORD:-$(openssl rand -hex 24)}"

die() { echo "NG: $*" >&2; exit 1; }
usage() { echo "使い方: $0 up|down|env-path|--self-test" >&2; exit 2; }

# 環境ファイルが持つ rest-server の port（無ければ空）
env_port() {
  [[ -f "$env_file" ]] || return 0
  sed -n 's#^export ASHIATO_TEST_REST_URL=rest:http://127\.0\.0\.1:\([0-9]*\)/.*#\1#p' "$env_file" | head -n 1
}

write_env() {
  local restic="$1" url="rest:http://127.0.0.1:${ASHIATO_REST_PORT}/ashiato"
  mkdir -p "$(dirname "$env_file")"
  umask 077
  {
    printf 'export ASHIATO_TEST_RESTIC=%q\n' "$restic"
    printf 'export ASHIATO_TEST_REST_URL=%q\n' "$url"
    printf 'export ASHIATO_TEST_REST_DATA=%q\n' "$data_dir"
    printf 'export ASHIATO_TEST_REST_USERNAME=%q\n' 'ashiato'
    printf 'export ASHIATO_TEST_REST_PASSWORD=%q\n' "$password"
    # The test server is deliberately loopback; production defaults remain
    # private overlay networks only.
    printf 'export ASHIATO_OFFSITE_ALLOWED_NETS=%q\n' '127.0.0.0/8'
  } >"$env_file"
  chmod 600 "$env_file"
}

up() {
  command -v docker >/dev/null || die 'docker が無い'
  local other; other="$(env_port)"
  [[ -z "$other" || "$other" == "$ASHIATO_REST_PORT" ]] ||
    die "$env_file は別の rest-server（port $other）の環境。別の worktree が使っている。TMPDIR を分けるか、そちらで down する"
  mkdir -p "$data_dir"
  local restic
  restic="$work_root/restic"
  if [[ ! -x "$restic" ]]; then
    "$root/tools/release/restic.sh" fetch linux "$work_root" >/dev/null
  fi
  if docker ps -a --format '{{.Names}}' | grep -Fxq "$container"; then
    docker rm -f "$container" >/dev/null
  fi
  docker run -d --name "$container" -p "127.0.0.1:$ASHIATO_REST_PORT:8000" -v "$data_dir:/data" \
    -e OPTIONS='--private-repos' restic/rest-server:0.14.0 >/dev/null
  docker exec "$container" rm -f /data/.htpasswd >/dev/null
  docker exec -e "ST31_PASSWORD=$password" "$container" sh -c 'htpasswd -B -c -b /data/.htpasswd ashiato "$ST31_PASSWORD"' >/dev/null 2>&1 || die 'rest-server の利用者を作れない'
  docker restart "$container" >/dev/null
  write_env "$restic"
  echo "環境を書いた: $env_file"
}

down() {
  if command -v docker >/dev/null && docker ps -a --format '{{.Names}}' | grep -Fxq "$container"; then
    docker exec "$container" sh -c 'chmod -R u+rwX,go+rwX /data || true' >/dev/null 2>&1 || true
    docker rm -f "$container" >/dev/null
  fi
  chmod -R u+rwX,go+rwX "$work_root" >/dev/null 2>&1 || true
  rm -rf -- "$work_root"
  local other; other="$(env_port)"
  if [[ -z "$other" || "$other" == "$ASHIATO_REST_PORT" ]]; then rm -f -- "$env_file"; fi
}

self_test() {
  local test_root="$(mktemp -d "${TMPDIR:-/tmp}/st31-offsite-self-test.XXXXXX")"
  trap "TMPDIR='$test_root' ASHIATO_ST31_OFFSITE_ROOT='$test_root/work' '$0' down >/dev/null 2>&1 || true; rm -rf '$test_root'" EXIT
  ASHIATO_ST31_OFFSITE_ROOT="$test_root/work" TMPDIR="$test_root" "$0" up >/dev/null
  # shellcheck disable=SC1090
  [[ "$(TMPDIR="$test_root" "$0" env-path)" == "$test_root/st31-offsite.env" ]] || die 'env-path が環境ファイルを指さない'
  . "$test_root/st31-offsite.env"
  [[ -x "$ASHIATO_TEST_RESTIC" && -n "$ASHIATO_TEST_REST_URL" ]] || die '試験環境を書けない'
  # 合言葉は up（子）が作ったもの。親の $password は別の乱数（review R74）
  password="$ASHIATO_TEST_REST_PASSWORD"
  echo '== 別の port の環境ファイルを上書きしない'
  if TMPDIR="$test_root" ASHIATO_REST_PORT=$((ASHIATO_REST_PORT + 1)) ASHIATO_ST31_OFFSITE_ROOT="$test_root/other" "$0" up >/dev/null 2>&1; then
    die '別の port の up が環境ファイルを上書きした'
  fi
  TMPDIR="$test_root" ASHIATO_REST_PORT=$((ASHIATO_REST_PORT + 1)) ASHIATO_ST31_OFFSITE_ROOT="$test_root/other" "$0" down >/dev/null
  grep -Fq ":${ASHIATO_REST_PORT}/" "$test_root/st31-offsite.env" || die '別の port の down が環境ファイルを消した'
  [[ -d "$test_root/work/data" ]] || die '別の port の down が置き場を消した'
  export XDG_CACHE_HOME="$test_root/cache"
  RESTIC_REST_USERNAME=ashiato RESTIC_REST_PASSWORD="$password" RESTIC_PASSWORD=repository-password "$ASHIATO_TEST_RESTIC" -r "$ASHIATO_TEST_REST_URL" init >/dev/null
  mkdir -p "$test_root/source"
  printf 'st31\n' >"$test_root/source/value"
  RESTIC_REST_USERNAME=ashiato RESTIC_REST_PASSWORD="$password" RESTIC_PASSWORD=repository-password "$ASHIATO_TEST_RESTIC" -r "$ASHIATO_TEST_REST_URL" backup "$test_root/source" >/dev/null
  [[ "$(RESTIC_REST_USERNAME=ashiato RESTIC_REST_PASSWORD="$password" RESTIC_PASSWORD=repository-password "$ASHIATO_TEST_RESTIC" -r "$ASHIATO_TEST_REST_URL" snapshots --json | grep -c '"id"')" -ge 1 ]] || die 'snapshot が無い'
  TMPDIR="$test_root" ASHIATO_ST31_OFFSITE_ROOT="$test_root/work" "$0" down >/dev/null
  [[ ! -e "$test_root/st31-offsite.env" && ! -e "$test_root/work" ]] || die '試験環境を消せない'
  echo 'OK: rest-server の初期化・backup・snapshots・down に成功'
}

case "${1:-}" in
  up) up ;;
  down) down ;;
  env-path) printf '%s\n' "$env_file" ;;
  --self-test) self_test ;;
  *) usage ;;
esac
