#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
# 偽の pg_verifybackup（ST30 の試験）。隣の mode が verify-fail なら通さない。
dir=$(dirname "$0")
echo "pg_verifybackup $*" >> "$dir/calls"
if [ -n "${PGPASSWORD+set}" ]; then echo "pg_verifybackup" >> "$dir/pgpassword_leak"; fi
[ -f "$1/backup_manifest" ] || exit 1
[ "$(cat "$dir/mode" 2>/dev/null)" != verify-fail ]
