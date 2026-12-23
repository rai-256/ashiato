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
eval "_st27_base_$(declare -f cleanup)"
cleanup() { cleanup_st27_ai; _st27_base_cleanup; }
trap cleanup EXIT

echo '== ST27. question-set を画面ログインで表にする'
# Scenario: 揃っているかを表にして出す
# 共有 smoke の前段が作った写真は、この Scenario の「写真は無い」の前提から外れるため、
# 使い捨て DB の対象利用者についてだけ論理削除して判定を固定する。
docker compose exec -T db psql -q -U ashiato -d ashiato -v ON_ERROR_STOP=1 -c \
  "UPDATE core.event SET deleted_at = now() WHERE user_id = '00000000-0000-0000-0000-000000000000' AND logical_source = 'c01-photo' AND deleted_at IS NULL;"
question_set_output=$(printf '%s\n' "$WEB_PASSWORD" | tools/question-set.sh --server "http://$BIND")
printf '%s\n' "$question_set_output"
printf '%s\n' "$question_set_output" | grep -F 'QS-1  揃っている' >/dev/null
printf '%s\n' "$question_set_output" | grep -F 'QS-4  不足: photo' >/dev/null
printf '%s\n' "$question_set_output" | grep -F '承認なし: 外部 AI=' >/dev/null
if printf '%s\n' "$question_set_output" | grep -F -- "$WEB_PASSWORD" >/dev/null; then
  echo 'question-set の出力に画面のパスワードがある' >&2
  exit 1
fi
echo 'OK question-set'
# パスワードを平文で外へ送る接続先は、読む前に断る（review/code.md R42）
for unsafe_server in http://ashiato.example.test:8080 ashiato.example.test:8080 \
  'http://localhost:x@ashiato.example.test' http://127.0.0.1.example.test; do
  if refused=$(tools/question-set.sh --server "$unsafe_server" </dev/null 2>&1); then
    echo "question-set が平文の接続先を受けた: $unsafe_server" >&2
    exit 1
  fi
  grep -F '接続先が暗号化されていません' <<<"$refused" >/dev/null
done
echo 'OK question-set は平文の接続先を断る'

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
local_app_credential=$(issue_credential "$local_id" 'ST27 local-app')
[[ $local_credential == ash* && $external_credential == ash* ]] || { echo 'AI 資格情報を発行できない'; exit 1; }
target/debug/ashiato-ai credential set --config-dir "$AI_CONFIG_DIR" <<<"$local_credential"
target/debug/ashiato-ai credential set --config-dir "$AI_CONFIG_DIR" --credential-name local-app <<<"$local_app_credential"
target/debug/ashiato-ai credential set --config-dir "$AI_CONFIG_DIR" --credential-name external <<<"$external_credential"

echo '== ST27. 本物の収集形の記録・場所・滞在を用意する'
record() {
  local source=$1 payload=$2 at=$3 external_id=${4:-} id
  id=$(cat /proc/sys/kernel/random/uuid)
  curl -sSf "${AUTH[@]}" -H 'content-type: application/json' -X POST "http://$BIND/ingest" \
    --data-binary "$(jq -cn --arg id "$id" --arg source "$source" --arg at "$at" --arg external_id "$external_id" --argjson payload "$payload" \
      '[{id:$id,user_id:"00000000-0000-0000-0000-000000000000",logical_source:$source,external_id:(if $external_id == "" then null else $external_id end),device_id:"st27-device",origin:"collected",event_time:$at,tz_offset_min:540,tz_id:"Asia/Tokyo",schema_version:1,raw:($payload|tojson),payload:$payload}]')" >/dev/null
}
record c02-window '{"kind":"foreground","app_name":"ST27 Editor","at":"2026-09-08T09:00:00.000000+09:00","transition":"enter"}' '2026-09-08T09:00:00+09:00'
record c02-window '{"kind":"idle","transition":"enter"}' '2026-09-08T09:30:00+09:00'
record c02-browser-history '{"kind":"visit","at":"2026-09-08T10:00:00.000001Z","browser":"chrome","family":"chromium","url":"https://st27.example.test/path","tz_basis":"collected-at"}' '2026-09-08T10:00:00+09:00' 'st27-history-1'
record c01-app-usage-rollup '{"granularity":"daily","package":"st27.phone","begin":"2026-09-08T00:00:00+09:00","app_label":"ST27 Phone","total_foreground_ms":2520000}' '2026-09-08T23:59:00+09:00'
feeling_id=$(cat /proc/sys/kernel/random/uuid)
feeling_raw=$(jq -cn --arg id "$feeling_id" '{feeling:$id,nonce:"abcdefghijklmnopqrstuv",target:{kind:"day",date:"2026-09-08"},written_at:"2026-09-08T12:00:00+09:00",written_tz:"Asia/Tokyo",scales:[{id:"valence",version:1,value:1}],note:"ST27 subjective smoke"}')
feeling_response=$(curl -sS "${AUTH[@]}" -H 'content-type: application/json' -X POST "http://$BIND/ingest" \
  --data-binary "$(jq -cn --arg id "$feeling_id" --arg raw "$feeling_raw" \
    '[{id:$id,user_id:"00000000-0000-0000-0000-000000000000",logical_source:"s01-feeling",external_id:null,device_id:null,origin:"authored",event_time:"2026-09-08T00:00:00+09:00",tz_offset_min:540,tz_id:"Asia/Tokyo",schema_version:1,raw:$raw,payload:{}}]')")
