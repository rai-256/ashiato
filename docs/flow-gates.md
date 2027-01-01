# 関門 —— ashiato2 固有の部分

**関門・レビューの席・指摘の R 形式・処置・`[x]`・検証の証跡・関門の 3 段は harness2 の正典**
`.harness2/docs/flow-gates.md` にある（2026-10-01 にこのファイルから移した）。ここには ashiato2 だけの検査と規則を置く。
テストの書き方は `docs/testing.md`。

## harness2 で進める題

Story と change をグラフで進める時だけの決まり（2027-01-01 に `CLAUDE.md` と `AGENTS.md` から移した）。harness3 の題には当てない。
`.harness2` が要るので手元の PC だけで動く。

- **正式な実行経路は LangGraph のグラフ（`scripts/hx`）だけ。** Story を手動のセッションで進めない。
  操作: `scripts/hx dev` / `start ST<NN>` / `status` / `answer ST<NN> <file>` / `poke` / `retry ST<NN>` / `verify`
- **要件から来ない作業（作り直し・lint・道具・画面の表面・見つかった不具合）も change としてグラフに流す。**
  `scripts/hx change "<題>" --text "<依頼>"`（操作盤の「change を始める」）。`CH<NN>` が付き、Story と同じ流れを通る
- **何を作るかは本人の同意の範囲の中だけ**（2026-12-11）。会話から `hx change` を叩くとき、本人がその内容（何を・利用者から見て・なぜ・どこまで）に
  はっきり同意したときだけ `--consent '本人 <日付>: <同意の言葉>'` を付ける。利用者から見て変わるのに同意が無ければ、機械が GO で聞く。
  AI の思いつきは `hx change` にせず受け皿へ（本人が操作盤で 進める／直す／見送る）。正本は `.harness2/docs/understanding.md` の「何を作るかの同意」
- **`deep`（深掘り）で人間に問うのは、失う側がある問い（A）だけ。** 失わない側が高くつかず・範囲を越えず・要件を変えないなら、
  AI が仮で進む（P）。仮は台帳（`provisional.py`）に載り、別の席（deep-review）が確かめ、確認バッチで人間が見る。
  規則の正本は `.harness2/docs/flow-gates.md`。問い方の規範は `grilling` skill
- **機械が判定できることは機械に決めさせる。** 規約に書く・人間に聞くで代替しない
- 人間が止める場所は 3 つだけ: 深掘りの答え、merge、確認バッチ。人間は draft でない PR だけを merge する
- superpowers の規範より本プロジェクトの取り決めが優先する（採否と理由は `.harness2/CATALOG.md`）。
  要件は `grilling`、計画は OpenSpec、下流は `subagent-driven-development` の prompt をグラフが直接使う。並列はしない

規律の届き方は executor で違う。手で `codex` / `claude` を起動したセッションには届かないので、そのセッションで Story を進めない。

- **Codex**: グラフが `codex exec` を起こすたびに `developer_instructions` で渡す（`.harness2/codex/executor.md`）
- **Claude**: implement / fix は prompt に埋め込まれた `.harness2/skills/story/task.md`、それ以外は呼ばれた skill が持つ

依頼（`docs/changes/CH<NN>.md`）の「本人の決定」「下ごしらえ（調べ済み）」は前提として使い、同じ事を調べ直さない。

依存の例外の表（`tools/check-vulns.sh`）を変えた Task は、ledger に `Ruling:` の行（ID と理由・期限）を置く。グラフの PR の本文は `scripts/pr_body.py` が組むので、そこから写る。

### 企画の材料（AI の企画 `/hanasu 企画` が読む）

- 製品の目的と価値観: `docs/brief.md`
- 本番の様子と利用の記録: `docs/observations/`（配布の後に AI が書く。`docs/release.md` §7.5）
- 本人が残した違和感: ラベル `違和感` の開いた issue
- AI の試用（`/tsukau`）の結果と違和感の候補: `~/.local/state/harness2/tsukau/ashiato2/`（実行ごとのフォルダ）
- 成功の基準と、それをどこで見るか: `docs/brief.md` の「成功の基準」
- 今あるものと予定しているもの: `docs/stories/INDEX.md` の capability 表。企画が触る capability に限り、正典 `openspec/specs/<cap>/spec.md` も読む（全部は読まない）
- 後回しにした約束: `docs/handoff/`（後の Story へ申し送った宿題）

## ashiato2 の検査（harness2 の「検査の一覧」に足すもの）

