# ST38 design — 衛星ごとに、読む種類と書く種類を承認できる

## Context

なぜ要るかは proposal.md の Why。ここでは今の持ち方と制約だけを書く。

- **登録簿**: `core.source`（`migrations/202609081618_envelope.sql` ほか）は論理ソースの名前・表示名・間隔・退役などを持ち、種類の列が無い。移行が入れる論理ソースは 27 本。
  書庫の取り込みが、マイアクティビティの製品ごとに実行時に行を足す（`crates/server/src/archive/worker.rs:1118-1134` の `ensure_myactivity_source`）。製品名が ASCII でなければ論理ソースの名前は製品名のハッシュになる（`archive/myactivity.rs:4-22`。premises P8）。
  `core.source` には挿入の前に取り方を埋めるトリガがある（`migrations/202610211000_source_acquisition.sql:35-49`）。同じ形で種類を埋められる
- **衛星**: `core.satellite`（利用者識別子を持たない。ST29 の判断）と `core.satellite_credential`（値のハッシュ・取り消しの時刻）。行は消さない（ST29 D1・D7。`tools/check-immutable.d/202610241210_st29-satellite-credentials.sh`）。
  管理の口は `satellite_admin.rs`（`/satellites…`。画面のログインだけ）。発行はパスワードを入れ直させない（premises P5）
- **衛星向けの口**: `satellite_api.rs` の `GET /satellite/v1/me` だけ。契約は `SatelliteApiDoc` と `docs/satellite-api/`（版 1.0）。API を足したらマイナーバージョンを上げ、`tools/check-satellite-contract.sh` が見る（ST42 の正典）
- **パスワードの入れ直し**: ST56・ST59 の口（`/collector-setup`・`/web-password`・`/collector-token`）が、ログインの口と失敗の数えを共有する照合を持つ（`web_session.rs`）。この Story は同じ照合を使う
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
- 挿入の前のトリガ `core.source_kind_fill` が、`kind_id` が空なら `unclassified` を入れる。`field_only` の種類を指せない検査（トリガ）を置く
- 移行の順: 27 本を埋める → マイアクティビティの既存の行を製品名で埋める（D3）→ **まだ空の行を全部 `unclassified` で埋める** → `kind_id` を `NOT NULL` にする。
  トリガは挿入にしか効かないので、ORDER で ST38 より前に入る移行（走っている Story のもの）が足した論理ソースは空のまま残る。埋めずに `NOT NULL` にすると移行が落ち、起動のたびに当てる移行なのでサーバが起動しない（review/spec.md R5）
- 走っている Story が後から論理ソースを足して種類を書き忘れても、行は未分類に入る（外へ出ない側）。表に載せ忘れたことは `st38_registry_` の試験（移行が入れる論理ソースの種類が表どおり）が落ちて気づく

### D3（仮）. マイアクティビティの製品名で種類を決める（Q5 の推奨）

- `ensure_myactivity_source` が製品名を受けて種類を決め、行に入れる。製品名の一覧 `SEARCH_WATCH_PRODUCTS = ["YouTube", "検索", "Search", "Google 検索", "Chrome"]` に当たれば `search-watch`、当たらなければ `unclassified`
- 既に行がある製品（`ON CONFLICT DO NOTHING`）は種類を変えない（本人が選び直したものを取り込みで戻さない）
- 移行は、実行時に足されていたマイアクティビティの行（本番の DB にあるもの）を、`display_name` の「マイアクティビティ: <製品名>」から同じ一覧で埋める（空の行だけ）