printf '%s\n' "$feeling_response"
printf '%s\n' "$feeling_response" | jq -e '.[0].accepted == true' >/dev/null
PLACE_ID=$(cat /proc/sys/kernel/random/uuid)
PLACE_NAME_RECORD=$(cat /proc/sys/kernel/random/uuid)
PLACE_COORD_RECORD=$(cat /proc/sys/kernel/random/uuid)
PLACE_RADIUS_RECORD=$(cat /proc/sys/kernel/random/uuid)
docker compose exec -T db psql -q -U ashiato -d ashiato -v ON_ERROR_STOP=1 \
  -c "INSERT INTO core.place (id,user_id) VALUES ('$PLACE_ID','00000000-0000-0000-0000-000000000000');" \
  -c "INSERT INTO core.event (id,user_id,logical_source,device_id,origin,event_time,tz_offset_min,tz_id,schema_version,content_hash,raw,payload) VALUES
      ('$PLACE_NAME_RECORD','00000000-0000-0000-0000-000000000000','s01-place','server','derived','2026-09-08T08:00:00+09:00',540,'Asia/Tokyo',1,'st27-name','{}',jsonb_build_object('record','$PLACE_NAME_RECORD','place','$PLACE_ID','field','name','name','ST27 Office')),
      ('$PLACE_COORD_RECORD','00000000-0000-0000-0000-000000000000','s01-place','server','derived','2026-09-08T08:00:01+09:00',540,'Asia/Tokyo',1,'st27-coord','{}',jsonb_build_object('record','$PLACE_COORD_RECORD','place','$PLACE_ID','field','coord','lat',35.123456,'lon',139.123456,'change','first','valid_from',null,'supersedes',null)),
      ('$PLACE_RADIUS_RECORD','00000000-0000-0000-0000-000000000000','s01-place','server','derived','2026-09-08T08:00:02+09:00',540,'Asia/Tokyo',1,'st27-radius','{}',jsonb_build_object('record','$PLACE_RADIUS_RECORD','place','$PLACE_ID','field','radius','radius_m',1000));"
