#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
"""本番（この PC の Windows に入っているサーバ）の様子を、決まった集計だけで出す。

    python3 tools/prod-status.py              # 本番を読む
    python3 tools/prod-status.py --dev        # この作業フォルダの DB に同じ集計を当てる（集計を直した時の確かめ）
    python3 tools/prod-status.py --self-test

出すのは、件数・日時・ソース名・結果とエラーの種別・版・サービスの状態・空きだけ（本人が 2026-12-27 に、毎回聞かずに
読んでよいと決めた範囲）。それ以外を読む時・この範囲を広げる時は、本人に聞く。

DB は、読むだけの役割 `ashiato_status` で読む（issue #620）。この役割が読めるのは schema `status` の集計の view だけで、記録の表は
DB が断る。サーバの設定（`settings`）は読まない。役割がまだ無い版では DB の集計を飛ばし、ほかの接続には替えない。
サービス・空き・ログの種別は DB の外なので、守りはこの台本の中身（形の検査）だけ。問い合わせを引数で受け取る口は作らない。
"""
import collections
import contextlib
import datetime as dt
import io
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.parse

STATE = pathlib.Path("/mnt/c/ProgramData/ashiato")
PSQL = "/mnt/c/Program Files/ashiato/pgsql/bin/psql.exe"
POWERSHELL = "/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe"
READER = STATE / "status-reader/reader.json"   # インストーラが書く。本人が普段の権限で読める
ROLE = "ashiato_status"
USED = pathlib.Path.home() / ".local/state/ashiato/prod-status.log"
LOG_DAYS = 7

# 出してよい値の形。結果や状態は決まった値だけ。欄に違う物（文・場所・ファイル名など）が入っていたら出さない。
# ソース名は衛星が自由に付けるので、点と下線と大文字を断るところまで（英小文字とハイフンだけの語は止められない）。
# ログの種別は一覧が長く変わりやすいので形だけで見る（英小文字と下線だけの語は止められない）
SHAPES = {
    "ソース": re.compile(r"[a-z][a-z0-9]*(-+[a-z0-9]+){0,9}"),
    "種別": re.compile(r"(stays?\.)?[a-z][a-z0-9]*(_[a-z0-9]+){0,7}"),
    "途切れ": re.compile(r"opened|closed|delivered"),
    "書庫の結果": re.compile(r"read|already_read|unreadable|pending_shape|store_failed"),
    "更新の結果": re.compile(r"attempted|applied|nothing_to_apply|failed|backup_failed|rolled_back"),
    "サービス": re.compile(r"ashiato-(server|db|updater)(-dev)?"),
    "状態": re.compile(r"running|stopped|paused|(start|stop|pause|continue)pending"),
    "版": re.compile(r"\d{1,3}\.\d{1,3}\.\d{1,3}(-(dev|beta)\.\d{1,8}(\.\d{1,4})?)?(\+[0-9a-f]{40})?"),
    "読み方の版": re.compile(r"\d{1,3}"),
    "数": re.compile(r"-?\d{1,15}"),
    "時": re.compile(r"\d{4}-\d\d-\d\d( \d\d:\d\d)?"),
}
HIDDEN = "（形が違うので出さない）"


# 見出し・欄（名前と形）・問い合わせ。view の中身は migrations/202612271200_status_views.sql
QUERIES: list[tuple[str, list[tuple[str, str]], str]] = [
    ("ソースごとの、最後に届いた時刻と、この 7 日の件数", [("ソース", "ソース"), ("最後", "時"), ("件数", "数")],
     "SELECT source, last_at, events_7d FROM status.source_arrival ORDER BY 1"),
    ("ソースごとの、最後の生存信号（30 日）", [("ソース", "ソース"), ("最後", "時"), ("取れない状態の信号", "数")],
     "SELECT source, last_at, not_capturable FROM status.heartbeat ORDER BY 1"),
    ("途切れの知らせ（30 日）", [("ソース", "ソース"), ("種別", "途切れ"), ("件数", "数"), ("最後", "時")],
     "SELECT source, kind, notices, last_at FROM status.outage ORDER BY 1, 2"),
    ("書庫の台帳", [("版", "読み方の版"), ("結果", "書庫の結果"), ("件数", "数"), ("最後", "時")],
     "SELECT parser_version, outcome, archives, last_at FROM status.archive ORDER BY 1, 2"),
    ("形の確認を待つファイル", [("件数", "数"), ("書庫の数", "数")], "SELECT files, archives FROM status.archive_pending"),
    ("書庫の見回り", [("最後", "時"), ("回数", "数"), ("成功", "数")], "SELECT last_at, attempts, successes FROM status.archive_scan"),
    ("版の履歴（新しい 5 つ）", [("時", "時"), ("版", "版"), ("結果", "更新の結果")],
     "SELECT at, to_version, outcome FROM status.version_history ORDER BY seq DESC LIMIT 5"),
    ("DB の大きさ（MiB）", [("大きさ", "数")], "SELECT mib FROM status.db_size"),
]
OPTIONS = "-c default_transaction_read_only=on -c statement_timeout=5000 -c lock_timeout=1000 -c idle_in_transaction_session_timeout=10000"
ARGS = ["-X", "-A", "-t", "-q", "-F", "\t", "-v", "ON_ERROR_STOP=1"]


