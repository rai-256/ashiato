# CH39 設計 — サーバが見つけた異常（バックアップの失敗など）を、画面を開かなくても本人に届ける

## Context

なぜ変えるかは `proposal.md`。今の形（`premises.md` P1〜P8 と、この段で読んだコード）:

- バックアップの予定の仕事（`crates/server/src/backup/mod.rs` の `watch`）は 60 秒ごとに `plan::decide` を引き、取る回だけ `run::run_to` を走らせる。
  起動の直後は `BOOT_WAIT`（10 分）待ってから取り直す（`plan.rs:17`・`:314`）。更新の途中の印があると取らない（`Schedule::updating`）
- `ASHIATO_BACKUP=off` と、設定を読めないときは予定の仕事を起こさない（`backup::start`）。どちらもログに 1 行出すだけで、`App` からは区別できない（`App.backup` は`GET /backup-status` のための設定で、切っていても入る。`lib.rs:5257`）
- 状態の記録 `status.json`（`run.rs` の `StatusRecord`）は `last_success`・`last_failure`・その日の失敗の時刻・置き場ごとの最後に取れた組（`place_success`）・`chosen_unavailable`・`last_attempt` などを持つ。
  「最初に取りにいった回」と「最後に取れた後で最初に失敗した回」の時刻は持たない
- `GET /backup-status` は画面のログインにだけ返す（`collector_scope.rs` の許す口に無い）。状態の記録が読めないときは空の記録として返す（`status.rs` の `read_record`）
- `GET /outages` は、判定を待つ間（`WarmingUp`）・判定済み（`Ready`）の 2 つの様子を返し、判定と台帳の書き込みを助言ロックの中で行う（`outage_store::judge_and_record`）。台帳 `core.outage_ledger` は追記のみで、書き出しに入れない（`export.rs` の `Exclude`）
- 携帯は位置の生存信号の契機（6 時間ごと・起動時）で `OutagePoller.poll()` と `StoragePoller.poll()` を順に呼ぶ（`LocationService.kt:1453`・`:1462`）。通知チャネルは途切れ `outage`・自宅への保存 `storage`（空きと送れない大きい動画）
- PC の収集アプリは時計の測定の契機（1 時間ごと）で `poll_outages` を呼ぶ（`runtime.rs:829`）。見張り（`watch.rs`）は収集アプリが止まっているときだけ `GET /outages` を 1 回読む。通知の札は `toast.rs` の定数（`outage`・`unsent`・`watch-unreachable` など）
- 画面の見出しの上の帯は `Root.tsx` の `Bands`（`UpdateBand`・`OutageBand`・`ApprovalBand`）。画面はバックアップの状態をどこにも出していない
- e2e の共有のサーバ（`tools/stack.sh`）は `ASHIATO_BACKUP=off` で起きる

## Goals / Non-Goals

**Goals**: バックアップが 50 時間取れていない・選んだ置き場に届かない・状態を読めないことを、サーバが判定して 1 つの一覧で返す／携帯・PC の収集アプリ・PC の見張り・画面の帯がそれを読んで知らせる／異常の始まり・変化・直った・届けたことを追記のみの台帳に残す／拠点外の写し（ST31）と週次の突き合わせ（ST10）が同じ一覧に後から載る形にする。

**Non-Goals**:
- バックアップの取り方・時刻・保持（ST30 の振る舞いは変えない）
- `GET /backup-status` の欄と認可、CH30 の空きの通知（`GET /media/storage`・携帯の `storage` チャネル）、CH35 の途切れの判定・通知・帯
- 古い組を消さなかった回・写しの無い書庫の確認待ちを知らせること（Q3 の推奨で外した。後から種類を足せる）
- 拠点外の写しと週次の突き合わせの判定そのもの（ST31・ST10 が領域を足す）
- 復元テストを促す仕組み（FR-71。ST32 の上流）
- 外の中継（メール・チャット・プッシュ通知の中継）

## Decisions

### D1（仮）. 新しい読み出しのエンドポイント `GET /server-alerts` と応答の形（Q4 の推奨）

```json
{ "status": "ready", "judged_at": "2026-12-11T03:00:00Z",
  "alerts": [ { "alert_id": 12, "domain": "backup", "kind": "backup_stale",
                "since": "2026-12-08T17:00:00Z", "last_success_at": "2026-12-08T17:00:00Z" } ] }
```

