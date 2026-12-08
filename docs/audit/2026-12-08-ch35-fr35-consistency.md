# 整合の確認 — FR-35 を CH35 の深掘り第 1 回 Q1（見張りと画面の帯）・Q3（送れていないソースを同じ一覧に理由付きで返す）の答えで改訂した（2026-12-08）

- 基準: `8c989405fc136310fc4bce78f481e5a651c1dd28`..`45f47c2ae172ae48511cab33d17cafffff8825cf`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base 8c989405fc136310fc4bce78f481e5a651c1dd28`（改訂した要件 1 件・扉 0 項）:

- FR-35（改訂）: `docs/changes/CH35.md:50,52`・`docs/collector-contract.md:765`・`docs/handoff/ST14.md:110-131`・`docs/handoff/ST44.md:17,23`・`docs/handoff/ST47.md:16,17`・
  `docs/production-prep.md:244`・`docs/stories/INDEX.md:38,190,218,265,273,443`・`docs/stories/stories.json:335`・
  `openspec/changes/ch33-outbox-keep-until-storage-low/base/device-collection.md:746`・`openspec/changes/ch35-surface-undelivered-records/`（base・deep-questions.json・deep.md・proposal.md・review/deep.md・review/spec.md・specs の 3 つ）・
  `openspec/changes/ch38-satellite-derived-reads/`（base・specs/satellite-platform:462）・
  正典 `collection-coverage/spec.md`（393, 1222, 1224, 1285, 1297, 1401, 1406, 1412, 1492, 1566, 1633, 1636）・`desktop-collection/spec.md:269`・`device-collection/spec.md:570`・
  `external-ingestion/spec.md:717,720,933,934,1084,1094,1095`・`satellite-platform/spec.md:634`・`subjective-log/spec.md:419,421`

`python3 scripts/check_chain.py .`（手元: chain: OK 0 件 / 未回収 0 件 / warn 1 件）:

- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂と関係しない）
- 検査 10（判断の日より新しい訂正）は出ない
- 呼び出し元によると CI では「整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-35」で FAIL（この監査がそれに当たる）

`req_impact.py` は FR-35 を名指さない `docs/ui-direction.md`（UI の方向の画面と要件の対応）・`docs/handoff/CH33.md`（申し送り）・`docs/collector-setup.md`・
走っている change `ch37-collector-restart-after-crash`・`docs/brief.md` を出さない。C3・C4・C5・C6 はそこから拾った。

走っている change: `ch35-surface-undelivered-records` はこの改訂の出所（D2・D17 は別に処理中なので対象外）。`ch33-outbox-keep-until-storage-low`・`ch37-collector-restart-after-crash` は印だけを付ける（C3・C4）。
`ch38-satellite-derived-reads`・`ch21-trial-use-before-verify` は FR-35 の改訂に触れない。
**失われるもの（uncaptured / discarded / exported / rewrite-all）: 走っている change の差し戻しで失うものは無い。** 振る舞いとして記録を取り損なう道は C1 に書いた。

## 1. 改訂後の要件と、ほかの文書

## C1. PC で 1 件ごとに断られ続ける記録が 1 件あると、そのソースは「送れていない」が永久に続く。その後に収集アプリが本当に止まっても、同じ途切れのまま理由が変わるだけで音が鳴らない
- 重大度: 高
- 文書: docs/requirements.md:470
- 要件: FR-35, FR-10
- 根拠: 改訂後の FR-35（:470-471）「端末から来るソースは、生存信号が届いていても、生存信号が載せる『最も古い未送信の記録を積んだ時刻』から想定間隔の 3 倍を超えていれば、途切れ（理由『送れていない』）として同じ一覧で返す」。除く記録の定めは無い。
  PC の送り手は 1 件ごとに断られた記録を種別に依らず捨てない: `crates/collector-windows/src/sender.rs:545-548`「**捨てない。** … 先頭に居座らせないために飛ばすだけにする」（`skipped` はメモリだけで、起動し直すと送り直してまた断られる）。携帯は恒久の種別を捨てる（`Sender.kt:625-627` の `isPermanent`。FR-10 :214）が、PC には同じ規則が無い。
  CH35 はこの記録を時刻に数えると決めている（`deep.md` 第 2 回の族「1 件ごとに断られて飛ばしている記録 → spec（数える）」・`design.md:114` D7 は `withheld`（送らない印）だけを時刻から外す・`specs/desktop-collection/spec.md:39`「1 件ごとに断られ続けると理由が『サーバに断られています』になる」）。
  PC の未送信から断られた記録を取り除く道は無いので、`invalid_raw`・`invalid_end_time`・`empty_external_id` など再び送っても通らない 1 件（`docs/collector-contract.md:125-136`）があると、そのソース（ウィンドウなら 18 時間後から）は「送れていない」が止まらない。
  一方 change の spec は「理由が変わっても、同じソースの途切れが続く間は同じ途切れの識別子を返し、台帳に新しい始まりを足さない」（`specs/collection-coverage/spec.md:73`）とし、理由に「送れない状態から収集アプリそのものが止まっても、本人に必要な知らせは既に届いている」（同 :82・design D5 :83「音は鳴り直さない」）を挙げる。
  送れないことが永久に続く場合はこの前提が成り立たない: 本人は直せない「送れていません」（携帯の音の無い通知・どの頁にも出る帯・PC の 24 時間ごとの「サーバに断られています」）に慣れ、後で PC の収集アプリが本当に止まったときは文言が「途切れています」に変わるだけで、携帯にも見張りにも音が鳴らない。
  FR-35 ★ 2026-09-11（:478-480）「鳴り続ける通知は読まれなくなるので**本物の途絶も見逃す**」がまさに避けた状態で、止まった間の記録は作られない（uncaptured）。Q6（送らない印の記録）は同じ形の問題をその種類の記録についてだけ閉じた
- 直すところ: requirements（FR-35 の改訂の文に、端末が送らずに残し続ける記録の扱いを足す。例: 「最も古い未送信」は送る対象の記録に限る、または「送れていない」から「止まっている」に変わったら音を鳴らし直す）。change の側（spec :73・:82、D5・D7）はその決まりを受けて `spec` の段で直す。印のみ
- 機械: 安く捕まえられる（試験: PC の未送信に 1 件ごとに 400 で断られる記録 1 件と送れる記録を置き、生存信号は届く状態で 18 時間 → `not_sending`、その後に記録も生存信号も止めて 18 時間 → 携帯の通知の決め方が音を鳴らすか。今の仕様では鳴らない）
- 行き先: requirements（CH35 の深掘り第 3 回 Q7 として本人に返し、本人は推奨「『止まっている』に変わったら、もう一度音を鳴らす」を選んだ（`deep-answers-4.txt` 2026-12-08）。FR-35 の本文に例外を足し、★ 2026-12-08 追加（理由の変わり目の音）でこの監査を名指した。change の側（spec :73・:82、D5）は次の `spec --answers Q7` が直す。問うたときの記録: `deep.md`・`deep-questions-r3.json`・`docs/briefs/CH35-deep-r3.html`。「止まっている」に変わったら鳴らし直すか、1 件ずつ断られ続ける記録を時刻から外すか、いまのままか —— どの側も FR-35 の文（音は途切れ 1 回につき 1 回・最も古い未送信の範囲）を変えるか、止まった間の記録を取り損ねる）

## C2. 改訂後の FR-35 の「最も古い未送信の記録」は、FR-8 が「未送信に残す」と定めた送らない記録を字面で含む。Q6 の答え（時刻から外し、件数に数える）は要件の文に無い
- 重大度: 中
- 文書: docs/requirements.md:470
- 要件: FR-35, FR-8, FR-9
- 根拠: FR-35 ★ 2026-12-08（:470）「生存信号が載せる『最も古い未送信の記録を積んだ時刻』から想定間隔の 3 倍を超えていれば」。
  FR-8 ★ 2026-12-06（:196-197）「**1 件だけで送れない記録** … は、**未送信に残し**」・★ 2026-12-07（:199-200）「同じ 1 件だけの束が続けて 3 回 413 で断られたもの」。字面どおりに読むと、送らない記録が 1 件あるだけでそのソースは「送れていない」が消えない。
  本人の答え Q6（`deep.md` 第 2 回「時刻からは外し、件数には数える」。irreversible）は change の design D16 と spec にだけ写り、`deep.md` の「要件へ戻すもの（第 2 回）」は「なし。… 文のまま成り立つ（外すのは送る対象でない記録で、件数には残る）」とした。
  ところが同じ種類の扱いを FR-9 は要件の文に書いている（FR-9 ★ 2026-12-06 :211-212「90 日の側の破棄は、FR-8 の同日の追加の『1 件だけで送れない記録』を除いてかける。(3) の … 常駐の未送信の日数も、その記録を数えに入れない」）。
  FR-35 だけが除外を書かないので、携帯の未送信を触る走っている CH33（`docs/handoff/CH33.md:7` の 2. は常駐の日数から台帳の記録を外す話で、生存信号の時刻には触れない）や後の change が要件から読むと、Q6 と逆の側を作りうる
- 直すところ: requirements（FR-35 ★ 2026-12-08 の文に「FR-8 の『1 件だけで送れない記録』は最も古い未送信の時刻に数えず、件数にだけ数える（CH35 の深掘り Q6）」を足す。C1 と同じ所で書ける）
- 機械: できない（要件の散文の範囲の突き合わせ）
- 行き先: requirements（FR-35 の本文に「FR-8 の 1 件だけで送れない記録は、最も古い未送信の時刻に数えず件数にだけ数える」を足し、末尾の ★ 2026-12-08 補強でこの監査を名指した。出所は CH35 の深掘り第 2 回 Q6 の本人の決定）

## C3. CH35 は見張りのタスクを「定期起動と同じタスクにまとめるか」を異常終了の change へ申し送ると書いたが、宛先（CH37）にその申し送りが無い。CH37 は 10 分ごとの定期起動のタスクと窓を持たない収集のプロセスを足し、CH35 の見張りの前提を動かす（走っている change。印のみ）
- 重大度: 中
- 文書: openspec/changes/ch35-surface-undelivered-records/design.md:23
- 要件: FR-35
- 根拠: CH35 `design.md:23`「異常終了した PC の収集アプリが起動を断る件（別の change。見張りのタスクを定期起動と同じタスクにまとめるかは、その change へ申し送る）」。
  `docs/handoff/` に `CH37.md` は無く（CH06・CH11・CH19・CH33 だけ）、`openspec/changes/ch37-collector-restart-after-crash/` の design・deep・tasks と `docs/changes/CH37.md` に CH35・見張り・`watch` の語は無い（`grep -n "見張り\|CH35\|watch"` で、当たるのは CH37 自身のロックの「見張り」だけ）。
  CH37（2026-12-08 の本人の答え）は `design.md:147-151` D10「`schtasks.exe /Create /F /SC MINUTE /MO 10 /TN <名前> /TR "\"<今の実行ファイル>\" --scheduled"` … 名前は正式版 `ashiato-collector`・開発版 `ashiato-collector-dev`」・D8（:116-130）「窓を持たない収集のプロセスへ移す」・D7（:106-108）`stop` と `stopped-by-user.txt` を足す。
  CH35 の見張りの前提は CH37 より前の形に立っている: `premises.md:11`「定期起動の仕組みは今は無い … 確かさ 3」、`design.md:126` D8「`conhost.exe --headless "<実行ファイル>" watch`」、:129「`marker.rs` の印のファイル … 10 分以内なら、動いている」、:242 Migration 4「前の版は引数 `watch` を知らず … 1 時間ごとに 2 つ目の収集アプリが起動し」。
  改訂後の FR-35（:472）は「PC の収集アプリが止まっている間は、PC に登録した 1 時間ごとの見張りが」と見張りを要件に固定したので、CH37 の後は PC に 2 つのタスク（10 分の定期起動と 1 時間の見張り）が並ぶ。`stop` で本人が止めた間も見張りは 18 時間後に「途切れています」を知らせる（FR-35 の字面どおり。CH37 の `stopped-by-user.txt` は見ない）。
  消す手順も 2 つになる（CH37 `design.md:194`「消すときは `schtasks /Delete /TN ashiato-collector /F`」・CH35 Migration 4 の見張りの `/Delete`）。
  失われるもの: なし（どちらも未実装で、答えは記録にある）
- 直すところ: その文書（`docs/handoff/CH37.md` を置くか、後から merge する側の上流で、見張りと定期起動を 1 つのタスクにするか・見張りが `stopped-by-user.txt` を見るか・`marker.rs` の 10 分の見方が CH37 のロック（D1）とずれないか・消す手順を 1 か所に書くかを決める）。印のみ
- 機械: できない（2 つの走っている change の前提の突き合わせ）
- 行き先: docs（`docs/handoff/CH37.md` を置き、見張りと定期起動のタスクの 4 点を後から merge する側の上流へ申し送った）

## C4. CH33 への申し送り（CH35 D2）と change の spec が、CH33 の深掘り Q6 を「決まっていない」と書いたまま。CH33 は既に「最後に届いた時より前は数えず」を選んでいる。申し送りは Q6（送らない記録を時刻から外す）も持たない（走っている change。印のみ）
- 重大度: 低
- 文書: docs/handoff/CH33.md:28
- 要件: FR-35
- 根拠: `docs/handoff/CH33.md:28`「CH33 の深掘り Q6 の推奨は『最後にサーバに届いてから 24 時間』。**CH33 がそちらを選ぶと**、携帯の手元の通知（最後に届いてから）とサーバの判定（最も古い未送信から）で測り方が違う」。
  CH35 `specs/collection-coverage/spec.md:80`「CH33 の深掘りは『最後に届いてから』を推奨していて**決まっていない**」。
  CH33 `deep.md:34-36` Q6 の答え「(推奨のまま: 最後にサーバへ届いた時より前は数えず、届いていない記録が 24 時間を超えたら『届いていない』…)」・`design.md:69`「最後に届いた時と未送信の最も古い記録を積んだ時の遅い方から数える」。条件は成立していて、CH35 D6 の反転条件（:110）の前半にも当たる。
  同じ申し送りの「CH35 D2」の節（:24-30）は、Q6 の答え（D16。携帯は送れない記録の台帳の記録を `unsent_oldest_enqueued_at` から外す・`Outbox.oldest(source)` を台帳の識別子を飛ばす形にする）を持たない。CH33 も `Outbox` の最も古いものを常駐の日数に使う（申し送り :7 の 2.）ので、2 つの change が同じ関数を別々に変えうる
- 直すところ: その文書（`docs/handoff/CH33.md` の CH35 D2 の節を「CH33 は Q6 で最後に届いた時より前を数えないと決めた」に直し、D16 の台帳の扱いを足す。change spec :80 も同じ）。tasks 12.2 が「実装と食い違えば直す」としているので、そこで済む。印のみ
- 機械: できない
- 行き先: docs（`docs/handoff/CH33.md` の CH35 D2 の節を、CH33 が Q6 で「最後に届いた時より前は数えない」を選んだ形に直し、Q6 の台帳の扱い（D14・D16）を足した。change spec `collection-coverage` :80 の「決まっていない」は、C1 の答え（Q7）を写す次の spec の段で直す）

## C5. UI の方向の画面と要件の対応が、どの頁にも出る途切れの帯（FR-35）を持たない
- 重大度: 低
- 文書: docs/ui-direction.md:17
- 要件: FR-35
- 根拠: 改訂後の FR-35（:472）「画面もどの頁でも見出しの上の帯に途切れを出す」。`docs/ui-direction.md:17` S-1 稼働状況の行の「触れる要件」は「FR-54, FR-55, FR-9, FR-34, FR-15」で FR-35 が無く、出所に CH35 も無い。
  どの頁にも乗る帯は、S-7 の行（:23）に「どの画面でも見出しの上に『更新あり』『更新を確かめられていない』の帯が乗る」（ST57 の整合の確認 C9）として書く前例がある。途切れの帯は帯の行き先が S-1（`#/coverage`。CH35 design D9）
