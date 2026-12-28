#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
"""CI の android-instrumented を分けた後も、携帯の計測テストが 1 本も減っていないことを確かめる。

    android-tests-ran.py keep <名前>       直前の connectedDebugAndroidTest の結果の XML を $RUNNER_TEMP/android-tests/<名前>/ へ移す
    android-tests-ran.py check <置き場>    全部の組の結果を集めた置き場を見る。走るはずの一覧と、走って通った一覧が違えば rc=1
    android-tests-ran.py --self-test

走るはずの一覧は手で書かない。端末の runner に `-e log true`（走らせずに名前だけ出す）で数えさせた all.txt から取る。
どの組にも入らない試験が足されれば、一覧にはあって結果に無いので落ちる。飛ばした試験（skipped）も、走っていないと数える。
"""
import os
import pathlib
import re
import shutil
import sys
import tempfile
import xml.etree.ElementTree as ET

PKG = "dev.ashiato.collector."
# 分ける前から、この job では走らない物。前の物は手で走らせる採寸（tools/usage-volume.sh）、後の物は夜間（tools/runtime-tests/volume-android.sh）。
# 1 本ずつ書く（クラスで書くと、同じクラスに足した試験が黙って抜ける）
ELSEWHERE = {
    PKG + "UsageVolumeInstrumentedTest#writeOneHourOfBufferedUsageEvents",
    PKG + "Ch46VolumeInstrumentedTest#ninetyOneDayOldBacklogOfConfiguredVolumeIsDeliveredWithoutDrops",
}
# 入れ直しの予行（tools/android-st64-reinstall.sh）は計測テストでないので、最後まで進んだ印で見る
REINSTALL = [
    "== Scenario: 鍵の違う版は、上書きでは入らない",
    "== Scenario: 携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける",
    "== 入れ直した後: ",
]
# 予行の前に溜まっているアプリの利用が、送りの 1 束（200 件）を越えること。少ないと、読み直しが束をまたぐ場面にならない
USAGE_FLOOR = 200


def instrument(text: str) -> tuple[set[str], set[str]]:
    """am instrument -r の出力から（出てきた名前, 通った名前）。"""
    seen, passed, cls, test = set(), set(), "", ""
    for line in text.splitlines():
        if m := re.match(r"INSTRUMENTATION_STATUS: (class|test)=(.*)", line):
            cls, test = (m[2].strip(), test) if m[1] == "class" else (cls, m[2].strip())
        elif m := re.match(r"INSTRUMENTATION_STATUS_CODE: (-?\d+)", line):
            if cls and test:
                seen.add(f"{cls}#{test}")
                if m[1] == "0":
                    passed.add(f"{cls}#{test}")
            cls = test = ""
    return seen, passed


def check(root: pathlib.Path) -> list[str]:
    bad: list[str] = []
    passed: set[str] = set()
    times: list[tuple[float, str]] = []

    def text(name: str) -> str:
        return "\n".join(p.read_text(encoding="utf-8", errors="replace") for p in sorted(root.rglob(name)))

    for xml in sorted(root.rglob("TEST-*.xml")):
        for case in ET.parse(xml).iter("testcase"):
            name = f"{case.get('classname')}#{case.get('name')}"
            times.append((float(case.get("time") or 0), name))
            if any(case.find(k) is not None for k in ("failure", "error", "skipped")):
                bad.append(f"落ちたか飛ばされた: {name}")
            else:
                passed.add(name)
    passed |= instrument(text("st56-*.txt"))[1]
    passed |= {f"{PKG}St58PackageReplacedInstrumentedTest#{n}" for n in re.findall(r"^OK \(1 test\) (\w+)$", text("st58.txt"), re.M)}

    listing = text("all.txt")
    want = instrument(listing)[0] - ELSEWHERE
    if want and "INSTRUMENTATION_CODE: -1" in listing:
        bad += [f"走っていない: {n}" for n in sorted(want - passed)]
        bad += [f"一覧に無い: {n}" for n in sorted(passed - want)]
    else:  # 差は出さない（通った試験が全部「一覧に無い」と並び、本当の原因が埋もれる）
        bad.append("走るはずの一覧（all.txt）が無いか、空か、途中で切れている（rest の組が最後まで進んでいない）")
    reinstall = text("st64.txt")
    bad += [f"入れ直しの予行の印が無い: {m}" for m in REINSTALL if m not in reinstall]
    usage = re.search(r"^== 入れ直す前: .*アプリ利用=(\d+)", reinstall, re.M)
    if not usage or int(usage[1]) <= USAGE_FLOOR:
        bad.append(f"入れ直しの予行の前のアプリの利用が {usage[1] if usage else '?'} 件しか無い（{USAGE_FLOOR} 件を越えること）")
    print("\n".join(line for line in reinstall.splitlines() if line.startswith("== 入れ直")) + "\n")

    print(f"走るはずの試験 {len(want)} 本、走って通った試験 {len(passed)} 本\n\n| 分 | 試験 |\n|---:|---|")
    for sec, name in sorted(times, reverse=True)[:10]:
        print(f"| {sec / 60:.1f} | {name.removeprefix(PKG)} |")
    return bad


def keep(name: str) -> int:
    found = list(pathlib.Path(__file__).resolve().parent.parent.glob(
        "collector-android/app/build/outputs/androidTest-results/**/TEST-*.xml"))
    if not found:
        print("計測テストの結果の XML が無い", file=sys.stderr)
        return 1
    dest = pathlib.Path(os.environ["RUNNER_TEMP"], "android-tests", name)
    dest.mkdir(parents=True)
    for i, p in enumerate(found):  # 移す（次の段が結果を残さなかったときに、前の段の物を数えない）
        shutil.move(p, dest / f"TEST-{i}.xml")
    return 0


