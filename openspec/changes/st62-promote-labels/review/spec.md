# ST62 spec レビュー（spec --draft。第 1 回の推奨で書いた版）

2026-12-03。書いた者の意図を知らない席で、成果物どうし・今のコード・GitHub の公式文書を突き合わせた。

## 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate st62-promote-labels --strict` | `Change 'st62-promote-labels' is valid` |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109 の SHALL 2 つ。ST62 と無関係）。観点 8（再生成との一致）を含めて通る |
| `python3 scripts/check_scenarios.py . st62-promote-labels` | `scenarios: FAIL (担保なし 48 件 / 名無しの確認待ち 0 件)`。48 件はまだ書いていない試験の印で、**48 件とも名前が一字一句 tasks.md に出る**（`grep -F` で全件を確かめた）。spec の段では想定どおり |
| `python3 scripts/review_triage.py . st62-promote-labels` | `triage: FAIL (6 件)` —— `deep.md R2/R3/R5/R6/R10/R14: escalated なのに deep.md に R<n> が無い`（呼び出し元の「想定どおり」に入っていない。R20） |
| `python3 scripts/spec_overlap.py candidates . st62-promote-labels` | `[]`（0 件） |

Scenario の数: distribution 78・record-envelope 4・dependency-vulnerability-scan 6 = 88（tasks.md:13 の数と合う）。

---

## R1. Q7 の推奨の得「公開とタグの作成が、本人の承認を経た手順だけになる」は、推奨の設定を全部入れても成り立たない。取り消せない問いを、誤った得のまま本人に答えさせることになる
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（Q7 の options[0].gain）・design.md（D13・Risks）・specs/distribution/spec.md（「配った印 v* は、消せず、動かせない」）
- 根拠:
  - deep-questions.json:262 の gain は「公開とタグの作成が、本人の承認を経た手順だけになる」と言う。
  - GitHub の公式文書（REST の Releases。`docs.github.com/en/rest/releases/releases`）には「Users with push access to the repository can create a release」「…can edit a release」とある。資格情報から管理者を外しても、書き込みの権限は残る（design.md:161 も認めている）。
  - 承認を経ずに外へ出る経路で、成果物が塞いでいないもの:
    1. **ルールセットが守るタグの名前の外での公開。** D13（design.md:119）が守るのは `refs/tags/v*` と `build-*` だけ（`~ALL` は「か」で、必須ではない）。今の更新の確認はタグ名を見ず、配布物の名前から版を読む（`crates/update-check/src/lib.rs:302-313` の `asset_version`・premises P8）。だから、タグ `x1` の公開リリースに `ashiato-server-9.9.9-windows-x86_64.zip` を置けば、今の確認は正式版の更新として読む。
    2. **公開済みのリリースの配布物の差し替え。** 書き込みの権限があれば配布物を消して上げ直せる（公式文書の読み）。上げ直した配布物の指紋は GitHub が付け直すはずで（この席では確かめていない）、今の確認はその指紋で照らすだけ（`select_asset` は digest の形だけを見る。lib.rs:96-100）。
    3. **ラベルの行の書き換え。** D6 のラベルは公開リリースの説明文の行（spec distribution:129-130）で、書き込みの権限があれば編集できる。ST63 の確認はこの行を追う（docs/handoff/ST63.md）。spec:130 の「この行を書くのは承認の後の job だけ」は、こちらが書かないことしか言えず、他人が書かないことは守れない。
    4. **下書きを公開にする。** design Risks の 1 つ目（design.md:161）にある。
  - GitHub Actions を bypass にする範囲は R2。
- kind: irreversible
- loss: exported
- 提案: 本人が答える前に、Q7 の gain と points を「塞げるのはタグ `v*`/`build-*` の作成・削除・付け替えと鍵の読み出しだけ。書き込みの権限での公開・配布物の差し替え・説明文の書き換えは残る」に直す。残る経路をどこで塞ぐかを、同じ問いか別の A として並べる（例: ルールセットを `~ALL` にする・immutable releases（R4）・ラベルの置き場を説明文の外へ移す）。
- 処置: escalated Q7 —— 得から「承認を経た手順だけになる」を外し、設定を入れても書き込みの権限で下書きの公開とラベルの行の書き換えが残ることを Q7 の points・options の cost と harm・context に書いた。下書きの配布物の名前を `<番号>-build` にして、公開されても 0.1.x の機器に「更新あり」が出ない形にした（D6（仮））。ラベルの行の読み方は ST63 へ（docs/handoff/ST63.md・design の Open Questions）

## R2. D13 の「bypass は GitHub Actions のアプリだけ」は、承認の後の job の token では読めない。GitHub Actions を bypass にしたときの範囲（どの workflow・どの枝から効くか）も確かめていない
- 成果物: openspec/changes/st62-promote-labels/design.md（D13）・specs/distribution/spec.md（「配った印 v* は、消せず、動かせない」と、その Scenario「印の規則が入っていれば、公開の前の確かめを通る」）・premises.md
- 根拠:
  - 公式文書 `docs.github.com/en/rest/repos/rules` の「Get a repository ruleset」には「To prevent leaking sensitive information, the bypass_actors property is only returned if the user making the API request has write access to the ruleset.」とある（2026-12-03 に curl で取得）。
  - ルールセットに書き込めるのは管理者で、workflow の `GITHUB_TOKEN` には管理者の権限を付けられない（この席の読み。workflow の `permissions:` で付けられる権限の一覧に、管理の権限は無い）。それでも D13（design.md:119）と tasks 4.1（tasks.md:53）は、承認の後の job で `check-guards.sh rules` に bypass を見させる。そのため、本物の配布元では、この確かめは常に落ちるか、bypass を見ないまま通るかのどちらかになる。偽の `gh`（自己試験）は bypass_actors を返す前提の形を埋め込むので、この食い違いを見つけられない。
  - spec の「作成を許すのは GitHub Actions（番号付けとラベルの操作の workflow）だけ」（distribution:515）の「番号付けとラベルの操作の workflow」は、bypass の actor では区別できない。GitHub Actions の bypass は、そのリポジトリのどの workflow の `GITHUB_TOKEN` にも効くはずで、push できる者が自分の枝に置いた workflow も含む。これは premises に無い（P10・P11 は「設定が今は無い」だけを確かめた）。この席でも確かめていない。
- kind: premise
- 提案: premises に GitHub の振る舞いを 2 行足す（bypass_actors が見える権限・Actions の bypass の範囲）。確かめは、使い捨てのリポジトリでの人間の確認待ちに足す。bypass の確かめを job の中から外すか、本人の資格情報で走らせる `agent-credential` と同じ扱いにするかを design で決め直す。
- 処置: escalated Q7 —— premises.md P14（例外の一覧は管理者の権限でしか返らない）を足した。D13 の `rules` から例外を見るのを外し、本人が管理者の資格情報で走らせる `check-guards.sh owner` に移した（Scenario 3 本）。例外の範囲は tasks 11.2 で使い捨てのリポジトリで確かめ、違えば D13 の反転条件。Q7 の context に書いた

## R3. D12「変数を書くには管理者の権限が要り…開けるのは本人だけになる」は、公式文書と食い違う
- 成果物: openspec/changes/st62-promote-labels/design.md:112（D12）
- 根拠: 公式文書 `docs.github.com/en/rest/actions/variables` は「Authenticated users must have collaborator access to a repository to create, update, or read variables.」とする（2026-12-03 に取得）。管理者を外しても、書き込みの権限を持つ協力者の資格情報なら、リポジトリ変数 `ASHIATO_LABELS_OPEN` を書ける読みになる。
- kind: premise
- 提案: D12 の「開けるのは本人だけ」を外すか、変数を「誤って開かない」ための仕掛けと位置づけ直す（守りの本体は Environment の承認）。premises に変数の書き込みの権限を 1 行足す。
- 処置: escalated Q7 —— premises.md P15（リポジトリ変数は書き込みの権限で変えられる。公式文書）を足し、D12 を「誤って開かないための仕掛けで、守りの本体は承認」に直した。Q6・Q7 の context から「開けるのは本人だけ」を外した

