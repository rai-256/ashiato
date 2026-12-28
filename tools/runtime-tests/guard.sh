#!/usr/bin/env bash

runtime_guard() {
  command -v sc.exe >/dev/null 2>&1 || return 0

  [[ "${GITHUB_ACTIONS:-}" == true ]] && return 0
  [[ "${USERNAME:-${USER:-}}" == WDAGUtilityAccount ]] && return 0

  local service
  for service in ashiato-server ashiato-db ashiato-server-dev ashiato-db-dev; do
    if sc.exe query "$service" >/dev/null 2>&1; then
      printf '%s\n' 'ashiato のサービスが登録されているため、Windows Sandbox または GitHub Actions の中で実行してください' >&2
      return 3
    fi
  done
  return 0
}

# 本体は subshell にし、片付けを EXIT に張る（RETURN の trap は set -e で落ちたときに走らず、一時の置き場が残る。review/code.md R30）
guard_self_test() (
  local work bin calls output rc guard_root
  guard_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-runtime-guard.XXXXXX")"
  trap 'rm -rf "$work"' EXIT
  bin="$work/bin"
  calls="$work/calls"
  mkdir -p "$bin"
  : >"$calls"

  cat >"$bin/sc.exe" <<'EOF'
#!/usr/bin/env bash
printf 'sc.exe %s\n' "$*" >>"${GUARD_CALLS:?}"
service="${2:-}"
case " ${RUNTIME_GUARD_REGISTERED:-} " in
  *" $service "*) exit 0 ;;
esac
exit 1060
EOF
  chmod +x "$bin/sc.exe"

  run_guard() {
    local registered="$1" actions="$2" username="$3" expected="$4"
    output="$work/output"
    rc=0
    (PATH="$bin:$PATH" RUNTIME_GUARD_REGISTERED="$registered" GITHUB_ACTIONS="$actions" \
      USERNAME="$username" GUARD_CALLS="$calls" runtime_guard) >"$output" 2>&1 || rc=$?
    [[ "$rc" == "$expected" ]] || { printf 'guard self-test: expected rc=%s, got rc=%s\n' "$expected" "$rc" >&2; return 1; }
  }

  echo '== Scenario: 本番のサービスが登録された PC で入れる試験を直に走らせると、何も入れずに断る'
  run_guard ashiato-server '' test-user 3
  [[ "$(wc -l <"$work/output")" == 1 ]] || { echo 'guard self-test: reason is not one line' >&2; return 1; }

  echo '== Scenario: 開発版のサービスだけが登録された PC でも、入れる試験を断る'
  # 守る 4 つのサービスを 1 つずつ登録して確かめる（1 つでも見なくなれば落ちる。review/code.md R10）
  local one
  for one in ashiato-server ashiato-db ashiato-server-dev ashiato-db-dev; do
    run_guard "$one" '' test-user 3 || { echo "guard self-test: $one だけが登録された PC を断らない" >&2; return 1; }
  done

  echo '== Scenario: Windows Sandbox の中では、本番の守りは断らない'
  run_guard ashiato-server '' WDAGUtilityAccount 0

  echo '== Scenario: CI の runner の中では、本番の守りは断らない'
  run_guard ashiato-server true test-user 0

  run_guard '' '' test-user 0
  # 登録が複数あっても、どれも見つける（偽の sc.exe が並びの途中の名前を見落とさない。review/code.md R30）
  run_guard 'ashiato-db ashiato-updater' '' test-user 3

  cat >"$bin/msiexec.exe" <<'EOF'
#!/usr/bin/env bash
printf 'msiexec.exe %s\n' "$*" >>"${GUARD_CALLS:?}"
EOF
  cat >"$bin/taskkill.exe" <<'EOF'
#!/usr/bin/env bash
printf 'taskkill.exe %s\n' "$*" >>"${GUARD_CALLS:?}"
EOF
  cat >"$bin/icacls.exe" <<'EOF'
#!/usr/bin/env bash
printf 'icacls.exe %s\n' "$*" >>"${GUARD_CALLS:?}"
EOF
  chmod +x "$bin/msiexec.exe" "$bin/taskkill.exe" "$bin/icacls.exe"
  : >"$calls"
  rc=0
  (PATH="$bin:$PATH" NG_OBSERVED_DIR='' RUNTIME_GUARD_REGISTERED=ashiato-server GITHUB_ACTIONS='' \
    USERNAME=test-user GUARD_CALLS="$calls" \
    "$guard_root/tools/release/install-check.sh" "$work/fake.zip") >"$work/install.out" 2>&1 || rc=$?
  [[ "$rc" == 3 ]] || { echo "guard self-test: install-check rc=$rc" >&2; return 1; }

  rc=0
  (PATH="$bin:$PATH" NG_OBSERVED_DIR='' RUNTIME_GUARD_REGISTERED=ashiato-server GITHUB_ACTIONS='' \
    USERNAME=test-user GUARD_CALLS="$calls" \
    "$guard_root/tools/release/soak-install.sh" "$work/server.zip" "$work/collector.zip") >"$work/soak.out" 2>&1 || rc=$?
  [[ "$rc" == 3 ]] || { echo "guard self-test: soak-install rc=$rc" >&2; return 1; }
  if grep -Eq '^(msiexec\.exe|taskkill\.exe|icacls\.exe) |^sc\.exe create ' "$calls"; then
    echo 'guard self-test: install or stop command was called after the guard' >&2
    return 1
  fi
  echo 'OK: runtime guard self-test'
)

if [[ "${BASH_SOURCE[0]}" == "$0" && "${1:-}" == --self-test && $# == 1 ]]; then
  set -euo pipefail
  guard_self_test
fi