反転条件: 実物の書庫の製品名が一覧と違う（確認バッチで、検索の製品が未分類に出る）なら一覧を直す。外れても未分類に倒れるだけで、外へは出ない（premises P8）。
Q5 で「すべて検索・視聴の履歴に入れる」が選ばれたら、当たらない製品も `search-watch` に入れ、選び直す口（D19）を外す。種類「未分類」そのものは残す（Q5 でなく C1 の既定。どの規則にも当たらない論理ソースの受け皿）。
変わる Requirement と Scenario: data-sensitivity「マイアクティビティの製品は製品名で種類が決まり、本人が設定画面で選び直せる」の全部（`書庫で初めて見た製品は未分類に入る` は `search-watch` に、選び直しの Scenario 8 本は外す）・「移行の前からある製品の行は、製品名で種類が入る」・
画面の「画面で未分類の製品を位置に選び直すとパスワードの確認が開く」・「別の種類に選び直した製品の居た位置も、位置の種類に属する」・選び直しの口を含む Scenario（「発行の口で回数の制限まで失敗すると、承認の口と選び直しの口も断る」「承認・発行・選び直しの求めの行の結果は、返した状態のとおりに残る」）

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
変わる Requirement と Scenario: data-sensitivity「外部 AI とローカル AI は、最初の承認を 1 回だけ持つ」の本文（1 行目に `search-watch` を足し、3 行目を外す）・`移行の後、2 つの AI の承認は最初の表のとおり`（8 → 9 種類）・`取り消した最初の承認は、移行を当て直しても戻らない`（ほかの 7 → 8 種類）・
`移行を当て直しても最初の承認は増えない`（23 → 24 行）・`外部 AI に検索・視聴の履歴を後から承認できる`（外す）・`移行の後、衛星の承認待ちの件数は 0`（`search-watch` を `person` だけに）。`docs/handoff/ST27.md` の「外部 AI に 8 種類」も直す

### D6（仮）. 種類をまたぐ欄は表で持ち、欄の場所は文字列で書く（Q2 の推奨・C8）

- `core.kind_field (id smallint, user_id, source_pattern text, part text CHECK IN ('parsed','raw'), path text, field_kind_id)`。「この名前の形の論理ソースの記録の、この欄は、この種類に属する」を表す。`(source_pattern, part, path)` に一意の索引（当て直しで増えない）
- 入れる行は spec の表の 32 行。写真・動画の原文は、収集アプリが EXIF のタグ・入れ物の値・端末の写真の一覧の列を名前ごとに全部写す（`collector-android/app/src/main/kotlin/dev/ashiato/collector/MediaMetaReader.kt:17-22`・`MediaRecord.kt:249-274`）。
  位置のタグを 1 つずつ並べると、端末の版が足したタグが抜ける。名前の前置き（`exif.GPS*`）でまとめ、位置を持ちうる `Xmp` と写真の一覧の `latitude` / `longitude` の列も入れる（入っていなくても害が無い側）
- 欄の場所の読み方（`#coords` が何を指すか・`*` の当て方）を決めて使うのは読み出しの口（ST45）。この Story は表を持ち、`GET /kinds` で見せるだけ

反転条件: ST45 が欄の場所を別の形で持つほうがよいと決めたら、表の `path` を書き換える（まだ何も外へ出ていないので失うものは無い）。
Q2 で「居た位置だけ抜く」なら `*#coords` の 6 行を外し、「抜かない」なら `location` の 9 行を外す。
変わる Requirement と Scenario: data-sensitivity「種類をまたぐ欄を登録簿に持つ」の表と行の数（32）・`検索・視聴の履歴の居た位置と URL の座標は位置の種類に属する`・`別の種類に選び直した製品の居た位置も、位置の種類に属する`・`移行を 2 回当てても欄の表の行の数は同じ`・
画面の `種類を押すと中身が開く`（出す文）と、設定画面の Requirement の「居た位置と URL の座標は…」の文。`docs/handoff/ST45.md` の ST38 の節も直す

### D7. 宣言は集まりで置き換え、差だけを行にする（Q4 の推奨・C4・C7）

- `PUT /satellite/v1/declaration` は、衛星の行を `FOR UPDATE` で押さえてから、今の生きた宣言と本文を比べる:
  本文にあって生きた宣言に無い → 新しい宣言の行（承認待ち）/ 生きた宣言にあって本文に無い → `withdrawn_at`・`'undeclared'` を付け、その種類と向きの生きた承認を `'undeclared'` で取り消す /
  書く向きで分類だけが違う → 外して新しく宣言する（承認も取り消す）/ 同じ → 何もしない