- 直すところ: その文書（`docs/ui-direction.md` の S-1 の行に FR-35 と CH35、「どの頁にも途切れ・送れていないの帯が乗る（★ 2026-12-08。CH35 の深掘り Q1）」を足す）
- 機械: できない
- 行き先: docs（`docs/ui-direction.md` の S-1 の行に、どの頁にも乗る途切れの帯と FR-35・CH35 を足した）

## C6. ★ の理由「見張りは収集アプリが壊れていても動き」は、見張りが収集アプリと同じ実行ファイル・同じ設定の読み方・ログオン中だけのタスクであることと合わない
- 重大度: 低
- 文書: docs/requirements.md:475
- 要件: FR-35
- 根拠: FR-35 ★ 2026-12-08（:475）「見張りは収集アプリが壊れていても動き、帯は画面を開けば見える」・本文（:472）「PC の収集アプリが止まっている間は、PC に登録した 1 時間ごとの見張りが同じ判定を問い合わせて知らせ」。
  CH35 design D8: 見張りは「同じ実行ファイルの引数 `watch`」（:122）、「起動の設定（`Config::from_launch`）が自動起動のスクリプトから置き場と端末識別子を読み」（:128）、「`/RU` を渡さない＝ログオン中だけ走る」（:123）。
  実行ファイルそのものが壊れた場合は見張りも同じく壊れる。実例が `docs/collector-setup.md:86`「0.1.0 … の PC の収集アプリは、HTTPS の接続を張る時点で落ちます」（見張りの問い合わせも同じ HTTPS で落ちる）。
  Windows がログオン画面で止まっている間（更新の後の再起動など。サーバはサービスなので動き続ける。FR-108 :1042-1043）も見張りは走らない。守れるのは「プロセスが落ちた・起動を断られた」（CH37 の 11-20 の例）の場合で、要件の文はそれより広く読める
