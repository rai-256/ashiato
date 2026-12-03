# ST24 deep-questions の独立検査

対象: `openspec/changes/st24-withhold-from-satellites/deep-questions.json`（Q1〜Q3）・`defaults.md`（C1〜C11）・`premises.md`・`proto.html`。
手順 1〜5 は問いの一覧を見る前に Story・要件・扉・コードから組み、そのあとで一覧と突き合わせた。

## 手順ごとの記録

- 手順 1（要件どうしの衝突）: PERM-2 / PERM-9 / PERM-15 / FR-60 / FR-88 / NFR-16 / 扉 #15 を突き合わせた。印と書き込み時の感度の二重（C1 で解決）、書き出し（C9）、本人の画面（C9）に衝突は無い。
  ただし FR-88 の最初の承認の表（`docs/requirements.md:877-893`）が Q1 の「どれくらい困るか」と合わない（R4）
- 手順 2（扉 #15 の幅）: 「記録ごとには『出さない』の印だけ」に対し、C11 の時間帯の印は記録の外へ広がるが、厳しい側で失うものが無いので C でよい。幅が残るのは「時間帯の中のどの記録か」で、Q1 がこれを問うている。範囲の語「位置」の幅は R1
- 手順 3（新たに立つ一方通行）: 列の型（C1: 付けた時刻、空なら印なし）・鍵（`content_hash` と畳む鍵に印は入らない）・台帳（C2）は失うものが無い。
  外へ出るのは ST45 の後で、範囲の漏れ方は R1・R2・R3、D-01 の写しは R8
- 手順 4（日常）: 1 日の画面の印の見せ方は Q3。外すときの確認の文の中身は R7
- 手順 5（既存コード）: grep に加え、主観の錠を使い捨ての Postgres で実行した（R5）。いまの読み出しで感度で絞る口は無い（`grep -rn sensitivity crates/server/src web/src`）ので「既にある記録は印なしで読む」に反するコードは無い
- 手順 6（過去の取りこぼし）: 当てはまったのは「本文ごと消す範囲から漏れて、消した場面の座標が DB の本文に残る（2 件）」（R1）、「削除が届かない D-01 の写し」「削除した記録を別の DB の写しが保持する」（R8）、「既存コードの振る舞いを確かめずに置いた」（R5）。
  「時計が狂う・戻る」は印の時刻がサーバの `now()` だけで順序の判定に使わないので該当なし。「初回・大量の場合」は印の付け外しが 1 件か 1 時間帯なので該当なし
- 手順 7（族）: Q1 の族「印を付けた時間帯の中の、ほかの記録の扱い」に兄弟の抜けがある（R1・R2）。C3 の族「親の印に従うもの」にも抜けがある（R3）
- 手順 8（前提）: `premises.md` は「外の形式に依る決定なし」。問いの決定は repo の中の要件とコードに依る、で合っている（確かさの段の付け違いは無い）。repo の中の事実の読み違いは R4・R5
- 不要・分類違い: 該当なし。Q1 は `loss: exported`（ST45 の後に出た分は戻らない）が名付けられており、失わない側（その時間のすべて）に本人の目的（QS の答え）を削る代償があるので A でよい。Q2 は B で推奨がある。Q3 は `visual` で proto と draft がある

## R1. Q1 の「その時間の位置の記録」が、書庫の位置・位置の欄を持つ書庫の項目・写真と動画の位置・URL と題名の座標を含むかを決めていない
- 成果物: openspec/changes/st24-withhold-from-satellites/deep-questions.json
- 根拠: `crates/server/src/deletion.rs:743-750`（ST22/ST23 の「その時間の位置」は 4 組 —— 滞在・書庫の位置 `archive::LOCATION_SOURCES`・位置の欄を見る書庫の項目 `item_sources`・`c01-location` と滞在の基準のソース）/ docs/requirements.md:1589「書庫の位置・写真の位置・生きている滞在の前の版が同じ場面の緯度経度を持つ」・:1592「URL や題名の中に書かれた座標も緯度経度に数える」/ docs/requirements.md:890（写真の位置はローカル AI に最初から承認）/ `python3 scripts/upstream_misses.py report` の族「本文ごと消す範囲から漏れて、消した場面の座標が DB の本文に残る（2 件）」
- kind: irreversible
- loss: exported
- 提案: Q1 の推奨「滞在とその時間の位置」が何を指すかを選択肢の中で列挙する（`c01-location` だけか、ST22 の削除と同じ 4 組か）。写真・動画の位置（FR-50 では滞在を消しても写真は残すと本人が決めたもの）は削除と別の判断になるので、Q1 の選択肢に足すか、別の A の問いにする。Q1 の family にも兄弟として載せる
- 処置: escalated —— Q1。「その時間の位置」を ST22 の消す範囲と同じ 4 組と context に列挙し、案 1 の名前に入れた。写真・動画は案 3 に含め、族に兄弟として載せた

