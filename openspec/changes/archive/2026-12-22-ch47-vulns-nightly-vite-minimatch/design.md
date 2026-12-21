# CH47 design — 毎夜の脆弱性検査を通す（vite・minimatch の勧告）

軽い路（`same`）。決めることは依存の上げ方と例外の表の扱いだけで、どれも出所（依頼・正典・npm と osv.dev の記録）から一意に出る。仮の決定は無い。

## D1. minimatch は `typescript-eslint` 一式を範囲の中で上げて 11 系にする

- 決定: `@typescript-eslint/typescript-estree` の下の minimatch を、`typescript-eslint` 一式を `package.json` の範囲（`^8.46.0`）の中で上げることで 11.0.8 以上にする
- 出所: osv.dev の GHSA-c859-jr93-m5j4 は影響の範囲を `introduced 7.4.0 / fixed 11.0.8` としており、10 系の最新（10.2.6）は直っていない。
  npm の記録では `@typescript-eslint/typescript-estree` 8.72.1 は minimatch `^10.2.2`、8.73.0 以降（2026-12-20 の最新 8.76.0 まで）は `^11.0.1` を使う。
  依頼は「互換の範囲で上げ、直った版があれば上げる。上げられなければ例外の表」と言っており、範囲の中で直った版に届くので例外にしない
- 選ばなかった側:
  - 例外の表に足す —— 依頼の規則では、上げられるときは上げる
  - npm の `overrides` で minimatch だけを 11 系に固定する —— `typescript-estree` 8.72.1 が宣言した `^10.2.2` を破るので互換の範囲ではなく、`package.json` も変わる
- 反転条件: 新しい `typescript-eslint` で `npm run lint` が新しい規則の違反で落ち、その直しが製品のコードに及ぶなら、この change の予定のパスの外に出る。そのときは実装を止めて上流へ返す

## D2. `package.json` は変えず、`npm update vite typescript-eslint` で lock だけを上げる

- 決定: `web/` で `npm update vite typescript-eslint` を 1 回走らせる。`package.json` の版の指定は変えない。名指しなしの `npm update`・`npm install <名前>@<版>`・lock の手での書き換えは使わない
- 出所: 両方とも今の指定（`"vite": "^7.1.0"`・`"typescript-eslint": "^8.46.0"`）の中で直った版に届く（上流の試行。proposal の Impact）。
  名指しした 2 つとその依存のほかを動かさないのは、壊してはいけないものを小さく保つため（CH41 の `cargo update -p` と同じ考え）
- 選ばなかった側: 下限を上げる（ST64 は `typescript-eslint` を `^8.75.0` にした）—— 依頼は lock の更新で、指定の下限は直しに要らない

## D3. 古くなる例外の行 `GHSA-g3hv-75wg-m249` を消す

- 決定: `osv-scanner.toml` の `id = "GHSA-g3hv-75wg-m249"` の 1 項目（4 行）だけを消す。ほかの行は足さない・変えない・消さない
- 出所: 正典 `openspec/specs/dependency-vulnerability-scan/spec.md` の Scenario「勧告がもう出ない行は残せない」。GHSA-g3hv-75wg-m249 は minimatch の勧告（`introduced 7.0.0 / fixed 11.0.1`）で、
  minimatch を 11 系にすると lock のどこにも当たらなくなる（上流の試行で `error: 例外の表: 勧告がもう出ない` を確かめた）。ST64 も同じ行を消している

## D4. 実装の PR で #526 と #399 を閉じる

- 決定: 実装の PR の本文に `Closes #526` と `Closes #399` を置く
- 出所: 依頼は「#526 を閉じる」と言う。#399（題「脆弱性: npm minimatch」）の本文は GHSA-c859-jr93-m5j4・minimatch 10.2.6 で、依頼が直す範囲に入れたもう 1 つの勧告と同じ。
  毎夜の検査は issue を閉じないので（`tools/check-vulns.sh` は `issue create` と `issue comment` だけを使う）、PR が閉じないと開いたまま残る。ST64 の PR #528 は閉じる語を持たない

## D5. 検証は「行き着いた状態」で見て、ST64 との順に依らない

- 決定: tasks の lock の検証は、(1) 行き着いた lock の vite が 7.3.8 以上の 7 系、(2) lock の中の minimatch がどれも勧告 2 件（GHSA-c859-jr93-m5j4・GHSA-g3hv-75wg-m249）の影響の範囲の外、
  (3) base との差分が触れてよい項目（vite・`typescript-eslint`・`@typescript-eslint/` の下・`@isaacs/nonrecursive-glob-match`）の中だけ、(4) `package.json` が base と同じ、で見る。
  「base の vite が 7.3.7 だった」のような base の版を前提にしない。例外の表は「行き着いた表に GHSA-g3hv-75wg-m249 が無く、それ以外の項目は base と同じ」で見る
- 出所: ST64（PR #528）が同じ直しを含み、merge の順は決まっていない（gate が main に rebase する）。ST64 が先に入ると base が既に直っているので、差分の形で見る検証は空振りか誤って落ちる
- 衝突したとき: この change の実装の後に ST64 が先に main へ入ると、rebase で `web/package-lock.json` が衝突する（spec-review R1 が `git merge-tree` で確かめた）。
  lock を手で合わせない。`web/package-lock.json` と `osv-scanner.toml` を `origin/main` の版にしてから、`npm update vite typescript-eslint` と D3 の削除（行が残っていれば）をやり直し、tasks 1.1〜1.4 を走らせ直す。
  逆の順（この change が先）では ST64 の側に同じ衝突が残るが、ST64 の直し方はこの change が決めない
