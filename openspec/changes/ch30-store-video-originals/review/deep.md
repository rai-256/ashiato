# CH30 深掘りの独立レビュー（deep-review）

対象: `openspec/changes/ch30-store-video-originals/deep-questions.json`（Q1 A・Q2 B・Q3 B）と `premises.md`。
手順 1〜5 は、依頼（`docs/changes/CH30.md`）・正典（device-collection / data-durability）・走っている change（st45、`origin/docs/st31-upstream` の st31）・既存コードから組み直した。問いの一覧はその後で突き合わせた。依頼の「決定済み」と「確認済みの事実」は聞き直さない・調べ直さない前提で読んだ。「AI の仮の決定」は P として扱った。

## 手順の記録（やり直した結果）

- 手順 1（要件どうしの衝突）:
  (a) 依頼の決定済み「動画の原本を全部保存」と「容量不足で他の機能を止めない」が、同じ C: の上でバックアップとぶつかる。バックアップの余白は max(ドライブの 10 %, 20 GB)（`crates/server/src/backup/plan.rs:32-34,658-663`）なので、931 GB の C: では約 93 GB。空きは 52 GB なので、原本が 0 でもバックアップは取れない。Q1 と Q3 が拾っているが、組み立てに誤りがある → R2・R3。
  (b) ST30 の既定 C4 は、余白を「DB と原本の置き場が伸びるための空き」と書いている（`openspec/changes/archive/2026-12-05-st30-daily-weekly-backup/defaults.md:25-27`）。つまり、空きが足りないときはバックアップの方が止まる、という順位がすでに置かれている。ただし C4 は本人の決定ではなく AI の既定。Q1 の B 案はこの順位を逆にするが、問いはそのことを書いていない → R3。
  (c) 要件の「本人の端末は写真と動画を合わせて約 29 GB」（`docs/requirements.md:153,1391`）と、依頼の実測（記録は写真 2.9 GB・動画 0.79 GB・スクリーンショット 0.07 GB）が合わない → R8。
  (d) NFR-9 の「拠点外は年 12 GB」と ST31 の「1 年目 約 40 GB」の見込みには、動画が入っていない。Q3 の context が申し送りとして拾っている。
- 手順 2（扉の幅）:
  滞在を消しても原本を消さない決定（ST09 Q16）は、正典の見出しにすでに動画が入っている（`openspec/specs/device-collection/spec.md:2018-2022`）。ただし本人が答えたのは、動画の原本が置き場に入る前だった。写真の原本を 1 件ずつ消す口はまだどこにも無い → R10。
  衛星へ原本は渡さない（st45 C10。`openspec/changes/st45-satellite-read-gate/defaults.md:17`）。書き出しに原本は入らない（`openspec/specs/data-durability/spec.md:381`）。この 2 つは動画にもそのまま当たるので、幅は無い。
  端末に原本の写しを作らない決定（ST09 Q4。`device-collection/spec.md:1685,1695`）は動画にも当たる。Wi-Fi を待つ間に端末から消すと、その動画は戻らない → R7。
- 手順 3（新たに立つ一方通行）:
  外に出るもの —— 動画の原本は、毎日・毎週のバックアップ（拠点内に 30 日）と、拠点外の写し（ST31。本人の別の機器に 12 か月）に必ず写る（`data-durability/spec.md:1022-1029,1483`、st31 の spec の 5 行目）。
  取らないもの —— 記録済みの過去の動画（記録を送り直さないので、原本の送り待ちに載らない）→ R1。1 GiB を超える動画は、端末の台帳から行を消して欠けとして報告する（`OriginalUploader.kt:293,351`）→ R6・R7。
  列の型・保存形式・鍵の入力: `core.media_original` は `logical_source` を `core.source` への外部キーで持つだけで、`c01-video` を拒む制約は無い（`migrations/202610181200_media_capture.sql:53-59`）。内容ハッシュはファイル全体（依頼の事実）。形式は変えない（P）。凍るものは無い。
