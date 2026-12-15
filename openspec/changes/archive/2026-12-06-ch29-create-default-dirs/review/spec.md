# CH29 spec レビュー（ch29-create-default-dirs）

対象: `openspec/changes/ch29-create-default-dirs/`（proposal / design / tasks / lane.json / lane-verdict.json / deep.md / .openspec.yaml）と
`docs/changes/CH29.md`。照らしたもの: `openspec/specs/device-collection/spec.md:1865-1918`、`openspec/specs/data-durability/spec.md:13-146`、
`crates/server/src/{service.rs,media.rs,export.rs,archive/worker.rs,lib.rs,main.rs,media_tests.rs,st55_tests.rs}`、`scripts/lanes.py`、`scripts/evidence.py`。
読んだ木: `docs/ch29-upstream` の HEAD `d9e410250` と未 commit の作業ツリー。

## 機械の検査

```
$ openspec validate ch29-create-default-dirs --strict
Change 'ch29-create-default-dirs' is valid
ℹ [INFO] file: skip_specs is set in .openspec.yaml: change declares no spec-level behavior changes, zero deltas accepted
rc=0

$ python3 scripts/check_chain.py .
  [ok]   どれかの Story に拾われた要件: 176/178 件
  [ok]   INDEX の「Story の対象外」: NFR-11, NFR-8
  [warn] SHALL が 2 つ以上ある FR 1 件（要件を割る）: FR-109
chain: OK (0 件 / 未回収 0 件 / warn 1 件)        rc=0（この change に関わる warn は無い）

$ python3 scripts/check_scenarios.py . ch29-create-default-dirs
scenarios: OK                                    rc=0（warn は tools/release・web など、この change の外のものだけ）

$ python3 scripts/review_triage.py . ch29-create-default-dirs
指摘 0 件 / 仮決め 0 件 / 要件へ戻すもの 0 件   triage: OK  rc=0（このファイルを書く前）

$ python3 scripts/spec_overlap.py candidates . ch29-create-default-dirs
[]                                               rc=0
```

軽い路の判定を手で回した結果（`scripts/lanes.py` / `scripts/evidence.py` の関数を、この木で直接呼んだ）:

- `_items_naming(tasks.md, "インストールした形では、設定が無ければ状態の置き場の media に置く")` → `['1.1']`（名指しの Scenario を含む項目は 1.1 だけ）
- `canon_scenario(...)` → `openspec/specs/device-collection/spec.md` の Scenario 本文を返す（正典にある）
- `classify` / `is_code`: `crates/server/src/media_tests.rs`・`st55_tests.rs` → `{server, tests}`・本番のコードでない。`service.rs` → `{server}`・本番のコード。
  なので「試験だけを書いた木」の FAIL は `red_green` に「本番のコードが base のまま」として数えられる
- `evidence.declared`: 1.1 は 1 本（`bash -c '…; scripts/quiet-run ct -- cargo test -p ashiato-server ch29_'`）、1.2 は 6 本、9.1 は 0 本。`evidence.lint` → `[]`
- 試験 0 本の偽の red: `ch29_` の絞り込みが 0 本なら `ran_no_tests` が「1 本も走っていない」を理由にした FAIL になり、`red_green` はそれを飛ばす（`lanes.py:398-399`）。ここは閉じている
- 組み立ての失敗の偽の red: `cargo test` のコンパイルの失敗は rc=101・理由なしの FAIL で、`red_green` は red として数える（`evidence.py:510-515`・`lanes.py:396-405`）。機械では閉じておらず、tasks.md:33 の「自分で確かめる」と D1 の「今ある関数だけで組む」が頼り（下の R2）
- 予定のパスの外に触れる Task: 無い。1.1 が触るのは `media_tests.rs`・`st55_tests.rs`・`service.rs`（どれも `lane.json` の paths の中）。1.2 と 9.1 はファイルを変えない。
  `diff()` の `judge` は宣言したパスとの突き合わせをせず、契約のクラスと正典の Scenario だけを見る（`lanes.py:283-317`）ので、パスの外れは diff の時には落ちない。予定のパスの中に収まっていることは tasks の Global Constraints（tasks.md:9-10）と 1.2 の差分の検査（R4）が担う
- 1.1 の red の理由（コードで確かめた）: base では `prepare_service` が `ASHIATO_MEDIA_DIR` を補い（service.rs:338-354）、`MediaConfig::from_env` が `is_default = false` にし（media.rs:132）、
  `prepare` は既定の場所でないので作らず `.incoming` の NotFound で Ok を返し（media.rs:161-176）、PUT は `.incoming` を作れず 503 `dir_missing`（media.rs:493-505）。
  `ch29_installed_media_default_is_created_and_original_is_placed` は 201 の期待に 503 で落ちる —— 正しい理由の red になる