def shown(value: str, shape: str) -> str:
    if value == "":
        return "—"
    return value if SHAPES[shape].fullmatch(value) else HIDDEN


def table(columns: list[tuple[str, str]], out: str) -> list[str]:
    rows = []
    for line in out.replace("\r", "").splitlines():
        cells = line.split("\t")
        ok = len(cells) == len(columns)
        rows.append("  " + (" / ".join(f"{n} {shown(c, s)}" for (n, s), c in zip(columns, cells)) if ok else HIDDEN))
    return rows or ["  なし"]


def reader_url(path: pathlib.Path) -> urllib.parse.SplitResult:
    url = urllib.parse.urlsplit(json.loads(path.read_text(encoding="utf-8-sig"))["DATABASE_STATUS_URL"])
    if url.hostname != "127.0.0.1" or url.username != ROLE:
        sys.exit("接続先がこの PC の、読むだけの役割でないので読まない")
    return url


def role_ready(path: pathlib.Path) -> bool:
    """読むだけの役割がまだ無い版か。無いのと読めないのは分ける（読めない時は、集計の側で「取れなかった」になる）。"""
    try:
        path.stat()
    except FileNotFoundError:
        return False
    except OSError:
        pass
    return True


def prod_psql(sql: str) -> subprocess.CompletedProcess:
    url = reader_url(READER)
    # 合言葉は引数に出さない（ほかのプログラムから見える）。WSLENV に名前を挙げた変数だけが Windows へ渡る
    env = os.environ | {"PGPASSWORD": urllib.parse.unquote(url.password or ""), "PGOPTIONS": OPTIONS, "PGAPPNAME": "ashiato-prod-status",
                        "PGCONNECT_TIMEOUT": "5", "PGCLIENTENCODING": "UTF8", "WSLENV": "PGPASSWORD:PGOPTIONS:PGAPPNAME:PGCONNECT_TIMEOUT:PGCLIENTENCODING"}
    return subprocess.run([PSQL, *ARGS, "-h", url.hostname, "-p", str(url.port), "-U", url.username or "", "-d", url.path.strip("/"), "-c", sql],
                          env=env, cwd="/mnt/c", stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20)


def dev_psql(sql: str) -> subprocess.CompletedProcess:
    db = os.environ.get("PROD_STATUS_DEV_DB", "ashiato")
    return subprocess.run(["docker", "compose", "exec", "-T", "-e", f"PGOPTIONS={OPTIONS}", "db", "psql", *ARGS, "-U", "ashiato", "-d", db, "-c", sql],
                          cwd=pathlib.Path(__file__).parent.parent, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=30)


LOG_LINE = re.compile(r"^(\d{4}-\d\d-\d\d)T\S+\s+(WARN|ERROR)\s")
LOG_KIND = re.compile(r'^[^"]*?\bkind="?([^"\s]+)')   # 引用符の中（エラーの文など）の kind= は拾わない


# サーバが起動を断った時などの、日時も段階も無い 1 行（crates/server/src/service.rs の log_server_line）
BARE_LINE = re.compile(r"(?:kind=(\S+)(?: reason=\S*)?|(settings_[a-z]+))\s*")
NOT_REFUSED = {"media_dir_create"}    # 同じ書き方だが、起動は続ける


