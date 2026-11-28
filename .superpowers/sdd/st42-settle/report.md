# ST42 settle の fix report（回 1。R1〜R9）

## 変えたもの
- **R1**（fixed D9）: `tools/check-satellite-contract.sh` の `check_versions` に「版は `<項目の major>.<小さい版>`」を足した。比べる検査（COMPARE_JQ）に「同じ大きい版の中で info.version を比べる相手より下げない」（`小さい版を下げる: …`）を足した。ページの版の検査は、版のページは `版 <版>`、入口は `| <版> |` で当てる（`Apache-2.0` の `2.0` に当たらない）。自己試験を 3 つ足した（版 2.0 を大きい版 1 に置く・1.1→1.0・ページ見出しから「版」を外す）。design D9 に 1 行
- **R2**（fixed D13）: `access_log.rs` の結果の写しを `satellite_outcome(status)` に切り出し、コメントで「結果は認可の結果」と明記した（振る舞いは変えない）。spec の Requirement「衛星向けの口への求めを、読み出しの記録に 1 求め 1 行残す」に 1 文（ハンドラが 500 を返しても `ok`、500 は状態の列）を足し、試験 `st42_me_handler_failure_is_recorded_as_passed_with_its_status`（200/500/503→ok、401→unauthorized、403/404/405→forbidden）で固定した。D13 に 1 行と反転条件
- **R3**（fixed 5.1）: spec の Scenario「衛星向けの契約の版は…」の WHEN を「出所の数字に `-beta.2` を付けた版番号を渡して組み立て直す」に直した。台本の、意味の無い実行時の `ASHIATO_BUILD_VERSION=0.4.0-beta.2` を外し、コメントを直した。tasks.md 5.1 の本文の括弧書き（`0.4.0-beta.2` で作り直す）は凍った計画なので触っていない
- **R4**（fixed 7.1）: Scenario「今の木では…」の印を、埋め込んだ一覧を `[{"version":"1.0","sunset":null}]` に固定する Rust の試験 `st42_me_returns_identity_and_served_versions` にも置いた。台本の `check_removal` に、終了コード 0 は台本の本番、一覧の中身は Rust の試験が見ること・一覧の表示は判定でないことを書いた（本番の `== Scenario:` の数 4 は変えない。tasks 7.1 の検証が数える）
- **R5**（rejected）: 理由は code.md の処置の行。R2 と同じ根
- **R6**（fixed D10）: `tools/release/changes.sh code` が `docs/satellite-api/versions.json` を製品に数える。ci.yml の `windows` の判定にも足した。自己試験に `code` の 3 場合を足した（一覧だけ→0、写しと一覧→0、ページと docs/x.md→1）。spec の Scenario「置き場だけの変更は製品に数えない」（`v1/openapi.json` だけ→1）はそのまま通る。tasks 8.1 の「`code` は変えない」からの逸れは D10 に書いた
- **R7**（fixed 2.1）: `me_get` の `utoipa::path` に 500（`internal`、`SatelliteRefusal`）を足し、`target/debug/satellite_api` で `docs/satellite-api/v1/openapi.json`・`v1/README.md`・`README.md` を作り直した（差は 500 の応答と表の 1 行）。比べる相手（origin/main）に写しが無いので小さい版は上げない
- **R8**（fixed D10）: ci.yml の本番の手順で、`SATELLITE_BASE` が空か commit でなければ `HEAD^`（checkout は fetch-depth 0）を渡し、その旨を出す。台本の「読めなければ落とす」（Scenario）は変えない
- **R9**（fixed D9）: COMPARE_JQ の `compare_schema` に、応答の欄の `enum` の値が増えた・`enum` が外れたら壊す変更（`応答の選べる値を増やす`）を足した。減らすのは通す。自己試験を 3 つ足した。D9 の表に 1 行