## R2. 時間帯の印（C11）が、作り直しで印の時間帯より広がった滞在の、広がった部分の位置と、案 3 のときに後から届く位置以外の記録を決めていない
- 成果物: openspec/changes/st24-withhold-from-satellites/defaults.md
- 根拠: defaults.md C11「作り直しでその時間帯と少しでも重なる滞在に印を付ける」「時間帯に後から届いた位置の記録にも印を付けて入れる（Q1 で位置にも付くとき）」/ openspec/specs/derived-records/spec.md:211・:293（統合で滞在が印の範囲より長くなる）/ deep-questions.json Q1 の family（「後から届いた位置の記録」だけを挙げる）
- kind: irreversible
- loss: exported
- 提案: C11 に 2 行足す: (1) 統合で印の時間帯より長くなった滞在は丸ごと印ありになるが、広がった部分の位置にも印を付けるか（厳しい側は「付ける」）、(2) Q1 で「その時間の記録すべて」を選んだとき、後から届く PC・携帯・気分の記録にも印を付けて入れる。Q1 の family にもこの 2 つを兄弟として載せる
- 処置: escalated —— Q1 の族に載せ、既定は defaults.md C11。広がった部分の位置にも付ける・広げた種類は後から届いたものにも付ける、の 2 行を足した。Q1 の族にも載せた

## R3. 「親の印に従う」の族（C3）に、文字起こし（`core.text_extraction`）と写真の原本（`core.media_original`）が無い
- 成果物: openspec/changes/st24-withhold-from-satellites/defaults.md
- 根拠: migrations/202610181200_media_capture.sql:77-86（`text_extraction` は `event_id` で記録を指す別の表で、本文 `text` を持つ）・:53-60（`media_original` は記録ではなく `(user_id, sha256)` が鍵で、同じ原本を複数の記録が指しうる）/ defaults.md C3（履歴の版と消去の台帳だけ）/ docs/requirements.md:1294（スクリーンショット・写真はローカル AI に最初から承認）
- kind: technical
- loss: exported
- 提案: C3 に「文字起こしは親の記録の印に従う」「写真の原本は、それを指す記録のどれかに印があれば印ありとして扱う（C4 と同じ厳しい側）」を足し、ST45 への申し送り（C10）に読み出しの口がこの 2 つも束ねることを書く
- 処置: escalated —— Q1 の族に載せ、既定は defaults.md C3・C10。文字起こしは親の印、写真の原本は指す記録のどれかに印があれば印あり。ST45 への申し送りに書く

## R4. Q1 の案 1・案 2 の「どれくらい困るか」が、最初から承認されている種類を「未定」と書き、URL と題名に座標が入ることを否定している
- 成果物: openspec/changes/st24-withhold-from-satellites/deep-questions.json
- 根拠: docs/requirements.md:877-893（FR-88 の表: 外部 AI とローカル AI にアプリ利用・ウィンドウ（題名）・ブラウザ履歴（URL）・位置を最初から承認、ローカル AI に主観・写真の位置を最初から承認）/ Q1 案 1 の `harm.unknown`「どの衛星にどの種類を承認するかは未定（ST38）」・`harm.link`「場所とは直接結びつかない」/ docs/requirements.md:1592「URL や題名の中に書かれた座標も緯度経度に数える」
- kind: premise
- 提案: 案 1 の `harm.when` を「ST45 の後、最初から承認されている外部 AI とローカル AI の衛星が読むとき」に、`unknown` から「未定（ST38）」を外して「本人が承認を取り消すかは未定」とする。`link` は「地図の URL や題名に座標や施設名があれば場所も分かる」に直す。案 2 の `harm.when` も同じく最初から位置が承認されていることを書く
- 処置: fixed deep-questions.json Q1 —— 案 1・案 2 の「どれくらい困るか」を、最初から承認されている外部 AI・ローカル AI（FR-88）と、URL・題名の座標に合わせて直した

