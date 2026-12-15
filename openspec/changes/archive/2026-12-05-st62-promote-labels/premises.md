# ST62 の前提（外の形式・振る舞い）

問いを立てる前に確かめたもの。確かさは story-upstream の 1〜5（1 言っただけ / 2 出所を示した / 3 辿った / 4 走らせた / 5 実物で再現した）。
2026-12-03 に確かめた。

| # | 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|---|
| P1 | 配布元（GitHub Releases の `rai-256/ashiato`）には、まだリリースも印（`v*`・`nightly`・`build-*`）も 1 つも無い | Q1・Q2（配った APK・公開した番号がまだ無いので、どちらを選んでも入れ直しや取り消しは起きない） | `gh release list -R rai-256/ashiato`・`git ls-remote --tags origin` | どちらも空 | 実物 | 5 |
| P2 | 今の正式な鍵の署名は、印 `v*` の push の workflow の公開の job（`release` Environment の承認の後）で、署名していない APK に `tools/release/sign-apk.sh` で足している | Q1（札を付けるときに足す案は、今の形の付け替えで済む） | `.github/workflows/release.yml:100-121` | そのとおり。署名の前に `check-guards.sh rules`・`approvals` を通す | 実物（repo） | 2 |
| P3 | 署名していない APK に、組み直さずに正式な鍵の署名を足せる | Q1（札を付けるときに足しても FR-135 の「組み直さずに」を守れる） | `tools/release/sign-apk.sh --self-test` を CI（`ci.yml:564`）が毎回走らせる | 通っている（使い捨ての鍵で署名し、証明書の指紋を照らす） | 実物（CI） | 4 |
| P4 | 番号ごとの下書き（印 `build-<番号>`）には、debug の鍵で署名した APK と、署名していない APK `ashiato-collector-<番号>-unsigned.apk` が並ぶ | Q1・Q2 | `tools/release/number.sh:57-65`（`expected_names`）・ST61 design D2（仮） | そのとおり | 実物（repo） | 2 |
| P5 | 正式な鍵を main の push の組み立てに開くと（ラベルの操作の後の手順でも、承認の後に走るのはその時の main の中身。R5）、main に入る変更（機械が merge する PR を含む）が鍵を読む手順を足せる | Q1（main で署名する案の代償） | ST53 への申し送り `docs/handoff/ST53.md:4-8`（ST52 IMP-01）・ST52 design D21（仮）「鍵を main に開かない（AI が書いた変更から鍵を読ませない）」 | そのとおり（経路の読み。悪用は試していない） | 実物（repo の文書） | 3 |
| P6 | リリースの 1 ファイルは 2 GiB 未満、1 つのリリースの配布物は 1000 個まで、リリースの全体の量と転送量に上限は無い。リポジトリあたりのリリースの数の上限は書かれていない | Q2（全部残す案の代償） | 公式文書 https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases の「Storage and bandwidth quotas」 | 全体の量の上限は無い。リリースの数の上限は書かれていない | 公式文書 | 2 |
| P7 | 番号 1 つ分の配布物は約 62 MB、製品に触れる merge は 30 日に約 27 回（月に約 1.7 GB） | Q2 | ST61 premises P2・P4（`openspec/changes/archive/2026-11-30-st61-auto-version-bump/premises.md`） | そのとおり（2026-11-22 の実測） | 実物 | 5 |
| P8 | 今の更新の確認（ST57。本人の PC と携帯の 0.1.x も同じ）は、公開リリース（下書きを除く）の**配布物の名前**から版を読み、`-beta.` を含まない版を正式版の候補に数える。タグ名は `nightly` かどうかにだけ使い、GitHub の先行公開（prerelease）の旗は見ない。更新の確認は既定で有効 | C2・Q4・Q6・Q9（ST63 までの間、ベータ版のラベルだけの番号を正式版の更新と取り違えない形・ラベルを戻しても今の確認には効かないこと） | `crates/update-check/src/lib.rs:93,211-245,292-311`（`asset_version`・`candidate_matches`）・携帯の `UpdateCheck.kt`（review/deep.md R3・R4。★ 当初「タグ名を読む」と書いたのは誤り） | そのとおり | 実物（repo） | 2 |
| P9 | 移行の凍結の検査・送信契約の版の検査・衛星の API の検査は、タグ `v[0-9]*` を「配った版」として数える（衛星の検査はタグの日付を「最初に配った日」とし、FR-95 の 6 か月の起点にする）。`build-*` と `nightly` は数えない。凍結と契約の検査は HEAD とだけ比べる | C1・C6（ラベルを一度でも付けた番号の記録を、3 つの検査が数える形。古い番号へ後から付けるときの関門） | `tools/check-released-migrations.sh:27,34-58`・`tools/check-contract-version.sh:118-143`・`tools/check-satellite-contract.sh:427-470` | そのとおり | 実物（repo） | 2 |
| P10 | タグ `v*` を消す・付け替えるのを拒むルールセットがあるかは、公開の前に `check-guards.sh rules` が見る。作成は見ない | C1・C4・Q7 | `tools/release/check-guards.sh:8-32` | そのとおり。`build-*` も作成も見ていない | 実物（repo） | 2 |
| P11 | 配布元（`rai-256/ashiato`、公開のリポジトリ）には Environment もルールセットも 1 つも無く、エージェントの資格情報は管理者権限を持つ | Q7（承認を経ない公開の経路）・C5 | `gh api repos/rai-256/ashiato/environments`（total_count 0）・`.../rulesets`（0 件）・`gh api repos/rai-256/ashiato --jq .permissions.admin`（true） | そのとおり（2026-12-03） | 実物 | 5 |
| P12 | 今の依存の脆弱性の全体の検査は落ちている。落としたのは画面の開発用の依存 2 つで、配る物には入らない | Q8 | `tools/check-vulns.sh` を走らせた（review/deep.md R9）・`openspec/changes/ch27-cross-spawn-upgrade/proposal.md` | rc=1 | 実物 | 4 |
| P13 | 下書きのリリースは、配布元に書き込める人にしか一覧に出ない | Q2 の harm.who（だれに見えるか）。どの loss もこれに載せない | ST61 premises P5（公式文書の読み。認証なしの確かめは ST61 tasks 12.1 で未完） | 出ない（読み） | 公式文書 | 2 |
| P14 | ルールセットの例外の一覧（`bypass_actors`）は、ルールセットに書き込める人（管理者）にしか返らない。workflow の token では読めない | D13（承認の後の job で例外を確かめられるか） | 公式文書 https://docs.github.com/en/rest/repos/rules の「Get a repository ruleset」（review/spec.md R2） | そのとおり。GitHub Actions を例外にしたとき、どの workflow・どの枝まで効くかは書かれておらず、確かめていない | 公式文書 | 2 |
| P15 | リポジトリ変数は、協力者（書き込みの権限）なら作り・変えられる | D12（変数 `ASHIATO_LABELS_OPEN` をだれが開けられるか）。loss を載せない | 公式文書 https://docs.github.com/en/rest/actions/variables（review/spec.md R3） | そのとおり。管理者を外しても書き込みの権限で開けられる | 公式文書 | 2 |
| P16 | 公開した配布物の固定（immutable releases）を入れると、公開したリリースの配布物とタグは変えられず消せない。題・説明文・先行公開の印は変えられる。配布元では今は無効。開発版の作り直し（`tools/release/publish-nightly.sh:36-47`）は公開済みの `nightly` の配布物を置き換えタグを強制で動かすので、固定とは両立しない | D6（公開した後に配布物を足さない形にする）・D13（固定は求めない）・Q7 | 公式文書（immutable releases）・`gh api repos/rai-256/ashiato/immutable-releases`（`enabled:false`。review/spec.md R4） | そのとおり。固定したリリースを下書きへ戻せるかは書かれておらず、確かめていない | 公式文書・実物 | 2 |
| P17 | 今の更新の確認（サーバの更新係・PC の収集アプリ）は、公開リリースの一覧の答えが 64 KiB を超えると読めないとして記録する。携帯は上限を持たない | D6（公開リリースを残し続けると、数本で上限を超える） | `crates/update-check/src/lib.rs:8,174`（review/spec.md R7。1 本の大きさは他のリポジトリの実測からの見積もり） | そのとおり（上限の行）。何本で超えるかは見積もり | 実物（repo） | 2 |
| P18 | PC の収集アプリの入れ替えは、選んだ版を名前に含む配布物を持つ公開リリースを、一覧の先から探す（`0.2.3` は `0.2.30-…` にも当たる） | D6（今の確認が拾う名前を、ラベルの公開リリースに置かない） | `crates/collector-windows/src/update_apply.rs:153-158`（review/spec.md R8） | そのとおり | 実物（repo） | 2 |
| P19 | 下書きのリリースの配布物は 1 つずつ消せ（`DELETE /repos/{owner}/{repo}/releases/assets/{asset_id}`）、消してもリリースとタグは残る。リリースの `created_at` は下書きを作った日時でなく、リリースに使った commit の日時を表す | D8・D19・D20（仮）（消すのは配布物だけ・90 日は下書きに書いた日時の行から数え、`created_at` を使わない） | 公式文書 https://docs.github.com/en/rest/releases/assets の「Delete a release asset」と https://docs.github.com/en/rest/releases/releases の「The created_at attribute is the date of the commit used for the release」（読み） | 配布物だけ消せる（読み）。`created_at` は使わない | 公式文書 | 2。消すこと自体は本人の答えで、この前提は「下書きとタグが残るか」だけに効く。外れて下書きごと消えると、番号の記録（タグ `build-*`）は残るが `ashiato-pruned:` の行も消え、番号付けが同じ commit から組み直す（監査の K1 が戻る）。その時は D19 の反転条件。確かめは tasks 11.6（使い捨てのリポジトリ） |

