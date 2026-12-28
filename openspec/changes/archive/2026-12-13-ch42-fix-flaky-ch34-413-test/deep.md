# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: same（振る舞いが変わらない）
- 申告の根拠: server の試験だけを直す。ch34 の 413 の試験（と、同じく回の database の全体の行数を前後で数える試験があればそれ）を testdb::isolated() の写しで数えるようにするだけで、製品のコード・API・移行・依存には触れず、製品の振る舞いは変わらない。testdb.rs は isolated() に手を入れる必要が出たときのために含める
- 触れる予定のパス: crates/server/src/*_tests.rs / crates/server/src/testdb.rs
