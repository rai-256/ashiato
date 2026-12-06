# CH34 仮で進めた決定の確かめ（deep-review・provisional）

## D2
- 判定: 確か
- 根拠: 束を切るのは送る前の選び方だけで、行は取り除かない（取り除くのは受理された分だけ。`crates/collector-windows/src/sender.rs:296-` の `remove`）。PC の未送信には上限も破棄も無い（`outbox.rs:4`）。B を超える 1 件は単独の束で送り、L を超える 1 件は D6 で残すので、uncaptured・discarded・exported・rewrite-all のどれも起きない。cost は送る回数が少し増えるだけで、依頼の (a)（`docs/changes/CH34.md`「直す範囲」）の中に収まり、`docs/requirements.md` を変えない。rests_on は空で、D2 は他の決定に依らない。

## D4
- 判定: 確か
- 根拠: 中身を変えず、1 行に入れる件数だけを変える（`history/fetch.rs:213-218` の `vanished_chunks` は識別子で並べてから区切る）。版をまたいだやり直しで除くのは、取得を始めた時に未送信の「消えた」記録に載っていた訪問だけ（design D4）。訪問の識別子は `family/browser/profile_dir/visit_id/visit_time_raw/url` の digest なので（`history/contract.rs:179`・`:212`）、未送信に残っている間に同じ識別子の訪問がもう一度消えることは事実上起きず、除いても事実は失われない。残る隙で起きるのは同じ事実の重複だけ（discarded ではない）。MODIFIED にするのは openspec の正典（`specs/desktop-collection/spec.md:306` の例外の文）で、`docs/requirements.md:249` の FR-13 の本文（「消えた事実を記録として残す」）は変えない。256 KiB は依頼 (b) の値で、D2 とは独立に決まる。

## D5
- 判定: 確か
- 根拠: 413 の回は何も取り除かない（design D5）。PC の契機ごとの要求は `/contract`・events・beats の 3 つ × 30 秒（`sender.rs:352`）で、最大 90 秒。`SUSPEND_GAP_SEC = 120`（`runtime.rs:56`・`:495`）を下回るので、同じ契機で割り直さなければ前景の観測は失われない（`engine.rs:471` 付近の `report_suspend`）。下限 64 KiB があるので、詰まりは速さが落ちるだけで済む。携帯は 413 を今「一時的な失敗」として扱っている（`Sender.kt:365-371`）が、続けて送る規則（`Retention.kt:289`）は取り除けた件数で判定するので、この変更で壊れない。rests_on D2 の b/2 と B は D2 と同じ向き。1 件だけの束の終わり方は D6（同じく捨てない側）に渡している。

## D6
- 判定: 確か
- 根拠: PC の未送信には保持の上限も破棄も無い（`outbox.rs:1-5`「上限も破棄も持たない」・`:118-119` は件数でも内容でもふるい落とさない）。印はメモリだけに持ち、行の形を変えないので、`outbox.broken.jsonl` へ移されることも無い。今の `retry_all` は `candidates = eligible` にする（`sender.rs` の `flush`、`retry_all` の分岐）ので、eligible の段で外すという設計は、印の行が当たり直しに入らない理由として正しい。依頼の「捨てずに退避」（`docs/changes/CH34.md`）に収まり、要件の本文を変えない。

## D7
- 判定: 確か
- 根拠: 変わるのは知らせ方だけで、記録には触れない。状態のファイルは `outage-notice.json`（`outage_notice.rs:207-216`）と同じ置き場と書き方。日数の数えから印の行を外す変更は openspec の正典（`specs/desktop-collection/spec.md:236` の Requirement の「送らない印の付いた行を除く」）にだけ入り、`docs/requirements.md` の FR-126（:1157）の本文は日数に触れていないので変えない。今の数えは `runtime.rs:1114-1127` の `oldest`（未送信の全行）。rests_on D6 は正しい。

## D9
- 判定: 否
- 根拠: 条件 4（rests_on に無い土台）。D9 の keeps「直す側が失わない側」が成り立つのは、送らない印の記録そのものを 90 日の側で捨てない場合だけ。それを決めたのは Q1 の本人の答え（`deep.md` Q1）と、それを受けた D10 で、今のコードは送れない理由を見ずに 90 日・2 GB で捨てる（`premises.md` の 90 日の行・`Retention.kt:16-18`・`:42`）。Q1 が無ければ、D9 の印を付けた行は 90 日で discarded になる。D9 の台帳の行は Q1 に答える前（2026-12-05）に書かれ、rests_on は `["D2","D5"]` のまま。D10 と Q1（D13 は `rests_on: ["Q1"]` を持つ）と、D9 が当てる送らない印の規則 D6（design D9「D6 の送らない印（`tooLarge`）を当てる」）が挙がっていない。条件 1〜3 は満たしている: Q1 と D10 があれば失うものは無く（2 GB の側は D10 で今どおりに残っている）、携帯は依頼の (d) の範囲（`docs/changes/CH34.md`）にあり、`Sender.kt:365-371` の 413 を一時的な失敗とする扱いが詰まりの原因なのも確かめた。

