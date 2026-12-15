# ST45 の前提

この Story の決定が依る、外の形式と既存の振る舞いの前提。問いを立てる前に確かめた段を書く。

| # | 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|---|
| P1 | 携帯の収集アプリは、動画の入れ物の `LOCATION`（ISO 6709）を読み、記録の解析した値に `lat` / `lon` として入れる | Q1（消した滞在の時間の動画の撮影位置を渡すか。`loss: exported`） | 収集アプリの試験を走らせる（`./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*MediaRecordTest*'` rc=0。review/deep.md R7 の席が走らせた） | 入れる。`video_record_has_duration_and_location` が `LOCATION` = `+35.6812+139.7671/` の動画で位置を持つ記録を作ることを確かめている | 既存のテスト材料（`collector-android/app/src/test/kotlin/dev/ashiato/collector/MediaRecordTest.kt:202-212`・`MediaMetaReader.kt:57`・`MediaRecord.kt:149`） | 4 |
| P2 | Google の書庫のマイアクティビティ・YouTube の項目は、原文に `locationInfos` を持つことがあり、URL にだけ座標を持つ項目はさらに多い | D の既定（座標を見つけた文字の欄の扱い）・欄の表（ST38） | ST38 の前提 P1 を読む（本物の書庫を数えた確認バッチ） | 有り。`locationInfos` を持つ項目 13 件、URL にだけ座標を持つ項目 約 1.5 万件 | 実物（`openspec/changes/st38-satellite-kind-approvals/premises.md` P1・`docs/audit/2026-10-12-st12-consistency.md` C1） | 5 |
| P3 | 文字の中の座標は、書き出し（ST33）が既に見つけられる形（URL の `@` と `!3d!4d`・`ll=`・`q=` の符号化した区切り・度分秒・plus code・`#map=`・`lat=`/`lon=`）がある | D の既定（座標を見つけた文字の欄を欄ごと抜く。見つけ方は書き出しと同じ） | 書き出しの試験を読む（走らせていない） | 書き出しは消した時間の中で、これらの形を持つ記録を丸ごと除く。試験が形ごとにある | 既存のテスト材料（`crates/server/src/export_file_tests.rs:1382-1410`）。書き出しは記録が座標を持つかを判定するだけで、欄を抜く関数は無い（`export/excluded.rs:377-411`） | 2 |
| P4 | 本文ごと消した記録も `content_hash` の列は残る（同じ内容の再送を断るため） | D の既定（読んだ台帳に記録の識別子と内容のハッシュを残す。ハッシュは消した後の記録に新しい手がかりを足さない） | 移行を読む | 残る。本文ごと消す更新は `content_hash` を変えないことを条件にしている | 既存のコード（`migrations/202610240500_record_purge.sql:142`） | 2 |
| P5 | 読み出しの記録（ST28）は衛星の求めを、衛星と資格情報の 1 本の番号つきで残す | D の既定（読んだ台帳にも資格情報の 1 本を残す）・申し送り st29 R1 | 正典の spec を読む | 残す（「読書ログ」の 2 本のうち 1 本の番号を持つ行の Scenario） | 正典（`openspec/changes/archive/2026-12-01-st42-satellite-api-contract/specs/data-sensitivity/spec.md:45-48`） | 2 |
| P6 | 書庫から入る位置への「出さない」の印と削除の印は、格納の直後の別のまとまりで付く（格納と同じまとまりではない） | D の既定（門は記録の印の列に加えて、有効な印の時間帯と消した時間帯にも照らす） | ST24 の design と要件を読む | 別のまとまり。印が付く前に読むと、印の無い位置が読める隙間がある | 既存の文書（`openspec/changes/st24-withhold-from-satellites/design.md` D20（仮）・`docs/requirements.md` FR-52 の★ 2026-10-23「書庫は格納の後」）。削除の印の分は既存コードで隙間を確かめた（`crates/server/src/archive/worker.rs:2644-2664`・`stay_store.rs:1026`） | 3 |

- P1 は、失われるもの（`loss: exported`）のある Q1 の土台。収集アプリの試験が位置を持つ動画の記録を作るので 4 にした。実物の端末で撮った動画の `LOCATION` は ST09 の確認バッチの範囲で、ここでは確かめていない（外れても、抜く欄が空なだけで外へは出ない）。
- P3 は 2 で止めた（読んだだけ）。失われるもの（`loss`）のある Q4 の案は「見つけ方は書き出しと同じ」を前提にするが、見つけ方の取りこぼしはどの案でも同じで、案の間の違いを作らない。下流が書き出しの試験を走らせ、欄を抜く関数の試験を同じ材料で置く。書き出しの見つけ方に無い座標の書き方は、どの案でも見落とす（座標の見つけ方を広げるのは、書き出しと同じ置き場を直す別の作業）。
- P4〜P6 は問いの選択肢の失い方には効かない。どれも厳しい側に倒す既定の理由で、外れても抜く・照らす範囲が広すぎるだけになる。2 のまま止めた。
- 台帳の量（review/deep.md R6）は数えていない。本人の DB の論理ソースごとの件数は下流が 1 回数える（defaults.md C18）。