# Scenario: 200 件を越える分は続きのトークンで返し、続きのたびに本体へ聞き直す
large_records=$(jq -cn '[range(0;450) as $n | {id:("00000000-0000-0000-0000-" + (("000000000000" + ($n|tostring))[-12:])), user_id:"00000000-0000-0000-0000-000000000000", logical_source:"c01-location", external_id:null, device_id:"st27-device", origin:"collected", event_time:("2026-12-20T13:" + (($n/60)|floor|tostring) + ":" + (("0" + ($n%60|tostring))[-2:]) + "+09:00"), tz_offset_min:540, tz_id:"Asia/Tokyo", schema_version:1, raw:"{}", payload:{lat:35.123456,lon:139.123456}}]')
printf '%s' "$large_records" >"$AI_INPUT"
curl -sSf "${AUTH[@]}" -H 'content-type: application/json' -X POST "http://$BIND/ingest" --data-binary "@$AI_INPUT" >/dev/null
docker compose exec -T db psql -q -U ashiato -d ashiato -v ON_ERROR_STOP=1 \
  -c "INSERT INTO core.event (id,user_id,logical_source,device_id,origin,event_time,end_time,tz_offset_min,tz_id,end_tz_offset_min,end_tz_id,schema_version,content_hash,raw,payload) VALUES
      ('$(cat /proc/sys/kernel/random/uuid)','00000000-0000-0000-0000-000000000000','s01-stay','server','derived','2026-09-08T08:00:00+09:00','2026-09-08T09:00:00+09:00',540,'Asia/Tokyo',540,'Asia/Tokyo',1,'st27-stay-after-location','{}',jsonb_build_object('end','2026-09-08T09:00:00+09:00','lat',35.123456,'lon',139.123456));"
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
echo 'OK local serve'
jq -e 'select(.id == 1 and .result.as == "local")' "$AI_OUTPUT" >/dev/null
jq -e 'select(.id == 2 and .result.as == "local")' "$AI_OUTPUT" >/dev/null
jq -e 'select(.id == 10 and .result.as == "local")' "$AI_OUTPUT" >/dev/null
test "$(jq -s '[.[] | select(.id >= 1 and .id <= 10 and .result.isError != true)] | length' "$AI_OUTPUT")" -eq 10
echo 'OK local no errors'
jq -e 'select(.id == 2 and (.result.structuredContent.data.records | length) == 1 and .result.structuredContent.data.records[0].payload.note == "ST27 subjective smoke")' "$AI_OUTPUT" >/dev/null
echo 'OK subjective'
jq -e --arg place "$PLACE_ID" 'select(.id == 5 and .result.isError == false and .result.structuredContent.data.places == [{"place_name":"ST27 Office","place_kind":"registered","place_id":$place,"minutes":60,"days":1}])' "$AI_OUTPUT" >/dev/null
docker compose exec -T db psql -tA -q -U ashiato -d ashiato -c \
  "SELECT count(*) FROM core.event WHERE logical_source = 's01-place' AND payload->>'name' = 'ST27 Office' AND deleted_at IS NULL;" | grep -qx '1'
echo 'OK place'
jq -e 'select(.id == 6 and .result.isError == false and any(.result.structuredContent.data.apps[]; .app_name == "ST27 Phone" and .minutes == 42))' "$AI_OUTPUT" >/dev/null
echo 'OK phone'
jq -e 'select(.id == 7 and .result.isError == false and any(.result.structuredContent.data.apps[]; .app_name == "ST27 Editor" and .minutes == 30))' "$AI_OUTPUT" >/dev/null
echo 'OK pc'
jq -e 'select(.id == 8 and .result.isError == false and any(.result.structuredContent.data.sites[]; .host == "st27.example.test" and .count == 1))' "$AI_OUTPUT" >/dev/null
echo 'OK sites'
jq -e 'select(.id == 9 and .result.isError == false and (.result.structuredContent.data.subjective.records | length) == 1 and .result.structuredContent.data.subjective.records[0].payload.note == "ST27 subjective smoke")' "$AI_OUTPUT" >/dev/null
echo 'OK local values'
grep -F 'ST27 subjective smoke' "$AI_OUTPUT" >/dev/null
test -s "$AI_STATE_DIR/calls.jsonl"
test -s "$AI_STATE_DIR/ratings.jsonl"

echo '== ST27. 450 件を 200/200/50 件で実体ページングする'
page_before=$(docker compose exec -T db psql -tA -q -U ashiato -d ashiato -c \
  "SELECT count(*) FROM core.satellite_read_request WHERE satellite_id = '$external_id' AND endpoint = '/satellite/v1/records';")
rm -f "$AI_INPUT" "$AI_OUTPUT"
mkfifo "$AI_INPUT" "$AI_OUTPUT"
target/debug/ashiato-ai serve --server "http://$BIND" --credential-name external --config-dir "$AI_CONFIG_DIR" --state-dir "$AI_STATE_DIR" <"$AI_INPUT" >"$AI_OUTPUT" 2>"$AI_ERROR" &
page_pid=$!
exec 3>"$AI_INPUT" 4<"$AI_OUTPUT"
printf '%s\n' '{"jsonrpc":"2.0","id":21,"method":"tools/call","params":{"name":"read_records","arguments":{"kind":"location","from":"2026-12-20"}}}' >&3
IFS= read -r page1 <&4
page_token=$(printf '%s' "$page1" | jq -er '.result.structuredContent.data.next_page')
test "$(printf '%s' "$page1" | jq -r '.result.structuredContent.data.records | length')" -eq 200
echo 'OK page1'
printf '%s\n' "$(jq -cn --arg token "$page_token" '{jsonrpc:"2.0",id:22,method:"tools/call",params:{name:"read_records",arguments:{kind:"location",from:"2026-12-20",next_page:$token}}}')" >&3
IFS= read -r page2 <&4
page_token=$(printf '%s' "$page2" | jq -er '.result.structuredContent.data.next_page')
test "$(printf '%s' "$page2" | jq -r '.result.structuredContent.data.records | length')" -eq 200
echo 'OK page2'
printf '%s\n' "$(jq -cn --arg token "$page_token" '{jsonrpc:"2.0",id:23,method:"tools/call",params:{name:"read_records",arguments:{kind:"location",from:"2026-12-20",next_page:$token}}}')" >&3
IFS= read -r page3 <&4
test "$(printf '%s' "$page3" | jq -r '.result.structuredContent.data.records | length')" -eq 50
test "$(printf '%s' "$page3" | jq -r '.result.structuredContent.data.next_page // null')" = null
echo 'OK page3'
exec 3>&- 4<&-
wait "$page_pid"
page_after=$(docker compose exec -T db psql -tA -q -U ashiato -d ashiato -c \
  "SELECT count(*) FROM core.satellite_read_request WHERE satellite_id = '$external_id' AND endpoint = '/satellite/v1/records';")
