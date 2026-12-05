# ST38: 宣言と承認の行は消せない・取り消しの印は消せない・論理ソースの種類は空にできない（design D4 / D17）。
# tools/check-immutable.sh が `.` で読む（psql・app_psql・fail・MIGS が使える）。アプリの接続（ashiato_app）から直に撃つ。
# 節は古い門の上で走るので、全版を当てた状態へ作り直す（tools/check-immutable.d/README.md。付与も当て直す）。
psql -c "DROP SCHEMA core CASCADE;" >/dev/null
for m in "${MIGS[@]}"; do psql < "migrations/$m.sql" >/dev/null; done
./tools/db-roles.sh >/dev/null
docker compose exec -T db psql -qtA -v ON_ERROR_STOP=1 -U ashiato_owner -d ashiato < crates/server/src/grants.sql >/dev/null

echo "== ST38: 衛星「旅行メモ」に宣言と承認を置き、承認を取り消す"
ST38_SAT=5a7e1138-0000-4000-8000-0000000000a0
ST38_USER=00000000-0000-0000-0000-000000000000
psql -c "INSERT INTO core.satellite (id, identifier, name, registered_at)
         VALUES ('$ST38_SAT', 'dev.immutable-check.st38', '旅行メモ', now());
         INSERT INTO core.satellite_declaration (id, user_id, satellite_id, kind_id, direction, declared_at)
         SELECT gen_random_uuid(), '$ST38_USER', '$ST38_SAT', id, 'read', now() FROM core.data_kind WHERE name = 'location';
         INSERT INTO core.satellite_approval (id, user_id, satellite_id, kind_id, direction, granted_at)
         SELECT gen_random_uuid(), '$ST38_USER', '$ST38_SAT', id, 'read', now() FROM core.data_kind WHERE name = 'location';" >/dev/null \
  || { echo "  NG 宣言と承認の行を置けない"; fail=1; }
# 取り消しは空の欄を埋める UPDATE（アプリの接続で通る）
app_psql -c "UPDATE core.satellite_approval SET revoked_at = now(), revoked_reason = 'person' WHERE satellite_id = '$ST38_SAT';" >/dev/null \
  && echo "  OK 承認を取り消す UPDATE（空の欄を埋める）は通る" \
  || { echo "  NG 承認を取り消す UPDATE が拒まれた"; fail=1; }

st38_refused() { # <表示名> <SQL>
  if app_psql -c "$2" >/dev/null 2>&1; then
    echo "  NG $1 が通ってしまった"; fail=1
  else
    echo "  OK $1 を拒んだ"
  fi
}

echo "== Scenario: 宣言と承認の行は消せない"
st38_refused "宣言の DELETE" "DELETE FROM core.satellite_declaration WHERE satellite_id = '$ST38_SAT'"
st38_refused "宣言の TRUNCATE" "TRUNCATE core.satellite_declaration"
st38_refused "承認の DELETE" "DELETE FROM core.satellite_approval WHERE satellite_id = '$ST38_SAT'"
st38_refused "承認の TRUNCATE" "TRUNCATE core.satellite_approval"
st38_refused "取り消した承認の取り消しの印を消す UPDATE" \
  "UPDATE core.satellite_approval SET revoked_at = NULL, revoked_reason = NULL WHERE satellite_id = '$ST38_SAT'"
st38_refused "取り消した承認の時刻を書き換える UPDATE" \
  "UPDATE core.satellite_approval SET revoked_at = now() WHERE satellite_id = '$ST38_SAT'"
