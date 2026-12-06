# ST45: 衛星の読み出しの台帳の書き換え禁止（design D18）。tools/check-immutable.sh が `.` で読む（psql・app_psql・fail が使える）。
# 所有者とアプリの役割の両方から、2 つの表の UPDATE・DELETE・TRUNCATE を撃って断られることを見る。
# 節は古い門の上で走るので、全版を当てた状態へ作り直す（tools/check-immutable.d/README.md。付与も当て直す）。
psql -c "DROP SCHEMA core CASCADE;" >/dev/null
for m in "${MIGS[@]}"; do psql < "migrations/$m.sql" >/dev/null; done
./tools/db-roles.sh >/dev/null
docker compose exec -T db psql -qtA -v ON_ERROR_STOP=1 -U ashiato_owner -d ashiato < crates/server/src/grants.sql >/dev/null
echo "== ST45: 台帳に 1 リクエスト・1 記録を置く"
psql -c "INSERT INTO core.satellite_read_request (user_id, at, satellite_id, credential_id, result, returned, server_version)
         VALUES (gen_random_uuid(), now(), gen_random_uuid(), gen_random_uuid(), 'ok', 1, 'st45check');
         INSERT INTO core.satellite_read_record (request_seq, user_id, ord, event_id, content_hash, repr_sha256)
         SELECT seq, user_id, 0, gen_random_uuid(), 'h', repeat('a', 64) FROM core.satellite_read_request;" >/dev/null

echo "== Scenario: 台帳の行は更新も削除もできない"
for st45_who in owner app; do
  for st45_sql in \
    "UPDATE core.satellite_read_request SET returned=9" "DELETE FROM core.satellite_read_request" "TRUNCATE core.satellite_read_request" \
    "UPDATE core.satellite_read_record SET ord=9" "DELETE FROM core.satellite_read_record" "TRUNCATE core.satellite_read_record"; do
    if [ "$st45_who" = owner ]; then
      st45_out=$(psql -c "$st45_sql;" 2>&1 >/dev/null) && st45_ok=1 || st45_ok=0
    else
      st45_out=$(app_psql -c "$st45_sql;" 2>&1 >/dev/null) && st45_ok=1 || st45_ok=0
    fi
    if [ "$st45_ok" = 1 ]; then
      echo "  NG $st45_who から台帳が書き換えられた: $st45_sql"; fail=1
    elif [ "$st45_who" = owner ] && [[ "$st45_out" != *"衛星の読み出しの台帳"* ]] \
         && [[ "$st45_sql" != "TRUNCATE core.satellite_read_request" || "$st45_out" != *"referenced in a foreign key"* ]]; then
      # 記録の行が参照する表の TRUNCATE は、錠より先に外部キーが断る（どちらも拒否）
      echo "  NG $st45_who の拒否が錠の名指しでない: $st45_sql: $st45_out"; fail=1
    elif [ "$st45_who" = app ] && [[ "$st45_out" != *"permission denied"* ]]; then
      echo "  NG $st45_who の拒否が権限でない: $st45_sql: $st45_out"; fail=1
    else
      echo "  OK $st45_who からの拒否: $st45_sql"
    fi
  done
done
[ "$(psql -c "SELECT count(*)||'/'||min(server_version) FROM core.satellite_read_request;")" = "1/st45check" ] \
  || { echo "  NG 拒まれたのに台帳のリクエストの行が変わっている"; fail=1; }
[ "$(psql -c "SELECT count(*) FROM core.satellite_read_record;")" = "1" ] \
  || { echo "  NG 拒まれたのに台帳の記録の行が変わっている"; fail=1; }