## 走らせたもの（どれもこの worktree で）
- `cargo fmt --all --check` rc=0 / `cargo clippy -p ashiato-server --all-targets -- -D warnings` rc=0
- `cargo test -p ashiato-server --lib st42_` 29 passed（`-- --list` は全ターゲットで 31 本）/ `access_log` 15 passed / `satellite_` 49 passed
- `tools/check-satellite-contract.sh --self-test` rc=0・`== Scenario:` 34 行・`self-test OK`
- `tools/check-satellite-contract.sh` rc=0・`== Scenario:` 4 行 / `--base "$(git merge-base HEAD origin/main)"` rc=0
- 守りの確かめ（使い捨ての worktree で直しを 1 つずつ外して `--self-test`）: 大きい版の検査・下げる検査・ページの `版 <版>`・応答の enum の規則・元の `changes.sh` —— どれも rc=1
- `tools/check-vulns.sh --self-test` rc=0 / `scripts/check_scenarios.py . st42-satellite-api-contract` `scenarios: OK` / `tools/check-openapi.sh` rc=0 / `tools/check-spdx.sh` rc=0 / `openspec validate --strict` valid / ci.yml は yaml として読める / `tools/check-shared-appends.sh` rc=0
- `scripts/review_triage.py . st42-satellite-api-contract --no-verdict` `triage: OK`
- 注: 組み立ての初回、target に残っていた build script が code-verify の複製の道（`.superpowers/sdd/tmp/a/st42v/copy`）を持っていて落ちた。`crates/server/build.rs` の時刻を更新して組み直させた（中身は変えていない）

## settle（re-review 1 の後）

- **R6**（fixed D15 仮。前の処置 fixed D10 を改めた）: `tools/release/windows-build-key.sh` に `KEEP_PATHS=('docs/satellite-api/versions.json')`（完全一致）を置き、除くパス（6 つのまま）に当たってもこの 1 つは鍵に入れる。:15 のコメントを合わせた。自己試験に Scenario「組み立てが読む衛星向けの API の版の一覧は、`docs/` の下でも鍵に入れる」を足した（KEEP が 1 つちょうど・一覧だけ変える→鍵が変わる・`v1/openapi.json` と `v1/README.md` だけ→鍵は同じ・KEEP の行を外した台本では一覧を変えても鍵が変わらない）。分布の Requirement の除くものの文を `specs/distribution/spec.md`（MODIFIED。CH26 も同じ Requirement を書き直し中 → archive で 3-way）で改め、同じ Scenario を足した。design D15（仮）・`provisional.py add … --id D15`
  - `scripts/quiet-run wbk -- tools/release/windows-build-key.sh --self-test` → rc=0（`== Scenario:` 6 行、`ok: 変えた版 25 通りは全部落ちる`）
  - 壊して落ちるか: KEEP の判定（`skip=0`）を `:` に替えた写しの `--self-test` → `NG: docs/satellite-api/versions.json を変えても鍵が変わらない`
  - `openspec validate st42-satellite-api-contract --strict` → valid
- **R10**（fixed D10）: ci.yml の衛星向けの契約の手順は、比べる相手が commit でないとき、`HEAD^` と、`HEAD^` から辿れる最後の印（`git describe --tags --abbrev=0 --match 'v*' HEAD^`。上の手順で取り寄せ済み）の両方で台本を走らせ、どちらかが落ちれば落とす。そう比べたことを `::warning` の注記にも出す（1 行の出力だけでなく run の注記に残る）。design D10 の行を合わせた
  - 手順を ci.yml から取り出して `SATELLITE_BASE=0000…` で走らせた → rc=0、`::warning …最後に配った印 （無い） と比べる`・`== 比べる相手: b60dd694…`・`衛星向けの契約の検査 OK`（この木に `v*` は無い）
  - 印がある場合の分岐: 一時の印を HEAD~3 に付けて `git describe --tags --abbrev=0 --match …` が印を返すことを確かめ、印は消した
  - `python3 -c 'import yaml; yaml.safe_load(open(".github/workflows/ci.yml"))'` → 読める

## settle（re-review 2 の後）