def self_test() -> int:
    def status(name: str, code: int) -> str:
        c, t = name.split("#")
        return f"INSTRUMENTATION_STATUS: class={PKG}{c}\nINSTRUMENTATION_STATUS: test={t}\nINSTRUMENTATION_STATUS_CODE: {code}\n"

    listed = ["RetentionInstrumentedTest#a", "HttpTest#b", "HttpTest#c", "St56BackupTest#v",
              "St58PackageReplacedInstrumentedTest#r", "UsageVolumeInstrumentedTest#writeOneHourOfBufferedUsageEvents"]
    http = "rest/1/TEST-0.xml"
    case = '<testcase classname="{}" name="{}" time="60">{}</testcase>'

    def xml(*cases: tuple[str, str, str]) -> str:
        return "<testsuite>" + "".join(case.format(PKG + c, n, body) for c, n, body in cases) + "</testsuite>"

    good = {
        "rest/all.txt": "".join(status(n, 1) + status(n, 0) for n in listed) + "INSTRUMENTATION_CODE: -1\n",
        http: xml(("HttpTest", "b", ""), ("HttpTest", "c", "")),
        "rest/st56-verify.txt": status("St56BackupTest#v", 1) + status("St56BackupTest#v", 0),
        "rest/st58.txt": "OK (1 test) r\n",
        "retention/1/TEST-0.xml": xml(("RetentionInstrumentedTest", "a", "")),
        "reinstall/st64.txt": "\n".join(["== 入れ直す前: 写真類=2 アプリ利用=1400", *REINSTALL]),
    }
    new = status("NewTest#n", 1) + status("NewTest#n", 0)
    # 名前 → （変える物, 出るはずの言葉）。None は消す
    broken = {
        "後から足した試験がどの組にも入らない": ({"rest/all.txt": new + good["rest/all.txt"]}, "走っていない: " + PKG + "NewTest#n"),
        "組が丸ごと無い": ({"retention/1/TEST-0.xml": None}, "走っていない: " + PKG + "RetentionInstrumentedTest#a"),
        "1 本だけ外れる": ({http: xml(("HttpTest", "b", ""))}, "走っていない: " + PKG + "HttpTest#c"),
        "落ちる": ({http: xml(("HttpTest", "b", ""), ("HttpTest", "c", "<failure/>"))}, "落ちたか飛ばされた: " + PKG + "HttpTest#c"),
        "飛ばされる": ({http: xml(("HttpTest", "b", ""), ("HttpTest", "c", "<skipped/>"))}, "落ちたか飛ばされた: " + PKG + "HttpTest#c"),
        "am instrument の試験が落ちる": ({"rest/st56-verify.txt": status("St56BackupTest#v", 1) + status("St56BackupTest#v", -2)}, "走っていない: " + PKG + "St56BackupTest#v"),
        "入れ替えの試験が抜ける": ({"rest/st58.txt": None}, "走っていない: " + PKG + "St58PackageReplacedInstrumentedTest#r"),
        "一覧が無い": ({"rest/all.txt": None}, "all.txt"),
        "一覧が途中で切れる": ({"rest/all.txt": good["rest/all.txt"].replace("INSTRUMENTATION_CODE: -1\n", "")}, "all.txt"),
        "一覧が空": ({"rest/all.txt": "INSTRUMENTATION_CODE: -1\n"}, "all.txt"),
        "この job で走らないクラスに試験が足される": ({"rest/all.txt": new.replace("NewTest", "UsageVolumeInstrumentedTest") + good["rest/all.txt"]}, "走っていない: " + PKG + "UsageVolumeInstrumentedTest#n"),
        "予行のアプリの利用が足りない": ({"reinstall/st64.txt": good["reinstall/st64.txt"].replace("1400", "200")}, "アプリの利用が 200 件"),
        "一覧に無い試験が走る": ({http: xml(("HttpTest", "b", ""), ("HttpTest", "c", ""), ("HttpTest", "d", ""))}, "一覧に無い: " + PKG + "HttpTest#d"),
        "予行が走らない": ({"reinstall/st64.txt": None}, "入れ直しの予行の印が無い"),
        "予行が途中で終わる": ({"reinstall/st64.txt": REINSTALL[0]}, "入れ直しの予行の印が無い"),
        "結果が 1 つも無い": ({k: None for k in good}, "all.txt"),
    }
    rc = 0
    for name, (change, word) in {"正しい結果": ({}, ""), **broken}.items():
        with tempfile.TemporaryDirectory() as tmp:
            for path, body in {**good, **change}.items():
                if body is not None:
                    p = pathlib.Path(tmp, path)
                    p.parent.mkdir(parents=True, exist_ok=True)
                    p.write_text(body, encoding="utf-8")
            stdout, sys.stdout = sys.stdout, open(os.devnull, "w", encoding="utf-8")
            try:
                bad = check(pathlib.Path(tmp))
            finally:
                sys.stdout.close()
                sys.stdout = stdout
        ok = any(word in b for b in bad) if word else not bad
        print(f"{'ok' if ok else 'NG'}: {name}")
        rc |= not ok
    return rc


def main(argv: list[str]) -> int:
    match argv:
        case ["--self-test"]:
            return self_test()
        case ["keep", name]:
            return keep(name)
        case ["check", root]:
            bad = check(pathlib.Path(root))
            for b in bad:
                print(f"::error::{b}", file=sys.stderr)
            return int(bool(bad))
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
