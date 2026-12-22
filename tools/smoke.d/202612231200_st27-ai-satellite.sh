#!/usr/bin/env bash
set -euo pipefail

# Task 9 の本物の縦串。`tools/smoke.sh` の共有本体には追記しない。
AI_CONFIG_DIR=$(mktemp -d)
AI_STATE_DIR=$(mktemp -d)
AI_INPUT=$(mktemp)
AI_OUTPUT=$(mktemp)
AI_ERROR=$(mktemp)
cleanup_st27_ai() {
  rm -rf "$AI_CONFIG_DIR" "$AI_STATE_DIR" "$AI_INPUT" "$AI_OUTPUT" "$AI_ERROR"
}
trap cleanup_st27_ai RETURN

echo '== ST27. question-set を画面ログインで表にする'
# Scenario: 揃っているかを表にして出す
question_set_output=$(printf '%s\n' "$WEB_PASSWORD" | tools/question-set.sh --server "http://$BIND")
printf '%s\n' "$question_set_output"
printf '%s\n' "$question_set_output" | grep -F 'QS-1  揃っている' >/dev/null
printf '%s\n' "$question_set_output" | grep -F 'QS-4  ' >/dev/null
if printf '%s\n' "$question_set_output" | grep -F -- "$WEB_PASSWORD" >/dev/null; then
  echo 'question-set の出力に画面のパスワードがある' >&2
  exit 1
fi
echo 'OK question-set'

echo '== ST27. 画面ログインで AI の資格情報を発行し、本物の ashiato-ai を起こす'
satellite_json=$(curl -sSf -H "$login_header" "http://$BIND/satellites")
external_id=$(printf '%s' "$satellite_json" | jq -r '.satellites[] | select(.identifier == "ashiato.ai-external") | .id')
local_id=$(printf '%s' "$satellite_json" | jq -r '.satellites[] | select(.identifier == "ashiato.ai-local") | .id')
[[ -n $external_id && -n $local_id ]] || { echo '組み込み AI の衛星が無い'; exit 1; }

issue_credential() {
  local satellite_id=$1 label=$2 request_file=$AI_CONFIG_DIR/issue.json
  printf '%s\n' "$WEB_PASSWORD" | jq -Rnc --arg label "$label" \
    '{label:$label,password:input}' >"$request_file"
  curl -sSf -H "$login_header" -H 'content-type: application/json' \
    --data-binary "@$request_file" "http://$BIND/satellites/$satellite_id/credentials" | jq -r '.value'
}

cargo build -q -p ashiato-ai-satellite
local_credential=$(issue_credential "$local_id" 'ST27 local')
external_credential=$(issue_credential "$external_id" 'ST27 external')
[[ $local_credential == ash* && $external_credential == ash* ]] || { echo 'AI 資格情報を発行できない'; exit 1; }
target/debug/ashiato-ai credential set --config-dir "$AI_CONFIG_DIR" <<<"$local_credential"
target/debug/ashiato-ai credential set --config-dir "$AI_CONFIG_DIR" --credential-name external <<<"$external_credential"

printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"whoami","arguments":{}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"read_records","arguments":{"kind":"subjective","from":"2026-09-08"}}}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"stay_places","arguments":{"from":"2026-09-08"}}}' \
  '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"place_periods","arguments":{}}}' \
  '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"place_time","arguments":{"from":"2026-09-08"}}}' \
  '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"phone_app_time","arguments":{"from":"2026-09-08"}}}' \
  '{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"pc_app_time","arguments":{"from":"2026-09-08"}}}' \
  '{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"site_visits","arguments":{"from":"2026-09-08"}}}' \
  '{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"day","arguments":{"from":"2026-09-08"}}}' \
  '{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"record_rating","arguments":{"question":"QS-1","answer":"ST27 smoke","score":4}}}' >"$AI_INPUT"

# Scenario: ローカル AI の資格情報を設定すると、ローカル AI として読む
target/debug/ashiato-ai serve --server "http://$BIND" --config-dir "$AI_CONFIG_DIR" \
  --state-dir "$AI_STATE_DIR" <"$AI_INPUT" >"$AI_OUTPUT" 2>"$AI_ERROR"
jq -e 'select(.id == 1 and .result.as == "local")' "$AI_OUTPUT" >/dev/null
jq -e 'select(.id == 2 and .result.as == "local")' "$AI_OUTPUT" >/dev/null
jq -e 'select(.id == 10 and .result.as == "local")' "$AI_OUTPUT" >/dev/null
test -s "$AI_STATE_DIR/calls.jsonl"
test -s "$AI_STATE_DIR/ratings.jsonl"

# Scenario: 外部 AI の資格情報を設定すると、外部 AI として読む
target/debug/ashiato-ai serve --server "http://$BIND" --credential-name external \
  --config-dir "$AI_CONFIG_DIR" --state-dir "$AI_STATE_DIR" \
  <<'EOF' >"$AI_OUTPUT" 2>"$AI_ERROR"
{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"whoami","arguments":{}}}
{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"read_records","arguments":{"kind":"subjective","from":"2026-09-08"}}}
EOF
jq -e 'select(.id == 11 and .result.as == "external")' "$AI_OUTPUT" >/dev/null
jq -e 'select(.id == 12 and .result.as == "external" and .result.isError == true)' "$AI_OUTPUT" >/dev/null
echo 'OK ashiato-ai の 10 ツールと手元の台帳'
