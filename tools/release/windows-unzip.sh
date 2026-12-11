#!/usr/bin/env bash
# 使い方: windows-unzip.sh [--check-workflows [<root>]|--check-dir <dir>|--self-test]
set -euo pipefail

ROOT="$(cd "${BASH_SOURCE[0]%/*}/../.." && pwd)"
TOOLS=(sed grep find tar sha256sum base64)
ZIP_B64='UEsDBBQAAAAAACBWi10gMDo2BgAAAAYAAAAJAAAAaGVsbG8udHh0aGVsbG8KUEsBAhQDFAAAAAAAIFaLXSAwOjYGAAAABgAAAAkAAAAAAAAAAAAAAIABAAAAAGhlbGxvLnR4dFBLBQYAAAAAAQABADcAAAAtAAAAAAA='

die() { echo "NG: $*" >&2; return 1; }

snapshot_tools() {
  local tool path
  for tool in "${TOOLS[@]}"; do
    path="$(command -v "$tool" || true)"
    printf '%s=%s\n' "$tool" "$path"
  done
}

check_tools_unchanged() {
  test "$1" = "$2" || die 'Git Bash の道具の場所が変わった'
}

probe_unzip() {
  local dir="$1" zip="$1/sample.zip" out="$1/out"
  printf '%s' "$ZIP_B64" | base64 -d >"$zip" || return
  mkdir "$out" || return
  MSYS_NO_PATHCONV=1 unzip -t "$zip" >/dev/null || return
  MSYS_NO_PATHCONV=1 unzip -q "$zip" -d "$out" || return
  MSYS_NO_PATHCONV=1 zipinfo -1 "$zip" | grep -qx 'hello.txt' || return
  test "$(cat "$out/hello.txt")" = hello
}

check_bin_dir() {
  local dir="$1" name
  test -x "$dir/unzip.exe" || { die "$dir/unzip.exe が無い"; return 1; }
  test -x "$dir/zipinfo.exe" || { die "$dir/zipinfo.exe が無い"; return 1; }
  while IFS= read -r -d '' name; do
    name="${name##*/}"
    case "$name" in
      unzip.exe|zipinfo.exe|*.dll) ;;
      *) die "許していないファイルを置く: $name"; return 1 ;;
    esac
  done < <(find "$dir" -maxdepth 1 -type f -print0)
}

check_workflows() {
  local root="${1:-$ROOT}"
  python3 - "$root" <<'PY'
import re
import sys
try:
    import yaml
except ImportError:
    print("workflow を読むのに python3 の yaml が要る", file=sys.stderr)
    raise SystemExit(1)

root = sys.argv[1]
bad = []

def windows_runner(job):
    runner = job.get("runs-on", "")
    def one_runner(value):
        runner = str(value)
        if "windows" in runner.lower():
            return True
        # An expression cannot be silently ignored: resolve a matrix key from
        # its declared values, or make the workflow author decide.
        compact = "".join(runner.split())
        if "${{" not in compact:
            return False
        match = re.fullmatch(r"\$\{\{matrix\.([A-Za-z_][A-Za-z0-9_-]*)\}\}", compact)
        if not match:
            bad.append(f"{filename}:{job_name}: runs-on の式を判定できない: {runner}")
            return False
        key = match.group(1)
        matrix = ((job.get("strategy") or {}).get("matrix") or {})
        values = matrix.get(key)
        if isinstance(values, list):
            return any("windows" in str(value).lower() for value in values)
        bad.append(f"{filename}:{job_name}: runs-on の matrix {key} を判定できない")
        return False

    if isinstance(runner, list):
        return any(one_runner(value) for value in runner)
    return one_runner(runner)

for filename in ("ci.yml", "number.yml", "nightly.yml"):
    path = f"{root}/.github/workflows/{filename}"
    try:
        with open(path, encoding="utf-8") as fh:
            doc = yaml.safe_load(fh) or {}
    except (OSError, yaml.YAMLError) as exc:
        print(f"{filename}: YAML を読めない: {exc}", file=sys.stderr)
        raise SystemExit(1)
    workflow_shell = ((doc.get("defaults") or {}).get("run") or {}).get("shell")
    jobs = doc.get("jobs") or {}
    for job_name, job in jobs.items():
        if not isinstance(job, dict):
            continue
        if not windows_runner(job):
            continue
        steps = job.get("steps") or []
        if not any("tools/release/" in str(step.get("run", "")) for step in steps if isinstance(step, dict)):
            continue
        checkout = next((i for i, step in enumerate(steps)
                         if isinstance(step, dict) and str(step.get("uses", "")).startswith("actions/checkout@")), None)
        reason = None
        if checkout is None or checkout + 1 >= len(steps):
            reason = "actions/checkout の直後の step が無い"
        else:
            step = steps[checkout + 1]
            if not isinstance(step, dict):
                reason = "checkout の直後の step が mapping でない"
            else:
                run = str(step.get("run", "")).strip().removeprefix("./")
                job_shell = ((job.get("defaults") or {}).get("run") or {}).get("shell")
                shell = step.get("shell") or job_shell or workflow_shell
                if run != "tools/release/windows-unzip.sh":
                    reason = "checkout の直後が windows-unzip.sh でない"
                elif shell != "bash":
                    reason = f"windows-unzip.sh の shell が bash でない: {shell}"
        if reason:
            bad.append(f"{filename}:{job_name}: {reason}")
if bad:
    print("\n".join(bad), file=sys.stderr)
    raise SystemExit(1)
PY
}

