# ashiato

行動履歴（足跡）を記録・可視化するライフログ。携帯と PC の収集アプリ、サーバ、画面から成る。リポジトリの作業フォルダ名やラベルに残る `ashiato2` は同じ物を指す。

## 応答言語

ユーザーへの応答は **常に日本語**。例外はコード・識別子・パス・コマンド・ツールの生出力のみ。

## 進め方の要点

1 つの題は、次のどちらか 1 つで進める。本人が「harness3 で」と言っていない題は harness2。**Cloud でそういう題を頼まれたら、始める前に harness3 で進めてよいか本人に聞く。**

- **harness3**（本人が「harness3 で」と決めた題）: `docs/harness3.md` を読んで従う。Cloud の会話でも手元でも動く。harness2 の決まり（グラフ・change・Story の番号・深掘り）は当てない
- **harness2**（グラフで進める Story と change）: `docs/flow-gates.md` の「harness2 で進める題」に従う。手元の PC にだけある `.harness2` が要るので、**Cloud では始めない・続けない**

Cloud では `.harness2` の中を指すリンク（`scripts` `.claude/skills` `.claude/agents` `.agents/skills`）は切れている。探さず、作らず、`scripts/…` の命令は使わない。製品を動かす命令は `docs/running.md`。

どちらでも守る事:

- 機械が判定できる事は機械に決めさせる。規約に書く・人間に聞くで代替しない
- 検査を外す・緩める・飛ばす前に、本人に聞く
- リポジトリは公開。私的なデータ・網の名前・番地・秘密を、コード・issue・PR に書かない

## 何を読むか

| 知りたい事 | 読む物 |
|---|---|
| 製品の目的と、迷った時の判断 | `docs/brief.md` |
| もう決まっている事（聞き直さない） | `docs/decisions.md` |
| 機能の今の振る舞い（正典） | `openspec/specs/<機能>/spec.md`。大きいので、触る所だけ引く |
| 動かし方・本番の様子の見方 | `docs/running.md` |
| テストの書き方・置き場・CI | `docs/testing.md` |
| 収集アプリとサーバの間の約束 | `docs/collector-contract.md` |
| 配布 | `docs/release.md` |

## 構成

### コード（名前から分からない事だけ。中身はコードを読む）
<!-- harness2:layout -->

| パス | 何が置かれているか | テストの置き場 |
|---|---|---|
| `crates/server` | サーバ（S-01。Rust）。`src/lib.rs` が router。`MIGRATIONS` は `build.rs` が `migrations/ORDER` から、API 契約は `src/bin/openapi.rs` が作る | 同じ `src/` の `*_tests.rs`（`testdb.rs` がテスト用 DB） |
| `crates/installer` `crates/updater` | Windows のインストーラ `ashiato-setup.exe` と、更新係のサービス `ashiato-updater` | `src/` の `#[cfg(test)]`、`crates/updater/tests/` |
| `crates/winsvc` | Windows のサービス・資格情報・フォルダの操作。`unsafe` を書いてよい場所は `tools/check-unsafe-scope.sh` が決める | `src/tree_tests.rs` と、`src/` の `#[cfg(test)]` |
| `crates/update-check` `crates/offsite-key` `crates/build-stamp` | 上の部品が共有する小さい計算（更新の確認・拠点外の写しの鍵・組み立ての印） | `src/` の `#[cfg(test)]`、`tools/check-build-stamp.sh` |
| `crates/collector-windows` | C-02 PC の収集アプリ（Rust）。前景の窓・入力・ブラウザのアドレスバー（`platform.rs` `browsers.rs`）→ `engine.rs` → 送信（`outbox.rs` `sender.rs`）。`runtime.rs` が組み立て | 各モジュールの `#[cfg(test)]`、本物の Windows で走る `tests/runtime_windows.rs` |
| `collector-android` | C-01 携帯の収集アプリ（Kotlin / Android）。`app/src/main/kotlin/dev/ashiato/collector/` | `app/src/test`（JUnit4 + Robolectric）、`app/src/androidTest`（エミュレータ・実機の計測テスト） |
| `migrations` | D-01 PostgreSQL の移行。`YYYYMMDDHHMM_<slug>.sql` と `.down.sql` の対。足したら **`migrations/ORDER`（適用順の正本）の末尾へ 1 行**。`LINEAGE` は旧名の移行の対応（`renamed` / `removed` / `rewritten`）を記録する | `tools/check-migrations.sh`・`tools/check-immutable.sh` |
| `web/src` | 画面（V-01。TypeScript + React + vite） | `web/src/__tests__`（vitest + jsdom。指定と勘定まで） |
| `web/e2e` | 画面の e2e（playwright + 本物の Chromium）。`*.spec.ts` に `// Scenario: <名前>` の印。**画面の Scenario はここが担保する** | 走らせ方は `docs/testing.md` §4.5 |
| `tools` | 動かす・検査する・配る道具 | — |

### 文書とハーネス

| パス | 何か | 書き込み |
|---|---|---|
| `docs/` | 今の文書と、harness2 が作る成果物（`docs/changes/CH<NN>.md` など） | する |
| `docs/adr/` | Story をまたぐ判断の記録 | する |
| `openspec/specs/` | 機能の正典。振る舞いを変えたら同じ PR で直す | する |
| `docs/audit/` `docs/verify/` `openspec/changes/archive/` | 過去の記録（監査・確認バッチ・終わった change）。**普段は読まない。** 決定の根拠をたどる時だけ、名指しされた所を開く。今の決まりは `docs/decisions.md` と `openspec/specs/` | 直さない |
| `docs/requirements.md` | 2026-12-09 に凍結した旧要件。置き換えの印が無い項目だけ有効。**印は項目のすぐ上か下の行にある**ので、本文だけを読んで使わない | 印だけ |
| `.harness2` と、そこへのリンク | harness2（手元の PC だけ） | しない |
| `.githooks/*` | commit と push の前の検査（この repo の実物。harness2 の link が無い作業ツリーでも効く） | する |

## git

`main` / `develop` で commit しない（`.githooks/pre-commit` が止める。clone 後に `git config core.hooksPath .githooks`）。
枝は harness3 の題が `h3/<内容>`、harness2 が `feat/st<NN>-<slug>` / `feat/ch<NN>-<slug>`（グラフが作る）。コミットは `feat:` / `fix:` / `docs:` / `chore:` + 日本語 1 行、本文に「なぜ」。

## agent への指示（プロジェクト固有）

@AGENTS.md
