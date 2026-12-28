# 仕様レビュー — ch48-st27-ai-as-satellite（CH48。軽い路 `same`）

- 見た版: `docs/ch48-upstream` の HEAD `4ce785b26`（作業木は clean）
- 読んだもの: proposal / design / tasks / specs/satellite-platform/spec.md / deep.md / lane.json / lane-verdict.json、
  `docs/changes/CH48.md`、`docs/stories/ST27.md`・`stories.json`・`INDEX.md`、`docs/requirements.md` の CH48 の印、
  `docs/handoff/ST27.md` の CH48 の節、`docs/audit/2026-12-20-ch48-fr59-fr60-consistency.md`、
  `crates/server/src/`（`lib.rs`・`web_assets.rs`・`satellite_api.rs`・`approvals.rs`・`st45_read_tests.rs`・`st45_withhold_tests.rs`）、
  `docs/openapi.json`・`docs/satellite-api/v1/openapi.json`、`migrations/202612031200_satellite_kinds.sql`、`scripts/lanes.py`・`tools/lanes.json`

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch48-st27-ai-as-satellite --strict` | `Change 'ch48-st27-ai-as-satellite' is valid`（rc=0） |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109 の SHALL 2 つ。この change と無関係）rc=0 |
| `python3 scripts/check_scenarios.py . ch48-st27-ai-as-satellite` | `scenarios: FAIL (担保なし 6 件 / 名無しの確認待ち 0 件)` rc=1。担保なしはこの change の 6 本だけ（試験は未着手で期待どおり）。ほかの FAIL は無い |
| `python3 scripts/review_triage.py . ch48-st27-ai-as-satellite` | `triage: OK`（指摘 0 件）rc=0 |
| `python3 scripts/spec_overlap.py candidates . ch48-st27-ai-as-satellite` | `[]`（候補 0 件）rc=0 |
| `python3 scripts/evidence.py lint openspec/changes/ch48-st27-ai-as-satellite` | `[OK] 検証コマンド` rc=0 |
| `python3 scripts/spec_merge.py dropped openspec/changes/ch48-st27-ai-as-satellite` | `{"ok": true, "dropped": []}` rc=0 |
| `python3 scripts/wording.py <spec.md> <design.md>` | spec.md:6「宣言の口」・design.md:30「MCP の口」の 2 件。どちらも正典の要求名・旧要件 FR-58 の逐語の引用なので指摘しない |

tasks の検証を、空のフォルダを `TMPDIR` にして今の木で走らせた結果:

| 項目 | 結果 |
|---|---|
| 2.1 | rc=0（requires・INDEX の requires の列・ST27.md・作り直しとの `diff -r` が一致） |
| 2.2 | rc=0（CH48 の印の数 3・check_chain・validate・dropped） |
| 2.3 | rc=0 |
| 2.4 | rc=0（今は lib.rs に差が無いので通るだけ。下の R1 のとおり、1.1 をしたあとは通らない） |

契約とコードで確かめた Scenario の前提（6 本とも今のサーバ・契約でそのまま通る見込み）:

- 衛星向けの契約 v1（`info.version` 1.3）のパスは `/satellite/v1/{me,declaration,records,stay-places,place-periods}` の 5 つ。クエリパラメータは `kind`・`from`・`to`・`cursor` だけ。内部の契約（51 パス）にも `mcp`・`search` を含むパス、`q`・`query`・`search`・`text`・`word` のクエリパラメータは無い（python で `paths` と path / operation の `parameters`（`$ref` を解いて）を全部見た）
- `GET|POST /mcp` は `lib.rs:5254` の `web_assets::fallback` に落ち、資産の表に無い道は 404（`web_assets.rs:49-56`）。`/satellite/v1/mcp` は `lib.rs:5425` の `satellite_api::unmatched` が 404（`satellite_api.rs:158-167`）
- 最初の承認: 外部 AI は `location` を持ち、ローカル AI は `subjective`・`location` を持つ（`migrations/202612031200_satellite_kinds.sql:257-266`）。`subjective` は衛星向けの API で読める種類（`st45_fields_tests.rs:193`・`st45_erased_tests.rs:236`）
- 「出さない」の印は `core.event.withheld_at` / `withheld_by` で付けられ、印のある記録は返らない（`st45_withhold_tests.rs:13-21,81-93`）
- `crates/server/src` に MCP を扱うコードは無い（`grep -rli mcp` は `export_file_tests.rs` の base64 の偶然の並びだけ）

## R1. tasks 2.4 の検証は、1.1 が求める lib.rs の 1 行を足すと必ず落ちる
- 成果物: openspec/changes/ch48-st27-ai-as-satellite/tasks.md
- 根拠: tasks.md:27「`lib.rs` に `#[cfg(test)] mod ch48_ai_satellite_tests;` を 1 行足す」、tasks.md:49 の 2.4 は lib.rs の差の追加行が「1 行だけで、`\+mod ch48_ai_satellite_tests;` に `grep -x` で一致する」ことを求める。lib.rs の既存の宣言はどれも `#[cfg(test)]` と `mod …;` の 2 行（`crates/server/src/lib.rs:26-33`。1 行の形 `^#\[cfg(test)\] mod` は 0 件で、rustfmt も 2 行に直す）。
  使い捨ての worktree で `mod ch30_tests;` の後に `#[cfg(test)]` / `mod ch48_ai_satellite_tests;` の 2 行を足し、2.4 の lib.rs の部分を走らせると、差は `+mod ch48_ai_satellite_tests;` と `+#[cfg(test)]` の 2 行になり rc=1。1 行の形（`+#[cfg(test)] mod ch48_ai_satellite_tests;`）でも `grep -qxE "\+mod ch48_ai_satellite_tests;"` に一致しないので落ちる