- 応答は、置き換えた後の生きた宣言ごとの状態（D4）。同じまとまりで書き、途中で落ちたら何も変えない
- 最初の 2 つの AI の資格情報なら 409 `builtin_satellite`（D8）

反転条件: Q4 で「本人が画面で宣言を入れる」か「登録のときに宣言を入れる」が選ばれたら、衛星向けの宣言の口と契約の 1.1（D15）を外し、画面か登録の口が同じ差の取り方で宣言の行を作る。
変わる Requirement と Scenario: satellite-platform「衛星は自分の資格情報で、読む種類と書く種類を宣言する」の全部と、MODIFIED で版を `1.1` にした 5 本（正典の `1.0` のままに戻す）・「衛星の資格情報では、まだどの口も通らない」の宣言の口の文・
data-sensitivity の「宣言が増えた種類だけが承認待ちになり、見送ると承認待ちから外れる」の Scenario の宣言の送り方・画面の「宣言がまだ届いていない衛星の欄には、そのことが出る」の文
### D8（仮）. 最初の 2 つの AI は宣言の行を持たず、未分類を除く全種類を読むと宣言したものとみなす

- 画面の AI の欄は、`unclassified` を除く 16 種類の読むを並べる。承認待ちに数えない（宣言の行が無い）。宣言の口は 409 で断る（宣言で最初の承認を取り消させない）
- AI の承認していない種類（最初から承認しなかった種類と、本人が取り消した種類）の状態は `not_approved`（内部の `GET /satellites` にだけ出る。衛星向けの宣言の口の状態は 3 つのまま —— AI は宣言の口を 409 で断られるので、そこに出ることが無い）。見送りの印は宣言の行に付けるので、AI には付かない。承認待ちにも出ない

反転条件: AI の経路（ST27）が、AI 自身に宣言を送らせる形を選んだら、AI にも宣言の行を持たせ、409 を外す（宣言の行を足すだけで、承認は変わらない）。

### D9（仮）. 承認の画面の形（Q7 の推奨の形）

- 「衛星と資格情報」の衛星の欄の中に「承認」の欄を足し、宣言された種類だけを読む・書くの切り替えで並べる。承認待ちは欄の頭に寄せ、欄の見出しに「承認待ち N」
- 種類の中身（論理ソースの表示名と欄）は、種類を押すと開く
- 承認する切り替えを押すと、その場に確認（パスワードの欄・「承認」「やめる」・「取り消しても戻らない」の文）が開く。取り消しは確認なしでその場で切れる
- 「取り消しても、持ち出された写しは戻らない」は、承認の欄の頭と確認の中の 2 か所に出す（PERM-12）
- マイアクティビティの製品の種類を選び直す欄は、「衛星と資格情報」の節の後に置く（製品ごとに今の種類と選ぶ欄）

反転条件: Q7 で別の形（衛星 × 種類の表・承認待ちを印だけで出す・中身をいつも出す・知らせを設定だけ）が選ばれたら、その形に作り直す。並べ方と出し方だけなら行と口は変わらない。
「見送る」を外す形が選ばれたら、見送るの口・宣言の行の `dismissed_at`・状態 `dismissed`（衛星向けの契約の版 1 に載る。契約が main に入る前に限る）・D18・D21 も外す。
変わる Requirement と Scenario: data-sensitivity「設定画面の衛星の欄で…」と「承認待ちがあれば、どの画面でも見出しの上に件数が出る」の全部、見送るを外すなら「宣言が増えた種類だけが承認待ちになり、見送ると承認待ちから外れる」の見送るの Scenario 3 本と、宣言の口の `状態を読む口は今の宣言と承認を返す`

### D10（仮）. 承認待ちの帯はどの画面でも見出しの上に出す（Q7）

- 画面の枠（`App.tsx`）が、画面を開いたときと画面を移るたびに `GET /satellites` の `pending_total` を読み、1 以上なら見出しの上に「衛星の承認待ち N」を出す。押すと設定の「衛星と資格情報」の節へ移る
- 承認・見送り・取り消しをしたら、読み直す