- `status`: `ready`（判定済み。`alerts` が付く）か `pending`（判定を待っている。`alerts` の欄を置かない）。`/outages` の `warming_up` と語を揃えないのは、待つ理由が起動の後の経過だけでないから
- `alert_id`: 台帳の「始まり」の行の識別子（D8）。`domain`: いまは `backup` だけ。`kind`: `backup_stale` / `backup_chosen_unavailable` / `backup_unreadable`
- `since`: 数え始めた時刻（D3）。`backup_unreadable` では台帳でその種類になったと判定した時刻
- `last_success_at`: `backup_stale` は最後に取れた組（どの置き場でも。D3 の 1 の時刻）の時刻、`backup_chosen_unavailable` は選んだ置き場に最後に取れた組の時刻、`backup_unreadable` は空（`null`）
- 問い合わせの文字列: `device_id`（あれば「この端末に返した」を台帳に残す）・`user_id`（省略すると既定の利用者）。`/outages` と同じ
- 認可: `authorize`（収集アプリの資格情報か画面のログイン）。`collector_scope.rs` の `COLLECTOR_ALLOWED` に `(GET, "/server-alerts")` を足す。衛星の許す口には足さない
- 応答に置き場の場所・失敗の種類（`db_copy_failed` など）・誤りの本文を載せない。失敗の種類を返さないのは、通知の文面に出さないものを端末へ渡さないため（端末で文面を分けたくなったら種類を足す）
- OpenAPI: `ServerAlertsResponse`・`ServerAlertItem`・`ServerAlertsStatus` を `bin/openapi.rs` に足し、`docs/openapi.json` を作り直す。`domain`・`kind` は列挙にせず文字列にする（読む側が知らない値を飛ばす約束なので、契約の上でも値を足せる形にする）
- 代わりの案（Q4 のほかの選択肢）: `/outages` に混ぜる・`/media/storage` に足す・`/backup-status` を収集アプリに読ませる。退けた理由は `deep-questions.json` の Q4
- 反転条件: Q4 の答えが推奨と違えば、その形に直す（エンドポイントの形は収集アプリとサーバを一緒に直せば戻る）

### D2（仮）. 知らせるまでの時間は 50 時間（Q2 の推奨）

`backup/alert.rs`（新規）に `pub const BACKUP_ALERT_AFTER: TimeDelta = TimeDelta::hours(50)` を置き、試験が名指しで固定する。
50 時間は毎日 2:00 の回 2 回分（48 時間）に、組の時刻（取り始めた時刻）から取り終わるまでと起動の後の取り直しの分の 2 時間を足したもの。
判定は「`now - 数え始め > 50 時間`」（ちょうど 50 時間は鳴らさない）。

- 反転条件: Q2 の答えが 26 時間・74 時間なら定数を変える。本人が鳴りすぎ・遅すぎと返したら同じ

### D3（仮）. 数え始めの時刻と、状態の記録に足す 2 つの欄

`StatusRecord` に 3 つの欄を足す（`#[serde(default)]`。前の版の記録は欄が無いまま読める）:

| 欄 | 書く時 | 消す時 |
|---|---|---|
| `first_attempt: Option<DateTime>` | `run_to` が回を始めたとき、空なら `started` を入れる（取れた回も失敗した回も） | 消さない・書き換えない |
| `failing_since: Option<DateTime>` | 回が失敗したとき、空なら失敗の時刻を入れる | 回が取れたとき |
| `chosen_first_attempt: Option<{mark, at}>` | 置き場を選んでいて回を始めたとき、空か印がいまの選んだ置き場の印と違えば `{いまの印, started}` を入れる | 置き場を選んでいない回で消す |

数え始め（`backup_stale`）は次の順に最初に使えるもの。「使える」は値があって今より先でないこと:
1. 最後に取れた組の時刻。状態の記録の `last_success.at` と、置き場（既定と、読める選んだ置き場）に残る組の目録の最新の `taken_at` の新しい方（目録は `status.rs` の `count_sets` と同じ数え方で読み、同じ大きさの控え `config.sizes` を使う。壊れた記録を次の回が空から書き直しても、置き場の組から最後に取れた時刻が戻る。review/spec.md R3）
2. `failing_since`
3. 取れた組が一度も無い（`last_success` も `place_success` も空）ときだけ `first_attempt`

