# 整合の確認 — FR-50・FR-88・FR-100 を ST45 の深掘り第 1 回の答え（Q1・Q3・Q4。どれも推奨と同じ）で改訂した（2026-12-04）

- 基準: `38d7732f94ce76c67c3473e44a1e790b2e0e5942`..`8a6305b65fab0eb92ab2ed2179294ad975a34756`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base 38d7732f94ce76c67c3473e44a1e790b2e0e5942`（改訂した要件 3 件・扉 0 項）:

- FR-50（改訂）: `docs/changes/CH08.md:15,28`・`docs/handoff/ST12.md:19`・`ST22.md:10,14,16,18,48,75`・`ST23.md:34,48,50,83,85,114`・`ST33.md:17`・`ST45.md:15,17,20,24,25,28,30`・`ST47.md:5,7`・
  `docs/openapi.json:631`・`docs/production-prep.md:76,183`・`docs/stories/INDEX.md`（13 箇所）・`docs/stories/stories.json:514,1135`・`docs/ui-direction.md:21`・
  `openspec/changes/st24-withhold-from-satellites/`（base 3・specs 3・review/deep.md:26）・`st38-satellite-kind-approvals/premises.md:8`・`review/deep.md:41`・`st45-satellite-read-gate/`（deep-questions.json:26・deep.md:11,14,75・defaults.md:11,15・review/deep.md:9,51,70,119）・
  正典 `openspec/specs/` の browsing-views・data-durability・derived-records・desktop-collection・device-collection（1537, 2025）・external-ingestion・personal-entities・record-deletion・record-envelope・subjective-log
- FR-88（改訂）: `docs/handoff/ST17.md:9,16`・`ST27.md:28`・`ST38.md`（12 箇所）・`ST45.md:7,11,15,18,20,25,30,42`・`docs/stories/INDEX.md:62,147,465`・`stories.json:651,906`・
  `openspec/changes/st24-withhold-from-satellites/deep-questions.json:26`・`review/deep.md:8,9,47,50`・`st38-satellite-kind-approvals/`（deep-questions.json・deep.md:69・go.json・proposal.md:16,21,69・provisional-review.md:5・review/deep.md:11・review/spec.md:167,169,170,209・specs/data-sensitivity/spec.md:10,56,58,175,213）・
  `st45-satellite-read-gate/`（deep-questions.json:26,133,145・deep.md:37,40,76・review/deep.md:10,67,75,78,91）・正典 `device-collection/spec.md:1359,2218,2220,2303`・`satellite-platform/spec.md:21,106,193`
- FR-100（改訂）: `docs/discovery/RUN-20261117-ashiato-satellite-lookback.handoff.json:12,36,49`・`INDEX.md:69`・`stories.json:1078`・`st38…/review/deep.md:93`・`st45…/deep-questions.json:108`・`deep.md:32,77`・`defaults.md:17,20,22`・`review/deep.md:12`

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-100, FR-88（この監査がそれに当たる）
- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂とは関わらない）
- 検査 10（判断より新しい訂正）は何も出していない。改訂を実装する ST45 は change を持つので対象外で、FR-50 / FR-88 を satisfies に持つ ST22・ST38 は judged の後に改訂されたが出ていない（下の C3 はその穴に当たる）

走っている change（`openspec/changes/` の archive 以外）: `ch21-trial-use-before-verify`・`ch27-cross-spawn-upgrade`・`ch28-bundle-vcruntime140-1`・`st24-withhold-from-satellites`・`st30-daily-weekly-backup`・`st38-satellite-kind-approvals`・`st45-satellite-read-gate`。
このうち改訂が触れるのは `st38`（欄の表。C5・C6 に印）と `st45`（自身）。`st24` の spec は FR-50 を消す・印の導出元として名指すだけで、衛星への欄の抜き取りを述べない。ch21・ch27・ch28・st30 は 3 つの ID を名指していない。
失われるもの: なし —— 衛星の資格情報は内部の口で 403（`crates/server/src/lib.rs:1029`）、衛星向けの道は `/satellite/v1/me` だけ（`lib.rs:4630-4637`）で、記録を衛星に返す口はまだ無い。本人の答え（`deep-answers-1.txt`）は deep.md に写してあり、先読みの spec は無い。

## 1. 改訂後の要件と、ほかの文書

## C1. FR-50 の ★ 2026-12-04 は抜く欄を「撮影位置」と「題名・URL・ひとこと」に限って書き、本人が選んだ「どの記録からも・書き出しと同じ範囲」より狭い
- 重大度: 中
- 文書: docs/requirements.md:702
- 要件: FR-50, NFR-16
- 根拠: requirements.md:702「**衛星と AI への読み出しでは、消した滞在の時間に入る記録から、写真・画像・動画・スクリーンショットの撮影位置と、文字の欄（題名・URL・ひとこと）の中の座標の両方を抜いて渡す**」。本人が選んだ案の得（`deep-questions.json` Q1 の options[0].gain）「消した時間の居場所が、**どの記録からも**衛星に渡らない。**書き出しと同じ範囲になる**」。書き出しはソースを列挙せず、`NO_COORD_SOURCES` に無いソースをすべて緯度経度を持つとみなす（`crates/server/src/export/excluded.rs:103-121`、`has_coordinates_sql` :377-388）うえ、内容のどの深さの `lat`/`lon` などの名前の欄も拾う（:393-397）。このため書き出しは、場所の記録 `s01-place`（payload に場所の中心の緯度経度。`excluded.rs:139-140`。出来事の時刻は書いた時刻 —— `openspec/specs/personal-entities/spec.md:692`）や、まだ無い衛星が書くソース（ST39。名前が一覧に無いので持つ側）も消した時間から除く。FR-50 の文の列挙ではこれらは撮影位置でも文字の欄でもなく、場所や衛星の種類を承認した衛星には座標ごと渡る。deep.md:15 の「効く先」も 4 つの写真のソースと題名・URL・ひとことだけを名指す
- 直すところ: requirements（FR-50 の ★ の列挙を例示にし、「消した滞在の時間に入る記録の座標の欄（書き出しが緯度経度と読むもの）は、ソースを問わず抜く」の形にする）
- 機械: 安く捕まえられる（ST45 の試験で、登録簿の全論理ソースが「消した時間に座標を抜く側」か「座標を持たない側」のどちらかにあることを、書き出しの `COORD_SOURCES` / `NO_COORD_SOURCES` の突き合わせと同じ形で DB と照らす）
- 行き先: requirements（FR-50 の ★ 2026-12-04 を「座標をソースを問わず抜く」に書き直し、この監査を名指しした）

## C2. 「消した滞在の時間に入る」の時刻の読み方が、書き出しは幅（重なり）、FR-100 の新しい ★ は始まりの時刻で、衛星の抜き取りがどちらかを決めていない
- 重大度: 高
- 文書: docs/requirements.md:702
- 要件: FR-50, FR-100, NFR-16
- 根拠: requirements.md:702 は「消した滞在の時間に入る記録から…抜いて渡す」「見つけ方は書き出し（NFR-16）と同じ」—— 同じとするのは座標の見つけ方だけ。NFR-16（:1598）「「時間に入る」は**幅で読む（始まりが前でも、消した時間と重なれば除く）**」。同じ改訂で足した FR-100 の ★（:920）「**期間に入るかは、記録の始まりの時刻（出来事の時刻）が期間に入るかで決める**」。書き出しは前景のウィンドウ・ブラウザ履歴・主観・書庫の項目の幅を「次の記録まで」、動画の幅を `duration_ms` で読む（`excluded.rs:44-62`・:68-95）。10:00〜11:00 の滞在を消したとき、09:50 に始まり 10:20 まで前に出ていた地図の題名のウィンドウや、09:58 に始まる 5 分の動画は、書き出しからは除かれるが、FR-100 と同じ「始まり」で読めば衛星には座標ごと渡る（戻らない。PERM-12）。ST45 は FR-100 と FR-50 の抜き取りを同じ門で実装するので、隣の語の定義に引かれやすい
- 直すところ: requirements（FR-50 の ★ に「時間に入るかは書き出しと同じく幅で読む（始まりが前でも重なれば抜く）」と足す。FR-100 の「期間に入る」とは別の語であることを書く）
- 機械: 安く捕まえられる（ST45 の試験に「消した時間の前に始まり、幅が消した時間に重なる座標つきの記録は、座標の欄を抜いて返る」を 1 本置く。書き出しの `export_excluded_tests.rs` の幅の材料をそのまま使える）
- 行き先: requirements（FR-50 の ★ に「時間に入る」は書き出しと同じく幅で読むと書き、FR-100 の ★ に別の語だと書いた。本人が選んだ「書き出しと同じ範囲」の厳しい側で、失うものは無い）

## C3. ST45 の Story は FR-50・FR-88 の 2026-12-04 の条項を満たすのに、satisfies にも完了の判定にも INDEX の注記にも無い
- 重大度: 中
- 文書: docs/stories/stories.json:1074
- 要件: FR-50, FR-88, FR-100
- 根拠: stories.json:1076-1081 の satisfies は「FR-63, FR-100, PERM-13, PERM-15」。完了の判定（ST45.md の末尾）は「承認された種類で「出さない」の印の無い記録だけが、時刻の順に区切って返る」「承認されていない種類・印の付いた記録は、どの口からも衛星に返らない」で、記録は渡したまま欄を抜く（消した時間の座標・種類をまたぐ欄）ことを述べない。FR-50（本体 ST22、judged 2026-09-15）と FR-88（本体 ST38、judged 2026-10-17）の ★ 2026-12-04 は ST45 の深掘りの答えで、実装するのは ST45（deep.md:15・:40）。INDEX は ST09・ST23 では「**要件の側でも、satisfies に無い条項を STxx が満たす**」の表を置いた（`docs/stories/INDEX.md:458-465`・:481-483）が、ST45 には無い（`grep ST45 docs/stories/INDEX.md` は 7 行で、どれも条項の注記でない）。FR-100 の ★（期間は始まりの時刻）も完了の判定の「時刻の順に区切って」には出てこない
- 直すところ: requirements → stories（ST45 の完了の判定に「消した滞在の時間の座標と、承認していない種類の欄（写真の位置・URL や題名の座標）を抜いて渡す」を 1 行足し、judged を 2026-12-04 にする。INDEX に ST45 が満たす FR-50・FR-88 の条項の注記を置く）
- 機械: 安く捕まえられる（`check_chain.py` の検査 10 を、satisfies に無くても ★ が「STxx の深掘り」を名指す Story に広げる。いまは change のある Story を見ない —— 2026-11-23 の C2 と同じ穴）
- 行き先: stories（stories.json の ST45 の完了の判定に欄の抜き取りを 1 行足し judged を 2026-12-04 に、INDEX に ST45 が満たす FR-50・FR-88 の条項の表を置いた）

## C4. AI の経路（ST27）が、FR-50 の「衛星と AI への読み出し」の抜き取りと、FR-100 の期間の読み方を受けていない
- 重大度: 中
- 文書: docs/stories/stories.json:647
- 要件: FR-50, FR-60, FR-88, FR-100
- 根拠: requirements.md:702「**衛星と AI への読み出しでは**、…座標の両方を抜いて渡す」。ST27 の breaks（stories.json:647-649）「ST45 の読み出しの門（**承認されていない種類と「出さない」の印の付いた記録が MCP から出ないこと**）」、done（:651-653）「その資格情報の衛星に承認された種類で印の無い記録だけが返る」。`docs/handoff/ST27.md` に ST45 からの節は無い（節は C3・st29 R8・2026-12-02 C6・st38 の 4 つ）。ST45 の defaults.md C2 は「後の AI の MCP の道具（ST27）が同じ関数を通る」と置くが、ST27 の側にその前提が書かれていない。MCP の道具が 1 日の並びや滞在など内部の読み出しを流用すれば、欄の抜き取りを通らずに消した時間の座標が外部 AI へ出る。また FR-100 の ★（始まりの時刻）を MCP が流用すると、「その日に何があったか」に前の日に始まった滞在が入らない（内部の `GET /events` は重なりで返す —— `docs/handoff/ST39.md:34-37`）
- 直すところ: 凍結した Story への申し送り（`docs/handoff/ST27.md` に「MCP の道具は ST45 の門の関数を通す（承認・印・消した時間の座標・種類をまたぐ欄・台帳）。期間の読み方は FR-100 の ★ と同じか、MCP で別にするかを ST27 の上流で決める」を置く。ST45 の spec の段で書いてもよい）
- 機械: できない（申し送りの有無は ID で引けない）。安く捕まえられる: ST27 の試験で、MCP の道具の応答を ST45 の門の試験と同じ材料（消した時間の地図の URL・位置を承認していない衛星）で引く
- 行き先: handoff ST27（docs/handoff/ST27.md に「MCP の道具は ST45 の読み出しの門を通す」の節を置いた）

## C5. 【走っている change】ST38 の欄の表（`location` の行は `c03-*` だけ・計 32 行）と、FR-88 の ★ 2026-12-04（PC の URL・題名・ひとことの座標も位置）
- 重大度: 中
- 文書: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md:164
- 要件: FR-88
- 根拠: ST38 spec:164「欄の表に、次の 32 行を持たせる」・:170「`location` | `c03-myactivity-*`・`c03-youtube-*`・`c03-chrome-history`（それぞれに 3 行）」・:191 Scenario「`location` の `fields` は上の表の `location` の 9 行と**ちょうど一致する**」・:175 導出元「FR-88（★ 2026-10-11・2026-10-17）」。改訂後の FR-88（requirements.md:915）「位置を承認していない衛星には、PC の閲覧の URL・ウィンドウの題名・主観のひとことの中の座標も、書庫の閲覧…と同じく欄ごと抜いて渡す」。`GET /kinds` の `fields`（spec:8）は承認の画面の材料で、門の側の規則で持つと、画面に出る「位置に属する欄」と実際に抜く欄が割れる。ST45 の deep.md:40 は「表に PC と主観の行を足すか、門の側の規則で持つかは design で決める（`MODIFIED` で積む）」と宛てている。ST38 は main に移行も実装も無い（`migrations/` に `kind_field` が無い）ので、失われるものは無い
- 直すところ: leave（ST45 の design が決め、表に足すなら ST38 の delta に `MODIFIED` で積む。印だけ）
- 機械: 捕まえられた（ST45 の review/deep.md R4 が拾い、Q4 になった）
- 行き先: leave: ST45 の design が決め、表に足すなら ST38 の delta に MODIFIED で積む（deep.md Q4 の効く先）。ST38 は main に移行も実装も無く、失うものは無い

## C6. FR-88 の ★ 2026-12-04 は「欄ごと抜く」を ST38 の深掘り Q2 の扱いとするが、ST38 の決定と spec は「座標の部分」で、FR-88 には ST38 Q2 の ★ が無い
- 重大度: 低
- 文書: docs/requirements.md:915
- 要件: FR-88
- 根拠: requirements.md:915「書庫の閲覧（検索・視聴の履歴。ST38 の深掘り Q2）と同じく**欄ごと**抜いて渡す」。ST38 deep.md:14「答え: 居た位置も URL の座標も抜いて渡す」。ST38 spec:164「`*#coords` はどの文字列の欄でも、**その中にある座標の部分**（URL・題名・説明に入った緯度経度）」。「欄ごと」は ST45 の AI の既定（defaults.md C7「座標の部分だけでなく**欄ごと**抜く」）。また FR-88 の本文には ST38 Q2（書庫の項目の座標を位置の種類にする）を記録した ★ が無く、:898 の「当面『写真の位置』1 つだけ」は 12-04 の ★ まで直されていなかった
- 直すところ: requirements（:915 の「欄ごと」の出所を ST45 の C7 とし、ST38 Q2 は「書庫の閲覧の座標も位置として抜く」の出所として書き分ける）
- 機械: できない
- 行き先: requirements（FR-88 の ★ で「欄ごと」の出所を ST45 の C7、書庫の閲覧の座標を ST38 Q2 と書き分けた）

