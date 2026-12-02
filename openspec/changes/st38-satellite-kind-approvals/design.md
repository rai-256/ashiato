# ST38 design — 衛星ごとに、読む種類と書く種類を承認できる

## Context

なぜ要るかは proposal.md の Why。ここでは今の持ち方と制約だけを書く。

- **登録簿**: `core.source`（`migrations/202609081618_envelope.sql` ほか）は論理ソースの名前・表示名・間隔・退役などを持ち、種類の列が無い。移行が入れる論理ソースは 27 本。
  書庫の取り込みが、マイアクティビティの製品ごとに実行時に行を足す（`crates/server/src/archive/worker.rs:1118-1134` の `ensure_myactivity_source`）。製品名が ASCII でなければ論理ソースの名前は製品名のハッシュになる（`archive/myactivity.rs:4-22`。premises P8）。
  `core.source` には挿入の前に取り方を埋めるトリガがある（`migrations/202610211000_source_acquisition.sql:35-49`）。同じ形で種類を埋められる
- **衛星**: `core.satellite`（利用者識別子を持たない。ST29 の判断）と `core.satellite_credential`（値のハッシュ・取り消しの時刻）。行は消さない（ST29 D1・D7。`tools/check-immutable.d/202610241210_st29-satellite-credentials.sh`）。
  管理の口は `satellite_admin.rs`（`/satellites…`。画面のログインだけ）。発行は合言葉を入れ直させない（premises P5）
- **衛星向けの口**: `satellite_api.rs` の `GET /satellite/v1/me` だけ。契約は `SatelliteApiDoc` と `docs/satellite-api/`（版 1.0）。口を足したら小さい版を上げ、`tools/check-satellite-contract.sh` が見る（ST42 の正典）
- **合言葉の入れ直し**: ST56・ST59 の口（`/collector-setup`・`/web-password`・`/collector-token`）が、ログインの口と失敗の数えを共有する照合を持つ（`web_session.rs`）。この Story は同じ照合を使う
- **起動のたびに全版の移行を当てる**（`migrations/202610241200_satellite_credentials.sql:3`）。移行の中の初期値は、当て直しで本人の状態を上書きしない形にする
- **書き出し**: `export.rs` は表ごとに含める / 除くを決め、列の一覧と表の列を突き合わせる（`SOURCE_COLUMNS` など）。新しい表と列は分類が無いと書き出しの試験が落ちる

## Goals / Non-Goals

**Goals**
- すべての論理ソースが、移行でも実行時でも、どれか 1 つの種類を持つ。知らないものは外へ出ない側（未分類）に落ちる
- 承認・取り消し・見送る・宣言の増減・衛星を外すの全部で、今の承認が 1 つに決まり、起動し直しても時計が戻っても変わらない
- 外へ出す向きの操作（承認・発行・種類の選び直し）は、ログインしたままの携帯を拾った人にはできない
- 本人が触るのは、衛星を入れるときの 1 回と、取り消すときだけ

**Non-Goals**
- 承認に従って記録を返す・欄を抜く（ST45）。衛星の書き込みと書き手で縛ること（ST39）。AI の経路（ST27）
- 衛星が自分で作る種類（FR-94）と名前の検査・座標と幅の宣言（ST39。`docs/handoff/ST39.md`）
- 記録ごとの「出さない」の印（ST24）
- `core.satellite` に利用者識別子を足すこと（ST29 の判断のまま。D16）

## Decisions

### D1. 種類は表で持ち、行は番号で指す（C11）

- `core.data_kind (id smallint PRIMARY KEY, name text UNIQUE, display_name text, field_only boolean, user_id uuid, created_at timestamptz)`。名前の形は `CHECK (name ~ '^[a-z0-9-]+$')`
- 17 行は固定の番号で入れる（当て直しても増えない。`ON CONFLICT (id) DO NOTHING`）。`photo-location` だけ `field_only = true`（論理ソースの種類にできない）
- 論理ソース・欄・宣言・承認の行は `kind_id` で指す。表示名は画面にだけ出る
- 衛星が作る種類（ST39）は同じ表に足し、名前に衛星の識別子を前置する（`:` を含む）。そのための列（持ち主の衛星）は ST39 が足す（列を足すだけで、今の行は変わらない）

