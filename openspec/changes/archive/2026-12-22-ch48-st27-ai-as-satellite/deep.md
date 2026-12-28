# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: same（振る舞いが変わらない）
- 申告の根拠: 文書と正典だけを直す change で、コード・API や送信の契約・移行・依存・道具には触れない。まだ作っていない ST27 の要求を、本人が決めた形（AI は衛星として、ほかの衛星と同じ口・承認・読み出しの台帳で読む。本体に MCP の口を足さない。語の検索は入れない）に書き直し、ST27 の requires から ST26 を外し、旧要件 FR-59・FR-60 に置き換えの印を付けるだけ。今の製品の振る舞い（衛星の承認と「出さない」の印・読み出しの台帳・衛星向けの契約 v1）は変わらない。何を作るかの中身は依頼の本人の決定で決まっており、AI のつなぎ方など利用者から見える形は ST27 の GO で本人に聞く。記録の消失・秘密・認可・待ち受けに触れず、文書なので取り消せる
- 触れる予定のパス: openspec/changes/ch48-st27-ai-as-satellite/** / openspec/specs/satellite-platform/spec.md / openspec/specs/ai-access/spec.md / docs/changes/CH48.md / docs/stories/ST27.md / docs/stories/INDEX.md / docs/requirements.md / docs/handoff/ST27.md
