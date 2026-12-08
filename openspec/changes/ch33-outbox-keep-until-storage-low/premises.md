# CH33 の前提

外の形式（Android の OS の振る舞い）に依る決定は、捨てる基準の値と知らせの出し方だけ。どちらも依頼で AI の仮の決定（P）と
されたもので、値は後から直せる（失われるものは本人の決定「空きが本当に足りないときだけ捨てる」の中で決まる）。

| 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|
| アプリは端末の空き容量を `StatFs`（`availableBytes`・`totalBytes`）で読める | 「本当に足りない」の判定（D1 の読み方 B と全容量） | 公式文書 https://developer.android.com/reference/android/os/StatFs | API 18 から使える。`availableBytes` が `getAllocatableBytes` より大きく出る端末がありうる（下の 7 行目でエミュレータで実測した） | 公式文書 | 2 |
| Android 14 以降は、前景サービスの常駐通知も本人が横に払って閉じられる | 届いていない知らせを常駐通知の文言だけに頼らない（別の通知で毎日出し直す） | 公式文書 https://developer.android.com/about/versions/14/behavior-changes-all#non-dismissable-notifications | 閉じられる | 公式文書 | 2 |
| 通知チャネルの重要度（音の有無）は、作った後はアプリから変えられず、本人の設定が勝つ | 知らせを音つきにするなら、新しいチャネルにする | 公式文書 https://developer.android.com/develop/ui/views/notifications/channels | 作った後は変えられない | 公式文書 | 2 |
| サーバの破棄の報告の受け口と DB は、理由を `age` / `bytes` / `write_failed` / `unreadable` の 4 つしか受け付けない | 空き不足で捨てたときの理由の値（Q1） | `crates/server/src/drops.rs:21`・`migrations/202609151546_drop_reports.sql:19` を読んだ | 4 つだけ | 実物（コード） | 2 |
| 写真・動画の原本は未送信の置き場のバイトに入らない | 空きの判定に原本を数えない | 依頼の「確認済みの事実」（本人。調べ直さない） | 入らない | 依頼 | 2 |
| 保持の値は `RetentionPolicy` にだけあり、90 日は破棄（`Retention.enforce`）と 83 日の知らせ・知らせの「あと N 日」（`LocationService.kt:1629`）が読む | 変える箇所の範囲 | `collector-android/app/src/main/kotlin/dev/ashiato/collector/Retention.kt` と `rg RetentionPolicy` | 3 か所 | 実物（コード） | 2 |
| `StatFs.availableBytes` は OS が消せるキャッシュを空きに数えない（`StorageManager.getAllocatableBytes` は数える）。ただし `getAllocatableBytes` がいつも大きいとは限らず、消せるキャッシュが OS の予備より少ない端末では `availableBytes` より小さく出うる（書いた時点は AOSP の実装の知識・確かさ 1。結果の列の実測で 4 にした） | 空き不足の判定にどの値を読むか（Q4 の下限）。どちらが小さく出ても早く捨てないよう、2 つの大きい方を取る（D1・深掘り Q9） | 公式文書 https://developer.android.com/reference/android/os/storage/StorageManager#getAllocatableBytes(java.util.UUID) 。エミュレータで空きを埋めて実測するのは tasks に置く（確かさ 4 にしてから値を決める） | エミュレータ（API 35・Ch33StorageSpaceInstrumentedTest）で実測（2026-12-08）: 書く前から getAllocatableBytes は availableBytes より約 0.3 GB 小さく出た（A<B）。cacheDir に 200 MB を書いても差は変わらず（どちらも 200 MB 減）、filesDir に 500 MB を書くと両方とも 500 MB 減った。この端末ではキャッシュが空きに数えられる形跡は無く、大きい方は B | 実測（Ch33StorageSpaceInstrumentedTest の Log.i。値は試験の端末のもので本人の値ではない） | 4 |
| 2026-11-23〜12-04 の不達のあいだ、記録は携帯の未送信に溜まっていた（サーバが恒久的な拒否を返して携帯がその場で捨てていなかった） | Q2・Q6 の知らせがその場面で鳴るか | 携帯のログの `send_failed` / `dropped` の種別を見る（携帯の中は WSL から届かない） | 確かめていない | 知識 | 1 |
| 溜まりが 90 日分（129,600 件・約 94 MB）を超えても、新しい記録は 1 時間以内に届く | NFR-1 の Scenario の量（上限が外れて溜まりが大きくなりうる） | 送り切りの時間をエミュレータで実測する（tasks に置く） | 送り始めの後に生まれた記録が届くまで 1,108,034 ms（約 18.5 分）。180 日ぶん 259,200 件は全部届いた（259,226 件） | Ch33LargeBacklogInstrumentedTest をエミュレータ（API 35）で実測（2026-12-08）。偽サーバの記憶（259k 件の識別子と到着の組）を持たない形に直して再実測。試験の logcat に OOM・lmkd の kill・クラッシュは無い（1 回目の「Process crashed」は偽サーバの記憶が疑わしく、直した後は再現しない） | 4 |

捨てる規則（Q4）は `loss: discarded` を持つが、問うているのは「どれだけ捨てるか」の方針で、空きの読み方（確かさ 2）には依らない。
読み方は深掘り第 2 回の Q9 で本人が決めた（2 つの読み方の大きい方。D1）。下限の値は、tasks の実測で確かさ 4 にしてから決める（D2（仮）と反転条件）。
