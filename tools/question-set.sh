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
# パスワードとログインの印を平文で外へ送らない（ashiato-ai の接続先の検査と同じ規則。design D15）。
# 形を丸ごと照らすので、`http://localhost:x@外` や `http://127.0.0.1.外` は通らない。スキームの無い値も curl が http で送るので断る。
# 空の配列は bash 4.3 以前の `set -u` で未束縛になるので、いつも要る -sS を入れておく。
curl_flags=(-sS)
if [[ $server =~ ^http://(127\.0\.0\.1|localhost|\[::1\])(:[0-9]+)?$ ]]; then
  # 環境変数のプロキシへ平文で渡さない
  curl_flags+=(--noproxy '*')
elif [[ $server != https://* ]]; then
  echo '接続先が暗号化されていません。http:// は 127.0.0.1・localhost・[::1] にだけ使えます。ほかは https:// で指定してください' >&2
  exit 2
fi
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
# ログインの印は curl の引数に載せず（プロセスの一覧から読める）、ヘッダの行としてこのファイルから渡す。
# `-b <ファイル>` は `名前=値` だけの行を読まず、印の無い要求になる。
cookie_file="$tmp_dir/cookie-header"
cleanup() {
  if [[ -s $cookie_file ]]; then
    # 印は終わりに取り消す。取り消せなくても表は出ているので、終了コードは変えずに知らせる
    curl "${curl_flags[@]}" -f -o /dev/null -X DELETE -H "@$cookie_file" "$server/session" ||
      echo 'ログアウトできませんでした（ログインの印は期限まで残ります）' >&2
  fi
  rm -rf "$tmp_dir"
}
trap cleanup EXIT

# jq はパスワードを標準入力から読み、curl には一時ファイルを `@` で渡す。
printf '%s\n' "$password" | jq -Rnc '{password: input}' >"$tmp_dir/login.json"
headers="$tmp_dir/headers"
status=$(curl "${curl_flags[@]}" -D "$headers" -o /dev/null -w '%{http_code}' \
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
printf 'cookie: %s\n' "$cookie" >"$cookie_file"

body="$tmp_dir/question-set.json"
curl "${curl_flags[@]}" -f -H "@$cookie_file" "$server/question-set" -o "$body"

printf '%s\n' '問いの収集状況（直近365日）'
jq -r '.questions[] |
  ([.kinds[] | select(.collected | not) | .kind] | unique | join(", ")) as $missing |
  ([.kinds[] | select(.approved.external_ai | not) | .kind] | unique | join(", ")) as $external_unapproved |
  ([.kinds[] | select(.approved.local_ai | not) | .kind] | unique | join(", ")) as $local_unapproved |
  "\(.id)  \(if .complete then "揃っている" else "不足: \($missing)" end)" +
  (if ($external_unapproved != "" or $local_unapproved != "") then
     "  承認なし: 外部 AI=\(if $external_unapproved == "" then "なし" else $external_unapproved end) ローカル AI=\(if $local_unapproved == "" then "なし" else $local_unapproved end)"
   else "" end)' "$body"