## C7. FR-88 の ★ 2026-12-04 の「いま効くのは」が主観を落としている
- 重大度: 低
- 文書: docs/requirements.md:916
- 要件: FR-88
- 根拠: requirements.md:916「いま効くのは、**ブラウザ履歴かウィンドウを承認し**、位置を承認していない衛星だけ」。同じ ★ の :915 は抜く対象に「主観のひとこと」を挙げる。主観を承認し位置を承認していない衛星にも効く（FR-88 の表で主観は外部 AI に未承認・ローカル AI に承認。どちらも位置を承認しているので 2 つの AI には効かない点は同じ）
- 直すところ: requirements（「ブラウザ履歴・ウィンドウ・主観のどれかを承認し」にする）
- 機械: できない
- 行き先: requirements（「ブラウザ履歴・ウィンドウ・主観のどれかを承認し」にした）

## 2. 文書とコード

## K1. FR-88 の ★ 2026-12-04 が挙げる PC の欄（閲覧の URL・ウィンドウの題名）は、PC の記録が持つ文字の欄の一部だけ
- 重大度: 高
- 文書: docs/requirements.md:915
- 要件: FR-88, FR-50
- 根拠: requirements.md:915「**PC の閲覧の URL・ウィンドウの題名**・主観のひとことの中の座標も…欄ごと抜いて渡す」。PC のブラウザ履歴（`c02-browser-history`）の記録は URL に加えてページの題名を持つ（`crates/collector-windows/src/history/contract.rs:57` `pub title: Option<String>`・:188 `p.title = v.url.as_ref().and(v.title.clone())`）。前景のウィンドウ（`c02-window`）の記録は題名に加えてアドレスバーの URL を持つ（`crates/collector-windows/src/engine.rs:564-565` `p.title = …; p.url = s.url.clone();`）。地図のページの題名は座標をそのまま持ちうる（書き出しの試験の度分秒の形 `export_file_tests.rs:1407`）。本人が選んだ案の得（Q4 options[0].gain）は「**入り口に依らず**、位置を承認していない衛星に座標が渡らない」。書き出しは記録の原文全体を探す（`excluded.rs:401-411`）ので題名も URL も拾う。文の列挙のまま実装すると、ブラウザ履歴の題名とウィンドウの URL の座標が、位置を承認していない衛星へ渡る。FR-50 の ★（:702）は「文字の欄（題名・URL・ひとこと）」とソースを分けずに書くので、この食い違いは FR-88 の側だけ
- 直すところ: requirements（:915 を「PC の閲覧とウィンドウの記録の文字の欄（題名・URL）・主観のひとこと」にする）
- 機械: 安く捕まえられる（ST45 の試験の材料を、`c02-browser-history` の `title` と `c02-window` の `url` に座標を入れた記録にも広げる）
- 行き先: requirements（FR-88 の ★ を「PC の閲覧とウィンドウの記録の文字の欄（題名・URL）」にした）