反転条件: Q7 で「設定を開いたときだけ」が選ばれたら、帯を外し、設定の節の頭にだけ件数を出す。

### D11. 書き出しに種類・欄・宣言・承認と論理ソースの種類を入れる（C9）

- `export.rs` の分類に `data_kind`・`kind_field`・`satellite_declaration`・`satellite_approval` を `Include` で足す（ファイルは `kinds.jsonl`・`kind_fields.jsonl`・`satellite_declarations.jsonl`・`satellite_approvals.jsonl`）。`initial_approval_applied` は `Exclude`（移行の印）
- `SOURCE_COLUMNS` に種類（`kind`。書き出しの view で種類の名前に引き直す）を足す

### D12（仮）. パスワードを変えた後の一覧は画面だけで作り、今の口を使う（Q6 の推奨）

- `WebPasswordChangePanel.tsx` が、変え終えた応答の後に `GET /satellites` を読み、取り消していない資格情報を発行の新しい順に並べる。取り消しは今の `DELETE /satellites/{id}/credentials/{cid}` を選んだ数だけ呼ぶ（新しい口を足さない）
- 一部の取り消しが落ちたら、落ちた行を一覧に残し「取り消せなかった資格情報があります」と出す

反転条件: Q6 で「変えたら全部取り消す」が選ばれたら、パスワードを変える口が同じまとまりで全部の衛星の資格情報に取り消しの時刻を付ける形に替え、一覧を外す。「そのまま」が選ばれたら、この D を外す。

### D13. パスワードの入れ直しは ST59 の照合をそのまま使う（Q3 の推奨）

- 承認の口・発行の口・種類を選び直す口（`unclassified` 以外へ）は、`web_session.rs` の今のパスワードの照合（失敗の遅れ・回数の制限・失敗の数え）を通す。失敗の数えは画面のパスワードを照らす全部の口で 1 つ（ある口で制限まで失敗したら、ほかの口でも照らせない。spec に書いた）
- 断る順と、読み出しの記録の口の名前・行の結果は spec に書いた（ST59 と同じ順と割り当て）。ST59 と同じにするのは、同じ照合を通る口が求めの形で違う断り方をしないため

反転条件: Q3 で「承認だけ」なら発行の口から照合を外す。「どちらも押し直すだけ」なら 3 つの口から照合を外し、画面の確認をパスワードの欄の無い確認にする。
変わる Requirement と Scenario（「承認だけ」）: satellite-platform の MODIFIED「衛星ごとに資格情報を発行し、値は発行の直後に 1 回だけ見せる」と「設定画面に「衛星と資格情報」の節がある」を正典に戻す（発行のパスワードの文と Scenario 5 本を外す）・data-sensitivity の MODIFIED「誰がいつ読んだかを…」から発行を外す・`発行の口で回数の制限まで失敗すると、承認の口と選び直しの口も断る` の前提を承認の口に替える。
（「どちらも押し直すだけ」）: さらに data-sensitivity のパスワードを含む Scenario（`パスワードを入れ直すと、宣言された種類を承認できる`・`パスワードが違えば承認されない`・`失敗が回数の制限を超えると、正しいパスワードでも承認できない`・`書く種類もパスワードを入れ直して承認する`・`パスワードを入れ直すと、未分類の製品を位置に選び直せる`・`パスワードが違えば種類は変わらない`・画面の `承認の切り替えを押すとパスワードの確認が開き、正しいパスワードで承認される`・`違うパスワードでは切り替えが戻る`・`画面で未分類の製品を位置に選び直すとパスワードの確認が開く` ほか）を、確認のボタンを押す形に書き直す。名前が変わるので試験の印も変わる

### D14. 内部の口の形

欄の名前は spec（`GET /kinds` と `GET /satellites`）にも書いた。画面と e2e がこの名前に依るので、spec が正本。ここは口の一覧だけ。

