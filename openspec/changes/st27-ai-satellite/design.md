## Context

動機は `proposal.md` の Why。いまの状態と制約:

- 本体の衛星向けの API（`/satellite/v1/…`。契約 v1 の版 1.3）は、外部 AI・ローカル AI の資格情報にもう開いている（CH48）。承認・「出さない」の印・欄の抜き取り・読んだ記録の台帳は、`satellite_read.rs` の 1 つの関数が当てる（ST45・CH38）
- 本体は AI の問い合わせの API を持たない（正典 `satellite-platform`。CH48）。AI の衛星の形・動く場所・資格情報の渡し方は、この Story が決める（深掘り Q1〜Q4）
- Claude Desktop は、手元の PC のプログラムを MCP のサーバとして起動できる（premises P1）。クラウド経由のコネクタは Anthropic のクラウドから届く必要があり、本体を公開されたインターネットに出さない制約と合わない（P2）
- Windows の資格情報マネージャを読み書きする `unsafe` の境界は `crates/winsvc/src/credential.rs` に 1 つだけある（ST31 design D4。`tools/check-unsafe-scope.sh`）
- 1 年分の位置は約 52 万件で、読んだ記録は 1 件ごとに消せない台帳に 1 行残る（P7）。本体には導いた結果（滞在の場所・場所ごとの期間）と、携帯のアプリの利用の 1 日ごとのまとめ（`c01-app-usage-rollup`）がある

## Goals / Non-Goals

**Goals:**
- 本人の PC の AI のアプリ（推奨では Claude Desktop）から、AI の衛星を通して、承認された種類で印の無い記録だけを AI に渡す
- ローカル AI の資格情報を外部の AI のアプリで読む取り違えを、指定の無い既定の使い方で起こさない
- 固定した 10 問を同じ文で投げられ、(a) を本体で判定でき、(b) の採点を手元に残せる

**Non-Goals:**
- 携帯の AI のアプリから使う（P2。本体を公開されたインターネットに出さない）
- 本体に AI の問い合わせの API・語で探すエンドポイントを足す（正典 `satellite-platform`）
- 衛星向けの API と契約の版を変える。最初の承認を変える（深掘り Q3）
- AI の衛星を公開の配布物・インストーラに入れる（D2（仮））
- 6 か月ごとに採点を促す仕組み（範囲を広げる。受け皿の候補）。(a) の結果を画面に出す（D11（仮）の反転条件）

## Decisions

### D1. AI の衛星は、AI のアプリが起動する標準入力・標準出力の MCP のサーバ

- 決めたこと: AI の衛星 `ashiato-ai` は、AI のアプリの設定ファイルに `command: ashiato-ai`・`args: ["serve", "--server", "<本体の接続先>"]`（ローカル AI は `"--as", "local"` を足す）と書いて起動させる。やり取りは標準入力・標準出力の JSON-RPC（MCP の stdio）で、ネットワークで待ち受けない
- 出所: 深掘り Q1（推奨: A. PC で動く MCP のプログラム）・premises P1・P2
- 選ばなかった側: HTTP で待ち受ける MCP のサーバ（ほかの機械から資格情報を持つプロセスに届きうる。Claude Desktop の手元の起動で足りる）。AI に本体の API を直に呼ばせる（Q1 の B。資格情報が AI の会話に入る）
- Q1 の答えが B なら、この D1〜D10 は作らず、AI への説明書と D11 だけになる

### D2（仮）. 別の crate にし、本体にリンクせず、配布物とインストーラに入れない

- 決めたこと: `crates/ai-satellite`（パッケージ `ashiato-ai-satellite`・バイナリ `ashiato-ai`・許諾は workspace と同じ）。本体のサーバの crate に依存しない。`tools/release` とインストーラは触らない。本人の PC には、確認バッチの準備で Windows 向けに組んだ実行ファイルを渡す
- 出所: defaults.md C8（仮）・FR-77・正典 `satellite-platform`「本体は衛星のコードを読み込まず…」・review/deep.md R12
- 失わない理由: 配布物に入れないので、配布物の許諾の一覧・配布のツールは変わらない。依存の脆弱性の検査は workspace 全体に当たるので、そのまま効く。後から配布物に入れても、AI の衛星の振る舞いは変わらない
- 反転条件: ほかの人に配るとき、または本人が手で置く手間が重いと確認バッチで分かったら、配布物とインストーラに入れる change にする

