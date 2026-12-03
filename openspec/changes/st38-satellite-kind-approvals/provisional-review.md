## D20
- 判定: 確か
- 根拠: 失わない側を選んでも、4 つの失うものはどれも起きない。欄の表は判定の材料で、表に載せても何も外へ出ない（読み出しの口 ST45 はまだ無い。specs/data-sensitivity/spec.md:176-177）。鍵は `source_pattern text` の表の行で、移行を当て直せば直せるので凍結した全行の書き直しにもならない（design.md D6:81-83、反転条件 D20:192）。
  `c03-myactivity-*` は選び直せる論理ソースのすべてを覆う。選び直せるのは `c03-myactivity-` で始まる名前だけ（spec:99・design D19）。`grep -rhoE "'c0[0-9]-[a-z*-]+'" migrations` で出る具体名もこの 3 つの形に収まる（`c03-myactivity-youtube`・`c03-youtube-watch` / `-search`・`c03-chrome-history`）。
  費用は表の行が 9 行になるだけで、Story の範囲を越えない。前置きを具体名に開く当て方は、すでに `crates/server/src/day_records.rs:142`・`:472`（`LIKE ANY`）にある。requirements の本文は変えない（spec:163 は change の spec にあり、導出元 FR-88 に収まる）。ST45 への申し送りも揃っている（docs/handoff/ST45.md:41）。
  `follows` は null で、Q2 の答え（居た位置も URL の座標も抜いて渡す。deep.md:14）と同じ向き。`rests_on`（D6・Q2）に足りない土台は無い。D19 は名前で引く形の土台ではない。名前で引けば、選び直せる範囲が広がっても欄は変わらないため

## D22
- 判定: 確か
- 根拠: 失わない側（最初は開く・畳んだことを覚えない・畳んでも中身は捨てない）を選んでも、何も保存せず、外へも出さない。畳んだことは `SatellitesPanel.tsx` の state にだけ持ち、`localStorage` にも置かない（design.md D22:205）。発行した値を state だけに持つ今の作り（web/src/SatellitesPanel.tsx:43）とも合う。描画を外さず隠すだけなので、発行した値と入力途中の確認も捨てない。
  費用は「開くたびに畳み直す」手間だけで、高くつかず、Story の範囲も越えない。requirements の本文も変えない（`grep -n "畳" docs/requirements.md` に衛星の画面の行は無い）。最初を畳むと ST29 の e2e が一手増えて偽になるので、開いた状態にするのは「壊してはいけないもの」を守る側にあたる。ST29 の e2e は小節の中のボタンをそのまま押している（web/e2e/settings-satellites.spec.ts:139・:243・:332）。
  `follows` は null。第 1 回の合意の違和感（deep.md:57）は「畳めるように」とだけ言っていて、最初の状態や覚えるかどうかは言っていないので、同じ向きと言える答えが無い。`rests_on`（Q7）のほかに要る土台は、画面の形の D9 だけ。D22 は D9 の衛星の欄の中で閉じていて、D9 の反転（並べ方の作り直し）でも開閉の既定は変わらない