- `GET /kinds` → `{"kinds": [{"name", "display_name", "field_only", "sources": [{"logical_source", "display_name", "reassignable"}], "fields": [{"source", "part", "path"}]}]}`
- `PUT /sources/{logical_source}/kind` 本文 `{"kind": <名前>, "password"?: <パスワード>}`
- `POST /satellites/{id}/approvals` 本文 `{"kind", "direction", "password"}`・`DELETE /satellites/{id}/approvals/{kind}/{direction}`・`POST /satellites/{id}/declarations/{kind}/{direction}/dismiss`
- `GET /satellites` の衛星ごとに `kinds: [{"kind", "direction", "state"（approved / pending / dismissed / not_approved）, "origin"}]` と `declared: bool`（宣言の行を 1 つでも持ったか）、応答の頭に `pending_total`
- どれも画面のログインだけで通る（API の合言葉の許可の一覧に入れない）。`docs/openapi.json` に載せる

### D15. 衛星向けの契約を 1.1 に上げる

- `docs/satellite-api/versions.json` の版 1 を `1.1` にし、`SatelliteApiDoc` に宣言の 2 つの口と型を足し、`docs/satellite-api/v1/*` を書き出し直す。`tools/check-satellite-contract.sh` が通ることを確かめる（足しただけなので破壊的変更にならない）
- 正典の 5 つの Requirement の Scenario が版の値 `1.0` を名指ししている（ページ・`info.version`・`/satellite/v1/me` の本文・版の一覧・`unsupported_version` の本文）。MODIFIED に写して `1.1` に直した。それを確かめる既存の試験（`crates/server/src/st42_tests.rs` の版の固定値など）も `1.1` に直す（review/spec.md R2）

### D16. `core.satellite` に利用者識別子を足さない（review R14）

- ST29 は衛星の行に利用者識別子を持たせなかった。この Story の新しい行は持つ（D4）。衛星の行に足すのは、利用者が 2 人以上になる前に、衛星の表を触る Story が決める

### D17. アプリの役割の権限

- `grants.sql` に新しい表を足す: `data_kind`・`kind_field` は `SELECT`、`satellite_declaration`・`satellite_approval` は `SELECT, INSERT, UPDATE`、`initial_approval_applied` は `SELECT`。`core.source` の `kind_id` の `UPDATE` を渡す（選び直し）。どの表にも `DELETE`・`TRUNCATE` を渡さない

### D18（仮）. 本人が取り消した種類は見送りと同じに扱う

- 承認の取り消し（`'person'`）は、同じ種類と向きの生きた宣言に `dismissed_at` を付ける。承認待ちに戻さない

反転条件: 取り消した種類も承認待ちに出してほしいと分かったら、`dismissed_at` を付けない（行の作り方だけで、記録は変わらない）。

### D19（仮）. 選び直せるのはマイアクティビティの製品だけ（Q5 の推奨）

- `c03-myactivity-` で始まる論理ソースだけを選び直せる。ほかの論理ソースの種類は移行が決め、画面から変えない
- `unclassified` へ戻すのは締める向きなのでパスワードを求めない

反転条件: 本体のほかの論理ソースも本人が割り直したいと分かったら、選び直せる範囲を広げる（外へ出す向きには同じ確認）。

### D20（仮）. 欄の表は論理ソースの名前の形で引く（review/spec.md R3）

- 欄の表の鍵を、論理ソースの種類でなく論理ソースの名前の形（名前か前置き）にする（D6 の `source_pattern`）。本人がマイアクティビティの製品を `browser-history`（外部 AI が最初から読める）などへ選び直しても、`locationInfos` と URL の座標は `location` として抜かれる
- 種類で引くと、選び直しで欄の行が外れ、位置を承認していない衛星に居た位置が渡る（取り消せない。PERM-12）。名前で引くのは失わない側で、費用は表の行が前置き 3 つ分（`location` の 9 行）になるだけ

反転条件: 本人が「選び直した種類の承認で、居た位置も渡してよい」と決めたら、種類で引く形に戻す（表の鍵を替えるだけ。まだ何も外へ出ていない）。Q2 で「抜かない」なら、この D ごと要らない。