### D3（仮）. 資格情報は Windows の資格情報マネージャに、外部 AI 用とローカル AI 用の 2 つの名前で置く

- 決めたこと: 名前は `ashiato-ai/external` と `ashiato-ai/local`。読み書きは `crates/winsvc/src/credential.rs` の境界を、名前を引数に取る関数（`write_generic(target, value)`・`read_generic(target)`）に広げて使う（拠点外の鍵の関数はそれを呼ぶ形にし、振る舞いを変えない）。`unsafe` を許すファイルを増やさない。
  `ashiato-ai credential set [--as local]` は標準入力から 1 行を読み、前後の空白を除いて入れる（端末なら入力を画面に出さない）。
  Windows でない機械では、`<設定のフォルダ>/ashiato-ai/external.credential`・`local.credential`（`$XDG_CONFIG_HOME` か `~/.config`。試験は `--config-dir` で差し替える）を `0600` で置き、それより広い権限なら読まない
- 出所: defaults.md C7（仮）・扉 #15・review/deep.md R1
- 失わない理由: 設定ファイルに書く形は平文で残り、後から消しても写しが残りうる。資格情報マネージャに置く側は、置き場を後で変えても資格情報を入れ直すだけで済む
- 反転条件: 本人の AI のアプリや OS で、AI のアプリが起動した AI の衛星から資格情報マネージャが読めないと分かったら（premises P8 は未確認）、利用者だけが読めるファイルに置く

### D4（仮）. MCP の部品を足さず、JSON-RPC を自前で書く。HTTP は PC の収集器と同じ部品

- 決めたこと: MCP は、AI の衛星が使う範囲（`initialize`・`notifications/initialized`・`ping`・`tools/list`・`tools/call`・`prompts/list`・`prompts/get`）だけを、改行区切りの JSON-RPC 2.0 として `serde_json` で書く。プロトコルの版は `initialize` で相手の版を受け、AI の衛星が知る版（`2025-06-18` と `2025-03-26`）のうち相手と同じものを返す（知らない版なら `2025-06-18`）。
  HTTP は `ureq` 3（rustls・OS の根の検証。`crates/collector-windows` と同じ機能の組）で、TLS の係は collector-windows の `tls::agent_builder` と同じ作り方にする
- 出所: 自律（依存を増やさない。`docs/brief.md` の構成の方針）・AGENTS.md「依存の脆弱性」
- 失わない理由: ツールの形は AI の衛星の中のもので、MCP の SDK に後で差し替えても、AI のアプリから見た振る舞いは変わらない
- 反転条件: MCP の取り決めの更新に自前の実装が追いつかず、Claude Desktop とつながらなくなったら、公式の Rust の SDK に差し替える

### D5. 起動時に `GET /satellite/v1/me` で役と資格情報の一致を確かめる

- 決めたこと: `serve` は、接続先の検査（D15）→ 資格情報を読む → `GET /satellite/v1/me` の順に進め、`satellite.id` が役（既定は外部 AI = `ashiato.ai-external`、`--as local` でローカル AI = `ashiato.ai-local`）と一致したときだけ MCP のやり取りを始める。合わなければ、`me` の `satellite.name` を使った理由を標準エラーに出して終了コード 2 で止まる。401 と届かないときも同じく止まる（記録を読まない）。
  確かめた役と衛星の名前はプロセスの中に持ち、ツールの応答の全部に `as: "external" | "local"` を入れる。ツールの途中で 401 が返ったら（資格情報が取り消された）、そのツールはエラーを返し、以後のツールも同じエラーを返す