どれも使えなければ判定しない（前の版の記録で一度も取れていない PC は、次に取りにいくまで黙る —— spec の Scenario「前の版の状態の記録で一度も取れていなければ、次に取りにいくまで判定しない」）。
`backup_chosen_unavailable` の数え始めは、選んだ置き場の最後に取れた組（`last_success_in(chosen の印)`。今より先なら使わない）の時刻、無ければ `chosen_first_attempt`（印がいまの選んだ置き場と同じときだけ）。どちらも無ければ判定しない。
置き場を選び直した直後に、前の置き場の時刻や `first_attempt` から数えて 50 時間を待たずに鳴らないため（review/spec.md R12）。

- 失わない側を選んでいる: 足すのは状態の記録（ファイル）の欄だけで、DB と記録の形は変えない。消しても次の回で書き直る
- 時計が戻った場合（`last_success.at` が今より先）: 1 を飛ばして 2 を使う。2 が無ければ判定しない（spec の Scenario 2 本）
- 状態の記録が壊れているとき: 次の回が書き直すまでは `backup_unreadable`（D5）。書き直した後は、1 の目録の時刻で `backup_stale` を数える（台帳では同じ異常の種類の変化。重さが同じなので鳴らし直さない）。`first_attempt` は書き直した回から始まるが、目録に組があれば使わない
- 反転条件: 目録を読む費用が問い合わせのたびに重いと分かったら（組が多い置き場）、最新の組の時刻だけを予定の仕事が覚えて渡す

### D4（仮）. 判定を待つ条件（起動の直後・取っている途中）

予定の仕事と口の間に、メモリだけの様子 `BackupProgress`（`Arc<Mutex<…>>`。`App` が持つ）を置く。予定の仕事が書き、口が読む:

| 欄 | 書く時 |
|---|---|
| `booted_at` | 予定の仕事を起こした時刻（`watch` の `booted_at`） |
| `boot_settled: bool` | 起動の後の最初の回が取れたか失敗したとき。または、起動の後の見直しの判定が、起動の待ち（`BootDelay`）でも更新の途中でもなく取らない判定（「今日は取り済み」「まだ時刻でない」）だったとき（取り直しが要らない）。判定は `review` の前に抜ける `nothing_to_do` の分岐（`decide_from`）でも拾う（review/spec.md R13） |
| `running_since: Option<DateTime>` | `run_to` を始める直前に入れ、終わったら消す |

`pending` を返すのは次のどれか:
- `boot_settled` が偽で、`now - booted_at < 2 時間`（`BOOT_SETTLE_LIMIT`）。更新の途中の印などで取り直しが始まらなくても、2 時間で待つのをやめる
- `running_since` があり、`now - running_since <= 24 時間`（`RUNNING_LIMIT`）。24 時間を超えたら止まっているとみなして判定する
- 予定の仕事を起こしていない（設定を読めない）で、サーバが起きてから 2 時間以内（D5）

- 判定のために新しく起きる仕組みを足さない（判定は問い合わせのたびに導く）。待つ様子はメモリだけで、サーバが起き直すと最初から待つ
- 反転条件: 毎週の完全の組が 24 時間を超えて取れる PC があると分かったら（測った値で）、`RUNNING_LIMIT` を延ばす

### D5（仮）. 種類の優先と重さ、`backup_unreadable` の判定（Q3 の推奨）

サーバの起動で、バックアップの様子を 3 つに分けて `App` に持たせる: `Off`（`ASHIATO_BACKUP=off`）・`Unconfigured`（設定を読めずに予定の仕事を起こしていない）・`Running(BackupProgress)`。