- 手順 4（日常）: 空きの知らせを、どこに・どの頻度で出すかが決まっていない。Q2 の推奨では初日から知らせ続けることになる → R9。空きの下限で断り続ける間、端末は送り待ちの行ごとに最大 1 時間おきに試し直す（`OriginalUploader.kt:15-18`）。PUT まで進むと、試すたびに動画を 2 回読む → R6。電池への影響は、動画を Wi-Fi だけで送るなら小さい。
- 手順 5（既存コードが決定を満たしていない箇所）: 依頼は動画を締め出している所を「2 か所」としているが、実際は 7 か所ある（R6）。過去の動画を原本の送り待ちに載せる道が無い（R1）。空きの下限の確かめは無く、本文は `.incoming` へ書きながら受ける（R6）。動画の欠けの報告はサーバが断る（R6）。原本の量と欠けを見せる画面は無い（`web/src` に `/media/summary` も `/backup-status` も使う所が無い）（R5）。
- 手順 6（過去の取りこぼし。`python3 scripts/upstream_misses.py report`）:
  「ふだんの量と、初回・作り直し後の最大量の両方を見積もる」→ R8（29 GB）と R1（過去ぶん）。
  「新しい保存先を残す設計では、削除・書き出し・本人に見せる経路を、保持期間とともに確かめる」→ 書き出しと衛星は済んでいる。削除は R10、見せる経路は R5・R6。
  「DB や写しを増やす決定では、その写しに削除が届くかを確かめる」→ R10。
  「見積もり・根拠を実物で測っていない」→ 年 10〜30 GB は 7 週・17 本からの外挿で、15 本が 1 日に集中している（依頼の事実）。Q1 と Q2 の context は外挿だと書いているので、ここは指摘しない。
  時計の族: この change は時刻で状態を一方向に動かさない（増え方の見込みは表示の計算）。該当なし。
- 手順 7（族の網羅）: Q1 は「空きが足りない」族のうち 1 つ（原本とバックアップが同じドライブにある場合）を問う。兄弟は次のとおり。
  原本の置き場が外付けで、外れている → 正典で済み（作らずに 503。`device-collection/spec.md:1796,1871`）。
  バックアップの置き場が足りない → Q3（R2）。
  拠点外の機器が足りない → ST31 Q9 で決定済み。
  DB のドライブ → 依頼の P（下限）。
  C: を使う他の書き手（書庫の写し・移行の前の退避・書き出し・拠点外へ送る一時の写し）→ 一覧に無い（R9）。
  書きかけの `.incoming` → R6。
- 手順 8（前提の確かさ）: `loss` を持つ Q1 は、確かさ 2 の前提 4 つに乗っている。そのうち「余白の規則」と「503 で送り待ちを残す」は、コードで確かめられる（`plan.rs:658-663`、`OriginalUploader.kt:284-285,353`）。「30 日より古い組は消える」は読み方が足りない → R4。premises.md に無い前提が 2 つある。「本番のサーバは ST30 より前の版」と「バックアップは設定が無くても動く」→ R2。外の形式に依る決定は無い。

## R1. 記録済みの動画は、原本の送り待ちにいつまでも載らない —— 「全部保存」を満たす道がコードに無い
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: `collector-android/app/src/main/kotlin/dev/ashiato/collector/MediaScanner.kt:255`（台帳と変わらない項目は読まずに戻る）、`:458-466`（`queueOriginal` が行を足すのは、記録を送る `request != null` のときだけ）。記録済みの 17 本（依頼の実測）と、CH30 を入れる日までに記録される動画は、収集アプリを入れ直さない限り読み直されず、送り待ちに入らない。依頼の仮の決定「過去ぶんは写真の後に」は、過去ぶんを送り待ちに載せる道があることを前提にしている
- kind: technical
- loss: uncaptured
- 提案: 問いにはしない（全部保存は決定済み）。一覧の note か design の申し送りに「記録済みの動画を、メディアの台帳（`LedgerEntry` の sha256・media_id・source）から原本の送り待ちに載せ直す一度きりの流し込み」を必須として書き、tasks に縦串の検証を 1 項目置く。流し込みの行は過去ぶん（Wi-Fi のときだけ）にする
- 処置: escalated Q1 —— 問いの note に「すでに記録だけ送った動画（17 本）も、携帯に残っていれば原本を送り直す」を書いて本人に見せた。defaults.md C3 に一度きりの流し込み（過去ぶん・Wi-Fi のときだけ）を置いた。tasks に縦串の検証を置くのは spec の段

