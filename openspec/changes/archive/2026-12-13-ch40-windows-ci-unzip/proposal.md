# CH40 — Windows の CI の実行環境から unzip が消えて配布物を組めない

> 軽い路（`lane.json` の `reason: same`）。深掘りと合意は省いてある。製品のコードと配布物の中身は変えず、
> Windows の CI の job が使う道具（`unzip`・`zipinfo`）を job の始めに用意するだけ。

## Why

GitHub Actions の Windows の実行環境が `windows-2025-vs2026 20261129.326.1` から `20261207.335.1` に上がった後、
`unzip: command not found`（rc=127）で Windows の job が落ちる（依頼の下ごしらえ。落ちた行は `tools/release/install-check.sh:716`）。
実行環境の更新の記録では Git for Windows が `2.56.1.windows.1` → `2.56.1.windows.2` に上がっている（2026-12-10 に
runner-images の release notes で確かめた。`unzip` を消したとは書いていない）。MSYS2（`C:\msys64`、PATH には無い）・7-Zip・Chocolatey は残っている。

main の CI が緑にならず、番号付きの組み立て（`number.yml`）も同じ `tools/release/build.sh`（`:209` の `unzip`）で落ちるので、
本番へ配る版が作れない。本番は 11/18 の 0.1.0 のままで、CH34（PC の送信の 413 で 7,254 件が詰まっている件）を含む直しが届いていない。

## What Changes

- Windows の job で `unzip` と `zipinfo` を使えるようにするスクリプト `tools/release/windows-unzip.sh` を置く。
  既に使えるなら何もしない。無ければ実行環境にある MSYS2 から入れ、`unzip`・`zipinfo` だけを置いたフォルダを `GITHUB_PATH` に足す（design D1〜D3）
- `unzip` を使うスクリプトを走らせる Windows の job 4 つの、checkout の直後にそのスクリプトを呼ぶ step を置く:
  `ci.yml` の `package-windows`・`install-windows`、`number.yml` の `build-windows`、`nightly.yml` の `package-windows`
- `number.yml` の手順を許可リストで縛る `tools/release/check-guards.sh` に、このスクリプトを 1 つだけ足す（design D4）
- 「`tools/release/` を走らせる Windows の job は、その前に `windows-unzip.sh` を呼ぶ」ことを機械で確かめる `--check-workflows` と自己試験を、
  CI の `chain` の job（Linux）で PR ごとに走らせる（design D5）

変えないもの: `tools/release/` の組み立てと確かめのスクリプト（`build.sh`・`install-check.sh`・`backup-install.sh` ほか）・製品のコード・配布物の中身・正典の spec。

仕様を持たない（`.openspec.yaml` の `skip_specs: true`）。理由: 製品の振る舞いも、配布物も、確かめのスクリプトの判定も変わらない。
直すのは CI の実行環境の道具の欠けで、「Windows の job は始めに `unzip` を用意する」ことは tasks の検証と `--check-workflows` で固定する。
正典も既に `unzip` を前提にしている（`openspec/specs/distribution/spec.md` の「この判定と確かめを Windows の runner の bash（bash・git・unzip・sha256sum）で動かし」）。
この change はその前提を実行環境に戻すだけで、正典を変えない。

## Capabilities

### New Capabilities

なし

### Modified Capabilities

なし

## Impact

- 触れるパス: `.github/workflows/ci.yml`・`.github/workflows/number.yml`・`.github/workflows/nightly.yml`（`lane.json` の申告どおり）と、
  申告に無い `tools/release/windows-unzip.sh`（新規）・`tools/release/check-guards.sh`（許可リストに 1 語）。
  申告の時点では `.github/actions/**` に共通の action を置くつもりだったが、`number.yml` の守り（`check-guards.sh` の `number_steps`）が
  使ってよい action を許可リストで見ていて、局所の action の中身は見ないため、スクリプトにした（design D4）。
  どちらも `tools/release/**` で、`tools/lanes.json` では危ういもの（risky）に分類される。軽い路の `same` が禁じるのは振る舞いの契約（API・送信の契約・移行）で、
  risky は禁じない（2026-12-11 に `scripts/lanes.py` の判定を予定のパスで走らせ、当たることを確かめた）。risky に触れるので、下流で security-review が付く
- `ci.yml` を変えるので、`package-windows` の組み立ての鍵（CH17。ci.yml の blob を含む）が変わり、この PR の最初の run は前の組み立てを引かずにビルドする
- 走っている change との重なり: CH21 が `ci.yml` の `rust` の job（`check-private.sh --self-test` の後）に 3 行足す予定。この change は `chain` の job と Windows の job 4 つだけに足すので、同じ位置を取り合わない。`check-guards.sh`・`number.yml`・`nightly.yml` を触る走っている change は無い（2026-12-10）
- 範囲の外: Android の計測テストの赤（Maven Central からの取得失敗。依頼が範囲外と決めている）
