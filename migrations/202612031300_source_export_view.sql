-- ST38 D11: 書き出し用に、論理ソースの行へ種類の名前（kind）を引き直した読み出し。
-- 番号の列 kind_id だけでは、書き出しを読む側が種類の表と突き合わせないと名前が分からない。
--
-- 列は名指しする（`s.*` にしない。review/code.md R9）。`s.*` は作った時点の列に固まる。
-- **読み出しが無いときだけ作る**（review/code.md R27）。前からある版は全部を 2 回当てる（tools/check-immutable.sh・design D12）。
-- 後の版が末尾に列を足した後で、この版の 18 列の CREATE OR REPLACE を当て直すと、PostgreSQL は
-- 「読み出しの列は減らせない」の誤りで落とす。あるならこの版の形以上なので、何もしない。
-- **core.source に列を足す・型を変える・消す版は、この読み出しも作り直す**（docs/adr/202612040000-source-export-view-rebuild.md。
-- 足すなら末尾に足し、足した列がもう読み出しにあるときは何もしない。型を変える・消すなら先にこの読み出しを外してから作り直す。
-- 読み出しが列を指している間は ALTER が落ちる）。足し忘れは書き出しの `missing_view_columns`（export.rs の SOURCE_COLUMNS と
-- 突き合わせる）が試験で落とす。
DO $$
BEGIN
    IF to_regclass('core.source_export') IS NULL THEN
        CREATE VIEW core.source_export AS
        SELECT s.logical_source, s.display_name, s.expected_gap_sec, s.registered_at, s.user_id,
               s.collection_started_on, s.retired_on, s.succeeds, s.external_id_kind, s.outage_target,
               s.alert_after_days, s.started_on_from, s.acquisition, s.fetch_trigger, s.fetch_interval_sec,
               s.started_on_basis, s.kind_id, k.name AS kind
          FROM core.source s
          JOIN core.data_kind k ON k.id = s.kind_id;
    END IF;
END
$$;