反転条件: 種類の名前を契約に載せる前（main に入る前）に、名前の付け方を変えたいと分かったら変える。載った後は版 2 でしか変えられない。

### D2. 論理ソースの種類は列で持ち、空なら未分類で埋める（C1）

- `core.source` に `kind_id smallint REFERENCES core.data_kind(id)` を足す。移行は 27 本を spec の表のとおり埋める（**`kind_id IS NULL` の行だけ**。本人が選び直した種類を当て直しで戻さない）
- 挿入の前のトリガ `core.source_kind_fill` が、`kind_id` が空なら `unclassified` を入れる。移行の終わりで `kind_id` を `NOT NULL` にし、`field_only` の種類を指せない検査（トリガ）を置く
- 走っている Story が後から論理ソースを足して種類を書き忘れても、行は未分類に入り、`st38_registry_` の試験（移行が入れる論理ソースの種類が表どおり）が落ちて気づく

### D3（仮）. マイアクティビティの製品名で種類を決める（Q5 の推奨）

- `ensure_myactivity_source` が製品名を受けて種類を決め、行に入れる。製品名の一覧 `SEARCH_WATCH_PRODUCTS = ["YouTube", "検索", "Search", "Google 検索", "Chrome"]` に当たれば `search-watch`、当たらなければ `unclassified`
- 既に行がある製品（`ON CONFLICT DO NOTHING`）は種類を変えない（本人が選び直したものを取り込みで戻さない）
- 移行は、実行時に足されていたマイアクティビティの行（本番の DB にあるもの）を、`display_name` の「マイアクティビティ: <製品名>」から同じ一覧で埋める（空の行だけ）

反転条件: 実物の書庫の製品名が一覧と違う（確認バッチで、検索の製品が未分類に出る）なら一覧を直す。外れても未分類に倒れるだけで、外へは出ない（premises P8）。
Q5 で「すべて検索・視聴の履歴に入れる」が選ばれたら、当たらない製品も `search-watch` に入れ、選び直す口（D19）を外す。

### D4. 宣言と承認は行で持ち、消さず、今の状態は行の状態で決める（C2）

- `core.satellite_declaration (id uuid, user_id, satellite_id, kind_id, direction text CHECK IN ('read','write'), origin text NULL（書くときだけ collected / authored / derived）, declared_at, withdrawn_at NULL, withdrawn_reason NULL（'undeclared' / 'removed'）, dismissed_at NULL)`。
  生きた宣言は `withdrawn_at IS NULL`。`(satellite_id, kind_id, direction) WHERE withdrawn_at IS NULL` に一意の索引
- `core.satellite_approval (id uuid, user_id, satellite_id, kind_id, direction, granted_at, initial boolean, revoked_at NULL, revoked_reason NULL（'person' / 'undeclared' / 'removed'）)`。
  生きた承認は `revoked_at IS NULL`。同じ形の一意の索引
- 今の承認は「生きた承認の行があるか」だけで決める。時刻は比べない（時計が戻っても取り消しが効く。review R9）
- 行は消さない。アプリの役割に `DELETE`・`TRUNCATE` を渡さず、`BEFORE DELETE` のトリガでも拒む。`UPDATE` は空の欄（`withdrawn_at`・`dismissed_at`・`revoked_at` と理由）を埋めることだけを許すトリガを置く
- 状態の決め方（衛星・種類・向きごと）: 生きた承認がある → 承認済み / 生きた宣言があり `dismissed_at` が空 → 承認待ち / 生きた宣言があり `dismissed_at` がある → 見送り
- 行は `user_id` を持つ（FR-29）。いまの利用者は 1 人で、既存の表と同じ値を入れる