- **R10**（fixed D10）: ci.yml の手順の比べる相手を、`HEAD^` と最後の印（`v*`）から、`HEAD^` と `git log --first-parent --format=%H HEAD^ -- docs/satellite-api/` の全部（重なりは除く）に変えた。比べる材料は `docs/satellite-api/` にしか無いので、main が取ったどの状態とも比べる。印の有無に依らない。`::warning` に比べた個数を出す。design D10 の行（代償の段落）を書き直した
  - 使い捨ての worktree（origin/main に本枝を `--no-ff` で merge → A: 版を 1.1 に上げる → B: 1.0 に戻す → C: docs/ 外の変更）で、手順と同じ一覧を作って `--base <各> --generated docs/satellite-api` を走らせた: B（=`HEAD^`。直し前の唯一の相手）→ `衛星向けの契約の検査 OK`、A → `NG 版 1 の小さい版を下げる: info.version が比べる相手の 1.1 から 1.0 に下がる`、merge の commit → OK。枝の commit（first-parent の外）は一覧に入らない
  - この枝で手順を `SATELLITE_BASE=0000…` で走らせると rc=1（枝の commit は first-parent に乗るので配る前の写しと比べて落ちる）。CI でこの分岐に入るのは main への push だけで、main は merge の commit で積まれている（`git log --first-parent origin/main` は `Merge pull request …` が並ぶ）ので、上の worktree の形が本番の形
  - ci.yml は yaml として読める（下で確かめた）

## settle（re-review 3 の New Breakage: R11〜R13）

- **R11**（fixed D10）: ci.yml の代わりの経路で、相手の一覧を `prev="$(git rev-parse --verify HEAD^)"` と `touched="$(git log --first-parent …)"` の別々の代入にし、`set -o pipefail` を足し、一覧が空なら落とす。Actions の `bash -e` で git の失敗がそのまま手順を落とす
  - 手順の run を ci.yml から抜き出し、台本の呼び出しを echo に替えて `bash -e` で走らせた: この木で rc=0（6 個の相手）。git の木でない場所で rc=128（`fatal: not a git repository`）。commit の無い木でも rc=128（直し前は awk の rc=0 で緑になる形）
- **R12**（fixed D10）: 台本に `--notice-from <commit>`（何度でも。新しい順）を足した。渡されたら、外す版の notice を比べる相手でなく、渡した commit のうち最初にその版の項目を持つものの版の一覧から読む（どれも持たなければ落とす）。ci.yml の代わりの経路は相手の一覧の全部を新しい順に `--notice-from` で渡す。design D10 に書いた
  - 自己試験に場合を 3 つ足した: notice: null の古い状態 → notice を入れる → 版 1 を外した木で、古い状態を相手に `--notice-from` 無しは「notice が無い」で落ち、`--notice-from <notice を入れた commit> <古い>` で通る／先に古い状態を渡すと落ちる（渡した順）／どれにも版の項目が無いと落ちる
  - `scripts/quiet-run st42-selftest -- ./tools/check-satellite-contract.sh --self-test` → rc=0、`check-satellite-contract self-test OK`、FAIL 0 行
  - 本番: `./tools/check-satellite-contract.sh --base 8bbf1cd70 --notice-from HEAD` → rc=0、`衛星向けの契約の検査 OK`
- **R13**（fixed D10）: design D10 の「main が取ったどの状態の口・版とも比べる」を「今の `HEAD^` から first-parent で辿れる main の状態」に直し、代償（force-push が履歴から落とした状態とは比べられず、そこで足した口を消しても緑。痕跡は警告の 1 行）を書いた。ci.yml の注釈と `::warning` の文も同じ向きに直した

## settle（final review の R14〜R18）

