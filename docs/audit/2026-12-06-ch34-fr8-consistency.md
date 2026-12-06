# 整合の確認 — FR-8・NFR-7 を CH34 の深掘り第 1 回の答え（Q1 は推奨と違う側「保持の上限から外して、ずっと残す」）で改訂した（2026-12-06）

- 基準: `f87bdb6dc1aac865feb1b8ff1351df6aa7e03785`..`aceab4c1e78066b3a13c337076d76cdcb27c776b`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base f87bdb6dc1aac865feb1b8ff1351df6aa7e03785`（改訂した要件 2 件・扉 0 項）:

- FR-8（改訂）: `docs/handoff/ST56.md:10`・`docs/handoff/ST59.md:7`・`docs/stories/INDEX.md:28`・`docs/stories/stories.json:91,1210,1620`・
  `openspec/changes/ch34-collector-send-byte-limit/deep-questions.json:25,55`・`deep.md:23,24,25`・`defaults.md:19,34`・`design.md:148,154`・`review/deep.md:11`・`specs/device-collection/spec.md:105`・
  `openspec/specs/data-sensitivity/spec.md:831`・`openspec/specs/desktop-collection/spec.md:1017`・`openspec/specs/device-collection/spec.md:319,604,2380,2712,2715,2764,2767`
- NFR-7（改訂）: `docs/stories/INDEX.md:28,230`・`docs/stories/stories.json:93`・
  `openspec/changes/ch34-collector-send-byte-limit/base/desktop-collection.md:10,13`・`deep-questions.json:25,55`・`deep.md:25`・`defaults.md:19,23,34`・`design.md:114,148,154`・`premises.md:15`・`review/deep.md:8,11,67,68`・
  `specs/desktop-collection/spec.md:215,218`・`specs/device-collection/spec.md:105`・`openspec/specs/desktop-collection/spec.md:380,383,1015`・`openspec/specs/device-collection/spec.md:319,604`

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-8, NFR-7（この監査がそれに当たる）
- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂と関係しない）
- 検査 10（判断の日より新しい訂正）は出ない。FR-8・NFR-7 を満たす ST04 は archive 済み（`openspec/changes/archive/2026-09-17-st04-offline-retention`）

`req_impact.py` は FR-8 を名指さない FR-9（`docs/requirements.md:195`。同じ 90 日の破棄を IF/THEN で定める）と、
ブランチ `origin/docs/ch33-upstream` にだけある CH33（`docs/changes/CH33.md`・`openspec/changes/ch33-outbox-keep-until-storage-low/`）を出さない。C1・C2・C3 はそこから拾った。
製品ブリーフ `docs/brief.md` は `origin/main`（#442）にあり、この枝（merge-base `bdb471b19`）には無い。C5 はそれを読んだ。

走っている change（`openspec/changes/` の archive 以外）は `ch21-trial-use-before-verify`・`ch29-create-default-dirs`・`ch34-collector-send-byte-limit`・`st45-satellite-read-gate` の 4 本（`origin/main` にはほかに `ch32-keep-main-ci-runs`）。
FR-8・NFR-7 に触れるのは `ch34-collector-send-byte-limit` だけ。Q1 の答えは `deep-answers-1.txt` と `deep.md` に記録済みで、change の中の「90 日で捨てる」は次の段（`spec --answers Q1`）が書き直す。
**失われるもの: なし**（答えは記録にあり、uncaptured / discarded / exported / rewrite-all のどれにも当たらない）。change の中の食い違いは C8 に印だけを付ける。

## 1. 改訂後の要件と、ほかの文書

## C1. FR-9 の IF/THEN は改訂されず、送れない大きな記録も含めて「90 日を超えたら最も古い記録から破棄」のまま
- 重大度: 中
- 文書: docs/requirements.md:195
- 要件: FR-9, FR-8, NFR-7
- 根拠: FR-9（:195-196）「IF 端末内の保持が 90 日または 2 GB を超える THEN THE SYSTEM SHALL 最も古い記録から破棄し、破棄した期間と件数を稼働記録（FR-33）に残す」・(3)（:202）「上限の **7 日前に、端末で 1 回だけ知らせる**」。改訂後の FR-8（:193-194）「★ 2026-12-06 追加 … **1 件だけで S-01 の本文の上限を超えて断られる記録は、未送信に残し、90 日の側では捨てない**」・NFR-7（:1400）「… C-01 の記録には 90 日の側を掛けない（FR-8 の同日の追加）」。破棄を命じるのは FR-9 の SHALL で、FR-8 の ★ は FR-9 を名指さず、FR-9 には例外が無い。(3) の「上限の 7 日前」も、上限の無い記録が最も古いときに何を知らせるかを決めていない（下の K3）
- 直すところ: requirements（FR-9 に ★ 2026-12-06 を足し、90 日の側は FR-8 の同日の例外を除いてかかること、例外の記録は 7 日前の知らせの数えに入れないことを書く）
- 機械: 安く捕まえられる（`req_impact.py` が、改訂した ID と同じ節で同じ数値（ここでは「90 日」）を持つ他の項を「名指さない近い項」として出す）
- 行き先: requirements（FR-9 に ★ 2026-12-06 を足し、90 日の側の破棄・7 日前の知らせ・常駐の日数から「1 件だけで送れない記録」を外した）

## C2. CH33 は FR-8・FR-9・NFR-7 と、Q1 の答えが変える正典の Requirement を丸ごと置き換え（REMOVED）、CH34 はそれを重なりに挙げていない
- 重大度: 中
- 文書: openspec/changes/ch34-collector-send-byte-limit/design.md:163
- 要件: FR-8, FR-9, NFR-7
- 根拠: CH34 design D12（:163-166）「走っている change との重なり」は `st45`・`ch29`・`ch21` だけ。`origin/docs/ch33-upstream` の `docs/changes/CH33.md`「FR-8 の『端末に積んでから 90 日』と FR-9 の『90 日または 2 GB を超えたら捨てる』・7 日前に 1 回だけ鳴らす部分を、この change で置き換える。要件の該当項目の先頭に『→ CH<NN>（日付）で openspec/specs/… に置き換え』の 1 行を足し…（**★ は足さない**）」・完了の判定「要件の FR-8・FR-9・NFR-7・FR-125 の直前に『→ CH33（2026-12-05）で … に置き換え』の 1 行があり」。CH33 の `specs/device-collection/spec.md:1063`「REMOVED: 端末の未送信は、端末に積んでから 90 日かつ 2 GB を上限に保持する」・:1068「REMOVED: 上限が近づくと端末で知らせる」。
  Q1 の答えが変えるのはまさに正典 `openspec/specs/device-collection/spec.md:303-312` のその Requirement（「この上限を、**送れない理由を問わず** … 未送信の記録の全部にかける。IF 端末に積んでから 90 日を超えた記録がある THEN … 破棄する」）。
  (a) CH34 がこれを MODIFIED にすると、先に archive した側の後で、もう片方の MODIFIED / REMOVED が当たらない。今の CH34 のように ADDED の別 Requirement（change spec:99「今の保持の上限に任せる」）で例外を書くと、正典の :306 と矛盾したまま並ぶか、CH33 の後には無い規則（90 日・2 GB）を名指す Requirement が残る。
  (b) 改訂後の FR-8 ★「**2 GB の側は残る**」は CH33 の後は偽（CH33 は 2 GB を端末の空きの規則に替える）。
  (c) `docs/changes/CH34.md:35`「壊してはいけないもの」の「携帯の続けて送る規則…と、**保持の上限・83 日の知らせ**・破棄の報告」と :31「今の保持の上限（90 日・2 GB）より早く捨てない」は、CH33 が先に main に入ると、CH33 が消したものを守れと言う。
  (d) CH33 が後から FR-8 の先頭に「→ CH33」を足すと、FR-8・NFR-7 の ★ 2026-12-06 は置き換え済みの項の中に残る
- 直すところ: leave（`spec --answers Q1` で、design D12 に `ch33-outbox-keep-until-storage-low` を足し、どちらが先に archive しても成り立つ書き方 —— 例: 例外を「期限で捨てる規則がある間は、送らない印の記録に掛けない」として CH33 の後は空になる形 —— を選ぶ。`docs/changes/CH34.md` の「壊してはいけないもの」の 90 日・2 GB・83 日の行もそこで直す）
- 機械: 安く捕まえられる（走っている change どうしで、同じ正典の Requirement 名を MODIFIED / REMOVED に持つ組を出す。CH33 が別の枝にある間は、`git ls-tree origin/docs/*` まで見ないと捕まらない）
- 行き先: leave: `spec --answers Q1` で design D12 に CH33 を足し、どちらが先に archive しても成り立つ書き方にする。FR-8 の ★ は「端末の空きを守る側（今は 2 GB。CH33 が置き換えたらその規則）」に直した。CH34.md の「壊してはいけないもの」の 90 日・2 GB・83 日の行も spec の段で直す

## C3. 答えの「断られ続ける件数は CH33 Q6 のとおり知らせる」は、CH33 の規則が 413 の記録を数えないので成り立たない
- 重大度: 中
- 文書: docs/requirements.md:194
- 要件: FR-8
- 根拠: FR-8 ★ 2026-12-06（:194）「断られ続ける件数は本人に知らせる」・`deep.md:10`（補足の逐語）「断られ続ける記録は **CH33 Q6 のとおり**件数を知らせる」・:13「断られ続ける件数の知らせは CH33 Q6 の形に揃える」。CH33 の `specs/device-collection/spec.md:115-116`「S-01 が **1 件ごとの結果で**受理しなかったまま端末に積んでから 24 時間を超えた未送信の記録がある THEN … 『サーバが受け取らない記録が N 件あります』… **要求ごと断られた・届かなかった記録は N に数えない**」。413 は要求ごと断られる（CH34 spec:44「取り込み口が 413 … を返す THEN その束を 1 件も未送信から取り除かず」）ので、CH33 の N に入らない。2 MiB を超える 1 件は送られない（CH34 spec:48「1 件だけで取り込み口の本文の上限を超える THEN … 送らない印を付け」）ので、これも入らない。
  CH33 の「サーバに届いていません」も、ほかの記録が届いている間は「最後に届いた時」から数えるので鳴らない（CH33 spec:111-112）。残るのは CH34 の「常駐の通知の文言に『送れない大きな記録 n 件』」（CH34 spec:120。音は鳴らさない —— :124）だけで、CH33 Q6 の形（1 日 1 回・音つき）とは違う
- 直すところ: leave（`spec --answers Q1` で、CH34 の常駐の文言のままにするか、CH33 の「サーバが受け取らない記録」に送らない印の記録を足すかを決め、どちらかの change に書く。CH33 に足すなら CH33 への申し送り）
- 機械: できない
- 行き先: leave: 要件は「件数は本人に知らせる（形は CH34 の spec が決める）」に直し、CH33 Q6 の形を名指さなくした。どちらの change に知らせを置くかは `spec --answers Q1` で決める

## C4. 例外の範囲「1 件だけで S-01 の本文の上限を超えて断られる記録」が、CH34 の送らない印の 2 つの種類のどちらを指すか決まらない
- 重大度: 中
- 文書: docs/requirements.md:193
- 要件: FR-8, NFR-7
- 根拠: FR-8 ★（:193）「**1 件だけで S-01 の本文の上限を超えて断られる記録は**、未送信に残し、90 日の側では捨てない」・NFR-7 ★（:1400）同じ語。CH34 の送らない印は 2 種類（change spec:48「1 件だけの束が 413 で断られるか、1 件だけで取り込み口の本文の上限を超える」）:
  (i) 2,097,152 バイトを超える 1 件は**送らない**ので「断られる」ことが無い（spec:80-82「その記録を載せた要求は出ず」）。
  (ii) 1 件だけの束の 413 は、送る側が 2 MiB 以下と測った本文（spec:7）なので「S-01 の本文の上限を超えて」ではなく、中継などの小さな上限で起きる（design.md:170・:175、IMP-02）。
  文のとおり読むと、どちらにも当てはまらない。`docs/changes/CH34.md:31` は「1 件だけで本文の上限を超えて断られる」、`deep.md:11` は「1 件だけで本文の上限を超えて断られる記録」、答えの選択肢は「1 件でも送れない記録」（deep.md:5）で、語が揃っていない。(ii) を例外に含めると下の K1（起動で印が消える）に当たる
- 直すところ: requirements（FR-8・NFR-7 の ★ の語を、例外にする記録の種類で書き直す —— 例:「送らない印の付いた記録（1 件で取り込み口の本文の上限を超える・1 件だけの束で 413 になる）」）。`spec --answers Q1` で change の語をそれに揃える
- 機械: できない
- 行き先: requirements（FR-8・NFR-7 の ★ を「1 件だけで送れない記録（1 件で本文の上限を超えて送らないもの・1 件だけの束でも 413 のもの）」に直した。deep.md の読みも揃えた）

## C5. 製品ブリーフの規則では、change が旧要件の項目を変えるときは「→ CHxx」の 1 行で、★ を足さない
- 重大度: 低
- 文書: docs/requirements.md:193
- 要件: FR-8, NFR-7
- 根拠: `origin/main:docs/brief.md`「change が旧要件の項目を変えるときは、その項目の本文の先頭に 1 行『→ CHxx（日付）で openspec/specs/… に置き換え』を足す。新しい台帳は作らない」・「振る舞いの細部は、置き換えられていない旧要件の項目が引き続き正」。CH33 はこの形に従う（C2 の逐語）。CH34 は FR-8・NFR-7 に ★ 2026-12-06 を足し、本文は旧要件のまま正として残る。この枝は #442 より前から分かれており（merge-base `bdb471b19`）、`docs/brief.md` を持たない
- 直すところ: leave（今の ★ は、CH33 の置き換えまでの間の FR-8 の例外として読める。CH33 の Task 8.2 が FR-8・NFR-7 に「→ CH33」を足すときに ★ 2026-12-06 の扱いを決める）か requirements（★ を外し「→ CH34（2026-12-06）で openspec/specs/device-collection に置き換え」に替える）
- 機械: 安く捕まえられる（change の上流が要件の ★ を足したら、`docs/brief.md` の規則に当たると warn。ただしこの枝には brief が無い）
- 行き先: leave: この枝は brief より前に分かれている。今の ★ は CH33 の置き換えまでの FR-8 の例外として読め、CH33 が「→ CH33」を足すときに扱いを決める

## C6. ★ の出所「製品ブリーフ 2026-12-05 Q5」を repo の中で引けない
- 重大度: 低
- 文書: docs/requirements.md:193
- 要件: FR-8
- 根拠: FR-8 ★（:193）「製品ブリーフ 2026-12-05 **Q5**・CH33 と揃える」。`origin/main:docs/brief.md` に Q 番号は無く、該当は「数字の扱い」の表の行「携帯の未送信の保持 | 期限では捨てない。空きが本当に足りないときだけ捨て、早く繰り返し知らせる | 本人（2026-12-05。CH33）」。この枝には `docs/brief.md` も無い
- 直すところ: requirements（出所を「製品ブリーフ（`docs/brief.md`）の『数字の扱い』の携帯の未送信の保持」に）
- 機械: できない
- 行き先: requirements（FR-8 の ★ の出所を「製品ブリーフの『数字の扱い』の携帯の未送信の保持」に直した）

## C7. 「送れない理由を問わず／見ずに捨てる」と書く他の項が、例外を受けていない
- 重大度: 低
- 文書: docs/requirements.md:190
- 要件: FR-8, FR-106, FR-125
- 根拠: FR-8 本文の 2026-09-14 の ★（:190）「上限は送れない理由を問わずにかける」・FR-106（:1015）「C-01 の未送信は上限（FR-8 / FR-9）で送れない理由を見ずに捨てるので」・FR-125（:1148）「FR-8 は『上限は送れない理由を問わずにかける』と決めている」・正典 `openspec/specs/device-collection/spec.md:306`「この上限を、**送れない理由を問わず** … 未送信の記録の全部にかける」・`docs/handoff/ST56.md:10`。どれも 401・系統違い・契約の版で残した記録の話で、送らない印の記録ではないので、帰結は変わらない
- 直すところ: leave（例外は FR-8 の同じ項の ★ にあり、他の項の記録は例外に当たらない。正典 :306 は C2 の change が書き直す）
- 機械: できない
- 行き先: leave: 他の項の記録（401・系統違い・契約の版）は例外に当たらず帰結が変わらない。正典は change の spec が書き直す

## C8. 走っている change `ch34-collector-send-byte-limit` が Q1 の推奨（90 日で捨てる）のまま（印のみ。`spec --answers Q1` が直す）
- 重大度: 中
- 文書: openspec/changes/ch34-collector-send-byte-limit/specs/device-collection/spec.md:99
- 要件: FR-8, NFR-7, FR-9
- 根拠: change spec:99「携帯で 1 件でも送れない記録は、未送信に残し、今の保持の上限に任せる」・:102「今の保持の上限（端末に積んでから 90 日・合計 2 GB）を、ほかの未送信と同じにかける」・:108-116 の Scenario 2 本（89 日で残る・90 日で破棄の報告）・:124「83 日の知らせは今どおり鳴る」・:131-134。design D10（:145-154）・:149「83 日目の『上限が近づいた』知らせ（音つき 1 回）が今どおり鳴る」・Risks :173・:175。tasks.md:16・:18・8.1（:132-138）・9.1（:143「携帯は保持の上限に任せる」）。proposal.md:12・:21・:25。premises.md:15・:19。go.json（「携帯の未送信（90 日で捨てる）」など 20 か所以上）。`docs/changes/CH34.md` の完了の判定 6「1 件で送れない記録は未送信に残り **90 日で破棄の報告に載り**」。
  design D10 が挙げる「Q1 の答えが違えば直す場所」（:151-153）は、Risks :173・:175、spec:124 と design :149 の 83 日の知らせ、go.json、premises を挙げていない。直し方の「その行を上限の見回りから外す」（:154）は、下の K1〜K3 を受けていない
- 直すところ: leave（`spec --answers Q1` で、D10 の一覧に上の場所と K1〜K3 を足して直す。C2・C3・C4 の決め事もそこで受ける）
- 機械: 安く捕まえられる（`spec --answers` の後、change の中に `90 日で捨て`・`90 日を超えると破棄`・`83 日` が残っていないかを `rg` で 1 回）
- 行き先: leave: `spec --answers Q1` で、D10 の一覧に挙がった場所と K1〜K3 を含めて直す

## 2. 文書とコード

## K1. 送らない印はメモリだけで、起動の時点の上限の見回りが送る前に走るので、印で例外を決めると起動し直すたびに例外が消え、90 日を過ぎた記録が捨てられる
- 重大度: 高
- 文書: docs/requirements.md:193
- 要件: FR-8, NFR-7
- 根拠: FR-8 ★「1 件だけで … 断られる記録は、未送信に残し、90 日の側では捨てない」。CH34 change spec:51「THE SYSTEM SHALL 送らない印を**メモリだけに持ち**、携帯の収集アプリが起動し直した後は、1 件だけで 413 になったもの（取り込み口の本文の上限以下のもの）を再び送る」・design D9（:135）「印はメモリだけ」。コード: `collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt:485-486`「起動の時点で 1 度見回る … `maintain(force = true)`」は送信より前に `retention.enforce()`（:840）を呼び、`Retention.kt:64-66` は `now - it.enqAgeMs > p.maxAgeMs` の行を捨てる。起動の直後は印が空なので、印を見て 90 日の側を外す実装（D10 :154「その行を上限の見回りから外す」）では、90 日を過ぎた C4 の (ii) の記録は起動の見回りで捨てられる（再び送って 413 になる前に）。端末の再起動・アプリの更新のたびに起きる
- 直すところ: leave（`spec --answers Q1` で、例外を印でなく記録そのものから決める形 —— (i) は 1 件の本文のバイト数で見回りの場で判定できる。(ii) を含めるなら印を置き場に残す —— を change に書く）。C4 で (ii) を外すなら当たらない
- 機械: 安く捕まえられる（Ch34RetentionTest に「送らない印の記録を積んで 90 日を過ぎた後、`LocationService` を起動し直しても未送信に残る」の Robolectric の試験を 1 本足す）
- 行き先: leave: 要件は「起動し直しても、この扱いは変わらない」と書いた（FR-8 ★）。印を置き場に残すか記録から判定するかは `spec --answers Q1` で change に書く

## K2. 上限の見回りは先頭から「捨てる行」が続く間だけ捨てるので、例外の記録が先頭に居ると、その後ろの記録に 90 日の側が掛からなくなる
- 重大度: 中
- 文書: docs/requirements.md:193
- 要件: FR-8, FR-9
- 根拠: FR-8 ★ が 90 日の側を外すのは「1 件だけで … 断られる記録」だけで、ほかの未送信には 90 日の側が残る（FR-9:195）。コード: `Retention.kt:65` は `records.dropHead({ now - it.enqAgeMs > p.maxAgeMs }, …)`、`SegmentStore.kt:311-314` は条件が偽の行で `stop = true` にして読むのをやめ、:331 で区切りの走査も終える。例外の記録で条件を偽にすると、それより後ろの 90 日を過ぎた記録は捨てられず、破棄の報告（理由 `age`）も作られない。例外の記録は最も古い側に居続ける（送れないので先頭から動かない）ので、起きたら直らない
- 直すところ: leave（`spec --answers Q1` で、例外の行を飛ばして後ろの 90 日を過ぎた行を捨てる見回り（`Outbox` に飛ばして捨てる口を足す）を tasks に書く）。CH33 が先に入れば 90 日の側そのものが無くなり当たらない
- 機械: 安く捕まえられる（「先頭に例外の記録 1 件・後ろに 91 日の記録 1 件のとき、後ろの 1 件だけが `age` で捨てられる」の単体試験）
- 行き先: leave: `spec --answers Q1` で、例外の行を飛ばして後ろの 90 日を過ぎた行を捨てる見回りと、その単体試験を tasks に書く

## K3. 上限の知らせは最も古い未送信で数えるので、例外の記録が残ると「あと N 日で古いものから捨てます」が偽になり、鳴らした印が消えず次の長い圏外で鳴らない
- 重大度: 中
- 文書: docs/requirements.md:202
- 要件: FR-9, FR-8
- 根拠: FR-9 (3)（:202）「上限の **7 日前に、端末で 1 回だけ知らせる**」・FR-8 ★（例外の記録は 90 日の側で捨てない）。コード: `Retention.kt:162-165` は `records.oldest()` の経過で常駐の文言「未送信 $days 日」を作り、:170-172 は 83 日に達したら `alerts.alert(days, …)` を呼ぶ。`LocationService.kt:1628-1633` の本文は「自宅 PC に届いていません。**あと $left 日で古いものから捨てます**」（`left` は 90 − days を 0 で止めた値）。例外の記録が最も古いと、捨てないのに 83 日目に「あと 7 日で捨てます」と鳴る。
  さらに `Retention.kt:186-189` は鳴らした印を「83 日を下回ったら」だけ消すので、例外の記録が残る間は印が消えず、ほかの記録が実際に 90 日に近づく次の長い圏外で音の知らせが鳴らない（`RetentionNotifierTest.kt:119` の Scenario「上限の 7 日前に音の鳴る通知が出る」の前提が崩れる）。常駐の「未送信 N 日」も例外の記録の日数で増え続ける
- 直すところ: leave（`spec --answers Q1` で、知らせと常駐の日数の数えから例外の記録を外すことを change に書く。change spec:124 の「83 日の知らせは今どおり鳴る」はこの形では偽）。CH33 が先に入れば 83 日の知らせは無くなるが、CH33 の常駐の日数（CH33 spec:124「未送信の最も古い記録を積んでからの日数」）に同じ問題が移る
- 機械: 安く捕まえられる（RetentionNotifier の試験に「例外の記録だけが 84 日のとき音の知らせが出ない」「例外の記録が残ったまま、ほかの記録が 83 日に達すると鳴る」を足す）
- 行き先: leave: 要件は FR-9 ★ で知らせと常駐の日数から外すと書いた。直し方と試験は `spec --answers Q1` で change に書く

## 未確認

- 携帯の記録 1 件の本文が 2 MiB を超える・1 件だけの束で 413 になることが実際にあるか（CH34 `premises.md` の確かさ 1）。無ければ C4・K1〜K3 は起きないが、例外の要件は残る
- `openspec archive` が、別の change で REMOVED された Requirement への MODIFIED をどう断るか（C2 の (a)）は走らせていない。ST33 以降の「同じ Requirement の書き直しは archive で 3-way」の仕組みが REMOVED と MODIFIED の組を扱うかは確かめていない
- CH33 の空き不足の規則（CH33 spec:3-）が、送らない印の記録を「古い順」の先頭として真っ先に捨てるか（積んだ順で数えるので先に捨てるはず）は読みだけで、試験は見ていない。答えの「空きが本当に足りないときの扱いは CH33 の規則に従う」には合う
- 製品ブリーフの「Q5」が、`docs/brief.md` を作る前の議論（repo の外）の問い番号かどうか

## 触らなくてよいと判断したもの

確かめて食い違わなかったもの:

- 今のコードが送らない印の記録を 90 日で捨てること: `Sender.kt:366-370` は 413 を一時的な失敗として未送信に残し、`Retention.kt:43`（送れない理由を見ない）・:64-66 で 90 日の側が掛かる。改訂前の要件どおりで、改訂後の振る舞いは CH34 の Task 8 が作る（C8・K1〜K3）。コードが今これを満たさないのは change の前の状態
- PC（C-02）: NFR-7 の ★ 2026-12-06 は C-01 だけを述べ、PC の未送信には上限が無いまま（正典 `desktop-collection/spec.md:380-383`・:1015、CH34 change spec:215-218）
- FR-10（:205）「恒久的に断られた記録（**400**）は未送信から取り除いて捨て」: 413 は 400 ではなく、CH34 change は送らない印の記録を `rejectedForGood` に回さない（tasks 8.1）。改訂と食い違わない
- 送信契約の破棄の報告の理由 `age`（`docs/collector-contract.md:807`「積んでから 90 日」）: 例外の記録は `age` で報告されなくなるだけで、値の意味は変わらない
- 正典の Scenario のテストの印: `scripts/check_scenarios.py .` の FAIL 49 件はすべて `ch34-collector-send-byte-limit` の change の側で、正典（`openspec/specs/`）の Scenario には全件印がある（`RetentionTest.kt:43`「端末に積んでから 90 日を超えた記録は捨てられる」など）

宛先・申し送り:

- `docs/handoff/ST56.md:10`（携帯の未送信は 90 日を過ぎると失う）・`docs/handoff/ST59.md:7`（携帯は保持の上限 FR-8 まで）・正典 `data-sensitivity/spec.md:831`・`device-collection/spec.md:2377`・:2712・:2764: どれも 401・送り先の保留・契約の版で残した記録の話で、送らない印の記録ではない。例外に当たらず、帰結は変わらない。申し送りは受けた側の記録なので書き換えない
- `deep.md` の「要件へ戻すもの」の宛先（requirements.md の FR-8・NFR-7）と「CH33 の規則に従う」の宛先（CH33）は、どちらも在る（CH33 は `origin/docs/ch33-upstream` で答えを記録済み・仕様に合意済み）
- ST04（`stories.json:88-111`。archive 済み）の完了の判定「上限を小さくして意図的に溢れさせると、破棄された期間と件数が ST02 の画面に出る」「90 日ぶんの未送信を溜めた端末が、起動して落ちずに送り切る」: 例外は送らない印の記録だけで、どちらの判定の前提も消えない。`docs/stories/ST04.md:39` に NFR-7 の ★ が貼られ、FR-8 の引用は「…（続きは requirements.md）」で切れる形のまま
- ST50（`stories.json:1210`）・ST64（:1620）の breaks の「未送信の保持の上限（90 日・2 GB。FR-8 / FR-9）」: 壊してはいけないものの名指しで、例外があっても上限そのものは残る
- `docs/stories/INDEX.md:230` の「C-02 には上限を置かない（NFR-7 ★ 2026-09-14）」: 改訂は C-02 に触れない

経緯・記録で、本文ではないもの:

- CH34 の `deep-questions.json`・`review/deep.md`・`defaults.md`・`review/spec.md` の「90 日で捨てる」: 問いを立てた時点の記録で、答えの前の推奨を述べる。書き換えない
- `docs/briefs/CH34-deep.html`・`CH34-spec.html`・`CH34.html`: gitignore の生成物で、組み直される
- 製品ブリーフの「携帯の未送信の保持: 期限では捨てない」は送らない印の記録に限らない全部の記録の話で、FR-8 ★ の例外より広い。広い側は CH33 が受け持つ（CH33 の依頼の逐語）ので、この改訂の食い違いではない
