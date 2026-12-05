# CH32 spec レビュー（ch32-keep-main-ci-runs）

## 機械の検査（2026-12-05、docs/ch32-upstream の db9ab96d9）

| コマンド | 結果 |
|---|---|
| `openspec validate ch32-keep-main-ci-runs --strict` | rc=0（valid） |
| `python3 scripts/check_chain.py .` | rc=0（chain: OK。warn 1 件は FR-109 で、この change と関係ない） |
| `python3 scripts/check_scenarios.py . ch32-keep-main-ci-runs` | rc=1。この change の 3 つの Scenario（「main への push の run は commit ごとの組に入り…」「同時実行の組の形が崩れた…」「今の CI の定義で検査が通る」）が担保なしの FAIL。検査のスクリプトがまだ無い実装前の状態なので、予想どおり（tasks 1.1 が印を出す。R6） |
| `python3 scripts/review_triage.py . ch32-keep-main-ci-runs` | rc=0（指摘 0 / 仮決め 0） |
| `python3 scripts/spec_overlap.py candidates . ch32-keep-main-ci-runs` | `[]`（0 件） |
| `python3 scripts/wording.py <change>/specs/distribution/spec.md <change>/design.md` | rc=1。spec の 7・14・19・23 行の「台本」で 4 件（R8） |

tasks の検証コマンドを、書かれたままの字面で今の木に対して走らせた（ci.yml を直す前）:
- 1.3: rc=1（`chain` の job にまだ行が無い。直す前なので期待どおり落ちる）
- 2.2: rc=1（`AssertionError: ('chain', 37, 37)`。段がまだ増えていないので期待どおり落ちる。`$TMPDIR` は verify-run が渡す）
- 2.1: rc=0（約 2 分 33 秒。今の ci.yml で通る。`$TMPDIR` に何も残さない）
- 3.1: rc=0（今の差分は予定のパスの中だけ）
- 1.1・1.2: スクリプトがまだ無いので走らせていない。1.2 のコマンド（`tools/check-ci-ch32-concurrency.sh` rc=0）は、今の ci.yml が `group: ci-${{ github.ref }}` なので D1 の字面との完全一致で落ちる。直す前に FAIL を取る順も tasks に書かれている

---

## 観点 1: deep の決定が正典に写っているか

観点 1: 該当なし（確かめた範囲: 軽い路なので `deep.md` に本人の答えは無い。代わりに申告の根拠（main への push は commit ごとの組・PR の畳みは今のまま・組を ref のままにして取り消しだけを止める形は採らない）が spec に写っているかを見た。Requirement の 5〜6・11 行と Scenario 1・2 に写っている。数値（間隔・上限）を含む決定は無い）

## 観点 2: Scenario が検証可能か

## R1. 自己試験の崩した写しに、`cancel-in-progress` だけを崩したものが無い。検査が取り消しの設定を見なくても緑になる
- 成果物: openspec/changes/ch32-keep-main-ci-runs/tasks.md（1.1）・openspec/changes/ch32-keep-main-ci-runs/specs/distribution/spec.md（Scenario「同時実行の組の形が崩れた CI の定義では、検査が落ちる」）
- 根拠: tasks.md:27 の 5 つの写しのうち、`cancel-in-progress` を変える `ref-no-cancel` は group も `ci-${{ github.ref }}` に戻している。tasks.md:24 の検査は group を D1 の字面と完全一致で比べるので、この写しは group の不一致だけで落ちる。`cancel-in-progress` の比べを実装し忘れても、5 つの写しはどれも落ち、自己試験は rc=0 になる。D1 の group のまま `cancel-in-progress: false` にした ci.yml は、PR の run を後の push で取り消さなくなる。これは CH32.md:27 の「壊してはいけないもの」（PR の CI の畳み）を崩すが、検査はそれを捕まえられない
- kind: technical
- 提案: 崩した写しに `d1-no-cancel`（D1 の group のまま `cancel-in-progress: false`）を足し、Scenario の列挙と CH32.md の完了の判定 1 にも書き足す。`ref-no-cancel` は残してよい（今は group の不一致で落ちることも、書いておくと読み違えない）
- 処置: fixed 1.1 （に `d1-no-cancel` を足し、(ii) で `cancel-in-progress` を group と別に比べる）・specs/distribution/spec.md（崩した写しの列挙）・docs/changes/CH32.md（完了の判定 1）

