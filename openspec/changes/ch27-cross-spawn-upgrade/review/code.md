<!-- 処置の判定: re-review -->
# CH27 code-verify（実装の独立検証）

確かめた日: 2026-12-02。HEAD a9bb0cf36、`origin/main` = merge-base = e91015bc8（`git ls-remote` とも一致）。
検証コマンドと破壊試験は、使い捨ての clone（同じ HEAD、`origin/main` を e91015bc8 に固定、node 24.18.0・npm 11.16.0）で走らせた。
コマンドは `evidence.jsonl` の字面から `scripts/quiet-run <名> --` だけを外したもの。この worktree のコードは変えていない。

## 申告と実測

申告: 5/5（Task 1 の 1.1〜1.5 が `[x]`）。検証コマンド 6 本（1.1 / 1.2 が 2 本 / 1.3 / 1.4 / 1.5）。証跡 6 行は全て PASS で、`log_sha256` は手元のログと 6 本とも一致した。

| 項目 | 申告 | 実測 | 判定 |
|---|---|---|---|
| 1.1 lock の差分と版 | PASS | rc=0。base の木では rc=1（`違う鍵: []`） | 一致 |
| 1.2 全体の検査 | PASS | rc=0。出力は minimatch 10.2.6 の 1 行だけ。base の lock では rc=1（cross-spawn と minimatch の 2 行） | 一致 |
| 1.2 `--base` | PASS | rc=0。新しく持ち込んだ 0 件。例外の表の変更なし | 一致 |
| 1.3 npm ci・許諾・lint・vitest・build | PASS | rc=0。56 files / 528 tests | 一致 |
| 1.4 触ったパス | PASS | rc=0 | 一致 |
| 1.5 PR 本文に閉じる語 | PASS | ledger の行は実在し、`pr_body.py` の出力に写った。ただし検証コマンドは、行が無くても PR 本文だけで rc=0 になる | 不一致（R1） |

## R1. 1.5 の検証は、`Ruling:` の行が PR 本文に無くても、PR 本文に載った自分自身のコマンドに当たって rc=0 になる
- 成果物: openspec/changes/ch27-cross-spawn-upgrade/tasks.md（1.5）
- 根拠: clone で ledger を置かずに `python3 scripts/pr_body.py . CH27 -o docs/briefs/CH27-pr.md`（rc=0）を走らせた。生成物の中の一致は 27 行目の証跡の一覧（1.5 のコマンドを backtick で写した行）だけで、`Ruling:` の行は無い。この状態で 1.5 の検証は **rc=0**（`docs/briefs/CH27-pr.md` も消すと rc=2）。GitHub の `/markdown`（gfm）に backtick の行を渡すと issue への参照にならず、この本文では issue #393 は閉じない。tasks 1.5 は「ledger を片付けた後は PR 本文を見る」と言うが、片付けた後の検証は常に通るので何も守らない。いまの木では ledger の行が実在し、下見の出力の 14 行目に写っているので、実害はまだ無い
- kind: technical
- 提案: 行頭を固定する: `bash -c 'grep -qsE "^(- )?Ruling: Closes #393" .superpowers/sdd/ch27-task-1/progress.md docs/briefs/CH27-pr.md'`。ledger を置かずに作った本文で rc=2、ledger を置いて作り、ledger を片付けた後の本文で rc=0 を確かめた

## 手 1: 固定値の独立再計算
手 1: 該当なし（確かめた範囲: npm の registry から配布物を取り、python の `hashlib` で sha512 を計算した。7.1.2 = `sha512-8BPK2r+sKWC8…tDEOgPg==`、7.0.6 も、lock の新旧の `integrity` と全桁一致。registry の 7.x の最新は 7.1.2（dist-tag `7x`）、deprecated でない。osv.dev は 7.0.6 に GHSA-ghv9-86vm-4v8m、7.1.2 に 0 件）

## 手 2: ガードを壊す
R1 のほかに該当なし（確かめた範囲: 1.1 は、base の lock・eslint の項目の変更・`web/package.json` に 1 バイト・`osv-scanner.toml` に 1 バイト・版を 8.0.0、の 5 通りとも rc=1。1.2 の 1 本目は base の lock で rc=1、例外の表の期限切れで 2 本とも rc=1。1.4 は未追跡の `tools/zz`・`web/src/App.tsx` の変更のどちらも rc=1。`integrity` を 1 字変えると、1.1 は値を見ないので rc=0 だが、1.3 の `npm ci` が EINTEGRITY で落ちる）

## 手 3: Scenario と test
手 3: 該当なし（確かめた範囲: `check_scenarios.py . ch27-cross-spawn-upgrade` は OK・rc=0。`skip_specs: true` で、この change の Scenario は 0 件）

## 手 4: 本人の決定
手 4: 該当なし（確かめた範囲: deep.md は軽い路の申告だけで本人の答えが無い。依頼の「7.1 系」「ほかの依存は動かさない」「例外の表に足さない」は、手 2 のとおり 1.1 が固定している）

## 手 5: tasks の `[x]` と実体
R1 のほかに該当なし（確かめた範囲: 6 本とも実在するコマンドで、5 本は clone で rc=0。1.5 の ledger は gitignore されていて clone に入らないので、同じ ledger を写して確かめた。commit の本文に閉じる語は無い）

## 手 6: 隙間
手 6: 該当なし（確かめた範囲: 記録を扱うコードに触れない。`git diff --stat origin/main...HEAD` の `web/` は lock の 3 行だけ。使うのは eslint だけで、`npm ls cross-spawn --omit=dev --all` は空。同じ commit・同じパスで cross-spawn 7.0.6 と 7.1.2 を入れてビルドした `dist/` の 2 ファイルは sha256 が一致した。配布物の `lib` の差は 4 ファイルで、呼び出しは `parseNonShell` 先頭の `if (!isWin) return` より後。全体の検査が minimatch で rc=1 のままなのは、proposal と CH27.md に書かれた既知の範囲外）

## 手 7: 機械が承認した訂正
手 7: 該当なし（確かめた範囲: `plan_fix.py pending` が `[]`）

## code-verify の結論
- 結論: 申告と実測が不一致（1 件。R1）。cross-spawn の更新そのもの（1.1〜1.4）は一致
- 確かめた範囲: 検証コマンド 6 本の再実行、integrity の独立再計算、1.1〜1.5 の破壊試験、osv.dev と registry の照会、7.0.6 と 7.1.2 のビルド結果の比較、PR 本文の生成
- 見ていない範囲: Windows 上の eslint の実行、web/e2e と CI の実行、`verify-run` と作業箱を通した再実行、merge で issue #393 が実際に閉じること（`Ruling:` の行の `#393` が issue への参照になることまでは GitHub の描画で見た）