- 直すところ: requirements（★ の理由を「見張りは収集アプリのプロセスが落ちていても動き（ログオン中に限る。実行ファイルが壊れたときは帯だけが残る）」の形に絞る）か leave（design の Risks に同じ代償が書かれていれば足りる）
- 機械: できない
- 行き先: requirements（FR-35 ★ 2026-12-08 追加の理由を「プロセスが落ちていても動き（ログオン中に限る。実行ファイルが壊れたときは帯だけ）」に絞り、末尾の ★ 2026-12-08 補強に C6 を書いた）

## C7. FR-35 は「生存信号が載せる最も古い未送信の時刻」を前提にするが、生存信号が何を載せるかを定める FR-78 にその値が無い
- 重大度: 低
- 文書: docs/requirements.md:507
- 要件: FR-35, FR-78
- 根拠: FR-35 ★ 2026-12-08（:470）「生存信号が載せる『最も古い未送信の記録を積んだ時刻』」。FR-78（:507-509）「THE SYSTEM SHALL … 収集側が稼働していることと、そのソースを**取得できる状態か**（権限・センサ・接続）を稼働記録に残す」。
  収集アプリに値を載せさせる要件は FR-78 にも FR-35 にも無く、FR-35 の文は「載せる」ことを当然とする。値が無い（古い収集アプリ・分からない）ときに今までどおり判定することも要件に無い（change spec `collection-coverage` :70 にはある）