st38_refused "論理ソースの種類を空にする UPDATE" "UPDATE core.source SET kind_id = NULL"
# 外した宣言と見送った宣言の印を消せば、宣言が生き返り・見送った種類が承認待ちに戻る（R2）
psql -c "INSERT INTO core.satellite_declaration (id, user_id, satellite_id, kind_id, direction, declared_at)
         SELECT gen_random_uuid(), '$ST38_USER', '$ST38_SAT', id, 'read', now() FROM core.data_kind WHERE name = 'health';
         INSERT INTO core.satellite_declaration (id, user_id, satellite_id, kind_id, direction, declared_at)
         SELECT gen_random_uuid(), '$ST38_USER', '$ST38_SAT', id, 'read', now() FROM core.data_kind WHERE name = 'stay';" >/dev/null \
  || { echo "  NG 外す宣言と見送る宣言の行を置けない"; fail=1; }
app_psql -c "UPDATE core.satellite_declaration SET withdrawn_at = now(), withdrawn_reason = 'undeclared'
             WHERE satellite_id = '$ST38_SAT' AND kind_id = (SELECT id FROM core.data_kind WHERE name = 'health');
             UPDATE core.satellite_declaration SET dismissed_at = now()
             WHERE satellite_id = '$ST38_SAT' AND kind_id = (SELECT id FROM core.data_kind WHERE name = 'stay');" >/dev/null \
  && echo "  OK 宣言を外す・見送る UPDATE（空の欄を埋める）は通る" \
  || { echo "  NG 宣言を外す・見送る UPDATE が拒まれた"; fail=1; }
st38_refused "外した宣言の印を消す UPDATE" \
  "UPDATE core.satellite_declaration SET withdrawn_at = NULL, withdrawn_reason = NULL WHERE satellite_id = '$ST38_SAT' AND withdrawn_at IS NOT NULL"
st38_refused "外した宣言の理由を書き換える UPDATE" \
  "UPDATE core.satellite_declaration SET withdrawn_reason = 'removed' WHERE satellite_id = '$ST38_SAT' AND withdrawn_at IS NOT NULL"
st38_refused "見送った宣言の印を消す UPDATE" \
  "UPDATE core.satellite_declaration SET dismissed_at = NULL WHERE satellite_id = '$ST38_SAT' AND dismissed_at IS NOT NULL"
# 所有者の接続でも、門（トリガ）が行を守る
for st38_sql in "DELETE FROM core.satellite_declaration" "DELETE FROM core.satellite_approval" \
                "TRUNCATE core.satellite_declaration" "TRUNCATE core.satellite_approval"; do
  if psql -c "$st38_sql" >/dev/null 2>&1; then echo "  NG 所有者から通ってしまった: $st38_sql"; fail=1
  else echo "  OK 所有者からも拒んだ: $st38_sql"; fi
