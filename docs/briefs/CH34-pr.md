# CH34 —— PC の収集アプリの送信を、サーバの本文の上限に収まる束で送る

change: `openspec/changes/ch34-collector-send-byte-limit/`

2026-12-01 から本番の PC の収集アプリの送信が 413 で止まり、7,013 行（14.5 MB）が PC に溜まっている。件数（200 件）だけで束を切り、本文のバイト数で切っていないのが原因。
束をバイトでも切り（サーバの上限 2 MiB の半分）、413 を受けても後ろを流すようにする。携帯の収集アプリにも同じ規則を入れる。

## 深掘りで本人が決めること（A）

- **Q1（答え待ち・推奨で書いた）**: 携帯で 1 件でもサーバに断られる記録は、未送信に残し、今の保持の上限（90 日）で捨てる（design D10）。答えが違えば D10 が挙げる場所だけを直す

## 仮決め（B。design の（仮）。台帳 `provisional.jsonl`）

- D2（仮）. 束の上限はサーバの上限の半分（1 MiB）。実際に送る本文の UTF-8 のバイト数で測る
- D3（仮）. 上限の値は共有の材料 `docs/contracts/ingest-limits.json` と 3 つの試験で固定し、サーバは `/ingest` に上限を明示する（値は変えない）
- D4（仮）. 「消えた」記録は件数で区切り、1 行 256 KiB 以下にする。版をまたいだやり直しで未送信にある記録の訪問を積まない（送り終えた後の隙は正典を MODIFIED で例外に）
- D5（仮）. 413 は次の契機で件数とバイトを半分にした束を送る（同じ契機で送り直さない。見回りを止めない）。覚える束の上限の下限は 64 KiB
- D6（仮）. PC で 1 件でも送れない行は、未送信に残して送らない印（メモリだけ）を付け、後ろを流す
- D7（仮）. PC の知らせ: ログは契機ごと、通知はまだ知らせていない行に印が付いたときだけ 1 回。契約の版の通知の日数に数えない
- D9（仮）. 携帯にも同じ規則。件数は常駐の通知の文言とログに出す

聞かない既定: D1（範囲は CH 案 1 だけ）・D8（ログに私的な内容を出さない）・D11（今の詰まりは正式版を入れれば流れる）。

## capability

前倒しなし。触る capability は `desktop-collection`（ADDED 4・MODIFIED 3）・`device-collection`（ADDED 4・MODIFIED 1）・`record-envelope`（ADDED 1）。

## tasks

9 Task（PC 1〜6 → 携帯 7・8 → 文書 9）と、確認バッチの 1 項目（本番の PC に正式版を入れて溜まった記録が流れる。`物理: realdata`）。新しく担保する Scenario は 49 本。

## レビュー

- deep-review（`review/deep.md`）: 8 件 —— escalated 2（Q1）・fixed 6（仮 4・premises / defaults 2）
- spec-review（`review/spec.md`）: 16 件、すべて technical —— fixed 16（仮の決定 D3・D4・D5・D9・D10 の直し 6、specs の直し 7（正典の MODIFIED 4 つを含む）、tasks・review/deep.md・design の文の直し 3）

🤖 Generated with [Claude Code](https://claude.com/claude-code)
