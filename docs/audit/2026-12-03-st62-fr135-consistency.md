# 整合の確認 — FR-105・FR-135 を ST62 の深掘り第 1 回の答え（Q1・Q3 は推奨のまま、Q2 は推奨と違う側）で改訂した（2026-12-03）

- 基準: `d07a5ba732c86f9c2b2a9048c42ed9ed884d2f72`..`7af4bde4966cd1cb9766b5c9f354df0927199665`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base d07a5ba732c86f9c2b2a9048c42ed9ed884d2f72`（改訂した要件 2 件・扉 0 項）:

- FR-105（改訂）: `docs/handoff/ST62.md:14`・`docs/release.md:38`・`docs/stories/INDEX.md:76,86,87,567`・`docs/stories/stories.json:1250,1526,1570`・
  `openspec/changes/st62-promote-labels/base/distribution.md:9,333,335`・`deep-questions.json:132`・`deep.md:60,62`・`premises.md:32,38`・`proposal.md:5,47`・
  `specs/distribution/spec.md:16,73,177,227,270,333,334,598,714,720,726,732`・`openspec/specs/distribution/spec.md:201,627,719,4428,4470,4472`・`openspec/specs/record-envelope/spec.md:1268,1302`
- FR-135（改訂）: `docs/stories/INDEX.md:86,114`・`docs/stories/stories.json:1527,1541`・`openspec/changes/st62-promote-labels/deep-questions.json:31,298,326`・`deep.md:59`・
  `premises.md:10,35,36,37`・`proposal.md:5,6,42,46`・`review/deep.md:7,8,82,99,111,119,126`・`review/spec.md:169`・`specs/dependency-vulnerability-scan/spec.md:13,52`・
  `specs/distribution/spec.md:16,73,177,227,288,313,379,553,714,720,726`

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-105, FR-135（この監査がそれに当たる）
- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂と関係しない）
- 検査 10（判断の日より新しい訂正）は ST62 を出さない —— ST62 は走っている change を持つので対象の外（`scripts/check_chain.py:217` の `has_change`）。下の C1 はその穴に当たる

`req_impact.py` は `docs/requirements.md` の中で FR-105・FR-135 を名指しする他の項（FR-136:1210、扉 34:1959-1972）を出さない。C4・C5 はそこから拾った。

走っている change（`openspec/changes/` の archive 以外）は `st62-promote-labels` の 1 本だけ。Q2 の答え（全部残す → 札の無い番号は 90 日で消す）は
`deep-answers-1.txt` と `deep.md` に記録済みで、change の中の「全部残す」は次の段（`spec --answers Q2`）が書き直す。**失われるもの: なし**（答えは記録にあり、change の中で捨てる・書き出す・作り直し全部のどれにも当たらない）。
change の中の食い違いは C3 に印だけを付ける。

## 1. 改訂後の要件と、ほかの文書

## C1. ST62 の完了の判定が Q2 の「札の無い番号は 90 日で消す」（取り消せない削除）を持たず、judged も改訂前の日のまま
- 重大度: 中
- 文書: docs/stories/stories.json:1546
- 要件: FR-135
- 根拠: requirements.md:1205「★ 2026-12-03 追加。ST62 の深掘り Q2 …**札を一度も付けていない番号の組み立ては、配布元の下書きから 90 日で消す。** 消した番号には、後から札を付けられない … 札を一度でも付けた番号の組み立てと、番号の記録（印 `build-<番号>`）は消さない」。ST62 の done（stories.json:1546-1550）は 3 つとも札を動かす操作・凍結・承認の話で、消すこと・消さないもの（札を付けた番号・印 `build-*`）を判定に持たない。`deep.md:61`（要件へ戻すもの）は ST62 の完了の判定 1 つ目に Q6 だけを足し、Q2 を挙げていない。breaks（:1540-1545）にも ST61 が全部残している番号の下書きが無い。`"judged": "2026-11-21"`（:1561）のまま —— done を 2026-12-03 に直し、FR-135 に ★ 2026-12-03 が 2 行増えたのに判断の日が動いていない（ST63 は同じ改訂で 2026-12-03 に動かしている）
- 直すところ: stories（ST62 の done に「札を一度も付けていない番号の下書きの組み立ては 90 日で消え、札を一度でも付けた番号の組み立てと印 `build-*` は残る」の形を 1 つ足し、breaks に「番号の下書き（ST61 は全部残す）」を足し、judged を 2026-12-03 にして make_story.py で ST62.md を貼り直す）
- 機械: できない（検査 10 は change のある Story を見ない —— `check_chain.py:217`。2026-11-23 の ST61 の監査の C2 と同じ穴）。安く捕まえられる: 検査 10 を change のある Story にも warn で広げる
- 行き先: stories（ST62 の done に Q2 の削除の 1 件、breaks に番号の下書きを足し、judged を 2026-12-03 にして ST62.md を貼り直した）

## C2. docs/release.md §0 が「下書きに全部残す・消さない」「走らせ直せば欠けた配布物だけを足す」と書き、ST62 の tasks はその行を書き直さない
- 重大度: 中
- 文書: docs/release.md:24
- 要件: FR-135, FR-134
- 根拠: release.md:24「組み立てた配布物は、同じ名前の下書きのリリースに全部残す（`number.sh place`。…）。…**消さない**」・:12「番号が既にある commit は、走らせ直してもその番号を返し、**下書きに欠けた配布物だけを足す**」。改訂後の FR-135（requirements.md:1205）は札の無い番号を 90 日で消し、「消した番号には、後から札を付けられない（組み直さない）」。ST62 の tasks.md:111（10.1）は release.md の「タグ `v*` の節」をラベルの節に書き直すとし、§0 の :12・:24 を挙げていない。:115 の検証は `ASHIATO_LABELS_OPEN` の有無と handoff の見出しだけを見るので、:24 の「消さない」は ST62 の後も残りうる。手順書を読む本人は、90 日を過ぎた番号も走らせ直せば揃うと読む
- 直すところ: その文書（§0 の :24 を「札を一度も付けていない番号は 90 日で消す。札を付けた番号と印は消さない」に、:12 を「消した番号には足さない」に。`spec --answers Q2` で ST62 の tasks 10.1 に §0 の 2 行を足す）
- 機械: 安く捕まえられる（10.1 の検証に `! grep -q '全部残す' docs/release.md` を 1 つ足す）
- 行き先: leave: 消す仕組みはまだ無く、今の §0 は今の振る舞いとして正しい。`spec --answers Q2` で ST62 の tasks 10.1 に §0 の 2 行（:12・:24）の書き直しを足す

## C3. 走っている change と正典が「番号の組み立てはどれも消さずに残す」のまま（印のみ。`spec --answers Q2` が直す）
- 重大度: 中
- 文書: openspec/changes/st62-promote-labels/specs/distribution/spec.md:639
- 要件: FR-135, FR-134
- 根拠: change の spec:639「THE SYSTEM SHALL 番号を付けた組み立てを、どれも消さずに残す（番号ごとに 1 つの下書き。ラベルを付けた番号も付けていない番号も）」・:647「★ ST62: 下書きを全部残すことを決めた（深掘り Q2。ST62 の D8（仮））」・:16「Q2（推奨: 下書きは全部残す）」・design.md:98「D8（仮）. 番号の下書きは、ラベルの有無に依らず全部残す」・proposal.md:24・tasks.md:15・go.json:568「番号の下書きは、ラベルの有無に依らず全部残す（月に約 1.7 GB）」。正典 `openspec/specs/distribution/spec.md:4295`「番号を付けた組み立てを、どれも消さずに残す」・:4296「揃っていなければ、欠けた配布物だけを同じ commit から組んで足す」・:4299「消し方は札を作る ST62 で決める」。
  `spec --answers Q2` が書き直すときに、改訂後の FR-135 と他の答えがぶつかる所（要件の文からは決まらない）:
  (a) :4296 の「欠けた配布物だけを同じ commit から組んで足す」は、消した番号の下書きにもそのまま当たる（下の K1）。
  (b) 「札を一度でも付けた」の見分け: Q9 の取り下げ（spec:266-268・design D14）は公開リリースを下書きへ戻すので、下書きかどうかで札の有無を決めると、取り下げた番号を消す。記録のタグ `v<番号>`（D1）で決める形が要る。
  (c) 消すのは下書きの配布物だけか、下書きのリリースごとか: requirements.md:1205 は「組み立て…を…下書きから消す」、deep.md:67 と deep-questions.json の Q2 の context は「消すのは下書きの配布物だけ」。下書きごと消すと説明文の `ashiato-build: <番号> <commit>` も消え、`docs/handoff/ST64.md:7` が照らす記録の片方が無くなる（印 `build-*` は残る）。
  (d) 90 日を何から数えるか（番号を付けた日か、下書きを作った日か）
- 直すところ: leave（`spec --answers Q2` で直す。上の (a)〜(d) を change の spec・design D8・tasks に写す。正典は change の MODIFIED（spec:632-）が置き換える）
- 機械: できない（答えと change の中身の食い違いは、次の段の写しが受ける）
- 行き先: leave: `spec --answers Q2` で直す（(a)〜(d) を change の spec・design D8・tasks・go.json に写す。正典は change の MODIFIED が置き換える）

## C4. 扉 34 の「正式な鍵は印 `v*` の実行にだけ開き、main には開かない」が Q1 の閉じを受けておらず、ST62 の design は鍵の置き場の配る対象を枝 main に変える
- 重大度: 中
- 文書: docs/requirements.md:1966
- 要件: FR-135, 扉 34
- 根拠: requirements.md:1966「★ 2026-11-01 追加 … **正式な鍵は、署名のための写しを GitHub の Environment にも置く**（印と main にだけ開く。… ST52 の design D21（仮。いまは印 `v*` の実行にだけ開き、main には開かない）が決める）」・:1972「関与要件: FR-104, FR-106, FR-137」（FR-135 が無い）。改訂後の FR-135（:1204）「**札を付けるときに、署名していない APK に正式な鍵の署名を足す**で閉じた（正式な鍵は main の組み立てに開かない）」。ST62 の design.md:129「`environments`: `release` の配る対象は枝 `main` だけ（今は tag `v*`）」・:61「apply : needs plan / environment: release（本人の承認を待つ）」・design D15（`release.yml` を外し、タグの push で起きる workflow を持たない）。扉 34 を読む人は「main に開かない」を守りの線と読み、design の「配る対象は枝 main」を扉に反すると読むか、逆に FR-135 の「main の組み立てに開かない」を Environment の配る対象の話と取り違える。今の CI・番号付けは鍵を読まない（`.github/workflows/ci.yml`・`number.yml` に `environment:` も `secrets.ASHIATO_SIGNING_*` も無い。読むのは `release.yml:103-122` と `nightly.yml:76-92` の Environment の job だけ）
- 直すところ: requirements（扉 34 に ★ 2026-12-03 を足す: FR-135 の Q1 で、正式な鍵は札の操作の承認の後の job にだけ渡し、main の組み立て（CI・番号付け）には渡さない。Environment の配る対象が枝 main になるのはその job のため。関与要件に FR-135 を足す）
- 機械: できない（文の意味の対応）。鍵を読む job の範囲は ST62 の D13 の `check-guards.sh environments` が機械で見る
- 行き先: requirements（扉 34 に ★ 2026-12-03 を足し、関与要件に FR-135 を足した）

## C5. FR-135 と FR-136 の本文が、閉じた「FR-135 の未決」を指したまま残る
- 重大度: 低
- 文書: docs/requirements.md:1206
- 要件: FR-135, FR-136
- 根拠: requirements.md:1206（FR-135 の ★ 2026-11-21 補足）「守り … は、札を動かす操作へ移す … **移し方は上の未決と一緒に決める**」—— 指していた [NEEDS CLARIFICATION] は消え、その「上」は今は ★ 2026-12-03 の 2 行。:1210（FR-136）「C-01 は Android が入れるので、こちらからは止められない（署名の鍵が違えば Android が止める —— **FR-135 の未決とつながる**）」。Q1 の閉じで、札の無い組み立ての APK は debug の鍵のままになり、正式版の携帯の上には Android が上書きを入れない（deep-questions.json の Q1 の B の harm.link が同じことを述べる）。守りの移し方は、Q7（設定で塞ぐ）・Q8（配る物に入る依存だけ）で ST62 の design D5・D13 が決めた。
  あわせて: FR-135 の最後の ★ は位置で :1206 の 2026-11-21 の行なので、`consistency_triage.py` の鮮度の判定（最も新しい ★ を文字列の後ろから取る）は、この監査を名指す ★ が項目の末尾に無いと通らない
- 直すところ: requirements（:1206 の「上の未決と一緒に決める」を「ST62 の深掘り Q1・Q7・Q8 で決めた（design D5・D7・D13）」に、:1210 の「FR-135 の未決とつながる」を「FR-135 の ★ 2026-12-03（札の無い APK は debug の鍵のまま）で Android が止める」に。直しの ★ は FR-135 の末尾に置く）
- 機械: 安く捕まえられる（[NEEDS CLARIFICATION] を閉じた改訂で、同じ項と他の項の「<ID> の未決」「上の未決」を `rg` で 1 回出す。`req_impact.py` が要件の中の他の項の行も出せば :1210 が載る）
- 行き先: requirements（FR-135・FR-136 の末尾に、この監査を名指す ★ 2026-12-03 を置き、閉じた未決を指す 2 文の行き先を書いた）

## C6. 正典の配った移行・送信契約の検査が「緊急の修正の枝」を前提に残り、FR-105 は「別の道は作らない」で閉じた
- 重大度: 低
- 文書: openspec/specs/distribution/spec.md:197
- 要件: FR-105, FR-129, FR-130
- 根拠: 正典 distribution:197「検査する配った印を、印 `v[0-9]*` のうち今の木の HEAD の祖先にあるものに限る（**緊急の修正の枝の印は、その枝を merge していない main の検査では数えない**…）」・:201「導出元: FR-129。ST52: FR-105（緊急の修正の枝）」・:243 の Scenario「修正の枝の上では、枝の祖先の印を数える」（枝 `release/0.3`）、record-envelope:1302「ST52: FR-105（緊急の修正の枝）」・:1358 の Scenario（枝 `release/0.3` の上の印 `v0.3.1`）。改訂後の FR-105（requirements.md:989）「**main で直し、次の番号へ正式版の札を動かす**で閉じた（別の道は作らない）」。ST62 の change は ADDED で「main の祖先でない commit の番号を持たない」（change spec:71）を置くが、この 2 本の Requirement は書き直さないとした（proposal.md:37・review/spec.md:159-163）。試験も `release/0.3` の枝を作る（`tools/check-released-migrations.sh:158`・`tools/check-contract-version.sh:313`・`tools/release/version.sh:491`）
- 直すところ: leave（祖先の印だけを数える形は枝が無くても偽にならず、検査を緩めない。正典を読む人が枝の運用があると読む余地だけが残る）か、正典（ST62 の change で導出元の「緊急の修正の枝」を「祖先の印だけを数える」に直す MODIFIED）
- 機械: 安く捕まえられる（要件で閉じた語 `緊急の修正の枝` を `rg openspec/specs` で 1 回）
- 行き先: leave: 祖先の印だけを数える検査は枝が無くても緩まない。FR-105 の末尾の ★ に注記した。正典の例の書き換えは ST62 の change が配った移行の検査に触れるときに合わせる

## C7. Q2 の「札」が開発版の札を含むかを、要件の文が決めていない
- 重大度: 低
- 文書: docs/requirements.md:1205
- 要件: FR-135, FR-105, FR-107
- 根拠: requirements.md:1205「**札を一度も付けていない番号の組み立ては、配布元の下書きから 90 日で消す。**」。FR-105（:981・:983）「正式版とベータ版の札は本人が動かし（FR-135）、**開発版の札は機械が動かす**（FR-107）… **開発版の札だけは、その番号を開発版向けに組んだ物を指す**」。FR-107（:1000）は 1 日の終わりに開発版の札を最も新しい番号へ動かすので、開発版の札も「札」に数えると、毎日 1 つの番号の下書きが消えずに残り、Q2 の得（置き場の量が一定の幅に収まる）が薄まる。数えないなら、開発版の札が指したことのある番号も 90 日で消える（開発版の札は下書きでなく開発版向けの組み立てを指すので、こちらが文の意図に近い）。FR-136:1207 の「札を一度も付けていない」は「正式版かベータ版の札」と書いている
- 直すところ: requirements（:1205 を「正式版かベータ版の札を一度も付けていない番号」に）か leave（`spec --answers Q2` が正式版・ベータ版の記録のタグ `v<番号>` で決める —— C3 (b)）
- 機械: できない

## 2. 文書とコード
- 行き先: requirements（FR-135 の Q2 の ★ を「正式版かベータ版の札を一度も付けていない番号」に直し、開発版の札は数えないと補足した）

## K1. 番号付けは、番号の印があって下書きが欠けていれば同じ commit から組み直して置くので、「消した番号は組み直さない」に当たる
- 重大度: 中
- 文書: docs/requirements.md:1205
- 要件: FR-135, FR-134
- 根拠: requirements.md:1205「消した番号には、後から札を付けられない（**組み直さない** —— FR-134 の「同じ番号で中身の違う組み立てを作らない」）」。コード: `tools/release/version.sh:208-216` は commit に印 `build-*` があれば `number=<その番号>`・`reuse=yes` を返す。`.github/workflows/number.yml:38-43` は `reuse=yes` のとき `number.sh complete` を聞き、`tools/release/number.sh:117-127` は下書きが無い・配布物が欠けていれば `complete=no` を返す。すると `build-linux`・`build-windows`・`place`（number.yml:48・:78・:103 の `complete != 'yes'`）が同じ commit から組み直し、`number.sh:89-93` は下書きが無ければ `gh release create … --draft` で作り直し、:101-109 は欠けた配布物を上げる。release.md:12 も「走らせ直してもその番号を返し、下書きに欠けた配布物だけを足す」。今は消す仕組みが無いので起きないが、ST62 が 90 日で下書き（か配布物）を消すと、その commit の CI の run から番号付けがもう一度起きたときに、消した番号が組み直されて下書きに戻る（組み立ては番号付けのキャッシュを使わない —— 正典 distribution:4297 —— ので、中身が前と同じとは限らない）
- 直すところ: leave（`spec --answers Q2` で、消した番号の印か下書きに「消した」を残し、`number.sh complete`/`place` がそれを見て組まずに止まる形を change に足す —— C3 (a)）
- 機械: 安く捕まえられる（`number.sh --self-test` に「消した番号には何も置かない」の Scenario を足す。偽の配布元で下書きを消した状態から `place` が作る要求を出さないことを見る）
- 行き先: leave: `spec --answers Q2` で、消した番号を番号付けが組み直さない形を change に足す（C3 (a)）


## 未確認

- K1 の起き方: 90 日より前の commit について、`ci` の run を走らせ直して `workflow_run` が起きるか（GitHub の走らせ直しの期限）は確かめていない。期限が 90 日より短ければ、普段の運用では K1 に当たらず、手で起こしたときだけになる
- Q2 の 90 日と GitHub の下書きのリリースの扱い（下書きに期限があるか・配布物だけを消せるか）は確かめていない
- 番号の印 `build-*` を消させない守り: FR-135 ★ 2026-12-03 は「印 `build-<番号>` は消さない」とし、今の `tools/release/check-guards.sh:10`・`:25` のルールセットの判定は `refs/tags/v*` だけを数える（`build-*` を見ない）。ST62 の design D13（:128）が `refs/tags/build-*` を足すので、この改訂の食い違いでなく ST62 の実装の前の状態。配布元に今ルールセットが 1 つも無いこと（premises P11）は配布元の設定なので照合していない
- Q1 の「署名していない APK に署名を足す」の道具: `tools/release/sign-apk.sh` は入力の APK に署名して別の名前で出す形（:21-40）で、署名していない APK を入力にできることは読みで確かめた。実際に `-unsigned.apk` に正式な鍵で署名して通るかは走らせていない

## 触らなくてよいと判断したもの

確かめて食い違わなかったもの:

- FR-135 ★ 2026-12-03 の「正式な鍵は main の組み立てに開かない」: `.github/workflows/ci.yml`・`number.yml` に `environment:` と署名の secrets が無い。鍵を読むのは `release.yml:103-122`（Environment `release`。タグ `v*` の push）と `nightly.yml:76-92`（Environment `nightly`。開発版の鍵）だけ
- FR-135 の「署名していない APK」と「番号の記録（印 `build-<番号>`）」: `number.yml:73`（`ASHIATO_APK_ALSO_UNSIGNED: "1"`）・`number.sh:57-65`（`expected_names` に `-unsigned.apk`）・`number.sh:39` の `tag`（印 `build-<番号>` を作る）のとおり
- FR-105 の Q3（main で直し、次の番号へ）: `docs/release.md:141` §8「修正は main に入れ、CI が通って付いた次の番号…修正の枝（`release/*`）は切らない」・`docs/handoff/ST62.md:14` の R12「ST61 から ST62 までの間の手順は『main で直して次の番号を出す』」と同じ側。`tools/release/check-no-release-branch.sh` がある。§8 は「置き換え中」（:38）で ST62 の tasks 10.1 が急ぎの直しの節を書く
- 正典の Scenario のテストの印: `scripts/check_scenarios.py .` の FAIL 69 件はすべて `st62-promote-labels` の change の側で、正典（`openspec/specs/`）の Scenario には全件印がある

宛先・申し送り:

- `docs/handoff/ST62.md` の R3（消し方を決めていない・全部残す）と R12（急ぎの直しの未決は開いたまま）は、宛先の ST62 がこの深掘りで受けた（Q2・Q3）。宛先は消えていない。申し送りは受けた側の記録なので書き換えない
- `docs/handoff/ST63.md`「公開リリースは消さないので、数本〜十数本で超える」: Q2 が消すのは札の無い番号の下書きで、公開リリースは対象の外。食い違わない
- `docs/handoff/ST64.md:7` の「番号の記録（印 `build-<番号>` と、下書きの説明文の `ashiato-build: …`）を照らせば」: 札の無い番号の下書きが消えても印 `build-*` は残り、名乗った番号の commit を照らせる。下書きごと消すかは C3 (c) で決まる
- ST63・ST64 の完了の判定: ST63 は開発版の札と追う札の話で、番号の下書きを使わない（開発版の札は「開発版向けに組んだ物」を指す —— FR-105）。ST64 の C-01 の入れ直し（done 3 つ目）は Q1 の「正式な鍵は札のときに足す」と合う（本人の携帯は debug の鍵 → 正式な鍵で入れ直し）
- FR-137・扉 34 の ★ 2026-11-21（本人の携帯は debug の鍵の組み立て）: Q1 と合う
- FR-136 の [NEEDS CLARIFICATION]（記し）: 期限は「この改訂を受ける Story の design」で、満たすのは ST64。ST62 は D3（仮）で記しを足さないとし、`docs/handoff/ST64.md` へ送っている（deep.md:63）

経緯・記録で、本文ではないもの:

- ST61 の archive の design D1（仮）「全部残す」と `provisional.jsonl:1`: archive は書き換えない。ST62 の Q2 が覆し、ST62 の change の D8（仮）の反転として次の段で写る
- `docs/briefs/ST62-pr.md:10`・`:24` の「全部残す」: gitignore の生成物で、`scripts/pr_body.py` が組み直す
- `docs/production-prep.md:74` の「印から main を通さずに鍵を読む経路を閉じる」: ST53 の D3 の経緯（タグ `v*` の push の経路）で、鍵の保管の欄。札の操作への移し替えは ST62 の design D13・tasks 10.1 が release.md 側で書く
- 語「札」（要件・Story）と「ラベル」（本人の答え・change・handoff ST63/ST64）: この改訂で名前を変えた概念ではない。改訂の ★ は答えの「ラベル」を要件の語「札」に写しており、要件の本文の中で揺れていない
