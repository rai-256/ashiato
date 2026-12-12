# 整合の確認 — FR-137・扉 34 を ST64 の深掘り第 2 回の答えで改訂した（Q7: サーバが断って端末に残るものを数え、残っていれば「追いついた」を出さない / Q8: 最後の数分の原本の欠けの報告を受け入れた欠けに足す。どちらも推奨と同じ側を本人が選び直した）（2026-12-10）

- 基準: `48911f8e679f918c39331bafb1defbd96fdd54d2`..`d10d464750f7efdcd39fda98af73ae8496d7fda5`

> 行き先は監査の席が付けた案を、改訂した側（record の段）が 1 件ずつ確かめて決めた（2026-12-10）。K1 はコード（`LocationService.kt:1112`・`Sender.kt:390`）で確かめた。
> 監査の席は行き先を書かない。下の各指摘の「直すところ」は案で、行き先は改訂した側（record の段）が 1 件ずつ決めて `- 行き先:` を足す。
> ST64 の change の中の食い違いは、呼び出し元の指示どおり「ST64 の spec の段」を案にしている（`deep.md` の「次の `spec` が直すもの」に挙がっているものを含む）。

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base 48911f8e6`（改訂した要件 1 件・扉 1 項）:

- FR-137（改訂）: `docs/release.md:38`・`docs/stories/INDEX.md:88,351,569`・`docs/stories/stories.json:1609`・
  `openspec/changes/st62-promote-labels/review/deep.md:36`・`review/spec.md:168`・
  `openspec/changes/st64-unlabeled-guard-and-owner-migration/deep-questions-r2.json:31`・`deep-questions.json:154`・`deep.md:53,62,67,74,82,122,127,128,131,143`・`design.md:16`・`premises.md:7`・`proposal.md:4,29`・`provisional-review.md:26`・`review/deep.md:3,7,14,20,63,69,71,74,75,79`・`review/spec.md:166,170`・`specs/distribution/spec.md:285,314,357`
- 扉#34（改訂）

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-137 —— この監査がそれに当たる。この監査が置かれる前の最新の監査は `2026-12-05-st64-fr136-fr137-consistency.md` で、FR-137 の最も新しい ★（2026-12-10）がまだ無いこの監査の名を書いているため
- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂と関係しない）
- ST64 の貼り直しの検査は通っている（`docs/stories/ST64.md` は改訂後の `stories.json` と `requirements.md` から再生成した結果と一致。`risk_paths` に `crates/server/**` が入った）

鮮度の判定（`consistency_triage.py` の `newest_marks`）は項目の中で**位置が最後の ★** を取る。FR-137 の位置が最後の ★ は今回の「★ 2026-12-10 訂正」（この監査を名指す）。
扉 34 の位置が最後の ★ は「★ 2026-12-03 補足」（:1999。2026-12-03 の監査を名指す）で、今回の ★ 2026-12-10（:1998）は項目の途中にある。基準の head（`d10d46475`）の後に扉 34 を直すときは、この監査を名指す ★ を項目の末尾に置かないと鮮度の判定に落ちる（前回の監査と同じ注意）。

`req_impact.py` は ID を名指しした箇所しか出さない。FR-137 を名指さずに「受け入れた欠け」「古い順に送る」「新しい記録が届けばそれより前も届いている」に乗る記述は、`docs/`・`openspec/specs/`・`openspec/changes/`（archive 以外）を grep して読んだ（`古い順` `それより前` `追いつ` `last-received` `受け入れた欠け` `先頭から送`）。ST64 の change の外で乗っているものは無かった。

走っている change（`openspec/changes/` の archive 以外）は 7 本: `ch21-trial-use-before-verify`・`st24-withhold-from-satellites`・`st30-daily-weekly-backup`・`st38-satellite-kind-approvals`・`st45-satellite-read-gate`・`st62-promote-labels`・`st64-unlabeled-guard-and-owner-migration`。
改訂に当たるのは ST64 自身だけ（C1〜C5。答えは `deep-answers-4.txt` と `deep.md` に記録済みで、次の spec の段が写す）。印だけを付ける。**失われるもの: なし**（どの change も uncaptured・discarded・exported・rewrite-all に当たらない）。
ST62 の `review/deep.md:36`・`review/spec.md:168` はレビューの記録で、改訂後の FR-137 と同じ向き（入れ直しの手順は ST64 の範囲）。ST30・ST38・ST45・ST24・CH21 の grep の当たり（`それより前の鎖`・`それより前に通る口` など）は語が同じだけで、送る順や受け入れた欠けに乗っていない。

## 1. 改訂後の要件と、ほかの文書

## C1. ST64 の design・premises・spec・tasks は、「追いついた」を「古い順に送るので、新しい記録が届けばそれより前も届いている」（P16）に乗せたままで、断った記録の残りを判定に持たない
- 重大度: 中
- 文書: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md:139
- 要件: FR-137, 扉 34
- 根拠: 改訂後の FR-137（requirements.md:1244-1245）「C-01 は S-01 に断られた記録…を捨てずに飛ばして新しいものを先に送るので、**新しい記録が届いても、それより前の記録が届いているとは限らない**。…上の「追いついたことを確かめる」には、**S-01 が 4 つの受け口で断ったもので、まだ受け付けていないものが端末に残っていないこと**を含める」。
  ST64 の change 側はどれも改訂前のまま:
  design.md:9「携帯の未送信は古い順に送り（P16）」・:139（D10 の判定の行）「位置の記録のうち…10 分以内…なら `追いついた`…。未送信は古い順に送る（P16）ので、新しい記録が届いていれば、それより前の記録は届いている」・:135 の注記「答えが入るまで下の判定の行は確定しない」が残る・:169（D14）「結果を `premises.md` の P11・P12・P16 に書き、確かさを 4 に上げる」。
  premises.md:27（P16）「ある記録が届いたなら、それより前に積んだ記録は先に届いている」（出所 `Outbox.kt:123` の `oldest()`。送る順は `Sender.kt:228` の `headStored(…, skipped, …)` が決め、断られた行を飛ばす）。
  spec.md:307-314 の Requirement は判定を位置の時刻だけで書き、導出元が「FR-137（★ 2026-12-05…）」「premises の P16」。Scenario は 9 分・10 分・11 分・位置なしの 4 本で、断った記録が残っている・受け付けたら消える・4 つの受け口のどれも無い。:357・:369 の予行の Requirement と Scenario も `追いついた` を時刻だけで確かめる。
  tasks.md:111（10.1）の判定は位置の時刻だけ、:137（13.1）「P16 か P23 が外れたら D10 の判定を上流へ返す」—— P16 はもう外れたと分かっている。
  完了の判定 3 つ目（stories.json:1626）は「サーバが断った記録の残りを出す命令で…（断った記録が残っていれば追いついたと出ないこと）」を求める
- 直すところ: ST64 の spec の段（D10 の判定に断った記録の残りを足し P16 に乗る説明を消す・D10 の注記と D14 の「P16 を 4 に上げる」を外す・P16 を「送る順は断られた行を飛ばす」に書き直すか外す・spec の Requirement と Scenario（残っていれば `まだ`・受け付けたら消える・4 つの受け口ごと）と導出元に ★ 2026-12-10 を・tasks 10.1・11.1・13.1 を合わせる。`deep.md` の「次の `spec` が直すもの」と同じ）
- 機械: できない（文の前提の対応）。直した後は、完了の判定 3 つ目の「断った記録が残っていれば追いついたと出ない」に当たる Scenario の印（`// Scenario:`）が無ければ `check_scenarios.py` が担保なしとして出す

- 行き先: handoff ST64（`docs/handoff/ST64.md` の「2026-12-10 整合の確認」。spec の段が写す）

## C2. ST64 の tasks・proposal・design は「移行を変えない・サーバは読むだけ・取り込みの API を変えない」を前提にしたままで、Q7 の表・移行・4 つの受け口の書き込みとぶつかる
- 重大度: 中
- 文書: openspec/changes/st64-unlabeled-guard-and-owner-migration/tasks.md:30
- 要件: FR-137
- 根拠: tasks.md:30「**送信の封筒・送信契約の版・取り込みの API・移行を変えない**（`tools/check-contract-version.sh`・`tools/check-migrations.sh` が落ちない。`last-received` は読むだけ）」。proposal.md:33「`crates/server`（`ashiato-server last-received`。**読むだけ**）」、Impact（:33-36）に `migrations/` と 4 つの受け口（`/ingest`・`/heartbeat`・`/drops`・`/media/missing`。`crates/server/src/lib.rs:4560-4563`）が無い。design.md:213 の戻し「戻すのは前の組み立てを入れることだけ」は、ST64 が移行を足さない前提で読める。
  deep.md の Q7 の「決まったこと」「サーバが 4 つの受け口…で 1 件ごとに断ったものを、端末・ソース・外部の識別子・作られた時刻・理由ごと表に残し（**移行 1 つ**）、後で同じものを受け付けたら消す」。stories.json の paths に `migrations/**`・`crates/server/**` を足したのもこのため（deep.md「4 つ目の答えのファイル」）。
  移行を足すと、前の組み立てのサーバは知らない移行の当たった D-01 で起きない（stories.json の breaks「古い S-01 が新しい D-01 を書き換えない守り（FR-117・FR-129）」）ので、:213 の戻しは書いたとおりにはならない
- 直すところ: ST64 の spec の段（tasks.md:30 の制約から「移行」と「取り込みの API」を外して何を変えないかを言い直す、proposal の Impact に移行と 4 つの受け口を足す、design の Migration Plan の戻しを移行の当たった D-01 で言い直す）
- 機械: 安く捕まえられる（tasks.md の「変えない」の行が名指す検査を、下流が移行を足した時点で `tools/check-migrations.sh` は落とさない —— 移行を足すのは止めないので、この矛盾は機械では出ない。spec の段で tasks の制約の行と design の D の「移行 1 つ」を突き合わせるしかない）。実質はできない

- 行き先: handoff ST64（`docs/handoff/ST64.md` の「2026-12-10 整合の確認」。spec の段が写す）

## C3. ST64 の breaks は、Q7 で取り込みの 4 つの受け口がサーバ側で書くようになったのに、受け口の振る舞いを挙げない
- 重大度: 中
- 文書: docs/stories/stories.json:1617
- 要件: FR-137
- 根拠: 改訂で paths に `migrations/**`・`crates/server/**` を足した（stories.json の diff）が、breaks（:1617-1622）は「更新の適用と…戻し（FR-114・FR-119・FR-120）」「古い S-01 が新しい D-01 を書き換えない守り（FR-117・FR-129）」「C-01 の未送信の上限（FR-8 / FR-9）と、送れない間の知らせ」「札を動かす操作の手順と…秘密（ST62。FR-135）」のまま。
  Q7 で 4 つの受け口が 1 件ごとの断りを表に書き、受け付けたら消す（deep.md Q7）。取り込みは全ての収集アプリ（C-01・C-02）が毎回通る経路で、`docs/collector-contract.md:163` の「1 件以上を受け付けたら 200」・:119-122 の 1 件ごとの結果の形、`openspec/specs/record-envelope/spec.md:1121`「3 つとも 426 で断られ、どの表の行も増えない」に触れる。断りを書く処理の失敗が要求全体の 500 になれば、収集アプリは全件を一時的な失敗として残し（`Sender.kt:370-373`）、その間は何も届かない
- 直すところ: stories（breaks に「取り込みの 4 つの受け口の 1 件ごとの結果と冪等（FR-10・FR-124・FR-130）」の形の 1 行を足し、`make_story.py` で ST64.md を貼り直す）
- 機械: できない（breaks は人間の判断。impact_deps は paths の重なりで ST64 と取り込みを触る change を結ぶが、breaks の欠けは見ない）

- 行き先: stories（ST64 の breaks に取り込みの 4 つの受け口を足した。ST64.md を貼り直した）

## C4. Q7 の振る舞いは取り込みの受け口の断り（正典では `record-envelope`・`device-collection` に置かれる）を変えるが、ST64 の capability の割当と proposal は `distribution` だけ
- 重大度: 中
- 文書: openspec/changes/st64-unlabeled-guard-and-owner-migration/proposal.md:29
- 要件: FR-137
- 根拠: proposal.md:29「最後に届いた時刻を出すコマンドは、本人の機器を新しい形へ移す手順（FR-137）の一部なので `distribution` に置く（`collection-coverage` の途切れの判定は変えない）。前倒しは無い」。docs/stories/INDEX.md:112 は ST64 を `distribution` にだけ積む。
  Q7 で変わるのはコマンドではなく 4 つの受け口が断ったものを覚えて消すこと。1 件ごとの断りの振る舞いの正本は `openspec/specs/record-envelope/spec.md`（:1116・:1121 の 426 の Scenario「どの表の行も増えない」、送信契約の版の 1 件ごとの断り）と `device-collection`（:2376「`unknown_field` と `contract_unsupported` を恒久の断りとして扱わず、その行を手元に残す」）にある。
  record-envelope:1121 は生存信号・破棄の報告・原本の欠けの 426 で「どの表の行も増えない」を固定しており、新しい表が要求全体の 426 も数えるとこの Scenario に当たる（Q7 は「1 件ごとに断ったもの」なので、要求全体の断りを数えなければ当たらない）
- 直すところ: ST64 の spec の段（受け口の振る舞いを `distribution` に置くか `record-envelope` に MODIFIED で積むかを決め、`record-envelope` に積むなら INDEX に ST62 と同じ形の訂正の注記（INDEX:114 の型）を足す。新しい表が要求全体の断り（401・426・413・5xx）を数えないことを Requirement に書く）
- 機械: できない（capability の選び）。426 の Scenario は正典に印があるので、表が要求全体の 426 を数える実装は record-envelope の既存の試験が落とす見込み（その試験が新しい表の件数を見ていれば。見ていない —— 未確認）

- 行き先: handoff ST64（`docs/handoff/ST64.md` の「2026-12-10 整合の確認」。spec の段が写す）

## C5. 「断ったものを覚え、後で同じものを受け付けたら消す」の鍵を、断りの理由によっては受け口が読めない
- 重大度: 中
- 文書: docs/requirements.md:1245
- 要件: FR-137
- 根拠: requirements.md:1245「S-01 が断ったものを数えて覚え、後で受け付けたら消す。残っていれば「追いついた」を出さず」。deep.md Q7「端末・ソース・外部の識別子・作られた時刻・理由ごと表に残し…後で同じものを受け付けたら消す」。判定は端末ごと（design D10）。
  受け口の契約: `docs/collector-contract.md:119`「`id` …断られたときは null のことがある」・:126「`malformed` 欄の形が解釈できない（**必須の欄が無い場合を含む**）」・:639（原本の欠け）「断りの理由は `malformed` / … / `missing_device` / `id_reused`」・`crates/server/src/drops.rs:199`・`media_missing.rs:68`（`MissingDevice`）。識別子の読み出し `crates/server/src/contract_version.rs:287-291`（`sent_id` は `id` が UUID として読めなければ `None`）。
  生存信号・破棄の報告・原本の欠けの報告は端末が断られても捨てない（`LocationService.kt:1120-1136`・`OriginalLedger.kt:420`）ので、断りの理由が端末や識別子の欠けそのものである 1 件は、端末に結べず（端末ごとの判定に入らない）、後で受け付けても同じものとして消せない。
  また生存信号・破棄の報告・原本の欠けの報告は外部の識別子を持たない（`heartbeat.rs:12-42`。鍵は収集側が振る `id`）。Q7 の「外部の識別子」は記録の受け口にしか無い
- 直すところ: ST64 の spec の段（受け口ごとに何を鍵にするか（記録は外部の識別子か `id`、ほかの 3 つは `id`）と、端末か鍵を読めない断りの扱い（端末に結べない断りがあれば全端末の判定を `まだ` にする・数えない、のどちらか）を D と Requirement に書く。どちらにしても失わない側は高くつかないので、仮で進めてよい種類）
- 機械: 安く捕まえられる（spec の Scenario に「端末の無い破棄の報告を断った」「`id` の読めない生存信号を断った」を 1 本ずつ置けば、印の検査がテストを要求する）

- 行き先: handoff ST64（`docs/handoff/ST64.md` の「2026-12-10 整合の確認」。spec の段が写す）

## C6. ST64 の価値は、携帯を「最後に届いた時刻で確かめてから入れ直す」だけを書き、断った記録の残りを書かない
- 重大度: 低
- 文書: docs/stories/stories.json:1616
- 要件: FR-137
- 根拠: 価値（:1616）「携帯は最後に届いた時刻で確かめてから入れ直す」。改訂後の FR-137（requirements.md:1245）は「追いついた」に断った記録の残りが無いことを含め、完了の判定 3 つ目（:1626）も「最後に届いた時刻とサーバが断った記録の残りを出す命令」に直した。judged は 2026-12-10 に動いたが価値は前回（2026-12-05 の C2 の直し）のまま
- 直すところ: stories（価値の括弧を「携帯は最後に届いた時刻と、サーバが断った記録の残りで確かめてから入れ直す」の形に。ST64.md を貼り直す）か leave（括弧は要約で、要件と完了の判定が正しい）
- 機械: できない（検査 10 は change のある Story を見ない。見ても judged が動いたので出ない）

- 行き先: stories（ST64 の価値に「サーバが断った記録の残り」を足した。ST64.md を貼り直した）

## 2. 文書とコード

## K1. FR-137 ★ 2026-12-10 の「断られた記録…を捨てずに飛ばす」は記録では一部だけ正しく、端末が捨てた記録をサーバが数え続けると「追いついた」が二度と出ない
- 重大度: 高
- 文書: docs/requirements.md:1244
- 要件: FR-137, 扉 34
- 根拠: requirements.md:1244「C-01 は S-01 に断られた**記録**・生存信号・破棄の報告・原本の欠けの報告を**捨てずに**飛ばして新しいものを先に送る」・:1245「S-01 が断ったものを数えて覚え、後で受け付けたら消す。残っていれば「追いついた」を出さず、**受け付ける直しが入るまで入れ直さない**」。扉 34 の ★ 2026-12-10（:1998）も同じ。
  コード（今の HEAD と本人の携帯の版 `dfdec6d15` で同じ）: 記録の送り手は `dropPermanentlyRejected = true`（`LocationService.kt:1112`）で、`Sender.kt:143-150` の 6 種（`malformed`・`unknown_origin`・`invalid_raw`・`missing_device_id`・`empty_external_id`・`id_reused`）で断られた記録は未送信から**取り除く**（`Sender.kt:390` の `isPermanent`、`:437` の `remove`。ログは `dropped_item`）。飛ばして残すのは恒久でない断りだけ（`:420-422`）。
  さらに記録の未送信は 90 日・2 GB の上限で捨てる（`docs/collector-contract.md:634` の `record_dropped`。生存信号・破棄の報告・原本の欠けは上限で捨てない —— :638）ので、恒久でない断りで飛ばしている記録も上限を越えれば端末から消える。
  サーバが断った 1 件を全部覚えると、端末が捨てた記録はもう送られず、表の行は消えない → `last-received` は `まだ（断った記録が残っている）` を出し続け、「受け付ける直しが入るまで入れ直さない」は、直しても受け付ける相手が端末に無いので解けない（本人の機器の移行が止まる）。
  Q7 の族（`deep-questions-r2.json` の `family`。置き場 4 × 残り方 3）にもこの残り方（断られて**端末が捨てた**）が無い。要件の目的の言い方「まだ受け付けていないものが**端末に残っていないこと**」とは合う —— 合わないのは手段の「断ったものを数えて覚え」
- 直すところ: requirements（:1244 を「記録は恒久的でない断り、生存信号・破棄の報告・原本の欠けの報告はどの断りでも、捨てずに飛ばす」に、:1245 の数え方を「端末が捨てない断り（記録では恒久の 6 種以外）だけを数える」の形に。扉 34 の ★ の括弧も合わせる）と ST64 の spec の段（記録の受け口では恒久の 6 種を数えない・上限で捨てた記録は破棄の報告の範囲で消すかを D に書き、Scenario を 1 本ずつ置く。0.1.x の携帯の恒久の 6 種は今の HEAD と同じ）。問い直しは要らない見込み（本人の答えの目的「端末に残っていない」をそのまま実装する直しで、失わない側）
- 機械: 安く捕まえられる（ST64 の試験で、サーバが数えない断りの種別の一覧と `Sender.PERMANENT_ERRORS` を突き合わせる。どちらかに足したとき片方が無ければ落とす —— 今は端末とサーバの間でこの一覧を照らす検査は無い）

- 行き先: requirements（FR-137・扉 34 の ★ 2026-12-10 を「C-01 が捨てずに残す断りだけを数える」に直した。spec 側の数えない形は handoff ST64）

## K2. FR-137 の「原本の欠けの報告（写真の原本を送れなかった理由の報告）」は、写真だけでなく画面の写し・画像の原本も含む
- 重大度: 低
- 文書: docs/requirements.md:1246
- 要件: FR-137
- 根拠: requirements.md:1246「**原本の欠けの報告**（写真の原本を送れなかった理由の報告）」。`docs/collector-contract.md:632`「`logical_source` | 画像のソース（`c01-photo` / `c01-screenshot` / `c01-image`）。動画は原本を置かないので欠けも無い」。FR-137 の ★ 2026-12-05 の受け入れた欠け（:1240）は「写真・画面の写し・画像・動画」を書き分けている
- 直すところ: requirements（括弧を「写真・画面の写し・画像の原本を送れなかった理由の報告」に）か leave（括弧は説明で、欠けの範囲は「原本の欠けの報告」の語が決める）
- 機械: できない

- 行き先: requirements（FR-137 の原本の欠けの報告を「写真・画面の写し・画像の原本」に直した）

## 未確認

- 受け口が断りを表に書く処理の失敗を、要求全体の 500 にするか 1 件ごとの結果に閉じるか: 実装も design も無い（C3 の根拠の想定）。record-envelope の既存の試験が新しい表の件数を見るかも未確認（C4）
- C-02（PC の収集アプリ）も `/ingest` に送る。C-02 の断られた記録の扱い（捨てるか残すか）を見ていないので、新しい表に PC の端末の行が溜まり続けるかは確かめていない（`last-received` の判定は端末ごとで、携帯の判定には効かない）
- 新しい表に残る外部の識別子と作られた時刻が、本人が記録を消す操作（`record-deletion`）や書き出し・退避の範囲に入るべきか: FR の削除と感度の要件に照らしていない（ST64 の spec の段で決めるもの）
- 手順書の「携帯のアプリを起動し直して当たり直させてから見る」（deep.md Q7）: 飛ばす印 `skipped` が送り手の中だけにあること（`Sender.kt:167` の `LinkedHashSet`、送り手は常駐のサービスが 1 つ作る —— `LocationService.kt:1100`）は確かめた。画面からの「起動し直す」がプロセスを作り直すかは走らせていない
- 本人の携帯に今、恒久でない断りで飛ばされている未送信があるか: 端末のログ（`rejected` の行）を読めないので確かめていない

## 触らなくてよいと判断したもの（理由つき）

- FR-137 の SHALL（:1230）が「追いついた」に断った記録の残りを含めない: ★ 2026-12-10（:1245）が「上の「追いついたことを確かめる」には…を含める」と SHALL の語を名指して広げており、ST64 の spec の導出元が ★ を引けば足りる（C1）
- deep.md Q7 の「契約の版が新しすぎて送らずに止めているものは D12 のまま（当たらない見込み。確かめていない）」: 確かめた。送信契約の版は本人の携帯の版 `dfdec6d15` も今の HEAD も 1（`crates/server/src/contract_version.rs:18` の `CONTRACT_VERSION: u32 = 1`。`dfdec6d15` の同じ行も 1）で、新しいサーバへ先に移せば携帯の行の版はサーバの版を越えない（`Sender.kt:263` の `ahead` は偽）。ST64 の spec の段で「確かめていない」を外してよい
- FR-137 ★ 2026-12-10 の「4 つの受け口」: `crates/server/src/lib.rs:4560-4563`（`/ingest`・`/heartbeat`・`/drops`・`/media/missing`）と合う。原本の受け口（`PUT /media/originals`）は数えないが、断られた原本は入れ直した後に読み直して送り直す（design D15・premises P11）ので、Q7 の族の外でよい
- deep.md Q7・Q8 の行番号の引用（`Sender.kt:228`・`:420-422`・`LocationService.kt:1120-1136`・`:730`・`OriginalLedger.kt:420`・`Outbox.kt:123`）: 今の HEAD の該当行と合う
- 扉 34 の ★ 2026-12-10 の位置（項目の途中）: この監査の鮮度の判定は基準の head より後の改訂だけを見るので、今は落ちない（上の「機械の入力」の注意）
- `docs/stories/INDEX.md:88`・:351・:569: ST64 の表題・満たす要件・扉の写しで、改訂で変わらない
- `docs/release.md:38`: FR-134〜FR-137 を名指すのは置き換え中の印で、FR-137 の改訂で文は変わらない
- `docs/handoff/ST64.md:11` の「未送信を失わずに入れ替える手順」: 前回の監査（2026-12-05 の C11）で leave にした ST62 の時点の申し送りで、今回の改訂で宛先は消えていない
- ST62 の `review/deep.md:36`・`review/spec.md:168`・`provisional-review.md`、ST64 の `review/*`・`deep-questions*.json`・`provisional-review.md:26`: 問いとレビューの記録で、答えは `deep.md` に写した
- ST64 の `agreement.json`（2026-12-05 に合意。`head: b3edc271d`）: 仕様が変わると digest が合わなくなり `scripts/agreement.py`（:81 の `stale`）が合意を古いとして出すので、spec の段の後に合意を取り直す流れに機械が乗せる
- ST64 の paths に `docs/owner-migration.md`・`tools/android-st64-reinstall.sh`・`tools/check-owner-migration-doc.sh`・`docs/contracts/label-sig-vectors.json` などが無い: 今回の改訂より前からのもので、tasks.md が名指す置き場と paths の食い違いは下流の lanes の宣言の検査が出す
- `scripts/check_scenarios.py` の担保なし 88 件: 全部 ST64 の change の delta（実装前）。正典（`openspec/specs/`）の Scenario に担保の無いものは無い
- 走っている ST24・ST30・ST38・ST45・CH21: 送る順・受け入れた欠け・取り込みの断りに乗る記述が無い（grep の当たりは別の意味の「それより前」）