done
st38_kept=$(psql -c "SELECT (SELECT count(*) FROM core.satellite_declaration WHERE satellite_id = '$ST38_SAT')
                      || ',' || (SELECT count(*) FROM core.satellite_declaration
                                  WHERE satellite_id = '$ST38_SAT' AND (withdrawn_at IS NOT NULL OR dismissed_at IS NOT NULL))
                      || ',' || (SELECT count(*) FROM core.satellite_approval
                                  WHERE satellite_id = '$ST38_SAT' AND revoked_at IS NOT NULL AND revoked_reason = 'person');")
[ "$st38_kept" = "3,2,1" ] \
  && echo "  OK 行は残り、外した・見送った宣言と取り消した承認は印を持つ" \
  || { echo "  NG 行の数か取り消しの印が変わった: $st38_kept（3,2,1 のはず）"; fail=1; }

# 前の形（種類の表の user_id が空を許し、空のまま入れていた）を当てた DB へ今の版を当て直すと、空が埋まり必須になる（review/code.md R15）。
# 表を作る文も行を入れる文も「もうある」で何もしないので、埋め直しの文が無いと空のまま残る。
echo "== ST38: 前の形の種類の表へ当て直すと、user_id の空が埋まり必須になる"
psql -c "ALTER TABLE core.data_kind ALTER COLUMN user_id DROP NOT NULL;
         UPDATE core.data_kind SET user_id = NULL;" >/dev/null \
  || { echo "  NG 前の形（user_id が空）を作れない"; fail=1; }
psql < migrations/202612031200_satellite_kinds.sql >/dev/null \
  || { echo "  NG 前の形の DB へ 202612031200_satellite_kinds を当て直せない"; fail=1; }
st38_heal=$(psql -c "SELECT (SELECT count(*) FROM core.data_kind WHERE user_id IS NULL)
                     || ',' || (SELECT is_nullable FROM information_schema.columns
                                 WHERE table_schema = 'core' AND table_name = 'data_kind' AND column_name = 'user_id');")
[ "$st38_heal" = "0,NO" ] \
  && echo "  OK 空の user_id は埋まり、列は必須になった" \
  || { echo "  NG 当て直した後の種類の表: $st38_heal（0,NO のはず）"; fail=1; }

# 最初の承認は、最初の 2 つの AI の行が欠けていると黙って減らさず落ちる（review/code.md R24 (d)）。試すだけで戻す（ROLLBACK）。
echo "== ST38: 最初の 2 つの AI の行が欠けた DB では、最初の承認の版が落ちる"
st38_missing=$({ echo "BEGIN;"
                 echo "DELETE FROM core.initial_approval_applied;"
                 echo "UPDATE core.satellite SET identifier = 'dev.immutable-check.gone' WHERE identifier = 'ashiato.ai-local';"
                 cat migrations/202612031200_satellite_kinds.sql
                 echo "ROLLBACK;"; } | psql 2>&1 >/dev/null || true)
case "$st38_missing" in
  *"ERROR:"*"最初の 2 つの AI の衛星の行が無い"*) echo "  OK 欠けた DB では落ちた" ;;
  *) echo "  NG 欠けた DB で落ちなかった（$st38_missing）"; fail=1 ;;
esac
st38_after=$(psql -c "SELECT count(*) FROM core.satellite WHERE identifier IN ('ashiato.ai-external', 'ashiato.ai-local');")
[ "$st38_after" = "2" ] && echo "  OK 試した後も最初の 2 つは 2 行のまま" \
  || { echo "  NG 試した後の最初の 2 つが $st38_after 行"; fail=1; }

# ADR 202612040000 に従った後の版（core.source の末尾に列を足し、読み出しにも足す）を置いた後で、全部の版を
# もう一度当てても落ちない（review/code.md R27）。前の形（18 列の CREATE OR REPLACE）は「読み出しの列は減らせない」で落ちた。
# 試すだけで戻す（ROLLBACK）。
echo "== ST38: 読み出しに列を足した後の版の後でも、全部の版を当て直せる"
st38_reapply=$({ echo "BEGIN;"
                 echo "ALTER TABLE core.source ADD COLUMN st38_probe text;"
                 echo "CREATE OR REPLACE VIEW core.source_export AS
                       SELECT s.logical_source, s.display_name, s.expected_gap_sec, s.registered_at, s.user_id,
                              s.collection_started_on, s.retired_on, s.succeeds, s.external_id_kind, s.outage_target,
                              s.alert_after_days, s.started_on_from, s.acquisition, s.fetch_trigger, s.fetch_interval_sec,
                              s.started_on_basis, s.kind_id, k.name AS kind, s.st38_probe
                         FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id;"
                 for m in "${MIGS[@]}"; do cat "migrations/$m.sql"; echo; done
                 echo "SELECT 'st38-reapply-' || count(*) FROM information_schema.columns
                        WHERE table_schema = 'core' AND table_name = 'source_export' AND column_name = 'st38_probe';"
                 echo "ROLLBACK;"; } | psql 2>&1 || true)
case "$st38_reapply" in
  *"ERROR:"*) echo "  NG 当て直しが落ちた（$(grep -m1 'ERROR:' <<<"$st38_reapply")）"; fail=1 ;;
  *"st38-reapply-1"*) echo "  OK 足した列を持ったまま、全部の版を当て直せた" ;;
  *) echo "  NG 当て直した後の読み出しに足した列が無い"; fail=1 ;;
esac
