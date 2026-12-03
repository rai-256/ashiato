#!/usr/bin/env bash
# 12.2: harness2 の差し込み口の鍵 seat_hide が入った後に、tsukau.json が adb と emulator を隠すよう名指すかを見る（design D34（仮））。
set -euo pipefail
cd "$(dirname "$0")/../.."
if ! grep -q seat_hide .harness2/scripts/tsukau.py 2>/dev/null; then
  echo "席の PATH の口（harness2）が無い"
  exit 127
fi
echo "== Scenario: harness2 の鍵が入った後は、差し込み口は席から adb と emulator を隠すよう名指す"
python3 - <<'PY'
import json, sys
d = json.load(open("tools/tsukau/tsukau.json"))
sys.exit(0 if d.get("seat_hide") == ["adb", "emulator"] else 1)
PY
python3 scripts/tsukau.py check >/dev/null
