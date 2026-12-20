# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: same（振る舞いが変わらない）
- 申告の根拠: web の開発・組み立て用の依存（vite・@typescript-eslint の下の minimatch）を勧告の直った版へ互換の範囲で上げ、上げられない勧告は例外の表に理由と期限を書くだけで、利用者から見た振る舞いも API・送信・移行の契約も変えない。vite 7.3.8 は 7 系のパッチで既に npm にあり、作り方の不確実性は無い。依存に触れるのでセキュリティの席は残る
- 触れる予定のパス: web/package.json / web/package-lock.json / osv-scanner.toml / docs/changes/CH47.md / openspec/changes/ch47-vulns-nightly-vite-minimatch/**