- kind: technical
- 提案: 2.4 の lib.rs の検査を「追加行がちょうど `+#[cfg(test)]` と `+mod ch48_ai_satellite_tests;` の 2 行で、削除行が 0」に直し、1.1 と Global Constraints の「1 行」を「`#[cfg(test)]` と `mod …;` の 2 行（ほかの `*_tests` と同じ形）」に揃える
- 処置: fixed 2.4 —— 原因は、python の検査に書き換えた編集が適用されていなかったこと（同じコマンドが安全確認で止まり、tasks.md に古い bash の版が残った）。2.4 を、削除行が 0・追加行は `#[cfg(test)]`・`mod ch48_ai_satellite_tests;`・`///` だけ、という python の検査に直し、Global Constraints と 1.1 の「1 行」を「2 行」に揃えた。宣言を足した木で rc=0、足す前の木で rc=1（宣言が無い）を確かめた

## R2. INDEX の ST27 の題が、stories.json・ST27.md の題と違う（「衛星向けの口から」）
- 成果物: docs/stories/INDEX.md
- 根拠: `docs/stories/INDEX.md:51`「AI（外部 AI・ローカル AI の 2 つの衛星）が、衛星向けの口から記録を読んで問いに答える」。`docs/stories/stories.json:631` と `docs/stories/ST27.md:2,11`「…が、衛星向けの API から記録を読んで問いに答える」。
  `docs/changes/CH48.md:58`（完了の判定）「`docs/stories/ST27.md` と `docs/stories/INDEX.md` の ST27 が新しい題…を持ち」。tasks 2.1 は INDEX の requires の列（`| ST45 | 4, 15, 26 |`）しか見ないので、題の食い違いは通る（今の木で 2.1 は rc=0）。
  監査の C9 が書いた用語の置き換え（「口」→ API）が INDEX の行にだけ届いていない。「口」は API 全体かエンドポイントかが読めない言い換えでもある（観点 8）
- kind: technical
- 提案: INDEX:51 の題を stories.json と同じ字面に直す。2.1 に `grep -qF "| [ST27](ST27.md) | <stories.json の題> |" docs/stories/INDEX.md` 相当（題を stories.json から読んで照らす）を足す
- 処置: fixed 2.1 —— INDEX の ST27 の題を stories.json の題に揃え、2.1 に INDEX の題を stories.json の題で照らす assert を足した（今の木で rc=0）

## R3. design D2・proposal は旧要件の印を「3 か所 / 3 行」と書くが、実際は 6 か所に置いた
- 成果物: openspec/changes/ch48-st27-ai-as-satellite/design.md
- 根拠: design.md:25「D2. 旧要件には置き換えの印を 3 か所に置く」（FR-59・FR-60・FR-58 の ★ だけを挙げる）、proposal.md:27「…に、CH48 で正典へ置き換えた印を 1 行ずつ置く」・proposal.md:50「`docs/requirements.md`（置き換えの印 3 行）」。
  `git diff origin/main...HEAD -- docs/requirements.md` の追加は 6 行: §2 の記号の表の後（A-01・P-xx。requirements.md:113）・FR-58 の ★（:902）・FR-59（:910）・FR-60（:915）・FR-77 の ★（:950）・NFR-14（:1654）。増えた 3 か所は監査 C1 の処置（commit 4ce785b26）で、design・proposal に戻っていない。
  印そのものは `docs/requirements.md` 冒頭の決まり（ID を名指し、本文を書き換えない。一部だけならどの文かを名指す）に合っていて、新しい FR・★ の追記・本文の書き換えは無い（凍結の後の新しい約束は無い）。A-01・P-xx の印は表の行の中に字下げ行を置けないので表の直後に置いており、名指しで項目が分かるので問題にしない
