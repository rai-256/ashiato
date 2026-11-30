# 整合の確認 — FR-68・FR-69・FR-70・FR-109・NFR-9・扉 24 を ST31 の深掘り第 1 回の答えで改訂した（2026-11-30）

- 基準: `ed24232b1fabf934b525a678a5ed26597afa44db`..`83620e49dc91378850b9fdd7cc27ea335af13a21`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base ed24232b1fabf934b525a678a5ed26597afa44db`（改訂した要件 5 件・扉 1 項）:

- FR-68（改訂）: `docs/collector-contract.md:509`・`docs/handoff/ST31.md:16,24`・`docs/production-prep.md:74`・`docs/stories/INDEX.md:55`・`docs/stories/stories.json:753`・`openspec/changes/st30-daily-weekly-backup/`（`design.md:22`・`review/deep.md:13,74,103,140`・`review/spec.md:63,65`）・`openspec/changes/st31-offsite-encrypted-copy/`（`deep-questions.json:25,284,295,346`・`deep.md:18,131`・`defaults.md:12,18`・`premises.md:6`・`review/deep.md` 12 か所）・`openspec/specs/desktop-collection/spec.md:167`
- FR-69（改訂）: `docs/handoff/ST31.md:24`・`docs/handoff/ST32.md:24`・`docs/stories/INDEX.md:55`・`docs/stories/stories.json:754`・`st30-daily-weekly-backup/`（`deep-questions.json:336`・`defaults.md:19`・`design.md:22`・`review/deep.md:74`・`review/spec.md:63,65`）・`st31-offsite-encrypted-copy/`（`deep-questions.json:17,25,31,52`・`deep.md:11,101,132,134`・`premises.md:6`・`review/deep.md:9,24,54,56,58`）
- FR-70（改訂）: `docs/handoff/ST31.md:9,22,24,25,26`・`docs/handoff/ST32.md:17`・`docs/production-prep.md:74`・`docs/stories/INDEX.md:54,55,569`・`docs/stories/stories.json:714,755`・`st30-daily-weekly-backup/`（`deep-questions.json:25,26`・`design.md:22`・`proposal.md:6,18,33`・`provisional-review.md:3,8,16`・`review/deep.md`・`review/spec.md`・`specs/data-durability/spec.md:211,234,278,373`）・`st31-offsite-encrypted-copy/`（`deep-questions.json:137,346`・`deep.md:32,92,133`・`defaults.md:58,60`・`review/deep.md`）
- FR-109（改訂）: `docs/handoff/ST32.md:5`・`docs/handoff/ST55.md:5,10,12,15`・`docs/stories/INDEX.md:79,536,546`・`docs/stories/stories.json:715,1332,1428`・`st30-daily-weekly-backup/`（`base/distribution.md`・`deep.md:52,82,88`・`design.md:119,121,122,207`・`premises.md:18`・`proposal.md:23,34`・`specs/data-durability/spec.md:486`・`specs/distribution/spec.md:14,86,185,367,368,434,437,486,488,528,530` ほか）・`st31-offsite-encrypted-copy/`（`deep.md:11,101,134`・`defaults.md:82`・`review/deep.md`）・`st59-change-password-from-web/`（`deep-questions.json:58`・`proposal.md:5`・`review/deep.md:9`）・`openspec/specs/data-durability/spec.md:36`・`openspec/specs/device-collection/spec.md:1877`・`openspec/specs/distribution/spec.md:1459,1528,1614,1665,1697,1896,1977,2013,2015,2048`
- NFR-9（改訂）: `docs/handoff/ST31.md:8,10,12,24`・`docs/production-prep.md:73`・`docs/stories/INDEX.md:55`・`docs/stories/stories.json:756`・`st30-daily-weekly-backup/`（`review/deep.md:140`・`review/spec.md:63`）・`st31-offsite-encrypted-copy/`（`deep-questions.json:63,337,346,352`・`deep.md:18,65,135`・`premises.md:16`・`review/deep.md`）・`openspec/specs/device-collection/spec.md:1987`
- 扉#24（改訂）

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [warn] SHALL が 2 つ以上ある FR 1 件（要件を割る）: FR-109（★ 2026-11-28 の地の文「本文の SHALL に」を数えている。base でも同じ本文。下の「触らなくてよい」）
- [FAIL] 整合の確認の後に要件が変わった: FR-109, FR-68, FR-69, FR-70, NFR-9, 扉#24（この監査がそれに当たる）
- 検査 10（判断の日より新しい訂正）は何も出していない。FR-70・FR-109 を satisfies に持つ ST30 は `judged` が 2026-11-28 で ★ 2026-11-30 より古いが、change を持つので検査の外（`scripts/check_chain.py:217`）

走っている change（`openspec/changes/` の archive 以外）は `ch21-trial-use-before-verify`・`ch26-nightly-vulns-cleanup`・`st30-daily-weekly-backup`（枝 `feat/st30-daily-weekly-backup` で実装 12/14）・`st31-offsite-encrypted-copy`（この改訂の元。deep 第 1 回の答えまでで仕様はまだ無い）・`st42-satellite-api-contract`・`st59-change-password-from-web`・`st61-auto-version-bump`。
この改訂を受けるのは `st30`（拠点内の組の述べ方）と `st31`。その中の食い違いは末尾に印だけを置き、差し戻しを書かない。

## 1. 改訂後の要件と、ほかの文書

## C1. FR-109 の ★ 2026-11-30 は組の形を「ST31 の spec が決める」とするのに、ST31 の satisfies に FR-109 が無い
- 重大度: 中
- 文書: docs/stories/stories.json:752
- 要件: FR-109, FR-69
- 根拠: requirements.md:1045「暗号化を入れたときの組の形は **ST31 の spec が決める**」。stories.json の ST31「"satisfies": ["FR-68", "FR-69", "FR-70", "NFR-9"]」。FR-109 を持つのは ST30（走っている）と ST55（archive 済み）だけで、どちらも暗号化した組を作らない（`st30-daily-weekly-backup/design.md:22`「拠点外へ送ること・暗号化・12 か月の保持」は Non-Goals）。暗号化した組にも FR-109 の権限・置き場（外付けを含む）・FAT を断る規則が要るが、ST31.md に FR-109 の本文が写らない。2026-11-28 の監査の C4（ST30 の spec が決めると書いて satisfies に無い）と同じ形
- 直すところ: stories（ST31 の satisfies に FR-109 を足して make_story.py で貼り直し、INDEX の ST31 の行も合わせる）
- 機械: 安く捕まえられる（★ が「ST<NN> の spec が決める」と名指しする FR が、その Story の satisfies に無ければ warn。2026-11-28 の C4 で出した案がまだ入っていない）
- 行き先: stories（ST31 の satisfies に FR-109 を足した）

## C2. FR-69 の本文（SHALL）は「バックアップの暗号化を切れる」のままで、拠点外も切れると読め、FR-68・NFR-15 とぶつかる。狭める中身は ★「補足」にだけある
- 重大度: 中
- 文書: docs/requirements.md:949
- 要件: FR-69, FR-68, NFR-15
- 根拠: requirements.md:949「**FR-69**: THE SYSTEM SHALL **バックアップの暗号化を、設定で有効・無効に切り替えられる**ようにする。」、:950「**切り替えは拠点内のバックアップに効く。拠点外へ送る写しは、切り替えに依らずいつも暗号化する**」、:1582「拠点外に出るのは暗号化されたバックアップのみとする」。本文だけ読むと案 C（切ったら暗号化せずに送る。`exported`）が要件を満たす。狭める改訂なのに「補足」で、旧い本文も残していない（同じ項の作法は、2026-11-28 の C1 で FR-109 の本文の SHALL を書き直した形）。切り替えの既定（入り・切り）も本文・★・[NEEDS CLARIFICATION] のどれにも無く、`st31-offsite-encrypted-copy/deep.md:110`「切り替えの既定」に残る
- 直すところ: requirements（本文を「拠点内のバックアップの暗号化を、設定で有効・無効に切り替えられる。拠点外へ送る写しはいつも暗号化する」の形にし、旧い本文を ★ に残す）
- 機械: できない
- 行き先: requirements（FR-69 の本文に「拠点内の」を足し、旧い本文を ★ に残した）

## C3. FR-68 の ★ が「Tailscale の網の中で送る」と事業者の名前を要件に書いた。PERM-7 は事業者の名前を要件に書かないと決めている
- 重大度: 中
- 文書: docs/requirements.md:947
- 要件: FR-68, PERM-7
- 根拠: requirements.md:947「**保管先は、本人が自宅の外の別の場所に置いた本人の機器**（**Tailscale の網の中で**送る）」。:1301-1303（PERM-7 ★ 2026-09-08）「商用化を決めたので、**特定の事業者の名前を要件に書けなくなった** —— 相手の条件が変われば要件が壊れ、配布した全利用者に波及する。既定の手段は引き続き Tailscale とし、実装上の既定として `docs/production-prep.md` に置く（EXT-K / EXT-L）」。:1627「既定の手段は Tailscale」。本人の答えの逐語は「自分の別の場所の機器」だけで（`deep-answers-1.txt` Q2）、「Tailscale の網の中で送る」は問いの context の文（`deep-questions.json` Q2）。★ は「本人の選択」の括弧の中に置くので、Tailscale まで本人が選んだように読める。EXT-L（Personal は非商用・6 users）の依拠の欄は「PERM-7, NFR-9」で FR-68 が無い（:1732）。あわせて、配った利用者に「自宅の外の自分の機器」が無いときの扱い（保管先を設定するまで送らない — `defaults.md` C2）は要件に出ず、扉 23「採る」を満たすか読めない
- 直すところ: requirements（「利用者が許可した私設網の中で。既定の手段は Tailscale」に言い換え、EXT-L の依拠に FR-68 を足す。実装上の既定は production-prep.md）
- 機械: できない（FR・PERM の本文と ★ に事業者の名前があれば warn を出すだけなら安い）
- 行き先: requirements（Tailscale の名前を外し、許可した私設網の内側と書いた）

## C4. NFR-9 は、導入後に端末が数えた量で試算し直してから保管の設計を決めるとしたまま、★ 2026-11-30 は数えずに保管先を決めた。申し送りと正典の読み出しの宛先が前提ごと消えている
- 重大度: 中
- 文書: docs/handoff/ST31.md:9
- 要件: NFR-9, NFR-6
- 根拠: requirements.md:1391「拠点外の保管の設計（ST30 / ST31）は、**導入後に端末が数えた量で費用を試算し直してから決める**（`docs/handoff/ST31.md`）」。:1392「保管先を本人の別の場所の機器にした（FR-68）ので、保管の料金はかからない見込み」。`deep.md:19` の Q2「**端末が数えた量は、答えに書かれていない**」。handoff/ST31.md:9-10「導入後に端末が数えた量 … 費用を試算し直し、完了の判定「月 100 円以内」に収まる保管の形を決める」。★ は旧い条件（:1391）を取り消しても満たしてもいない。量の問いは「費用」でなく「機器の空き」に変わったのに、空きは要件にも完了の判定にも無い。正典 device-collection/spec.md:1987 の導出元「整合の確認 C8（ST31 の試算の入力。`docs/handoff/ST31.md`）」も試算の入力として残る
- 直すところ: requirements（NFR-9 の ★ 2026-11-30 に「2026-10-17 の『試算し直してから決める』は、保管の料金がかからない保管先にしたので当てない。量は機器の空きとして見る」を足す）と その文書（handoff/ST31.md の C8 の節に ★ を足す）。正典の導出元は leave
- 機械: できない
- 行き先: requirements（NFR-9 の ★ に、試算し直しを当てないと書いた。docs/handoff/ST31.md にも ★ を足した）

## C5. 完了の判定「月あたりの費用が 100 円以内」と NFR-9 が、機器の電気代を数えるかを決めていない。数えれば Q2 の答えは上限を越えうる
- 重大度: 中
- 文書: docs/stories/stories.json:770
- 要件: NFR-9
- 根拠: requirements.md:1387「完成品の**運用コスト**は **月 100 円以内**」（保管の料金とは限定していない）。:1392「**保管の料金**はかからない見込み」。stories.json の ST31 の done「月あたりの費用が 100 円以内に収まっている」。Q2 の選択肢の cost は「自宅の外に動き続ける PC や NAS を用意し、面倒を見る」で、電気代・機器代を本人に見せていない（`deep-questions.json` Q2 の gain は「月の費用が 0 円」）。`deep.md:125`「機器の電気代は数えない読みでよいかを確かめる」は spec の段へ送られている。NFR-9 を旧来どおり「運用コスト」と読むと、動き続ける機器の電気代（常時 5 W でも月 3.6 kWh）は 100 円前後になりうる（電力の単価と機器は確かめていない）
- 直すところ: requirements（NFR-9 の ★ に数えるものを書く）。値の解釈は本人に聞く（ask）か、`deep.md:125` のとおり spec の段で本人へ返す
- 機械: できない
- 行き先: leave: spec の段が、電気代を数えない読みを仮に置いて GO 資料で本人に見せる（deep.md に名指しした）

## C6. FR-70 の ★「12 か月より前の写しは消す」と完了の判定「それより古いものは消えている」に、消さない例外（最新の写し・時計が狂った回・紙を失って替えた前の保管庫・アンインストール後）が無い
- 重大度: 中
- 文書: docs/requirements.md:952
- 要件: FR-70
- 根拠: requirements.md:952「**拠点外の 12 か月より前の写しは消す。**」、stories.json の ST31 の done「拠点外に 12 か月分が残っており、**それより古いものは消えている**」。`st31-offsite-encrypted-copy/defaults.md` C5「PC が長く止まっていても、拠点外に残る**最新の写しは消さない**」「時計が狂った回は消さない」、C12「前の保管庫は 12 か月の保持が済むまで残してから消す（**本人の操作で**）」、C14「消す（アンインストール）とき、拠点外の保管庫は**消さずに残す**」。例外は問い Q4 の context で本人に見せてあるが、要件と完了の判定には無いので、字どおりの Scenario・検査を書くと、最後の 1 つを消す試験（PC が 1 年止まって戻した日に唯一の拠点外の写しを失う側）になる。拠点内の側（正典になる前の `st30-daily-weekly-backup/specs/data-durability/spec.md` の「最新の完全とそれに続く増分の組を、期間を過ぎても消さない」）は要件でなく spec に例外を持つ
- 直すところ: requirements（FR-70 の ★ に「最新の写しと、時計が狂った回は消さない」を足す）と stories（done に「最新の写しは残る」を足す）
- 機械: できない
- 行き先: requirements（FR-70 の ★ に消さない例外を書き、完了の判定にも足した）

## C7. ST32 への申し送りの「DB の本文は最長 12 か月」は言い過ぎで、C6 の例外では 12 か月を越えて残る
- 重大度: 低
- 文書: docs/handoff/ST32.md:17
- 要件: FR-70, FR-51
- 根拠: handoff/ST32.md:17「DB の本文は**最長 12 か月**、書庫の元のファイルの本文はその後も」。C6 の例外（最新の写しは消さない・時計が狂った回・アンインストール後に残る保管庫・本人の操作で消す前の保管庫）では 12 か月を越える。FR-70 の ★（:952-953）は「最長」を書いていない。ST30 の review/impact.md:72 でも「最長およそ 37 日」と言い切った文が、保持の走らない組があるとして指摘されている（同じ型）
- 直すところ: その文書（「通常は 12 か月。消さない例外の間はそれより長い」に直す）
- 機械: できない
- 行き先: docs（docs/handoff/ST32.md の言い過ぎを直した）

## C8. 扉 24 の ★ は「送り始める前に書き写しを確かめる」だけを言い、拠点内の暗号化を入れる側の鍵（同じ鍵か・書き写しの確かめ）を決めていない
- 重大度: 中
- 文書: docs/requirements.md:1882
- 要件: FR-69, FR-109
- 根拠: requirements.md:1877-1883 の扉 24「**紙の写しが本体** —— PC の故障で資格情報ストアごと失うと「バックアップはあるが開けられない」になる」「★ 2026-11-30 … 書き写しを確かめてから**送り始める**」（関与要件: FR-68, FR-69）。FR-69 の ★（:950）で暗号化の切り替えが拠点内に効くようになり、拠点内の組も鍵を失うと開けない（`deep.md:110`「入れた後に鍵を失うと、拠点内の組も開けなくなる」）。いまの拠点内の組は暗号化しないので（ST30）、入れた側は扉 24 の「紙が本体」の守りの外に置かれる。`deep.md:111` は「扉 24 と Q6 に沿わせ、書き写しを確かめるまで入れさせない」を spec へ送るが、要件側の受け皿が「送り始める」の字面だけ。送る設定をせずに拠点内の暗号化だけを入れた人は、書き写しの確かめを通らずに鍵の掛かった拠点内の組だけを持ちうる（失われるものがある: 唯一の写し）
- 直すところ: requirements（扉 24 の ★ を「…確かめてから、送り始め・拠点内の暗号化を入れる」に広げ、鍵が同じか別かは spec の段で決めると書く）
- 機械: できない
- 行き先: requirements（扉 24 の ★ を、拠点内の暗号化を入れるときにも広げた）

## C9. 扉 24 の決定の置き場 production-prep.md A-3 と、INDEX の扉 24 の期限の行が、Q6 と新しい効く範囲を受けていない
- 重大度: 低
- 文書: docs/production-prep.md:73
- 要件: FR-68, FR-69
- 根拠: production-prep.md:73「鍵・資格情報の保管 | **Windows の資格情報ストアに置き、復旧用の写しを紙で 1 部物理保管する**（扉 #24、2026-09-08 に本人が決定）」に、★ 2026-11-30 の「鍵は機械が作り、書き写しを確かめる」が無い。INDEX.md:355「#24 バックアップ暗号鍵の保管方式 | **初回バックアップの実行前** | ST31」—— 初回バックアップは ST30 で、暗号化しない形で先に走る（`st30` の design Non-Goals）。扉は 2026-09-08 に決着済み（production-prep.md:94-96「前倒しで閉じた」）なのに、INDEX は期限のまま。:74 の扉 34 の「FR-68 の拠点外の保管先へ本人が手で置く写し」と docs/release.md:23「拠点外の保管先に 1 部」は、保管先の実体（本人の別の場所の機器）が決まっても字面は成り立つ
- 直すところ: その文書（production-prep.md:73 に ★、INDEX.md:355 の期限を「決定済」の形に）
- 機械: できない
- 行き先: docs（production-prep.md と INDEX の扉 24 の行を直した）

## C10. INDEX の ST30 の行の satisfies に FR-109 が無い（stories.json と食い違う）
- 重大度: 低
- 文書: docs/stories/INDEX.md:54
- 要件: FR-109
- 根拠: INDEX.md:54「| [ST30](ST30.md) | … | 4 | FR-66, FR-67, **FR-70, NFR-5** | ST09 | 20, 23 |」。stories.json の ST30「FR-66, FR-67, FR-70, FR-109, NFR-5」、ST30.md は FR-109 を載せる。全 Story の INDEX の行と stories.json の satisfies を突き合わせると、食い違うのはこの 1 行だけ。base（ed24232b1）でも同じで、2026-11-28 の監査の C4 の直しが INDEX に届いていない。ST31 の行は今回 FR-70 を足して揃えた
- 直すところ: その文書（INDEX.md:54）
- 機械: 安く捕まえられる（`check_chain.py` が INDEX の行の satisfies と stories.json を突き合わせる。今は突き合わせない）
- 行き先: stories（INDEX の ST30 の行に FR-109 を足した）

## C11. INDEX の capability の表で、ST31 は `data-durability` だけ。拠点外の守り（`data-sensitivity`）とインストーラの口（`distribution`）に載っていない
- 重大度: 低
- 文書: docs/stories/INDEX.md:110
- 要件: FR-68, FR-69, NFR-15
- 根拠: INDEX の `data-durability` の行にだけ ST31 がある。`data-sensitivity` の行（ST24, ST28, … ST59）と `distribution` の行（ST30, ST48, … ST64）に ST31 は無い。`deep.md:123`「正典 `data-sensitivity` の「本システムは記録の写しを拠点外に置かない」を MODIFIED にする」、`deep.md:116`「ST30 の仕様（`distribution` の `backup-dir` の Requirement …）を書き直す」、`defaults.md` C2「`backup-dir` と同じくインストーラのサブコマンド」。走っている change の後の段（spec）が INDEX に訂正を書く慣行（ST30 の 2026-11-27 の訂正）なので、その段で足す
- 直すところ: leave（spec の段が INDEX の訂正として書く）か stories
- 機械: できない（spec の段の delta の capability と表の照合は別の検査の範囲）
- 行き先: leave: spec の段が delta と一緒に INDEX を直す（deep.md に名指しした）

## C12. 配布物として Linux（ST60）には拠点外へ送る口も鍵の置き場も無く、FR-68〜FR-70 を Linux で満たす Story・申し送りが無い
- 重大度: 低
- 文書: docs/handoff/ST60.md:1
- 要件: FR-68, FR-69, FR-70, FR-131
- 根拠: `defaults.md` C8「Linux の配るサーバ（ST60）は**送る口を持たない**。資格情報ストアは Windows のもの」。扉 24「**Windows の**資格情報ストアに置き」。FR-131 は「S-01（D-01 を含む）を、Windows のほかに Linux にも入れて動かせる形で配る」。ST60 の done 3 本と `docs/handoff/ST60.md` に「バックアップ」「FR-66」「FR-68」の語は無い（grep で 0 件）。★ 2026-11-30 の FR-68・FR-69 は Windows に限っていない
- 直すところ: 凍結していない Story への申し送り（`docs/handoff/ST60.md` に、Linux のバックアップ・拠点外・鍵の置き場を ST60 の上流で決める）か leave（ST30 の段からの既定）
- 機械: できない
- 行き先: handoff ST60（docs/handoff/ST60.md に申し送った）

## C13. 要件の 1 行要約が、暗号化の切り替えを拠点外の写しの隣に「暗号化は設定で切り替えられる」とだけ書く
- 重大度: 低
- 文書: tools/requirements_brief.py:109
- 要件: FR-69, FR-68, NFR-9
- 根拠: requirements_brief.py:108-109「"FR-68": "完全バックアップは暗号化して拠点外に送る"」「"FR-69": "暗号化は設定で切り替えられる"」。並べて読むと拠点外の暗号化を切れると読める（Q1 の問いの起点になった読み）。:134「"NFR-9": "運用コストは月 100 円以内（拠点外バックアップの分だけ）"」は 0 円の見込みになった後も成り立つ
- 直すところ: その文書（FR-69 を「拠点内のバックアップの暗号化は設定で切り替えられる（拠点外はいつも暗号化）」に）
- 機械: できない
- 行き先: leave: 上流はコードを書かないので、ST31 の tasks に置く（deep.md に名指しした）

## C14. 本文ごと消すときの確認は「消えずに残るもの」を並べて「ディスクの痕跡は次の書き直し（毎晩 3:30）で消える」と言い切るが、拠点外の写し（と拠点内の組）に残ることを並べない
- 重大度: 中
- 文書: openspec/specs/record-deletion/spec.md:450
- 要件: FR-70, FR-51, FR-52
- 根拠: record-deletion/spec.md:450-451「消えずに残るもの —— … 書庫の写しの数・本人のフォルダの書庫・書き出したファイル・DB のファイルに残る痕跡が次の書き直し（毎晩 3:30）まで残ること」・:1010・:1043-1044、画面 `web/src/messages.ts:390`「消えずに残るもの: …。ディスクの痕跡は次の書き直し（毎晩 3:30）で消えます。」。requirements.md:952-953（FR-70 ★ 2026-11-30）「本文ごと消した記録（FR-51）の本文が、消す前に送った写しに残ること … は受け入れる」。FR-51 の本文と ★（requirements.md:714-727）は確認に出すものを書庫の写しだけ挙げ、FR-70 の ★ への参照が無い。本人は深掘り Q5 で、確認の文に出す案 B を見たうえで案 A（出さない）を選んだので、足さないのは本人の答えのとおり。ただし「残るもの」の一覧が網羅の形をしているので、並べない以上「消えた」と読める（FR-51・FR-52 から FR-70 を引けない）
- 直すところ: requirements（FR-51 の ★ に「拠点外の写しと拠点内の組に残ることは確認に出さない。本人の選択（ST31 Q5・FR-70）」を足し、戻す手順 ST32 の消し直しを参照する）か leave
- 機械: できない
- 行き先: leave: 確認の文に出さないのは本人の答え（Q5）。FR-70 の ★ が FR-51 を名指ししている。GO 資料に書く（deep.md に名指しした）

## 2. 文書とコード

## K1. production-prep.md A-3 は「鍵・資格情報の保管: Windows の資格情報ストア」と書くが、コードに資格情報ストアを読み書きする所は無く、インストールした形の秘密は平文の `settings\server.json`・`owner.json`
- 重大度: 中
- 文書: docs/production-prep.md:73
- 要件: FR-109, FR-110
- 根拠: production-prep.md:73「鍵・資格情報の保管 | **Windows の資格情報ストアに置き**…」。コード: `crates/installer/src/secrets.rs:81-83`（`settings_path` = `settings\server.json`）・`:70-74`（`owner.json`）・`:130-138`（`InstallSecrets` の `api_token`・`web_session_key` など）。`grep -rin "wincred\|CredRead\|CredWrite\|keyring\|資格情報マネージャ"` は `crates`・`tools`・`Cargo.lock`・`docs/*.md`・`openspec/specs` に 1 件も当たらない。FR-109 の本文は「DB の合言葉・設定」を ProgramData の置き場に置くと決めていて、表の項目名「鍵・**資格情報**」と合わない。扉 24 はバックアップの鍵だけの決定で、行の題が広い。バックアップの鍵そのものは未実装（ST31）で、資格情報ストアに書けるかは確かめていない（`defaults.md` C7・`premises.md` P6）
- 直すところ: その文書（行の題を「バックアップの暗号鍵」に絞り、DB の合言葉などは FR-109 の置き場と書く）
- 機械: できない
- 行き先: docs（production-prep.md の行の題を絞った）

## K2. 「サーバは外へ送る部品を持たない」の検査（check-offsite.sh）は crate の名前だけを見る。restic を同梱して別プロセスで起こす形（Q3）では、一覧から外すものが無いまま緑になる
- 重大度: 中
- 文書: tools/check-offsite.sh:9
- 要件: FR-68, NFR-15
- 根拠: check-offsite.sh:9「暗号化されたバックアップの送り手を足す Story は、下の一覧から**その crate だけを外し**、spec を MODIFIED にする」、:44「`cargo tree -p ashiato-server -e normal --prefix none | scan`」。正典 data-sensitivity/spec.md:344「サーバに、外部の宛先へ記録を送る部品（HTTP の送り手・メールの送り手・**外部の保管庫の手**）を持たせない」・:349「暗号化されたバックアップの送り手を足すときは、この Requirement を MODIFIED にして**その部品だけを開ける**」・:352 の Scenario「クラウドの保管庫の SDK … 一覧と突き合わせる」。Q3 の答えは「restic を同梱して 1 つの保管庫へ送る」（`deep.md:25`）で、送り手は crate でなくサーバが起こす子プロセス。crate の一覧は変わらず、検査は ST31 の前も後も同じく通るので、「その部品だけを開けた」ことも「ほかの実行ファイルを起こしていない」ことも守られない。check-offsite.sh:7-8 の「限界」も子プロセスの起動を挙げていない。検査は CI の `.github/workflows/ci.yml:154-155` で走る
- 直すところ: 走っている change（st31）の spec が Requirement を MODIFIED にするときに、起こしてよい実行ファイルの一覧の検査を足す。check-offsite.sh:9 の「crate だけを外す」の指示も合わせて直す（leave にして spec の段へ渡すなら、その旨を書く）
- 機械: 安く捕まえられる（`crates/server/src` の `Command::new` の引数を許可の一覧と照らす。今の製品コードで起こすのは `migrate_backup.rs:122` の `pg_dump` だけ。枝 `feat/st30-daily-weekly-backup` は `pg_basebackup`・`pg_verifybackup` を `backup/run.rs` で起こす）
- 行き先: leave: spec の段が data-sensitivity の MODIFIED と一緒に検査を足す（deep.md に名指しした）

## 未確認

- 本人の別の場所の機器（OS・場所・空き・電気代）は答えに無く、`deep.md:19` のとおり確かめられていない。restic の送り方（SFTP など）・`prune` の権限・Tailscale の網の内側へサービスのアカウントから届くかは、この repo では試していない（`premises.md` P3・P4・P8〜P11 は確かさ 1〜2）
- Windows の仮想のサービスのアカウント（`NT SERVICE\ashiato-server`）が資格情報ストアに書けるかは試していない（`defaults.md` C7）。拠点内の組を暗号化した形で `pg_combinebackup`・`pg_verifybackup`・ハードリンク・外付けの ACL が動くかも、Windows の実機・外付けで試していない
- 電気代の見込み（C5）は推測で、機器も単価も確かめていない
- 「最新の写しにある消去の記録から消し直せる」（`docs/handoff/ST32.md` の Q5 の節）は、表が在ること（`migrations/202610240500_record_purge.sql` の `core.erasure_operation`・`core.erasure_span`・`core.erasure_ledger`）まで見た。書庫の分・前の版を含めて実際に当て直せるかは試していない。最新の写しを取った後に消した分が写しに無いことは申し送りに書いてある
- ST32（復元テスト）は、PC を失った想定で紙だけから機器へ入る手立て（Tailscale のアカウント・機器の合言葉）が通るかを、まだ誰も確かめていない

## 触らなくてよいと判断したもの

走っている change（`st30-daily-weekly-backup`。枝で実装 12/14）が受けるもの（印だけ）:

- `openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md:89`（「拠点内の組は暗号化しない」）・`design.md:22`（Non-Goals）・`design.md:259`（Risks）・`defaults.md:19`（「暗号化は FR-69 で切れる」—— 拠点外はいつも暗号化になったが、結論「秘密を写さない」は変わらない）・枝の `docs/install.md:26`「組は暗号化していません」: ST30 の時点では正しい。書き直すのは ST31 の spec（`deep.md:116`）で、ST30 へ戻さない
- `docs/stories/ST30.md` の FR-70・FR-109 の写しは ★ 2026-11-30 を含む（FR-109 は切り詰めで末尾が落ちる）。ST30 の done（拠点内の 30 日分）は改訂で変わらない
- 失われるもの: なし（uncaptured / discarded / exported / rewrite-all のどれにも当たらない）
- `docs/handoff/ST32.md` は、この枝と `feat/st30-daily-weekly-backup` が末尾に足していて content conflict になる（`git merge-tree` で確認。`docs/handoff/ST31.md` は衝突しない）。どちらの節も残す形で解く。枝の Q6 の節（ST30 Q6 → ST31・ST32）は、ST31 への分は今回の Q5 が答え、ST32 への分は新しい Q5 の節と重なる（同じことを二度問わない）

走っている change（`st31-offsite-encrypted-copy`）の中（印だけ。仕様はまだ無い）:

- `defaults.md` の本文が古い読み（C1 末尾「暗号化を切っている間（Q1 の推奨）は送らず」・C9「S3 互換の置き場」・C14「費用がかかり続ける」）のままだが、冒頭の注記と `deep.md` の読み替え（C1・C2・C6・C9・C12・C14）が優先を書いている。`premises.md` の P1・P2・P7・P9 も `deep.md:102` が支えを外したと書く
- `deep.md:57`（Q8「消す権限」を「自分の機器に入る鍵（または合言葉）に消す権限」と読む）は、保管先の箱の鍵より広い権限（機器の中のほかのもの、扉 34 の署名鍵の控えにも届きうる）になる。扉 34 の控えは USB と紙の合言葉が別にある。C13「自分の保管庫の中だけ」を spec が機器のアカウントの範囲で守る。失われるもの: なし（控えの 2 か所のうち 1 か所の守りが弱まりうる）
- `docs/briefs/ST31.html`・`ST31-deep.html` は改訂の前の完了の判定と 3 件の要件を載せる生成物（`story_brief.py ST31` で作り直せる。本文に「元を信じること」とある）
- `docs/handoff/ST31.md:24-26` の R7（FR-70 を ST31 へ）は今回 satisfies に足したので済み（申し送りは書いた時点の記録）

正典で、改訂が変えないもの:

- `openspec/specs/data-sensitivity/spec.md:339-350`（「拠点外に置かない。ただし暗号化されたバックアップを除く」）は改訂の前後で同じ向き。サーバの部品の条項は K2、MODIFIED は `deep.md:123` が予定している
- `openspec/specs/desktop-collection/spec.md:167`・`docs/collector-contract.md:509`（FR-66 / FR-68 の名指し）は、バックアップへ入る順だけを述べ、改訂で変わらない
- `openspec/specs/data-durability/spec.md:36`・`device-collection/spec.md:1877`・`distribution/spec.md:1459` ほかの FR-109 は書き出し・原本・更新係・秘密・退避・ログの置き場で、拠点内の組の暗号化に触れない。`distribution/spec.md:1607`（バックアップを含む状態の置き場）は 2026-11-28 の C2 が拾い、`st30` の delta が受ける
- 正典の Scenario のテストの印: `python3 scripts/check_scenarios.py .`（正典 + st31）は `scenarios: OK`（3155 件中、担保あり 3154・人間の確認待ち 1）

要件の中:

- requirements.md:1582-1590（NFR-15）・:1618（クラウドに置かない。FR-68 だけが例外）は、本人の機器でも「拠点外」とする FR-68 の ★ とそろう
- 「扉ではないもの」の「保存時の暗号化」（§5）は D-01 の保存時で、拠点内の組の暗号化とは別（改訂の対象でない）
- FR-109 の ★ 2026-11-28 の旧い文（:1042「拠点内の組は暗号化しない（FR-69 は拠点外の写し）」）は :1044 が名指しで取り消しているので、経緯として残す。`check_chain.py` の SHALL 2 つの warn は ★ の地の文の「SHALL」を数えた誤検出（base でも同じ）
- NFR-6（:1379「拠点外のバックアップにも初回に過去ぶんが一度に載る」）は、機器の空きの話として引き続き成り立つ
- FR-71・NFR-10・ST32 の done（「拠点外の写しから別の場所に復元できる」）は改訂と矛盾しない。暗号化した拠点内の組から戻す道・機器の取り出し・消し直しは `docs/handoff/ST32.md` の今回の 2 節が持つ

Story の索引と申し送り:

- `docs/handoff/ST55.md:5-15`・`docs/stories/INDEX.md:79,536,546`・`docs/stories/ST55.md`・`ST28.md`（扉 23・NFR-15 の写し）は、拠点内の組の暗号化を述べない
- `docs/handoff/ST30.md` の ST23 C9・ST33 R23 は ST30 宛の記録で、拠点外の答え（Q5）と食い違わない（台帳を別に拠点外へ持つ案 (b) は採らず、最新の写しから読む形になった）
- `openspec/changes/st59-change-password-from-web`（FR-109 の `server.json` の置き場だけを使う）・`st42`・`st61`・`ch21`・`ch26` は改訂の項に触れない
- 語の揺れ: 「拠点外の保管先」「拠点内のバックアップ」「完全バックアップ」の名前は改訂で変わっていない。「毎週の完全」「組」「保管庫」は change の中の語で、要件には入れていない
