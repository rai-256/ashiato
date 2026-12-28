# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: same（振る舞いが変わらない）
- 申告の根拠: Cargo.lock の serde_json を同じ 1.x の範囲で勧告の直ったパッチ版へ上げる（cargo update -p serde_json）だけで、Cargo.toml の要求（"1"）・製品のコード・API や送信の契約・移行は変えない。上げられない勧告があれば osv-scanner.toml の例外の表に理由と 90 日以内の期限を足す。JSON の読み書きの結果は同じで、利用者から見た振る舞いは変わらない。記録の消失・秘密・認可・待ち受けに触れず、作り方の不確実性も無い
- 触れる予定のパス: Cargo.lock / osv-scanner.toml / docs/changes/CH41.md / openspec/changes/ch41-serde-json-advisory/**