- 直すところ: requirements（FR-78 に「端末から来るソースの生存信号は、そのソースの未送信の件数と最も古い未送信を積んだ時刻を載せる（CH35。FR-35 が使う）」を足す）か leave（change の spec が持つ）
- 機械: できない
- 行き先: leave: 生存信号に未送信の値を載せることは FR-35 の改訂の文（「生存信号が載せる」）と CH35 の change の spec（desktop-collection・device-collection の生存信号の Requirement、値が無いときの判定は collection-coverage :70）が持つ。FR-78 は稼働と取得可否を残す要件のまま成り立ち、食い違いではなく書き足しの余地

## 2. 文書とコード

## K1. 送信契約は「生存信号の原文に載るのは稼働・取得可否・回数と `unused_app_restrictions` だけ」と書くが、PC と携帯の原文には既に `client_version` などが載っている。CH35 の 2 つの鍵を足す Task 12.2 の検証は鍵の有無しか見ない
- 重大度: 低
- 文書: docs/collector-contract.md:789
- 要件: FR-78, FR-35
- 根拠: `docs/collector-contract.md:789-790`「**私的データを原文に入れない。** 生存信号の原文に載るのは稼働・取得可否・回数と、`c01-location` だけの `unused_app_restrictions`（4 つの値）で、位置の値は入らない」。
  コード: PC `crates/collector-windows/src/heartbeat.rs:263-270` の原文は `alive`・`capturable`・`blockers`・`attempts`・`successes`・`client_version`（同 :489-499 の試験 `heartbeat_raw_has_no_private_content` が 6 つの鍵を固定）。
  携帯 `collector-android/app/src/main/kotlin/dev/ashiato/collector/Heartbeat.kt:372-381` は `emitted_at`・`device_id`・`network`・`client_version` も載せる。
  改訂後の FR-35 は原文に `unsent_records`・`unsent_oldest_enqueued_at`（CH35 design D2）を足す前提で、CH35 tasks 12.2 の検証は `grep -q "unsent_oldest_enqueued_at" docs/collector-contract.md` だけなので、:789 の列挙は直されずに残りうる
