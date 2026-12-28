# 整合の確認 — FR-59・FR-60 と FR-58 の ★ 2026-12-02 の最後の文を、CH48 で正典 satellite-platform に置き換えた（2026-12-20）

- 基準: `4e30a228edadc4a5576d36be2fff2fc1d921d033`..`e3cba834a0026e0fe2ca821d69cfaf424acae0c0`

基準の base は `git rev-parse 4e30a228e` の値（依頼に添えられた `4e30a228e96d4a9b8ff4dcd2b4f2f47ea3c04ec5` は存在しない commit で、`req_impact.py` が `[skip]` を返した）。
読んだのは head `e3cba834a` の内容。監査の途中で作業木に未 commit の用語の置き換え（「口」→ API／エンドポイント、「道」→ URL パス）が入ったので、要求名は置き換え後の名前で引く。
置き換えそのものが逐語の引用を壊した箇所は C9 に分けた（基準の範囲の外）。

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base 4e30a228edadc4a5576d36be2fff2fc1d921d033`（改訂した要件 3 件・扉 0 項）:

- FR-58（改訂）: `docs/changes/CH48.md:17,28,57`・`docs/handoff/ST26.md:5`・`docs/handoff/ST27.md:22,24,53`・`docs/stories/INDEX.md:50`・`docs/stories/stories.json:612`・`docs/ui-direction.md:20`・`openspec/changes/ch48-st27-ai-as-satellite/`（`design.md:30`・`proposal.md:11,27`・`specs/satellite-platform/spec.md:36`）
- FR-59（改訂）: `docs/brief.md:56`・`docs/changes/CH12.md:296`・`docs/changes/CH48.md:17,25,38,57`・`docs/handoff/ST27.md:10,12,24,45,53`・`docs/stories/INDEX.md:51`・`docs/stories/stories.json:633`・ch48（`deep.md:7`・`design.md:27,32,41`・`lane-verdict.json:16`・`lane.json:3`・`proposal.md:9,10,27`・`specs/satellite-platform/spec.md:8,36`）
- FR-60（改訂）: `docs/brief.md:56`・`docs/changes/CH48.md:17,25,38,57`・`docs/handoff/ST27.md:45,53`・`docs/production-prep.md:196`・`docs/stories/INDEX.md:51`・`docs/stories/stories.json:634`・ch48（`deep.md:7`・`design.md:28,32,41`・`lane-verdict.json:16`・`lane.json:3`・`proposal.md:9,27`・`specs/satellite-platform/spec.md:8,10`）

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-58, FR-59, FR-60 —— この監査がその対象
- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂と関係しない）
- 検査 10（判断の日より新しい訂正）は何も出していない。FR-58 を satisfies に持つ ST26 の `judged` がこの改訂で 2026-12-20 に上がっている（C8）

ID を名指ししない食い違いは `grep -i mcp`・`grep A-01`・`grep ST27` で全文を当たった（`openspec/changes/archive/` と `docs/audit/` は経緯として除いた）。

## 1. 改訂後の要件と、ほかの文書

## C1. 旧要件の §2 の記号の表（A-01「MCP サーバ…S-01 内」）・FR-77 の ★・NFR-14 に置き換えの印が無く、「本体に MCP サーバがある」という約束が有効なまま残る
- 重大度: 中
- 文書: docs/requirements.md:110
- 要件: A-01, P-xx, FR-77, NFR-14
- 根拠: requirements.md:110「| A-01 | AI の問い合わせ口 | MCP サーバ。AI からの問い合わせ口 | 自宅 PC（S-01 内） |」・:111「| P-xx | … AI も A-01 を通る衛星の 1 つ |」・:946「MCP（A-01）は S-01 の中で動くが、AI そのものは MCP の向こうの別プロセスなので」（FR-77 の ★ 2026-10-11）・:1649（NFR-14）「(b) が低いなら渡し方（A-01）の問題と切り分ける」。どれにも CH48 の印が無い。requirements.md:13「置き換えの印の無い項目は、引き続き有効な約束として読む」、:22「§2 のほかの項（記号と呼び名の表・…）は引き続き有効」。CH48 の ADDED「本体は AI の問い合わせの API を持たず、衛星向けの API に語で探すエンドポイントを持たない」:「本体（サーバ）に、AI のための問い合わせの API（MCP のサーバなど）を持たせない」。FR-59 に印を置いた見出し「#### AI 経路（A-01）」（:902）の記号そのものが表で「S-01 内の MCP サーバ」と定義されたまま。呼び名「AI の問い合わせ口」は深掘りの問い・GO 資料で記号の代わりに出る（:113）ので、ST27 の GO で本体の部品として示されうる
- 直すところ: requirements（:110・:111・:946・:1649 に CH48 の置き換えの印を置く。A-01 を「本体の外の AI の衛星」に読み替えるか、記号を廃するかを書く）
- 機械: 安く捕まえられる（`req_impact.py` が、置き換えた項目の見出しにある記号（`A-01`）をほかの印の無い項目と §2 の表から探して出す）
- 行き先: requirements: §2 の記号の表の直後（A-01・P-xx）・FR-77 の ★・NFR-14 に CH48 の置き換えの印を置き、A-01 を本体の外の AI の衛星と読むと書いた

## C2. 正典 satellite-platform の注記が「MCP（A-01。ST27）の向こうの AI が使う」のままで、CH48 が同じ capability に足す要求と並ぶ
- 重大度: 中
- 文書: openspec/specs/satellite-platform/spec.md:21
- 要件: FR-59, PERM-14
- 根拠: satellite-platform/spec.md:21（「衛星の登録簿を持ち、「外部 AI」と「ローカル AI」が最初から登録されている」の導出元の注記）「2 つの AI は承認の最初の表（FR-88。ST38）の宛先で、MCP（A-01。ST27）の向こうの AI が使う」。CH48 の ADDED（archive で同じ spec に入る）「本体は AI の問い合わせの API を持たず、…」。design.md D1「軽い路 `same` は正典を `MODIFIED` / `REMOVED` / `RENAMED` で変えられない（`ADDED` だけ）」で、この注記は直せない。archive の後、同じ capability に「A-01 の MCP の向こう」と「本体に MCP を持たない」が並ぶ
- 直すところ: その文書（ST27 の上流の spec で、この要求を MODIFIED にして注記を「本体の外の AI の衛星」に直す。CH48 の handoff ST27 に宿題として足す）か、leave（注記は SHALL ではなく導出元の説明なので、C1 の印で A-01 の意味が変わったと読めれば足りる）
- 機械: 安く捕まえられる（置き換えた FR の見出しの記号（`A-01`）と `MCP` を、正典の本文と注記から探す）
- 行き先: handoff ST27: 「正典の注記の手入れ」に足した（ST27 の上流で MODIFIED にするときに注記を直す。SHALL は変わらない）

## C3. CH48 の要求は AI の衛星とほかの衛星の違いを 3 つ「だけ」と言い切るが、正典とコードには 4 つ目（最初の AI の 2 つは外せない）がある
- 重大度: 中
- 文書: openspec/changes/ch48-st27-ai-as-satellite/specs/satellite-platform/spec.md:6
- 要件: FR-59, FR-60, PERM-8
- 根拠: CH48 の ADDED「外部 AI とローカル AI は、ほかの衛星と同じ衛星向けの API・承認・台帳で記録を読む」:6「2 つの AI がほかの衛星と違うのは、最初から登録されていること・最初の承認を持つこと・宣言のエンドポイントを使えないこと（…）だけとする」。正典 satellite-platform「資格情報を 1 本ずつ取り消せ、衛星を外すとその衛星の資格情報が全部止まる」の Scenario :237「最初の AI の 2 つは外せない」「どちらの求めも 409 で断られ」、「設定画面に「衛星と資格情報」の節があり、…」:1094「最初から登録されている 2 つ以外の小節に「外す」を置き」。コード: `crates/server/src/satellite_admin.rs:336-345`（`builtin` なら `SatelliteError::Builtin` の 409）。承認の側も `crates/server/src/approvals.rs:614-615`（最初の 2 つは宣言なしに全種類を読むと宣言したものとみなす。正典 data-sensitivity「外部 AI とローカル AI は、最初の承認を 1 回だけ持つ」）。2 本の SHALL を archive の後に並べると、「だけ」が外せないことと食い違う。CH48 の Scenario は読む口だけを試すので、試験では割れない
- 直すところ: その文書（CH48 の spec :6 の列挙に「外せないこと」を足すか、「だけ」を「読み口・承認・台帳の扱いでは」に絞る。archive の前なので ADDED の本文を直せる）
- 機械: できない（「だけ」で閉じた列挙を、ほかの Requirement と突き合わせる道具は無い）
- 行き先: docs: CH48 の spec の列挙を「読み出しの API・承認・台帳の扱いでは」に絞り、登録の側の違い（外せないこと）は既存の要求を名指した

## C4. 正典 data-sensitivity の注記 2 つが、ST27 が本体に別の「AI の経路（MCP のツール）」を作る前提で書かれている
- 重大度: 低
- 文書: openspec/specs/data-sensitivity/spec.md:1096
- 要件: FR-59, FR-60, PERM-12
- 根拠: data-sensitivity/spec.md:1096（「外部 AI とローカル AI は、最初の承認を 1 回だけ持つ」の注記）「外部 AI に最初から承認した種類は、AI の経路（ST27）と読み出しの口（ST45）ができた時点で外へ出る」・:1881（★ CH38）「後の AI の経路（ST27 の MCP のツール）も同じ関数を通す（`docs/handoff/ST27.md`）」。CH48 の ADDED「本体は AI の問い合わせの API を持たず、…」は、AI の衛星が本体の外から衛星向けの API で読むとする。本体の側の経路は ST45 で既にあり、「ST27 の MCP のツール」は本体には作られない。`docs/handoff/ST27.md` の CH48 の節（C4 の読み替え）は直したが、正典の注記はそのまま
- 直すところ: その文書（ST27 の上流か次に data-sensitivity を MODIFIED にする change で注記を直す）か、leave（注記は SHALL ではなく、handoff の読み替えで足りる）
- 機械: 安く捕まえられる（C2 と同じ。`MCP` を正典から探す）
- 行き先: handoff ST27: C2 と同じ「正典の注記の手入れ」に足した

## C5. 健康データの権限の状態が外部 AI へ出るかの確かめ（st11 R3）は「ST27 の経路ができた後」が引き金だが、CH48 の形では経路はもうある
- 重大度: 中
- 文書: docs/handoff/ST38.md:82
- 要件: FR-88, FR-102, PERM-12
- 根拠: docs/handoff/ST38.md:82「「稼働状況」は外部 AI に承認済み（FR-88）なので、許可の状態（…）も外部 AI へ出る。ST27 の経路ができた後に、出る内容が意図したものかを確かめること（spec-review R3）」。docs/handoff/ST27.md の CH48 の節「残る宿題（ST27 の上流で決める）: … ST38 の st11 R3（健康データの権限の状態が外部 AI へ出る）」。CH48 の ADDED は、AI の衛星が衛星向けの API（`GET /satellite/v1/records`）で読むとする。いまの本体ではその口が外部 AI の資格情報に開いている（`crates/server/src/st45_read_tests.rs:694-721` の外部 AI・ローカル AI の試験）。`c01-health-permission` は種類 `operation`（`migrations/202612031200_satellite_kinds.sql:100`）で、外部 AI に最初から承認済み（同 :261）。資格情報は画面で今も発行できる（ST29）。「経路ができた後に確かめる」の「後」は CH48 の前提ではもう過ぎていて、ST27 の上流より前に本人が外部 AI の資格情報を発行して AI につなぐと、確かめる前に出る（出た分は戻らない。PERM-12）
- 直すところ: 凍結した Story への申し送り（`docs/handoff/ST27.md` の CH48 の節に、st11 R3 の確かめは「経路ができた後」ではなく「本人が外部 AI の資格情報を AI に渡す前」で、ST27 の GO で本人に示すと書く）
- 機械: できない
- 行き先: handoff ST27: 確かめる時を「外部 AI の資格情報を AI に渡す前」と書き、ST27 の GO で本人に示す

## C6. ST29 R8（MCP クライアントが固定の Bearer を付けられるか）の前提が CH48 で変わったのに、申し送りは元の問いのまま残す
- 重大度: 低
- 文書: docs/handoff/ST27.md:12
- 要件: FR-59, PERM-14
- 根拠: docs/handoff/ST27.md:12「使う MCP クライアントが、手元の網の中の HTTP の MCP（A-01）に固定の Bearer を付けられるかは確かめていない」。CH48 の節「残る宿題（…）: … ST29 R8（使う MCP クライアントが固定の Bearer を付けられるか）」。CH48 の ADDED では、本体に HTTP の MCP（A-01）は無く、資格情報を `/satellite/v1/…` に付けるのは本体の外の AI の衛星。AI のクライアントが Bearer を付けるかは、AI の衛星の形（GO で本人が決める）次第で問いにならないこともある。C3・C4 は読み替えを書いたが、R8 は読み替えていない
- 直すところ: 凍結した Story への申し送り（`docs/handoff/ST27.md` の CH48 の節で、R8 を「AI の衛星が資格情報をどこに持ち、どう `/satellite/v1` に付けるか」に読み替える）
- 機械: できない
- 行き先: handoff ST27: R8 を「AI の衛星が資格情報をどこに持ち、どう `/satellite/v1/…` に付けるか」に読み替えた

## C7. ADR「ashiato は衛星アプリの基盤が主で、AI は衛星の 1 つとする」は AI の接続を「未決」のまま採用の状態で残る
- 重大度: 低
- 文書: docs/adr/202610080000-foundation-for-satellites.md:17
- 要件: FR-59
- 根拠: ADR :17「AI の接続を MCP にするか直接のアクセスにするかは未決とする」、状態「採用」。docs/brief.md:56（2026-12-10 本人）「本体には AI の問い合わせ機能（MCP など）を持たせない」、CH48 の ADDED「本体は AI の問い合わせの API を持たず、…」。docs/adr/README.md:14「決定が後で変わったら、元の ADR は消さない。状態を「置き換え済み（→ 後継のファイル名）」にし、新しい ADR を足す」。「本体に AI の口を持たない」は ST27・ST26・satellite-platform をまたぐ判断で、design.md の D1 にしか書かれていない
- 直すところ: その文書（新しい ADR を足して元を「置き換え済み」にするか、元の ADR の「影響」に CH48 と brief の決定を指す 1 行を足す）か、leave（未決が決まったのは決定の変更ではなく、正典と brief が正本）
- 機械: できない
- 行き先: leave: ADR の「AI の接続を MCP にするか直接のアクセスにするかは未決」は、本体に持たないことは決まったが AI の衛星のつなぎ方は ST27 の GO で決めるので、まだ未決のまま正しい。本体に持たない決定の正本はブリーフ（2026-12-10）と正典 satellite-platform。ST27 が AI の衛星の形を決めたときに ADR を足すかを ST27 の上流が見る

## C8. stories.json の ST26 の `judged` が 2026-12-02 から 2026-12-20 に上がったが、proposal・design は ST26 を変えないとだけ書く
- 重大度: 低
- 文書: docs/stories/stories.json:627
- 要件: FR-58
- 根拠: base との差（中身で比べた）: ST26 で変わったのは `judged`（"2026-12-02" → "2026-12-20"）だけ。proposal.md「変えないもの: …ST26・ST36」、design.md D3「`judged` を 2026-12-20 にする」は ST27 の項で、ST26 には触れない。ST26 は FR-58 を satisfies に持ち、FR-58 の ★ の最後の文が置き換わった。ST26 の題・価値・完了の判定は AI に触れないので見直した結果としては正しいが、見直した記録が無く、検査 10（判断より新しい訂正）が ST26 を出さなくなった理由が文書から辿れない
- 直すところ: その文書（design.md D3 に「ST26 は FR-58 の改訂で題・価値・完了の判定を見直し、変えずに `judged` を上げた」を足す）か、leave
- 機械: 安く捕まえられる（`judged` だけが変わった Story を、変更の記録の名指しと突き合わせる）
- 行き先: docs: design D3 に、ST26 の題・価値・完了の判定を見直して変えず、judged だけを上げたことを書いた

## C9. 作業木の用語の置き換え（基準の後・未 commit）が逐語の引用を 2 か所書き換え、正典の要求名と旧要件の文が引けなくなった
- 重大度: 中
- 文書: openspec/changes/ch48-st27-ai-as-satellite/specs/satellite-platform/spec.md:6
- 要件: FR-58, FR-59
- 根拠: 作業木の spec.md:6「宣言のエンドポイントを使えないこと（「衛星は自分の資格情報で読む種類と書く種類を宣言でき、宣言のエンドポイントは衛星向けの契約に載る」）」。正典の要求名は satellite-platform/spec.md:1022「衛星は自分の資格情報で読む種類と書く種類を宣言でき、宣言の口は衛星向けの契約に載る」で、引用の名前の Requirement はどこにも無い。作業木の design.md:30「FR-58 の ★ 2026-12-02 の最後の文（「AI の衛星の MCP のエンドポイントに語の検索を出すかは … ST27 の深掘りで決める」）」。旧要件 requirements.md:898 は「AI の衛星の MCP の口（FR-59。…）に語の検索を出すかは」。ほかの 「」 の引用（`data-sensitivity` の 3 つの要求名・CH48 自身の 2 つの要求名・tasks.md の Scenario 6 本）は、作業木で正典か CH48 の spec にあることを確かめた
- 直すところ: その文書（2 か所の引用を元の語に戻す。用語の置き換えから、「」 の逐語の引用を外す）
- 機械: 安く捕まえられる（spec の本文の「」で名指した要求名が、正典か同じ change の spec の `### Requirement:` にあるかを見る）
- 行き先: docs: spec の要求名の引用（宣言の口）と design の FR-58 の ★ の引用を元の字面に戻した