## R5. Q2 の context と C5 の「主観の錠は削除の印と感度の列だけを通す」はコードと合わない。錠は凍結する列を並べた形で、新しい列は錠を変えずに通る
- 成果物: openspec/changes/st24-withhold-from-satellites/deep-questions.json
- 根拠: migrations/202610231200_event_end_time.sql:279-337（`core.reject_feeling_rewrite()` は列ごとに `IS DISTINCT FROM` で拒む形）/ migrations/202610141000_subjective_log.sql:148-155（門は `raw`・`payload`・`content_hash` だけを見る）/ 個人属性・場所・収集の錠も同じ形（migrations/202610231200_event_end_time.sql:211・:339、migrations/202610300030_contract_version.sql:94-115）/ 実行: 使い捨ての `postgres:16-alpine` に今の主観の錠と門を置き、`ALTER TABLE core.event ADD COLUMN withheld_at timestamptz` の後に主観の行へ `UPDATE … SET withheld_at = now()` → rc=0・印が付いた
- kind: premise
- 提案: C5 を「錠は列を並べて凍結する形なので、印の列は錠を変えずに通る。主観・個人属性・場所・収集の各 1 本の試験で、印の付け外しが通り、凍結した列が引き続き拒まれることを固定する」に直す。Q2 の context の同じ文も直す（「錠に通す」作業は無い）。申し送り `docs/handoff/ST24.md` の前提も同じ読み違いで、試験 1 本を置く指示だけが生きる
- 処置: fixed defaults.md C5・deep-questions.json Q2 の context —— 錠は変えずに通る。各種類 1 本の試験で付け外しと凍結を固定する

## R6. Q2 の選択肢がどれも、写真・動画・スクリーンショット・健康の記録に画面から印を付けられないことを書いていない
- 成果物: openspec/changes/st24-withhold-from-satellites/deep-questions.json
- 根拠: crates/server/src/day_records.rs:142-331（1 日の画面に出るソースは c01-app-usage・c02-window・c02-browser-history・c03-* だけで、`c01-photo` などは無い）/ docs/audit/2026-10-17-st09-consistency.md:20（写真を画面に見せる Story が無い）/ docs/requirements.md:1294（写真・スクリーンショットはローカル AI に最初から承認）
- kind: defer
- 提案: Q2 の `points` に「写真・動画・スクリーンショット・健康は、どの案でも画面に出ていないので印は API からだけ付けられる（画面を足す Story が付け外しも足す）」を 1 行足す。案 1 の `cost` にも同じことを書く
- 処置: fixed deep-questions.json Q2 —— points と案 1 の cost に、写真・動画・スクリーンショット・健康は API からだけと書いた

## R7. Q3 の外すときの文「今はまだ記録を読む衛星はありません」は ST45 で偽になり、付けるときに「既に読んだ衛星の写しは戻らない」を出すかが決まっていない
- 成果物: openspec/changes/st24-withhold-from-satellites/deep-questions.json
- 根拠: Q3 の `draft`「（今はまだ記録を読む衛星はありません）」/ docs/requirements.md の PERM-12（承認を取り消しても持ち出した写しは戻らない。承認の画面に表示）/ defaults.md C10（読み出しは ST45）
- kind: daily
- 提案: Q3 の `choices` に「付けるとき: 何も出さない（推奨）／『既に読んだ衛星の写しは戻りません』を確認なしで添える」を足す。「今はまだ…」の文を ST45 で外すことを C10 の申し送りに書く
- 処置: escalated —— Q3 の選べること・proto.html・defaults.md C10。「今はまだ…」を外し、付けるときの添え書きを選べることに足した（推奨は出さない）

## R8. D-01 を退避から戻すと、退避の後に付けた印と台帳が消え、その記録は印なしで衛星へ出る
- 成果物: openspec/changes/st24-withhold-from-satellites/defaults.md
- 根拠: defaults.md C1・C2（印も台帳も D-01 の中）/ openspec/specs/data-durability/spec.md:6（バックアップ ST30 / ST31・復元 ST32）・:956（更新の手順が退避から D-01 を戻す回がある）/ `python3 scripts/upstream_misses.py report` の族「削除が届かない D-01 の写し」「削除した記録を別の DB の写しが保持する」
- kind: defer
- loss: exported
- 提案: ST24 では C を 1 つ足し、退避から戻すと印の付け外しも退避の時点に戻ることを、バックアップと復元の Story（ST30〜ST32）と更新の手順への申し送りに書く（戻した後に印の台帳と照合するかどうかはそちらで問う）。更新の手順が止めている間に印を付ける口が開いていないことも、そこで確かめる
- 処置: escalated —— Q1 の族に載せ、既定は defaults.md C12（ST32 への申し送り）。復元を扱う Story の上流で、戻した後に印の台帳と照らすかを問う