## R2. Scenario 1 が 4 つの主張を 1 つにまとめていて、しかも THEN と検査の比べ方が違う
- 成果物: openspec/changes/ch32-keep-main-ci-runs/specs/distribution/spec.md
- 根拠: spec.md:15-16 は 1 つの Scenario に 4 つの主張を持つ。(a) main への push の組の名前は commit の SHA を含む、(b) PR の組の名前は `ci-` に ref を続けたもの、(c) 走っている run を取り消す設定は今のまま、(d) どの job も自分の組を持たない。また THEN は「SHA を含む名前」と式を評価した後の名前を言うが、検査は式を評価せず、字面の完全一致で比べる（design.md:23）。その字面は design D1 にしか無く、`openspec archive` の後は正典に残らない。結果として、正典の Scenario を満たす別の字面（例: `format('ci-main-{0}', github.sha)`）を検査は落とし、正典は検査がそれを落とす理由を持たない
- kind: technical
- 提案: (a)・(b)+(c)・(d) を別の Scenario に分ける（R1 の写しと 1 対 1 で対応させる）。検査が比べる字面そのものを Scenario の THEN に書く（`` `${{ github.event_name == 'push' && format('ci-push-{0}', github.sha) || format('ci-{0}', github.ref) }}` と一致する ``）。そのうえで、push と PR でそれぞれどんな名前になるかを補足に書く
- 処置: fixed specs/distribution/spec.md （Scenario を 4 つに分け、検査が比べる字面を THEN に書き、push と PR での名前を AND に書いた）

## R3. Requirement の「待たせもしない」と、実際に取り消されないことは、Scenario が言っていない
- 成果物: openspec/changes/ch32-keep-main-ci-runs/specs/distribution/spec.md・openspec/changes/ch32-keep-main-ci-runs/tasks.md（4.1）
- 根拠: spec.md:5 は「後の main への push で取り消さず、待たせもしない」と言う。しかし 3 つの Scenario はどれも CI の定義の字面だけを見る。走った run の振る舞いは premises P2（公式文書）と tasks 4.1 (1) に頼っている。その 4.1 (1) も「`cancelled` でなく最後まで走ったか」しか聞かず、後の run が前の run の終わりを待たずに始まったか（待たせない）を聞いていない。4.1 はどの Scenario にも結び付いていないので、`check_scenarios.py` の「人間の確認待ち」にも出ない
- kind: technical
- 提案: 「main に続けて 2 つの push が来ると、前の run は取り消されず、後の run はそれを待たずに始まる」という Scenario を足し、人間の確認待ち（4.1 (1)）で担保する。4.1 (1) には「後の run の開始時刻が、前の run の終了時刻より前か」を足す
- 処置: fixed specs/distribution/spec.md （Requirement を「commit ごとに別の組に入れる」に書き直し、実際に取り消されず待たされないことは CI の定義から確かめられず merge の後に見ると書いた）・tasks.md 4.1 (1)（後の run が前の run を待たずに始まったかを足した）・docs/changes/CH32.md（完了の判定 6）。GitHub の上の振る舞いは機械が再現できない物理（check_scenarios の物理の型）にも当たらないので Scenario にはせず、確認バッチの問いで見る

## 観点 3: 置き場の誤り