## K2. 「見つけ方は書き出しと同じ」と書くが、書き出しは文字の中の座標を原文だけで探し、衛星が受け取る解析した値の文字列は探していない
- 重大度: 中
- 文書: docs/requirements.md:702
- 要件: FR-50, FR-88
- 根拠: requirements.md:702「座標を見つけた文字の欄は欄ごと抜く。**見つけ方は書き出し（NFR-16）と同じ**」・:915「（見つけ方は書き出しと同じ）」。書き出しの判定 `has_coordinates_sql(source, payload, raw)`（`crates/server/src/export/excluded.rs:377-388`）は、解析した値（payload）には**欄の名前**の検査（:393-397。`lat`/`lon` などの名前）だけを当て、文字の中の座標の並びの検査（:401-411）は**原文（raw）だけ**に当てる。記録単位の判定で、欄ごとに当てる関数は無い（ST45 premises P3「欄を抜く関数は無い」）。ST45 は原文を衛星に渡さず解析した値を渡す（defaults.md C9）ので、書き出しの判定をそのまま使うと、解析した値の `title`・`url`・ひとことの文字列は座標の並びを探されずに渡る
- 直すところ: requirements（「見つけ方は書き出しと同じ」を「書き出しが原文に当てる座標の形を、渡す欄の文字列ごとに当てる」にする）
- 機械: 安く捕まえられる（ST45 の試験で、原文でなく解析した値の文字列にだけ座標を持つ記録を材料にする）
- 行き先: requirements（FR-50・FR-88 の ★ に「座標の形は書き出しが原文に当てるものと同じにし、渡す欄の文字列ごとに当てる」と書いた）

