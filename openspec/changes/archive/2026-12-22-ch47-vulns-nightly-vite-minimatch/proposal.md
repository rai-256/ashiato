# CH47 — 毎夜の脆弱性検査を通す（vite・minimatch の勧告）

> 軽い路（`lane.json` の `reason: same`）。深掘りと合意は省いてある。製品の振る舞いは変えず、`web/package-lock.json` の開発用の依存の版と、
> 古くなる例外の行 1 つだけを変える。

## Why

毎夜の脆弱性検査（vulns-nightly）が 2026-12-17 から毎日落ちている（run 50528445812）。原因は `web/package-lock.json` の開発用の依存への勧告 2 件:

| 勧告 | 依存と今の版 | 内容（osv.dev の summary） | 直った版 | issue |
|---|---|---|---|---|
| GHSA-p4f5-76q4-ffq7（重大度 9.1） | vite 7.3.7 | Network-exposed development server permits remote code execution | 7 系は 7.3.8 | #526 |
| GHSA-c859-jr93-m5j4（重大度 5.4） | minimatch 10.2.6（`@typescript-eslint/typescript-estree` の下） | `minimatch.escape()` output matches more or less than the literal input | 11.0.8（10 系に直った版は無い） | #399 |

検査が毎晩同じ勧告で落ち続けると、新しい勧告に気付きにくくなる。

## What Changes

- `web/package-lock.json` の vite を 7.3.8 以上の 7 系へ上げる（`package.json` の `"vite": "^7.1.0"` の範囲の中）
- minimatch は 10 系に直った版が無い。`@typescript-eslint/typescript-estree` は 8.73.0 から minimatch `^11.0.1` を使うので、
  `typescript-eslint` 一式を `package.json` の `"typescript-eslint": "^8.46.0"` の範囲の中で上げ、minimatch を 11.0.8 以上にする（design D1）
- 上の 2 つは `npm update vite typescript-eslint` 1 回で行う。`package.json` は変えない（design D2）
- minimatch を 11 系にすると、例外の表 `osv-scanner.toml` の `GHSA-g3hv-75wg-m249`（minimatch の別の勧告。直った版 11.0.1）が「もう出ない行」になり、
  正典の「勧告がもう出ない行は残せない」で全体の検査が落ちる。この 1 行を消す（design D3）。例外の表に足す行は無い
- 実装の PR で #526 と #399 を閉じる（design D4）

仕様を持たない（`.openspec.yaml` の `skip_specs: true`）。理由: 製品の振る舞いも検査スクリプトの振る舞いも変わらない。
依存の勧告で検査が落ちること・古い例外の行が残せないことは、正典の `dependency-vulnerability-scan` が既に言っており、変えない。
壊してはいけないもの（画面の単体・e2e・組み立て・lint・許諾の検査が今と同じに通る）は、1 回きりの lock の差分なので、正典ではなく tasks の検証コマンドで確かめる。
前例は CH41（serde_json）と CH27（cross-spawn）。

## Capabilities

### New Capabilities

なし

### Modified Capabilities

なし

## Impact

- 触れる予定のパス（`lane.json`）: `web/package-lock.json`・`osv-scanner.toml`（例外の行を 1 つ消す）・`docs/changes/CH47.md`・`openspec/changes/ch47-vulns-nightly-vite-minimatch/**`。
  `web/package.json` は予定のパスに入っているが、変えない（D2）
- 上流が 2026-12-20 に、使い捨ての作業場所で `npm update vite typescript-eslint --package-lock-only` を走らせて確かめたこと（確かめた後に lock と例外の表は元に戻した）:
  - lock の差分は vite（7.3.7 → 7.3.8）、`typescript-eslint` と `@typescript-eslint/*` の 10 個（8.72.1 → 8.76.0）、その下の minimatch（10.2.6 → 11.0.19）・brace-expansion（5.0.12 → 5.1.6）・ignore（7.0.14 → 7.0.18）、
    新しく入る `@isaacs/nonrecursive-glob-match` 1.1.9（minimatch 11 の依存。許諾は BlueOak-1.0.0 で、`tools/check-licenses.sh` の許す一覧にある）。`package.json` は変わらない
  - そのままでは `tools/check-vulns.sh` が `error: 例外の表: 勧告がもう出ない (GHSA-g3hv-75wg-m249)` で落ち、その 1 行を消すと rc=0。`--base <分岐点>` も rc=0（新しく持ち込んだ 0 件）
  - 新しい lock で `npm ci` → `npm run lint`・`npm run typecheck`・`npm run build` が通った。単体テストはその作業場所の置き方の都合（repo の外を指す読み込み）で 3 本が読み込めず、
    依存の版とは無関係と見たが、本当の木では確かめていない（tasks 1.3 で確かめる）
- 使う側: vite は画面の組み立て・開発用サーバ・vitest の土台。`typescript-eslint` は `npm run lint` だけ。どちらも `devDependencies` で、組み立てた画面には入らない。
  利用者が使う画面の配り方は `vite build` の出力を配るので、開発用サーバの勧告（GHSA-p4f5-76q4-ffq7）は配った物には届かない
- 走っている change との重なり: **ST64（PR #528、未 merge）が同じ直しを含む**（`b9ac74095`・`6e6c1fc02`。`package.json` の `typescript-eslint` を `^8.75.0` に、lock の vite を 7.3.8・minimatch を 11.0.12 に上げ、
  同じ例外の行を消す）。どちらが先に入っても成り立つよう、tasks の検証は「base との差分の形」ではなく「行き着いた lock と例外の表の状態」と、
  差分が触れてよい項目の範囲で見る（D5）。ST64 が先に入れば、この change の lock の差分は `typescript-eslint` 一式の 8.75 → 8.76 とその下の minimatch（11.0.12 → 11.0.19）・brace-expansion・ignore・`@isaacs/nonrecursive-glob-match` のパッチ版の上げだけになる（どれも tasks 1.1 が許す範囲）。
  この change の実装の後に ST64 が入ると lock が衝突するので、その解き方を design D5 と tasks の Global Constraints に書いた（spec-review R1）。
  ST64 の PR は #526・#399 を閉じる語を持たないので、閉じるのはこの change のまま。
  ST31 も `osv-scanner.toml` の末尾に行を足すが、消す行とは別の箇所で、検証は表を読んで比べるので順に依らない。ほかの走っている change（ch21・ch43・ch45・ch46）はこの 3 つのファイルに触れない

### 範囲の外（この change では直さない）

- vite 8 系・vitest 4 系など、`package.json` の範囲を越える版上げ（範囲の中で直るため）
- ほかの依存の版上げ（`npm update` は名指しした 2 つとその依存だけを動かす）