## R2. Q3 は「範囲」の問いではない —— 先送りすると、その間のバックアップが取れず（後から作れない）、直すのは ST30 D22（仮）の反転条件そのもの（定数 1 つ）
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: `openspec/changes/archive/2026-12-05-st30-daily-weekly-backup/design.md:143-147`（D22（仮）の反転条件:「本人の C: が余白を守れずに取れない日が続くと分かったら、数を下げる（数は `plan.rs` の定数 1 か所）」）、`crates/server/src/backup/plan.rs:32-34`。バックアップは `ASHIATO_BACKUP=off` が無ければ動く（`crates/server/src/lib.rs:5114-5124`、`backup/mod.rs:35-38`）。ST30 は 2026-12-05 に archive した。premises.md の 4 行目では、本番のログにバックアップの行が 0 件。このことから、本番のサーバは ST30 より前の版と読める（premises.md には書かれていない）。CH30 を本番に入れる日に、バックアップは自動で動き始め、毎日 `no_space` で落ちる。拠点外の写しは拠点内の完全の組からしか送らない（st31 の `specs/data-durability/spec.md` 5 行目）ので、拠点外にも何も届かない
- kind: irreversible
- loss: uncaptured
- 提案: Q3 を外し、P として「D22 の反転条件に当たるので、余白を下げる（例: 20 GB の固定。data-durability の Scenario『大きいドライブでは 10 % の余白が効く』も直す）」を、CH30 か CH30 より先に本番へ入る軽い change で進める。失わない側で、安く、要件を変えない。本人には問いでなく事実として伝える。「CH30 を入れた日からバックアップが動く。C: のままなら余白を下げれば取れる。別のドライブがあれば、インストーラの `backup-dir` ですでに選べる」。`premises.md` に「本番のサーバの版（ST30 を含むか）」と「設定が無くてもバックアップは動く」の 2 行を足す
- 処置: escalated Q1 —— Q3 を外し、余白を 20 GB の固定に下げること（ST30 D22（仮）の反転条件）を問いの note に事実として書いて本人に見せ、Q1 の数字をその後の線で組み直した。defaults.md C9。premises.md に「設定が無くても動く」「本番は ST30 より前の版」「いまの余白では C: で 1 回も取れない」の 3 行を足した

## R3. Q1 の B 案は、今の C: では得が無く、ST30 C4 の順位を逆にする —— どの案でも今日はバックアップが取れない
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: 空き 52 GB < 余白 93 GB なので、原本を 1 つも受け取らなくてもバックアップは取れない（`backup/plan.rs:658-663`。C 案の unknown も同じことを書いている）。B 案の gain「原本を受け取った分は、必ずバックアップに写せる空きが残る」は、今日は成り立たない。B 案は原本を断るだけで、何も得ない。A 案の irreversible「バックアップが余白の不足で取れない間に…戻らない」は、A 案が招くものではない（B 案・C 案でも同じ）。ST30 C4 は、余白を「DB と原本の置き場が伸びる空き」と書いている（`.../st30-daily-weekly-backup/defaults.md:25-27`）。B 案は、原本を伸ばすための空きを守るために原本を断ることになる
- kind: conflict
- loss: discarded
- 提案: A のまま残す（どちらの側にも失うものがある）。ただし R2 の余白の直しを先に置いて、数字を組み直す（例: 余白 20 GB なら、空き 52 GB から組 1 つ分を引いた残りで問いになる）。B 案の gain と A 案の irreversible は「余白を直した後、空きが余白の近くまで減ったとき」の話として書き直し、C4 の順位（バックアップの方が先に止まる）を context に書く。今日の状態だけで比べると B 案は劣った案でしかなく、選ぶ意味が無い
- 処置: escalated Q1 —— Q1 を余白 20 GB の後の数字（DB を守る下限 10 GB・バックアップが止まる線 約 25 GB）で組み直した（A のまま）。B 案の得と A 案の代償をその線の間の話にし、余白は DB と原本が伸びるための空きという今の順位（A 案のまま・B 案が逆にする）を context に書いた