- 直すところ: その文書（:789 の列挙を今の原文の鍵に合わせ、CH35 の 2 つの鍵を足す。tasks 12.2 の対象に :789 を名指しで入れる）
- 機械: 安く捕まえられる（PC の `heartbeat_raw_has_no_private_content` と携帯の原文の鍵の一覧を、送信契約の列挙と突き合わせる試験。今は無い）
- 行き先: leave: 送信契約は CH35 の tasks 12.2（未着手の下流の Task）で書き直す。C1 の答え（Q7）を写す次の spec の段で、12.2 の対象に `docs/collector-contract.md:789` の列挙を名指しで入れる

## K2. FR-35 の ★ 2026-12-08 は項目の途中（本文の直後）に入っている。`consistency_triage.py` は位置が最後の ★ を「最も新しい ★」と読むので、この監査を名指す ★ を同じ所に置くと鮮度の検査が落ちる
- 重大度: 低
- 文書: docs/requirements.md:473
- 要件: FR-35
- 根拠: FR-35 の ★ は位置の順に 2026-12-08（:473）・2026-10-07（:476）・2026-09-11（:478）・2026-09-10（:483）・2026-10-13 追加（:489）・2026-10-13 補強（:497）。
  `scripts/consistency_triage.py`（harness2）の `newest = lambda t: t[t.rfind("★"):]` は位置が最後の ★（今は ★ 2026-10-13 補強。`docs/audit/2026-10-13-st14-consistency.md` を名指す）だけを見る。
  この監査の基準の head より後に、指摘を受けて FR-35 を直し、この監査を名指す ★ を ★ 2026-12-08 の隣（項目の途中）に置くと、「この監査を名指ししない改訂」として FAIL する