## 未確認

- FR-88 の ★ 2026-12-04「外部 AI とローカル AI は位置を最初から承認している」: ST38 の移行（承認の行）が main に無い（`migrations/` に `satellite_approval` も `kind_field` も無い）ので、コードでは確かめていない。FR-88 の表（requirements.md:882）と ST38 spec の「外部 AI とローカル AI は、最初の承認を 1 回だけ持つ」の文だけで読んだ
- FR-100 の ★ の「変えるのは新しい版（FR-95）」: 衛星が記録を読む口がまだ無く、版 1 の契約（`satellite_api::SatelliteApiDoc`）に記録の口が載っていないので照合していない
- C1 の場所の記録: 場所は過去の居た所から本人が名前を付けて作り、出来事の時刻は押した時刻（personal-entities spec:1386-1395）。消した滞在の時間に場所の記録を書く頻度は数えていない
- K1 の地図のページの題名に座標が入る件数（PC の Chrome の履歴・ウィンドウ）は数えていない
- ST45 premises P1（収集アプリが動画の `LOCATION` を `lat`/`lon` に入れる）の gradle の試験は走らせ直していない

## 触らなくてよいと判断したもの

確かめて食い違わなかったもの:

- FR-50 の ★ 2026-12-04「書き出しはソースを問わず除いている」: `NO_COORD_SOURCES` に無いソースは緯度経度を持つとみなす（`excluded.rs:103-121`・:377-388）とおり
- FR-50 の ★ 2026-12-04「消した滞在の時間に入り削除の印が付かない記録（動画・スクリーンショット・PC のウィンドウの題名・PC と書庫の閲覧の URL・主観のひとこと）」: 本文ごと消す連鎖の組は滞在・書庫の位置・書庫の項目（位置の欄を持つもの）・位置だけ（`crates/server/src/deletion.rs:743-750`）。正典 `data-durability/spec.md:239` も同じ
- 正典 `device-collection/spec.md:2026`「衛星と AI の読み出しで渡さないことは、その門を作る Story が受ける（`docs/handoff/ST45.md`）」は改訂後も成り立つ（範囲が広がっただけ）
- 正典の Scenario のテストの印: `scripts/check_scenarios.py .` は `scenarios: OK`（warn は spec に無い印だけで、この改訂と関わらない）
- 衛星の資格情報で記録が出る経路がまだ無いこと: 内部の口は `authorize` が衛星を 403（`lib.rs:1029-1031`）、衛星向けの道は `/satellite/v1/me` と断りの受け口だけ（`lib.rs:4630-4637`）

