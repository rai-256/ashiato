# issue #612: 停止の操作の台帳（core.pause_op）は追記のみ。止めた時間の正本なので、後から書き換えられると、
# 入れなかった理由が追えなくなる。戻しの手順が当たり、もう一度当て直せることも見る。
# tools/check-immutable.sh が `.` で読む（psql・app_psql・fail・MIGS が使える）。
psql -c "DROP SCHEMA core CASCADE;" >/dev/null
for m in "${MIGS[@]}"; do psql < "migrations/$m.sql" >/dev/null; done
./tools/db-roles.sh >/dev/null
docker compose exec -T db psql -qtA -v ON_ERROR_STOP=1 -U ashiato_owner -d ashiato < crates/server/src/grants.sql >/dev/null

echo "== issue #612: 停止の操作の台帳は追記のみ"
H3P_USER='00000000-0000-0000-0000-000000000000'
app_psql -c "INSERT INTO core.pause_op (id, user_id, pause_id, action, kinds, start_at, end_at, acted_at, order_at, via)
             VALUES ('61261261-0000-4000-8000-000000000001', '$H3P_USER', '61261261-0000-4000-8000-000000000002',
                     'start', '{location}', '2026-12-27T00:00:00Z', '2026-12-27T03:00:00Z', '2026-12-27T00:00:00Z', '2026-12-27T00:00:00Z', 'web');" >/dev/null \
  || { echo "  NG 停止の操作を足せない"; fail=1; }
for H3P_SQL in "UPDATE core.pause_op SET end_at = '2026-12-27T01:00:00Z'" "DELETE FROM core.pause_op" "TRUNCATE core.pause_op"; do
  for H3P_CONN in psql app_psql; do
    if "$H3P_CONN" -c "$H3P_SQL;" >/dev/null 2>&1; then
      echo "  NG $H3P_CONN から通ってしまった: $H3P_SQL"; fail=1
    else
      echo "  OK $H3P_CONN から拒まれた: ${H3P_SQL%% *}"
    fi
  done
done
# 終わりの無い停止は、口を通さなくても入らない
if psql -c "INSERT INTO core.pause_op (id, user_id, pause_id, action, kinds, start_at, acted_at, order_at, via)
            VALUES (gen_random_uuid(), '$H3P_USER', gen_random_uuid(), 'start', '{location}', now(), now(), now(), 'web');" >/dev/null 2>&1; then
  echo "  NG 終わりの無い停止が入った"; fail=1
else
  echo "  OK 終わりの無い停止は DB が拒む"
fi
if psql < migrations/202612271500_pause.down.sql >/dev/null && psql < migrations/202612271500_pause.sql >/dev/null; then
  echo "  OK 停止の版は戻せて、当て直せる"
else
  echo "  NG 停止の版の戻しか当て直しが当たらない"; fail=1
fi
# 当て直した表は管理者の物になるので、所有を戻してから付与を当て直す
./tools/db-roles.sh >/dev/null
docker compose exec -T db psql -qtA -v ON_ERROR_STOP=1 -U ashiato_owner -d ashiato < crates/server/src/grants.sql >/dev/null
