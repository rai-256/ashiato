# ST27 —— AI（外部 AI・ローカル AI）が、本体の外の AI の衛星を通して記録を読んで問いに答える（上流）

change: `openspec/changes/st27-ai-satellite/`

## 深掘りで本人が決めたこと（事前の問い。第 1 回）

推奨の答えで先に書き、本人の答え（2026-12-22）を受けて、推奨と違った Q4 だけを仕様に写し直した。

| # | 問い | 本人の答え |
|---|---|---|
| Q1 | AI の衛星の形と動く場所 | A. PC で動く MCP のプログラム（`ashiato-ai`）を作る |
| Q2 | 使っている AI のアプリ | Claude Desktop（本体と同じ自宅 PC） |
| Q3 | 外部 AI に渡る記録 | 最初の承認のまま渡す（8 種類） |
| Q4 | ローカル AI の資格情報の取り違え | A. 本人の設定に任せる（推奨は B。明示の切り替え `--as local` は作らない） |

## 仮決め（事後。design の（仮）。人間は GO 資料で見て合意する）

- D2（仮）. 別の crate にし、本体にリンクせず、配布物とインストーラに入れない
- D3（仮）. 資格情報は Windows の資格情報マネージャに、本人が付けた名前（既定 `default`）ごとに置く（Q4 の A に合わせて直した）
- D4（仮）. MCP の部品を足さず、JSON-RPC を自前で書く。HTTP は PC の収集器と同じ部品
- D6（仮）. ツールは 2 層。量の多い種類の生の記録は期間に上限を置く（7 日・31 日・366 日）
- D7（仮）. 1 回の応答は 200 件まで。続きはプロセスの中に持ち、導いた結果は 10 分だけ使い回す
- D8（仮）. 期間に重なる滞在は、読み始めを 7 日前に広げて読む
- D9（仮）. ツールの呼び出しを手元の追記のみのログに残し、中身は残さない
- D10（仮）. 10 問は MCP のプロンプトで、採点は手元のファイル
- D11（仮）. NFR-14 の (a) は本体の内部の API `GET /question-set` が判定する
- D13（仮）. ツールの名前・引数・返す形に版の約束をしない

## 自律で決めたこと（出所つき）

- D1. 標準入力・標準出力の MCP のサーバ（深掘り Q1 の推奨・premises P1・P2）
- D5. 起動時に `GET /satellite/v1/me` で、資格情報がどちらの AI のものかを読む（深掘り Q4 の本人の答え A・PERM-14）
- D12. AI の衛星は宣言を送らない（defaults C3・ST38 D8（仮））
- D14. capability `ai-access` を作り、本体に MCP がある前提の正典の注記 3 か所を直す（defaults C11・C12・申し送り CH48）
- D15. 接続先が loopback 以外で `http:` なら起動しない（defaults C15・正典 `data-sensitivity`）

## capability

- 新規 `ai-access`（INDEX の割当どおり ST27。前倒しは無い）
- MODIFIED `satellite-platform`（注記 1 か所・AI の資格情報で `me` と導いた結果を読む Scenario を 3 本）・`data-sensitivity`（注記 2 か所。SHALL と Scenario は変えない）

## tasks

- 11 Task（実装）＋ 人間の確認待ち 3 項目（12.1 device・12.2 realdata・12.3 realdata）
- 新しく印を置く Scenario は 62 本（`ai-access` 59・`satellite-platform` 3）

## レビュー

- `review/spec.md`: 指摘 15 件（すべて technical）。処置は fixed 15（うち仮 2: D7・D8）
- `review/answers.md`: Q4 の答え（A）の写しの確かめ
- `review/deep.md`（questions の段）: 指摘 14 件。spec の段で処置の指す先を design の D<n> に直した（escalated 3: Q3 ×2・Q4、仮 6、fixed 5）

🤖 Generated with [Claude Code](https://claude.com/claude-code)