## 聞かずに決めるもの（C。spec の段で design の D（仮）にし、反転条件を書く）

| # | 決めること | 既定（扉を開けたままにする側） | なぜ聞かないか | 反転条件 |
|---|---|---|---|---|
| C1 | ラベルを一度でも付けた番号の記録 | 番号に初めて正式版かベータ版のラベルを付けたとき、消せず動かせない**注釈つき**のタグを 1 つ打つ（作った日時と、どのラベルかを持つ。review/deep.md R7）。名前は凍結・送信契約・衛星の API の 3 つの検査が数える形にする（P9）。記録のタグを初めて push する change と同じ change で、タグ `v*` の push で組んで公開する `release.yml` を外す（R8） | 記録は追記のみ。消さない側に失うものは無い | —— |
| C2 | ラベルを配布元でどう表すか | ラベルを付けた番号ごとに、下書きと別の公開リリースを 1 つ作り、置くのは正式な鍵で署名した APK とサーバ・PC の配布物だけ（debug の鍵の APK は置かない。R8）。ラベルがどの番号を指すかは、公開リリースの説明文の行で読める形にする（ST63 の更新の確認が読む）。★ 2026-12-03 spec の段で直した（review/spec.md R4・R7・R8・P16〜P18）: 配布物の名前は、番号の下書きも公開リリースも、今の更新の確認が版として拾わない `<番号>-build` の形 1 組にする（正式版の名前で置き直さない）。0.1.x の機器には「更新あり」が出ない（移り方は ST64）。公開した後に配布物を足さないので、公開した配布物の固定を後で入れる道も残る（今は開発版の作り直しと両立しないので求めない）。`check-artifacts.sh` の正式版・ベータ版の `SOURCE.txt` の規則は FR-127 ★ 2026-11-21（commit で示す）に合わせる | 配った物がまだ無く（P1）、形は後で変えられる。要件は design に任せている（FR-105） | ST63 の design が別の形を求める |
| C3 | 正式な鍵の署名をラベルを付けるときに足す場合（Q1 の推奨）の回数 | 番号ごとに最初のラベルのときに 1 回だけ署名し、署名した APK を残す。2 つ目のラベル（ベータ版 → 正式版）では署名し直さず同じファイルを使う（中身の指紋が同じ）。ST62 は FR-136 の「配布物へ記しを足す」を行わない（Q10 の本人の答え。D3）。最初の本物の公開は ST64 の後（Q6・D12）なので記しの無いラベル付きの配布物は外に出ず、記しの形は ST64 が決める（docs/handoff/ST64.md へ申し送る。R13） | 署名し直すと APK のファイルが変わり、完了の判定（指紋が同じ）を満たさない | —— |
| C4 | 印 `build-*` の守り | 印 `v*` と同じく、消す・付け替えるのを拒むルールセットに入れ、公開の前に `check-guards.sh` が見る（申し送り R3） | 既定は厳しい側 | 番号付けが印を作り直す必要が出た |
| C5 | ラベルを動かす操作の入口と承認 | GitHub Actions の手動実行（ラベルと番号を選ぶ。本人でも、エージェントや操作盤が起こしてもよい）。承認の要る job を run の先頭に置き、run の名前と要約にラベル・今の番号・次の番号・効いている脆弱性の例外を出す。本人の「操作 1 つ」はこの承認で、承認するまで鍵も配布物も動かない（今のタグ `v*` の守りを移す。FR-135 ★ 2026-11-21 補足。R15）。鍵を開く Environment は main の枝に向ける（R5。経路の残りは Q1・Q7） | 承認を省くと、push できる機械の資格情報でラベルを動かせる（壊してはいけないもの） | 本人が「起こすのも本人だけ」を求める |
| C6 | ラベルを付けられる番号 | 下書き（タグ `build-<番号>`）に配布物が全部揃い、説明文の commit とタグの commit が同じ番号だけ。付ける前に、その番号をラベル付きとみなして、既にラベルのある全番号と main の HEAD を相手に移行の凍結と送信契約の版の検査を走らせ、落ちれば何も置かない（R1）。依存の脆弱性の検査（範囲は Q8）も同じく落ちれば何も置かない | 完了の判定と FR-135 の補足のとおり。断る側は失わない | —— |
| C8 | ラベルを外す（どの番号も指さない）・ベータ版を経ずに正式版 | 外す操作は作らない（正式版はいつも 1 つの番号を指す）。ベータ版を経ない正式版は許す（FR-135 は「できる」） | 後から足せる（R11） | —— |
| C7 | 印 `v*` の push で組んで公開する今の流れ（ST61 の移る間の形） | 外す（REMOVED）。版番号の `-beta.<N>` の形も札を付ける側では使わない | 番号を札で表す形（FR-105）に置き換わる。配った物は無い（P1） | —— |
