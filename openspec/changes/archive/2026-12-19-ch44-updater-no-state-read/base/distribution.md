# distribution の書いた時点の正典（spec_merge.py snapshot。archive の 3-way の base。手で直さない）

### Requirement: サーバの更新係は、DB にも状態の置き場にも触れない別のプログラム・別のサービスとして動く

THE SYSTEM SHALL サーバの版を確かめる役を、サーバ（`ashiato-server`）と別の実行ファイル（`ashiato-updater.exe`）・別のサービス（`ashiato-updater`。開発版は `ashiato-updater-dev`）にし、合言葉を持たないサービス専用のアカウント（`NT SERVICE\ashiato-updater`。開発版は `NT SERVICE\ashiato-updater-dev`）で、開始の種類を「自動」にして動かす。
THE SYSTEM SHALL 更新係の実行ファイルに、DB に繋ぐ部品（一覧は検査の側が持ち、1 つ以上の名前を持つ）を持たせない。
THE SYSTEM SHALL サーバを組み立てる部品に更新係の実行ファイルの crate を含めない（サーバが外へ送る部品を持たない守り（`tools/check-offsite.sh`）を変えない）。
THE SYSTEM SHALL 更新係の置き場（`C:\ProgramData\ashiato-updater`。開発版は `C:\ProgramData\ashiato-updater-dev`）を状態の置き場（`C:\ProgramData\ashiato`）の外に作り、親のフォルダから受け継がず、更新係のアカウントに読み書き、サーバのサービスのアカウントとインストールした本人に読みだけを付け、`Users`・`Authenticated Users`・`Everyone` に何も付けない。切った印のファイル（`settings\check.json`）は管理者と SYSTEM だけが書け、更新係とサーバのアカウントと本人は読みだけにする。
THE SYSTEM SHALL 更新係のアカウントに、状態の置き場の読み書きを付けない。

導出元: FR-112（★ 2026-10-25・★ 2026-11-03）。聞かない既定 C1・C6・C9。premises P11・P12。申し送り ST55 D14（`docs/handoff/ST57.md`）。
更新係は記録を持たないので、問い合わせの部品を持っても記録は外へ出せない。サーバは更新係の置き場のファイルを読むだけで、書けない。

#### Scenario: 更新係は DB に繋ぐ部品を持たない

- **WHEN** 更新係の実行ファイルを組み立てる部品の一覧を、DB に繋ぐ部品の一覧と突き合わせる
- **THEN** 一致する部品は 0 件である

#### Scenario: サーバは更新係の部品に依らない

- **WHEN** サーバを組み立てる部品の一覧を読み、外へ送る部品の検査を走らせる
- **THEN** 一覧に更新係の実行ファイルの crate が無く、外へ送る部品の検査は今までどおり通る

#### Scenario: 更新係はサービス専用のアカウントで自動で起きる

- **WHEN** インストールした後に、サービス `ashiato-updater` の開始の種類と、動いているアカウントを読む
- **THEN** 開始の種類は「自動」で、`NT SERVICE\ashiato-updater` で動き、`LocalSystem` でもインストールした利用者でもない

#### Scenario: 更新係のアカウントは状態の置き場を読めない

- **WHEN** インストールした後に、状態の置き場とその下の全部の権限（ACL）を読む
- **THEN** どこにも `NT SERVICE\ashiato-updater` の項目が無い

#### Scenario: 更新係の置き場は、サーバが読めて書けない

- **WHEN** インストールした後に、更新係の置き場とその下の全部の権限を読む
- **THEN** どれも親から受け継がず、書きを持つのは `NT SERVICE\ashiato-updater`（`settings\check.json` は管理者と SYSTEM だけ）で、`NT SERVICE\ashiato-server` とインストールした本人は読みだけを持ち、`Users`・`Authenticated Users`・`Everyone` の項目が無い
