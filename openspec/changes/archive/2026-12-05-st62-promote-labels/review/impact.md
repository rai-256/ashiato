# impact-review — st62-promote-labels

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium, IMP-04 low, IMP-05 medium, IMP-06 low, IMP-07 medium, IMP-08 low

## R1 — IMP-02 の「数本〜十数本」は楽観側で、上限を超える本数はもっと少ない見込み
- 対象: impact.dependencies[D2].affects / impact.findings[IMP-02].text・unknowns
- 種類: 根拠
- 指摘: E3（`crates/update-check/src/lib.rs:8` の 64 KiB）と、それが一覧全体にかかること（同ファイル 174 行、`update_status.rs:111`）は支えられている。しかし「数本〜十数本」の本数に根拠が無い。実物の GitHub の release の答えで測ると、配布物 1 つが約 1.75 KB（uploader の user オブジェクトが入るため）。1 公開リリース 4〜5 配布物で約 9〜10 KB になり、常に一覧にある開発版 `nightly` も同じ大きさを占める。つまり 64 KiB は、ラベル付きの公開リリースが 5〜6 本のあたりで超える見込み。「十数本」まで余裕があるように読める書き方は、Q6（最初の公開は ST63・ST64 の後）を急ぐ圧力を弱める。`basis: observed` は `guess` 寄り（コードは observed、本数は見積もり）。
- 直し方の案: 配布物 1 つあたりの大きさ（約 1.75 KB）から、本数を「5〜6 本前後」と書き直し、本数の部分は `guess` と分けて書く。
- 処置: fixed: IMP-02 の text・unknowns と依存 D2 の affects を「nightly と合わせて 5〜6 本前後（配布物 1 つ約 1.75 KB からの見積もり）」に直し、実際の配布元では測っていないことを unknowns に書いた

## R2 — IMP-01 は ST63 だけでなく、ST62 自身の `label.sh` の読み取りにも効く
- 対象: impact.findings[IMP-01].text・undefined / impact.dependencies
- 種類: 新しい帰結
- 指摘: design.md D6（行 87）・D17 では、`plan` / `apply` / `retract` / `verify-labels` が公開リリースの説明文の行 `ashiato-labels:` を「今のラベルの読み取り」として使う。書き込みの権限で行を書き換えられる（E18）ので、書き換えられた行で `plan` が「今の番号」「前へ戻すか」「ベータ版も動くか」を誤って出し、本人は承認の画面でその要約を見て承認する。D7 の「初めてラベルを付けるときだけ署名する」の判定も、この行の読み取りに依る。IMP-01 は「ST62 の間は、行を読む機器が無いので効かない」（harm.unknown）と書いているが、行を読む側は ST62 の `label.sh` 自身で、これは誤り。IMP-01 は ST63 の更新の確認だけの問題に見える書き方になっている。
- 直し方の案: IMP-01 の影響先に「ST62 の plan・apply が読む今のラベル」を足し、harm.unknown の「効かない」を直す。`label.sh` が行を記録のタグと照らして読むかを決める（承認の画面の要約が偽の状態に基づかないように）。
- 処置: fixed: 依存 D15（label.sh が説明文の行から今のラベルを読む。holds: no）と根拠 E19 を足し、IMP-01 の text・harm・refs に label.sh の判定と署名の判定が狂うことを書いた。仕様を直す案（行を記録のタグと照らす）を options に足した