## R1. 書き出しと書庫の写しの置き場を起動時に作ることは、正典が言っておらず design にしか無い
- 成果物: openspec/changes/ch29-create-default-dirs/design.md
- 根拠: design.md:23・:30（「3 つとも作る」）。正典で起動時に作ると言っているのは device-collection の D-02 だけ（device-collection/spec.md:1870「WHEN S-01 が起動する THE SYSTEM SHALL 既定の置き場が無ければ作る」。この Requirement は D-02 の置き場のもの）。
  data-durability/spec.md:13-41 は書き出しの置き場の場所・権限を言うが、起動時に作るとは言わない（`grep -n 置き場 openspec/specs/data-durability/spec.md`）。書庫の写しの置き場を作る文はどの正典にも無い（`grep -rn archive-copies openspec/specs/`）。
  proposal.md:17-18 自身が「壊れているのは原本だけ」と書く。tasks.md:30 の `ch29_installed_export_and_copy_defaults_are_created_at_startup` は `// Scenario:` の印を持てない（指す Scenario が無い）
- kind: technical
- 提案: 軽い路の理由（bug = 仕様がもう言っている）が覆うのは原本の置き場だけ。どちらかにする —— (a) D1 を原本の置き場だけにする（依頼は「起動時（または書く直前）に…作る」で、書き出しと書庫の写しは書く直前にもう作っているので、依頼は満たしたまま）、
  (b) 3 つとも作るなら、その観測できる振る舞い（起動の後に状態の置き場の `export` / `archive-copies` がある）を Scenario として正典に足す（ADDED。そのときは軽い路の bug の申告と合うかも見直す）。design にだけ置くと archive で正典から落ち、後の change が消しても何も落ちない
- 処置: fixed D1 — D1 を原本の置き場だけに絞った（書き出しと書庫の写しは書く直前に作るのを残し、起動時には作らない）。proposal・tasks 1.2（`ch29_installed_start_does_not_create_export_or_copy_places`）・CH29.md の壊してはいけないもの 2 と完了の判定を合わせた

## R2. 1.1 は名指しの Scenario と無関係な理由でも FAIL になり、軽い路の「直す前に落ちた」の証跡が名指しの Scenario の red を保証しない
- 成果物: openspec/changes/ch29-create-default-dirs/tasks.md
- 根拠: tasks.md:30 の `ch29_installed_export_and_copy_defaults_are_created_at_startup` は、base では `export` / `archive-copies` を作らないので、原本の試験とは無関係に落ちる（service.rs:338-354 は作らない）。
  1.1 の検証は `cargo test -p ashiato-server ch29_`（tasks.md:35）でこの試験も含むので、原本の試験の書き誤り（base でも通ってしまう）があっても 1.1 は FAIL になり、`red_green`（lanes.py:384-405）は項目の単位でしか見ないのでそれを red と数える。
  組み立ての失敗も同じく理由なしの FAIL として red に数えられる（evidence.py:510-515。上の「機械の検査」）。どちらも tasks.md:33 の「自分で確かめる」だけが守っている
- kind: technical
- 提案: 1.1 の検証を名指しの Scenario の試験に絞る（`cargo test -p ashiato-server ch29_installed_media_` など。2 本の原本の試験のうち、設定した置き場の方は base でも通るので red を作らない）。
  書き出し・書庫の写しの試験（R1 で残すなら）と ST55 の口の試験は、Scenario の名前を本文に含まない別の項目（1.2 など）へ移す。そうすれば 1.1 の FAIL は原本の試験の 503≠201 からしか来ない
- 処置: fixed 1.1 — 1.1 の試験を原本の 1 本だけにし、検証を `cargo test … ch29_installed_media_default` に絞った。ほかの ch29_ の試験と本数の下限は 1.2 へ移した

## R3. 置き場を作れなくても起動を止めない、を確かめる試験が無い
- 成果物: openspec/changes/ch29-create-default-dirs/tasks.md
- 根拠: docs/changes/CH29.md:39（壊してはいけないもの 5「置き場を作れなくても起動は止めない」）・proposal.md:26・design.md:32 がそう言うが、tasks.md:25-31 の 4 本はどれも作れる場所でしか走らない。
  作る処理の失敗を `?` で `prepare_service` の Err に流す実装は 4 本とも通る。そのとき main.rs:22-27 は `SETTINGS_REFUSED` を立ててサービスを止める（設定が読めないときと同じ扱いになり、原本だけでなくサーバ全体が起きない）