## R4. 「CI が毎回この検査を走らせる」が tasks と完了の判定にしか無く、archive の後に正典から消える
- 成果物: openspec/changes/ch32-keep-main-ci-runs/specs/distribution/spec.md
- 根拠: spec.md:7 は「CI の定義のこの形を、検査の台本で確かめる」と言うが、その検査を CI が走らせることは言っていない。CI から呼ぶことは tasks.md:15・34-35（1.3）と CH32.md:36（完了の判定 3）、proposal.md:18 にしか無い。配線そのものを固定した前例が、正典（test-hygiene）の Scenario と既存の検査にある（openspec/specs/test-hygiene/spec.md:106 の Scenario「CI の試験の段は、残りを測る台本から走る」、tools/check-test-db-killed.sh:300-302 の検査「ci.yml の rust job に --self-test の - run: 行がある」）
- kind: technical
- 提案: 「CI の定義を読むと、毎回走る job（`chain`）が形の検査とその自己試験を呼ぶ」という Scenario を足し、印は 1.3 の検査か、検査のスクリプトに置く
- 処置: fixed specs/distribution/spec.md （Scenario「毎回走る job が、形の検査とその自己試験を呼ぶ」）・tasks.md 1.1（検査の (iv) と崩した写し `no-chain-call`）

観点 3 のほかの項目: 該当なし（確かめた範囲: design の D1〜D3 で観測できる振る舞いを言っているのは D1 の組の分け方と job の組の禁止だけで、どちらも spec にある。D3 の費用は既存の正典「main への push の CI は、前に成功した main の run からの差分で出し分ける」から出る結果で、新しい振る舞いではない。spec に関数名・スクリプトの名前・列の名前は無い（`ci-` は組の名前の字面）。proposal の Capabilities（distribution）と specs/ のディレクトリ、CH32.md の `capability: [distribution]` は一致する。change は INDEX.md の capability 表に載らない）

## 観点 4: tasks が検証を持つか

## R5. 2.2 は段の数しか比べず、完了の判定 4 の「base と同じ」を確かめていない
- 成果物: openspec/changes/ch32-keep-main-ci-runs/tasks.md（2.2）
- 根拠: CH32.md:37（完了の判定 4）は「ci.yml は `group` の行と `chain` の 1 段のほかは base と同じ」と言い、tasks.md:16 は「ほかの段・段の順は変えない」と言う。2.2 の検証（tasks.md:42-52）が比べるのは、`on`・`permissions`・job の名前の並び・各 job の段の数・`steps` 以外の job のキーだけ。どの job のどの段の `run` を書き換えても、段の数が同じなら rc=0 になる。最上位のキーも `on`・`permissions` しか見ないので、`name` を変えた場合や最上位のキーを足した場合も通る。1.3 は `chain` に行がちょうど 1 つあることは見るが、`check-version.sh` の直後かどうかは見ない
- kind: technical
- 提案: 2.2 で段の中身を比べる。`chain` 以外の job は `a[k]==b[k]` とし、`chain` は b の `steps` から足した 1 段を除いたものが a の `steps` と等しく、かつその 1 段が `./tools/check-version.sh` の段の直後にあることを見る。最上位は `concurrency` を除いたキーの集合と値を比べる
- 処置: fixed 2.2 （最上位のキー・chain 以外の job の全部・chain の足した 1 段の位置まで比べる。直す前の木で落ち、直した写しで通り、chain や他の job の段を崩すと落ちることを手で確かめた）

## R6. 3 つの Scenario の印をどちらの動き方で出すかが決まっていない
- 成果物: openspec/changes/ch32-keep-main-ci-runs/tasks.md（1.1）
- 根拠: tasks.md:28 は「各 Scenario の前に `echo "== Scenario: <名前>"` を出す」とだけ言う。Scenario「今の CI の定義で検査が通る」は本物の ci.yml を読む引数なしの動き方が担保し、ほかの 2 つは `--self-test` が担保する。しかし印をどちらの動き方で出すかは書かれていない。`check_scenarios.py` は今、3 件とも担保なしで FAIL する（実装前なので予想どおり）。字面だけの印なら、どちらの動き方で出しても FAIL は消える。そのため、引数なしの動き方が実際に本物の ci.yml を通したことと、印が結び付かない
- kind: technical
- 提案: 1.1 に「`今の CI の定義で検査が通る` の印は引数なしの動き方で出し、残りの 2 つは `--self-test` で出す」と書く
- 処置: fixed 1.1 （4 つの形の Scenario と「repo の CI の定義で検査が通る」は引数なしで、「崩れた CI の定義では落ちる」は `--self-test` で印を出す）