def log_counts(lines) -> list[str]:
    """警告とエラーを、種別ごとに数える。文と値は出さない。lines は（ログのファイル名の日, 行）。日は、日時の無い行に当てる。"""
    count, last = collections.Counter(), {}
    for day, line in lines:
        m = LOG_LINE.match(line)
        bare = None if m else BARE_LINE.fullmatch(line)
        if bare:
            name = shown(bare[1] or bare[2], "種別")
            key = ("WARN" if name in NOT_REFUSED else "起動拒否", name)
            count[key] += 1
            last[key] = max(last.get(key, ""), day)
        if m:
            kind = LOG_KIND.search(line)
            name = shown(kind[1], "種別") if kind else "遅い問い合わせ" if ": slow statement:" in line else "種別なし"
            key = (m[2], name)
            count[key] += 1
            last[key] = max(last.get(key, ""), m[1])
    return [f"  {level} {kind} / 件数 {n} / 最後（UTC） {last[level, kind]}" for (level, kind), n in count.most_common()] or ["  なし"]


def recent_log(folder: pathlib.Path) -> list[str] | None:
    since = f"server-{dt.datetime.now(dt.timezone.utc).date() - dt.timedelta(days=LOG_DAYS - 1)}.log"
    paths = [p for p in sorted(folder.glob("server-*.log")) if p.name >= since]
    if not paths:
        return None     # 1 つも無いのは「警告なし」ではない
    lines: list[tuple[str, str]] = []
    for path in paths:
        with path.open(encoding="utf-8", errors="replace") as f:
            lines += [(path.name[7:17], line) for line in f if LOG_LINE.match(line) or BARE_LINE.fullmatch(line)]
    return log_counts(lines)


def services(powershell: str = POWERSHELL) -> list[str] | None:
    out = subprocess.run([powershell, "-NoProfile", "-NonInteractive", "-Command",
                          "Get-Service ashiato-* | ForEach-Object { $_.Name + [char]9 + $_.Status.ToString().ToLower() }"],
                         cwd="/mnt/c", stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=30)
    return table([("サービス", "サービス"), ("状態", "状態")], out.stdout) if out.returncode == 0 and out.stdout.strip() else None


def section(title: str, read) -> bool:
    """1 つの見出しを出す。読めなければ「なし」と区別して出し、False を返す。エラーの文は値が混ざることがあるので出さない。"""
    try:
        rows = read()
    except (OSError, subprocess.SubprocessError, ValueError, KeyError):
        rows = None
    print(f"== {title}", *(rows if rows is not None else ["  取れなかった"]), sep="\n")
    return rows is not None


def query(psql, columns: list[tuple[str, str]], sql: str) -> list[str] | None:
    done = psql(sql)
    return table(columns, done.stdout) if done.returncode == 0 else None


def report(psql, prod: bool) -> int:
    if prod:        # 途中で落ちても残るように、読む前に書く
        USED.parent.mkdir(parents=True, exist_ok=True)
        with USED.open("a") as f:
            f.write(f"{dt.datetime.now().isoformat(timespec='seconds')} 本番を読む（問い合わせ {len(QUERIES)}）\n")
    good = []
    if prod:
        good.append(section("サービス", services))
        good.append(section("空き（GiB）", lambda: [f"  {n} {shutil.disk_usage(p).free >> 30}" for n, p in (("C:", "/mnt/c"), ("D:", "/mnt/d")) if os.path.isdir(p)]))
    if prod and not role_ready(READER):
        print("== DB の集計", "  読むだけの役割がまだ無い（この役割を作る版より前のサーバか、入れ直しが途中）。新しい版に更新すると出る", sep="\n")
        good.append(False)
    else:
        db = [section(title, lambda: query(psql, columns, sql)) for title, columns, sql in QUERIES]
        if prod and not any(db):
            print("  DB の集計が 1 つも取れない。更新が落ちて前の版に戻った後なら、次に更新が通るまで出ない（前の版のインストーラは走らせない）。ほかの時の直し方は docs/running.md「本番の様子を見る」")
        good += db
    if prod:
        good.append(section(f"サーバのログの起動拒否・警告・エラー（{LOG_DAYS} 日）", lambda: recent_log(STATE / "logs/server")))
    return int(not all(good))