## R4. Q1 の context「取れない状態が 30 日を超えると拠点内のバックアップは 1 つも残らない」は正典と合わない
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: `openspec/specs/data-durability/spec.md:1247`「最新の完全とそれに続く増分の組を、期間を過ぎても消さない」、Scenario「長く止まっていても、最新の 1 組は消えない」（`:1266-1270`）。premises.md の 3 行目（確かさ 2）は、消える側の規則だけを書いている
- kind: premise
- 提案: context を「取れない日が続いても最新の 1 組は残るが、それより後の日の状態には戻せない（その日の組は後から作れない）」に直す。premises.md の 3 行目に `:1247` を足す
- 処置: fixed deep-questions.json —— Q1 の context を「取れない日が続いても最新の 1 組は残るが、それより後の日の状態には戻せない」に直した。premises.md の 3 行目に `spec.md:1247` と「最新の 1 組は消えない」を足した

## R5. 「どれくらい困るか」の link に、無い仕組みが書かれている（画面・拠点外・動画の欠け）
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: A 案 harm.link「バックアップの状態の画面に…出る（すでにある仕組み）」→ 画面は無い。`GET /backup-status` とログだけで（`data-durability/spec.md:1539-1544`）、`web/src` に使う所が無い（`grep -rn "backup-status\|media/summary" web/src` で 0 件）。A 案「拠点外の写しが入れば、そちらに残る」→ 拠点外へは拠点内の完全の組しか送らない（st31 spec の 5 行目）ので、`no_space` の間は拠点外にも届かない。B 案「原本の欠けとして件数が残る（すでにある仕組み）」→ 件数は DB と `/media/summary` にしか無く、画面に出ない。C 案（動画だけを断る）で動画が端末から消えると、端末は `c01-video` の欠けを送るが、サーバは `UnknownSource` で断る（`crates/server/src/media_missing.rs:106-107`）
- kind: premise
- 提案: 3 つの link を事実に直す。「API とログに出る（画面は無い。原本が置けていないことに 2 週間気づかなかった前例がある）」「拠点外も同じ間は届かない」「動画の欠けは、この change で受け口を直すまで残らない」。分からないことは unknown へ移す
- 処置: fixed deep-questions.json —— A 案の link を「API とログに出るが画面には無い。この change で稼働状況の画面に出す」に、拠点外も同じ間は届かないことを context に、動画の欠けはこの change で残るようにすることを B 案の link に書いた（defaults.md C4）

## R6. 動画を締め出しているのは 2 か所ではなく 7 か所 —— 仮の決定（1 GiB 超の一覧・断っていることの知らせ・下限）の受け皿が無い
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: 端末は `MediaScanner.kt:460`（動画には行を足さない）と `OriginalLedger.kt:379-383`。サーバは `crates/server/src/media.rs:540-553`（`VideoNotAccepted`）、`media.rs:599-614` の `find_record` と `:644-665` の `on_disk`（どちらも `IMAGE_SOURCES` だけ）、`media_missing.rs:106`（動画の欠けを断る）、`media_summary.rs:118,141`（動画の受け取り済み・送り待ちは `None`）。1 GiB を超えた行は、端末が台帳から消す（`OriginalUploader.kt:293,351`）ので、後で区切って送る change が来たら、メディアの台帳から拾い直すことになる。受け口は空きを確かめずに `.incoming` へ書きながら受ける（`media.rs:504-533`）。HEAD が 503 を返せば、端末はファイルを読まずに止まる（`OriginalUploader.kt:284-285`）。PUT で断ると、試すたびに 2 回読む
- kind: technical
- 提案: 問いは足さない。note か申し送りに 7 か所を挙げ、design に 3 つを書く。「空きの下限は Content-Length と HEAD の時点で確かめる（書く前・読ませる前）」「1 GiB 超えの一覧は `media_missing` の `too_large` で持つ。これは追記のみで消えないので、後で届いた分を『届いた』と読む規則を一緒に決める」。`docs/handoff/ST10.md` の (3)（動画は原本を送らない）を書き換える
- 処置: fixed defaults.md —— C4 に 7 か所を挙げ、C5（1 GiB 超えは欠けの種別 `too_large`・後で届いたら「届いた」と読む）、C6（下限は本文を書く前に HEAD と Content-Length で確かめる）、C12（ST10 への申し送りの書き換え）を置いた