観点 4 のほかの項目: 依存の順は 1.1 → 1.2（直す前の FAIL → 直す → PASS）→ 1.3 → 2.x → 3.1 で正しい。人間の確認待ち（4.1）は「merge の後に main で見る」と書かれている。1.1 の自己試験は、良い写しを自分で作るので、本物の ci.yml を直す前でも通る。YAML を読む `python3 -c 'import yaml'` は、`chain` の job で `tools/release/windows-build-key.sh --check-workflow`（ci.yml:925）がすでに使っている前例があり、ubuntu-24.04 で何も足さずに走る

## 観点 5: change の判定が依頼と合っているか

## R7. D2 の「(2) は正典を書き換える」の根拠は、Requirement の IF の文だけでなく、既存の Scenario も挙げられる
- 成果物: openspec/changes/ch32-keep-main-ci-runs/design.md（D2）
- 根拠: 正典 openspec/specs/distribution/spec.md:4014-4017 の Scenario「番号の印が無い木では、文書だけの merge に番号を付けない」を自己試験で再現する木（tools/release/version.sh:255-259 の `nt_new`）は、最初の commit に `crates/server/src/lib.rs`（製品）を持ち、それに番号は付いていない。依頼の (2)「番号の付いていない製品の変更が first-parent の上に残っていれば…番号を付ける」を入れると、この Scenario の答えが「付けない」から「付ける」へ反転する。D2 の「(2) は MODIFIED になる」は正しく、その根拠はこの Scenario でも示せる。依頼の試験（文書だけの commit に番号が付く）は、この Scenario と逆のことを言っている
- kind: technical
- 提案: D2 の「(2) を選ばない理由」に、この Scenario が反転することを 1 行足す。依頼の試験を書かない理由（CH32.md:23）にも「正典の Scenario と逆を言う」を添えると、確認バッチで本人が読み違えない
- 処置: fixed design.md D2・docs/changes/CH32.md（何を 3.）

観点 5 のほかの項目（確かめた範囲）:
- 完了の判定（CH32.md:32-39）は書かれていて、design・specs・tasks と合っている。空ではない
- 壊してはいけないもの: PR の畳みは Scenario 1 にある（ただし R1 の穴がある）。番号付けの振る舞いと `prev` の段は、既存の正典の Scenario と 2.1 の `check-guards.sh workflows` が固定する。tools/release と number.yml に触れないことは 3.1 が固定する
- 依頼の範囲: (1) だけを選び、(2) と version.sh の試験はしない。依頼の逐語には「どちらか一方で十分なら最小の方を選び、理由を書く」「本人の判断は要らない」とあり、理由は D2・lane.json・CH32.md に書かれている。(1) だけでは version.sh が変わらないので、依頼の試験（直す前に落ち、直した後に通る）は形として満たせない。書かない判断は依頼の範囲の中にある
- D2「(1) だけで届く」の裏付け: `gh run list`（読むだけ）で main の push の ci の run 100 本を見て、first-parent の親との差分を `changes.sh code` で分けた。number.yml が入った 2026-11-23 より後、製品に触れる commit の run は全部 `cancelled` だった（5ebfc81f1・f6acc0a2e・6a7977a17 など）。number の run が success になった 11 本の head は、全部が文書だけの commit だった。成功した製品の commit に印が無い例は無く、P3 と D2 の見立てに反する実例は無い。fe6369e00 の ci の run は 2026-12-05 04:35 に作られ、今も `in_progress` のまま（走らせ直しか止まりかは分からない）。これが成功すれば、この change の merge より前に最初の番号が付きうる。その場合も D2 は崩れない
- D1 の式の評価: `github.event_name == 'push' && format('ci-push-{0}', github.sha) || format('ci-{0}', github.ref)` は、push のとき `ci-push-<SHA>` になる（`format` は空でない文字列を返すので、`||` の右へは落ちない）。`pull_request` のとき `ci-refs/pull/<番号>/merge` になり、今の組と同じになる。`on` は `push: { branches: [main] }` と `pull_request` だけなので、PR の枝への push はそもそも run を起こさない。PR の畳み（同じ PR の後の同期で前の run を取り消す）は変わらない。今の形でも、main への push（`ci-refs/heads/main`）と PR（`ci-refs/pull/N/merge`）は別の組なので、push と PR の run を互いに畳んではいなかった。ci.yml:5 の注記「同じ commit で push と pull_request が両方走らないよう…畳む」は今も実態と合っていないが、この change で悪くはならない。YAML としては、D1 の字面を `yaml.safe_load` で読むと、期待どおりの文字列 1 つと `cancel-in-progress: True` になることを確かめた。GitHub 上での実際の評価は 4.1 でしか見えない
- 順の入れ替わり: main の run が取り消されなくなると、run が終わる順が入れ替わりうる。version.sh の「前の番号の commit の子孫でない commit には付けない」（version.sh:200）と first-parent の親との差分で、どちらの順で終わっても製品の commit の中身は番号に入る（印が無いとき、製品 X → 文書 Y の順で Y が先に終われば、Y には付かず、X に付く。印があるとき Y が先に終われば Y に付き、X には付かない）
- 正典の既存の文との矛盾: 正典の「取り消された run」を前提にした文（distribution spec.md:3964・3985・3995・4190・4215・4217）は、手で止めた run などの仮定として今も成り立つ。「main の run は後の push で取り消される」ことを当てにした文は無い。新しい 3 つの Scenario の名前は、正典の既存の名前と重ならない