| スクリプト | 見るもの | 走る場所 |
|---|---|---|
| `tools/verify-prep.sh`（ashiato2） | server の release / web の build / APK（実機があれば adb で入れる）/ `run.sh` / `manifest.md` を `dist/verify-<tag>/` に | `verify_batch` |
| `cargo test -p ashiato-collector-windows --test runtime_windows`（ashiato2、Windows の上で） | 前景・入力・アドレスバーを本物の OS から読ませて記録を数える実行時テスト。テストが自分で窓を作る | CI の `collector-windows-runtime`（windows-latest）、手元の Windows |
| `tools/android-emulator.sh`（ashiato2） | エミュレータを立てて `src/androidTest` の計測テスト（前景サービス・権限の入口・HTTP を本物の framework で）。実機を繋いでも同じ gradle タスク | CI の `android-instrumented`（ubuntu + KVM）、手元 |
| `check-migrations.sh`（ashiato2） | 前進側の破壊的変更・戻し手順の欠落・**名前が作成時刻 `YYYYMMDDHHMM_<slug>.sql` でない**もの | ローカル、CI |
| `tools/check-verify-env-reset.sh`（ashiato2） | 印つきの準備（`tools/verify-env.sh`）で worktree の DB が空から作り直されること、作り直さない木（印なし）・切った接続の報告・作り直せないときの止まり方・塞いでいる network・作り直したときだけの `HARNESS_RESET` の宣言 | CI の `rust`、手元（本体と `--self-test`。`--self-test` は docker の daemon に触らない） |
| `tools/check-test-db-growth.sh`（ashiato2） | 試験が `CREATE DATABASE` を `testdb.rs` の外に書いていない・書き出しの試験が `testdb::pool()` を共有していない（`--lint`）。試験を 2 回続けて走らせ、database が積もらない（引数なし） | ローカル、CI |
| `tools/check-test-db-killed.sh`（ashiato2） | 試験の run を体積の行を入れる途中・確定した後に殺し、次の回の後に殺した回の database が残らず `ashiato` が増えていない（`--self-test` は DB が要らない） | ローカル、CI の `rust` |
| `tools/docker-tidy.sh --self-test`（ashiato2） | 消えた作業ツリーのコンテナとネットワークだけを外し、volume を消さない。`--verify-env-check` は検証の準備への組み込みを見る（どちらも docker の daemon と `postgres:17-alpine` を要する） | ローカル、CI の `rust` |
| `tools/check-private.sh` | 手元の網の名前・私設 IP がリポジトリに入っていない | `.githooks/pre-commit`（`tools/pre-commit.sh`）、CI の `chain` |
| `tools/check-log-private.sh` | ログに私的データを出せる**書き方**（メッセージへの値の埋め込み・許可外のフィールド・Debug 出力・println、携帯の `Telemetry.line` を通さない文字列、画面の console）。例外は `// log-ok: <理由>`（製造準備 A-2。一度出たログは消せない） | `.githooks/pre-commit`（`tools/pre-commit.sh`）、CI の `chain` |
| `tools/check-tmp-hygiene.sh` | 試験の一時フォルダを**手で作る書き方**（Rust の `temp_dir()`・`"/tmp`・`.keep()`・`.into_path()`・`.persist(`、携帯の `createTempDirectory` など・規則の無い `TemporaryFolder(`）。代わりに `tempfile::TempDir` / `@get:Rule` の `TemporaryFolder`。例外は `// tmp-ok: <理由>`（CH03。落ちた試験の一時フォルダが `/tmp` を埋めた） | `.githooks/pre-commit`（`tools/pre-commit.sh`）、CI の `chain` |
| `tools/check-secrets.sh` | 秘密（API キー・token・秘密鍵・認証ヘッダなど、gitleaks の既定の規則の形）がリポジトリに入っていない。誤検知は行末の `gitleaks:allow` か `.gitleaksignore`（fingerprint）。出力は値を伏せる | `.githooks/pre-commit`（`tools/pre-commit.sh`。staged）、CI の `chain`（PR は足した commit、main は履歴全体） |

## ashiato2 の規則

- 実機の OS を触る部分も機械で確かめる: Windows は `windows-latest` の実行時テスト（`crates/collector-windows/tests/runtime_windows.rs`）、
  Android はエミュレータの計測テスト（`tools/android-emulator.sh`。実機を繋いでも同じものが走る）
- 移行の名前は作成時刻（`YYYYMMDDHHMM_<slug>.sql`）。連番にしない（並走する Story が番号を取り合う）。`tools/check-migrations.sh` が形を見る
