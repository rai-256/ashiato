# ST24: 出さない印の台帳と時間帯の表の書き換え禁止（design D2・D11）。tools/check-immutable.sh が `.` で読む（psql・app_psql・fail が使える）。
# 所有者とアプリの役割の両方から、台帳の書き換え・削除・切り詰めと、時間帯の削除・切り詰め・外す以外の書き換えを撃って断られることを見る。
# 節は古い門の上で走るので、全版を当てた状態へ作り直す（tools/check-immutable.d/README.md。付与も当て直す）。
psql -c "DROP SCHEMA core CASCADE;" >/dev/null
for m in "${MIGS[@]}"; do psql < "migrations/$m.sql" >/dev/null; done
./tools/db-roles.sh >/dev/null
docker compose exec -T db psql -qtA -v ON_ERROR_STOP=1 -U ashiato_owner -d ashiato < crates/server/src/grants.sql >/dev/null
st24_user="00000000-0000-0000-0000-000000000024"
st24_event="00000000-0000-0000-0000-0000000000a4"
echo "== ST24: 印の台帳に 1 行・時間帯に 1 行置く"
psql -c "INSERT INTO core.withhold_ledger (event_id, user_id, logical_source, action, mark)
         VALUES ('$st24_event', '$st24_user', 'c02-window', 'withhold', 'user');
         INSERT INTO core.withhold_span (user_id, stay_id, start_at, end_at)
         VALUES ('$st24_user', '$st24_event', '2026-10-01T00:00:00Z', '2026-10-01T01:00:00Z');" >/dev/null

# 1 つの文を所有者・アプリの役割から撃ち、断られた理由に $4（門の名指し）または権限の拒否が含まれるかを見る。
st24_expect_refused() {
  local who="$1" sql="$2" gate="$3" out ok
  if [ "$who" = owner ]; then
    out=$(psql -c "$sql;" 2>&1 >/dev/null) && ok=1 || ok=0
  else
    out=$(app_psql -c "$sql;" 2>&1 >/dev/null) && ok=1 || ok=0
  fi
  if [ "$ok" = 1 ]; then
    echo "  NG $who から書き換えられた: $sql"; fail=1
  elif [ "$who" = owner ] && [[ "$out" != *"$gate"* ]]; then
    echo "  NG $who の拒否が門の名指しでない: $sql: $out"; fail=1
  elif [ "$who" = app ] && [[ "$out" != *"$gate"* && "$out" != *"permission denied"* ]]; then
    echo "  NG $who の拒否が門でも権限でもない: $sql: $out"; fail=1
  else
    echo "  OK $who からの拒否: $sql"
  fi
}

echo "== Scenario: 出さない印の台帳の行は書き換えられない"
for st24_who in owner app; do
  st24_expect_refused "$st24_who" "UPDATE core.withhold_ledger SET action = 'release'" "出さない印の台帳"
done

echo "== Scenario: 出さない印の台帳の行は消せず、表も切り詰められない"
for st24_who in owner app; do
  st24_expect_refused "$st24_who" "DELETE FROM core.withhold_ledger" "出さない印の台帳"
  st24_expect_refused "$st24_who" "TRUNCATE core.withhold_ledger" "出さない印の台帳"
done
[ "$(psql -c "SELECT count(*)||'/'||min(action) FROM core.withhold_ledger;")" = "1/withhold" ] \
  || { echo "  NG 拒まれたのに印の台帳が変わっている"; fail=1; }

echo "== ST24: 印の時間帯は削除・切り詰め・外す以外の書き換えを断る"
for st24_who in owner app; do
  st24_expect_refused "$st24_who" "UPDATE core.withhold_span SET end_at = end_at + interval '1 hour'" "印の時間帯"
  st24_expect_refused "$st24_who" "DELETE FROM core.withhold_span" "印の時間帯"
done
st24_expect_refused owner "TRUNCATE core.withhold_span" "印の時間帯"
st24_expect_refused app "TRUNCATE core.withhold_span" "permission denied"
psql -c "UPDATE core.withhold_span SET released_at = now();" >/dev/null \
  || { echo "  NG 時間帯を外せない"; fail=1; }
for st24_who in owner app; do
  st24_expect_refused "$st24_who" "UPDATE core.withhold_span SET released_at = now()" "印の時間帯"
done

# 印の列は、主観・主張・場所・収集の記録の錠を変えずに通る（design D5）。凍結した列は引き続き**その記録の錠**に拒まれる
# （拒んだ理由を錠の文言で照合する。SQL の誤りや権限の拒否を「拒まれた」と数えない。code.md R36）。
# Scenario の見出しは呼ぶ側で文字どおりに書く（Scenario の突き合わせが数えられるように）。
st24_mark_case() {
  local source="$1" origin="$2" id="$3" lock="$4" out
  psql -c "INSERT INTO core.event
             (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
              schema_version, content_hash, raw, payload)
           VALUES ('$id', '$st24_user', '$source', 'test', '$origin', '2026-10-01T00:00:00Z',
                   540, 'Asia/Tokyo', 1, '$id', '{\"v\":1}', '{\"v\":1}'::jsonb);" >/dev/null \
    || { echo "  NG $source の記録を置けない"; fail=1; return; }
  psql -c "UPDATE core.event SET withheld_at = now(), withheld_by = 'user' WHERE id = '$id';" >/dev/null \
    || { echo "  NG $source の印を付けられない"; fail=1; }
  [ "$(psql -c "SELECT (withheld_at IS NOT NULL)::text||'/'||withheld_by FROM core.event WHERE id = '$id';")" = "true/user" ] \
    || { echo "  NG $source の印が付いていない"; fail=1; }
  psql -c "UPDATE core.event SET withheld_at = NULL, withheld_by = NULL WHERE id = '$id';" >/dev/null \
    || { echo "  NG $source の印を外せない"; fail=1; }
  [ "$(psql -c "SELECT (withheld_at IS NULL)::text FROM core.event WHERE id = '$id';")" = "true" ] \
    || { echo "  NG $source の印が外れていない"; fail=1; }
  if out=$(psql -c "UPDATE core.event SET event_time = event_time + interval '1 hour' WHERE id = '$id';" 2>&1 >/dev/null); then
    echo "  NG $source の出来事の時刻が書き換えられた"; fail=1
  elif [[ "$out" != *"$lock"* ]]; then
    echo "  NG $source の拒否がその記録の錠の文言でない: $out"; fail=1
  else
    echo "  OK $source の凍結した列は錠に拒まれる"
  fi
  [ "$source" != "c02-window" ] || [ "$(psql -c "SELECT count(*) FROM core.event_version WHERE event_id = '$id';")" = "0" ] \
    || { echo "  NG 印の付け外しで履歴に行が増えた"; fail=1; }
}
echo "== Scenario: 主観の記録に出さない印を付け外しできる"
st24_mark_case s01-feeling authored 00000000-0000-0000-0000-0000000000b1 "主観の記録の出来事の時刻は書き換えられない"
echo "== Scenario: 主張に出さない印を付け外しできる"
st24_mark_case s01-attribute authored 00000000-0000-0000-0000-0000000000b2 "主張した日時は書き換えられない"
echo "== Scenario: 場所の記録に出さない印を付け外しできる"
st24_mark_case s01-place authored 00000000-0000-0000-0000-0000000000b3 "場所の記録を書いた日時は書き換えられない"
echo "== Scenario: 収集した記録の出さない印は履歴なしで付け外しできる"
st24_mark_case c02-window collected 00000000-0000-0000-0000-0000000000b4 "収集した記録の書き換えは、同じまとまりに**更新前の版**の履歴があるときだけ通る"