## R3 — IMP-07 の「確かめていない」の先に、設定が組めなくなる行き止まりがある
- 対象: impact.findings[IMP-07] / impact.rules[R3].legit / impact.dependencies[D8]
- 種類: 新しい帰結
- 指摘: 今の `check-guards.sh` が見るのは `deletion` と `update`（`tools/release/check-guards.sh:30-31`）だけで、`creation` は見ない。design D13 はこれに `creation`（`v*` と `build-*` の両方）を足し、承認の後の job で 1 つでも落ちれば何も書かない。一方 `number.sh` は workflow の token で `build-*` を作る（`tools/release/number.sh:54`、E9）。例外が workflow の token に効かないと分かった場合の組み合わせは次の 2 つしかない。(a) `creation` を入れる → 番号付けが止まる。(b) `creation` を入れない → D13 の `rules` が落ち、ラベルの操作は鍵を使わず何も書かない。どちらでも ST62 の目的（ラベルを動かす）が成り立たない。IMP-07 の options は「確かめて、効かなければ例外の範囲を問い直す」だけで、(b) の側（ガードがその設定を要求する）に触れていない。R3 の `legit` も番号付けの停止しか書かず、ラベルの操作自身が動かなくなることは「かもしれない」止まり。
- 直し方の案: IMP-07 と R3 に「ガードが `creation` を要求するので、例外が効かないと両方が止まる」を足し、効かなかったときの代案（`build-*` の作成は規則から外すなど）を options に書く。
- 処置: fixed: IMP-07 の text・options と規則 R3 の legit に、作成を拒む規則を入れれば番号付けが止まり、入れなければ守りの確かめが落ちる両側の行き止まりを書き、規則を必須から外す案を足した

## R4 — D3 の「取り違えの入口に入らない」は、いまの配布元が空だから言えること
- 対象: impact.dependencies[D3].affects（holds: yes）
- 種類: 言い切り
- 指摘: `update_apply.rs:155` は `a.name.contains(latest)` で最初の公開リリースを拾う。`latest` は `choose`（`update-check/src/lib.rs:292-299`）が、プレリリースでない版の名前から選ぶ。`<番号>-build` はその候補に入らない（ここは正しい）。ただし design D6 の理由 3 が避けたい「`0.2.3` を探して `0.2.30-...` を拾う」は、`latest` が正式版の名前から来た場合に起きる。いまの配布元には公開リリースもタグも 1 つも無い（`gh api` で確認）ので入口が無いだけで、ST63 が正式版の名前の配布物を置くなど、D6 の反転条件が動くと、`0.2.30-build` を含む新しい公開リリースが一覧の先頭に来て取り違えが現実になる。
- 直し方の案: D3 の affects を「正式版の名前の配布物が一覧に無い間は」と限定し、ST63 への申し送りに `contains(latest)` を名前の完全一致にする直しを足す。
- 処置: fixed: 依存 D3 の affects を「ST62 の間は」に限り、ST63 が正式版の名前を置くと 0.2.30 を拾いうること（申し送り済み）を書いた

## R5 — IMP-05 の derived に飛躍があり、未配布の今は medium で足りるが「承認で見分ける手段」の確認が先
- 対象: impact.findings[IMP-05]
- 種類: 重大度
- 指摘: E15（`release.yml:117` の `sign-apk.sh`）は、今の経路が承認の後の job で鍵を使うことを示すだけで、「機械が merge する PR が workflow・スクリプトを書き換えられる」は IMP-05 自身が unknowns に置いた未確認の前提。それが外れれば消える。一方、鍵が外に出れば取り消せず（one_way_door）、同じ識別子での上書き更新を他人も作れる。根拠が薄いのに、危険は取り返しがつかない型なので、`high` でなく `medium` に置いたこと自体は妥当（今は入れた人がいない）。ただし `unknowns` が 1 件で、「Environment の deployment branch を `main` にしても、main へ入る PR の workflow の変更をだれが見るか（CODEOWNERS・必須レビュー）」が抜けている。options の「別の change で本人の merge だけにする」が、いつ入るかも書かれていない。
- 直し方の案: unknowns に main への merge の守りの現状（確認バッチ・自動 merge の範囲）を足し、options の別の change に番号か期限を付ける。
- 処置: fixed: IMP-05 の unknowns に main への merge の守りの範囲を足し、options の別の change を「最初に変数を開ける前に入れる」とした