走っている change が受けるもの（印だけ）:

- `st24-withhold-from-satellites` の specs（personal-entities・record-envelope・subjective-log）の FR-50 は、消す・本文の消去・印の導出元で、衛星への欄の抜き取りを述べない
- `st45-satellite-read-gate` の defaults.md C8（「文字の欄の座標をどこまで抜くかは Q1 の答えで決める」）は、Q1 の答えが deep.md に写してあり、spec の段が D に写す

経緯・申し送りで、本文ではないもの:

- `docs/handoff/ST45.md:13-30`（st09 C2・R3。「写真と画像」「FR-50 の★ の「写真と画像」を「写真と画像と動画」に直すかは、ST45 の上流…で本人に見せる」）: Q1 で閉じた。ST45 の deep.md:11-17 が答えを持つ
- `docs/handoff/ST45.md:43`（「ST38 の深掘り Q2 の推奨。答えで変わる」）と `docs/handoff/ST38.md:40`（「FR-88 の★は…当面『写真の位置』1 つだけ」）: 申し送りを書いた時点の要件の引用
- requirements.md:898-899（FR-88 の ★ 2026-10-11「当面『写真の位置』1 つだけ」）と :699-700（FR-50 の ★ 2026-10-17「写真と画像の撮影位置は渡さない」）: どちらも直下の ★ 2026-12-04 が「改める」「訂正」で名指して置き換えた経緯
- `docs/handoff/ST39.md:80-85`（st45 R9。記録の封筒）: 欄の名前と型の話で、抜き取りの範囲の改訂とは関わらない
- Q2（読んだ台帳を書き出しに入れる）は要件の本文を変えない（deep.md:79 のとおり）