### D21（仮）. 見送った種類が承認待ちに戻るのは、その種類が外されてもう一度宣言されたときだけ（review/spec.md R12）

- 見送りの印は宣言の行に付く（D4）。衛星がほかの種類を足しても、見送った種類の宣言の行は生きたままなので、承認待ちに戻らない。その種類が宣言から外れて（行に `withdrawn_at`）、もう一度宣言されると新しい行になり、承認待ちから始まる
- Q7 の推奨の形の文（「次に宣言が増えるまで」）をこの読み方に揃えた（`deep-questions.json` の Q7 の `draft`・`deep.md`・`proto.html`）

反転条件: 本人が「衛星の宣言がほかの種類で増えたら、見送った種類も承認待ちに戻してほしい」と答えたら、宣言の置き換えで新しい種類が増えたときに、その衛星の見送りの印を外す（行の作り方だけで、記録は変わらない）。

### D22（仮）. 衛星の小節は見出しで畳める。最初は開いていて、畳んだことを覚えない（第 1 回の合意の違和感）

- 小節の見出し（名前・「最初から」の印・「承認待ち N」）をボタンにし、押すと畳む・開く（`aria-expanded`。Enter と Space でも）。畳んでいる間も見出しの「承認待ち N」は出す（帯から節へ移ったときに承認待ちが見えなくならない）
- 設定画面を開いたときは、どの小節も開いている。畳んだことはどこにも保存しない（`SatellitesPanel.tsx` の state だけ。`localStorage` にも置かない）
- 畳んでも中身を捨てない（描画を外さず隠すだけ）。発行した値・入力途中の確認は、もう一度開くと残っている。値は今までどおり「閉じる」か画面を離れたときだけ消える
- 畳めるのは衛星ごとの小節だけ。節の頭の文・外した衛星の並び・マイアクティビティの製品の欄は畳まない

なぜ最初を開いた状態にするか: ST29 の Scenario（「小節の『資格情報を発行』を押す」など）と ST38 の承認の Scenario は、小節の中の操作をそのまま押す。最初を畳むと、それらが一手増えて偽になり、「壊してはいけないもの」に当たる。

反転条件: 本人が「開くたびに畳み直すのが手間」と言ったら、畳んだ衛星の識別子をこのブラウザに覚える（覚えるのは識別子と開閉だけ。承認待ちのある小節は覚えに依らず開く）。「最初から畳んでほしい」と言ったら、承認待ちの無い小節を畳んで出し、ST29・ST38 の画面の試験に「小節を開く」一手を足す。どちらも画面だけの直しで、行と口は変わらない。
変わる Requirement と Scenario: satellite-platform「設定画面に「衛星と資格情報」の節がある」の畳む SHALL 3 行と、足した Scenario 5 本（`衛星の小節は見出しを押すと畳め、もう一度押すと開く`・`畳んだ小節の見出しにも承認待ちの件数が出る`・`発行した値を開いたまま畳んでも、もう一度開くと値は残っている`・`承認の確認を開いたまま Space で畳んでも、もう一度開くと確認は残っている`・`畳んだ小節は、設定画面を読み込み直しても、ほかの頁から戻っても開いている`）

### D23（仮）. 本体の種類の行も今の利用者識別子を持つ（review/code.md R3）

- `core.data_kind.user_id` を `NOT NULL` にし、本体の 17 行に今の利用者（欄・宣言・承認の行と同じ nil の UUID）を入れる。spec data-sensitivity の「種類・欄の種類・宣言・承認の行に利用者識別子を持たせる」の SHALL に合わせた（D1 は列を置くだけで値を書いていなかった）
- 「…行は利用者識別子を持つ」の試験は、種類と欄の表も数える

なぜこちらか: spec の本文を変えずに済み、後から「本体の種類は利用者に属さない」と決めても、列を NULL 可に戻して値を消すだけで戻せる（行は 17 行で、種類の名前と番号は変わらない）。逆向き（spec を直す）は要件の本文を変える。

