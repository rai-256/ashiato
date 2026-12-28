# ashiato2 — agent への指示（プロジェクト固有）

ここには **ashiato2 だけのこと**を書く。プロジェクト全体の規約の正本は `CLAUDE.md`（構成・テスト・git 運用）。
Claude Code は `CLAUDE.md` の末尾の import でこのファイルを読み、Codex は自分で読む。

ハーネス共通の規律の届き方は executor で違う:
- **Codex**: harness2 がグラフから `codex exec` を起こすたびに `developer_instructions` で渡す（`.harness2/codex/executor.md`。
  役割・長いコマンドの待ち方・`verify-run`・push / PR をしない境界）
- **Claude**: implement / fix は prompt に埋め込まれた `.harness2/skills/story/task.md`、それ以外は呼ばれた skill が持つ
- **例外**: 本人が「harness3 で」と決めた題は `docs/harness3.md` に従う（2026-12-27 本人が承認。`CLAUDE.md`「進め方の要点」）
- **正式な実行経路はグラフ（`scripts/hx`）だけ。** 手で `codex` / `claude` を起動したセッションには上のハーネスの規律は届かない
  （このファイルと `CLAUDE.md` だけ）。そのセッションで Story を進めない。main への commit とレビュー前の `feat/st*` の push は、
  どの経路でも `.githooks/` が止める

## 製品の目的と判断の指針

製品の目的・価値観・構成の方針・制約は `docs/brief.md`。深掘り・仕様・企画の席が、目的やトレードオフの判断に迷ったときに読む（下流の実装では読まなくてよい）。
旧要件 `docs/requirements.md` は 2026-12-09 に凍結した。新しい要求・仕様は change で正典（`openspec/specs/`）へ足し、旧要件には置き換えの印だけを置く。印の無い項目は引き続き有効。文書がぶつかったときの優先は `docs/brief.md` の「ぶつかったとき」、NFR の数字の重さは旧要件の冒頭の「数字の区分」。
依頼（`docs/changes/CH<NN>.md`）に「本人の決定」「下ごしらえ（調べ済み）」があれば、それを前提として使い、同じことを調べ直さない。出所を引いて足りない所だけ確かめる。

## 企画の材料（AI の企画 `/hanasu 企画` が読む）

- 製品の目的と価値観: `docs/brief.md`
- 本番の様子と利用の記録: `docs/observations/`（配布の後に AI が書く。`docs/release.md` §7.5）
- 本人が残した違和感: ラベル `違和感` の開いた issue
- AI の試用（`/tsukau`）の結果と違和感の候補: `~/.local/state/harness2/tsukau/ashiato2/`（実行ごとのフォルダ）
- 成功の基準と、それをどこで見るか: `docs/brief.md` の「成功の基準」
- 今あるものと予定しているもの: `docs/stories/INDEX.md` の capability 表。企画が触る capability に限り、正典 `openspec/specs/<cap>/spec.md` も読む（全部は読まない）
- 後回しにした約束: `docs/handoff/`（後の Story へ申し送った宿題）

## 実装と計画の規約（上流の計画 agent・Task agent・reviewer に共通）

上流が `tasks.md` に書く検証・置き場も、下流が実装する形も、これに合わせる。コードの置き場は `CLAUDE.md` の「構成」。
Story をまたぐ判断（製品の前提・コードの構成・道具の規則）は `docs/adr/` に ADR として書く。いつ書くか・形の正本は `docs/adr/README.md`、1 つの change で閉じる判断はその `design.md` の `D<n>`。

### テスト
<!-- harness2:tests -->
- 置き場と走らせ方の正本は `docs/testing.md`（層ごとの表と CI の job）。単体の置き場は `CLAUDE.md` の「構成」の表
- **画面の Scenario は `web/e2e`（本物のブラウザ）で担保する。** jsdom へも「人間の確認待ち」へも逃がさない（置けるのは物理だけ）。
  走らせ方は `docs/testing.md` §4.5（`cd web && npm run test:e2e`）
- `// Scenario: <名前>` の印は、Rust / Kotlin / TypeScript のテストのコメント、bash は echo か `#`
- `cargo test <名前>` 型は `-- --list` で 1 本以上あることも確かめる（0 本でも rc=0）
- **縦串・書き換え禁止・偽データ・録画のシナリオは、共有の台本に書き足さず Story ごとの新しいファイルに置く**
  （`tools/smoke.d/` `tools/check-immutable.d/` `tools/seed.d/` `tools/recording/scenarios.d/`。表は `docs/testing.md` §4）。
  並走する Story が同じ末尾を取り合って衝突する。`feat/st*` が本体の末尾に書き足すか、本体の途中に新しい節の見出しを足すと CI（`tools/check-shared-appends.sh`）が落とす。
  見出しとみなすのは ST 番号を持つ 3 つの型（`# ====…ST<NN>` / `# ---…ST<NN>`・`echo "== ST<NN>:`・`echo "== 41. …（ST<NN>…）"`）だけで、型の外の書き方は落ちない —— 落ちないから足してよいのではない