- kind: technical
- 提案: D2 に A-01・P-xx・FR-77 の ★・NFR-14 の 3 か所と理由（監査 C1）を足し、proposal の「3 行」を 6 行に直す（2.2 の数え方は FR-58/59/60 だけを数えるので、そのままでよい）
- 処置: fixed D2 —— D2 を「6 か所」にし、監査 C1 で足した 3 か所と理由・NFR-14 は読み方だけを置き換えることを書いた。proposal の What Changes と Impact も 6 行に直した

## R4. Requirement「外部 AI とローカル AI は、…」の本文が言う「同じ欄の抜き取り」「消した記録の扱い」と、もう一方の要求の「AI に記録を渡すのは衛星向けの API から読む形だけ」に、Scenario が無い
- 成果物: openspec/changes/ch48-st27-ai-as-satellite/specs/satellite-platform/spec.md
- 根拠: spec.md:5「同じ「出さない」の印と消した記録の扱い…・同じ欄の抜き取り・同じ読んだ記録の台帳」、spec.md:32「AI に記録を渡すのは、本体の外の AI の衛星が衛星向けの API から読む形だけにする」。この change の Scenario 6 本は、承認（主観を読む）・印・台帳・契約の 2 本・MCP の URL パスだけで、AI の資格情報で消した記録が返らないこと・欄が抜き取られること・内部の API（たとえば主観の内部の API）を AI の資格情報で読めないことを言う Scenario は無い。
  既存の試験 `st45_read_satellite_credential_cannot_reach_internal_subjective_api`（`st45_read_tests.rs:719`）は一般の衛星の資格情報で見ており、AI の資格情報では見ていない
- kind: technical
- 提案: どれか 1 つ（たとえば「外部 AI の資格情報では主観の内部の API は通らない」）を Scenario にするか、本文の注記に「欄の抜き取り・消した記録は `data-sensitivity` の Scenario が衛星すべてに課しており、AI の資格情報で別に固定しない」と書いて、Scenario の無い主張であることを明示する
- 処置: fixed D1 —— 1 本目の要求の注記に、欄の抜き取りと消した記録は data-sensitivity の Scenario が衛星すべてに課しており、AI の資格情報では代表で固定すると書いた。2 本目の要求に、「衛星向けの API から読む形だけ」は下の 2 本と既存の Scenario「衛星の資格情報では主観の内部の API は通らない」で固定すると書いた

## R5. 「2 つの AI がほかの衛星と違うのは…だけとする」の閉じた列挙が、承認の扱いの既存の違いを全部は覆っていない
- 成果物: openspec/changes/ch48-st27-ai-as-satellite/specs/satellite-platform/spec.md
- 根拠: spec.md:6「読み出しの API・承認・台帳の扱いで 2 つの AI がほかの衛星と違うのは、最初の承認を持つこと（…）と、宣言のエンドポイントを使えないこと（…）だけとする」。
  承認の扱いには、ほかに正典の `data-sensitivity`「宣言が増えた種類だけが承認待ちになり、見送ると承認待ちから外れる」（spec.md:1230）の「`not_approved`（承認していない。最初の 2 つの AI だけ）」と、コードの `approvals.rs:614-616`（最初の 2 つの AI は読む向きだけ宣言済みとみなし、書く承認は宣言が無いとして断る）がある。
  どちらも「宣言できない」「最初の承認」から従う形ではあるが、列挙が「だけ」で閉じているので、archive の後に並べると字面では食い違って読める（監査 C3 と同じ型の残り）
- kind: technical
- 提案: 列挙の後に「（承認の一覧での状態・書く承認を持てないことなど、この 2 つから従う扱いを含む）」を足すか、「だけ」を外して「違いは …（とそこから従う扱い）に限る」と書く
- 処置: fixed D1 —— 列挙を「この 2 つから従う扱い（承認の一覧での状態 `not_approved`・書く承認を持たないこと）に限る」に直した

## R6. Scenario「AI の衛星が読んだ記録は、…台帳に残る」と「AI の資格情報で MCP の URL パスを呼んでも、…」の THEN が複数の主張を束ねている
- 成果物: openspec/changes/ch48-st27-ai-as-satellite/specs/satellite-platform/spec.md
- 根拠: spec.md:28「リクエストの行が 1 行（…）増え、返した 2 件の記録の行が増える」（リクエストの行と記録の行の 2 つ）、spec.md:48「どの応答も 2xx でなく、本文に記録の識別子を含まず、衛星の読み出しの台帳の記録の行は増えない」（3 つ × 4 リクエスト）。
  MCP の方は tasks 1.1（tasks.md:29-30）が 3 つの確かめを名指しているが、台帳の方は tasks に「記録の行が 2 行増える」を確かめるとは書かれておらず、試験がリクエストの行だけを見ても印は担保ありになる