- kind: technical
- 提案: 今ある関数だけで組める試験を 1.2 以降に足す（例: 状態の置き場の `media` の場所に普通のファイルを置いてから `prepare_service` → `Ok(())` が返り、`ASHIATO_MEDIA_DIR` は補われたまま）。名前は `ch29_` で始め、1.2 の本数の下限（tasks.md:37 の 4 本）も合わせて上げる
- 処置: fixed 1.2 — `ch29_installed_media_create_failure_does_not_stop_start`（作れない場所で `prepare_service` が `Ok` を返す）を 1.2 に足した。D1 に `Err` を返すと SETTINGS_REFUSED でサーバ全体が起きないことを書いた

## R4. 1.2 の差分の検査が未 commit の変更を見ず、`main.rs` も見ていない
- 成果物: openspec/changes/ch29-create-default-dirs/tasks.md
- 根拠: tasks.md:40 `git diff --quiet "$(git merge-base origin/main HEAD)" HEAD -- …` は commit どうしの比べで、verify-run を commit の前に走らせると作業ツリーの `media.rs` などの変更を見落とす（証跡の `tree` は作業ツリーを持つのに、検査は HEAD を見る。evidence.py:114-120）。
  また tasks.md:10 は `main.rs` にも触らないと言い、docs/changes/CH29.md:46 は「差分が無い」の対象に入れていないが、`lane.json` の予定のパスには入っている（lane.json:8）ので、触っても軽い路の判定では落ちない
- kind: technical
- 提案: `git diff --quiet "$(git merge-base origin/main HEAD)" -- …`（作業ツリーと比べる形）にし、対象に `crates/server/src/main.rs` を足す。CH29.md の完了の判定の列挙も合わせる
- 処置: fixed 1.2 — 差分の検査を merge-base と作業ツリーの比べにし、`main.rs` を足した

## R5. 設定のファイルの場所が相対・親の無い場所だと、起動時に作る処理がサービスの作業フォルダの下にフォルダを作る
- 成果物: openspec/changes/ch29-create-default-dirs/design.md
- 根拠: service.rs:319-323 は設定のファイルの 2 つ上が無いと `.` にする（`--settings server.json` なら `./export` `./media` `./archive-copies`）。今は lib.rs:5061-5069 の `media_dir_relative` で起動を断るだけで何も作らないが、
  design.md:23 の「無ければ作る（親も含めて）」をそのまま書くと、断る前に `prepare_service` が作業フォルダ（Windows のサービスなら既定で System32）の下に 3 つのフォルダを作る
- kind: technical
- 提案: D1 に「補った場所が絶対の場所のときだけ作る（相対なら作らず、今どおり起動の検査で断る）」を足す。インストーラは絶対の場所を渡すので、実害は手で起こしたときに限られる（重大度は低）
- 処置: fixed D1 — 設定のファイルの場所が絶対の場所のときだけ作ると D1 に書き、1.2 に `ch29_relative_settings_path_creates_nothing` を足した

## R6. 作れなかった理由をログに残すかを実装に任せたままで、作れなかったときに原因がどこにも出ない
- 成果物: openspec/changes/ch29-create-default-dirs/design.md
- 根拠: design.md:33「ログに 1 行残すかは実装に任せる」。作れなかった後の起動では `from_env` が `is_default = false` を返し、`prepare` は作らずに `.incoming` の NotFound で Ok を返す（media.rs:161-176）ので、lib.rs:5070-5077 の `media_dir_prepare` のログも出ない。
  残るのは PUT のたびの `dir_missing` だけで、今回の不具合と同じ見え方になる（依頼の調査も `dir_missing` から始まった。docs/changes/CH29.md:22-24）
- kind: technical
- 提案: D1 で決める —— 作れなかったら `log_settings_refusal` と同じサーバのログに種別だけの 1 行（例: `kind=default_dir_create_failed key=ASHIATO_MEDIA_DIR`。場所の値は出さない）を書く。決めたなら試験（R3 の試験でログの行を見る）も足せる。重大度は低
- 処置: fixed D1 — 作れなかった理由の種別を、状態の置き場の `logs\server`（`log_settings_refusal` と同じ）に 1 行残すと D1 で決めた（場所の値は出さない）。1.2 の R3 の試験がログの行を見る