- 直すところ: leave（FR-35 を直すときは、この監査を名指す ★ を項目の末尾に置く。CH34 の FR-8 ★ 2026-12-07 は末尾に置いている）
- 機械: 捕まえられた（`check_chain.py` の鮮度の検査が FAIL する。ただし理由の文は位置の話を言わない）
- 行き先: leave: この監査を名指す ★ は FR-35 の項目の末尾（★ 2026-12-08 補強）に置いた。`consistency_triage.py` は通る

## 未確認

- CI の `check_chain.py` の FAIL が CI で消えるか。手元の `consistency_triage.py . <この監査>` は行き先の空 9 件だけを FAIL にし、「名指ししない改訂」は出ない（基準の head 45f47c2a の後に `docs/requirements.md` は変わっていない）。CI では走らせ直していない
- PC で 1 件ごとに断られ続ける記録（C1）が本番に今あるか。PC のログ `send_rejected` を見ていない
- ST58 の更新の自動の戻し（新しい版が 1 分以内に動き出さなければ前の版に戻す）が、CH35 の見張りのタスクを登録した後に起きうるか。起きれば Migration 4（前の版は `watch` を知らず収集アプリとして起動する）の手で消す手順を誰も踏まない。見張りの登録が新しい版が動き出した後か前かを確かめていない
- 本人の PC で、`/RU` を渡さない `schtasks /Create /SC HOURLY` が昇格なしで通るか（CH35 が確かさ 1 として確認バッチ 13.1 に回している）
- 本番の 11-23〜12-01 の間、PC がログオンしたままだったか（C6 のログオン画面の場合に当たるか）