- `Off`: 常に `ready` で、バックアップの異常を返さない
- `Unconfigured`: 起きてから 2 時間は `pending`、その後は `backup_unreadable`
- `Running`: 状態の記録を読む。ファイルが無いときは D16 で数える（置き場の組の時刻、組も無ければ予定の仕事を起こした時刻）。**あるのに読めない**（JSON として読めない・大きすぎる・読み出しの誤り）なら `backup_unreadable`。読めれば D3 で `backup_stale`、そうでなければ `backup_chosen_unavailable` を見る
- 1 つの時点で返すのは多くても 1 件。優先は `backup_unreadable` → `backup_stale` → `backup_chosen_unavailable`
- 重さ（端末が鳴らし直すかを決める。D6）: `backup_chosen_unavailable` = 1、`backup_stale` = 2、`backup_unreadable` = 2。重さは収集アプリと見張りと画面がそれぞれ持つ表で、サーバは返さない（知らない種類は飛ばすので、重さも知らない種類には要らない）
- 状態の記録を読むのは `spawn_blocking` の中（`status.rs` の `get` と同じ。応答の無いドライブで実行環境を塞がない）。読む関数は `read_record` と別に、読めないことを返す形を足す（`read_record` は空の記録に代えるので、`GET /backup-status` の振る舞いを変えないために触らない）
- 反転条件: Q3 の答えが「古さだけ」なら `backup_chosen_unavailable` と `backup_unreadable` を外す。「古い組を消さなかった回も足す」なら種類 `backup_retention_skipped`（重さ 1）を足す

### D6（仮）. 端末の決め方と覚え（Q5 の推奨・Q1 の推奨）

PC（`crates/collector-windows/src/server_alert_notice.rs`。新規）と携帯（`ServerAlertNotice.kt`。新規）に、同じ規則の純粋な `decide(state, alerts) -> (action, next)` を置く。CH35 の `outage_notice::decide`・CH30 の `StorageNotice` と同じ形。

- 覚え: `sounded: Map<alert_id, 最後に音を鳴らした種類>` と `shown: bool`。PC は `server-alert-notice.json`（`setup-state.json` と同じ置き場。見張りも同じファイル）、携帯は SharedPreferences
- 入力の一覧から、知らない領域・知らない種類の 1 件を除く。携帯はさらに D11 の重なりを除く。**覚えは除く前の一覧の識別子で保つ**（CH35 D18 と同じ。除いただけで覚えを消さない）
- 除いた後が空: `shown` なら黙って消す。覚えは「前の覚え ∩ 除く前の一覧の識別子」
- 除いた後に、`sounded` に無い識別子か、重さが `sounded` の種類より重い 1 件がある: 音つきで出し、その識別子の種類を `sounded` に入れる
- それ以外: 音を鳴らさずに中身を差し替える（出ていなければ音を鳴らさずに出す）。`sounded` の種類は軽くなっても書き換えない（「軽くなった後にまた重くなっても、鳴らした種類より重くなければ鳴らない」）
- 問い合わせが届かない・200 以外の答え（前の版のサーバの 404 を含む）・`pending`: 何もしない（覚えも通知も変えない）
- 問い合わせの契機: 携帯は `LocationService` の 2 か所で `storagePoller.poll()` の後に `serverAlertPoller.poll()` を呼ぶ。`ServerAlertPoller` は自分の糸を持たず、`StoragePoller` と同じ 1 本の糸（`Executors.newSingleThreadExecutor()`）に積む。同じ契機の空きの読み出しが終わってから一覧を読むので、その契機で読めた空きのレベルを D11 が使う（review/spec.md R4）。PC は `poll_outages` の隣で同じ条件（送り先が開いている・測り直しでない）で `poll_server_alerts`。問い合わせは別の糸で待たない（`OutagePoller` と同じ）
- 見張り: `watch::run_once` の途切れの問い合わせと通知の後に、同じ `cfg.device_id` で 1 回問い合わせ、同じ `decide` と `server-alert-notice.json` で知らせる。届かない数え（`watch-state.json`）には使わない
- 通知を出せない（権限・差出人の登録の失敗）: `kind="server_alert_notice_skipped"` と誤りの種類だけをログに出し、覚えは進めない（次の契機でまた試す）。収集と送信は続ける
- 反転条件: Q5 の答えが「7 日ごとにも鳴らす」なら覚えに最後に鳴らした時刻を足す。「鳴らし直さない」なら重さの比べを外す

### D7（仮）. 通知の札・チャネルと文面

文面は spec（data-durability「携帯と PC の収集アプリと PC の見張りが、サーバの異常を OS の通知で知らせる」）に書いた。表は同じものの写し:

| 種類 | 題 | 本文 |
|---|---|---|
| `backup_stale` | 「バックアップが取れていません」 | 「最後に取れたのは <M/D HH:mm> です」、時刻が無ければ「まだ一度も取れていません」 |
| `backup_chosen_unavailable` | 「選んだ置き場にバックアップが届いていません」 | 「選んだ置き場に最後に取れたのは <M/D HH:mm> です。いまは既定の置き場にだけ取っています」、時刻が無ければ「選んだ置き場にはまだ一度も取れていません。いまは既定の置き場にだけ取っています」 |
| `backup_unreadable` | 「バックアップの状態を読めません」 | 「サーバのバックアップの設定か状態の記録を確かめてください」 |

- 日時は端末の時刻帯で `M/D HH:mm`（月日をゼロで詰めない。携帯・PC・画面で同じ書き方。画面は端末でないので `Asia/Tokyo`）。PC も `chrono::Local` で端末の時刻帯にし、`12/9 02:00` と書く（review/code.md R5・R14 で、PC だけ +9 時間の固定と `%m/%d` の `12/09` になっていたのを spec に揃えた。CH35 の PC の途切れの通知の `%m/%d` は CH35 の振る舞いなので変えない）。反転条件: 本人が携帯の時刻帯でなく日本時間で揃えたいと言ったら、携帯と PC を `Asia/Tokyo` に固定する（spec の「端末の時刻帯」も書き換える）。1 通に複数の異常があれば、題は最も重い 1 件のもの、本文は 1 件 1 行
- 携帯: 新しい通知チャネル `backup`（表示名「バックアップ」）。通知の ID は途切れ・空きと別の定数。押すと収集アプリの画面を開く（今の通知と同じ）
- PC: 新しい札 `backup`（`toast.rs` の `BACKUP_TAG`）。差出人は今の収集アプリの差出人。音なしの差し替えは `SuppressPopup`（今の `show_tagged` と同じ）
- 反転条件: 本人が文面を読み違えると返したら直す（端末の文言だけで、サーバは変えない）

### D8. 台帳 `core.server_alert_ledger`（Q6 の推奨: 残す。答え待ち）

移行 1 本（`migrations/<YYYYMMDDHHMM>_server_alert_ledger.sql` と `.down.sql`。名前は作成時刻。`migrations/ORDER` の末尾へ 1 行）:

| 列 | 型 | 意味 |
|---|---|---|
| `id` | `bigserial` | 行の識別子。`opened` の行の `id` が異常の識別子 |
| `user_id` | `uuid NOT NULL` | 利用者 |
| `alert_id` | `bigint NULL` | `opened` 以外の行が指す異常の識別子（`opened` の行は空） |
| `event` | `text NOT NULL`（`opened` / `changed` / `closed` / `delivered`） | 何が起きたか |
| `domain` | `text NOT NULL` | `backup` |
| `kind` | `text NULL` | `opened`・`changed` の種類（`closed`・`delivered` は空） |
| `counted_from` | `timestamptz NULL` | `opened`・`changed` の数え始め |
| `judged_at` | `timestamptz NOT NULL` | 判定した時刻 |
| `device_id` | `text NULL` | `delivered` の端末識別子 |

- 書き換えと削除を拒むトリガ（`outage_ledger` と同じ形）。`(alert_id, device_id) WHERE event = 'delivered'` に一意の索引（同じ端末に 2 回書かない）
- 判定と書き込みは 1 つの助言ロックの中（`/outages` の `judge_and_record` と同じ。並んだ問い合わせが同じ始まりを 2 行書かない）: 領域ごとに「最後の `opened` で、その後に `closed` の無いもの」を続いている異常とし、今の判定と比べて `opened` / `changed` / `closed` を足す。端末識別子があれば、返す 1 件ごとに `delivered` を足す（あれば何もしない）
- `pending` を返す間は何も書かない
- 置き場の場所・失敗の種類・記録の値の列を持たない
- 出所: Q6（kind irreversible・loss uncaptured）の推奨「残す」。**答え待ち** —— 本人が「残さない」と答えたら、この決定と D9 を外し、識別子は D1 の形のまま状態の記録の時刻から作る（その形は spec の段で書き直す）
- 代償: 表が 1 つと移行が 1 本増える。行は異常が起きたときと端末ごとの初回だけで、1 年で数十行の見込み

### D9（仮）. 台帳を全記録の書き出しに入れない

`export.rs` の分類の正本に `server_alert_ledger` を `Class::Exclude { reason: "サーバの異常の台帳（導出と届けたことの事実。途切れの台帳と同じ扱い）" }` で足す。足さないと分類の無い表として書き出しが止まる。