## R7. design と tasks に、ふつうの開発の語でない言い換えがある
- 成果物: openspec/changes/ch29-create-default-dirs/design.md
- 根拠: `python3 scripts/wording.py …/design.md …/proposal.md` が「の口」「の道」に掛かる。このうち「サービスの口」「原本の受け口」は正典の語（device-collection/spec.md:1867）なので指摘しない。正典の語でないもの:
  design.md:31「それぞれの書き込みの道に触れない」（書き込みのコードパス）・design.md:35 と tasks.md:12「今ある口だけで組む」（今ある関数・公開 API）・
  design.md:35 と tasks.md:12・:33「組み立てが落ちる」「組み立ての失敗」（ビルド／コンパイルの失敗。`skills/story-upstream/SKILL.md:25` が「ビルド」を言い換えない語に挙げている）
- kind: technical
- 提案: 「書き込みの処理（コード）」「今ある関数」「コンパイルが落ちる」にする。重大度は低

- 処置: fixed design.md / tasks.md — 「今ある口」→「今ある関数」、「組み立ての失敗」→「コンパイルの失敗」、「書き込みの道」→「書き込みの処理」に直した

## 観点ごとの該当なし

- 観点 1: 該当なし（確かめた範囲: deep.md は軽い路の申告だけで本人の答え・効く先・数値の決定を持たない。要件へ戻すものも無い。名指しの Scenario は正典 device-collection/spec.md:1915-1918 に在り、この change は正典を変えない）
- 観点 2: 該当なし（確かめた範囲: この change は `#### Scenario:` を持たない（skip_specs）。名指しの Scenario の WHEN / THEN は、tasks 1.1 の試験が「201・状態の置き場の media の下の年/月のフォルダに 1 つ・プロファイルの tempdir の下に何も無い」で観測できる言葉に落としている。Requirement の本文だけが言う「既定の置き場が無ければ作る」は、原本については名指しの Scenario が覆う。書き出し・書庫の写しは R1）
- 観点 3: R1 のほか該当なし（確かめた範囲: specs/ は無く、proposal の Capabilities（新規・変更なし）と一致。CH29.md の `capability: []` とも一致。design の D1 のうち観測できるのは「原本が置かれる」（正典にある）と「書き出し・書庫の写しを起動時に作る」（R1）と「作れなくても起動を止めない」（CH29.md の壊してはいけないもの 5 と R3）。この change は spec の delta を持たないので実装の名前が正典に入ることは無い）
- 観点 4: R2・R3・R4 のほか該当なし（確かめた範囲: 1.1・1.2 は検証のコマンドと rc=0 の終了条件を持つ（`evidence.declared` で 1 本 / 6 本）。順は試験を書く → base で FAIL → service.rs を直す → PASS で、鍵の計算の順の問題は無い。
  1.2 の本数の下限は今の木で満たせる（静的な数え: `grep -rhoE "fn st09_up_\w+"` が 34、`fn st55_\w+` が 43。`--list` では未確認）。`-- --list` だけの ch29_ の本数の検査は `ran_no_tests` の対象外（evidence.py:364）で、偽の FAIL にならない。
  実機が要る 9.1 は「人間の確認待ち」に `> 物理: realdata` つきで分けてある）
- 観点 5: 該当なし（確かめた範囲: change なので docs/changes/CH29.md。「完了の判定」は空でなく、tasks 1.1・1.2・9.1 と specs（正典の名指しの Scenario）に合う。「依頼（逐語）」の直す範囲・試験・指定した置き場は 503 のまま、を specs / tasks が欠いていない。
  「壊してはいけないもの」1〜6 は、1 → `ch29_installed_configured_media_dir_is_not_created` と既存の `st09_up_dir_missing_is_not_created_and_fails_retriably`、2・4 → 1.2 の差分の検査、3 → 既存の `st09_up_dir_defaults_when_unset` / `st09_up_dir_startup_removes_part_files`、6 → 1.2 で試験に結びつく。5 の後半だけ試験が無い（R3）。依頼の範囲を越えるのは R1 の書き出し・書庫の写しの起動時の作成で、依頼の「3 つの置き場」に沿うが正典には無い）
- 観点 6: 該当なし（`spec --answers` の呼び出しでない）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: R7 のほか該当なし（確かめた範囲: proposal.md・design.md・tasks.md・docs/changes/CH29.md を読んだ。「サービスの口」「受け口」「状態の置き場」は正典の語。ハーネスの内部の呼び名（席・札・関門など）は持ち込まれていない）
