#!/usr/bin/env bash
# CH44 tasks 4.2: 触ったファイルが Global Constraints の「触ってよいのは」の中だけであることを確かめる。
# docs/handoff/CH43.md は CH44 review R3・R4 の申し送り（settle の規則が求める置き場）なので許す（CH44 review R8）
set -uo pipefail
# repo の根から比べる（git diff -- . と ls-files -o は今いるフォルダに絞られる。CH44 review R13）
cd "$(git rev-parse --show-toplevel)" || exit 1
base=$(git merge-base origin/main HEAD) || exit 1
files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1
if printf '%s\n' "$files" | grep -vE '^(crates/installer/src/(commands|main|lib)\.rs|tools/release/update-(apply|check)-install\.sh|docs/install\.md|docs/changes/CH44\.md|docs/handoff/CH43\.md|openspec/changes/ch44-updater-no-state-read/|docs/briefs/CH44|\.superpowers/|$)'; then
  echo '範囲の外に触れた'
  exit 1
fi
echo 'OK: 触ったファイルは範囲の中'
