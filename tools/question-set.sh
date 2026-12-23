#!/usr/bin/env bash
set -euo pipefail

# 成功条件 2 の問いごとの収集状況を、画面のログインで読む端末用の道具。
# パスワードは jq の標準入力にだけ渡し、引数・環境変数・curl の引数には載せない。

server=''
while (($#)); do
  case "$1" in
    --server)
      (($# >= 2)) || { echo '使い方: tools/question-set.sh [--server URL]' >&2; exit 2; }
      server=$2
      shift 2
      ;;
    *)
      echo "未知の引数: $1" >&2
      exit 2
      ;;
  esac
done

if [[ -z $server ]]; then
  if [[ -f .env ]]; then
    # shellcheck disable=SC1091
    . ./.env
  fi
  server=${BIND:-}
  [[ -n $server ]] || { echo '--server または .env の BIND が必要です' >&2; exit 2; }
  [[ $server == http://* || $server == https://* ]] || server="http://$server"
fi
server=${server%/}
# 環境変数からパスワードを読まず、もし親が持っていても子プロセスへ渡さない。
unset WEB_PASSWORD

password=''
if [[ -t 0 ]]; then
  read -r -s -p 'パスワード: ' password
  printf '\n' >&2
else
  IFS= read -r password || true
fi

tmp_dir=$(mktemp -d)
cookie_file="$tmp_dir/cookies"
cleanup() {
  if [[ -s $cookie_file ]]; then
    curl -sS -o /dev/null -X DELETE -b "$cookie_file" "$server/session" || true
  fi
  rm -rf "$tmp_dir"
}
trap cleanup EXIT

# jq はパスワードを標準入力から読み、curl には一時ファイルを `@` で渡す。
printf '%s\n' "$password" | jq -Rnc '{password: input}' >"$tmp_dir/login.json"
headers="$tmp_dir/headers"
status=$(curl -sS -D "$headers" -o /dev/null -w '%{http_code}' \
  -H 'content-type: application/json' -X POST "$server/session" \
  --data-binary "@$tmp_dir/login.json") || {
  echo "画面に接続できません: $server" >&2
  exit 1
}
[[ $status == 204 ]] || { echo "ログインできません（HTTP $status）" >&2; exit 1; }
cookie=''
while IFS= read -r header; do
  case "$header" in
    [Ss]et-[Cc]ookie:*)
      cookie=${header#*: }
      cookie=${cookie%%;*}
      break
      ;;
  esac
done <"$headers"
[[ -n $cookie ]] || { echo 'ログインの印がありません' >&2; exit 1; }
printf '%s\n' "$cookie" >"$cookie_file"

body="$tmp_dir/question-set.json"
curl -sS -f -b "$cookie_file" "$server/question-set" -o "$body"

printf '%s\n' '問いの収集状況（直近365日）'
jq -r '.questions[] |
  ([.kinds[] | select(.collected | not) | .kind] | unique | join(", ")) as $missing |
  ([.kinds[] | select(.approved.external_ai | not) | .kind] | unique | join(", ")) as $external_unapproved |
  ([.kinds[] | select(.approved.local_ai | not) | .kind] | unique | join(", ")) as $local_unapproved |
  "\(.id)  \(if .complete then "揃っている" else "不足: \($missing)" end)" +
  (if ($external_unapproved != "" or $local_unapproved != "") then
     "  承認なし: 外部 AI=\(if $external_unapproved == "" then "なし" else $external_unapproved end) ローカル AI=\(if $local_unapproved == "" then "なし" else $local_unapproved end)"
   else "" end)' "$body"
