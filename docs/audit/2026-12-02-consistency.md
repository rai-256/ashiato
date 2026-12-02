# 整合の確認 — Discovery の引き渡し RUN-20261117-ashiato-satellite-lookback の取り込み（FR-58 の ★・§5 範囲外の 2 つの塊）（2026-12-02）

- 基準: `e91015bc8cccd06c34efa86bb6cfb72ce1cd6697`..`d8c615585585025131f131063faa81c67f006f54`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base e91015bc8`（改訂した要件 1 件・扉 0 項）:

- FR-58（改訂）: `docs/handoff/ST26.md:5`・`docs/stories/INDEX.md:50`・`docs/stories/stories.json:612`・`docs/ui-direction.md:20`

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-58（この監査がそれに当たる）
- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂と関係しない）
- 検査 10（判断の日より新しい訂正）は何も出していない。ST26 の `judged` を 2026-12-02 にしたため

`req_impact.py` は ID を名指ししない §5 範囲外の 2 つの塊（`docs/requirements.md:1706-1726`）を拾わない。下の C1〜C5・C8・C9 はそこから拾った。
§5 の 2 つの塊は引き渡しの `non_goals`・`revisit_when` と 1 字違わず一致する（機械で照合した）。

走っている change（`openspec/changes/` の archive 以外）は `ch21-trial-use-before-verify`・`ch27-cross-spawn-upgrade`・`st30-daily-weekly-backup`。
どれも検索・衛星向けの契約・記録の種類に触れず、新しい表も足さない（`st30-daily-weekly-backup/tasks.md:28`「移行を足さない・表を足さない」、`ch21-trial-use-before-verify/tasks.md:7`「`migrations/` に触れない」、CH27 は `web/package-lock.json` だけ）。
この改訂を受ける change は無い。失われるもの: なし。

## 1. 改訂後の要件と、ほかの文書

## C1. §5 に写した「私的データを外に出すこと（外部 AI …に渡さない）」が範囲を限らずに置かれ、外部 AI の衛星への最初の承認（PERM-3・FR-88）とぶつかる
- 重大度: 高
- 文書: docs/requirements.md:1717
- 要件: PERM-3, FR-88, FR-60, FR-59, FR-68
- 根拠: §5 範囲外の「作らないもの」に「私的データを外に出すこと（外部 AI・外部の文字起こしに渡さない。P-06）」（`docs/requirements.md:1717`）。
  一方 PERM-3 は「最初から登録された「外部 AI」と「ローカル AI」の 2 つの衛星に、収集した記録・派生させた記録・場所の種類の読み取りを、FR-88 の表のとおり承認した状態で始める」（`docs/requirements.md:1259`）、FR-88 の表は位置・滞在・場所・アプリ利用・ウィンドウ（題名）・ブラウザ履歴（URL）・健康を外部 AI に「承認」（`docs/requirements.md:877-883`）。
  正典 `openspec/specs/satellite-platform/spec.md:13` は「外部 AI」（`ashiato.ai-external`）を最初から登録し、`:21` で「承認の最初の表（FR-88。ST38）の宛先」とする。
  着手の順で次に来る ST38（`docs/stories/ST38.md:26` に FR-88 の表、`docs/handoff/ST38.md:8`「検索・視聴の履歴を、「外部 AI」の衛星に最初から承認するか」を問う申し送り）は、深掘りでこの §5 の行を「外部 AI には渡さない」と読める。
  拠点外へ暗号化した写しを送る FR-68（`docs/requirements.md:948`。ST31、2026-11-29 に本人が `now`）も字面では「外に出すこと」に当たる。
  引き渡しの中では見返しの衛星（第 1 弾）の範囲の非目標だが、§5 の見出しは「作らないもの（引き渡し RUN-…）」で、どの機能の範囲かを書いていない。上の ★（`:1706-1709`）も「衛星の基盤の側の境界として逐語のまま置く」と言うだけ
- 直すところ: requirements
- 機械: できない（意味の衝突。§5 の行が名指しする ID が無い）
- 行き先: requirements（§5 の引き渡しの塊の前の ★「読み方」に、範囲は見返しの衛星の第 1 弾で、PERM-3・FR-88 の最初の承認と FR-68 を変えないと書いた）

## C2. §5 の「今は作らない候補」に ST27（AI に聞く）・ST36（意味で探す）が入り、成功条件 2 の Story と範囲内の要件（FR-59・FR-60・NFR-14・FR-75）を範囲外のように読ませる
- 重大度: 中
- 文書: docs/requirements.md:1715
- 要件: FR-59, FR-60, NFR-14, FR-75
- 根拠: 「今は作らない候補: … AI に聞く（ST27、M14）・意味で探す（ST36、M15）…」（`docs/requirements.md:1715`。§5「範囲外（やらないこと）」の下）。
  ST27 の価値は「これが成功条件 2 そのもので」（`docs/stories/ST27.md` 価値）、NFR-14 は「6 か月ごとに … 実際に AI へ投げた答えを本人が 5 段階で採点する」（`docs/requirements.md:1493-1497`）。
  FR-59/FR-60（§3.1 コア機能）・FR-75（§3.3）は範囲内のまま、`docs/stories/INDEX.md` の ST27・ST36 の行も「Story の対象外」に入っていない。
  引き渡しの意図は「第 1 弾の見返しの衛星としては今は作らない」（Discovery の候補 M14・M15）で、§5 の「範囲外」に置くと製品の範囲から外したと読める。
  加えて再検討の条件「衛星を当面作らないと決めたとき（ST24 → ST45 も保留にする）」（`:1721`）は、ST27 の前提 ST45（`docs/stories/ST27.md:5`）も止め、成功条件 2 の判定を止める帰結を持つが、そのことはどこにも書かれていない
- 直すところ: requirements
- 機械: 安く捕まえられる（`check_chain.py` で、§5 範囲外の節に現れる `ST<NN>` のうち satisfies が §5 外の要件を持つものを warn にする）
- 行き先: requirements（同じ「読み方」に、ST27・ST36 は第 1 弾の衛星として作らない意味で FR-59・FR-60・NFR-14・FR-75 は範囲内のままと書いた）

## C3. §5 の「本体に新しい記録の種類・表を足すこと」が範囲を限らずに置かれ、引き渡しが先に通す読む鎖の ST45（別の台帳）とぶつかる
- 重大度: 中
- 文書: docs/requirements.md:1713
- 要件: PERM-13, PERM-2
- 根拠: 「本体に新しい記録の種類・表を足すこと（会話の取り込み・録音など。M24 は場面を確かめるまで足さない）」（`docs/requirements.md:1713`）。
  ST45 の完了の判定「衛星が読んだ記録は、どの衛星が・いつ・どの記録かが既存の読み出しの記録とは別の台帳に残る」（`docs/stories/ST45.md:69`・`docs/stories/stories.json:1095`。PERM-13 `docs/requirements.md:1335`）は本体に新しい台帳（表）を要る。
  同じ引き渡しの C-0117 は ST38 → ST24 → ST45 を先に通す（`:1707`）。ST24 の「出さない」の印（PERM-2）も本体の記録に持たせるもので、置き方次第で列か表を足す。
  後に控える ST34（健康 FR-73）・ST35（画面 FR-74）も新しい論理ソースを足す。括弧の「会話の取り込み・録音など」以外は範囲が書かれていない
- 直すところ: requirements
- 機械: できない
- 行き先: requirements（同じ「読み方」に、見返しのための新しい記録の種類のことで、PERM-13・PERM-2・ST34／ST35 の表は止めないと書いた）

## C4. §5 の「ST25 に前後の日へ移る口（M11）」は既にある —— 正典とコードが前の日・次の日へ移る口を持ち、再検討の条件の行き先「M11 へ」は中身が無い
- 重大度: 中
- 文書: docs/requirements.md:1715
- 要件: FR-56
- 根拠: 「今は作らない候補: … ST25 に前後の日へ移る口（M11）…」（`docs/requirements.md:1715`）、
  再検討の条件「ST25 で 3 日開く確かめで違いが挙がらなかったとき（M11 か M07 と比べ直して保留に下げる）」「1 日の画面は本体の改善で足りると答えたとき（M11 へ）」（`:1722-1723`）。
  正典 `openspec/specs/browsing-views/spec.md:345`「THE SYSTEM SHALL 1 日の画面から前の日と次の日へ移れるようにし、日付を直接指定できるようにする。」と `:358` の Scenario「前の日へ移ると前の日の滞在が出る」。
  コード `web/src/DayView.tsx:180-195` に `shiftDay(date, -1)` / `shiftDay(date, 1)` のボタンと日付の入力がある（ST25、archive `2026-10-13-st25-day-timeline`）。
  Discovery の側でも M11 の中身が揺れている: run の `work/integration.json` の M11 は「本体の 1 日の画面に、前の日・次の日へ移るボタンを足す」だが、同じファイルの M09 の代案では「M11 ST25 に去年の同じ日へ移る口を足す（本体）」。
  引き渡しは前提（ボタンが無い）を repo で確かめずに作られ、見返しの衛星を保留に下げるときの受け皿（M11）が空になっている
- 直すところ: requirements（★ の注記で M11 の前提が崩れていることを書く）と Discovery への申し送り
- 機械: できない
- 行き先: requirements（同じ「読み方」に、前後の日へ移る口は既にあり M11 の中身は Discovery で決め直すと書いた。Discovery へは本人への報告で返す）

## C5. 再検討の条件「衛星向けの契約（ST42）を締める前に」は、FR-58 の ★「ST42 で v1 を公開済み・入れるなら契約の版を上げる change」と食い違い、起きない条件になっている
- 重大度: 中
- 文書: docs/requirements.md:1726
- 要件: FR-58, FR-89, FR-103
- 根拠: 「衛星向けの契約（ST42）を締める前に、本人が検索の口を契約に入れると決めたとき」（`docs/requirements.md:1726`）と、
  「衛星向けの契約（FR-89。ST42 で v1 を公開済み）に検索の口は持たない。入れるなら契約の版を上げる change として本人が決める」（`:802-803`）。
  ST42 は archive 済み（`openspec/changes/archive/2026-12-01-st42-satellite-api-contract`）、`docs/satellite-api/versions.json` は版 1.0 を出している。
  版の規則は「口や欄を足したら小さい版を上げる」（`docs/satellite-api/README.md`）なので、締めた後でも足せる —— 条件の「締める前に」は前提が古い。
  着手の順の席は「要件の対象外の節の再検討の条件」を `revisit` の材料に読む（`.harness2/README.md:313`）ので、起きない条件が材料に残る
- 直すところ: requirements（★ の注記で、この行は ST42 の archive で「版を上げる change を本人が決めたとき」に読み替えると書く）
- 機械: 安く捕まえられる（§5 の再検討の条件が「ST<NN> を … 前に」と名指す Story が archive 済みなら warn）
- 行き先: requirements（同じ「読み方」に、ST42 の archive 後は「検索の口を足す版を上げる change を本人が決めたとき」と読み替えると書いた）

## C6. ST27（AI の 2 つの衛星への MCP）が ST26 を前提に持ち、「語で探すは衛星に移さない」と食い違うか読み分けが書かれていない
- 重大度: 中
- 文書: docs/stories/ST27.md:5
- 要件: FR-58, FR-59, FR-60
- 根拠: ST27「requires: [ST45, ST26]」（`docs/stories/ST27.md:5`・`docs/stories/stories.json:630` 以下）。
  FR-59 の ★「AI は衛星の 1 つとして扱い、つなぎ方はいったん MCP とする」（`docs/requirements.md:808`）。
  FR-58 の ★「語で探すは本体の画面に置き、衛星に移さない。衛星向けの契約（FR-89 …）に検索の口は持たない」（`:802`）。
  ST27 が ST26 を前提にする理由は Story・申し送り・正典のどこにも書かれておらず（質問セット QS-1〜QS-10 `:1513-1522` も語の検索を要さない）、
  前提の辺は「MCP の向こうの AI の衛星が語の検索を使う」と読める。★ は HTTP の契約（FR-89）を閉じただけで、MCP の口に検索を出すかを決めていない
- 直すところ: requirements（MCP の口が語の検索を持つかを ★ で決める）か、ST27 の requires から ST26 を外す
- 機械: できない
- 行き先: handoff ST27（`docs/handoff/ST27.md` に MCP の口に語の検索を出すか・requires から ST26 を外すかを申し送った。FR-58 の ★ にも ST27 の深掘りで決めると書いた）

## C7. FR-58 の ★「作る時期は … 読む鎖（ST38 → ST24 → ST45）の後にした」が着手の順に写っておらず、ST26 は「本人が選ぶまで」の hold のまま
- 重大度: 低
- 文書: docs/requirements.md:803
- 要件: FR-58
- 根拠: ★「作る時期は本人が選び、**読む鎖（ST38 → ST24 → ST45）の後**にした（2026-12-02）」（`docs/requirements.md:803`）と、
  ★「順は着手の順が持ち」（`:1707`）。着手の順の並び（`.git/hx/order/queue.json`、2026-12-01 22:56 作）は ST26 に
  `hold: 作る時期を本人が選ぶまで。Gate R M13（D-0112 …）` を付けたまま。方針メモ（`.git/hx/order/policy.md`）は 2026-12-02 に空にされ、ST26 についての人間の調整（`decisions.jsonl`）も無い。
  席は FR-58 の本文の ★ を材料に読まない（材料は Gate R と §5 の再検討の条件。`.harness2/README.md:311-313`）ので、読む鎖が終わっても hold は自動では外れない。
  ST26 の Story（`docs/stories/ST26.md`）は ★ を 2 行で切り（「…（続きは requirements.md）」）、時期の文は Story に写っていない
- 直すところ: その文書（着手の順: ST26 の時期を方針メモか hold の理由に写す）
- 機械: できない
- 行き先: docs（着手の順の方針メモ `.git/hx/order/policy.md` に「ST26 は読む鎖の後。ST45 が終わったら保留を解いてよい」を写した）

## C8. 引き渡しの受け入れの条件（確かめの基準を Story に写す）の宛先がこの repo から消えた
- 重大度: 低
- 文書: docs/requirements.md:1708
- 要件: —
- 根拠: 引き渡しの `acceptance`「本人の確かめの基準を、画面の中身を決める前に Story（完了の判定か前提）に写す: M22 は … ST25 で 3 日開き … M12 は本番の 2 週目に 1 週分の項目を紙に 15 分で書き出し …」（`docs/discovery/RUN-20261117-ashiato-satellite-lookback.handoff.json` の `acceptance` 6 項目め）と、`target`「ashiato2 の /requirements（Story の順の見直しと、見返しの衛星の Story の追加）」。
  ★「見返しの衛星 … は**別の repo で作る**」（`docs/requirements.md:1708`）で、この repo の Story にも §5 にも `acceptance` は写していない。
  再検討の条件（`:1722`・`:1724`）は「3 日開く確かめ」「2 週の紙」を前提にするが、その確かめを誰がいつ行うか（本番の開始は ST30 の後。引き渡しの `risks` 2 項目め）はこの repo のどこにも無い
- 直すところ: requirements（★ に、受け入れの条件の宛先の repo を 1 行書く）
- 機械: できない
- 行き先: requirements（同じ「読み方」に、画面と確かめの基準は見返しの衛星の repo の Story が持ち、この repo は基盤の側を ST24・ST38・ST45 が持つと書いた）

## C9. §5 と FR-58 の ★ が Discovery の内部の記号（M11・M07・M24・C-0116・D-0112・P-06 など）を定義なしで使う
- 重大度: 低
- 文書: docs/requirements.md:1712-1726
- 要件: FR-58
- 根拠: 「（M11 か M07 と比べ直して保留に下げる）」「C-0116 の順に戻す」「P-06」（`docs/requirements.md:1717`・`:1720`・`:1722`）、「C-0141（Gate R の M13、D-0112）」（`:801`）。
  M07・M01・P-06 の中身はこの repo のどこにも無く、Discovery の置き場（`harness.json` の `discovery.dir`）を開かないと引けない。C4 のとおり M11 は Discovery の中でも 2 通りに書かれている
- 直すところ: requirements
- 機械: 安く捕まえられる（requirements.md の `M\d{2}`・`P-\d{2}` が §1.3 にも用語にも無ければ warn）
- 行き先: requirements（同じ「読み方」に、M・C・D・P の記号は Discovery の台帳の番号で、写しと product-discovery の run で引くと書いた）

## C10. FR-58 の ★ が「衛星向けの契約」を FR-89 で名指す（契約そのものは FR-103）
- 重大度: 低
- 文書: docs/requirements.md:802
- 要件: FR-58, FR-89, FR-103
- 根拠: 「衛星向けの契約（FR-89。ST42 で v1 を公開済み）」（`docs/requirements.md:802`）。FR-89 は「衛星が使う API に版を付け …」（`:922`）、契約を公開するのは FR-103「衛星が使う API の契約（口・型・…）を … 公開する」（`:926`）
- 直すところ: requirements
- 機械: できない
- 行き先: requirements（FR-58 の ★ を「衛星向けの契約（FR-103。版は FR-89 …）」に直した）

## 2. 文書とコード

- 指摘: なし（確かめたものは下の「触らなくてよいと判断したもの」に置いた。C4 のコードの根拠は §1 に含めた）

## 未確認

- 見返しの衛星を作る「別の repo」が存在し、引き渡しの `acceptance`（架空のデータでの拒否・PERM-9・FR-100 だけで 1 日ぶん・LLM を使わない・確かめの基準）を受けているか（C8）。この repo からは見えない
- ST24 の「出さない」の印を列で持つか表で持つか（C3 の「置き方次第」）。ST24 の上流がまだ無い
- ST27 が ST26 を前提にした当時の理由（C6）。2026-10-11 の Story 分割の記録まで遡っていない

## 触らなくてよいと判断したもの（理由つき）

- 衛星向けの契約に検索の口が無いこと: `docs/satellite-api/v1/openapi.json` の `paths` は `GET /satellite/v1/me` の 1 本だけ。FR-58 の ★ のとおり
- 「ST42 で v1 を公開済み」: `openspec/changes/archive/2026-12-01-st42-satellite-api-contract` があり、`docs/satellite-api/versions.json` は `1.0`。ST42 の satisfies は FR-89・FR-95・FR-103
- 読む鎖が書く鎖に依らないこと: ST38 は ST29・ST42、ST24 は ST22、ST45 は ST38・ST24・ST42 を前提にし、ST37・ST39 を前提にしない（`docs/stories/stories.json`）。着手の順の並びも ST38・ST24・ST45 が ST37・ST39 より先（`queue.json`）で、C-0117 のとおり
- 正典の Scenario（`openspec/specs/`）: 検索を衛星や MCP に出す前提も、ST26 を早く作る前提も書かれていない（`browsing-views/spec.md:418` は ST26 が ST25 と同じ読み出しを使うと書くだけ）
- `docs/ui-direction.md:20`（S-4 検索は本体の画面、出所 ST26・ST36）・`docs/handoff/ST26.md`（主観の置き場）・`docs/stories/INDEX.md:50`: 改訂と食い違わない
- 「本体の 1 日の画面（ST25）を消す・置き換えること」: ST25 を消す・置き換える Story・change は無い
- ST26 の完了の判定が FR-58 の「文字抽出結果」を挙げないこと: 改訂の前からで、文字抽出は ST35（ST26 の前提でない）が作る。`judged` を 2026-12-02 にした判断の範囲
- ST26 の Story が ★ を 2 行で切ること自体: 生成の決まり（ほかの Story も同じ形）。時期が届かない帰結だけを C7 に置いた