def self_test() -> None:
    assert shown("c01-location", "ソース") == "c01-location" and shown("", "時") == "—"
    for value in ("自宅の近く", "/home/x/a.zip", "taro@example.com", "https://example.com/a", "35.68,139.76", "Takeout 1.zip",
                  "img-0001.jpg", "taro-yamada.zip", "35.6812-139.7671", "taro.yamada"):
        assert all(shown(value, shape) == HIDDEN for shape in SHAPES), value
    assert shown("yamada", "書庫の結果") == shown("yamada", "状態") == shown("taro-yamada", "種別") == HIDDEN
    assert shown("rolled_back", "更新の結果") == "rolled_back" and shown("stay.rebuild_slow", "種別") != HIDDEN
    assert shown("0.7.0+" + "0a" * 20, "版") != HIDDEN and shown("0.7.0+0a", "版") == shown("0.7.0-yamada", "版") == HIDDEN
    assert shown("2026-12-27 10:00", "時") != HIDDEN and shown("0.13.5", "版") != HIDDEN and shown("0.13.6-dev.20261227.1", "版") != HIDDEN
    assert shown("35.681236", "数") == HIDDEN
    assert table([("a", "ソース"), ("b", "数")], "x-y\t3\r\n") == ["  a x-y / b 3"]
    assert table([("a", "ソース")], "x\ty\n") == [f"  {HIDDEN}"]        # 値の中の区切りで欄がずれた行は、丸ごと出さない
    lines = ['2026-12-27T01:00:00Z  WARN ashiato_server: 読めない kind="archive_scan" error=秘密の値',
             '2026-12-26T01:00:00Z  WARN ashiato_server: 読めない kind="archive_scan"',
             '2026-12-27T01:00:00Z  WARN sqlx::query: slow statement: x db.statement="秘密の値"',
             "2026-12-27T01:00:00Z ERROR ashiato_server: 秘密の値", "2026-12-27T01:00:00Z  INFO x: kind=ok", "続きの行 秘密の値"]
    out = "\n".join(log_counts(("2026-12-27", line) for line in lines))
    assert "WARN archive_scan / 件数 2 / 最後（UTC） 2026-12-27" in out and "ERROR 種別なし / 件数 1" in out and "WARN 遅い問い合わせ / 件数 1" in out
    assert "秘密" not in out and "INFO" not in out
    assert log_counts([("2026-12-27", '2026-12-27T01:00:00Z  WARN x: 読めない error="bad kind=yamada-taro"')])[0].startswith("  WARN 種別なし")
    # 起動を断った行（日時も段階も無い）を「なし」にしない。日はファイル名から取る
    with tempfile.TemporaryDirectory() as folder:
        today = dt.datetime.now(dt.timezone.utc).date()
        (pathlib.Path(folder) / f"server-{today}.log").write_text(
            "kind=database_unavailable\nkind=database_unavailable\nsettings_missing\nkind=media_dir_create reason=PermissionDenied\n"
            "kind=taro.yamada\nkind=x 秘密の値\n続きの行 kind=y\n", encoding="utf-8")
        assert sorted(recent_log(pathlib.Path(folder)) or []) == sorted([
            f"  起動拒否 database_unavailable / 件数 2 / 最後（UTC） {today}", f"  起動拒否 settings_missing / 件数 1 / 最後（UTC） {today}",
            f"  WARN media_dir_create / 件数 1 / 最後（UTC） {today}", f"  起動拒否 {HIDDEN} / 件数 1 / 最後（UTC） {today}"])
    # 読めない時を「なし」と出さない
    assert services("/bin/false") is None and recent_log(pathlib.Path("/nonexistent")) is None
    with contextlib.redirect_stdout(io.StringIO()) as shown_text:
        assert not section("x", lambda: services("/nonexistent"))
        assert not section("x", lambda: query(lambda _: subprocess.run(["false"], capture_output=True, text=True), [("a", "数")], "SELECT 1"))
    assert shown_text.getvalue().count("取れなかった") == 2 and "nonexistent" not in shown_text.getvalue()
    with tempfile.TemporaryDirectory() as folder:
        reader = pathlib.Path(folder) / "reader.json"
        assert not role_ready(reader)
        for user, host, ok in ((ROLE, "127.0.0.1", True), ("ashiato_app", "127.0.0.1", False), (ROLE, "192.0.2.1", False)):
            reader.write_text(json.dumps({"DATABASE_STATUS_URL": f"postgres://{user}:x@{host}:1/ashiato"}))
            assert role_ready(reader)
            try:
                assert reader_url(reader).username == ROLE and ok
            except SystemExit:
                assert not ok, (user, host)
    for title, columns, sql in QUERIES:
        assert sql.startswith("SELECT ") and ";" not in sql, title
        assert re.findall(r"\bFROM (\S+)", sql) == re.findall(r"\bFROM (status\.\w+)", sql) and sql.count("FROM") == 1, title
        assert all(shape in SHAPES for _, shape in columns), title
    print("ok: prod-status の自己試験")


if __name__ == "__main__":
    mode = sys.argv[1:]
    if mode == ["--self-test"]:
        self_test()
    elif mode in ([], ["--dev"]):
        sys.exit(report(dev_psql if mode else prod_psql, not mode))
    else:
        sys.exit(__doc__)