## R4. 公開済みの配布物を守る GitHub の機能（immutable releases）は、D6 の「後から正式版の名前でも置く」とぶつかる。どちらを取るかが問いにも design にも無い
- 成果物: openspec/changes/st62-promote-labels/design.md（D6・Risks）・premises.md
- 根拠:
  - 公式文書 `docs.github.com/en/code-security/.../immutable-releases` は「Release assets cannot be modified or deleted」「Only the assets and tag are locked. You can still edit the title and release notes …, and change whether it is marked as a pre-release」とする。
  - `gh api repos/rai-256/ashiato/immutable-releases` → `{"enabled":false,"enforced_by_owner":false}`。
  - D6（design.md:80）は、ベータ版で公開した後に正式版の名前の配布物を足す。これは immutable では足せない。説明文の行は immutable でも書き換えられる。R1 の経路 2（配布物の差し替え）を塞ぐ GitHub の機能はこれだけだが、premises に無く、Q7 の「塞ぐ設定」にも入っていない。immutable のリリースを下書きへ戻せるか（D14）は、取得した文書に書かれておらず、確かめていない。
- kind: premise
- 提案: premises に immutable releases を足し、Q7 の塞ぐ設定の候補として扱うかを決める。入れるなら、D6 を「最初の公開の時点で両方の名前を置く」か「正式版は別のリリースにする」に変える必要がある。この反転条件を D6 に書き、D14 には「immutable では下書きへ戻せるかが未確認」を Risks として足す。
- 処置: escalated Q7 —— premises.md P16（公開した配布物の固定。今は無効）を足した。D6 を、公開した後に配布物を足さない形（名前は `<番号>-build` の 1 組）に直した。固定そのものは、開発版の作り直し（`tools/release/publish-nightly.sh:36-47`）が公開済みの配布物を置き換えるので Q7 の推奨の設定に入れず、D13 の反転条件と Q7 の context に書いた

## R5. 判定の job（`contents: read`）からは、番号の下書きが見えない。判定の Scenario は、成り立たない権限の形を固定している
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md:216-218（Scenario「判定の job は、書かず鍵も読まずに要約を出す」）・tasks.md:91（9.1 の `plan`（`contents: read`））・design.md（D4・D16）
- 根拠:
  - この change の premises P13（premises.md:20）と、ST61 の premises P5・C2 は「下書きは push できる人にしか出ない」とする。公式文書（REST の Releases）も「Only users with push access will receive listings for draft releases.」。
  - ST61 の下書きを読む job は `contents: write` を持つ（`.github/workflows/number.yml:19-20`・`:105-106`）。ただし、この 2 つの job は下書きを書きもするので、読むだけに write が要ることの証拠にはならない。
  - 判定（D16・tasks 5.1）は、下書き `build-<番号>` の説明文の commit・5 つの配布物・`THIRD-PARTY-NOTICES.txt`（D5）を読む。公式文書の読みどおりなら、`contents: read` の token ではどれも見えず、判定は毎回「番号が無い」か「配布物が欠けた」で落ちる（推論。workflow の token では確かめていない）。
  - 人間の確認待ち 11.1（tasks.md:112）は本人の資格情報で手元から走らせるので、workflow の token の権限は誰も確かめない。
- kind: technical
- 提案: 判定の job の権限の形を design で決め直し、spec の Scenario をそれに合わせる（例: 判定に `contents: write` を渡して鍵と Environment だけを持たせない。または下書きを読む段を承認の後へ寄せる）。どちらにしても 11.3 に「判定の job が workflow の token で下書きを読めた」を足す。
- 処置: fixed D4 仮 —— 判定の job の token を `contents: write` にし、書かないことを Scenario「判定の手順は、配布元へ書く要求を出さない」で固定した。tasks 9.1・11.2 を直した

## R6. ラベルの数の決まりが、ベータ版から始める流れで落ちる。正式版が離れた後の公開リリースの状態も決まっていない
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md:129・:131・:133・tasks.md:78（7.1）
- 根拠:
  - spec:129 は「`official` を持つのはちょうど 1 つ（最初のラベルを付けるまでは 0）」、tasks 7.1 は「`official` がちょうど 1 つ（公開リリースが 1 つも無ければ 0）」とする。
  - 推奨の流れ（Q5・Scenario「初めてのラベルで…」はどれも `beta` が先）では、最初にベータ版を付けた後に公開リリースが 1 つでき、`official` は 0 のまま。apply の最後の `verify-labels`（tasks.md:69）はここで 0 でない終了コードになり、spec:133 のとおりに落ちる。
  - spec:131 の「WHILE 公開リリースの行が `official` を持たない THE SYSTEM SHALL その公開リリースを先行公開にし、配布物を…ベータ版の名前で置く」を、正式版のラベルが去った後の `v0.2.5`（正式版の名前の配布物を持つ通常のリリース）に当てると、先行公開へ戻すことになる。一方で design.md:80 は「置いた配布物は消さない」。Scenario「ラベルを動かすと、前の公開リリースの行から外し、先の行に足す」（spec:138-141）は、行だけを見て、リリースの種類も配布物も見ない。
- kind: technical
- 提案: 数の決まりを「`official` は、一度でも正式版のラベルを付けた後はちょうど 1 つ（それまでは 0）」に直し、tasks 7.1 も合わせる。正式版が去った公開リリースの種類（通常のまま・先行公開に戻す）を決め、Scenario を 1 つ足す。
- 処置: fixed D6 仮 —— `official` は「一度も付けていなければ 0、付けた後はちょうど 1 つ」、公開リリースは正式版を一度も持たない間は先行公開・正式版が去っても通常のまま、と spec・D6 に書き、Scenario（ベータ版だけを付けた後の読み直しは通る・正式版のラベルが去った公開リリースは、通常のリリースのまま・正式版を付けた後に…読み直しで落ちる）を足した

## R7. 公開リリースを番号ごとに残し続ける形（D6）では、今の更新の確認（サーバの更新係・PC の収集アプリ）が数本目で答えを読めなくなる
- 成果物: openspec/changes/st62-promote-labels/design.md（D6）・docs/handoff/ST63.md
- 根拠:
  - `crates/update-check/src/lib.rs:8` は `MAX_RELEASES_JSON_BYTES = 64 * 1024` で、:174 で超えたら `TooLarge` を返す。更新係（`crates/updater/src/lib.rs:252` 付近）と PC の収集アプリ（`crates/collector-windows/src/update_check.rs:410`）はこれを `Unreadable` として記録する。
  - 実測: `curl` で `api.github.com/repos/BurntSushi/ripgrep/releases?per_page=3`（配布物 90 個）は 168,005 バイト。配布物 1 つで約 1.7 KB、リリース自体で約 2.2 KB。
  - これから見積もると、ベータ版だけの公開リリース（配布物 4 つ）は約 9 KB、正式版のラベルを付けた公開リリース（D6 で名前を 2 つずつ置くので 8 つ）は約 16 KB になる。公開リリースは消さない（D8・D14 は取り下げだけ）ので、**6〜7 本で 64 KiB を超え**、以後の確認はずっと「読めない答え」になる（見積もり。携帯の `UpdateCheck.kt` は上限を持たない）。
  - P8・D6・docs/handoff/ST63.md は 20 件の頁のことしか書かず、大きさに触れていない。本人の PC とサーバの 0.1.x もこの上限を持つ。