## 2. 文書とコード

指摘なし。CH48 が「いまの本体がすでにそう振る舞っている」とした事実は下の「確かめたもの」のとおりコードと契約で確かめた。C3 のコードの側（外せない 409）は C3 に含めた。

## 確かめたもの（指摘なし）

- サーバに MCP を扱うコードは無い: `crates/server/src` で `mcp` に当たるのは `export_file_tests.rs:57` の base64 の中の偶然の並びだけ
- `GET|POST /mcp` は 2xx にならない: `crates/server/src/lib.rs:5254` の `web_assets::fallback` は画面の表に無い道を 404 で返す（`web_assets.rs:49-55`。SPA の index.html への落とし込みは無い）。`/satellite/v1/mcp` は `lib.rs:5425` の `satellite_api::unmatched`（`satellite_api.rs:158-167`）が 404 で返す
- 衛星向けの契約 `docs/satellite-api/v1/openapi.json`: `info.version` は `1.3`、パスは `me`・`declaration`（GET・PUT）・`records`・`stay-places`・`place-periods` の 5 つ。`mcp`・`search` を含むパスは無く、クエリパラメータは `kind`・`from`・`to`・`cursor` だけ（`q`・`query`・`search`・`text`・`word` は無い）。内部の契約 `docs/openapi.json`（51 パス）にも `mcp`・`search` のパスと、その名前のクエリパラメータは無い
- 最初の承認: 外部 AI は `location` を持ち（`migrations/202612031200_satellite_kinds.sql:261`、正典 data-sensitivity :1092）、ローカル AI は `subjective` を持つ（同 :1093）。CH48 の Scenario の GIVEN と合う
- 読み出しの台帳の列: `core.satellite_read_request` に `satellite_id`・`credential_id`・`kind_id`・`result`（`ok` を含む）・`returned`（`migrations/202611201000_satellite_read_ledger.sql:6-22`）と `endpoint`（既定 `/satellite/v1/records`。`202612081000_satellite_read_ledger_endpoint.sql`）、`core.satellite_read_record` が記録 1 件ごとの行。CH48 の Scenario「AI の衛星が読んだ記録は、ほかの衛星と同じ台帳に残る」の THEN と合う
- AI の資格情報の宣言は 409（`builtin_satellite`）: `approvals.rs:158`・`satellite_api.rs:343`、正典 satellite-platform :1027
- 外部 AI・ローカル AI が衛星向けの API で読む既存の試験: `crates/server/src/st45_read_tests.rs:694-721`（`w.builtin("ashiato.ai-external")` など）
- 正典の要求名の引用（head）: CH48 の spec が引く `data-sensitivity` の「衛星には、読む承認のある種類の記録だけを返す」「「出さない」の印のある記録・消した記録は衛星に返さない」「衛星が読んだ記録を、読み出しの記録とは別の追記のみの台帳に残す」「外部 AI とローカル AI は、最初の承認を 1 回だけ持つ」「記録 1 件に「衛星に出さない」の印を付ける API がある」は正典に 1 つずつある
- ST27 の requires は `[ST45]`、ST36 の requires は `[ST26]` のまま。ST26・ST27 を requires に持つ Story は ST36（ST26）だけで、ST27 に積む Story は無い。stories.json の中身で変わったのは ST26 の `judged`（C8）と ST27 の題・価値・壊してはいけないもの・完了の判定・requires・`judged` だけ（3328 行の差は字下げの付け直し）
- 旧要件の置き換えの印（head）が名指す 2 つの要求名は、head の CH48 の spec の `### Requirement:` と一字一句合う。作業木でも、置き換え後の名前で requirements.md・ST27.md・handoff・INDEX の引用がそろっている（古い名前の引用は残っていない）