### 依存の脆弱性
- 依存を変えたら、携帯は `--write-locks` でロックを更新し、検査が落ちたら互換の範囲で上げる。それでも上げられなければ、理由を `届かない: <短い理由>` または `上げる予定: <見込み>` の形で例外の表に書き、期限は 90 日以内にする。
- 例外の表に足した行・変えた行は、PR 本文に一覧で書く。一覧は `tools/check-vulns.sh --base <base の commit>` の `== 例外の表で足した・変えた行`（CI では job summary にも出る）。グラフの PR は本文を `scripts/pr_body.py` が組むので、表を変えた Task の ledger に `Ruling:` の行（ID と理由・期限）として置けば本文に写る。
- 文書には依存の名前を書かず、一覧が必要なときは毎回 `tools/check-vulns.sh` で出し直す。

### 移行
<!-- harness2:migrations -->
- 移行の名前は `YYYYMMDDHHMM_<slug>.sql`（と `.down.sql`）、`migrations/` に置き、**`migrations/ORDER` の末尾へ 1 行**（`crates/server/build.rs` がここから `MIGRATIONS` を組む。ORDER に無い版はビルドが落ちる）。
  連番にしない（並走する Story が番号を取り合う）。`tools/check-migrations.sh` が形を見る

### 長いコマンド
<!-- harness2:long-commands -->
- **数十秒以上かかるもの**は repo の根から `scripts/quiet-run` で走らせ、1 回で待つ。ashiato2 で該当するのは
  **gradle（`collector-android`）/ `cargo test` / `tools/smoke.sh` / 計測テスト（`tools/android-emulator.sh`）**。
  gradle は `-p` でプロジェクトを指す:
  `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*SourceIndependenceTest*'`
- 直している途中は落ちたところだけに絞って走らせる（エミュレータ: `scripts/quiet-run emu -- env ONLY=dev.ashiato.collector.<クラス> tools/android-emulator.sh`、`cargo test`: `cargo test -p <crate> <名前>` に `-- --list` で 1 本以上を確かめる）。通ったら最後に全体を `scripts/verify-run <項目>` で走らせる。tasks.md の検証コマンドは全体のまま書き換えない（絞った実行は Task の完了の証跡にしない）。

## Android の環境は設定済み（**探さない**。executor に依らない）
<!-- harness2:env -->

ハーネスが起動時に `tools/agent-env.sh` の export を渡している: `JAVA_HOME` / `ANDROID_HOME` / `ANDROID_SDK_ROOT` / `PATH`
（`tools/android-env.sh` と同じ値）と `ASHIATO_ROBOLECTRIC_JARS`（Robolectric をオフラインで動かす jar の置き場。
`app/build.gradle.kts` が読む）。Codex にはさらに、sandbox で書ける道具のキャッシュ（`HARNESS_CODEX_WRITABLE_DIRS` =
`~/.cargo` `~/.gradle` `~/.android`）と、gradle の daemon を使わない `GRADLE_OPTS` を渡す（daemon は sandbox の制限を
持ったまま生き残り、外のビルドを壊す）。`env` / `rg JAVA_HOME` / `rg robolectric` で探したり、`tools/android-env.sh` を
source し直したりしない。gradle が「JDK が無い」「Robolectric の jar を落とせない」で落ちたときだけ、
`echo $JAVA_HOME $ASHIATO_ROBOLECTRIC_JARS` を 1 回確かめる。

### `/dev/kvm`（**Codex のとき**。Codex の sandbox の中でだけ起きる）

`/dev/kvm` は Codex の sandbox の中では開けない。エミュレータが要る検証（`scripts/verify-run` が `BLOCKED_INFRA`:「/dev/kvm を開けない」を返したもの）
**だけ**を、`sandbox_permissions: require_escalated` で sandbox の外での実行を申請して走らせ直す。それ以外の操作は sandbox の中で行い、
外での実行を申請しない（2026-09-26 実測: `scripts/verify-run 7.1` は申請 1 回・承認 1 回で PASS）。
`scripts/quiet-run` で直に走らせて `error: /dev/kvm を開けない` で落ちたときも、`scripts/verify-run` で走らせ直す（そこで BLOCKED_INFRA になったものを申請する）。
Claude（`claude -p`）は sandbox を設定していない（`~/.claude/settings.json` にも project にも無い）ので、この申請は無い。

## 正典

関門・レビューの席・指摘の R 形式は harness2 の `.harness2/docs/flow-gates.md`。ashiato2 固有の検査は `docs/flow-gates.md`、
テスト規約は `docs/testing.md`。