- kind: technical
- 提案: premises に応答の大きさの上限（P8 の隣）を足し、D6 の形（名前を 2 つ置く・公開リリースを残し続ける）がそれに当たることを design の Risks に書く。直し方（公開を残す本数を限る・名前を 1 つにする・ST63 で上限を変える）を、反転条件か ST63 への申し送りで決める。
- 処置: fixed D6 仮 —— 公開リリースの配布物を 4 つに減らした（正式版の名前で置き直さない）。積み上がると上限を超えることは design の Risks と premises.md P17 に書き、0.1.x の機器はこの名前を拾わない（Scenario「今の更新の確認は、ラベルを付けた公開リリースを更新に数えない」）。上限か問い合わせの形を変えるのは ST63 へ申し送った（docs/handoff/ST63.md）

## R8. 「`<番号>-beta` は今の更新の確認の候補にならない」は選び方（`choose`）だけの話で、PC の収集アプリの入れ替えは、ベータ版だけの公開リリースを取り違える
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md:147-150（Scenario「今の更新の確認は、ベータ版のラベルだけの番号を正式版の更新に数えない」）・design.md:79（D6）・tasks.md:84-87（8.1）
- 根拠:
  - 選び方は数えない。Rust の `candidate_matches`（lib.rs:292-300）は、入っている版が `beta.` でなければ先行公開の版を除く。`0.2.5-beta` の pre は `beta` で、`beta.` で始まらない。携帯は `UpdateCheck.kt:117` で同じ。
  - しかし PC の収集アプリの入れ替え（`crates/collector-windows/src/update_apply.rs:153-158`）は、`releases.iter().find(|r| r.assets.iter().any(|a| a.name.contains(latest)))` で公開リリースを選ぶ。続く `select_asset`（lib.rs:89-106）は名前が版として読めるものを候補と照らさずに取る。
  - たとえば正式版が `0.2.3`、ベータ版だけの `v0.2.30` が一覧の先にあると、`ashiato-collector-windows-0.2.30-beta-x86_64.zip` は `"0.2.3"` を含むので、こちらを落として動かす。新しい版が名乗る版は `0.2.30` なので、`wait_for_alive`（update_apply.rs:302 の `alive.version == version`）が合わず、戻しが走る（毎回「更新を戻しました」）。
  - Task 8 と spec の Scenario は `choose` だけを固定し、この経路を見ない。
- kind: technical
- 提案: Scenario の範囲を「確かめて入れ替えるまで」に広げるか、入れ替えの経路の食い違いを design の Risks と ST63/ST64 への申し送りに書く（直すのが ST62 か ST63 かを決める。0.1.x の PC はこの形のまま残る）。
- 処置: fixed D6 仮 —— 配布物の名前を `<番号>-build` にし、今の選び方がどの公開リリースも新しい版に数えないので、PC の収集アプリの入れ替えに入らない。名前の比べを完全一致にするのは ST63 へ申し送った（premises.md P18・docs/handoff/ST63.md）

## R9. 「記録のタグを 3 つの検査が数える」と「ラベルを後で動かしても CI が落とす」は Requirement の本文と完了の判定にあるが、Scenario は移行の 1 本だけ
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md:79・:98-101・specs/record-envelope/spec.md:9
- 根拠:
  - spec:79 は「移行の凍結・送信契約の版・衛星の API の 3 つの検査が数える『配った印』を、この記録のタグにする」と言う。Scenario は「記録のタグは、配った移行の検査が配った印として数える」（:98-101）だけ。
  - 送信契約の版の検査（引数なしの CI の口。`tools/check-contract-version.sh:118-143` は注釈つきのタグから `git show "$latest:$COPY"`）と、衛星の検査の注釈の日付（`tools/check-satellite-contract.sh:427-446` の `taggerdate`）に、記録のタグを当てる Scenario が無い。
  - ST62.md の完了の判定 2 つ目「札を後で別の番号へ動かしても、一度札を付けた番号の移行を変える PR と、その番号の送信契約の版を断る変更は CI が落とす」は、「動かした後」の場合を名指しするが、どの Scenario も動かした後を GIVEN に持たない。
  - record-envelope:9「送信契約の版 1 を、最初に記録のタグを打った番号で閉じる」にも Scenario が無い。
- kind: technical
- 提案: 送信契約の版の検査（引数なしの口）と衛星の検査の、注釈つきの記録のタグを GIVEN にした Scenario を 1 つずつ足す。「ラベルを別の番号へ動かした後も、前の番号の記録のタグが残り、検査が数える」を 1 つ足す。
- 処置: fixed 1.2 —— 記録のタグを送信契約の検査と衛星の API の検査が数える Scenario と、ラベルを別の番号へ動かした後も前の番号の記録のタグを数える Scenario を distribution に足し、tasks 1.2・1.3・6.1 が名指しする

## R10. 観測できる振る舞いが design にだけある（タグの push で何も起きない・書きかけからの続き・ベータ版が無いときの正式版の動き）
- 成果物: openspec/changes/st62-promote-labels/design.md:133（D15）・:151（D17）・:107（D11）
- 根拠:
  - proposal の BREAKING「タグ `v*` を push しても何も組まれず公開されない」と、D15 の「`on.push.tags` を持つ workflow が無い」は、記録のタグの push で旧い組み立てが走らない（D1・R8）ための守りだが、spec のどの Requirement にも Scenario にも無い。tasks 9.1 の検証（tasks.md:98 の `grep`）だけが持つ。
  - D17 の「途中で落ちたら、走らせ直すと揃っていない所から続ける（置いた配布物を上書きしない）」は、公開済み・ラベルの行が未記入の状態で再実行したときの振る舞いで、観測できる。
  - D11 の「ベータ版が指していない（まだ 1 度も付けていない）なら動かさない」も、spec:166 の WHEN からは読めない。
  - `openspec archive` は main の specs しか更新しないので、3 つとも正典から落ちる。
- kind: technical
- 提案: 3 つを distribution の Requirement に SHALL と Scenario で写す（D15 は「どの workflow もタグの push で起きない」、D17 は「書きかけの状態から走らせ直すと、足りない所だけを足す」、D11 は「ベータ版が指していなければ動かさない」）。
- 処置: fixed 6.1 —— Scenario「Git タグの push で起きる workflow は無い」「書く途中で落ちた後に走らせ直すと、足りない所だけを足す」「ベータ版のラベルが無ければ、正式版を動かしてもベータ版は付かない」を足し、tasks 6.1・9.1 が名指しする

## R11. 配る物に入る依存だけを見る検査（D5）で、許諾の一覧の見出しがロックファイルの項に当たらないときの扱いが無い。黙って検査の外へ落ちる
- 成果物: openspec/changes/st62-promote-labels/specs/dependency-vulnerability-scan/spec.md:6・design.md:70-72（D5）
- 根拠:
  - spec:6 は「名前と版が一致する項だけを残した写し」を検査する。一致しない見出しをどうするかを言わない。名指しの例外は design にある `(gms の中の第三者)`（design.md:72）と、ロックファイルに無い `rust-std`（`tools/release/notices.sh:137`）。
  - 見出しの名前の作り方（携帯は `group:module`。notices.sh の `display_name`）と、ロックファイルの書き方が食い違えば、全部が一致せず、検査は 0 件で rc=0 になる。これでは、配る物を見ずに通ってしまう。
  - Scenario 4 本（spec:15-29）は、どれも一致する場合か、ロックファイルにだけある場合で、この場合を持たない。