## 観点 6: 答えが写ったか

観点 6: 該当なし（呼び出し元は `--answers` ではない。軽い路で問いが無い）

## 観点 7: 走っている change との前提関係

観点 7: 該当なし（spec_overlap.py candidates が 0 件）。手でも見た。`ch21-trial-use-before-verify` は distribution の delta を持つが、MODIFIED するのは「更新を確かめる問い合わせは、版の一覧を取る決まった形だけを配布元へ送る」で、この change の Requirement とは別。ci.yml で ch21 が触るのは `rust` の job の段で、この change は workflow の単位の `concurrency` と `chain` の段だけを触るので、触る行も別（proposal.md:43 のとおり）。`ch29-create-default-dirs` は specs を持たず、`st45-satellite-read-gate` は data-sensitivity・satellite-platform だけを持つ。`origin/docs/ch30-upstream`・`origin/docs/ch31-upstream` は、走っている change を新しく足していない

## 観点 8: 文

## R8. spec の新しい文が「台本」と書いている（wording.py の 4 件）
- 成果物: openspec/changes/ch32-keep-main-ci-runs/specs/distribution/spec.md
- 根拠: `python3 scripts/wording.py …` が spec.md:7・14・19・23 の「台本」を「スクリプト」に直せと出す。同じ capability の正典も「確かめの台本」をよく使う（例 spec.md:3956）が、新しく書く文は原則に合わせる
- kind: technical
- 提案: 「検査の台本」を「検査のスクリプト」に直す（重大度は低）
- 処置: fixed specs/distribution/spec.md （「検査のスクリプト」に）

## R9. spec の「今の」「この change の後の」は、archive の後に指す先が変わる
- 成果物: openspec/changes/ch32-keep-main-ci-runs/specs/distribution/spec.md
- 根拠: spec.md:6「PR の CI の run は今のまま」、:15「今と同じ `ci-` に ref を続けた名前」「取り消す設定は今のまま」、:19「組を ref だけに戻す（今の形）」、:22 の Scenario 名「今の CI の定義で検査が通る」、:23「この change の後の `.github/workflows/ci.yml`」。archive で正典に入ると、「今」は読む時点を指すことになり、「この change」は正典の中で指す先を持たない。「今と同じ」は、その時点の ci.yml と自分自身を比べる文になり、何も言わなくなる
- kind: technical
- 提案: 「今の」を値に置き換える（「`cancel-in-progress: true`」「`ci-${{ github.ref }}` の形」）。Scenario 3 は「repo の `.github/workflows/ci.yml` を読むと、検査は終了コード 0 で終わる」とする（重大度は低）
- 処置: fixed specs/distribution/spec.md （「今の」を値に置き換え、Scenario 名を「repo の CI の定義で検査が通る」に）

