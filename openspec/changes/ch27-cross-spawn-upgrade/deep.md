# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: same（振る舞いが変わらない）
- 申告の根拠: web/package-lock.json の開発用の間接依存 cross-spawn（eslint が ^7.0.6 で使う）を 7.0.6 から 7.1 系へ上げるだけ。7.1 系の依存（path-key・shebang-command・which）の指定は 7.0.6 と同じなので、ほかの項目は動かない見込み。配る画面には入らず、web/package.json・eslint の版・例外の表（osv-scanner.toml）・製品のコード・API・移行に触れないので、製品の振る舞いは変わらない。何を・どこまで・完了の判定は依頼で決まっている
- 触れる予定のパス: web/package-lock.json / docs/changes/CH27.md