- kind: technical
- 提案: 「名指しの例外のほかに、ロックファイルに当たらない見出しがあれば『検査できなかった』で落とす」を SHALL と Scenario に足す（失わない側に倒す）。
- 処置: fixed 2.1 —— dependency-vulnerability-scan の本文に「当たらない見出しは検査できなかったで落ちる」を足し、Scenario「許諾の一覧の見出しがロックファイルに当たらなければ、検査できなかったで落ちる」を tasks 2.1 が名指しする

## R12. Task 3.1 の検証は、Task 9 で `release.yml` を消すまで通らない（依存の順）
- 成果物: openspec/changes/st62-promote-labels/tasks.md:49（3.1 の検証）
- 根拠:
  - 3.1 の検証 `bash -c '! grep -n "ASHIATO_SOURCE_REF" tools/release/*.sh .github/workflows/*.yml'` rc=0 は、`.github/workflows/release.yml:60,65,91,97` にこの名前がある間は rc=1 になる。
  - `release.yml` を消すのは Task 9.1（tasks.md:92）。加えて、`tools/release/check-artifacts.sh:773-774` の自己試験もこの名前を使っている（3.1 で直す範囲かが書かれていない）。
- kind: technical
- 提案: 3.1 の検証から `.github/workflows/*.yml` を外して 9.1 の検証へ移すか、`release.yml` の `ASHIATO_SOURCE_REF` を外す手順を 3.1 に入れる。`check-artifacts.sh:773-774` の書き換えを 3.1 に名指す。
- 処置: fixed 3.1 —— 3.1 の検証を `tools/release/*.sh` だけにし、workflow の側は 9.1 の検証へ移した。`check-artifacts.sh:773-774` の書き換えを 3.1 に名指した

## R13. GitHub の設定を読む確かめが、設定の入った配布元で workflow の token のまま通ることを、どこでも確かめない。bypass の「だけ」を落とす Scenario も無い
- 成果物: openspec/changes/st62-promote-labels/tasks.md:112-115（11.1〜11.4）・specs/distribution/spec.md:523-541
- 根拠:
  - 11.4 は、本物の配布元で守りの確かめが「落ちる」ことだけを見る。11.1 は本人の資格情報で `label.sh` を手元から走らせる。
  - そのため、設定を入れた使い捨てのリポジトリで、`label.yml` の apply の job（workflow の token・`actions: read`）が `rules`・`environments`・`approvals` を通るかを確かめる項が無い。R2 の bypass_actors はここで初めて分かる。
  - spec の「印の規則」の Scenario 4 本（:523-541）は、規則の種類と対象だけを変える。bypass に GitHub Actions 以外（管理者の役割など）を含むルールセットで落ちる Scenario が無いので、design.md:119 の「だけ」を固定していない。
- kind: technical
- 提案: 人間の確認待ちに「使い捨てのリポジトリに設定を入れ、`label.yml` を workflow_dispatch で起こして、apply の job の守りの確かめが通る」を足す。bypass に別の actor を足した偽の配布元で落ちる Scenario を足す（R2 の結論次第）。
- 処置: fixed 11.2 —— 人間の確認待ちに、設定を入れた使い捨てのリポジトリで `label.yml` を起こし、workflow の token で守りの確かめが通ることと例外の範囲を見る 11.2 を足した。例外が GitHub Actions だけでなければ落ちる Scenario を `check-guards.sh owner` に足した（tasks 4.2）

## R14. proposal が書き直すと言う 2 つの Requirement が、delta に無い
- 成果物: openspec/changes/st62-promote-labels/proposal.md（Capabilities の `distribution`「…配った移行の凍結の Requirement を書き直す」・`record-envelope`「『配った印』をラベルを付けた番号の記録のタグとして読み直し」）
- 根拠:
  - specs/distribution/spec.md の MODIFIED は「配った印 v* は、消せず、動かせない」の 1 本だけで、「配った移行は、名前も中身も変えられない」（正典 openspec/specs/distribution/spec.md:193-）は無い。正典の :197 は「緊急の修正の枝の印は…数えない」のままで、:239-246 の Scenario も枝 `release/0.3` を持つ。
  - specs/record-envelope/spec.md は ADDED だけ。正典の record-envelope:1261「配った印（タグ `v*`。ベータ版の印を含む）」と、:1294-1295「同じ MAJOR.MINOR.PATCH ではベータ版より正式版が大きく、ベータ版どうしは N の大きい方」は残る。ST62 の後、`-beta.N` のタグは作られない。
- kind: technical
- 提案: proposal の 2 つの記述を delta に合わせて削るか、MODIFIED を足して「配った印」を記録のタグの言葉にそろえる。どちらにするかを proposal に書く。正典の文は ST62 の後も偽にはならないので、削る側で足りる。
- 処置: fixed proposal.md —— Capabilities から「配った移行の凍結の Requirement を書き直す」と「『配った印』を…読み直し」を外し、書き直さない理由（記録のタグを今の数え方で数えるので正典の文は偽にならない）を書いた

## R15. ST64 への申し送りが、FR-136 の範囲を越えた決定（下書きの公開の経路・下書きの名前）を ST64 に渡している。ST63 への申し送りには、R7・R8 と、`choose` の Scenario を後で置き換えることが無い
- 成果物: docs/handoff/ST64.md（`## st62-promote-labels` の 3 つ目の箇条）・docs/handoff/ST63.md・design.md:161・:177
- 根拠:
  - ST64 は FR-136・FR-137 を満たす（docs/stories/INDEX.md:88）。FR-136（docs/requirements.md:1206）は「正式版の系統の S-01 か C-02 が入っている PC に…入れずに止める」で、新しく入れる人・携帯・配布元の側は対象にしない（:1209 の「C-01 は…こちらからは止められない」）。
  - 下書きを承認を経ずに公開できる経路は、配布元の守り（FR-135 ★ 2026-11-21 補足。ST62）の穴である。「番号の下書きの名前を変えるか」は ST61/ST62 の配布物の形の決定で、ST64 の上流では決められない。
  - docs/handoff/ST63.md は 20 件の頁だけに触れ、応答の大きさの上限（R7）と入れ替えの取り違え（R8）が無い。ST63 で選び方が変わると、ST62 の Scenario「今の更新の確認は…数えない」（`choose` を名指し）が成り立たなくなることも書かれていない。
- kind: conflict
- 提案: 下書きの公開の経路は R1 と一緒に ST62 の問いへ戻す。ST64 への申し送りは「FR-136 で受けられるのは PC の上書きだけ」に絞る。ST63 への申し送りに R7・R8 と、ST62 の `choose` の Scenario を置き換えることを足す。
- 処置: escalated Q7 —— 下書きの公開の経路は Q7 の問いに入れ（R1）、配布物の名前を `<番号>-build` にした（D6（仮））。docs/handoff/ST64.md を FR-136 の記しと 0.1.x の手での入れ替えに絞った。docs/handoff/ST63.md に答えの上限（R7）・入れ替えの取り違え（R8）・ST62 の更新の確認の Scenario を置き換えることを足した

## R16. 本文だけが言い、Scenario が言っていないもの（小さいもの）
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md・specs/dependency-vulnerability-scan/spec.md
- 根拠:
  - 正典の「印（タグ）の名前で…」にあった「木が浅ければ祖先を見る前に通さない」は REMOVED で落ちた。新しい「ラベルを付けられるのは、main の番号で…」（spec:44-50）は「main の祖先」を見るが、浅い木の扱いも、その Scenario も無い（落ちた Scenario「浅い木では、印の判定は通らない」の代わりが無い）。
  - spec:211「run の名前にラベルと番号を出す」と spec:11「台本は配布元のリポジトリを引数で受け、使い捨てのリポジトリに向けて走らせられる」に、Scenario が無い。
  - spec:517「壊れた版を出したときは…main で直し、次の番号へラベルを動かして直す手順を、配る手順の文書に持つ」（Q3）は、spec:242-244 の文書の Scenario が見る 4 つの語に入っていない。
  - dependency-vulnerability-scan:10 の「PostgreSQL の minor の遅れは、ラベルの操作を止めない」に、`label.yml` について Scenario が無い（:35-37 は `nightly.yml` だけを見る）。
