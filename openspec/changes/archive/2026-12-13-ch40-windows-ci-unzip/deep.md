# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: same（振る舞いが変わらない）
- 申告の根拠: Windows の CI の job（ci.yml の package-windows・install-windows、number.yml の build-windows、nightly.yml の package-windows）に unzip を PATH へ置く step を足すだけで、tools/release の台本・製品のコード・配布物の中身は変えない。実行環境の更新で消えた道具を戻す CI の直しで、製品の振る舞いは変わらない
- 触れる予定のパス: .github/workflows/ci.yml / .github/workflows/number.yml / .github/workflows/nightly.yml / .github/actions/**
