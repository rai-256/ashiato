# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: bug（仕様がもう言っている）
- 申告の根拠: 正典（device-collection）は「WHEN S-01 が起動する … 既定の置き場が無ければ作る」と、名指しの Scenario（インストールした形では設定が無ければ C:\ProgramData\ashiato\media に置く）を既に持つ。サービスの起動（service.rs の apply_settings_for_service）が既定の置き場を ASHIATO_MEDIA_DIR に入れるため、原本の受け口（media.rs）がそれを設定で指定した置き場として扱い（is_default=false）、作らずに dir_missing の 503 を返している。直すのはコードだけで、本人が指定した置き場を作らない振る舞い（Scenario: 設定した置き場が無ければ作らずに書けない失敗にする）は変えない。書き出し・書庫の写しの既定の置き場も同じ補い方なので、同じ直しで作る。API・送信契約・移行・インストーラには触れない
- 触れる予定のパス: crates/server/src/service.rs / crates/server/src/media.rs / crates/server/src/export.rs / crates/server/src/archive/config.rs / crates/server/src/main.rs / crates/server/src/lib.rs / crates/server/src/*_tests.rs / docs/changes/CH29.md / openspec/changes/ch29-create-default-dirs/**
- 名指しの Scenario: インストールした形では、設定が無ければ状態の置き場の media に置く