- kind: technical
- 提案: 浅い木の Scenario を「ラベルを付けられるのは…」に足し、残りは既にある Scenario の THEN に 1 語ずつ足す（run の名前・急ぎの直しの節・`label.yml` に `check-pg-minor` が無い）。
- 処置: fixed 5.1 —— Scenario「浅い木では、ラベルの判定は通らない」「ラベルの操作のスクリプトは、渡したリポジトリにだけ要求を出す」「ラベルの workflow は、PostgreSQL の minor の遅れの検査を呼ばない」を足した。run の名前と急ぎの直しの節は既にある Scenario の THEN に足した。tasks 5.1・6.1・9.1・10.1 が名指しする

## R17. 1 つの Scenario に主張を束ねているものがある
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md
- 根拠:
  - :16-20「承認の後に、下書きの配布物を組み直さずに公開リリースへ置く」は THEN（公開リリースを作る要求・SHA-256 が同じ）と AND（組み立ての命令を呼ばない）の 3 つを持つ。
  - :152-155「正式版のラベルを付けると…」は、通常のリリースになる・名前の 4 つ・SHA-256 が同じ・消す要求が無い、の 4 つを持つ。
  - :176-179・:171-174 は、判定の要約と手順の後の行の両方を 1 本で見る。片方だけが満たされても、試験の書き方によっては緑になる。
- kind: technical
- 提案: 少なくとも「組み立ての命令を呼ばない」と「判定の要約」は独立した Scenario に割る。
- 処置: fixed 6.1 —— 「組み立ての命令を呼ばない」と、判定の要約（前の番号へ戻す・ベータ版も動く）を独立した Scenario に割り、正式版のラベルを付けたときの Scenario を通常のリリースになることだけにした

## R18. spec に実装の関数名が入っている
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md:149
- 根拠: Scenario「今の更新の確認は…」の WHEN が「Rust の `choose` と携帯の `UpdateCheck.choose`」を名指す。関数名を変えるだけで spec が偽になり、ST63 が選び方を作り直すと名前が残る（R15）。
- kind: technical
- 提案: 「サーバの更新係・PC の収集アプリ・携帯の収集アプリが、公開リリースの一覧から新しい版を選ぶとき」と振る舞いで書く。関数名は tasks 8.1 にだけ置く。
- 処置: fixed 8.1 —— Scenario の WHEN を「サーバの更新係・PC の収集アプリ・携帯の収集アプリが、その一覧から新しい版を選ぶ」と振る舞いで書き、関数名は tasks 8.1 にだけ置いた

## R19. 新しく書いた文に、ハーネスの内部の呼び名と一般語の言い換えが残っている
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md・specs/record-envelope/spec.md・specs/dependency-vulnerability-scan/spec.md・design.md
- 根拠:
  - `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` は 30 件を出す。正典から写しただけの行（鍵を作る「台本」の :296・:340-345 など）を除くと、新しく書いた行は次のとおり。
    - 「台本」（スクリプト）: distribution:11・:40、design.md:35・:140・:148・:163
    - 「候補の番号を受ける口」「番号を受ける口」（コマンドの引数・モード）: record-envelope:5、dependency-vulnerability-scan:5・:16・:20・:24・:28・:33
    - 「配った印」: distribution:79・:252・:283-286、record-envelope:12
  - 同じ新しい文の中で「Git タグ `build-<番号>`」（:47）と「番号の印 `build-*`」（:252・:515）が混ざり、同じ物を 2 つの呼び名で指している。review/deep.md R17 は「印」を「Git タグ」に直すとした。
- kind: technical
- 提案: 新しく書いた行で「台本」→ スクリプト、「…を受ける口」→ `--candidate` のオプション・モード、「印」→ Git タグにそろえる。Requirement の名前（MODIFIED の「配った印 v* は…」）は正典の名前のまま残してよい。
- 処置: fixed design.md —— 新しく書いた行の「台本」をスクリプトに、「…を受ける口」を `--candidate`・`--number` のオプションに、「配った印」を記録のタグ・配ったリリースのタグにそろえた。`scripts/wording.py` に残る行は正典から写した Requirement と Scenario の名前・本文だけ（distribution の鍵を作るスクリプトの節・開発版と番号の印の Scenario）

## R20. review_triage が FAIL: escalated とした 6 件（R2・R3・R5・R6・R10・R14）が deep.md に無い。deep.md には「効く先」も無い
- 成果物: openspec/changes/st62-promote-labels/deep.md
- 根拠:
  - `python3 scripts/review_triage.py . st62-promote-labels` → `[FAIL] deep.md R2/R3/R5/R6/R10/R14: escalated なのに deep.md に R<n> が無い`・`triage: FAIL (6 件)`。
  - deep.md（48 行）は Q1〜Q9 の問いと推奨の答えだけで、どの Q がどの R から来たか、答えがどこ（specs・design・tasks）に効くかを持たない。観点 1 の突き合わせは、deep-questions.json の context と spec の導出元から辿った。
- kind: technical
- 提案: deep.md の各 Q に、出所の R（例: Q6 ← R2・R3、Q7 ← R6、Q1 ← R5・R14、Q2 ← R10）と効く先を足し、triage を通す。
- 処置: fixed deep.md —— deep.md の Q1・Q2・Q6・Q7 に、もとになった指摘の id を `出所:` の行で書いた（答え待ちの印は変えていない）

## R21. ST62.md の完了の判定 1 つ目「配布元に並ぶ」は、Q6 の推奨（最初の本物の公開は ST63・ST64 の後）と合わない
- 成果物: docs/stories/ST62.md（完了の判定）・proposal.md（要件へ戻すもの）
- 根拠:
  - ST62.md の完了の判定は「その番号の組み立てが…配布元に並ぶ」。
  - design D12（design.md:110-114）と tasks 11.1（tasks.md:112）は、使い捨てのリポジトリでしか並べない。
  - proposal は「record の段が決める」として持ち越しているが、確認バッチと archive の判定は今の完了の判定を読む。
- kind: defer
- 提案: Q6 の答えを受けた record の段で、完了の判定を「使い捨ての配布元で」に直す。推奨と違う答えなら、そのままでよい。

---
- 処置: fixed proposal.md —— proposal の「要件へ戻すもの」に、完了の判定 1 つ目を Q6 の答えに合わせて record の段で直すことを書いた（stories.json はこの段で直さない）。tasks 11.1 は使い捨ての配布元で確かめる

## 観点ごとの該当なし・確かめた範囲