## 費用（design D3）

## R10. D3 の費用の前提（Actions の月の分の枠）は今の repo に当たらない。増えるのは、続けて来た push の run がすべて最後まで走る分で、その本数は 2 本の並びより多い
- 成果物: openspec/changes/ch32-keep-main-ci-runs/design.md（D3）・openspec/changes/ch32-keep-main-ci-runs/proposal.md:39-41
- 根拠:
  - (a) 枠の前提が古い。`gh repo view --json visibility` は `PUBLIC` を返す。main の run 47157846134（6b9c6e377）の `gh api …/actions/runs/47157846134/timing` は `billable.UBUNTU.total_ms=0`・`billable.WINDOWS.total_ms=0` だった。D3 と proposal が挙げる「Actions の月の枠を使い切った（2026-09-19）」は、課金される repo だったときの実測で、今は分の費用として効かない
  - (b) 実際に増えるのは、同時に走る run と、組み立てを動かす機械の取り合い。同じ run の `run_duration_ms` は 5,517,000（約 92 分。`install-windows` の job だけで 17:34→18:34）。job は 13 本走った
  - (c) 続く push は 1 本とは限らない。D3（design.md:47-49）は「X と Y の両方でコードの job が最後まで走る」「増えるのは X の run が最後まで走る分」と、2 本の並びだけを書いている。しかし `gh run list` の main の push の run を数えると、2026-11-05〜12-05 の製品の push 19 本のあと、60 分以内に続いた push は合わせて 30 本あった（1 本の後に最大 4 本。fe6369e00 → 8121f1f20 → ff45b899c → 4826471e6 → 5fa4a8483 が 22 分の間に続いた）。D1 の後は、これらがどれも取り消されない。`prev` は X より前の成功を返し続ける（X の run がまだ走っているので）。そのため、続く文書だけの push もそれぞれコードの job を最後まで走らせる。n 本の並びで増える run は n−1 本分になる
  - (d) 走る run が重なると、PR の CI（merge の関門が待つもの）が機械の空きを待たされうる。D3 の反転条件（「月の途中で枠の残りが半分を切る」）は、(a) のため今は起こりえない
- kind: daily
- 提案: D3 を書き直す。費用は分でなく、同時に走る run と待たされる時間とする。量は上の (c)（月に約 30 本の run が追加で最後まで走り、1 本は約 90 分で 13 job）とする。反転条件は、測れるものにする。例: main の run が重なっている間に、PR の CI の job が 10 分以上始まらない日が週に 2 回を超えたら、文書だけの push の run が走っている main の run の commit を基準に含める形を、別の change で考える。proposal.md:39-41 の費用の段落も同じに直す。仮のままでよい（ci.yml の数行を戻せば戻る）
- 処置: fixed D3 仮（design.md D3 を同時に走る run と待ち時間で書き直し、量と測れる反転条件を置いた）・proposal.md（費用の段落）・docs/changes/CH32.md（残るもの）

## 軽い路の約束

- `## MODIFIED` / `## REMOVED` / `## RENAMED` を書かない: 守られている。delta は `## ADDED Requirements` の 1 つだけ（specs/distribution/spec.md:1）
- 予定のパスの外に触れる Task を書かない: 守られている。tasks の Global Constraints（tasks.md:10-11）と 3.1 の検証が触ってよいパスを `ci.yml`・`tools/check-ci-ch32-concurrency.sh`・`docs/changes/CH32.md`・この change に限っている。これは lane.json の予定のパスに含まれる。lane.json の `docs/testing.md` は予定に入っているが、tasks は触らない（狭める側なので問題ない）
- `same` は今の振る舞いが残ることを Scenario で固定する: PR の畳み（ref ごとの組・取り消す設定）は Scenario 1 にある。ただし `cancel-in-progress` だけを崩した写しが無く、固定が効いていない（R1）。番号付けの振る舞いと `prev` の段は、既存の正典と 2.1 の検査が固定する
- A（失う側がある問い）: 出ていない。R10 は、ci.yml の数行を戻せば戻る（`loss` の型に当たらない）ので daily