- **R14**（fixed 1.1）: `satellite_api::contract()` が `only_major(SatelliteApiDoc::openapi(), major)` を通し、`paths` を `/satellite/v<major>/` で始まるものだけに絞る（版 1 の写しは変わらない。`check-satellite-contract.sh` 本番で drift なし）。
  `st42_tests.rs`: 新しい試験 `st42_contract_holds_only_the_operations_of_its_major_version`（版 1 の口を `/v2/` に写して足した全部の版の文書を、版 1・版 2 で絞るとそれぞれその版の口だけ・空でない。埋め込みの一覧の契約も v1 の口だけ）。`st42_routes_serve_every_operation_of_listed_versions` は `starts_with(&prefix)` の絞り込みをやめ、契約の全部の口が prefix で始まることを assert。`st42_routes_match_both_contracts_…` は `SatelliteApiDoc::openapi()` の全体でなく、版の一覧の版ごとの `contract()` の和と内部の契約で経路を見る。
  台本: `check_versions` が版ごとの写しに他の版の口があれば ng（「版 N の契約 … に、その版でない口がある」）。自己試験に「版の契約に他の版の口が載ると落ちる」を足し、`add_v2` の材料が bin の出す形（その版の口だけ）であることと、それを固定する Rust の試験の名をコメントに書いた
- **R15**（fixed D10）: tasks.md の Global Constraints の「`code` の意味を変えない」に、版の一覧 `docs/satellite-api/versions.json` だけの変更は `code` に数える（ST61 の番号付けも進む）例外を書いた。design D10 に「`code` の意味は版の一覧だけの変更も含むに変わり、版の一覧だけの PR でも ST61 の番号付けの判定は真」を書いた
- **R16**（fixed 1.1）: `ApiVersions::parse` が同じ大きい版の 2 回目で `版の一覧に大きい版 N が 2 回ある` の誤りを返す（試験 `st42_contract_version_list_refuses_the_same_major_twice`）。台本の `listed_versions` も重なりで失敗し、NG の文に「同じ大きい版が 2 回ある」を足した。自己試験「版の一覧に同じ大きい版が 2 回あると落ちる」
- **R17**（fixed 5.1）: bin の `render_page(major, document)` が `generated_note(&format!("page {major}"))` を組む。`docs/satellite-api/v1/README.md:3` を `-- page 1）` に作り直した（台本の drift 検査が bin の出力と一致を確認）。`st42_page_shows_parameters_and_request_body` に注記の行（`page 1`）を足した。自己試験の v2 のページも `page 2` に置き換える
- **R18**（fixed 8.1）: ci.yml の `changes` の job が出力 `base`（`steps.f` が `BASE` をそのまま `$GITHUB_OUTPUT` へ。早い exit より前）を出し、`rust` の衛星の検査は `SATELLITE_BASE: ${{ needs.changes.outputs.base }}` を受け取る。式 `github.event.pull_request.base.sha || github.event.before` は ci.yml に 1 回だけ（`grep -n` で :38 のみ）

走らせたもの:
- `scripts/quiet-run selftest -- ./tools/check-satellite-contract.sh --self-test` → rc=0、`check-satellite-contract self-test OK`、FAIL 0 行（新しい 2 つの場合が出る）
- `scripts/quiet-run st42 -- cargo test -p ashiato-server st42` → rc=0、`31 passed`（lib）・bin の `2 passed`。新しい 2 本と直した経路の 2 本が ok
- `scripts/quiet-run contract -- ./tools/check-satellite-contract.sh` → `衛星向けの契約の検査 OK`
- `cargo clippy -p ashiato-server --all-targets -- -D warnings` → rc=0、`cargo fmt` 済み
- `python3 -c 'import yaml; yaml.safe_load(open(".github/workflows/ci.yml"))'` → 読める
- `python3 scripts/review_triage.py . st42-satellite-api-contract --no-verdict` → `triage: OK`

## settle（final review 2 回目の R19〜R21）

