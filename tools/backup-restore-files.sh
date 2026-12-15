#!/usr/bin/env bash
# バックアップの組の目録を読んで、原本の置き場と書庫の写しの置き場を、その組を取った時点の中身に組み直す
# （ST30。手順の全体は docs/backup-restore.md。DB は pg_combinebackup が組み直す）。
#
# 使い方:
#   tools/backup-restore-files.sh --chain <組のフォルダ>
#       完全からその組までの組の名前を、当てる順に 1 行ずつ出す（pg_combinebackup に渡す順）。
#   tools/backup-restore-files.sh [--dev] <組のフォルダ> <原本の出力> <書庫の写しの出力> <状態の置き場>
#       出力は無いか空のフォルダだけ。終わりに戻した印 <状態の置き場>/backups/restored
#       （--dev は restored-dev）を置く。
#
# 依る組（目録の depends_on）は同じ置き場の隣のフォルダから探し、欠けていれば何も作らずに止まる。
# 完全の組のファイルを置いてから、増分を順に「消えたファイルを消す → 増えたファイルを置く」で当て、
# 最後に出力が組の目録のファイルの一覧（場所・大きさ・SHA-256）と合うことを確かめる。
# 要るもの: bash と Python 3（別の名前なら環境変数 PYTHON）。
set -euo pipefail
umask 077
exec "${PYTHON:-python3}" -I -X utf8 - "$@" <<'PY'
import hashlib, json, os, sys
from pathlib import Path, PurePosixPath

USAGE = (
    "使い方: backup-restore-files.sh --chain <組のフォルダ>\n"
    "        backup-restore-files.sh [--dev] <組のフォルダ> <原本の出力> <書庫の写しの出力> <状態の置き場>"
)
# 目録の鍵と、組の中のフォルダ
TREES = (("media", "media"), ("archive_copy", "archive-copy"))


class Stop(Exception):
    pass


def read_manifest(folder):
    try:
        manifest = json.loads((folder / "manifest.json").read_bytes())
        manifest["depends_on"]
        for key, _ in TREES:
            tree = manifest[key]
            listed = [e["path"] for e in tree["files"] + tree["added"]] + tree["removed"]
            for path in listed:
                parts = path.split("/")
                if any(p in ("", ".", "..") or os.sep in p or os.path.splitdrive(p)[0] for p in parts):
                    raise Stop(f"組 {folder.name} の目録に、置き場の外を指しうる場所がある")
    except FileNotFoundError:
        raise Stop(f"組 {folder.name} が置き場に無い（目録 manifest.json が無い）: {folder.parent}")
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        raise Stop(f"組 {folder.name} の目録を読めない: {folder}")
    return manifest


def chain_of(target):
    """完全から target までの (フォルダ, 目録)。"""
    chain, seen, folder = [], set(), target
    while True:
        if folder.name.endswith(".part"):
            raise Stop(f"組 {folder.name} は書きかけで、取れた組ではない")
        manifest = read_manifest(folder)
        chain.append((folder, manifest))
        seen.add(folder.name)
        parent = manifest["depends_on"]
        if parent is None:
            return chain[::-1]
        if not isinstance(parent, str) or PurePosixPath(parent).name != parent or parent == ".." or parent in seen:
            raise Stop(f"組 {folder.name} の目録の依る組がおかしい")
        folder = target.parent / parent


def digest(source, sink=None):
    hasher, size = hashlib.sha256(), 0
    while chunk := source.read(1 << 16):
        hasher.update(chunk)
        size += len(chunk)
        if sink:
            sink.write(chunk)
    return size, hasher.hexdigest()


def place(folder, subdir, entry, output):
    """組の中の 1 つのファイルを出力へ写し、目録の大きさと SHA-256 に合うことを確かめる。"""
    source = folder / subdir / entry["path"]
    target = output / entry["path"]
    if not source.is_file():
        raise Stop(f"組 {folder.name} に、目録にあるファイルが無い（{subdir} の下）")
    target.parent.mkdir(parents=True, exist_ok=True)
    with source.open("rb") as src, target.open("wb") as dst:
        written = digest(src, dst)
    if written != (entry["size"], entry["sha256"]):
        raise Stop(f"組 {folder.name} のファイルが目録と合わない（{subdir} の下）")


def remove(output, path):
    """消えたファイルを消し、空になったフォルダも消す（同じ場所に後でファイルが置かれうる）。"""
    target = output / path
    target.unlink(missing_ok=True)
    for folder in target.parents:
        if folder == output:
            break
        try:
            folder.rmdir()
        except OSError:
            break


def restore(chain, outputs):
    for key, subdir in TREES:
        output = outputs[key]
        output.mkdir(parents=True, exist_ok=True)
        for index, (folder, manifest) in enumerate(chain):
            tree = manifest[key]
            if index:
                for path in tree["removed"]:
                    remove(output, path)
            for entry in tree["added" if index else "files"]:
                place(folder, subdir, entry, output)
        # 出力は目録の一覧とちょうど同じ（足りない・余る・中身違いのどれも通さない）
        wanted = {e["path"]: (e["size"], e["sha256"]) for e in chain[-1][1][key]["files"]}
        found = {}
        for file in output.rglob("*"):
            if file.is_file():
                with file.open("rb") as src:
                    found[file.relative_to(output).as_posix()] = digest(src)
        if found != wanted:
            raise Stop(f"組み直した {subdir} が、組の目録の一覧と合わない")
        print(f"{subdir}: {len(found)} 件を組み直した")


def main(args):
    if len(args) == 2 and args[0] == "--chain":
        for folder, _ in chain_of(Path(os.path.abspath(args[1]))):
            print(folder.name)
        return
    mark = "restored"
    if args[:1] == ["--dev"]:
        mark, args = "restored-dev", args[1:]
    if len(args) != 4 or any(a.startswith("--") for a in args):
        raise Stop(USAGE)
    target, media, copies, state = (Path(os.path.abspath(a)) for a in args)
    chain = chain_of(target)
    if not state.is_dir():
        raise Stop(f"状態の置き場が無い: {state}")
    real = [Path(os.path.realpath(p)) for p in (media, copies)]
    if real[0].is_relative_to(real[1]) or real[1].is_relative_to(real[0]):
        raise Stop("原本の出力と書庫の写しの出力は、重ならない別のフォルダにする")
    for output in (media, copies):
        if output.exists() and (not output.is_dir() or any(output.iterdir())):
            raise Stop(f"出力は無いか空のフォルダにする（前のファイルが混ざる）: {output}")
    restore(chain, {"media": media, "archive_copy": copies})
    (state / "backups").mkdir(exist_ok=True)
    (state / "backups" / mark).touch()
    print(f"戻した印を置いた: {state / 'backups' / mark}")


try:
    main(sys.argv[1:])
except Stop as stop:
    sys.exit(str(stop))
except OSError as error:
    sys.exit(f"ファイルを扱えない: {error.strerror}: {error.filename}")
PY
