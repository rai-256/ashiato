# 整合の確認 — 扉 34 の「鍵の控えは手元の USB と拠点外の 2 か所」を、issue #681 で「手元の USB 1 本と紙の合言葉」に替えた（2027-01-01）

- 基準: `2a34f8e9c29063399cbdfdb0d81d3863fd5442c1`..`3a1cb76dca7b318d8c86af60b2a10cefd72f8fae`

1 つの決まりの訂正なので、作った会話が「2 か所」「拠点外」「控え」「USB」で全文を当たった（`openspec/changes/archive/`・`docs/audit/`・`docs/briefs/` は経緯として除いた）。

- 指摘: なし（見つけた所は、同じ変更の中で直した。無くした時の PC の更新の説明が `docs/collector-setup.md` と正典 distribution に反していたのは、別の席のレビューが見つけて直した）

## 直したもの

- `docs/release.md` §2: 控えの置き方と、無くした時の扱い
- `docs/production-prep.md` の「C-01 の署名鍵の保管」・`openspec/specs/distribution/spec.md` の導出元: 置き換えの印
- `docs/decisions.md`: 本人の決定として 1 行

## 触らなくてよいと判断したもの

- `docs/stories/ST52.md`・`ST54.md`・`ST61.md`・`ST62.md`・`ST64.md` の扉 34 の写し: 要件の先頭の数行を機械が写した物で、続きは要件を見る形
- 拠点外へ送る記録のバックアップ（FR-68・FR-70）: 利用者の記録の話で、開発者の鍵の控えとは別。変えない
- 開発版の鍵の控え「USB に 1 部」: もともと 1 部
