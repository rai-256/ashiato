# impact-review — ch45-backup-controls-web

seen: IMP-01 medium, IMP-02 low, IMP-03 medium

## R1 — IMP-01 は「`backup_off_long` と `backup_stale` の順が決まっていない」を正しく読んでいるが、直しの選択肢と tasks が噛み合っていない
- 対象: impact.findings[IMP-01].options / .derived / dependencies[D5,D6]
- 種類: 根拠
- 指摘: 実物の読みは正しい。携帯 `ServerAlertNotice.kt:22-24`・`:94` と PC `server_alert_notice.rs:357-360`・`:448` は、鳴らした重さより大きいときだけ鳴らす。仕様は `specs/data-durability/spec.md:646`（`backup_off` < `backup_off_long`）と `:1204`（`backup_chosen_unavailable` < `backup_stale` = `backup_unreadable`）の 2 組しか決めていない。この組み立てで `stale` に音を鳴らした後に切ると、`backup_off` は通知に数えない（`spec.md:708`）ので鳴らした覚えは `stale`（2）のままになる。`backup_off_long` の重さが 2 以下なら 7 日後も鳴らない。ただし次の 2 点が書かれていない。
  - 選択肢 2「切った時点で識別子を新しくする」は、仕様の「同じ領域の異常が続く間は種類が変わっても同じ識別子」（`spec.md:1390`）を変えることになる。選択肢 1 と 3 の間でこの食い違いが見えない。
  - tasks 8.1・8.2（`tasks.md:81-88`）にも design D16（`design.md:141`）にも、重さを付ける作業が無い。「文言の表に足す」と「通知しない種類の表に入れる」だけで、直すなら tasks に行が要る。重さを決めずに実装へ渡すと、選択肢 3 が黙って選ばれる。
- 直し方の案: 選択肢 1 を仕様に足す（`backup_off_long`・`offsite_off_long` は `backup_stale` より重い）。tasks 8.1・8.2 に重さの行を書く。選択肢 2 は `spec.md:1390` との食い違いを書く。
- 処置: fixed: IMP-01 の案 2 に Requirement（識別子は同じ）を変えることを書き、unknowns に tasks 8.1・8.2 と D16 に重さの作業が無いこと・決めずに渡すと受け入れたのと同じになることを足した。tasks はこの段で直さない（本人が仕様を直すと答えたら spec の段が直す）

## R2 — 収集アプリの領域の絞り込み（`domain == "backup"`）を直す作業が tasks に無く、`offsite_off_long` が通知に届かない
- 対象: impact.dependencies[D5,D6] / targets[T4]
- 種類: 依存の見落とし
- 指摘: 携帯は `ServerAlertNotice.kt:77`、PC は `server_alert_notice.rs:412` で `a.domain == "backup"` だけを通知の対象にしている。`offsite_off_long` は領域 `offsite` で返す（`spec.md:640`）ので、種類の表に足しただけでは読まれない。仕様の Scenario（`spec.md:738-741`、PC の `offsite_off_long` が音つきで 1 回出る）は、この絞り込みを外さないと通らない。D5・D6 の `assumes` は「領域 `backup` だけ」と書いているが、`affects` は `backup_off_long` のことだけで、`offsite` を書いていない。tasks 8.1・8.2 にも領域の話が無い。
- 直し方の案: D5・D6 の `affects` に「領域 `offsite` を読まないと `offsite_off_long` が出ない」を足し、tasks 8.1・8.2 に領域を広げる作業を書く。
- 処置: fixed: D5・D6 の affects に領域 offsite を読まないと offsite_off_long が届かないことを足し、IMP-04（low。tasks に領域を広げる作業が無い）を立てた。根拠 E10・E11

## R3 — IMP-03「戻した後に帯が消えることで気づける」は根拠の無い言い切り
- 対象: impact.findings[IMP-03].options[0] / harm.who・harm.link
- 種類: 言い切り
- 指摘: 選択肢 1 は design の Risks（`design.md:161`）を写している。前の版へ戻すとサーバも画面も前の版になる。帯が出なくなったことで気づくには、毎日見ていた帯が消えたと本人が思い出すしかない。無いことは、利用者が自分で気づく手がかりにならない（high の条件の「自分で気づけない」に当たる）。その結果は、切っていた拠点外へ完全が送られる・切っていた拠点内が 2:00 に取りにいく、の 2 つである。`harm.link` は拠点外の送りだけを挙げていて、拠点内が動き出すことを書いていない。外付けを抜いて切っていた場面（Q2 の想定）では、戻した直後の取りにいきが `backup_chosen_unavailable` などの別の異常を起こしうる。本人の機器へ暗号化して送るだけで秘密は出ない（medium でよい）が、「気づける」は書き換える。
- 直し方の案: 「帯が消えることで気づける」を消すか「気づけない」に直す。`harm.link` に拠点内が 2:00 に取り始めることを足す。選択肢 2（戻す手順の文書）を先に置く。
- 処置: fixed: IMP-03 の受け入れる案から「帯が消えることで気づける」を消して「気づく手がかりは無い」にし、文書の案を先に置いた。harm.link に拠点内が 2:00 に取りにいくことを足した