- 観点 1（deep の決定の写り）: Q1〜Q9 の推奨は、どれも対応する Scenario がある（Q1: spec:22-30、Q2: :36-38、Q3: :69-72、Q4: :171-174、Q5: :176-184、Q6: :237-244、Q7: :477-541、Q8: dependency-vulnerability-scan:15-29、Q9: :199-207）。覆した当初案の残りは無い。数値を含む決定は無い（Q2 の 90 日・100 個は推奨でない側）。食い違いは R1（Q7 の得の文）と R20（deep.md の形）だけ。
- 観点 6: 該当なし（`spec --draft` の段で、`--answers` ではない）。
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）。proposal の Impact が挙げる ch28・st30・ch27 は、ファイルの重なりで Requirement の重なりではない。`origin/main` の ch21 の distribution delta（「更新を確かめる問い合わせは…」）も ST62 の Requirement と別物と確かめた。
- 観点 2（Scenario の検証可能性）: 指摘は R9・R16・R17。上記のほかの Scenario は、終了コード・要求の有無・SHA-256・名前で真偽が決まる形になっている。
- 観点 3（置き場）: 指摘は R10・R18。proposal の Capabilities（distribution・record-envelope・dependency-vulnerability-scan）は `specs/` のディレクトリ 3 つと一致する。INDEX.md の capability 表に無い `dependency-vulnerability-scan` は、INDEX.md の訂正（2026-12-03）と proposal に理由がある。この 2 つの食い違いは無い。
- 観点 4（tasks）: 指摘は R12・R13。各 `- [ ]` はコマンドと rc を持つ。件数の下限（5.1 の 7・6.1 の 23・7.1 の 26）は、各 Task が名指す印の数と合う。名指しの台本（`tools/check-vulns.py`・`check-released-migrations.sh --self-test`・`check-guards.sh --repo`）はどれも今ある。Task 9.1 で外す `version.sh plan` を呼ぶのは `release.yml:21` と `check-guards.sh:326・:384` だけで、どちらも 9.1 の範囲。
- 観点 5（Story と要件）: check_chain の観点 8 は通る。指摘は R21。satisfies に無い capability は INDEX の訂正が持つ（前倒しではない）。
- 観点 8（文）: 指摘は R19（新しく書いた行だけ。正典から写した行は外した）。
- GitHub の振る舞いに依る主張の確かさ:
  - **公式文書を引いて確かめたもの**（2026-12-03 に取得）: 下書きは push できる人にしか一覧に出ない・push できる人はリリースを作り編集できる（R1・R5）、`bypass_actors` はルールセットに書き込める人にしか返らない（R2）、リポジトリ変数は協力者の権限で書ける（R3）、immutable releases は配布物とタグを固める（R4）、ルールセットの規則に `creation` の型がある（`rules` の文書の `type: creation`。D13 の「作成を拒む」は規則として書ける）、`PATCH releases/<id>` の `draft: true` は文書にある（「true makes the release a draft」）。
  - **確かめていないもの**: GitHub Actions を bypass にしたときに効く範囲（R2）、下書きへ戻したときにタグが残り一覧から消えるか（D14・tasks 11.2 が持つので R にしない）、承認の画面から判定の要約が見えるか（design Risks・tasks 11.3 が持つので R にしない）、配布物を上げ直したときの指紋（R1 の経路 2）。

---

# spec --answers Q2 の確かめ（2026-12-03。観点 6 の席）

推奨で書いた版（HEAD `b3dfa4cde`）からの作業木の差分（`git diff`）を、Q2 の答え「ラベルの無い番号は 90 日で消す」・FR-135 ★ 2026-12-03 の 2 行・`docs/audit/2026-12-03-st62-fr135-consistency.md` の C2・C3 (a)〜(d)・C7・K1 と突き合わせた。

| コマンド | 結果 |
|---|---|
| `openspec validate st62-promote-labels --strict` | `Change 'st62-promote-labels' is valid` |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109。Q2 と無関係） |
| `python3 scripts/check_scenarios.py . st62-promote-labels` | `scenarios: FAIL (担保なし 78 件)`。まだ書いていない試験の印。Q2 で増えた 9 本は、どれも名前が一字一句 tasks.md に出る（`grep -F` で確かめた） |
| `python3 scripts/review_triage.py . st62-promote-labels` | 追記の前は `triage: OK`。R22〜R33 を足した後は `triage: FAIL (12 件)` —— どれも「処置が無い」（処置は呼び出し元が付ける） |
| `python3 scripts/spec_overlap.py candidates . st62-promote-labels` | `[]`（0 件）。観点 7: 該当なし |

Scenario の数: distribution 116（HEAD の 107 + 9）・record-envelope 5・dependency-vulnerability-scan 8 = 129。tasks.md の Global Constraints（129・116・新しい名前 78 = 69 + 9）と合う。
件数の下限: `number.sh` は今の印 9 本 + 3.3 の 7 本 = 16（3.3 の `-ge 16`）。`label.sh` は 5.1 が 11→12、6.x が 33→34、7.1 が 38→39 で、どれも 1 本ずつ増えて合う。Task 9 は `number.sh` の印を消さない。

## R22. 90 日を過ぎた番号へのラベルの断りが、ラベルを付けた番号にも当たる。答えの「ラベルの無い番号」の限定が落ち、Q4（前の番号へも動かせる）と食い違う
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md・design.md（D19）
- 根拠:
  - spec:596「IF 下書きの説明文に `ashiato-pruned:` の行がある、**または `ashiato-built-at:` から 90 日を過ぎている** THEN … その番号へラベルを付ける判定を通さず」。記録のタグ `v<番号>` の有無を条件にしていない。design.md:183（D19「ラベルの操作との取り合い」）も同じ。
  - spec:221「ラベルを、今指している番号より前の番号へも動かせる（付ける前の判定は新しい番号と同じに走らせる）」。前の番号は記録のタグを持つ番号なので、その番号が 90 日を過ぎていると、Q4 の答えで動かせるはずの番号へ戻せない。ベータ版で 90 日を超えて試した番号を正式版へ上げることもできない。
  - 本人の答えと FR-135 ★ 2026-12-03（requirements.md:1206）が後からラベルを付けられなくするのは「札を一度も付けていない番号」だけで、「札を一度でも付けた番号の組み立て…は消さない」。D19 の余白（90 日で断り 91 日で消す）は、消される番号を守るためのもの。記録のタグのある番号は消されないので、断る理由がない。
  - あわせて: D17 の書く順（design.md の D17）は記録のタグを公開リリースの作成の後に打つので、その間で apply が落ちて 90 日を越えると、走らせ直しは断られ、先行公開の下書きだけが残る。
- kind: technical
- 提案: 90 日の断りを「記録のタグ `v<番号>` が無く、`ashiato-built-at:` から 90 日を過ぎた番号」に限る（spec:596・D19・tasks 5.1）。記録のタグを持つ 90 日を過ぎた番号へ正式版を戻せることを示す Scenario を足す。
- 処置: fixed D19 仮 —— spec の消す手順の Requirement の断りを「記録のタグ `v<番号>` が無く 90 日を過ぎた番号」に限り、Scenario「記録のタグのある番号には、90 日を過ぎても正式版のラベルを戻せる」を足した。D19（仮）に同じ限定と、apply が記録のタグの前で落ちたまま 90 日を過ぎた場合の扱いを書いた。tasks 5.1 も直した

## R23. 消す日数が文によって違う。Requirement の名前と MODIFIED の本文は「90 日を過ぎると消す」、ADDED の本文は「91 日を過ぎ」
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md
- 根拠: spec:589 の Requirement の名前は「…90 日を過ぎると配布物を消し…」、spec:693（MODIFIED「番号を付けた組み立ては…」）は「90 日を過ぎると消す」、spec:592 は「91 日を過ぎ…配布物を消す」。導出元の注（spec:599）は 91 日を余白と説明するが、SHALL の文どうしが別の数を言っている。MODIFIED の文に合わせて 90 日で消す実装でも、下の R24 のとおり Scenario は落ちない。
- kind: technical
- 提案: MODIFIED の文を「（D19 の余白を含めて）91 日を過ぎると消す」か「消す手順の Requirement に従って消す」にし、日数を 1 か所（spec:592）に寄せる。Requirement の名前は「90 日で」のままでよいが、本文と矛盾しない言い方にする。
- 処置: fixed D19 仮 —— MODIFIED の本文から日数を外し、消す手順の Requirement（91 日。90 日 + 余白 1 日と本文に書いた）を指す形にした。日数は ADDED の本文の 1 か所

