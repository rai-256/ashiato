spec-digest: bd388539c9a5cf8d786ccf38d665a17326dbff60da1c0f75c9535e20fbc3f565
- Q3: 写った
- Q7: 写った
答え以外の変更: あり（tasks の Global Constraints の仮の一覧に D39（仮）を足した（「D16〜D30・D33・D35〜D37」→「D16〜D30・D33・D35〜D37・D39」。tasks.md:17。R58 の処置で、HEAD の時点からの記載漏れの直し。D39 の本文・Scenario・試験は変えていない））
答え以外の変更の決定: D39

確かめた根拠（機械は読まない）:
- 基線: HEAD（ca61716a0）から未 commit の作業木への差分（design.md・specs/browsing-views/spec.md・tasks.md。docs/handoff/ST24.md・ST38.md は digest の外）。digest は R58 の処置（tasks.md:16-17）の後に取り直した（前の確かめの 499eb46d… から変わった）。R58 の処置のほかに、design・specs・handoff の差分は前の確かめから変わっていない（git diff --stat で同じ行数）
- Q7（第 5 回。deep-answers-6.txt「今のまま（短い確認）」。推奨（合言葉の入れ直しにそろえる）と違う選択肢で補足なし。deep.md:95-107）に写しとして数えたもの。deep.md:101 が挙げる写す中身（design に本人の決定として、強さがそろわないこと・残るものを書く／ST38 へ「そろえないことにした」と返す／R47 を閉じる）の全部がある:
  - design D40（design.md:240-246）: 見出しに（仮）が無く「仮ではない」と書く。確認の形は D15・D23（仮）のまま「<対象>の印を外しますか。」＋外す / やめる、合言葉の欄を出さない、外す API は画面のログイン（D6。design.md:51）と確認済みの指定（D7。design.md:55）のほかに照合を足さない、付ける向きは確認なし —— deep.md:100 と同じ。対象（1 件・まとめて外す・滞在・気分）は問いの族（deep-questions-r5.json の family の 4 つの「未決 Q7」）と同じ。PERM-9 の強さがそろわないこと・要件を改訂しない理由は deep.md:102 と同じ（PERM-9 の本文 docs/requirements.md:1309-1310 は強さを決めていない。requirements.md は差分に無い）。残るものは問いの harm・irreversible と同じ
  - Risks（design.md:254）・Open Questions（design.md:270）: D40 の要約と写し先の一覧で、D40 を越えることを言っていない
  - browsing-views:106 の導出元に Q7 と D40 を足した: Requirement の本文と Scenario は変えていない
  - tasks.md:3（読む順 Q1〜Q7）・:16（本人の決定に Q7）・:17（本人の答えに依る決定に D40）: D40 と同じことを言う。済んだ Task の `[x]` と証跡は変わっていない
  - docs/handoff/ST38.md の新しい節・docs/handoff/ST24.md の ★ 注記: deep.md:101 の「ST38 への申し送りで返す」。外す API の名前と `confirmed: true` は design.md:101・crates/server/src/withhold.rs:1174-1241 と合う
  - Task を足さないのは妥当: 合言葉を足すと今の Scenario（data-sensitivity:83-86・browsing-views:127-130・:142-145・:162-165）が赤くなるので、答えの振る舞いは前から固定されている
  - 推奨と反対の案（合言葉の照合・`web_session.rs`・回数の制限・入れ直し）は、specs・design・tasks・proposal のどこにも、D40・Risks・Open Questions・tasks.md:16 の否定の形のほかに無い（grep で確かめた）
- Q3（第 1 回）: この回の差分は browsing-views:106 の導出元の文に触れたが、Q3 の括弧（「この滞在を消す」の上のボタン・短く確かめるだけ・畳んだ行にも「まとめて出さない」）は変わらず、Q7 を後ろに足しただけ。D15（design.md:89）・tasks.md:16 の Q3 の部分・Task 8・9・browsing-views の Requirement の本文と Scenario は変わっていない。D40 は Q3 の短い確認を残す決定で、Q3 を覆さない。崩れていない
- 答え以外の変更: R58 の処置の D39 の 1 つだけ。D39 は design.md:233 の見出しに（仮）があり、tasks.md:17 は D39 を仮の一覧に名指しただけ（前回の D37 と同じ型）。R58 の処置で一緒に直した tasks.md:16 の「。 /」→「 /」は、HEAD では Q6 の文の終わりの「。」で、この回が Q7 をその後ろにつないだ継ぎ目の句読点。Q7 の写しの一部に数えた（Q6 の文も Q7 の文も意味は変わらない）。ほかの差分は全部 Q7 の写し（D40 とその要約・導出元・読む順・申し送り）
- 新しく見つけた不備は review/spec.md の R58（tasks.md:17 の仮の一覧に D39（仮）が無い。HEAD の時点からの記載漏れ）。処置で閉じた（再確認は review/spec.md の「R58 の処置の再確認」）