### D5. 最初の承認は印を見て 1 回だけ入れる（Q1 の推奨・C3）

- `core.initial_approval_applied (id smallint PRIMARY KEY CHECK (id = 1), applied_at timestamptz)`。移行は、この行が無いときだけ最初の承認 23 行（`initial = true`）とこの行を同じまとまりで入れる
- 承認の種類は spec「外部 AI とローカル AI は、最初の承認を 1 回だけ持つ」の表。外部 AI の `search-watch` は入れない（Q1 の推奨）

反転条件: Q1 で「承認する」が選ばれたら、外部 AI に `search-watch` を足して 24 行にする（印より前の移行なので、まだ main に入っていなければ表を直すだけ）。

### D6（仮）. 種類をまたぐ欄は表で持ち、欄の場所は文字列で書く（Q2 の推奨・C8）

- `core.kind_field (id smallint, user_id, source_kind_id, part text CHECK IN ('parsed','raw'), path text, field_kind_id)`。「この種類の論理ソースの記録の、この欄は、この種類に属する」を表す
- 入れる行: `photo`・`video`・`screenshot` × 解析した値の `lat`・`lon` と、原文の位置の欄（ST09 の解析が読む EXIF の GPS の欄と動画の位置の欄。名前は Task 1 が `media.rs` の解析から写す）→ `photo-location`。
  `search-watch`・`unclassified` × 原文の `locationInfos` と `titleUrl#coords`（URL の中の座標の部分）→ `location`
- 欄の場所の読み方（`#coords` が何を指すか）を決めて使うのは読み出しの口（ST45）。この Story は表を持ち、`GET /kinds` で見せるだけ

反転条件: ST45 が欄の場所を別の形で持つほうがよいと決めたら、表の `path` を書き換える（まだ何も外へ出ていないので失うものは無い）。
Q2 で「居た位置だけ抜く」なら `titleUrl#coords` の 2 行を外し、「抜かない」なら `search-watch`・`unclassified` の 4 行を外す。

### D7. 宣言は集まりで置き換え、差だけを行にする（Q4 の推奨・C4・C7）

- `PUT /satellite/v1/declaration` は、衛星の行を `FOR UPDATE` で押さえてから、今の生きた宣言と本文を比べる:
  本文にあって生きた宣言に無い → 新しい宣言の行（承認待ち）/ 生きた宣言にあって本文に無い → `withdrawn_at`・`'undeclared'` を付け、その種類と向きの生きた承認を `'undeclared'` で取り消す /
  書く向きで分類だけが違う → 外して新しく宣言する（承認も取り消す）/ 同じ → 何もしない
- 応答は、置き換えた後の生きた宣言ごとの状態（D4）。同じまとまりで書き、途中で落ちたら何も変えない
- 最初の 2 つの AI の資格情報なら 409 `builtin_satellite`（D8）

### D8（仮）. 最初の 2 つの AI は宣言の行を持たず、未分類を除く全種類を読むと宣言したものとみなす

- 画面の AI の欄は、`unclassified` を除く 16 種類の読むを並べる。承認待ちに数えない（宣言の行が無い）。宣言の口は 409 で断る（宣言で最初の承認を取り消させない）
- 本人が AI の承認を取り消すと、その種類は「承認していない」になる（見送りの印は宣言の行に付けるので、AI には付かない。承認待ちにも出ない）

反転条件: AI の経路（ST27）が、AI 自身に宣言を送らせる形を選んだら、AI にも宣言の行を持たせ、409 を外す（宣言の行を足すだけで、承認は変わらない）。

### D9（仮）. 承認の画面の形（Q7 の推奨の形）