- **R19**（fixed 1.1）: `only_major` が `paths` を絞った後、残した口から `$ref`（`#/components/schemas/<名前>`）で辿れる型だけを `components.schemas` に残す（`reachable_schemas`。型の中の `$ref` も辿る）。版のページ（bin の `render_page`）は `contract()` の文書から型を読むので、同じく版の型だけになる。今の木は版 1 の口から 5 つの型が全部辿れるので、写しとページは変わらない（台本の本番で drift なし）。
  試験 `st42_contract_holds_only_the_schemas_reachable_from_its_operations`: 版 1 の口を `/v2/` に写し、版 2 の 200 を版 2 だけの型 `MeV2`（中で `MeV2Part` を指す）にし、使われない `Unused` を足した文書で、版 1 は今の型のまま・版 2 は `MeV2`/`MeV2Part`/`SatelliteRefusal` を持ち `SatelliteMe`/`Unused` を持たない。埋め込みの一覧の契約も今の型を全部持つ。
  ガードを壊す確認: `retain` を `|| true` にすると、この試験が `st42_tests.rs:220` で落ちる（`1 failed`）。戻して ok
- **R20**（fixed 1.1）: `ApiVersions` の欄 `versions` を非公開にし、`#[serde(try_from = "VersionList")]` で重なりの検査を `Deserialize` に寄せた（`parse` は `serde_json::from_str` だけ）。外からは読みの口 `versions()` で見る。欄が非公開なので、検査を通らない一覧は crate の外で組み立てられない。bin と試験の `.versions` は `versions()` に直した。
  試験 `st42_contract_version_list_refuses_the_same_major_twice_on_any_deserialize`（`parse` を通らない `serde_json::from_str::<ApiVersions>` でも `大きい版 1 が 2 回ある` で断る）。既存の `…refuses_the_same_major_twice` も ok
- **R21**（fixed 7.1）: `tools/check-satellite-contract.sh` の `check_removed` の注記を、契約が版ごとにその版の口だけを持つ（R14）今の形に書き直した（台本が捕まえるのは一覧に残した版の口が空になった場合だけ、一覧から外した版の経路が残っていないことは Rust の `st42_routes_match_both_contracts_health_and_version_catchers` が見る）。
  `.superpowers/sdd/st42-task-7/progress.md` の Ruling 3 の理由も同じ向きに書き直した（このファイルは `.superpowers/sdd/.gitignore` で追跡されないので commit には載らない。PR 本文の台本は作業場所のこのファイルを読む）

走らせたもの:
- `scripts/quiet-run st42all -- cargo test -p ashiato-server st42_` → rc=0、lib `33 passed`・bin `2 passed`（新しい 2 本を含む）
- `scripts/quiet-run chk -- tools/check-satellite-contract.sh` → `衛星向けの契約の検査 OK`（写しとページの drift なし）
- `scripts/quiet-run self -- tools/check-satellite-contract.sh --self-test` → `check-satellite-contract self-test OK`
- `cargo clippy -p ashiato-server --all-targets -- -D warnings` → rc=0、`cargo fmt` 済み

## settle（re-review 6 の後）: R22

- 変えたもの: `crates/server/src/satellite_api.rs` の `reachable_schemas` を `reachable_components` に置き換えた。
  起点は口の `$ref`（`#/components/<種類>/<名前>`）で、部品の種類を問わず中の `$ref` を辿る（応答を経由して指す型も残る）。
  `only_major` は辿れた `schemas` と `responses`（utoipa 5.5 の `Components` で `$ref` で指せる種類のすべて。`securitySchemes` は `$ref` で指されないので絞らない）を残す。
- 足した試験: `crates/server/src/st42_tests.rs` の `st42_contract_follows_refs_through_shared_response_components`
  （版 2 の 200 を共有の応答 `MeV2Ok` → 型 `MeV2Body` にした文書で、版 2 に先の無い `$ref` が無く応答と型が残る・版 1 に版 2 の応答と型が載らない）。
- 壊して落ちるか: 辿りを `schemas/` だけに戻すと `left: ["#/components/schemas/MeV2Body"] right: []`（版 2 に先の無い `$ref`）で FAILED。戻して PASS。
- 走らせたもの: `cargo clippy -p ashiato-server --all-targets -- -D warnings` OK、`cargo test -p ashiato-server st42_` 34 passed + 2 passed、
  `tools/check-satellite-contract.sh` 「衛星向けの契約の検査 OK」（今の契約の出力は変わらない）。
