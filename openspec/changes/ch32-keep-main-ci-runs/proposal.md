# CH32 — main の CI を後の push で取り消さず、番号の付いた組み立てを必ず作る

> 軽い路（`lane.json` の `reason: same`）。深掘りと合意は省いてある。製品のコードと番号付けの判定（`tools/release/`）は変えず、CI の定義の concurrency の 1 か所と、その形の検査だけを直す。

## Why

配布元に `build-*` の印も下書きのリリースも 1 つも無く、番号の付いた組み立てが一度も作られていない（2026-12-05 確認）。

原因は `.github/workflows/ci.yml` の `concurrency`（`group: ci-${{ github.ref }}`・`cancel-in-progress: true`）。
確認バッチの自動 merge（製品のコードを変える。例 fe6369e00 #421・5ebfc81f1 #409）の数分後に archive の文書だけの merge が main に続くと、
同じ組（`ci-refs/heads/main`）なのでコードの merge の CI が取り消される。番号付け（`number.yml`）は成功した run にしか走らない。
番号の印が 1 つも無い間は、製品が変わったかを first-parent の親からの差分で決める（正典の distribution）ので、後の文書だけの commit には番号が付かない。

## What Changes

- `.github/workflows/ci.yml` の workflow の単位の `concurrency` の `group` を、**main への push は commit ごとの組**、PR は今と同じ ref ごとの組にする（design D1（仮））。
  main への push の run は、後の push で取り消されず、待たされもしない。PR の run は、同じ PR に次の push が来れば今と同じく取り消される
- その形を確かめる検査 `tools/check-ci-ch32-concurrency.sh`（`--self-test` つき）を足し、ci.yml の `chain` の job から呼ぶ
- 依頼の (2)（印が無い間の比べる起点の見直し）はしない。理由は design D2（仮）: (1) だけで、次に製品に触れる merge の run が成功した時点で最初の印が付き、
  以後は印からの差分で決まる（正典の Scenario「取り消された merge の中身は、後の文書だけの merge の番号に入る」）。(2) は正典の Requirement の
  `IF 番号の印がまだ 1 つも無い` の文を書き換える（振る舞いを変える）ので、軽い路では扱わない。
  依頼の試験（`version.sh` の自己試験）は (2) のための試験なので書かない。代わりに、直す前の ci.yml で落ち、直した後に通る形の検査で (1) を固定する

## Capabilities

### New Capabilities

なし

### Modified Capabilities

- `distribution`: Requirement を 1 つ足す（ADDED）。「main への push の CI は、後の push で取り消されない」。既存の Requirement は変えない

## Impact

- 触れる予定のパス（`lane.json`）: `.github/workflows/ci.yml`・`tools/check-ci-*.sh`（`tools/check-ci-ch32-concurrency.sh` を新しく置く）・`docs/testing.md`（触らない見込み。下）・`docs/changes/CH32.md`・この change
- 触れないもの: `tools/release/**`（`version.sh`・`changes.sh`・`check-guards.sh`）・`.github/workflows/number.yml` ほかの workflow・製品のコード・`openspec/specs/`
- `docs/testing.md` は CI の形の検査（`tools/check-ci-ch14-step.sh` など）を一覧に載せていないので、書き足さない
- **費用**（design D3（仮））: これまで後の push で途中で止まっていた main の run が最後まで走る。コードの merge のすぐ後に文書だけの merge が来ると、
  文書だけの run も「前に成功した main の run」（コードの merge の run がまだ走っていればその前の成功）からの差分で出し分けるので、
  コードの job が 2 本分走る。ワークフローの注記のとおり Actions の月の枠を使い切ったことがある（2026-09-19）
- 残る穴（design D2（仮））: 印が 1 つも無い間に、製品に触れる merge の run が落ちる・番号付けの待ちが入れ替わると、その中身は次に製品に触れる merge の run が成功するまで番号に乗らない
- 走っている change との重なり: `ch21-trial-use-before-verify` も `.github/workflows/ci.yml` を触る（`rust` の job に自己試験を 3 行）。この change は workflow の先頭の `concurrency` と `chain` の job の 2 行だけを触るので位置が重ならない。後から merge する側が rebase で追従する。
  `ch29-create-default-dirs`・`st45-satellite-read-gate` はこれらのパスに触れない