- 「衛星と資格情報」の衛星の欄の中に「承認」の欄を足し、宣言された種類だけを読む・書くの切り替えで並べる。承認待ちは欄の頭に寄せ、欄の見出しに「承認待ち N」
- 種類の中身（論理ソースの表示名と欄）は、種類を押すと開く
- 承認する切り替えを押すと、その場に確認（合言葉の欄・「承認」「やめる」・「取り消しても戻らない」の文）が開く。取り消しは確認なしでその場で切れる
- 「取り消しても、持ち出された写しは戻らない」は、承認の欄の頭と確認の中の 2 か所に出す（PERM-12）
- マイアクティビティの製品の種類を選び直す欄は、「衛星と資格情報」の節の後に置く（製品ごとに今の種類と選ぶ欄）

反転条件: Q7 で別の形（衛星 × 種類の表・承認待ちを印だけで出す・中身をいつも出す・知らせを設定だけ）が選ばれたら、その形に作り直す（画面だけで、行と口は変わらない）。

### D10（仮）. 承認待ちの帯はどの画面でも見出しの上に出す（Q7）

- 画面の枠（`App.tsx`）が、画面を開いたときと画面を移るたびに `GET /satellites` の `pending_total` を読み、1 以上なら見出しの上に「衛星の承認待ち N」を出す。押すと設定の「衛星と資格情報」の節へ移る
- 承認・見送り・取り消しをしたら、読み直す

反転条件: Q7 で「設定を開いたときだけ」が選ばれたら、帯を外し、設定の節の頭にだけ件数を出す。

### D11. 書き出しに種類・欄・宣言・承認と論理ソースの種類を入れる（C9）

- `export.rs` の分類に `data_kind`・`kind_field`・`satellite_declaration`・`satellite_approval` を `Include` で足す（ファイルは `kinds.jsonl`・`kind_fields.jsonl`・`satellite_declarations.jsonl`・`satellite_approvals.jsonl`）。`initial_approval_applied` は `Exclude`（移行の印）
- `SOURCE_COLUMNS` に種類（`kind`。書き出しの view で種類の名前に引き直す）を足す

### D12（仮）. 合言葉を変えた後の一覧は画面だけで作り、今の口を使う（Q6 の推奨）

- `WebPasswordChangePanel.tsx` が、変え終えた応答の後に `GET /satellites` を読み、取り消していない資格情報を発行の新しい順に並べる。取り消しは今の `DELETE /satellites/{id}/credentials/{cid}` を選んだ数だけ呼ぶ（新しい口を足さない）
- 一部の取り消しが落ちたら、落ちた行を一覧に残し「取り消せなかった資格情報があります」と出す

反転条件: Q6 で「変えたら全部取り消す」が選ばれたら、合言葉を変える口が同じまとまりで全部の衛星の資格情報に取り消しの時刻を付ける形に替え、一覧を外す。「そのまま」が選ばれたら、この D を外す。

### D13. 合言葉の入れ直しは ST59 の照合をそのまま使う（Q3 の推奨）

- 承認の口・発行の口・種類を選び直す口（`unclassified` 以外へ）は、`web_session.rs` の今の合言葉の照合（失敗の遅れ・回数の制限・失敗の数えの共有）を通す。照合の前に、ログインの印 → 呼び出し元の種類 → 本文が JSON か → 回数の制限 の順に見る（ST59 と同じ順）
- 読み出しの記録の行の口の名前は、`satellite-approval`・`satellite-credential-issue`・`source-kind`。入れた合言葉は行に残さない

反転条件: Q3 で「承認だけ」なら発行の口から照合を外す。「どちらも押し直すだけ」なら 3 つの口から照合を外し、画面の確認を合言葉の欄の無い確認にする。

### D14. 内部の口の形

