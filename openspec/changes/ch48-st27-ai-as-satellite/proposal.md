# CH48 — ST27 を AI の衛星の形に作り直し、前提から ST26 を外す

> 軽い路（`lane.json` の `reason: same`）。深掘りと合意は省いてある。文書と正典だけを直し、製品の振る舞いは変えない。
> 正典に足す要求は、いまの本体がすでにそう振る舞っていることを試験で固定するもの。

## Why

ブリーフの構成の方針（`docs/brief.md`、2026-12-10 本人）は「本体には AI の問い合わせ機能（MCP など）を持たせない。AI は衛星の 1 つとして、
ほかの衛星と同じ口と承認で記録を読む（旧要件 FR-59・FR-60 と ST27 は、着手するときに change でこの形に直す）」とした。
ところが ST27 の Story はまだ「本体に MCP サーバを同梱する」（FR-59）の形で、requires に ST26（語で探す）を持つ。
ST26 を前提に持つ理由は、AI の MCP のエンドポイントに語の検索を出すかを ST27 の深掘りで決める（FR-58 の ★ 2026-12-02）ためだけで、
本人は 2026-12-20 に「この change では入れない。入れるなら ST26 の後に衛星の契約の版を上げる change として決める」と決めた。
本人は ST27 を早く使いたい（2026-12-20）。

いまの本体は、すでにこの形で振る舞っている:
- 「外部 AI」「ローカル AI」は最初から登録された衛星で（正典 `satellite-platform`）、ほかの衛星と同じ `GET /satellite/v1/records` で、
  同じ承認・「出さない」の印・読んだ記録の台帳を通って読む（ST45。`crates/server/src/st45_read_tests.rs` の外部 AI・ローカル AI の試験）
- サーバに MCP のエンドポイントは無い（`crates/server/src` に MCP を扱うコードは無い。`docs/openapi.json` にも `docs/satellite-api/v1/openapi.json` にも MCP のエンドポイントは無い）
- 衛星向けの契約 v1 に語で探すエンドポイントは無い（エンドポイントは `me`・`declaration`・`records`・`stay-places`・`place-periods` の 5 つ）

## What Changes

- 正典 `satellite-platform` に 2 つの要求を足す（`## ADDED Requirements`。いまの振る舞いを固定する。design D1）
  - 「外部 AI とローカル AI は、ほかの衛星と同じ衛星向けの API・承認・台帳で記録を読む」
  - 「本体は AI の問い合わせの API を持たず、衛星向けの API に語で探すエンドポイントを持たない」
- 2 つの要求の Scenario をサーバの試験（新しいファイル）で固定する
- 旧要件（凍結中）の FR-59・FR-60 と、FR-58 の ★ 2026-12-02 の最後の文に、CH48 で正典へ置き換えた印を 1 行ずつ置く。整合の確認の C1 を受けて、記号の表の A-01・P-xx（表の直後）・FR-77 の ★・NFR-14 の「渡し方（A-01）」にも置く（計 6 行。本文は書き換えない。design D2）
- ST27 を新しい形に直す: `docs/stories/stories.json` の ST27 の題・価値・壊してはいけないもの・完了の判定と requires（`[ST45]`）を直し、
  `scripts/make_story.py` で `docs/stories/ST27.md` を作り直す。`docs/stories/INDEX.md` の ST27 の行と capability の表の注記を直す（design D3）
- `docs/handoff/ST27.md` に CH48 の節を足す（C6 の決着・C3／C4 の読み替え。design D4）

変えないもの: サーバ・画面・収集アプリのコード、衛星向けの契約 v1、内部の API の契約、移行、ST26・ST36（ST36 の requires の ST26 は残す）、
外部 AI とローカル AI の最初の承認、`MODIFIED` / `REMOVED` / `RENAMED` での正典の書き換え。

## Capabilities

### New Capabilities

なし

### Modified Capabilities

- `satellite-platform`: 要求を 2 つ足す（ADDED のみ。いまある要求は変えない）

capability の前倒しは無い。INDEX の `ai-access`（AI からの問い合わせ。ST27）の行は消さない（OpenSpec は名前を変えられず、まだ正典も無い）。
本体の正典は `satellite-platform` に置き、ST27 が自分の要求をどの capability に置くかは ST27 の上流が決める（design D3）。

## Impact

- 触れるパス: `openspec/changes/ch48-st27-ai-as-satellite/**`・`docs/changes/CH48.md`・`docs/requirements.md`（置き換えの印 6 行）・`docs/audit/2026-12-20-ch48-fr59-fr60-consistency.md`（整合の確認）・
  `docs/stories/stories.json`・`docs/stories/ST27.md`・`docs/stories/INDEX.md`・`docs/handoff/ST27.md`・
  `crates/server/src/ch48_ai_satellite_tests.rs`（新規の試験）と `crates/server/src/lib.rs`（試験のモジュールの宣言 1 行）、
  `crates/server/src/st45_read_tests.rs`（試験の補助を `pub(crate)` にするだけ。必要なときだけ）。
  `docs/stories/stories.json` と試験のファイルは申告（`lane.json`）に無いが、どちらも振る舞いの契約（API・送信の契約・移行）に触れない。`lib.rs` の試験のモジュールの宣言は分類の上では本番のコード（server）に数えられるので、実装の後の裏取りで code_verify の席が立つ（契約には触れないので路は外れない）。申告は機械の記録なので書き換えない
- 正典 `openspec/specs/satellite-platform/spec.md` は archive で足される（この change の中で直接書かない）
- 走っている change との重なり: 正典 `satellite-platform` と `docs/stories/INDEX.md` を同時に直している change は無い（2026-12-20。`openspec/changes/` の
  ch21・ch45・ch46・ch47・st31 は satellite-platform に delta を持たない）
