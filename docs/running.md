# 製品を動かして確かめる

変更に関わる行だけ使う。**本番（この PC の Windows に入っているサーバと収集アプリ、本人の携帯）には触らない**（様子を読むのは下の「本番の様子を見る」だけ）。DB とサーバのポートは作業フォルダごとに分かれる。画面のポートだけは全部 5180 なので注意。

## 最初に 1 回

```bash
tools/env-init.sh                       # .env を作る（合言葉は乱数。中身を表示・commit しない）
(cd web && npm ci && npx playwright install chromium)
```

試験の前に、端末ごとに 1 回（無いと画面・サーバ・携帯の試験が始まらない）:

```bash
. tools/agent-env.sh                    # .env の値と、携帯の道具の場所
mkdir -p ~/.cache/h3tmp && export TMPDIR=~/.cache/h3tmp   # /tmp はメモリの上なので使わない
```

`scripts/` の道具（`quiet-run` など）は harness2 の物で、harness3 の作業フォルダには無い。命令は直に走らせる。

Rust のビルドと携帯のビルドは、同時に走らせるのを 2 本までにする（メモリ不足で PC の中の Linux が止まった事がある）。

## 動かす

| 確かめる事 | 命令 | 見る物 |
|---|---|---|
| サーバが起きるか | `tools/stack.sh up --check-only` | 最後の行が「/healthz まで通った」 |
| 画面を触る（偽データ入り） | `STACK_RESET=1 tools/stack.sh up` | `http://127.0.0.1:5180`。別の作業フォルダと並べる時は `WEB_PORT=<別の番号>` を付ける。パスワードは `.env` の `WEB_PASSWORD`。止めるのは Ctrl-C |
| 量の多い日・空・取れなかった日 | `STACK_RESET=1 SEED=max tools/stack.sh up`（`empty`・`error` も） | 同じ画面 |
| 画面の試験 | `cd web && HARNESS_VERIFY=1 npm run test:e2e -- e2e/<名前>.spec.ts` | 落ちた時は `web/test-results/` に画面の写しと記録 |
| 取り込みから取り出しまで | `tools/smoke.sh` | 終了コード |
| サーバの単体と DB の試験 | `tools/db.sh up -d --wait db && tools/db-roles.sh && cargo test -p ashiato-server <名前>` | 走った本数が 1 以上か |
| バックアップから戻す | `tools/backup-roundtrip.sh --only <場面>`（`--list` で一覧） | 終了コード |
| 携帯のアプリ | `ONLY=dev.ashiato.collector.<クラス> tools/android-emulator.sh` | 終了コード。本人の携帯は使わない |
| Windows の収集アプリ | `docs/testing.md` の 5 | — |
| 本物の量・異常終了・再起動 | `runtime-check/<名前>` の枝へ push（`docs/testing.md` の 5.5） | GitHub の runtime-nightly の結果 |

サーバの試験で、バックアップを別の場所へ送る物（`ASHIATO_TEST_RESTIC が必要` で落ちる）も走らせる時は、先に相手役を起こす。終わったら `tools/st31-offsite-env.sh down`:

```bash
tools/st31-offsite-env.sh up && . "$(tools/st31-offsite-env.sh env-path)"
```

`tools/smoke.sh` は始めと終わりに、この作業フォルダの DB を中身ごと消す。続けてサーバの試験を走らせるなら `tools/db.sh up -d --wait db` からやり直す。

`STACK_RESET=1` は、この作業フォルダの DB だけを作り直す（付けないと前の偽データが残る）。`HARNESS_VERIFY=1` は、立っている画面を使い回さず、毎回この作業フォルダの物を立てる（別のフォルダの画面を試験しないため）。

## 本番の様子を見る

`python3 tools/prod-status.py` が、件数・日時・ソース名・結果とエラーの種別・版・サービスの状態・空きだけを出す。**ここまでは本人に聞かずに使ってよい**（2026-12-27 本人の決定）。使った時刻は手元の `~/.local/state/ashiato/prod-status.log` に残る。

種別だけで足りない時は、サーバのログも読んでよい（同じ決定）。書き方は検査で絞ってあるが、エラーの文の中身までは保証しないので、外へ写すのは種別と件数だけにする。

**このほかは全部、本人に聞く。** たとえば、記録の本文・位置・写真・ファイル名・人の名前、書庫や原本を開く事、収集アプリのログと未送信の中身、合言葉、台本の外で DB につなぐ事、書き込み、台本に出す物を足す事。中身が要る時は、先に偽データで再現できないかを見る。配る前後の確かめ（`docs/release.md` 7.5）で読む物は、その配布の承認に含める。

DB は、集計の view だけを読める役割 `ashiato_status` で読む（issue #620）。台本を通さずに同じ接続を使っても、記録の表と書き込みは DB が断る。サーバの設定のフォルダは普段の権限では開けない。**サービス・空き・ログは DB の外で、守っているのは台本の中身だけ。** DB の実体・写真の原本・書庫の写し・バックアップの置き場も、普段の権限では開けない（issue #627）。

- 「読むだけの役割がまだ無い」と出たら、この役割を作る版より前のサーバ。新しい版に更新すると出る。**ほかの接続に替えて読まない**
- DB の集計が全部「取れなかった」なら、まず DB が動いているかを見る。動いているのに読めない時は、次のどちらか
  - 更新が落ちて前の版に戻った後: 次に更新が通るまで出ない。**前の版のインストーラを走らせない**（この役割を作る版より前なら、設定のフォルダが開いた形に戻り、集計も直らない）
  - バックアップから戻した後など: 入っている版と同じ版のインストーラを走らせ直すと揃う（走らせるのは本人に頼む）
- 集計の欄を足すには、移行で view を足す。`status_views_expose_only_counts_times_and_kinds` が欄の一覧を固定している

集計を直したら `--self-test` と、`--dev`（この作業フォルダの DB に当てる）で確かめる。

## 結果を残す

PR の「どう確かめたか」に、**起こした場面・命令・結果**を書く。動かせなかった物は「確かめていない事」に書く。

## 片付け

```bash
docker compose down -v                  # この作業フォルダの DB を消す
git worktree remove <作業フォルダ>       # PR が入った後
```
