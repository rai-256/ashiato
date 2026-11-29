#!/usr/bin/env bash
# ST30 の申し送り（docs/handoff/ST32.md・ST31.md の、見出しに change 名を含む節）が、
# それぞれの Story の brief に逐語で載ることを確かめる（ST30 tasks 7.1 の検証）。
set -euo pipefail
cd "$(dirname "$0")/.."
for sid in ST32 ST31; do
  tools/check-handoff-reaches-brief.sh "$sid" st30-daily-weekly-backup
done