## R7. 仮の決定のうち失う側にある 2 つ（Wi-Fi まで待つ・1 GiB 超えを送らない）は、台帳に loss を付けて載せ、和らげる手立ては R6 が直るまで効かないと書く
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: 依頼は 2 つとも P として扱ってよいと明言している（`docs/changes/CH30.md`「AI の仮の決定」）。ただし、どちらも端末に写しを作らない（`device-collection/spec.md:1685`）ので、待つ間に端末から消すと戻らない（uncaptured）。和らげる手立て「送れなかった件数を残して見せる」は、`media_missing.rs:106` と画面が無いこと（R5）のせいで、今は成り立たない
- kind: defer
- loss: uncaptured
- 提案: 問いにはしない（本人が P と認めている）。`provisional.py` の台帳に、2 つを `loss: uncaptured` として、手立てが R6 の直しに依ること（`rests_on`）とともに載せ、確認バッチで見せる。note の「ここでは聞きません」の後に「待つ間に消した動画は戻らない（件数は残す）」を 1 行足す
- 処置: escalated Q1 —— 問いの note に「Wi-Fi を待つ間や、1 GiB を超えて送れない間に携帯から消した動画は戻らない（件数は残す）」を書いて本人に見せた（依頼が P と認めた決定）。defaults.md C2・C5 に失う側と、手立てが C4 の直しに依ることを書いた

## R8. 要件の「端末は写真と動画で約 29 GB」と、記録の実測 約 3.8 GB が合わない —— 初回の過去ぶんが見込みより大きいかもしれない
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: `docs/requirements.md:153`・`:1391`（ST09 Q1 の本人の答え。内訳は不明）。依頼の確認済みの事実は、写真 1,068 枚 2.9 GB・動画 17 本 0.79 GB・スクリーンショット 0.07 GB（下ごしらえ F5）。どちらが正しいかは調べ直さない（依頼の指示）。Q1 と Q2 の context の「年 10〜30 GB」と「空き 52 GB は 1 年分をわずかに上回るか下回る」は、記録の側の数字だけに乗っている
- kind: premise
- 提案: Q1 と Q2 の context か unknown に「要件には端末に約 29 GB とあり、記録の 3.8 GB との差（約 25 GB）が、後から過去ぶんとして載る場合がある（確かめていない）」を足す。Q1 の下限と知らせの見込みは、この幅で崩れないかを書く
- 処置: fixed deep-questions.json —— Q1 の context に、要件の約 29 GB と記録の 約 3.8 GB の差が後から一度に載る場合があり（確かめていない）、そのとき 25 GB の線に一気に近づくことを書いた

## R9. Q2 の「1 年分」に入れる、C: を使う他の書き手と、知らせの出し方が無い —— 推奨では初日から知らせ続ける
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: 同じ状態の置き場（C:）には、書庫の写し（`archive-copies`。`crates/server/src/service.rs:319-330`）、移行の前の退避（保持で消さない。`data-durability/spec.md:1249`）、書き出し、拠点外へ送る一時の写し（st31 spec の 14・15 行目）も載る。Q2 が数えるのは、原本とバックアップの写しだけ。依頼の「知らせる」には、出し方（稼働状況の画面か、携帯の通知か）と頻度が書かれていない。Q2 の推奨の cost は「最初から知らせが出続ける」。また、バックアップの写しは R2 を直すまで作られないので、数えると実際より速く減る見込みになる
- kind: daily
- 提案: Q2 の context に他の書き手を挙げ、案を「原本＋写し」「原本だけ」に加えて「C: の実際の減り方（測った値）」から選べるようにする。知らせの出し方と頻度は、P（例: 稼働状況の画面に常に出し、携帯の通知は下限に近づいたときだけ）として note に書く。Q1 の下限（図の 10 GB）は、書庫の写しのいちばん大きいものと移行の前の退避が入る値にする、と context に書く
- 処置: escalated Q2 —— Q2 の points に C: のほかの書き手を挙げ、案に「実際の空きの減り方（直近 30 日）」を足して推奨にした（B のまま）。知らせの出し方と頻度は defaults.md C8（画面にいつも出し、通知は拒否し始めたときだけ）

