# impact-review — ch30-store-video-originals

seen: IMP-01 medium, IMP-02 medium, IMP-03 low

## R1 — 動画の原本を消せないまま、組と拠点外の写しに載る「戻せない扉」が形 A に無い
- 対象: impact.memory（one_way_door）/ impact.lost / impact.findings[IMP-03]
- 種類: 新しい帰結
- 指摘: memory の one_way_door は「送る前に消えた動画」「定数」の 2 つだけ。逆向きの扉、つまり置いた動画の原本を後から消せないことが無い。
  design.md の out_of_scope は「動画の原本を消す API は作らない（置いたファイルは後から消せる）」としか書かない。
  実際は、置き場のファイルは手で消せても、毎週の完全の組（拠点内およそ 30〜37 日）と拠点外の写し（12 か月）には残る。
  `docs/handoff/ST31.md:34` は「拠点外へ送った後の本文は、写しが残る間は消せない」と自分で書いている。
  `crates/server/src/deletion.rs` は `media_original` も置き場も触らない（grep で 0 件）ので、記録を消しても原本は残る。
  動画は写真より私的な場面が多いと memory 自身が言っている（memory[0].why）。
  IMP-03 は量と費用だけを見ていて、ST31.md:44 の「失われるもの: 無い」を写している。
  この「無い」は、消せなくなることを見つけていない「無い」である。
- 直し方の案: memory に one_way_door を 1 つ足す（原本を消す口が無い・組と拠点外へ写る・拠点外は 12 か月消せない）。IMP-03 の harm.unknown か lost に、消せないことを入れる。
- 処置: fixed: memory に one_way_door「置いた動画の原本を消す API は無い・組（30〜37 日）と拠点外の写し（12 か月）に残る」を足し、IMP-03 の harm（when・link・unknown）に消せないことを入れ、根拠 E15（ST31.md:34）を足した

## R2 — IMP-01 の harm「入れてから数週間のうちに」に根拠が無く、同じ change の素材と食い違う
- 対象: impact.findings[IMP-01].harm.when / .text / .unknowns
- 種類: どれくらい困る
- 指摘: 本番では CH29 が入るまで原本の置き場 `media` が無く、写真の原本が 2026-11-19 から置けていない。
  実物のログにも `dir_missing` が 5 分ごとに出ている（`/mnt/c/ProgramData/ashiato/logs/server/server-2026-12-05.log`）。
  CH30 は `requires: [CH29]` なので、入れた日に溜まった写真と動画の過去ぶんが一度に流れ込む。
  `review/deep.md:91-96` は、要件の約 29 GB と記録の約 3.8 GB の差（約 25 GB）が後から載りうるとしている。
  C: の空きは 49 GiB で、組が原本をもう 1 つ持つので、25 GB なら組と合わせて約 50 GB になり、空きを超える。
  IMP-01 の text・unknowns・harm のどこにも、この過去ぶんの流入と CH29 との結びつきが無い。
  harm.when の「数週間」は、30 日分の減り方も測っていない時点の言い切りで、日単位の可能性を消している。
  unknowns にも「過去ぶんの大きさ」が無い。
- 直し方の案: unknowns に「CH29 の後の溜まっていた過去ぶん（最大約 25 GB の可能性）」を足し、harm.when の期間を言い切らず unknown へ移す。
- 処置: fixed: IMP-01 の unknowns に CH29 の後に溜まっていた過去ぶんの流入（最大約 25 GB の可能性。根拠 E14）を足し、harm.when から「数週間」を外して期間は unknown に移した

## R3 — D5 の leads_to が S2 を指しているが、S2 は別の話
- 対象: impact.dependencies[D5].leads_to
- 種類: 根拠
- 指摘: D5 は「新しい携帯と前のサーバの 422」の依存で、`leads_to: ["S2"]` になっている。
  S2（scenarios）は R2「外で撮った動画をモバイル通信の間に消す」で、前のサーバとは無関係。
  D5 の帰結を受ける場面が scenarios に無く、読む人は D5 の帰結をたどれない。
- 直し方の案: D5 の leads_to を実在する帰結に直すか、前のサーバとの組み合わせの scenario を足す。
- 処置: fixed: D5 の leads_to を新しい筋書き S5（前のサーバと新しい携帯の組み合わせ。規則 R6）に直した