## D3
- 判定: 確か
- 根拠: `/contract` の応答は変えない（逐語の試験 `crates/server/src/st54_tests.rs:186`・`:195` の `{"contract_version":1}`）。サーバは `/ingest`（`crates/server/src/lib.rs:4717`）に、今と同じ値 2,097,152 の `DefaultBodyLimit::max` を付けるだけ。共有の材料は既存の `docs/contracts/*-vectors.json` と同じ形で、新しい crate は足さない（`crates/` は build-stamp・update-check ほか）。失うものは無い。材料の `batch_body_limit_bytes` の値は D2 から来るが、D3 が決めるのは共有の仕方で値ではない。D2 が変わっても材料の値を写し直すだけなので、土台の抜けとはしない。

## D13
- 判定: 確か
- 根拠: 記録には触れず、音つきの知らせを後で足す余地を残す（失うものは無い。記録を残すのは D10）。Q1 の補足は「断られ続ける記録は CH33 Q6 のとおり件数を知らせる」。CH33 の Q6 の答え（`origin/docs/ch33-upstream:openspec/changes/ch33-outbox-keep-until-storage-low/deep.md:37`「断られ続ける記録は別の文言で件数を出す」）は、知らせを CH33 の側で出すと決めている。CH33 は main に入っていない（`git log origin/main` に ch33 が無い）。申し送り `docs/handoff/CH33.md:3-13` は、N に台帳の件数を入れることと、CH33 が先に入ったら CH34 が受け持つことの両方を書いている。この向きは rests_on Q1 と同じ。この change の中で常駐の文言とログに件数を出すので、本人が件数を知る道は CH33 の前から有る。

## D14
- 判定: 否
- 根拠: 条件 1（失わない側で失う）と条件 4（rests_on に無い土台）。keeps の「1 件の束が 413 なら送らない印が付き、後ろが流れる」は D15 の下では、先頭の 1 件が 65,536 バイト以下のとき成り立たない（`crates/collector-windows/src/sender.rs:396-404` は `body.len() > BATCH_BODY_FLOOR_BYTES` のときだけ印を付ける。携帯も `Sender.kt:446`）。上限が 64 KiB より小さい中継（design の失敗の表 :229 が Tailscale serve などを挙げている）で、先頭がその上限と 65,536 バイトの間にあると、次のように回り続ける。上限 65,536 の束（2 件以上）が 413 → D14 で先頭だけの束 → 413 でも印が付かない → 元の上限に戻る → 同じ束。その後ろの行はずっと送られない。作業用の複製に一時の試験を足して走らせた（`cargo test -p ashiato-collector-windows --lib zz_scratch -- --nocapture`。未送信は 40,000 バイトの行 1 件＋1,000 バイトの行 5 件、送り先は 30,000 バイトを超える本文に 413）。結果は `seen=[(6, 45007), (1, 40002)] × 6 回, left=6, marked=0` で、中継を通れる 1,000 バイトの行も 12 回のうち 1 回も送られなかった。携帯ではこの行に台帳の印が付かないので、90 日の側にかかる（`Retention.kt:16`・`:57` は台帳の識別子だけを飛ばす。design D10）。そのため、送れたはずの後ろの行が積んでから 90 日で捨てられる（discarded）。採らなかった側（半分を超える先頭を飛ばし、後ろを半分以下で送る。D14 の反転条件）なら後ろは流れる。rests_on は `["D5"]` だけで、keeps が乗っている D6・D15（印を付ける条件）と D10（携帯の 90 日の側）、扱いを写した D2 が挙がっていない。条件 2・3 は満たしている（変わるのは openspec の spec の例外だけで、`docs/requirements.md` の本文は変えない。follows は無い）。

## D15
- 判定: 否
- 根拠: 条件 1（失わない側で失う）。keeps の「記録は未送信に残る。携帯では…今どおり 90 日と 2 GB の側にかかる」と、design D15 の「印を付けないことで失うものは無い」（design.md:203）は、どの要求にも 413 を返す送り先だけを見ている。上限が 64 KiB より小さい中継では、その上限を超えて 65,536 バイト以下の先頭の行に印が付かない。D14 と組み合わさって先頭で詰まり、後ろの行が 1 件も流れない（再現は D14 の根拠と同じ一時の試験。`marked=0`・`left=6`）。印を付ける側（D15 の前の形）なら、先頭に印が付いて後ろが流れる。D15 を選ぶと、携帯ではその先頭と後ろの行の全部が台帳に載らず、`Retention.kt` の 90 日の側で捨てられる（discarded）。PC は保持の上限が無いので捨てないが、後ろの記録は送られないまま止まる（`outbox.rs:4`）。cost の「1 周 7 回前後の要求」も、どの要求にも 413 を返す場合の数で、この詰まりに触れていない。反転条件（design.md:205「下限より小さい上限を持つ中継が見つかったら」）は、失う場合を「見つかってから」に回している。それなら D15 は B ではなく、失うもの（discarded）を持つ A として扱うのが筋。rests_on は `["D5","D6"]` で、詰まりを作る D14 と、失う先の D10（携帯の 90 日の側）が挙がっていない（条件 4）。premises.md に中継の上限の行は無い（:9-10 は 413 と `unreachable` だけ）。条件 2 は満たしている（変わるのは sender の閾値と spec で、要件の本文は変えない）。