- kind: technical
- 提案: 台帳の Scenario を「リクエストの行」と「記録の行」の 2 本に割るか、tasks 1.1 に台帳の Scenario で見るもの（`core.satellite_read_request` の 1 行の各列と、`core.satellite_read_record` が 2 行増えること）を書き足す
- 処置: fixed 1.1 —— 台帳の Scenario で見るもの（`core.satellite_read_request` の 1 行の各列と、`core.satellite_read_record` がその行を指して 2 行増え、返した記録の識別子を持つこと）を 1.1 に書き足した。MCP の URL パスの THEN は、1.1 がすでに 3 つの主張（2xx でない・本文に識別子が無い・記録の行が増えない）を 4 つのリクエストごとに見ると書いている

## R7. 軽い路の申告（deep.md・lane.json）が「コードには触れない」と言うが、tasks はサーバの `lib.rs` を変える
- 成果物: openspec/changes/ch48-st27-ai-as-satellite/deep.md
- 根拠: deep.md:7「文書と正典だけを直す change で、コード・…には触れない」、lane.json の paths に `crates/server/**`・`docs/stories/stories.json`・`docs/audit/…` が無い。tasks.md:13-14 は `crates/server/src/lib.rs`・`st45_read_tests.rs`・新しい試験のファイルを触る。
  `tools/lanes.json` の分類では `lib.rs` は `server`（`*_tests.rs` だけが `tests`）で、`scripts/lanes.py` の `is_code` は本番のコードと数える（`same` の判定は契約・移行だけを見るので外れはしないが、実装の後の席の選び方に `code_verify` が立つ）。proposal.md:54 は stories.json と試験のファイルが申告に無いことを書いているが、`lib.rs` が本番のコードに数えられることは書いていない
- kind: technical
- 提案: proposal の Impact の注記に「`lib.rs` の試験のモジュールの宣言は分類上は本番のコードに数えられ、実装の後の裏取りで code_verify の席が立つ（契約には触れないので路は外れない）」を足す。申告（lane.json）は機械の記録なので書き換えない
- 処置: fixed proposal.md —— Impact に、`lib.rs` の宣言は分類の上では本番のコードに数えられ、実装の後の裏取りで code_verify の席が立つ（契約に触れないので路は外れない）ことを書いた。申告（lane.json）は機械の記録なので書き換えない

## 観点ごとの該当なし

- 観点 1: 該当なし（確かめた範囲: 軽い路で deep.md に Q は無い。依頼の本人の決定 3 つ —— ST27 の作り直しと requires から ST26 を外す／語の検索は入れない／つなぎ方は GO で聞く —— は、stories.json・ST27.md の requires `[ST45]`、spec の「本体は AI の問い合わせの API を持たず、…」と Scenario「衛星向けの契約に、語で探すエンドポイントは無い」、ST27.md の価値の末尾に写っている。旧要件の印は R3 のとおり。数値を含む本人の決定は無い）
- 観点 3: 該当なし（確かめた範囲: design の D1〜D4 は文書と正典への写し方だけで、観測できる振る舞いを決めていない。spec に関数名・crate 名・列名は無い（列名・テーブル名は tasks にだけある）。proposal の Modified Capabilities `satellite-platform` と specs/ のディレクトリが一致。INDEX の capability 表の `ai-access` を残す理由は INDEX:162-164 と proposal:45-46 にある）
- 観点 4: R1 のほかは該当なし（確かめた範囲: 6 項目すべてにコマンドと rc=0 がある。1.2・1.3 は 1.1 の後、2.x は後の Task を前提にしない。`cargo test <名前>` 型は `-- --list` で本数を数えている。人間の確認待ちが要るものは無い）
- 観点 5: 該当なし（確かめた範囲: CH48.md の「完了の判定」はある。「壊してはいけないもの」のうち承認と印・台帳は Scenario 1〜3、契約 v1 は Scenario 4・6 と 2.3 の触らない検査、最初の承認は Scenario 1・2 の GIVEN、ST36 の requires は 2.1 が見る。範囲: 衛星向けの契約 v1 に語で探すエンドポイントを持たない SHALL は AI 以外の衛星にも及ぶが、FR-58 の ★ 2026-12-02 の本人の決定（requirements.md:898「衛星向けの契約（FR-103…）に検索の口は持たない」）にある。依頼の外の機能・利用者から見える変化は足していない）
- 観点 6: 該当なし（`spec --answers` の呼び出しではない）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: R2 のほかは該当なし（確かめた範囲: spec・design の新しい文。wording.py の 2 件は逐語の引用）
- 観点 9: 該当なし（`explain.md` が無い）
