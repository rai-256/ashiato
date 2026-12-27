-- 本番の様子（件数・日時・種別）だけを読む役割 ashiato_status（issue #620）。インストーラが、DB `ashiato` に
-- 管理者で入って、役割を整える回（初回・走らせ直し・更新・repair）ごとに流す。何度流しても同じ形になる。
-- 読める物は schema `status` の集計の view だけ（移行 202612271200_status_views）。記録の表には何も渡さない。
-- 合言葉は環境変数から取り込む（引数に出さない）。
\getenv status_pw STATUS_PW
SELECT 'CREATE ROLE ashiato_status LOGIN' WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'ashiato_status') \gexec
-- 役割は自分の合言葉と既定値を自分で変えられる（PostgreSQL に止める口が無い）ので、流すたびに全部を戻す
ALTER ROLE ashiato_status RESET ALL;
SELECT format('ALTER ROLE ashiato_status IN DATABASE %I RESET ALL', current_database()) \gexec
SELECT format('ALTER ROLE ashiato_status LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS NOINHERIT CONNECTION LIMIT 2 PASSWORD %L', :'status_pw') \gexec
ALTER ROLE ashiato_status SET default_transaction_read_only = on;
ALTER ROLE ashiato_status SET statement_timeout = '5s';
ALTER ROLE ashiato_status SET lock_timeout = '1s';
ALTER ROLE ashiato_status SET idle_in_transaction_session_timeout = '10s';
SELECT format('REVOKE %I FROM ashiato_status', r.rolname) FROM pg_auth_members m JOIN pg_roles r ON r.oid = m.roleid WHERE m.member = 'ashiato_status'::regrole \gexec
-- この DB で役割が持つ物と、名指しで渡された権限を無くす
DROP OWNED BY ashiato_status;
-- 既定で誰にでも通る書き込みを外す。大きなオブジェクトは、ほかの役割が 1 つでも作ると、表の所有者の
-- `pg_dump`（更新の前の退避）が読めずに落ちる。サーバは大きなオブジェクトを使わない。
-- **template1 には当てない**（新しい DB でも外れていると、更新の戻しの `pg_restore` が同じ REVOKE を流せずに落ちる）
REVOKE EXECUTE ON FUNCTION pg_catalog.lo_creat(integer), pg_catalog.lo_create(oid), pg_catalog.lo_from_bytea(oid, bytea) FROM PUBLIC;
SELECT format('GRANT TEMPORARY ON DATABASE %I TO ashiato_app', current_database()) \gexec
SELECT format('REVOKE TEMPORARY ON DATABASE %I FROM PUBLIC', current_database()) \gexec
-- 記録の無い DB にも入れない。入れると上の絞りの外で物を作れ、template1 に作った物は次に作る DB へ写る。
-- つなぐのは表の所有者（更新の戻しで DB を作る）だけ。写しを取る役割の複製の接続は、DB の権限を見ない
GRANT CONNECT ON DATABASE postgres TO ashiato_owner;
REVOKE CONNECT ON DATABASE postgres, template1 FROM PUBLIC;