- 問いの前置き（Q6 の context）は「書き出しにも説明つきで入る」と書いたが、この版は入れない。正典 data-durability「書き出しは台帳・導出・内部の表と、消したことの痕跡を入れない」と、同じ目的の `outage_ledger` が `Exclude` である前例に合わせた。台帳は DB にあり、毎日のバックアップに写るので、残すこと（Q6）は変わらない
- 反転条件: 本人が「書き出しに入れる」と返したら `Include` にし、書き出しの説明に列の意味を足す（行は追記のみなので、後から入れても失うものは無い）

### D10（仮）. 画面の帯

`web/src/ServerAlertBand.tsx`（新規）を `Root.tsx` の `Bands` の `OutageBand` の次に並べる。頁の読み込みで `fetch("/api/server-alerts")`（端末識別子なし）を 1 回。
`status` が `ready` で、知っている領域・種類の 1 件があるときだけ `role="status"` の帯を出す。1 件ごとに「<題>（<本文>）」を D7 の文言で 1 行（spec に書いた）。文言は `messages.ts` の新しい節。リンクは置かない（画面にバックアップの状態の頁が無い）。

- 反転条件: 帯が 1 日の画面で邪魔だと本人が返したら、稼働状況の頁だけにする（CH35 D9 と同じ）。画面にバックアップの状態の頁ができたら、そこへのリンクを足す

### D11（仮）. 携帯の空きの通知との重なり（Q3 の推奨の細部）

携帯は `StoragePoller` が最後に読めた空きのレベルを SharedPreferences に残す（鍵 `last_read_level`。読めなかった回は書き換えない）。`ServerAlertNotice` はそれを読み、`backup_stopped` の間は `backup_stale` の 1 件を除く（通知にも、鳴らすかどうかにも数えない。覚えは D6 のとおり除く前の一覧で保つ）。

- `backup_chosen_unavailable` と `backup_unreadable` は除かない（空き不足が原因ではない）
- `refusing`（原本の受け取りを断っている段）では除かない。`refusing` は原本の置き場の空きの段で、バックアップの置き場の空きが足りていてもなりうる。その通知の文面もバックアップに触れないので、同じ状態を 2 通出すことにならない（review/spec.md R5）
- PC・見張り・画面は空きの通知を持たないので除かない
- 出所: CH35 Q4 の本人の答え「同じ状態を同じ端末で 2 通出さない」（`openspec/specs/collection-coverage/spec.md`）と、空き不足の失敗 `no_space` と `backup_stopped` がほぼ同じ空きの条件を見ていること（review/deep.md R2）
- 反転条件: 空きの通知が出ている間もバックアップの通知を見たいと本人が返したら、除くのをやめる

### D12（仮）. 画面の e2e の作り

共有のサーバはバックアップを切って起きる（`tools/stack.sh`）ので、異常のある状態をサーバに作れない。
帯の表示の Scenario（出る・出ない・`pending`・失敗・知らない種類・1 回だけ）は、本物のブラウザで `page.route("**/api/server-alerts*")` で応答を差し替えて確かめる。
「画面はサーバの異常の一覧を端末識別子を添えずに問い合わせる」は、ブラウザが送った要求の URL に `device_id` が無いことを確かめる。端末識別子の無い問い合わせが台帳に書かないことそのものは、サーバの試験（Task 3 の「端末識別子の無い問い合わせはサーバの異常を届けたことを残さない」）が DB で固定する。
共有のサーバには異常のある状態を作れないので、台帳の行の数を e2e で比べても何も確かめない（review/spec.md R8）。

- 判定（どの状態で何を返すか）はサーバの Rust の試験が DB と状態の記録で固定する。e2e は画面の振る舞いだけを見る
- 反転条件: 応答の差し替えで画面とサーバの食い違いを見逃したと分かったら、e2e 専用のサーバを状態の記録つきで起こす形（CH35 の e2e の専用のサーバと同じ）にする

### D13. 申し送り