## R24. 91 日の余白を固定する Scenario が無い。消す側の閾値を 90 日にした実装でも全部の Scenario が通る
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md
- 根拠: 消す側の Scenario は「92 日前 → 消す」（spec:601-605）と「90 日前 → 消さない」（spec:612-615）だけ。閾値を「90 日を過ぎたら消す」にした実装も、ちょうど 90 日前は「過ぎていない」ので両方を通る。ラベルの側は「91 日前 → 断る」（spec:632-635）で、こちらは 90 日を閾値に固定している。余白が無くなると、承認の後の判定を通った書き込みの途中で配布物が消える（D19 が余白を置いた理由）が、それを落とす試験が無い。
- kind: technical
- 提案: 消す側に「90 日を過ぎ 91 日を過ぎていない（例: 90 日 12 時間前の）ラベルの無い番号の下書きは消さない」を 1 本足す（`ASHIATO_NOW` で時刻を固定する）。ラベルの側は「91 日前 → 断る」で既に固定されている。
- 処置: fixed 3.3 —— Scenario「90 日を過ぎて 91 日を過ぎていない番号の下書きは、余白の間は消さない」（90 日と 12 時間前）を足し、「91 日を過ぎていない…」は 89 日前の「90 日を過ぎていない番号の下書きは消さない」に改めた。tasks 3.3 の印と下限（19）を直した

## R25. 「説明文の `ashiato-build:` の行を消さない」を、どの Scenario も見ていない
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md
- 根拠: spec:593 は消す手順で「説明文の `ashiato-build:` の行」を消さないとする（D8・`docs/handoff/ST64.md:7` が照らす番号の記録）。消す手順は説明文を書き換える（`ashiato-pruned:` の行を足す PATCH）が、spec:601-605 の THEN は「行を足す要求を出す」と「リリース・タグへの要求を出さない」だけで、PATCH の本文に `ashiato-build:` の行が残るかを見ない。説明文を `ashiato-pruned:` の行だけで上書きする実装も通る。「消した番号は…組み直さない」（spec:627-630）は 2 行を GIVEN に置くだけで、消す手順の出力ではない。
- kind: technical
- 提案: spec:601-605 の THEN に「説明文を書き換える要求の本文に、もとの `ashiato-build: 0.2.1 <commit>` と `ashiato-built-at:` の行が残る」を足す（R17 の型に合わせて別の Scenario にしてもよい）。
- 処置: fixed D19 仮 —— 消す Scenario の AND に「説明文を書き換える要求の本文に、もとの `ashiato-build:` と `ashiato-built-at:` の行が残る」を足し、SHALL に `ashiato-built-at:` の行も消さないと書いた

## R26. ラベルの判定の順（tasks 5.1・D16・D17）に、消した番号と 90 日を過ぎた番号の断りの位置が無い
- 成果物: openspec/changes/st62-promote-labels/tasks.md・design.md
- 根拠: tasks 5.1 の「順:」は「変数 → 浅い木 → タグが main の祖先 → 説明文の commit → 5 つの配布物を取り寄せて検査 → …」で、Q2 の断りは印の一覧の末尾（「消した番号と 90 日を過ぎた番号にはラベルを付けない」）にだけある。D16（design.md:152-154）・D17 の `plan` の行にも無い（D19 の「D16 に加えて」だけ）。消した番号の下書きは配布物が無いので、配布物の検査より後に置くと「配布物が欠けた」で先に落ち、spec:635 の「消した番号か 90 日を過ぎた番号であることが示され」を満たさない。
- kind: technical
- 提案: tasks 5.1 の順の、配布物の取り寄せより前（説明文の commit を見る所）に「`ashiato-pruned:` の行 → `ashiato-built-at:` から 90 日」を置き、D16 にも 1 行足す。
- 処置: fixed 5.1 —— tasks 5.1 の順の、説明文の commit を見た直後・配布物の取り寄せの前に Q2 の断りを置き、D16 と D19（仮）にも書いた。spec の SHALL に「配布物を取り寄せる前に」を書き、「消した番号にはラベルを付けない」の THEN に取り寄せる要求を出さないことを足した

## R27. Q2 で足した Scenario のうち 2 本が、別々の場合を 1 本に束ねている
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md
- 根拠:
  - spec:617-620「作った日時の行の無い下書き・読めない記録のタグ・開いていない変数では、何も消さない」は 3 つの偽の配布元を 1 本にしている。どれも取り消せない削除の歯止めで、試験が 1 つの場合しか作らなくても印は 1 つで済む。
  - spec:632-635「消した番号と 90 日を過ぎた番号にはラベルを付けない」は 2 つの場合で、THEN が「消した番号か 90 日を過ぎた番号であることが示され」と「か」でつないでいる。
  - spec:637-640（workflow）は THEN（最後の手順が `prune`）と AND（組み立てと置く job の条件が `no`）の 2 つの主張を持つ。
- kind: technical
- 提案: R17 と同じく、場合ごとに Scenario を割る（少なくとも削除の歯止めの 3 つ）。tasks 3.3・5.1 の印と `-ge` の下限も合わせて直す。
- 処置: fixed 3.3 —— 削除の歯止めを 3 本（作った日時の行が無い・記録のタグを読めない・変数が開いていない）、ラベルの断りを 2 本、workflow を 2 本に割った。tasks 3.3・5.1 の印と下限（number 19・label 14/36/41）、Global Constraints の本数（135・122・84）を直した

## R28. 「下書きごと消えれば D19 の反転条件で上流へ返す」が指す反転条件が D19 に無い。下書きごと消えると K1 が戻る
- 成果物: openspec/changes/st62-promote-labels/design.md・tasks.md・premises.md
- 根拠:
  - design.md:196（Risks）と tasks 11.6 は「下書きごと消えれば D19 の反転条件で上流へ返す」。D19 の反転条件（design.md:185）は「最初の公開の前から消すことを求める」「`created_at`」「run が長く起きない」の 3 つで、下書きごと消える場合を持たない。
  - premises P19 の確かさの欄は「外れても下書きごと消える側で、番号の記録（タグ `build-*`）は残る」とするが、下書きが消えると `ashiato-pruned:` の行も消え、`number.sh complete` は下書きが無いので `complete=no` を返す（今の `number.sh:117-127`）。消した番号が同じ commit から組み直される（監査の K1）。外れたときに失うものの見積もりが足りない。
- kind: technical
- 提案: D19 の反転条件に「配布物を全部消すと下書きのリリースも消える（11.6）→ 消した印を下書きでなく別の場所（例: 1 つ配布物を残す・別の記録）に置き直す」を足し、P19 の確かさの欄に K1 が戻ることを書く。
- 処置: fixed D19 仮 —— D19（仮）の反転条件に「配布物を全部消すと下書きのリリースも消える（11.6）→ 消した印を下書きでない所へ置き直すか配布物を 1 つ残す」を足し、Risks と P19 の確かさの欄に K1 が戻ることを書いた

## R29. D19 は「下書きの `created_at` が何の日時かは確かめていない」、P19 は公式文書を引いて「commit の日時」と書く
- 成果物: openspec/changes/st62-promote-labels/design.md・premises.md
- 根拠: design.md:178「下書きの `created_at` が何の日時かは確かめていない」・:185 の反転条件「下書きの `created_at` が下書きを作った日時だと確かめられ…」。premises.md:26（P19）「リリースの `created_at` は下書きを作った日時でなく、リリースに使った commit の日時を表す」（公式文書の読み）。読みと確かめの区別はあるが、D19 の文は P19 を引かず、反転条件は公式文書の読みと逆の向きを待っている。
- kind: technical
- 提案: D19 の該当の文を「公式文書は commit の日時とする（P19。下書きで実物は確かめていない）」にし、P19 を名指す。
- 処置: fixed D19 仮 —— D19（仮）の文を「公式文書の読みでは commit の日時（P19。下書きの実物では確かめていない）」にし、反転条件にも P19 と逆向きであることを書いた

