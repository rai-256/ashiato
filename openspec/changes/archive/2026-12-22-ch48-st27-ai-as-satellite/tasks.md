# CH48 実装タスク — ST27 を AI の衛星の形に作り直し、前提から ST26 を外す

読む順: `proposal.md` → このファイル → `design.md` → `specs/satellite-platform/spec.md` → `docs/changes/CH48.md`（依頼の逐語・壊してはいけないもの・完了の判定）。

軽い路（`lane.json` の `reason: same`）。文書と正典の直し（旧要件の置き換えの印・ST27 の Story・INDEX・申し送り）は上流で済ませてある。
下流でするのは、正典に足す 2 つの要求の Scenario を**いまの振る舞いのまま**試験で固定することと、文書の整合を確かめることだけ。
実装の後に、実際の diff が振る舞いの契約に触れていないことを機械が見る（触れると通常の路へ昇格する）。

## Global Constraints

- **本番のコードを変えない。** この change の Scenario は、いまのサーバがすでにそう振る舞っていることを固定する。試験が落ちたら、本番のコードを直さずに止め、
  落ちた Scenario と応答を報告する（いまの振る舞いが正典と違う = 前提が崩れた。軽い路の外）
- **触ってよいのは** `crates/server/src/ch48_ai_satellite_tests.rs`（新規）・`crates/server/src/lib.rs`（試験のモジュールの宣言 `#[cfg(test)]` と `mod ch48_ai_satellite_tests;` の 2 行だけ。ほかの `*_tests` と同じ形）・
  `crates/server/src/st45_read_tests.rs`（試験の補助 `World::builtin` などを `pub(crate)` にするだけ。中身と既存の試験は変えない）・
  `openspec/changes/ch48-st27-ai-as-satellite/**`・`docs/changes/CH48.md` だけ（グラフが置く `docs/briefs/CH48*` と `.superpowers/` は数えない）
- **触らない**: `docs/openapi.json`・`docs/satellite-api/**`（衛星向けの契約 v1）・`crates/server/src/bin/openapi.rs`・`migrations/**`・ほかの本番のコード・`openspec/specs/**`（正典は archive で足される）
- **試験には `// Scenario: <名前>` の印を置く。** 名前は `specs/satellite-platform/spec.md` の `#### Scenario:` と一字一句合わせる。この change で印を置く Scenario は 6 本
  （「ローカル AI は、承認された主観の記録を衛星向けの API から読める」「「出さない」の印を付けた記録は、外部 AI にも返らない」「AI の衛星が読んだ記録は、ほかの衛星と同じ台帳に残る」
  「内部の API の契約にも衛星向けの契約にも、MCP のエンドポイントは無い」「AI の資格情報で MCP の URL パスを呼んでも、記録は返らない」「衛星向けの契約に、語で探すエンドポイントは無い」）
- 試験の関数名は `ch48_` で始める（検証が名前で数える）
- AI の資格情報は、最初から登録された衛星（`ashiato.ai-external`・`ashiato.ai-local`）の行に試験の中で発行する（`st45_read_tests.rs` の `World::builtin` と同じやり方）。新しい衛星を作って AI の代わりにしない
- 「出さない」の印は、正典 `data-sensitivity`「記録 1 件に「衛星に出さない」の印を付ける API がある」のエンドポイントか、`st45_withhold_tests.rs` と同じやり方で付ける
- 一時ファイルは `"$TMPDIR"`（`verify-run` が検証ごとに渡す空のフォルダ）に置き、`/tmp` の固定名に書かない

## Task 1: AI の衛星が読む形と、本体に AI の API が無いことを試験で固定する

- [x] 1.1 `crates/server/src/ch48_ai_satellite_tests.rs` を置き、`lib.rs` に `#[cfg(test)]` と `mod ch48_ai_satellite_tests;` の 2 行を足す。
  DB を使う 4 本（主観を読む・印の記録が返らない・台帳に残る・MCP の URL パスを呼ぶ）は `st45_read_tests.rs` の `World` と同じく使い捨ての DB でサーバの router に投げる。
  「AI の衛星が読んだ記録は、ほかの衛星と同じ台帳に残る」は、`core.satellite_read_request` に増えた 1 行の `satellite_id`（ローカル AI）・`credential_id`（発行した資格情報）・`endpoint`（`/satellite/v1/records`）・種類（`location`）・`result`（`ok`）・`returned`（2）と、`core.satellite_read_record` がそのリクエストの行を指して 2 行増え、返した 2 件の記録の識別子を持つことを見る。
  「AI の資格情報で MCP の URL パスを呼んでも、記録は返らない」は、4 つのリクエスト（`GET /mcp`・`POST /mcp`・`GET /satellite/v1/mcp`・`POST /satellite/v1/mcp`）のそれぞれで、
  状態が 2xx でないこと・本文に置いた記録の識別子を含まないこと・`core.satellite_read_record` の行の数がリクエストの前と同じことを見る。
  契約を読む 2 本（MCP のエンドポイントが無い・語で探すエンドポイントが無い）は、リポジトリの `docs/openapi.json` と `docs/satellite-api/v1/openapi.json` を読み、
  パス（大文字と小文字を区別しない `mcp`・`search`）とクエリパラメータの名前（`q`・`query`・`search`・`text`・`word`）を見る。どちらの契約も `paths` が 1 つ以上あることも確かめる（読めずに空で通らないように）。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch48_ && test "$(cargo test -p ashiato-server ch48_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0