## 未確認

- ST26 の `judged` を 2026-12-02 のままにしたとき、`check_chain.py` の検査 10 が ST26 を出したか（C8）。作業木を変えられないので走らせていない
- CH48 の Scenario 6 本はまだ試験が無い（`tasks.md` は未着手。`crates/server/src/ch48_ai_satellite_tests.rs` は無い）。上の「確かめたもの」はコードを読んだもので、試験で走らせてはいない
- `openspec validate ch48-st27-ai-as-satellite --strict` と `scripts/spec_merge.py dropped` は走らせていない
- 作業木の用語の置き換え（C9）が `docs/requirements.md` の FR-58・FR-59・FR-60 の印の行を書き換えたので、`consistency_triage.py` の鮮度（基準の head の後に変わった項目）がそれを改訂として数えるかは、commit の後に確かめる必要がある

## 触らなくてよいと判断したもの

走っている change（印だけ。差し戻しを書かない）:

- `ch21-trial-use-before-verify`・`ch45-backup-controls-web`・`ch46-production-like-runtime-tests`・`ch47-vulns-nightly-vite-minimatch`・`st31-offsite-encrypted-copy`: `MCP`・`ST26`・`ST27`・`FR-59`・`FR-60`・`ai-access` のどれも名指さず、satellite-platform に delta を持たない。失われるもの: なし

