-- ST38 D11: 書き出し用に、論理ソースの行へ種類の名前（kind）を引き直した読み出し。
-- 番号の列 kind_id だけでは、書き出しを読む側が種類の表と突き合わせないと名前が分からない。
CREATE OR REPLACE VIEW core.source_export AS
SELECT s.*, k.name AS kind
  FROM core.source s
  JOIN core.data_kind k ON k.id = s.kind_id;