## R4 — 「24 時間ずつ待つ」は、起動し直しで崩れる実行中だけの状態を恒久の約束として書いている
- 対象: impact.situations[rollback / mixed].can、impact.rules[R6]
- 種類: 言い切り
- 指摘: design.md:158 は「待つ時刻は実行中だけ持つ（起動し直したら 1 回だけ試し直す）」。
  携帯の位置の常駐サービスは再起動しうる（`LocationService` は START_STICKY）。
  ところが rollback の can は「24 時間ずつ待って送り直す」、R6 の legit は「最大 24 時間遅れるだけ」と、限定なしで書く。
  実際は、起動のたびに動画 1 本をハッシュで全部読み、前のサーバへ本文ごと（最大 1 GiB）送って 422 で捨てられる。
  `OriginalUploader.kt` の `hashFirst` → `put` の流れでそうなる。前のサーバは本文を受け終えてから動画かどうかを見る（`media.rs:520-552`）。
  通信量と電池の無駄は、R6 の「遅れるだけ」の外にある。
- 直し方の案: can / legit に「起動し直すたびに 1 本は試す（本文を送る）」を足すか、待ちの時刻を保存する形に仕様を寄せる。
- 処置: fixed: rollback・mixed の can と R6 の legit に「起動し直すたびに動画 1 本を読み、本文を前のサーバへ送って拒否される」を足し、R6 を blocks_legit: true にした。仕様（待ちを保存する形）は変えない —— この段は仕様を書き換えない

## R5 — R3 の「12 分を超えるような」は 1 GiB の線の言い換えとして根拠が無い
- 対象: impact.rules[R3].legit、impact.scenarios[S3].initial
- 種類: 言い切り
- 指摘: 1 GiB に当たる長さは画質で大きく変わる。観測は 17 本・最大 163 MB・平均 47 MB だけで、長さは測っていない。
  「長い動画（12 分を超えるような）」は、短い高画質の動画が 1 GiB を超える場合（数分でも当たりうる）を、legit から外して見せる。
  12 分は proto の例の値（`proto.html:104`）で、本人の端末の実測ではない。
  scope.preconditions の「1 GiB を超える動画は送らない」とは合っているが、長さで言い換えると影響が軽く読める。
- 直し方の案: 「1 GiB を超える動画（長さは画質による。本人の端末では測っていない）」にする。
- 処置: fixed: R3 の legit を「1 GiB を超える動画（長さは画質による。本人の端末では測っていない）」に、S3 の initial から長さを外し説明用の値と書いた

## R6 — overview の「止まる前に知らせる」「記録の受け取りは止めない」が IMP-02・通知の経路の限定を落としている
- 対象: impact.overview
- 種類: 言い切り
- 指摘: overview は「止まる前に…携帯の通知で知らせる」「記録の受け取りは止めない」と書く。
  しかし IMP-02 は、原本以外の書き込みが下限より下を使い切れば DB かサーバが止まりうると言っている。
  通知は 6 時間ごとの契機でしか読まないので、R2 の過去ぶんの流入のように速く減る場合は、止まる前に届く保証が無い。
  前の版の携帯には通知が出ないことも、situations[mixed] は書いているが overview は書かない。
- 直し方の案: 「記録の受け取りは止めない」を「原本の受け口は空きを見ない記録の取り込み口には手を入れない」の形に狭め、「止まる前に」を「見込みを出して」に直す。
- 処置: fixed: overview を「見込みを画面に出し、レベルが重くなれば通知（6 時間ごと・この版の携帯だけ）」と「記録の取り込みには手を入れない（原本以外の書き込みは IMP-02）」に直した

## R7 — verification の表に、いちばん大きく変わる「バックアップの余白を 20 GB にする」場面が無い
- 対象: impact.verification
- 種類: どれくらい困る（確かめ方）
- 指摘: 表は「下限で拒否」「携帯に残って届く」「画面の欄」の 3 行だけ。
  IMP-01 / T4 が言う「余白 20 GB で C: に組が取れ始め、空きが組の分も減る」を起こす場面が無い。
  IMP-01 の verify は確認バッチで本番を見るとしか書いていない。
  `plan.rs` の `has_room` の試験は単体にあるが、「組が取られた後の空きとレベル（backup_stopped）」がつながる試験は表に無い。
  前のサーバ + 新しい携帯の組み合わせ（D13）の場面も無い。
