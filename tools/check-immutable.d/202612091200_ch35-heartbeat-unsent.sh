# CH35: 生存信号に足した 2 列（未送信の件数・最も古い未送信を積んだ時刻）も書き換えられない（design D2）。
# 2 列は not_sending の判定の材料で、後から直せないことを前提にしている（Q6）。本体の列ごとの検査（for col in raw …）は
# 新しい 2 列を知らないので、ここで撃つ（review/code.md R2）。
# tools/check-immutable.sh が `.` で読む（psql・app_psql・fail・MIGS が使える）。
# 節は古い門の上で走るので、全版を当てた状態へ作り直す（tools/check-immutable.d/README.md。付与も当て直す）。
psql -c "DROP SCHEMA core CASCADE;" >/dev/null
for m in "${MIGS[@]}"; do psql < "migrations/$m.sql" >/dev/null; done
./tools/db-roles.sh >/dev/null
docker compose exec -T db psql -qtA -v ON_ERROR_STOP=1 -U ashiato_owner -d ashiato < crates/server/src/grants.sql >/dev/null

echo "== CH35: 未送信の 2 列を持つ生存信号を 1 件置く"
psql -c "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
         VALUES ('ch35-hb-check','CH35 の生存信号の確認用',21600,'none') ON CONFLICT DO NOTHING;
         INSERT INTO core.heartbeat
           (id, user_id, logical_source, device_id, emitted_at, capturable, blockers,
            attempts, successes, content_hash, raw, unsent_records, unsent_oldest_enqueued_at)
         VALUES ('35353535-3535-4535-8535-353535353535',
                 '00000000-0000-0000-0000-000000000000','ch35-hb-check','ch35-dev',
                 '2026-12-05T12:00:00Z', true, '{}', 0, 0, 'ch35-hb-check-hash',
                 '{\"unsent_records\":4,\"unsent_oldest_enqueued_at\":\"2026-12-04T16:00:00Z\"}',
                 4, '2026-12-04T16:00:00Z');" >/dev/null \
  || { echo "  NG 未送信の 2 列を持つ生存信号を置けない"; fail=1; }

# Scenario は本体と同じ「格納された生存信号は書き換えられない」の、新しい 2 列の分
for CH35_SET in "unsent_records = 0" "unsent_records = NULL" \
                "unsent_oldest_enqueued_at = NULL" "unsent_oldest_enqueued_at = '2026-12-05T11:59:00Z'"; do
  for CH35_CONN in psql app_psql; do
    if "$CH35_CONN" -c "UPDATE core.heartbeat SET $CH35_SET WHERE logical_source = 'ch35-hb-check';" >/dev/null 2>&1; then
      echo "  NG 生存信号の $CH35_SET が $CH35_CONN から通ってしまった（FR-78 違反）"; fail=1
    else
      echo "  OK 生存信号の $CH35_SET は $CH35_CONN から拒まれた"
    fi
  done
done

# 中身が本当に変わっていない（トリガが例外を投げても書けていた、を潰す）
CH35_GOT=$(psql -c "SELECT unsent_records || '|' || to_char(unsent_oldest_enqueued_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS')
                    FROM core.heartbeat WHERE logical_source = 'ch35-hb-check';")
[ "$CH35_GOT" = '4|2026-12-04T16:00:00' ] || { echo "  NG 生存信号の未送信の 2 列が変わっている: $CH35_GOT"; fail=1; }