反転条件: 複数の利用者を持つときに「本体の種類は全員で共有し、利用者を持つのは衛星が作る種類から」と決まったら、`user_id` を NULL 可に戻し、本体の 17 行を NULL にして、spec の SHALL を「衛星が作る種類の行」に直す。

### D24. 書き出し用の読み出しを 2 つ目の移行に分け、core.source の列を変える版は作り直す（review/code.md R18）

計画（tasks.md の Global Constraints「移行は 1 対・ORDER の末尾に 1 行」「書き換え禁止の検査は Story ごとの新しいファイルに置き、共有の台本の本体に書き足さない」）からずれたので、経緯と規則を残す。

- **2 つ目の移行**: `migrations/202612031300_source_export_view.sql`（と `.down.sql`）。D11 の書き出しで、論理ソースの行に種類の名前（`kind`）を引き直した読み出し `core.source_export` を置く。Task 8 の指摘 F1（書き出しが種類の番号しか持たず、読む側が名前を引けない）への直しで、種類の表の版（`202612031200_satellite_kinds`）を書き換えずに後ろへ足した
- **読み出しが core.source の列を名指しするので、それより前の版の戻しが依存で落ちる**。回り込みを手で書いた所: `tools/check-immutable.sh` の戻しの節（ST03 の戻しの前に読み出しを戻す 3 行。共有の台本の途中への挿入）・`tools/check-immutable.d/202610241210_st29-satellite-credentials.sh`（戻した後に ST38 の 2 つの版を当て直す行に版の名前を直書き）・`crates/server/src/media_migration_tests.rs` の ST09 の戻しの試験（先に `DROP VIEW core.source_export`）。どれも「後の版が前の版の表を読む」ことから来る、戻しの順の直しで、検査を緩めていない
- **規則（Story をまたぐ）**: ORDER でこの版より後にあって core.source の列を足す・消す・型を変える・名前を変える版は、同じ版で `core.source_export` も作り直す（足すなら末尾に足す。消す・型を変えるなら先に外して作り直す）。`tools/check-migrations.sh` が機械で落とす（`check_source_export`。自己検査に落ちる形と通る形の 5 本）。規則の正本は ADR `docs/adr/202612040000-source-export-view-rebuild.md`

なぜ 1 つ目の版に入れ直さないか: 1 つ目の版は ST38 の中で既に当てた DB があり（R15）、版の記録に載った版の中身を変えると指紋の警告になる。後ろに足すほうが当て直しの道が単純。

反転条件: 書き出しが読み出しをやめて、種類の名前を Rust 側で引くようにしたら、2 つ目の版を戻して規則と検査を外す（ADR を置き換え済みにする）。

## Risks / Trade-offs

- **種類の名前が契約に固まる**: 宣言の口に載った日から、17 の名前は版 1 で変えられない。表示名は変えられる
- **製品名の一覧が実物と違う**: 検索の製品が未分類に落ちて、ローカル AI にも渡らない（取り込みは続く）。確認バッチで種類の中身を見て直す（D3）
- **欄の表は読み出しの口がまだ使わない**: ST45 が表を読まずに作ると、抜くはずの欄が出る。`docs/handoff/ST45.md` に、表を読むことと `locationInfos`・URL の座標を持つ項目の試験を置く
- **承認しても何も渡らない期間**: ST45 と ST39 の前は、承認は画面と行に残るだけ。設定の節の頭の文（MODIFIED）で本人に知らせる
- **発行にパスワードが要る**: 衛星を入れるたびにパスワードを 1〜2 回入れる（Q3 の cost）

## Migration Plan

- 前進: `migrations/<YYYYMMDDHHMM>_satellite_kinds.sql`（D1〜D6・D17）。`migrations/ORDER` の末尾に 1 行。当て直せる形（`IF NOT EXISTS`・`ON CONFLICT DO NOTHING`・空の行だけ埋める・印を見る）
- 戻し: 同じ名前の `.down.sql`（トリガ・表・列を外す）。宣言と承認の行は戻しで消える（承認はまだ何も渡していないので、外へ出たものは無い）