## R4 — IMP-03 の verify は「前の版のサーバ」で言いたいことの片方しか確かめていない
- 対象: impact.findings[IMP-03].verify / dependencies[D1,D9]
- 種類: 閉じ方
- 指摘: verify は「前の版のサーバに `controls.json` を置いたまま起こし、2:00 に取ることを確かめる」だけである。D9 の「前の版の `backup-dir` は画面で作った置き場を受けない」の側（`crates/installer/src/backup_dir.rs:198` の `trusted_owners`。`.chain(creator)` は呼び出しで足せる口の形）は、確かめる手順が無い。持ち主が違う置き場の上で、前の版のサーバが組を書き続けられるか（`crates/server/src/backup/` に持ち主の検査は見つからなかった）も未確認で、`situations[rollback].can` の「そのまま読まれる」は derived のままである。戻した後で本人が置き場を選び直そうとして `backup-dir` に断られたとき、道が残るかが書かれていない（管理者で `icacls /setowner` するなど）。
- 直し方の案: verify に「画面で作った置き場を前の版の `backup-dir` で選び直す」を足す。断られたときの手当て（文書か、持ち主を付け替える手順）を unknowns に書く。
- 処置: fixed: IMP-03 の verify に前の版の backup-dir で選び直す確かめと前の版のサーバが書き続けられるかを足し、unknowns に断られた後の道と書き続けられるかを足した

## R5 — `repair` の後に拠点外が黙って止まる場面を「今と同じ」で済ませている
- 対象: impact.situations[recovery].cannot / scope.preconditions
- 種類: 新しい帰結
- 指摘: `repair` は `server.json` を作り直して保管先を失う（ST31 `distribution/spec.md:230`）が、`controls.json` は残るので、拠点外は「入れる」のままになる。CH45 の `offsite` 領域は「保管先か鍵が無ければ何も返さない」（`spec.md:645`）ので、帯にも通知にも何も出ない。ST31 の時点は案内がインストーラの出力だけで、CH45 は帯を足したのに、この穴は塞がない。「今と同じ」は本当だが、`repair` の後に送りが止まっていることを知る道は、画面を開いてタブを見るだけである。`cannot` は黙って止まることを書かず、IMP も立っていない。`repair` は稀でも、拠点外の送りを無くす手前を黙って通る。severity は low〜medium が妥当。
- 直し方の案: IMP に足す（または `situations[recovery].cannot` に「帯も通知も出ない」と書く）。拠点外が入っていて保管先が無いことを `offsite` 領域の異常にするかを決める。
- 処置: fixed: IMP-05（medium。repair の後、拠点外は入れたまま帯にも通知にも出ずに止まる）を立て、situations[recovery].cannot・scope.residual・acceptance に足した

## R6 — 失敗の数えの共有は IMP にならないが、`rules[R3]` の `legit` は数えの向きを書いていない
- 対象: impact.rules[R3] / scenarios[S2] / dependencies[D8]
- 種類: 言い切り
- 指摘: `web_session.rs:47-48` は 60 秒・10 回で、仕様（`data-sensitivity/spec.md:419`・`:757`）と合う。S2 の「10 回」は合う。D8 は「ログインの回数にも数えられる」と書くが、逆向きの帰結は書いていない。ログインしたままの携帯を拾った人がバックアップの節で 10 回失敗すると、本人のログインと合言葉の変更が 1 分止まる（`design.md:99`。衛星の承認・発行を含む）。1 分で自然に解けるので重くはない（IMP は不要）が、`rules[R3].target`・`legit` は拾った人を止める話だけで、本人が巻き込まれる向きと逆の向きを両方書いていない。
- 直し方の案: D8 の `affects` に逆の向きを 1 行足す。
- 処置: fixed: D8 の affects に逆向き（拾った人の 10 回の失敗で本人のログインとパスワードの変更も 1 分止まる）を足した

## R7 — `lost[0].harm.unknown` の「確かめていない」は仕様から確かめられること
- 対象: impact.lost[0].harm.unknown / situations[mixed]
- 種類: どれくらい困るか
- 指摘: 「前の版の収集アプリでは 7 日の通知が出ない。本人の端末の版の組み合わせは確かめていない」の前半は、仕様（`spec.md:708`・`design.md:130`）と実物（知らない種類は `ServerAlertKind.parse` が null で飛ばす。`ServerAlertNotice.kt:73-75`）から言える。確かめていないのは版の組み合わせだけなので、2 文に分ける。さらに、`stale` で鳴った前の版の収集アプリが、切った後は `known` が空になって通知を `Dismiss` する（`ServerAlertNotice.kt:76-80`）こと、つまり前の版の端末では「取れていない」の通知が切った時点で消えることも書かれていない。
- 直し方の案: `unknown` を分け、`harm.link` に切った時点で前の版の通知が消えることを足す。
- 処置: fixed: lost[0].harm を分け、前の版の収集アプリで 7 日の通知が出ないことと「取れていない」の通知が切った時点で消えることを link に、unknown は版の組み合わせだけにした