- [x] 1.2 衛星の読み出しの API と台帳の既存の試験が今のまま通ることを確かめる（`World::builtin` などを `pub(crate)` にしただけで、ほかは変えていない）。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_ && test "$(cargo test -p ashiato-server st45_ -- --list 2>/dev/null | grep -c ": test$")" -ge 40'` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_read_ && test "$(cargo test -p ashiato-server st45_read_ -- --list 2>/dev/null | grep -c ": test$")" -ge 21'` rc=0
- [x] 1.3 この change の 6 本の Scenario に試験の印があることを、Scenario の照合で確かめる。
  検証: `python3 scripts/check_scenarios.py . ch48-st27-ai-as-satellite` rc=0

## Task 2: 文書と正典の整合を確かめる

- [x] 2.1 ST27 の requires が `[ST45]` だけになり、INDEX の ST27 の題が `stories.json` と同じで、ST36 の requires が `[ST26]` のままで、`docs/stories/` が `stories.json` から作り直したものと一致することを確かめる。
  検証: `bash -c 'python3 -c "import json;d={s[\"id\"]:s for s in json.load(open(\"docs/stories/stories.json\",encoding=\"utf-8\"))};assert d[\"ST27\"][\"requires\"]==[\"ST45\"],d[\"ST27\"][\"requires\"];assert d[\"ST36\"][\"requires\"]==[\"ST26\"],d[\"ST36\"][\"requires\"];assert (\"| [ST27](ST27.md) | %s |\" % d[\"ST27\"][\"title\"]) in open(\"docs/stories/INDEX.md\",encoding=\"utf-8\").read(),\"INDEX の ST27 の題が stories.json と違う\"" && grep -qF "| ST45 | 4, 15, 26 |" docs/stories/INDEX.md && grep -q "^requires: \[ST45\]$" docs/stories/ST27.md && d="${TMPDIR:?}/ch48-regen" && mkdir -p "$d/docs" "$d/tools" && cp -r docs/stories docs/requirements.md "$d/docs/" && cp tools/lanes.json "$d/tools/" && python3 scripts/make_story.py "$d" docs/stories/stories.json >/dev/null && diff -r docs/stories "$d/docs/stories"'` rc=0
- [x] 2.2 旧要件の FR-58・FR-59・FR-60 に CH48 の置き換えの印があり、要件と Story の鎖・整合の確認・正典の検査が通ることを確かめる。
  検証: `bash -c 'test "$(grep -c "→ CH48（2026-12-20）で FR-5[89]\|→ CH48（2026-12-20）で FR-60" docs/requirements.md)" -eq 3 && python3 scripts/check_chain.py . && openspec validate ch48-st27-ai-as-satellite --strict && python3 scripts/spec_merge.py dropped openspec/changes/ch48-st27-ai-as-satellite'` rc=0
- [x] 2.3 触ったファイルが Global Constraints の中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る。上流で直した文書は base からの差に入る）。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(crates/server/src/ch48_ai_satellite_tests\.rs|crates/server/src/lib\.rs|crates/server/src/st45_read_tests\.rs|openspec/changes/ch48-st27-ai-as-satellite/|docs/changes/CH48\.md|docs/requirements\.md|docs/stories/(stories\.json|ST27\.md|INDEX\.md)|docs/handoff/ST27\.md|docs/audit/2026-12-20-ch48-fr59-fr60-consistency\.md|docs/briefs/CH48|\.superpowers/|$)"'` rc=0
- [x] 2.4 `lib.rs` の差が試験のモジュールの宣言（`#[cfg(test)]` と `mod ch48_ai_satellite_tests;` の 2 行。説明のコメント `///` は足してよい）だけで、`st45_read_tests.rs` の差が `pub(crate)` を付けただけであることを確かめる。
  検証: `python3 -c 'import re,subprocess as s;b=s.run(["git","merge-base","origin/main","HEAD"],capture_output=True,text=True,check=True).stdout.strip();df=lambda f:[l for l in s.run(["git","diff","-U0",b,"--",f],capture_output=True,text=True,check=True).stdout.splitlines() if l[:1] in "+-" and l[:3] not in ("+++","---")];L=df("crates/server/src/lib.rs");assert not [l for l in L if l.startswith("-")],"lib.rs の行を消した: %s" % L;A=[l[1:].strip() for l in L];assert "mod ch48_ai_satellite_tests;" in A,"宣言が無い: %s" % A;assert all(a in ("#[cfg(test)]","mod ch48_ai_satellite_tests;") or a.startswith("///") for a in A),"宣言の外の差: %s" % A;T=df("crates/server/src/st45_read_tests.rs");n=lambda l:re.sub(r"\bpub\(crate\) ","",l[1:]).strip();assert sorted(n(l) for l in T if l.startswith("-"))==sorted(n(l) for l in T if l.startswith("+")),"pub(crate) の外の差: %s" % T'` rc=0
