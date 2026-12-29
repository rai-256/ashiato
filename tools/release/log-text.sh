#!/usr/bin/env bash
# 外から来た文（検査の出力・gh と git の返事・リリースの説明文・配布物の名前）を、GitHub の run への命令として読ませない。
# runner は、行の先頭の空白を落としてから :: を、行の途中でも ##[ を命令の目印として読み、CR も行の区切りにする
# （actions/runner の src/Runner.Common/ActionCommand.cs）。字下げでは防げないので、目印そのものを崩す。
# 読み込んで使う（label.sh・number.sh・check-guards.sh）

# 標準入力の目印を崩して出す
log_text() { LC_ALL=C sed -u -e 's/\r/ /g' -e ':again' -e 's/::/: :/g' -e 'tagain' -e 's/##\[/## [/g'; }

# 命令 $@ の標準エラー（子の処理の分も含む）を log_text に通す。標準出力と終了コードはそのまま（pipefail の下で使う）
with_safe_stderr() { { "$@" 2>&1 1>&3 | log_text >&2; } 3>&1; }