- 出所: 深掘り Q4（推奨: B）・PERM-14・C2
- 選ばなかった側: 本人の設定に任せる（Q4 の A）。AI のアプリが名乗る名前で断る（review/deep.md R1 の案。名前は AI のアプリが自分で名乗るだけで、確かめにならない）

### D6（仮）. ツールは 2 層。量の多い種類の生の記録は期間に上限を置く

- 決めたこと: 写すツールは `whoami`・`read_records`・`stay_places`・`place_periods`。まとめるツールは `place_time`・`phone_app_time`・`pc_app_time`・`site_visits`・`day`。上限は次の表（spec「衛星向けの API を写すツールで…」「まとめて渡すツールで…」）:

  | ツール | 期間の上限 | 材料 |
  |---|---|---|
  | `read_records`（`location`・`window`・`browser-history`・`app-usage`・`search-watch`） | 7 日 | その種類の記録 |
  | `read_records`（ほかの種類）・`stay_places`・`place_time` | 366 日 | 記録・導いた結果。`place_time` は `stay`（`s01-stay` だけを数える）と `stay-places` |
  | `pc_app_time`・`site_visits`・`phone_app_time` | 31 日 | `window`・`browser-history`・`app-usage`（`phone_app_time` は `c01-app-usage-rollup` だけを数え、`c01-app-usage` は読んでも数えない） |
  | `day` | 1 日（滞在は 7 日前から。D8（仮）） | `stay`・`stay-places`・`app-usage`・`window`・`browser-history`・`subjective` と、ほかの承認された種類の件数（`location` は読まない） |

  `whoami` は `me` を写すだけで、承認の一覧は返さない（衛星向けの API に承認を読むエンドポイントは無い。承認は読むツールが `not_approved` を受けたときに分かる）。
  `pc_app_time` の時間は、前景のウィンドウの記録（`payload.kind` が `foreground`）の出来事の時刻から、次の `foreground`・`idle`・`powered-off`・`excluded` の記録の出来事の時刻までで、`clock-skew`（1 時間ごとに届く時計のずれの記録）では切らない。1 区間は 60 分で切り、期間の最後の記録の後は数えない。衛星向けの API の記録は `device_id` を持たない（正典 `satellite-platform`「衛星に渡す記録は、版 1 の記録の形だけを持つ」）ので、PC が 2 台以上でも 1 本の並びとして数え、応答にそう書く。アプリの名前は前景の記録のアプリの欄を使う（下流は欄の名前を `crates/collector-windows/src/contract.rs` の送る形から読む）。
  `site_visits` は閲覧履歴の記録の URL のホスト名で数え（`www.` は外さない）、URL と出来事の時刻が同じ行は 1 回に数える（衛星向けの API は画面がまとめる重複の行をまとめずに返す）。
  `place_time` と `day` が数える滞在は `s01-stay`（本体が位置から作った滞在）だけで、書庫から取り込んだタイムラインの訪問（`c03-timeline-visit`・`c03-legacy-visit`）は数えない（場所が当たるのは `s01-stay` だけで、同じ時間を二重に数えうる）。
  `phone_app_time` を 31 日にしたのは、衛星向けの API が論理ソースで絞れず、1 日ごとのまとめを読むと同じ種類の 1 回ごとの利用の記録（1 イベント 1 件）も全部読んで台帳に積むため（review/spec.md R2）
- 出所: defaults.md C5（仮）・review/deep.md R8・R13・review/spec.md R2・R4・R5・premises P7
- 失わない理由: ツールは AI の衛星の中だけで、作り直しても本体も記録も変わらない。上限を置く側は、台帳に消せない行が積み上がるのを避ける側（積み上がった行は戻せない）
- 反転条件: 確認バッチで 10 問を投げて、まとめ方や上限のせいで答えられない問いがあれば、ツールを足す・上限を変える。携帯のアプリの 1 年分が要るなら、衛星向けの API に論理ソースで絞るパラメータを足す change にする（版 1 の中の追加）。PC を分けて数える必要が出たら、記録に端末を見分ける欄を足すかを承認と一緒に別の change で決める

### D7（仮）. 1 回の応答は 200 件まで。続きはプロセスの中に持つ