## 触らなくてよいと判断したもの

確かめて食い違わなかったもの:

- `docs/stories/stories.json:335`（ST14 の価値と完了の判定）: 「位置の収集を 18 時間以上止めると通知が来る」ほか 5 つは改訂で消えた前提を持たない。送れていない場合を足しただけで、どれも成り立つ
- `docs/stories/INDEX.md:38,190,218,265,273,443`: どれも ST14 が判定を作る・退役・主観の除外の経緯で、改訂に触れない
- `docs/handoff/ST14.md:110-131`・`docs/handoff/ST44.md:17,23`・`docs/handoff/ST47.md:16,17`: `c01-clock`・本人が書くソースの除外・収集アプリの資格情報で `/outages` を読めること・書庫の 75 日。どれも閉じたか、改訂後もそのまま成り立つ（`/outages` は `collector_scope.rs:15` の許可のまま）
- `docs/network.md:39`「落とした電話の値で … 記録の中身を返さない次の 5 つの読み: … `GET /outages`」: 足すのは理由（`stopped`/`not_sending`）と最も古い未送信の時刻で、記録の中身ではない
- 画面の帯が `/outages` を読めること: `lib.rs:1118-1131` の `authorize` は画面のログインの呼び手を通し、衛星だけを 403 にする。`Root.tsx:20-25` の `Bands` はどの頁にも付く
- 正典の Scenario のテストの印: `scripts/check_scenarios.py .` の担保なし 100 件はすべて `openspec/changes/ch35-surface-undelivered-records/` の未実装の Scenario（下流が印を置く）。正典の側に担保なしは無い
- 正典 `collection-coverage` の「途切れの判定の対象は登録簿の印と記録の出どころで決まる」（:1209）と「版を足しても、稼働状況と途切れの判定は変わらない」（:2047）: 前者の除外は CH35 spec :72 が送れていない場合にも当て、後者は `collector_version` を入力にしない規則で、未送信の値は版ではない
- 正典 `collection-coverage` の「記録も生存信号も来ない期間は途絶として残る」（:382。FR-80）: 格子に「送れていない」を出さないことは CH35 design の Non-Goals に明示され、FR-35 ★ 2026-10-13 C5 が既に「格子と通知で測り方が違う」を認めている。帯から稼働状況へ行っても「送れていない」は格子に見えないが、要件どうしは食い違わない
- `docs/production-prep.md:244`（停止の検知「実装は ST14 の担当」）: 製造準備の時点の記録。見張りと帯を足しても「仕組みは要件側にある」は成り立つ
- 正典 `device-collection/spec.md:570`・FR-9 (3)（:209）の「途絶の通知（FR-35）は S-01 が出す／判定するので、自宅 PC が止まっている間は鳴らない」: 見張りも帯もサーバの判定を読むので、PC ごと止まれば鳴らないことは変わらない（「出す」の語の古さは 2026-10-13 の C11 から残るもので、この改訂の差ではない）
- `docs/brief.md` の「change が旧要件の項目を変えるときは … 『→ CHxx（日付）で openspec/specs/… に置き換え』を足す」: FR-35 は置き換えでなく本文に足す改訂で、CH34 の FR-8 と同じく ★ で書き、`review_triage` も ★ を求める（CH35.md「要件へ戻すもの」）
- FR-106（開発版が正式版の自動起動・通知を取り合わない）: CH35 D8 は見張りの名前を `ashiato-collector-watch` / `-dev` に分けている
- 語の揺れ: 改訂は概念の名前を変えていない（「途切れ」「途絶の通知」の混在は以前から）

経緯・記録で、本文ではないもの:

- `openspec/changes/ch35-surface-undelivered-records/` の review・deep-questions・go.json・provisional の記録、D2・D17（別に処理中）
- `openspec/changes/ch38-satellite-derived-reads/` の FR-35 の名指し（「衛星の記録は途絶の通知に乗らない」）: 改訂は衛星のソースを対象に足していない