test "$((page_after - page_before))" -eq 3
rm -f "$AI_INPUT" "$AI_OUTPUT"
touch "$AI_INPUT" "$AI_OUTPUT"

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

echo '== ST27. 資格情報の名前・衛星種別・取り消しを実体で拒否する'
# Scenario: 名前を指定すると、その名前の資格情報で読む
target/debug/ashiato-ai serve --server "http://$BIND" --credential-name external --config-dir "$AI_CONFIG_DIR" --state-dir "$AI_STATE_DIR" \
  <<'EOF' >"$AI_OUTPUT" 2>"$AI_ERROR"
{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{"name":"whoami","arguments":{}}}
EOF
jq -e 'select(.id == 13 and .result.as == "external")' "$AI_OUTPUT" >/dev/null
echo 'OK credential name'
# Scenario: AI でない衛星の資格情報では動かない
set +e
target/debug/ashiato-ai serve --server "http://$BIND" --credential-name local-app --config-dir "$AI_CONFIG_DIR" --state-dir "$AI_STATE_DIR" \
  <<'EOF' >"$AI_OUTPUT" 2>"$AI_ERROR"
{"jsonrpc":"2.0","id":14,"method":"tools/call","params":{"name":"whoami","arguments":{}}}
EOF
status=$?
set -e
jq -e 'select(.result.as == "local" and (.result.structuredContent.satellite.name // "") == "ローカル AI")' "$AI_OUTPUT" >/dev/null
test "$status" -eq 0
echo 'OK named local credential'
bad_id=$(curl -sSf -H "$login_header" -H 'content-type: application/json' \
  -d '{"name":"読書ログ","identifier":"dev.example.booklog"}' "http://$BIND/satellites" | jq -r '.id')
bad_credential=$(issue_credential "$bad_id" 'ST27 booklog')
target/debug/ashiato-ai credential set --config-dir "$AI_CONFIG_DIR" --credential-name booklog <<<"$bad_credential"
set +e
target/debug/ashiato-ai serve --server "http://$BIND" --credential-name booklog --config-dir "$AI_CONFIG_DIR" --state-dir "$AI_STATE_DIR" </dev/null >"$AI_OUTPUT" 2>"$AI_ERROR"
status=$?
set -e
test "$status" -ne 0
grep -F '読書ログ' "$AI_ERROR" >/dev/null
echo 'OK revoked satellite kind'
# Scenario: 取り消した資格情報では動かない
revoked=$(issue_credential "$external_id" 'ST27 revoked')
revoked_id=$(curl -sSf -H "$login_header" "http://$BIND/satellites" | jq -r --arg id "$external_id" '.satellites[] | select(.id == $id) | .credentials[] | select(.label == "ST27 revoked") | .id')
curl -sSf -X DELETE -H "$login_header" "http://$BIND/satellites/$external_id/credentials/$revoked_id" >/dev/null
target/debug/ashiato-ai credential set --config-dir "$AI_CONFIG_DIR" --credential-name revoked <<<"$revoked"
set +e
target/debug/ashiato-ai serve --server "http://$BIND" --credential-name revoked --config-dir "$AI_CONFIG_DIR" --state-dir "$AI_STATE_DIR" </dev/null >"$AI_OUTPUT" 2>"$AI_ERROR"
status=$?
set -e
test "$status" -ne 0
grep -F '資格情報が認められない' "$AI_ERROR" >/dev/null