- ST44 には申し送らない。ST44 は archive 済みで、収集アプリの資格情報の範囲は `COLLECTOR_ALLOWED` で既に締まっている。この change が自分でそこに 1 行足し、収集アプリの資格情報で 200 を見る試験も Task 4 が持つ（review/deep.md R9 の前提が今のコードと合わなかった。review/spec.md R14）
- `docs/handoff/ST32.md` の ST30 Q5 の節: CH39 が「最後に取れた組が古い」「選んだ置き場に届かない」を引き受けたこと、残したもの（古い組を消さなかった回・写しの無い書庫の確認待ち・復元テストの促し）は同じ一覧に種類を足せること
- `docs/handoff/ST31.md`・`docs/handoff/ST10.md`: 拠点外の写しの失敗・週次の突き合わせの食い違いを知らせるなら、`GET /server-alerts` に領域（`offsite`・`reconcile`）と種類を足し、台帳と端末の決め方（知らない種類を飛ばす・重さの表）に載せる

### D14. 通知の一覧（出す条件・消える条件）

| 端末 | 札・チャネル | 出す条件 | 消える条件 | この change |
|---|---|---|---|---|
| 携帯 | `backup` チャネル | D6（携帯は D11 の重なりを除く） | 除いた後の一覧が空 | **新規** |
| PC | `backup` 札 | D6 | 一覧が空 | **新規** |
| PC（見張り） | `backup` 札 | D6（同じ覚えのファイル） | 一覧が空 | **新規** |
| 携帯 | `storage`・`outage`・常駐など | 今のまま | 今のまま | 変えない |
| PC | `outage`・`unsent`・`watch-unreachable` など | 今のまま | 今のまま | 変えない |
| 画面 | 見出しの上の帯 | D10 | 次に頁を開いたとき一覧が空 | **新規** |

### D15. 携帯と PC と画面が同じ応答を読む（組で確かめる材料）

CH35 D15 と同じ形にする。サーバの試験（`ch39_api_fixture_`）が 4 つの状態（取れていない・取れていなくて一度も取れていない・選んだ置き場に届かない・状態を読めない）で
端末識別子を添えて問い合わせた応答と、知らない領域・知らない種類を混ぜた応答の形を `crates/server/tests/fixtures/server-alerts/ch39-*.json` に置き、
実際の応答と材料の形（鍵・領域・種類。識別子と時刻は除く）が一致することを比べる。PC（`server_alert_notice` の試験）と携帯（Robolectric の試験）と画面（e2e の差し替えの応答）は、その材料を写さずに読む。

### D16. 状態の記録が無いときの数え始め（review/code.md R2・R11）

本人の答え（deep.md settle Q-S1、2026-12-13）: 推奨どおり「知らせる（組の時刻、組も無ければ起こした時刻から 50 時間）」。仮で進めていた向きのまま確定した。

状態の記録のファイルが無い（消えた・状態の置き場に書けない）ときも、`Running` なら黙らない。空の記録として D3 の順で数え、
「最初に取りにいった回の時刻」の代わりに予定の仕事を起こした時刻（`BackupProgress.booted_at`）を使う。

- 置き場に組があれば、D3 の 1（目録の最新の `taken_at`）で数える。記録が無いことは「まだ取りにいっていない」の証にならない（置き場に組がある時点で取りにいったことがある）
- 組も無ければ、起こしてから 50 時間を超えたら `backup_stale`（最後に取れた時刻は空）。毎日 2:00 の回が 2 回走っても記録が無いのは、取れていないか記録を書けていないかで、どちらも本人に知らせる
- 失わない側を選んでいる: 鳴らない側に倒すと、記録を書けないまま取れていない日が続いても本人に届かず、取れなかった日の写しは後から作れない。鳴る側の誤りは、本人が見て消える 1 通で済む
- 起き直すと `booted_at` が新しくなるので、50 時間より短い間隔で起き直すサーバで記録も組も無い場合は鳴らない（記録を書けないままの PC は `backup_status_unwritable` のログが残る）
- 見直す条件（本人の答えを変える材料。答えが変わるまでは変えない）: 新しく入れた PC で、最初の回より前に 50 時間を超えて起きている使い方（予定の時刻を週 1 回にするなど）があると分かったら、組も記録も無いときは判定しない形へ戻す

### D17. 外の中継の部品の検査が見る範囲（review/code.md R7）

