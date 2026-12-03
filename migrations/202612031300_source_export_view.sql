-- ST38 D11: 書き出し用に、論理ソースの行へ種類の名前（kind）を引き直した読み出し。
-- 番号の列 kind_id だけでは、書き出しを読む側が種類の表と突き合わせないと名前が分からない。
--
-- 列は名指しする（`s.*` にしない。review/code.md R9）。`s.*` は作った時点の列に固まるうえ、
-- 後の版が core.source に列を足した後でこの版を当て直すと、`kind` の位置がずれて CREATE OR REPLACE が落ちる。
-- 名指しなら当て直しは同じ定義になり、列を足す版は末尾へ足すだけの CREATE OR REPLACE で済む。
-- **core.source に列を足す・型を変える・消す版は、この読み出しも作り直す**（足すなら末尾に足す。型を変える・消すなら
-- 先にこの読み出しを外してから作り直す。読み出しが列を指している間は ALTER が落ちる）。足し忘れは書き出しの
-- `missing_view_columns`（export.rs の SOURCE_COLUMNS と突き合わせる）が試験で落とす。
CREATE OR REPLACE VIEW core.source_export AS
SELECT s.logical_source, s.display_name, s.expected_gap_sec, s.registered_at, s.user_id,
       s.collection_started_on, s.retired_on, s.succeeds, s.external_id_kind, s.outage_target,
       s.alert_after_days, s.started_on_from, s.acquisition, s.fetch_trigger, s.fetch_interval_sec,
       s.started_on_basis, s.kind_id, k.name AS kind
  FROM core.source s
  JOIN core.data_kind k ON k.id = s.kind_id;