- 決めたこと: ツールは本体から 1,000 件のページで読み、AI へは 200 件ずつ返す。残りはプロセスの中に持ち、続きのトークン（`next_page`。中身の無い不透明な文字列）で返す。本体の 1 ページを返しきったら、本体の `next_cursor` で次の 1,000 件を読む。続きのトークンはプロセスが終わるまで使え、新しい続きのトークンを 16 個より多く持つときは古いものから捨てる（捨てたトークンは「続きのトークンが古い」のエラー）。
  導いた結果のエンドポイント（`stay-places`・`place-periods`）は、呼ぶたびに全期間の滞在と場所の記録を材料として台帳に `used` の行で残す（正典 `satellite-platform`「衛星は滞在ごとに、どの登録した場所に当たるかを読める」）。そこで、同じ引数の `stay-places`・`place-periods` の結果をプロセスの中で 10 分だけ使い回す（ファイルには書かない）。`day` を日付を変えて何度も呼ぶ場合は使い回せないので、その分の行は積み上がる（Risks）
- 出所: defaults.md C5（仮）・review/deep.md R13（AI に渡す量は本人の AI の利用枠を使う）・review/spec.md R11
- 失わない理由: 続きを読み直さないので、台帳の行が読んだ分だけで済む。上限は AI の衛星の中の値で、変えても何も失わない
- 反転条件: 200 件では AI が答えるのに足りない問いがあると確認バッチで分かったら、上限を上げる

### D8（仮）. 期間に重なる滞在は、読み始めを 7 日前に広げて読む

- 決めたこと: `place_time` と `day` は、`stay` と `stay-places` を `from - 7 日` から読み、期間に重なる部分（重なりの分）だけを数える。7 日以上前から続く滞在は数え落ちるので、応答に「期間の始まりより 7 日以上前から続く滞在は数えていない」と書く
- 出所: defaults.md C4（広げて読むこと。申し送り CH48 C4 の読み替え）。広げる幅は AI の推論（review/spec.md R3）。本体の滞在の長さには上限が無い（正典 `derived-records`「長い滞在は区切られない」）。本番の最長の滞在の長さは数えていない（premises P10）
- 失わない理由: 読む記録が増えるだけで、何も捨てない・何も消さない。数え落としうることは応答に書くので、AI が黙って誤った合計を言わない。幅は AI の衛星の中の値で、変えても何も失わない
- 選ばなかった側: 衛星向けの API に重なりで読むエンドポイントを足す（本体を変える。この Story では足さない）。広げる幅を 1 日にする（24 時間を越える滞在が黙って抜ける）
- 反転条件: 本番の DB で 7 日を越える滞在が見つかったら（tasks 12.3）、幅を広げるか、重なりで読むエンドポイントを足す change にする

### D9（仮）. ツールの呼び出しを手元の追記のみのログに残し、中身は残さない

- 決めたこと: 置き場は Windows では `%LOCALAPPDATA%\ashiato-ai\calls.jsonl`、ほかでは `$XDG_STATE_HOME/ashiato-ai/calls.jsonl`（無ければ `~/.local/state/ashiato-ai/`。試験は `--state-dir` で差し替える）。追記のモードで開き、1 行 1 呼び出しを書いて flush してから AI に返す。書けなければツールのエラー（記録を返さない）。
  1 行の欄: `at`（RFC 3339）・`as`・`tool`・`args`（`record_rating` は `question` と `score` だけ）・`requests`（`endpoint`・`kind`・`from`・`to` の配列）・`returned`（AI に返した件数か行数）・`result`（`ok` かエラーの種別）
- 出所: defaults.md C13（仮）・review/deep.md R5・PERM-13・扉 #27
- 失わない理由: 残さなかった呼び出しは後から作れない。残す側は中身を持たないので、私的データの写しを増やさない
- 反転条件: 渡した中身そのものを確かめる必要が出たら、写しを残すかを本人に問う

### D10（仮）. 10 問は MCP のプロンプトで、採点は手元のファイル