改訂が変えないもの・経緯として残すもの:

- `docs/brief.md:56`「旧要件 FR-59・FR-60 と ST27 は、着手するときに change でこの形に直す」: CH48 がその「直す change」で、ブリーフと食い違わない（予定が済んだだけ）。ブリーフは本人の文書
- `docs/stories/INDEX.md:109` の `ai-access`（AI からの問い合わせ。ST27）の行: CH48 が INDEX の注記（:162-164）で残す理由（名前を変えられない・正典がまだ無い・ST27 の上流が決める）を書いている
- requirements.md:898 の ★ 2026-12-02 の「ST27 は ST26 を前提に持つ」: :900 の CH48 の印がその文を置き換えたと名指している。★ は経緯として残す決まり
- requirements.md:1489（PERM-14）「MCP の向こうのモデルが手元のものか外部のものかは、本体からは判定できない」: AI の衛星が MCP を使っても使わなくても、本体から判定できないことは変わらない
- `docs/stories/ST29.md:25,51`: archive 済みの Story の生成物で、FR-77・PERM-14 の逐語の引用。C1 で旧要件に印を置けば、次に作り直したときに引用に出る
- `docs/production-prep.md:196`・`docs/changes/CH12.md:150,296`: FR-60・ADR の当時の引用で、経緯の記録
- `docs/ui-direction.md:20`（S-4 検索に ST26・ST36、FR-58）と :26（ST27 は面を持たない）: 語で探すは本体の画面のままで、AI の衛星は本体の外なので面を持たないことも変わらない。AI の資格情報の発行は ST29 の S-7
- `docs/handoff/ST26.md:5`: 主観のひとことの置き場で、MCP と関係しない
- `docs/handoff/ST38.md:12`（検索・視聴の履歴を外部 AI に出すか）: 正典 data-sensitivity :1094 で「外部 AI に `search-watch` を承認しない」と決着している。C5 と違って、出る種類が決まっている