## R10. 動画の原本は、一度置くと消す口が無く、30 日（拠点内）・12 か月（拠点外）残る —— 問いではなく note で伝える
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: `device-collection/spec.md:2018-2022`（滞在を消しても原本は消えない。写真の記録を 1 件消す口はこの change では持たない）。`core.media_original` は追記のみ（`migrations/202610181200_media_capture.sql:96-102`）。拠点内に 30 日、拠点外に 12 か月残る（`data-durability/spec.md:1243-1250`、st31）。ST09 Q16 に本人が答えたのは、動画の原本が置き場に入る前だった。後から消す口を足しても、置き場のファイルは消せる。写しは保持の期間で消える。どの loss にも当たらないので、A ではない
- kind: defer
- 提案: note に 1 行足す。「声や人が映った動画も、置いた後は消す口が無い（写真と同じ。消す口は別の Story で足す予定）」。メモの「写真・主張・場所・主観を消す口」の不足と同じ所へ、動画も申し送る
- 処置: fixed defaults.md —— C10 に、消す口はこの change で作らない（写真と同じ・別の Story で足す）ことと、写しの保持期間を書いた

## R11. Q3 の points と Q1 の link に、説明の無い Story の番号（ST30・ST31）と要件の番号（NFR-9）がある
- 成果物: openspec/changes/ch30-store-video-originals/deep-questions.json
- 根拠: Q3 の points「別の Story（ST30）の仕様」、Q3 の context「拠点外の写し（ST31、作成中）」「要件 NFR-9 の年 12 GB」、Q1 の A 案 harm.link「拠点外の写し（ST31、作成中）」
- kind: technical
- 提案: 「毎日・毎週のバックアップの仕様」「作っている途中の、拠点外へ暗号化して送る仕組み」「要件の運用費の見込み（拠点外は年 12 GB）」と言い換える（R2 で Q3 を外すなら、Q1 だけでよい）

## 問いの確認

- Q1（irreversible・discarded）: A でよい。依頼の決定済み「他の機能を止めない」と、仮の決定（下限で断る＝A 案）がぶつかる。聞き直しではなく、依頼の文の衝突として問える（why がそう書いている）。ただし数字と案の得・代償が今の C: で成り立たない（R3）。context の保持の読みが誤り（R4）。link に無い仕組みがある（R5）。確かさ 2 の前提に乗っている（手順 8）
- Q2（daily・推奨あり）: B でよい（表示の計算で、後から数え方を変えれば戻る）。依頼の「1 年分」の幅を問うもので、決定の聞き直しではない。他の書き手と知らせの出し方が抜けている（R9）
- Q3（daily・推奨あり）: 分類違い。先送りの側に uncaptured がある。失わない側（余白を下げる）は ST30 D22（仮）が自分で用意した定数 1 つの反転で、安い。人間に範囲を問うのではなく、P で進めて事実として伝える（R2）
- 依頼の決定済み（全部保存・量を見張る・ストレージの追加は本人が決める・旧要件の置き換え）は、どの問いも聞き直していない
- 問いの抜けとして A に足すべきものは無い。挙げられた候補はそれぞれ次のとおり。衛星・書き出し・削除は済んでいるか、loss が無い（R10）。過去の動画は決定済みで、道を作るだけ（R1）。Wi-Fi と 1 GiB は依頼が P と認めている（R7）。バックアップの余白は P にできる（R2）
- 処置: fixed deep-questions.json —— Q3 を外し、Q1 の ST30・ST31・NFR-9 を「毎日・毎週のバックアップの仕様」「拠点外へ送る写し（作っている途中）」と言い換えた。番号は defaults.md にだけ残した