## R30. 人間の確認待ち 11.6 が、使い捨てのリポジトリを消す 11.4 の後に並ぶ
- 成果物: openspec/changes/st62-promote-labels/tasks.md
- 根拠: tasks.md:132（11.4）「終わったら使い捨てのリポジトリを消す」、tasks.md:134（11.6）「11.2 のリポジトリで…（11.4 の後にリポジトリを消すので、11.4 より前に行う）」。順を本文の注で逆にしていて、上から順に進めると 11.6 のリポジトリが無い。
- kind: technical
- 提案: 11.6 を 11.4 の前（11.3 の後）へ移すか、リポジトリを消す手順を 11.4 から最後の項目へ移す。
- 処置: fixed: 11.6 を 11.4（使い捨てのリポジトリを消す）の前に移し、本文の注を消した

## R31. `docs/briefs/ST62-pr.md` の Scenario の数が Q2 の前のまま
- 成果物: docs/briefs/ST62-pr.md
- 根拠: docs/briefs/ST62-pr.md:42「Scenario は 120 本（`distribution` 107・…）。新しい名前の 69 本」。tasks.md:13 と spec は 129・116・78。同じファイルの :41 は Q2 に合わせて直してある。
- kind: technical
- 提案: :42 を 129・116・78 に直す。
- 処置: fixed proposal.md —— docs/briefs/ST62-pr.md の本数を 135・122・84 に直した

## R32. ST62.md の完了の判定 4 つ目「90 日で消え」に、D19 の「変数を開けるまで消さない」の但し書きが無い
- 成果物: docs/stories/ST62.md（完了の判定）
- 根拠: docs/stories/ST62.md:108「正式版かベータ版の札を一度も付けていない番号の下書きの組み立ては 90 日で消え…」。D19（design.md:182）は変数 `ASHIATO_LABELS_OPEN` が `1` になるまで消さず、本物の配布元で開けるのは ST63・ST64 の後（D12）。確認バッチと archive の判定は、本物の配布元で何も消えていないことを未達と読みうる。完了の判定 1 つ目は「この Story では使い捨ての配布元で確かめ」と但し書きを持つ（R21 の処置）。
- kind: defer
- 提案: record の段で、4 つ目にも「この Story では使い捨ての配布元で確かめ（tasks 11.6）、本物の配布元で消し始めるのは変数を開けた後（D19（仮））」を足す。D19 が仮のまま覆れば、そのままでよい。
- 処置: rejected: 完了の判定 4 つ目は「消える」ことの判定で、D19（仮）の確かめは tasks 11.6 の使い捨ての配布元で行うので、本物の配布元で消えていないことは未達にならない（openspec/changes/st62-promote-labels/tasks.md:132 の 11.6 が確認バッチの項目になる）。この段（spec --answers）は Story を直さないので、但し書きは次に Story を直す段で足すかを決める。元の文: 完了の判定は stories.json の生成物で、この段（spec --answers）は要件と Story を直さない。次の record の段か確認バッチで、4 つ目に「この Story では使い捨ての配布元で確かめ（tasks 11.6）、本物の配布元で消し始めるのは変数を開けた後（D19（仮））」を足すかを決める

## R33. MODIFIED の Requirement の名前「番号を付けた組み立ては、…下書きのリリースに残し、上書きしない」が、本文の「ラベルの無い番号の配布物は 90 日で消す」と食い違って読める。本文に古い「消し方は ST62 で決める」も残る
- 成果物: openspec/changes/st62-promote-labels/specs/distribution/spec.md
- 根拠: spec:685 の名前「番号を付けた組み立ては、番号の印と配布元の下書きのリリースに残し、上書きしない」（spec:174 も名前で引く）。spec:693 は「…ラベルを一度も付けていない番号の下書きの配布物は、90 日を過ぎると消す」。消すのは組み立て（配布物）で、残るのは下書きのリリースと印なので、名前の「組み立ては…残し」は Q2 の後は覆した側を言う。archive の後は正典の名前になる。spec:700「消し方は札を作る ST62 で決める（docs/handoff/ST62.md）」は Q2 で決まった後も残り、次の行の ★ ST62 とだけ合っている。
- kind: technical
- 提案: 名前を変えない（MODIFIED は名前で当てる）なら、spec:693 の前に「名前の『残し』は、番号の印と下書きのリリースを指す。ラベルの無い番号の配布物は消す」と言い切る。spec:700 の「消し方は…ST62 で決める」は「消し方は ST62 で決めた（下の ★ ST62）」にする。
- 処置: fixed D8 —— MODIFIED の本文に「名前の『残し』は番号の印と下書きのリリース（説明文を含む）を指し、ラベルの無い番号の配布物は消す」と書き、「消し方は ST62 で決める」を「決めた（下の ★ ST62）」にした（名前は MODIFIED の当てに使うので変えない）


---

# spec --answers Q2 の確かめ（第 2 回。R22〜R33 の処置の後）

| コマンド | 結果 |
|---|---|
| `openspec validate st62-promote-labels --strict` | `Change 'st62-promote-labels' is valid` |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)` |
| `python3 scripts/check_scenarios.py . st62-promote-labels` | `scenarios: FAIL (担保なし 84 件)`。Q2 で増えた 15 本は、どれも名前が一字一句 tasks.md に出る（`grep -F`） |
| `python3 scripts/review_triage.py . st62-promote-labels` | `triage: OK`（R34 を足す前） |
| `python3 scripts/spec_overlap.py candidates . st62-promote-labels` | `[]`（0 件）。観点 7: 該当なし |

Scenario の数: distribution 122（107 + 15）・record-envelope 5・dependency-vulnerability-scan 8 = 135。新しい名前は 84（69 + 15）。tasks.md:13 と docs/briefs/ST62-pr.md:42 に合う。
件数の下限: `number.sh` は今の 9 本 + 3.3 の 10 本 = 19（`-ge 19`）。`label.sh` は Q2 で 3 本増え、5.1 が 14・6.x が 36・7.1 が 41 で合う。check-guards の workflow の 2 本は 3.3 が名指す。
R22（90 日の断りを記録のタグの無い番号に限る）・R23・R24・R25・R26・R27・R28・R29・R30・R31・R33 の処置は、spec・design（D16・D19（仮））・tasks・premises P19・brief に入っていることを確かめた。

## R34. 台帳 provisional.jsonl の D19 の chosen が、R22 の処置（記録のタグのある番号は 90 日を過ぎても断らない）を持たない
- 成果物: openspec/changes/st62-promote-labels/provisional.jsonl
- 根拠: provisional.jsonl の D19 の `chosen` は「…ラベルの判定は 90 日まで、消すのは 91 日を過ぎてから」のまま。design.md:184（D19（仮））と spec の ADDED の IF 文は、R22 の処置で「記録のタグ `v<番号>` が無く 90 日を過ぎた番号」だけを断り、記録のタグのある番号は断らないとした。確認バッチで本人が読む台帳の文は、ラベルを付けた番号も 90 日で断る（R22 の前の形）と読める。`keeps` の「境目の 1 日」も同じ。
- kind: technical
- 提案: D19 の `chosen` に「ラベルの判定は、記録のタグの無い番号を 90 日で断る（記録のタグのある番号は断らない）」と書く。
- 処置: fixed D19 仮 —— provisional.jsonl の D19 の chosen に「記録のタグのある番号は 90 日を過ぎても断らず消さない」と取り寄せの前に断ることを、keeps に Q4 を止めないことを書き足した

