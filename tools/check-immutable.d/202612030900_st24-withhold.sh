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
