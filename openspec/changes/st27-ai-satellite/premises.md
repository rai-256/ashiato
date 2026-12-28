# ST27 の前提（外の形式と振る舞い）

問いを立てる前に確かめた前提。確かさは 1 言っただけ / 2 出所を示した / 3 1 歩ずつ辿った / 4 走らせた / 5 実物で再現した。

| # | 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|---|
| P1 | Claude Desktop は、手元の PC で動くプログラムを MCP のサーバとして起動できる（設定ファイル `claude_desktop_config.json` の `mcpServers` に `command` と `args` を書く。Windows は `%APPDATA%\Claude\claude_desktop_config.json`） | Q1（AI の衛星を PC で動く MCP のプログラムにする形） | 公式文書を読んだ | 有り。「MCP servers are programs that run on your computer」。設定を変えたら Claude Desktop を終了して起動し直す | 公式文書 https://modelcontextprotocol.io/quickstart/user | 2 |
| P2 | Claude のクラウド経由のコネクタ（リモートの MCP）は、Anthropic のクラウドから MCP のサーバへつなぐ。携帯のアプリも同じで、サーバは公開されたインターネットから届く必要がある | Q1（携帯から使える形を案にしない理由）・制約「外からは私設網の内側でのみ届く」 | 公式文書を読んだ | 有り。「Claude connects to your remote MCP server from Anthropic's cloud infrastructure, rather than from your local device」「This is true across every Claude client, including … the mobile apps」「must be reachable over the public internet」 | 公式文書 https://support.claude.com/en/articles/11175166-getting-started-with-custom-connectors-using-remote-mcp | 2 |
| P3 | Ollama はモデルを動かす実行環境で、Ollama 自体は MCP のクライアントではない。ローカル AI で MCP を使うには、Ollama のモデルを使える MCP 対応のアプリが別に要る | Q2（ローカル AI に何を使うか）・D の「同じプログラムを両方の AI に使う」 | 公式の README を読んだ | README に MCP の記述は無い。「connect Ollama to your existing agents or applications such as Claude Code, OpenCode, Codex …」 | 公式 https://github.com/ollama/ollama（README のみ。docs.ollama.com は見ていない） | 2 |
| P4 | 外部 AI の最初の承認は 位置・滞在・場所・アプリの利用・ウィンドウ・閲覧履歴・健康・稼働状況 の 8 種類で、主観（気持ち）・写真・検索と視聴の履歴・人物は入らない。ローカル AI は 15 種類で主観・写真を含む | Q3（外部 AI に何が出るか）・GO の説明 | 移行と正典と、CI で通っている試験 | 有り。`migrations/202612031200_satellite_kinds.sql:258-267`・正典 `data-sensitivity`「外部 AI とローカル AI は、最初の承認を 1 回だけ持つ」の Scenario（23 行） | 既存のテスト材料 | 4 |
| P5 | 種類「稼働状況」には、携帯の健康データの許可の記録（`c01-health-permission`）・時計のずれの記録（`c01-clock`）・書庫の置き場の記録（`s01-archive-inbox`）が入る。健康データの許可の記録は、どの項目（睡眠・心拍・歩数・運動・過去分・裏での読み取り）を許したかと、端末の時刻・起動の回数を持つ | Q3（外部 AI に許可の状態が出る） | 登録簿の試験と収集アプリのコードを辿った | 有り。`crates/server/src/st38_registry_tests.rs:73-76`（CI で通る）・`collector-android/app/src/main/kotlin/dev/ashiato/collector/HealthPermissionRecord.kt:33-39,83` | 既存のテスト材料・実物のコード | 4（種類への入り方）/ 3（中身の形） |
| P6 | 外部 AI・ローカル AI の資格情報は、もう衛星向けの API で読め、承認・「出さない」の印・台帳を通る | 本体に読み出しの API を足さないこと（C1） | CH48 の試験 | `GET /satellite/v1/records` は AI の資格情報で確かめてある（4）。`stay-places`・`place-periods`・`me` は正典がどの衛星にも課していて、ほかの衛星の資格情報で試験があるが、AI の資格情報では試していない（2）。AI の資格情報での試験を tasks に置く | `crates/server/src/ch48_ai_satellite_tests.rs`（CI で通る）・正典 `satellite-platform` | 4（records）/ 2（ほかの 3 つ） |
| P7 | 1 年分の生の記録（位置・ウィンドウなど）を、そのまま読んで AI に渡すのは量が大きすぎる | C5（仮）（本体の集計を先に使う・生の記録を読む期間に上限） | 収集アプリのコードから桁を出した | 携帯の位置は 60 秒ごとに 1 件で、年に約 52 万件。読んだ記録は 1 件ごとに消せない台帳に 1 行残る。本番の件数は数えていない | `collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationFix.kt:14`（`FIX_INTERVAL_MS = 60_000`）・正典 `data-sensitivity`「衛星が読んだ記録を…台帳に残す」 | 3 |
| P8 | Claude Desktop が起動した MCP のプログラムから、Windows の資格情報マネージャを、ログインしている利用者として読める | C7（仮） | 確かめていない | 未確認 | 知識 | 1 |
| P9 | Claude Desktop は、MCP のプログラムが持つ「定型の問い」（prompts）を、本人が選べる形で出す | C9 | 確かめていない | 未確認。出なければ、10 問を返す道具を足して同じ文で投げられるようにする | 知識 | 1 |
| P10 | 本体が位置から作る滞在（`s01-stay`）は、本番の記録で 7 日を越えない | D8（仮）（滞在を 7 日前から読む） | 本番の DB で最長の滞在の長さを数える（tasks 12.3） | 未確認。正典 `derived-records`「長い滞在は区切られない」は長さに上限を置かない | `crates/server/src/stay.rs`・正典 `derived-records` | 1 |

P5 の「中身の形」は確かさ 3（コードを辿った）。Q3 が依るのは、稼働状況にどの論理ソースが入るか（確かさ 4）で、中身の形は問いの説明に使うだけ。
P7〜P9 は確かさ 1〜3 で、失われるものがある決定には載せない（載せているのは、作り直せる道具の形と資格情報の置き場の既定 C5・C7・C9 だけ。P8・P9 は確認バッチの準備で実物で確かめる）。