`tools/check-no-push-relay.sh` は、製品名の一覧（firebase・lettre・sendgrid など）に加えて、中継の部品が名前に持ちやすい語
（`mail`・`push`・`apns`・`fcm`・`imap`・`ntfy`・`gotify`・`webhook`・`matrix-sdk`）の部分一致で、Cargo.lock の crate 名と携帯の組み立て・ロックを見る。
Scenario「サーバの異常の通知は外の中継の部品を使わない」の担保はここまで: どの語も名前に持たない部品と、標準の HTTP で中継の口を直に呼ぶコードは見つけない
（依存の追加は security-review の席が差分で見る）。語を広げて当たった部品が中継でなければ、その名前を語の外に出す（自己試験は `mail-send` で落ち、中継でない crate で通ることを見る）。

### D18（仮）. tasks.md 7.3 の本数の書き方（review/code.md R8）

7.3 の括弧書きは、入口 `check-ch35-unchanged.sh` の中の下限（`test "$n" -ge 77`）に揃えて「77 本以上」と書く。2026-12-12 の機械の訂正（plan-corrections.md）が
検証コマンドを入口に替えたとき、括弧書きの「90 本以上」が残っていた。検証コマンドと受け入れ条件（CH35 の通知が変わらない）は変えない。
- 反転条件: 入口の下限が変わったら（`ch35_` の試験が足される・消される）、括弧書きも同じ数に直す

### D19. 確認バッチの録画

Web の帯と Android の OS 通知は `tools/recording/scenarios.d/202612131200_ch39.json` のシナリオで撮る。共有の録画サーバにはバックアップ異常を作れないため、Web は D12 と同じく `GET /server-alerts` の応答だけを差し替える。Android は本物の通知欄で、新しい通知・音なしの差し替え・解消後の消去を見せる。

Windows は Task 8.1（本物の通知履歴を使う実行時試験）が未完である。この gate 修正で Task 8.1 を実装しない制約に従い、同じ JSON の waiver に理由を残す。Task 8.1 を実装する変更が Windows Sandbox のシナリオを追加する。

## C と D の対応

| 深掘り | 決定 |
|---|---|
| Q1（推奨: 携帯・PC・画面の帯） | D6・D7・D10・D14 |
| Q2（推奨: 50 時間） | D2・D3・D4 |
| Q3（推奨: 古さ・選んだ置き場に届かない・状態が読めない） | D3・D5・D11 |
| Q4（推奨: 種類つきの一覧のエンドポイント） | D1・D13・D15 |
| Q5（推奨: 重くなったときだけ 1 回鳴らし直す） | D6 |
| Q6（推奨: 残す。A・答え待ち） | D8・D9 |

## Risks / Trade-offs

- [携帯で鳴るのは判定から最大 6 時間後] → 位置の生存信号の契機に相乗りする代償（電池のために新しく起きる仕組みを足さない）。PC は 1 時間以内
- [起動の直後の 2 時間は判定しない] → 更新の途中の印などで取り直しが始まらない場合の上限。PC を毎朝入れる運用でも、2 時間後の契機で判定する
- [PC の電源が切れていればサーバも止まり、判定する者がいない] → 次に入れたとき、取り直しが失敗すればすぐ判定する（spec の Scenario）。止まっている間に知らせる手段は無い（拠点のサーバの限界）
- [状態の記録が消えると、一度も取れていない扱いになり、`first_attempt` が新しく入るまで黙る] → 置き場の組は残っているので記録は失わない。D3 の反転条件
- [前の版の収集アプリは `/server-alerts` を読まない] → サーバを先に入れても何も変わらない。画面の帯は同じ組み立てで入る
- [携帯は空きの通知が `backup_stopped` 以上の間、「取れていない」を出さない] → 空きの通知が同じ状態を知らせている（D11）。空きが戻れば音つきで出る

## Migration Plan

1. サーバを入れる（移行 1 本で表を足す。状態の記録の 2 つの欄は次の回から書く）。前の版の状態の記録で一度も取れていない PC は、次に取りにいく回から数える
2. 画面は同じ組み立てで入る
3. PC と携帯の収集アプリを入れ替える。前の版のサーバに当たると `/server-alerts` は 404 になり、届かないと同じく何もしない
4. 戻すとき: 移行の `.down.sql` は表を落とす（台帳の行は消える）。状態の記録の 2 つの欄は前の版が読み飛ばす

## Open Questions

（なし。答え待ちの Q1〜Q6 は `deep.md`）