self_test() (
  local d fake root original marker probe_bin
  d="$(mktemp -d)"
  trap 'rm -rf "$d"' EXIT
  root="$d/root"
  original="$d/original"
  mkdir -p "$original/.github/workflows"
  cp "$ROOT"/.github/workflows/{ci,number,nightly}.yml "$original/.github/workflows/"

  prepare_workflow_fixture() {
    rm -rf "$root"
    mkdir -p "$root"
    cp -R "$original/.github" "$root/"
    python3 - "$root" <<'PY'
import pathlib, sys, yaml
root = pathlib.Path(sys.argv[1])
targets = {
    "ci.yml": ("package-windows", "install-windows"),
    "number.yml": ("build-windows",),
    "nightly.yml": ("package-windows",),
}
for filename, jobs in targets.items():
    path = root / ".github/workflows" / filename
    doc = yaml.safe_load(path.read_text())
    for job_name in jobs:
        steps = doc["jobs"][job_name]["steps"]
        if not any(str(step.get("run", "")).strip().removeprefix("./") ==
                   "tools/release/windows-unzip.sh" for step in steps):
            steps.insert(1, {"run": "tools/release/windows-unzip.sh", "shell": "bash"})
    path.write_text(yaml.safe_dump(doc, sort_keys=False))
PY
  }

  prepare_workflow_fixture
  check_workflows "$root"
  echo 'self-test: workflow-ok ok'

  prepare_workflow_fixture
  python3 - "$root" <<'PY'
import pathlib, sys, yaml
root = pathlib.Path(sys.argv[1])
path = root / ".github/workflows/ci.yml"
doc = yaml.safe_load(path.read_text())
steps = doc["jobs"]["package-windows"]["steps"]
steps[:] = [s for s in steps if str(s.get("run", "")).strip().removeprefix("./") != "tools/release/windows-unzip.sh"]
path.write_text(yaml.safe_dump(doc, sort_keys=False))
PY
  if check_workflows "$root" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: step-missing ok'

  prepare_workflow_fixture
  python3 - "$root" <<'PY'
import pathlib, sys, yaml
root = pathlib.Path(sys.argv[1]); path = root / ".github/workflows/ci.yml"
doc = yaml.safe_load(path.read_text()); steps = doc["jobs"]["package-windows"]["steps"]
checkout = next(i for i, s in enumerate(steps) if str(s.get("uses", "")).startswith("actions/checkout@"))
unzip = next(s for s in steps if str(s.get("run", "")).strip().removeprefix("./") == "tools/release/windows-unzip.sh")
steps.remove(unzip); steps.insert(checkout + 2, unzip)
path.write_text(yaml.safe_dump(doc, sort_keys=False))
PY
  if check_workflows "$root" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: step-moved ok'

  prepare_workflow_fixture
  python3 - "$root" <<'PY'
import pathlib, sys, yaml
root = pathlib.Path(sys.argv[1]); path = root / ".github/workflows/ci.yml"
doc = yaml.safe_load(path.read_text()); steps = doc["jobs"]["package-windows"]["steps"]
next(s for s in steps if str(s.get("run", "")).strip().removeprefix("./") == "tools/release/windows-unzip.sh").pop("shell", None)
path.write_text(yaml.safe_dump(doc, sort_keys=False))
PY
  if check_workflows "$root" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: shell-missing ok'

  prepare_workflow_fixture
  python3 - "$root" <<'PY'
import pathlib, sys, yaml
root = pathlib.Path(sys.argv[1]); path = root / ".github/workflows/ci.yml"
doc = yaml.safe_load(path.read_text()); job = doc["jobs"]["package-windows"]
job["runs-on"] = "${{matrix.os}}"
job["strategy"] = {"matrix": {"os": ["ubuntu-latest", "windows-latest"]}}
job["steps"] = [s for s in job["steps"] if str(s.get("run", "")).strip().removeprefix("./") != "tools/release/windows-unzip.sh"]
path.write_text(yaml.safe_dump(doc, sort_keys=False))
PY
  if check_workflows "$root" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: matrix-windows ok'

  prepare_workflow_fixture
  python3 - "$root" <<'PY'
import pathlib, sys, yaml
root = pathlib.Path(sys.argv[1]); path = root / ".github/workflows/ci.yml"
doc = yaml.safe_load(path.read_text()); job = doc["jobs"]["package-windows"]
job["runs-on"] = "${{ inputs.os }}"
path.write_text(yaml.safe_dump(doc, sort_keys=False))
PY
  if check_workflows "$root" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: expression-unresolved ok'

  prepare_workflow_fixture
  python3 - "$root" <<'PY'
import pathlib, sys, yaml
root = pathlib.Path(sys.argv[1]); path = root / ".github/workflows/ci.yml"
doc = yaml.safe_load(path.read_text()); job = doc["jobs"]["package-windows"]
job["runs-on"] = "x-${{ matrix.os }}"
job["steps"] = [s for s in job["steps"] if str(s.get("run", "")).strip().removeprefix("./") != "tools/release/windows-unzip.sh"]
path.write_text(yaml.safe_dump(doc, sort_keys=False))
PY
  if check_workflows "$root" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: expression-embedded ok'

  prepare_workflow_fixture
  python3 - "$root" <<'PY'
import pathlib, sys, yaml
root = pathlib.Path(sys.argv[1]); path = root / ".github/workflows/ci.yml"
doc = yaml.safe_load(path.read_text()); job = doc["jobs"]["package-windows"]
job["runs-on"] = ["self-hosted", "${{ matrix.os }}"]
job["steps"] = [s for s in job["steps"] if str(s.get("run", "")).strip().removeprefix("./") != "tools/release/windows-unzip.sh"]
path.write_text(yaml.safe_dump(doc, sort_keys=False))
PY
  if check_workflows "$root" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: expression-list ok'

  fake="$d/fake"; mkdir -p "$fake"
  printf '#!/usr/bin/env bash\nif [[ "$*" == *" -d "* ]]; then printf hello >"${@: -1}/hello.txt"; fi\nexit 0\n' >"$fake/unzip"
  printf '#!/usr/bin/env bash\necho hello.txt\n' >"$fake/zipinfo"
  chmod +x "$fake/unzip" "$fake/zipinfo"
  PATH="$fake:$PATH" "$BASH" "$ROOT/tools/release/windows-unzip.sh" >/dev/null
  echo 'self-test: fake-unzip-present ok'

  mkdir "$d/bad-probe"
  printf '#!/usr/bin/env bash\nif [[ "$1" == "-t" ]]; then exit 9; fi\nif [[ "$1" == "-q" ]]; then printf hello >"${@: -1}/hello.txt"; fi\n' >"$d/bad-probe/unzip"
  printf '#!/usr/bin/env bash\necho hello.txt\n' >"$d/bad-probe/zipinfo"
  chmod +x "$d/bad-probe/unzip" "$d/bad-probe/zipinfo"
  bad_probe_output="$(PATH="$d/bad-probe:$PATH" "$BASH" "$ROOT/tools/release/windows-unzip.sh" 2>&1)" || bad_probe_rc=$?
  test "${bad_probe_rc:-0}" -ne 0 || return 1
  grep -qF 'Windows でもない' <<<"$bad_probe_output" || return 1
  echo 'self-test: probe-failure ok'

  mkdir "$d/no-tools"
  ln -s "$(command -v uname)" "$d/no-tools/uname"
  no_unzip_output="$(PATH="$d/no-tools" "$BASH" "$ROOT/tools/release/windows-unzip.sh" 2>&1)" || no_unzip_rc=$?
  test "${no_unzip_rc:-0}" -eq 1 || return 1
  grep -qF 'Windows でもない' <<<"$no_unzip_output" || return 1
  echo 'self-test: no-unzip-not-windows ok'

  mkdir -p "$d/bin"; touch "$d/bin/unzip.exe" "$d/bin/zipinfo.exe" "$d/bin/x.dll"; chmod +x "$d/bin"/*.exe
  "$BASH" "$ROOT/tools/release/windows-unzip.sh" --check-dir "$d/bin"
  echo 'self-test: dir-ok ok'
  touch "$d/bin/sed.exe"
  if "$BASH" "$ROOT/tools/release/windows-unzip.sh" --check-dir "$d/bin" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: dir-extra-exe ok'

  mkdir "$d/missing-unzip"; touch "$d/missing-unzip/zipinfo.exe"; chmod +x "$d/missing-unzip/zipinfo.exe"
  if check_bin_dir "$d/missing-unzip" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: dir-missing-unzip ok'

  before="$(snapshot_tools)"
  if check_tools_unchanged "$before" "$before"$'\nsed=/not-git-bash/sed' >/dev/null 2>&1; then return 1; fi
  echo 'self-test: tool-path-changed ok'

  source="$d/msys/usr/bin"; runner_temp="$d/runner"; fake_platform="$d/platform"
  marker="$d/installed-probe-used"; pacman_marker="$d/pacman-used"; probe_bin="$runner_temp/windows-unzip/probe-bin"
  mkdir -p "$source" "$runner_temp" "$fake_platform" "$probe_bin"
  ln -s ../bin/unzip.exe "$probe_bin/unzip"
  ln -s ../bin/zipinfo.exe "$probe_bin/zipinfo"
  printf '#!/usr/bin/env bash\necho "$*" >>"%s"\nif [ "$1" = -S ]; then exit 1; fi\nexit 0\n' "$pacman_marker" >"$source/pacman.exe"
  printf '#!/usr/bin/env bash\ntest -z "${WINDOWS_UNZIP_SELF_TEST_MARKER:-}" || echo unzip >>"$WINDOWS_UNZIP_SELF_TEST_MARKER"\ncase "$1" in -t) exit 0;; -q) while [ "$1" != "-d" ]; do shift; done; mkdir -p "$2"; printf hello >"$2/hello.txt";; esac\n' >"$source/unzip.exe"
  printf '#!/usr/bin/env bash\ntest -z "${WINDOWS_UNZIP_SELF_TEST_MARKER:-}" || echo zipinfo >>"$WINDOWS_UNZIP_SELF_TEST_MARKER"\necho hello.txt\n' >"$source/zipinfo.exe"
  printf '#!/usr/bin/env bash\nprintf "DLL Name: msys-2.0.dll\\n"\n' >"$fake_platform/objdump"
  printf '#!/usr/bin/env bash\ncase "$1" in -w|-u) printf "%%s\\n" "$2";; esac\n' >"$fake_platform/cygpath"
  printf '#!/usr/bin/env bash\necho MINGW64_NT\n' >"$fake_platform/uname"
  printf fake >"$source/msys-2.0.dll"
  chmod +x "$source"/*.exe "$fake_platform"/*
  install_output="$(PATH="$fake_platform:$PATH" RUNNER_TEMP="$runner_temp" GITHUB_PATH="$d/github-path" WINDOWS_UNZIP_SELF_TEST=1 WINDOWS_UNZIP_SELF_TEST_MARKER="$marker" WINDOWS_UNZIP_SELF_TEST_PROBE_PATH="$probe_bin" install_unzip "$source")"
  grep -qxF -- '-S --noconfirm --needed unzip' "$pacman_marker" || return 1
  grep -qxF -- '-Sy --noconfirm --needed unzip' "$pacman_marker" || return 1
  grep -qxF "objdump: $fake_platform/objdump" <<<"$install_output" || return 1
  grep -qxF 'unzip probe: ok' <<<"$install_output" || return 1
  grep -qxF 'unzip directory files:' <<<"$install_output" || return 1
  grep -qxF 'msys-2.0.dll' <<<"$install_output" || return 1
  test "$(cat "$d/github-path")" = "$runner_temp/windows-unzip/bin" || return 1
  check_bin_dir "$runner_temp/windows-unzip/bin"
  test -f "$runner_temp/windows-unzip/bin/msys-2.0.dll" || return 1
  test "$(sort -u "$marker")" = $'unzip\nzipinfo' || return 1

  shadow_tools="$d/shadow-tools"; mkdir "$shadow_tools"
  printf '#!/usr/bin/env bash\n' >"$shadow_tools/sed"; chmod +x "$shadow_tools/sed"
  printf '#!/usr/bin/env bash\ncase "$1" in -w) printf "%%s\\n" "$2";; -u) printf "%%s\\n" "%s";; esac\n' "$shadow_tools" >"$fake_platform/cygpath"
  chmod +x "$fake_platform/cygpath"
  if PATH="$fake_platform:$PATH" RUNNER_TEMP="$runner_temp" GITHUB_PATH="$d/github-path" WINDOWS_UNZIP_SELF_TEST=1 WINDOWS_UNZIP_SELF_TEST_PROBE_PATH="$probe_bin" install_unzip "$source" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: install-unzip ok'
)

install_unzip() {
  local platform source dest windows_dest probe_path before after file dlls
  platform="$(uname -s)"
  before="$(snapshot_tools)"
  source="${1:-/c/msys64/usr/bin}"
  if test -n "${1:-}" && test "${WINDOWS_UNZIP_SELF_TEST:-}" != 1; then
    die '自己試験以外で MSYS2 の場所は指定できない'
    return 1
  fi
  case "$platform" in MINGW*|MSYS*) ;; *) die "unzip と zipinfo が無く、Windows でもない: $platform"; return 1;; esac
  if ! "$source/pacman.exe" -S --noconfirm --needed unzip; then
    "$source/pacman.exe" -Sy --noconfirm --needed unzip
  fi
  dest="${RUNNER_TEMP:?RUNNER_TEMP が無い}/windows-unzip/bin"
  mkdir -p "$dest"
  cp "$source/unzip.exe" "$source/zipinfo.exe" "$dest/"
  command -v objdump >/dev/null 2>&1 || { die 'objdump が無く、unzip の DLL を調べられない'; return 1; }
  echo "objdump: $(command -v objdump)"
  dlls="$(objdump -p "$source/unzip.exe" "$source/zipinfo.exe" | awk '/DLL Name:/{print $3}' | sort -u)" || {
    die 'objdump で unzip の DLL を調べられない'
    return 1
  }
  while IFS= read -r file; do
    case "$file" in
      *.dll) test -f "$source/$file" && cp "$source/$file" "$dest/" ;;
    esac
  done <<<"$dlls"
  check_bin_dir "$dest"
  windows_dest="$(cygpath -w "$dest")"
  printf '%s\n' "$windows_dest" >> "${GITHUB_PATH:?GITHUB_PATH が無い}"
  probe_path="$(cygpath -u "$windows_dest")"
  if test "${WINDOWS_UNZIP_SELF_TEST:-}" = 1 && test -n "${WINDOWS_UNZIP_SELF_TEST_PROBE_PATH:-}"; then
    probe_path="$WINDOWS_UNZIP_SELF_TEST_PROBE_PATH"
  fi
  (
    test_dir="$(mktemp -d)"
    trap 'rm -rf "$test_dir"' EXIT
    PATH="$probe_path:$PATH" probe_unzip "$test_dir"
  )
  echo 'unzip probe: ok'
  after="$(PATH="$(cygpath -u "$windows_dest"):$PATH" snapshot_tools)"
  check_tools_unchanged "$before" "$after" || return 1
  "$source/pacman.exe" -Q unzip
  echo "unzip: $("$dest/unzip.exe" -v 2>&1 | head -n 1 || true)"
  echo "unzip directory: $dest"
  echo 'unzip directory files:'
  find "$dest" -maxdepth 1 -type f -printf '%f\n' | sort
  while IFS= read -r file; do
    sha256sum "$dest/$file"
  done < <(find "$dest" -maxdepth 1 -type f -printf '%f\n' | sort)
}

case "${1:-}" in
  --check-workflows) check_workflows "${2:-$ROOT}" ;;
  --self-test) self_test ;;
  --check-dir) check_bin_dir "${2:?ディレクトリが必要}" ;;
  "")
    if command -v unzip >/dev/null 2>&1 && command -v zipinfo >/dev/null 2>&1; then
      d="$(mktemp -d)"; trap 'rm -rf "$d"' EXIT
      if probe_unzip "$d"; then
        echo "unzip: $(command -v unzip)"
        echo "zipinfo: $(command -v zipinfo)"
        unzip -v 2>&1 | head -n 1 || true
      else
        echo "unzip は Git Bash の場所を読めないため MSYS2 から用意する: $(command -v unzip)" >&2
        install_unzip
      fi
    else
      install_unzip
    fi
    ;;
  *) echo "使い方: $0 [--check-workflows [<root>]|--check-dir <dir>|--self-test]" >&2; exit 2 ;;
esac