- 直し方の案: 表に、余白の変更と組を取った後のレベル（結合試験か縦串）と、前のサーバとの組み合わせの行を足す。
- 処置: fixed: verification に「余白 20 GB で組を取った後の空きとレベル」と「前のサーバと新しい携帯の組み合わせ」の 2 行を足した

## R8 — IMP-02 の derived「ほかの書き込みは空きを見ない」は、バックアップが空きを見ていることを落としている
- 対象: impact.findings[IMP-02].derived / .text
- 種類: 根拠
- 指摘: E12 は spec の refs だけで、コードの場所が無い。
  `backup/plan.rs:658` の `has_room` は、バックアップの書き込みが 20 GB の余白を守って取る。
  C: への大きな書き込みのうち、組はすでに下限（10 GiB）より上で止まる。
  IMP-02 が心配する「ほかの書き込み」は書庫の写し・書き出し・移行の前の退避・ログに絞られる。
  derived の「ほかの書き込みは空きを見ない」は、そのままでは言い過ぎ。
  逆に `crates/server/src/archive/` と `export.rs` が空きを見ないことも、grep（`available_space`・`free_bytes`）で 0 件というだけで、E12 には載っていない。
- 直し方の案: E12 を `grep` の結果（バックアップだけが空きを見る）に差し替え、text から組を除く。
- 処置: fixed: IMP-02 の text と derived に、バックアップは余白 20 GB を見て先に止まることを入れ、根拠に E6（plan.rs）を足した。書庫の写しと書き出しが空きを見ないことは検索で 0 件からの推測として unknowns に置いた

## R9 — 動画の量を数える範囲の一覧（IMP-01・D6・D7 の「7 か所」）に、携帯の画像だけを前提にした側が漏れていないかを書いていない
- 対象: impact.targets[T5].no_dependents_why
- 種類: 依存の見落とし
- 指摘: T5 は「OriginalLedger・queueOriginal の名前で外から読む部品は見つからなかった」とする。
  しかし `OriginalLedger.kt` の `imageSha`（`accepted` / `rejectedForGood` / `dropped` が使う）は、名前が違っていても動画を外す前提で読まれている（`OriginalLedger.kt:380-384`）。
  tasks.md 6.1 は `imageSha` を直すと書くが、go.json の dependencies にこの読み手が入っていない。
  `Retention` の破棄（`dropped`）と記録の拒否（`rejectedForGood`）が動画を扱うようになるので、動画の送り待ちの行が `awaiting_record` のまま残るか消えるかは、この読み手の直しで決まる。
  no_dependents_why が名前の検索だけを根拠にしていて、この読み手を見ていない。
- 直し方の案: dependencies に `OriginalLedger` の知らせの受け口（`accepted` / `rejectedForGood` / `dropped`）を足し、動画の行がこれらで消える・ready になることの試験があるかを holds に書く。
- 処置: fixed: T5 の no_dependents_why を外し、dependencies に D12（OriginalLedger の imageSha が動画を外す。holds: no・tasks 6.1 が直す。根拠 E16）を足した

## R10 — 重大度: IMP-01 は medium で良いが、R2 の前提が外れれば上がる。unknowns を足さないまま medium に置いている
- 対象: impact.findings[IMP-01].severity / .unknowns
- 種類: 重大度
- 指摘: R2 のとおり、過去ぶんの流入が約 25 GB なら、入れた直後に `refusing` へ届く。
  その間、断られた原本は携帯に残るので、正当な利用は「携帯の容量を空けるために消す」ことだけが止まる。
  利用者が自分で気づけない点は、通知（6 時間ごと）と画面で緩和されるので、medium で良い。
  ただし根拠は「測っていない」のままで、unknowns に過去ぶんの量が無い。前提が外れても重大度が動かないように見える。
- 直し方の案: unknowns に過去ぶんの量を足し、options に「入れる前に過去ぶんの量を端末で数える」を足す。
- 処置: fixed: IMP-01 の unknowns に過去ぶんの量を足し（R2 と同じ）、options に「入れる前に携帯の過去の写真と動画の量を数える」を足した。medium は保った