- 決めたこと: プロンプト `QS-1`〜`QS-10` の文は、要件の表の質問の文を AI の衛星のソースに定数で持つ。試験は `docs/requirements.md` の表を読んで一字一句を比べる（表を変えたら試験が落ちる）。採点は `ratings.jsonl`（`calls.jsonl` と同じフォルダ）に `at`・`as`・`satellite`・`question`・`answer`・`score` の 1 行
- 出所: defaults.md C9（自律）・C14（仮）・NFR-14・review/deep.md R6
- 失わない理由: 答えは記録の中身を含みうるので外へ出さない。残さないと 6 か月ごとの比べができない
- 反転条件: Claude Desktop がプロンプトを選べる形で出さないと分かったら（premises P9 は未確認）、10 問を返すツールを足す。本人が本体の画面で採点を見たいと言ったら、本体に置く change にする

### D11（仮）. NFR-14 の (a) は本体の内部の API `GET /question-set` が判定する

- 決めたこと: `crates/server/src/question_set.rs` に、10 問と要る種類の表（spec の表）を定数で持ち、種類ごとに「その種類に今属する論理ソースの、消していない記録で、出来事の時刻が `now() - 365 日` 以上のもの」が 1 件以上あるかを `EXISTS` で引く（件数は数えない）。
  承認は承認の行（取り消していない読む承認）を見る。認可は画面のログインの印だけ（ほかの内部の読み出しと同じ層の扱い。衛星の資格情報は 403）。読み出しの記録（誰がいつ読んだか）はほかの内部の読み出しと同じく残る。
  `tools/question-set.sh` は `tools/web-login.sh` を使い、パスワードは端末なら入力を出さずに読み、パイプなら標準入力の 1 行を読む。出力は 1 行 1 問（`QS-1  揃っている  承認なし: 外部 AI=subjective`）
- 出所: defaults.md C10（仮）・review/deep.md R2・R7・ブリーフの成功の基準
- 失わない理由: 判定は記録から毎回計算し直すので、何も残さず・何も消さない。線（直近 365 日に 1 件以上）を変えても、計算し直せば戻る
- 反転条件: 本人が画面で見たいと言ったら、画面に足す change にする。線が粗すぎると分かったら（1 年に数件しか無い種類を揃っているとみなす）、日数で数える。QS-8 の「全収集ソース」の写し方が本人の読みと違えば、表を直す

### D12. AI の衛星は宣言を送らない

- 決めたこと: AI の衛星は `PUT /satellite/v1/declaration` を呼ばない。本体の 409 `builtin_satellite` の扱い（ST38 D8（仮））はそのまま
- 出所: defaults.md C3（自律）・正典 `data-sensitivity`「外部 AI とローカル AI は、最初の承認を 1 回だけ持つ」

### D13（仮）. ツールの名前・引数・返す形に版の約束をしない

- 決めたこと: ツールの形は AI の衛星の中のもので、公開の契約にせず、版を付けない（`tools/list` の説明が毎回の正本）
- 出所: defaults.md C6（仮）・申し送り C3 の読み替え・正典 `satellite-platform` の注記（MCP のツールは衛星向けの契約に入らない）
- 失わない理由: ツールを使うのは本人の AI だけで、AI は会話のたびにツールの説明を読み直す。形を変えても壊れる相手がいない
- 反転条件: ほかの人が AI の衛星を使う（配る）ことになったら版を付ける

### D14. capability `ai-access` を作り、正典の注記を直す

- 決めたこと: AI の衛星の約束と (a) の判定の内部の API は `ai-access`（新規）。本体に MCP がある前提の注記 3 か所は MODIFIED で直し、SHALL と Scenario は変えない。`satellite-platform` の AI の要求には、AI の資格情報で `GET /satellite/v1/me` と導いた結果の 2 つのエンドポイントを読む Scenario を足す
- 出所: defaults.md C11・C12（自律）・申し送り CH48 C2・C4・premises P6・review/deep.md R9

### D15. 接続先が loopback 以外で `http:` なら起動しない