- `GET /kinds` → `{"kinds": [{"name", "display_name", "field_only", "sources": [{"logical_source", "display_name", "reassignable"}], "fields": [{"source_kind", "part", "path"}]}]}`
- `PUT /sources/{logical_source}/kind` 本文 `{"kind": <名前>, "password"?: <合言葉>}`
- `POST /satellites/{id}/approvals` 本文 `{"kind", "direction", "password"}`・`DELETE /satellites/{id}/approvals/{kind}/{direction}`・`POST /satellites/{id}/declarations/{kind}/{direction}/dismiss`
- `GET /satellites` の衛星ごとに `kinds: [{"kind", "direction", "state", "origin"}]` と `declared: bool`（宣言の行を 1 つでも持ったか）、応答の頭に `pending_total`
- どれも画面のログインだけで通る（API の合言葉の許可の一覧に入れない）。`docs/openapi.json` に載せる

### D15. 衛星向けの契約を 1.1 に上げる

- `docs/satellite-api/versions.json` の版 1 を `1.1` にし、`SatelliteApiDoc` に宣言の 2 つの口と型を足し、`docs/satellite-api/v1/*` を書き出し直す。`tools/check-satellite-contract.sh` が通ることを確かめる（足しただけなので壊す変更にならない）

### D16. `core.satellite` に利用者識別子を足さない（review R14）

- ST29 は衛星の行に利用者識別子を持たせなかった。この Story の新しい行は持つ（D4）。衛星の行に足すのは、利用者が 2 人以上になる前に、衛星の表を触る Story が決める

### D17. アプリの役割の権限

- `grants.sql` に新しい表を足す: `data_kind`・`kind_field` は `SELECT`、`satellite_declaration`・`satellite_approval` は `SELECT, INSERT, UPDATE`、`initial_approval_applied` は `SELECT`。`core.source` の `kind_id` の `UPDATE` を渡す（選び直し）。どの表にも `DELETE`・`TRUNCATE` を渡さない

### D18（仮）. 本人が取り消した種類は見送りと同じに扱う

- 承認の取り消し（`'person'`）は、同じ種類と向きの生きた宣言に `dismissed_at` を付ける。承認待ちに戻さない

反転条件: 取り消した種類も承認待ちに出してほしいと分かったら、`dismissed_at` を付けない（行の作り方だけで、記録は変わらない）。

### D19（仮）. 選び直せるのはマイアクティビティの製品だけ（Q5 の推奨）

- `c03-myactivity-` で始まる論理ソースだけを選び直せる。ほかの論理ソースの種類は移行が決め、画面から変えない
- `unclassified` へ戻すのは締める向きなので合言葉を求めない

反転条件: 本体のほかの論理ソースも本人が割り直したいと分かったら、選び直せる範囲を広げる（外へ出す向きには同じ確認）。

## Risks / Trade-offs

- **種類の名前が契約に固まる**: 宣言の口に載った日から、17 の名前は版 1 で変えられない。表示名は変えられる
- **製品名の一覧が実物と違う**: 検索の製品が未分類に落ちて、ローカル AI にも渡らない（取り込みは続く）。確認バッチで種類の中身を見て直す（D3）
- **欄の表は読み出しの口がまだ使わない**: ST45 が表を読まずに作ると、抜くはずの欄が出る。`docs/handoff/ST45.md` に、表を読むことと `locationInfos`・URL の座標を持つ項目の試験を置く
- **承認しても何も渡らない期間**: ST45 と ST39 の前は、承認は画面と行に残るだけ。設定の節の頭の文（MODIFIED）で本人に知らせる
- **発行に合言葉が要る**: 衛星を入れるたびに合言葉を 1〜2 回入れる（Q3 の cost）

## Migration Plan

- 前進: `migrations/<YYYYMMDDHHMM>_satellite_kinds.sql`（D1〜D6・D17）。`migrations/ORDER` の末尾に 1 行。当て直せる形（`IF NOT EXISTS`・`ON CONFLICT DO NOTHING`・空の行だけ埋める・印を見る）
- 戻し: 同じ名前の `.down.sql`（トリガ・表・列を外す）。宣言と承認の行は戻しで消える（承認はまだ何も渡していないので、外へ出たものは無い）
