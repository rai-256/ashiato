#!/usr/bin/env bash
# 前の名前。中身は tools/check-ci-ai-satellite.py に移した（ST27 review/code.md R25・R37）。
exec "$(dirname "$0")/check-ci-ai-satellite.py"
