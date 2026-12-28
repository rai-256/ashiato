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

# 落ちたときは、どの命令が何の rc で落ち、何を出したかを標準エラーに出す（CI のログに理由が残る）
probe_step() {
  local log="$1" rc=0
  shift
  MSYS_NO_PATHCONV=1 "$@" >"$log" 2>&1 || rc=$?
  test "$rc" -eq 0 && return 0
  echo "NG: probe: '$*' が rc=$rc で落ちた（$1: $(command -v "$1" || echo 見つからない)）" >&2
  sed 's/^/  | /' "$log" >&2
  return 1
}

probe_unzip() {
  local dir="$1" zip="$1/sample.zip" out="$1/out" log="$1/probe.log"
  printf '%s' "$ZIP_B64" | base64 -d >"$zip" || { die "probe: 確かめの zip を書けない: $zip"; return 1; }
  mkdir "$out" || { die "probe: 展開先を作れない: $out"; return 1; }
  probe_step "$log" unzip -t "$zip" || return 1
  probe_step "$log" unzip -q "$zip" -d "$out" || return 1
  probe_step "$log" zipinfo -1 "$zip" || return 1
  grep -qx 'hello.txt' "$log" || { die "probe: zipinfo の一覧に hello.txt が無い"; sed 's/^/  | /' "$log" >&2; return 1; }
  test -f "$out/hello.txt" || { die "probe: 展開した $out/hello.txt が無い"; return 1; }
  test "$(cat "$out/hello.txt")" = hello || { die "probe: 展開した hello.txt の中身が違う"; return 1; }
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
    "ci.yml": ("package-windows", "install-windows", "install-windows-update-apply", "install-windows-restore"),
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
  ln -s ../usr/bin/unzip.exe "$probe_bin/unzip"
  ln -s ../usr/bin/zipinfo.exe "$probe_bin/zipinfo"
  printf '#!/usr/bin/env bash\necho "$*" >>"%s"\nif [ "$1" = -S ]; then exit 1; fi\nexit 0\n' "$pacman_marker" >"$source/pacman.exe"
  printf '#!/usr/bin/env bash\nhere="$(dirname "$(readlink -f "$0")")"\nif ! grep -qxF "/git-tmp /tmp ntfs binary,posix=0,noacl 0 0" "$here/../../etc/fstab" 2>/dev/null; then echo "cannot find zipfile $2" >&2; exit 9; fi\ntest -z "${WINDOWS_UNZIP_SELF_TEST_MARKER:-}" || echo unzip >>"$WINDOWS_UNZIP_SELF_TEST_MARKER"\ncase "$1" in -t) exit 0;; -q) while [ "$1" != "-d" ]; do shift; done; mkdir -p "$2"; printf hello >"$2/hello.txt";; esac\n' >"$source/unzip.exe"
  printf '#!/usr/bin/env bash\ntest -z "${WINDOWS_UNZIP_SELF_TEST_MARKER:-}" || echo zipinfo >>"$WINDOWS_UNZIP_SELF_TEST_MARKER"\necho hello.txt\n' >"$source/zipinfo.exe"
  printf '#!/usr/bin/env bash\nprintf "DLL Name: msys-2.0.dll\\n"\n' >"$fake_platform/objdump"
  printf '#!/usr/bin/env bash\ncase "$1" in -w|-u) printf "%%s\\n" "$2";; -m) test "$2" = /tmp && echo /git-tmp;; esac\n' >"$fake_platform/cygpath"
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
  test "$(cat "$d/github-path")" = "$runner_temp/windows-unzip/usr/bin" || return 1
  check_bin_dir "$runner_temp/windows-unzip/usr/bin"
  test -f "$runner_temp/windows-unzip/usr/bin/msys-2.0.dll" || return 1
  # 置いた MSYS2 の実行時ライブラリの根（usr/bin の 2 つ上）に、Git Bash の /tmp の実体を指す mount の表を置く（design D2 の記録 2）
  test "$(cat "$runner_temp/windows-unzip/etc/fstab")" = $'none / cygdrive binary,posix=0,noacl,user 0 0\n/git-tmp /tmp ntfs binary,posix=0,noacl 0 0' || return 1
  grep -qxF 'unzip runtime: MSYS2' <<<"$install_output" || return 1
  test "$(sort -u "$marker")" = $'unzip\nzipinfo' || return 1

  shadow_tools="$d/shadow-tools"; mkdir "$shadow_tools"
  printf '#!/usr/bin/env bash\n' >"$shadow_tools/sed"; chmod +x "$shadow_tools/sed"
  printf '#!/usr/bin/env bash\ncase "$1" in -w) printf "%%s\\n" "$2";; -u) printf "%%s\\n" "%s";; -m) test "$2" = /tmp && echo /git-tmp;; esac\n' "$shadow_tools" >"$fake_platform/cygpath"
  chmod +x "$fake_platform/cygpath"
  if PATH="$fake_platform:$PATH" RUNNER_TEMP="$runner_temp" GITHUB_PATH="$d/github-path" WINDOWS_UNZIP_SELF_TEST=1 WINDOWS_UNZIP_SELF_TEST_PROBE_PATH="$probe_bin" install_unzip "$source" >/dev/null 2>&1; then return 1; fi
  echo 'self-test: install-unzip ok'

  # CH40 design D2 の反転 (1): MSYS2 の DLL を写した先では probe が落ち（rc=9 と出力が理由としてログに出る）、
  # Git の実行時ライブラリで置き直すと通る
  fb="$d/fallback"; fb_source="$fb/msys/usr/bin"; fb_git="$fb/git/usr/bin"; fb_temp="$fb/runner"; fb_probe="$fb_temp/windows-unzip/probe-bin"
  mkdir -p "$fb_source" "$fb_git" "$fb_temp" "$fb_probe"
  ln -s ../usr/bin/unzip.exe "$fb_probe/unzip"
  ln -s ../usr/bin/zipinfo.exe "$fb_probe/zipinfo"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$fb_source/pacman.exe"
  printf '#!/usr/bin/env bash\nhere="$(dirname "$(readlink -f "$0")")"\nif [ "$(cat "$here/msys-2.0.dll")" != git ]; then echo "cannot find zipfile $2" >&2; exit 9; fi\ncase "$1" in -q) while [ "$1" != "-d" ]; do shift; done; mkdir -p "$2"; printf hello >"$2/hello.txt";; esac\n' >"$fb_source/unzip.exe"
  printf '#!/usr/bin/env bash\necho hello.txt\n' >"$fb_source/zipinfo.exe"
  printf '#!/usr/bin/env bash\ncase "$1" in -w|-u) printf "%%s\\n" "$2";; -m) test "$2" = /tmp && echo /git-tmp;; esac\n' >"$fake_platform/cygpath"
  chmod +x "$fb_source"/*.exe "$fake_platform/cygpath"
  printf msys2 >"$fb_source/msys-2.0.dll"
  printf git >"$fb_git/msys-2.0.dll"
  fb_rc=0
  fb_output="$(PATH="$fake_platform:$PATH" RUNNER_TEMP="$fb_temp" GITHUB_PATH="$fb/github-path" WINDOWS_UNZIP_SELF_TEST=1 WINDOWS_UNZIP_SELF_TEST_PROBE_PATH="$fb_probe" WINDOWS_UNZIP_SELF_TEST_GIT_BIN="$fb_git" install_unzip "$fb_source" 2>&1)" || fb_rc=$?
  test "$fb_rc" -eq 0 || { printf '%s\n' "$fb_output" >&2; return 1; }
  grep -qF "' が rc=9 で落ちた" <<<"$fb_output" || return 1
  grep -qF '  | cannot find zipfile' <<<"$fb_output" || return 1
  grep -qxF "unzip runtime: Git ($fb_git)" <<<"$fb_output" || return 1
  test "$(cat "$fb_temp/windows-unzip/usr/bin/msys-2.0.dll")" = git || return 1
  test "$(cat "$fb/github-path")" = "$fb_temp/windows-unzip/usr/bin" || return 1
  echo 'self-test: install-unzip-git-runtime ok'

  # Git の実行時ライブラリでも通らなければ、GITHUB_PATH に書かずに理由を出して止める
  printf other >"$fb_git/msys-2.0.dll"; rm -f "$fb/github-path"
  fb_rc=0
  fb_output="$(PATH="$fake_platform:$PATH" RUNNER_TEMP="$fb_temp" GITHUB_PATH="$fb/github-path" WINDOWS_UNZIP_SELF_TEST=1 WINDOWS_UNZIP_SELF_TEST_PROBE_PATH="$fb_probe" WINDOWS_UNZIP_SELF_TEST_GIT_BIN="$fb_git" install_unzip "$fb_source" 2>&1)" || fb_rc=$?
  test "$fb_rc" -ne 0 || return 1
  grep -qF 'Git の実行時ライブラリでも probe が通らない' <<<"$fb_output" || return 1
  test ! -e "$fb/github-path" || return 1
  echo 'self-test: install-unzip-both-fail ok'

  # MSYS2 にだけある DLL を unzip が読み込むなら、MSYS2 の DLL を混ぜずに止める
  printf git >"$fb_git/msys-2.0.dll"
  printf '#!/usr/bin/env bash\nprintf "DLL Name: msys-2.0.dll\\nDLL Name: msys-bz2-1.dll\\nDLL Name: KERNEL32.dll\\n"\n' >"$fake_platform/objdump"
  printf bz2 >"$fb_source/msys-bz2-1.dll"
  fb_rc=0
  fb_output="$(PATH="$fake_platform:$PATH" RUNNER_TEMP="$fb_temp" GITHUB_PATH="$fb/github-path" WINDOWS_UNZIP_SELF_TEST=1 WINDOWS_UNZIP_SELF_TEST_PROBE_PATH="$fb_probe" WINDOWS_UNZIP_SELF_TEST_GIT_BIN="$fb_git" install_unzip "$fb_source" 2>&1)" || fb_rc=$?
  test "$fb_rc" -ne 0 || return 1
  grep -qF 'msys-bz2-1.dll が無い（MSYS2 にだけある）' <<<"$fb_output" || return 1
  echo 'self-test: install-unzip-git-missing-dll ok'
)

# unzip.exe・zipinfo.exe を dest に写し、読み込む DLL を dll_source から写す。
# dll_source が MSYS2 でないとき（design D2 の反転 (1): Git の実行時ライブラリ）、MSYS2 にだけある DLL は写さずに止める
place_unzip() {
  local source="$1" dll_source="$2" dest="$3" dlls="$4" tmp_win="$5" file root
  rm -rf "$dest"
  mkdir -p "$dest"
  # MSYS2 の実行時ライブラリは DLL の場所（<根>/usr/bin）から根を決め、<根>/etc/fstab を読む。
  # /tmp を Git Bash の /tmp の実体（Windows の形の場所）に、/c/… をドライブに向ける（design D2 の記録 2）。
  # Git の fstab の usertemp は写さない: Git Bash から起こすと TMP が /tmp の形で渡り、子が実体を引けない
  root="${dest%/usr/bin}"
  test "$root" != "$dest" || { die "置く先が <根>/usr/bin の形でない: $dest"; return 1; }
  test -n "$tmp_win" || { die 'Git Bash の /tmp の実体を引けない'; return 1; }
  mkdir -p "$root/etc"
  printf 'none / cygdrive binary,posix=0,noacl,user 0 0\n%s /tmp ntfs binary,posix=0,noacl 0 0\n' "${tmp_win// /\\040}" >"$root/etc/fstab"
  cp "$source/unzip.exe" "$source/zipinfo.exe" "$dest/"
  while IFS= read -r file; do
    case "$file" in
      *.dll)
        if test -f "$dll_source/$file"; then
          cp "$dll_source/$file" "$dest/"
        elif test "$dll_source" != "$source" && test -f "$source/$file"; then
          die "Git の実行時ライブラリの場所に $file が無い（MSYS2 にだけある）: $dll_source"
          return 1
        fi
        ;;
    esac
  done <<<"$dlls"
  check_bin_dir "$dest"
}

# 置いたフォルダを GITHUB_PATH に書くのと同じ文字列で PATH の前に足し、probe を走らせる
probe_placed() {
  local windows_dest="$1" probe_path
  probe_path="$(cygpath -u "$windows_dest")"
  if test "${WINDOWS_UNZIP_SELF_TEST:-}" = 1 && test -n "${WINDOWS_UNZIP_SELF_TEST_PROBE_PATH:-}"; then
    probe_path="$WINDOWS_UNZIP_SELF_TEST_PROBE_PATH"
  fi
  (
    test_dir="$(mktemp -d)"
    trap 'rm -rf "$test_dir"' EXIT
    PATH="$probe_path:$PATH" probe_unzip "$test_dir"
  )
}

install_unzip() {
  local platform source dest windows_dest git_bin tmp_win before after file dlls
  platform="$(uname -s)"
  before="$(snapshot_tools)"
  source="${1:-/c/msys64/usr/bin}"
  git_bin=/usr/bin
  if test -n "${1:-}" && test "${WINDOWS_UNZIP_SELF_TEST:-}" != 1; then
    die '自己試験以外で MSYS2 の場所は指定できない'
    return 1
  fi
  if test "${WINDOWS_UNZIP_SELF_TEST:-}" = 1 && test -n "${WINDOWS_UNZIP_SELF_TEST_GIT_BIN:-}"; then
    git_bin="$WINDOWS_UNZIP_SELF_TEST_GIT_BIN"
  fi
  case "$platform" in MINGW*|MSYS*) ;; *) die "unzip と zipinfo が無く、Windows でもない: $platform"; return 1;; esac
  if ! "$source/pacman.exe" -S --noconfirm --needed unzip; then
    "$source/pacman.exe" -Sy --noconfirm --needed unzip
  fi
  dest="${RUNNER_TEMP:?RUNNER_TEMP が無い}/windows-unzip/usr/bin"
  command -v objdump >/dev/null 2>&1 || { die 'objdump が無く、unzip の DLL を調べられない'; return 1; }
  echo "objdump: $(command -v objdump)"
  dlls="$(objdump -p "$source/unzip.exe" "$source/zipinfo.exe" | awk '/DLL Name:/{print $3}' | sort -u)" || {
    die 'objdump で unzip の DLL を調べられない'
    return 1
  }
  echo 'unzip DLL imports:'
  printf '%s\n' "$dlls"
  tmp_win="$(cygpath -m /tmp)" || tmp_win=
  echo "Git Bash /tmp: $tmp_win"
  place_unzip "$source" "$source" "$dest" "$dlls" "$tmp_win" || return 1
  windows_dest="$(cygpath -w "$dest")"
  if probe_placed "$windows_dest"; then
    echo 'unzip runtime: MSYS2'
  else
    # design D2 の反転 (1): MSYS2 の実行時ライブラリは DLL の置き場所から根 / を決め、Git Bash と /tmp が別の場所になりうる
    echo "MSYS2 の実行時ライブラリでは probe が通らない。Git の実行時ライブラリ（$git_bin）で置き直す（CH40 design D2 の反転 (1)）" >&2
    place_unzip "$source" "$git_bin" "$dest" "$dlls" "$tmp_win" || return 1
    probe_placed "$windows_dest" || { die 'Git の実行時ライブラリでも probe が通らない（CH40 design D2: 人間へ返す）'; return 1; }
    echo "unzip runtime: Git ($git_bin)"
  fi
  echo 'unzip probe: ok'
  printf '%s\n' "$windows_dest" >> "${GITHUB_PATH:?GITHUB_PATH が無い}"
  after="$(PATH="$(cygpath -u "$windows_dest"):$PATH" snapshot_tools)"
  check_tools_unchanged "$before" "$after" || return 1
  "$source/pacman.exe" -Q unzip
  echo "unzip: $("$dest/unzip.exe" -v 2>&1 | awk -v n=1 'NR<=n' || true)"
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
        unzip -v 2>&1 | awk -v n=1 'NR<=n' || true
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