## R6 — overview の「道は無い」は、変数をだれでも開けられることと食い違う
- 対象: impact.overview・impact.rules[R2]
- 種類: 言い切り
- 指摘: overview は「ST63・ST64 が済んで本人が変数を開くまでは、本物の配布元へ公開する道は無い」と書く。design D12 は、リポジトリ変数は書き込みの権限（エージェントも持つ）で変えられ、変数は「押し間違えを防ぐだけ」で守りの本体は承認だと明記している。つまり「本人が開くまで」でなく「開けられる人が開くまで」で、道が無いのではなく、承認が間に入るだけ。限定を落とした言い切り。R2 の `legit` 側も「変数を開ければ出せる」と書いており、overview だけが強い。
- 直し方の案: 「変数が開くまでは、ラベルの操作は何も書かない（変数は書き込みの権限で開けられるので、本人の承認が守りの本体）」に直す。
- 処置: fixed: overview・lost[2]・sections.lost の「道は無い」を「変数を開けるまで何も置かない（変数は書き込みの権限で開けられ、守りの本体は承認）」に直した

## R7 — 確かめ方の 3 行目が、IMP-06・07・08 の GitHub 側の振る舞いを全部抱え、前に確かめる席が無い
- 対象: impact.verification[2] / impact.findings[IMP-06・IMP-07・IMP-08]
- 種類: 新しい帰結
- 指摘: 1・2 行目の層は、偽の `gh` と bare の git、workflow の YAML の形の検査で、GitHub の実際の振る舞い（公開リリースを `draft: true` に戻せるか、ルールセットの例外が workflow の token に効くか、承認の画面から run の要約が見えるか）は起こせない。それを見るのは 3 行目の「人間の確認待ち」（確認バッチ）だけ。3 件とも結果しだいで設計（取り下げの形・ガードの内容・承認の見せ方）が変わるのに、`feasibility: unverified` のまま実装を進め、設計が変わると下流の直しが大きい。独立の席も「本人が見る」で、別の観点の席ではない。
- 直し方の案: 3 件の GitHub の振る舞いを、実装の前に本人が使い捨てのリポジトリで先に確かめる段を、tasks か IMP の `interim` に置く。
- 処置: kept: reading の段は tasks を書き換えない。GitHub 側の 3 つの振る舞いを実装の前に確かめるかは、open（未解決）の open.1 に出して本人に見せた

## R8 — IMP-03・IMP-06 の閉じ方の材料が「確かめる予定」で止まっている
- 対象: impact.findings[IMP-03].options / IMP-06.options（if_accepted・if_deferred の欄が findings の下に無い場合は acceptance）
- 種類: 閉じ方
- 指摘: IMP-06 の options は「使い捨てで確かめ、戻せなければ取り下げの形を問い直す」の予定だけで、いま進めて安全と言える手当て（取り下げ前でも公開済みの番号を書き換える手段が無い・取り下げができなくても公開済みの 0.1.x の機器には出ない）が書かれていない。IMP-03 も「受け入れる」か「ベータ版だけの番号は凍結から外す」かで、受け入れたときに同じ番号の移行の誤りを新しい移行で直す手順（`docs/release.md` のどこか）が実在するかを示していない。S4 は「main の CI が落ちる」までで、落ちたあと何をするかが無い。
- 直し方の案: S4 に「新しい移行の足し方」の手順の置き場を書く。IMP-06 には、取り下げが効かなくても進めて安全な理由（配布先に機器が無い・下書きへ戻せない場合に 0.1.x の確認が拾わない名前である）を書く。
- 処置: fixed: IMP-03 の options に新しい移行で直す手順を docs/release.md に書く案を足し、IMP-06 の unknowns に、最初の本物の公開より前に確かめれば取り下げる公開リリースはまだ無いことを書いた（どちらも medium / low で閉じ方の計画は求められない）