- 決めたこと: PC の収集器の `ensure_no_cleartext_off_loopback`（`crates/collector-windows/src/config.rs`）と同じ規則（`127.0.0.1`・`::1`・`localhost` の `http:` と、`https:` を受ける）。AI の衛星の中に同じ規則の関数を置き、collector-windows の試験と同じ組の例で試す（crate をまたいで共有しない。collector-windows の依存を AI の衛星に持ち込まない）
- 出所: defaults.md C15（自律）・正典 `data-sensitivity`「収集側は loopback 以外へ平文で送らない」・review/deep.md R11

### 聞かない既定との対応

| 既定 | design |
|---|---|
| C1 | D1・D14（AI の資格情報での試験は satellite-platform の Scenario） |
| C2 | D5（ローカル AI の条件は Q4） |
| C3 | D12 |
| C4 | D8（仮） |
| C5（仮） | D6（仮）・D7（仮） |
| C6（仮） | D13（仮） |
| C7（仮） | D3（仮） |
| C8（仮） | D2（仮） |
| C9 | D10（仮） |
| C10（仮） | D11（仮） |
| C11・C12 | D14 |
| C13（仮） | D9（仮） |
| C14（仮） | D10（仮） |
| C15 | D15 |

申し送り（`docs/handoff/ST27.md`）の受け先: C3 → D13（仮） / ST29 R8 → D3（仮）・D5（AI の衛星が自分で `Authorization: Bearer` を付ける。MCP クライアントの Bearer の対応は問いにならない） / 2026-12-02 C6 → CH48 で決着（語で探すツールは作らない） / ST38（最初の承認・健康の許可の状態・宣言） → 深掘り Q3・D12 / 2026-12-04 C4 → D8・正典の衛星向けの API / CH48 の正典の注記 → D14。

## Risks / Trade-offs

- [Claude Desktop が起動した AI の衛星から資格情報マネージャを読めない（P8 は未確認）] → 確認バッチの準備で本人の PC で確かめる（tasks の人間の確認待ち）。読めなければ D3（仮）の反転条件
- [Claude Desktop がプロンプトを出さない（P9 は未確認）] → 同じく確かめ、出なければ D10（仮）の反転条件
- [本人が `--as local` とローカル AI の資格情報を外部の AI のアプリに両方設定する] → 止められない（AI の衛星からモデルの場所は見えない）。D5 は既定の使い方での取り違えだけを止める
- [外部 AI に渡った記録は戻らない] → 最初の承認は本人の決定（PERM-3・深掘り Q3）。取り消しは設定画面の衛星の欄でいつでもできる（渡った分は戻らない）
- [長い期間の問いで、まとめるツールの材料が台帳に積み上がる] → D6（仮）の上限で 1 問あたりの行を抑える（1 年の滞在は数千件）。ただし導いた結果のエンドポイントは呼ぶたびに全期間の滞在と場所の記録を `used` で残す。滞在が 1 日 5 件なら 2 年で約 3,650 件で、`stay-places` を使う `place_time`・`day`・`stay_places` を 1 回呼ぶごとに約 3,700 行が増える（10 問を 1 回ずつ投げて 1 問あたり 3 回呼ぶと、約 11 万行）。D7（仮）の使い回しは同じ引数の繰り返しだけを抑える。実際の量は確認バッチの採点の後に、本体の台帳の行の増え方で見る（tasks 12.2）
- [7 日以上前から続く滞在を数え落とす] → D8（仮）。応答に書くので黙っては落ちない。本番の最長の滞在を確かめる（tasks 12.3）
- [自前の MCP の実装が Claude Desktop の更新で合わなくなる] → D4（仮）の反転条件。縦串のスクリプトが、MCP の初めのやり取りとツールの一覧を試す

## Migration Plan

移行は無い。本体は `GET /question-set` を足すだけで、取り消すときはエンドポイントを外す。AI の衛星は本人の PC に置くだけで、外すときは AI のアプリの設定から消し、資格情報を設定画面で取り消す（資格情報マネージャの項目は `ashiato-ai credential clear [--as local]` で消す）。
