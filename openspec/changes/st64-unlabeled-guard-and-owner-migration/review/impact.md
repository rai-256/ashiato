# impact-review — st64-unlabeled-guard-and-owner-migration

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium, IMP-04 medium, IMP-05 low, IMP-06 low, IMP-07 low

## R1 — repair も実行ファイルを置き換えるので、「install だけ守る」では抜け道が残る
- 対象: impact.dependencies[D5].holds / evidence[E15]、impact.overview、impact.situations[rollback].can、design.md D5 の表（repair の行）
- 種類: 依存の見落とし
- 指摘: D5 は「実行ファイルを置き換えるのは install だけ」を `holds: yes` とし、E15（`crates/installer/src/main.rs:3108` の `"install" => …elevation_command` という振り分けの 1 行）を根拠にしている。この行は振り分けを示すだけで「ほかは置き換えない」を支えない。実物は逆で、`repair`（main.rs:2915〜）は末尾（:3036 付近）で `install(...)` を呼び、その中の `copy_program_files`（:2442・:2577）が実行ファイルをプログラムの置き場へ写す。design D5 の表の「repair・password・update-check｜掛けない｜実行ファイルを置き換えない」と Task 6.1 の「repair には掛けない」、およびその試験（6 つのサブコマンドを 1 本ずつ「掛けない」と固定）は、この前提に乗っている。壊れた状態（`PG_VERSION` があって設定か役割の記録が無い）で、PR や main の署名ファイルの無い `ashiato-setup.exe repair` を走らせると、守りを通らずに実行ファイルが入れ替わる。overview の「誤って入れても止まる」は repair の道では成り立たない。
- 直し方の案: D5 を `holds: no` にして IMP を 1 つ足し（repair は守りを掛ける、か、repair 内の install の手前に同じ確かめを置く）、overview・tasks 6.1 の「掛けない」表を直す。
- 処置: fixed: 依存 D5 を repair（holds: no。E22・E23 で install() と copy_program_files を引いた）にし、IMP-08（medium）と open.2 を足した。overview に repair の道を書いた。仕様（D5 の表・Task 6.1）は reading の段で直さず、IMP-08 の「仕様を直す」で本人に返す

## R2 — ST30 の `backup-install.sh` が同じ job で配る zip を入れる。D4 は backup-dir しか見ていない
- 対象: impact.dependencies[D4]、impact.targets[T2].searched
- 種類: 依存の見落とし
- 指摘: D4 は走っている ST30 を「サブコマンド backup-dir は今のまま走る」だけで `holds: yes` にしている（E12）。しかし ST30 の tasks（`openspec/changes/st30-daily-weekly-backup/tasks.md:11,109`）は、新しい `tools/release/backup-install.sh` を CI の `install-windows` job に足し、「配る zip でインストールし」と書く。ST64 の後は、同じ runner に先の段が正式版の系統を入れた時点で配る zip が止まる（D3 と同じ形）。ST30 の `install-check.sh` 系の確かめ・`ASHIATO_SETUP_TEST_STOP_AT` の差し込みも、守りより前に止まる順序を決める必要がある。ST64 の design D8 の表（直す道具の一覧）に backup-install.sh が無い。先に merge した側がもう一方を壊すのに、どちらにも直す Task が無い。
- 直し方の案: D4 に「ST30 の CI 台本は配る zip を続けて入れる」を足して `holds: no`、D8 の表と handoff（`docs/handoff/ST30.md` か tasks）に backup-install.sh を足す。
- 処置: fixed: 依存 D15（ST30 の backup-install.sh。holds: unknown・E25）を足し、IMP-01 に結んだ（deps・evidence・harm）。D8 の表と handoff への追記は IMP-01 の答えで仕様の段が直す

## R3 — IMP-07・D11 の前提が実物と違う（rust job は fetch-depth 0）
- 対象: impact.dependencies[D11]、impact.findings[IMP-07]、impact.evidence[E6]・[E16]
- 種類: 根拠
- 指摘: D11 は「CI の凍結の検査の段は浅い checkout でタグだけを取り寄せる。`de49710d1` を取り寄せないと落ちる」を `holds: no`、IMP-07 を「観測した」として置く。E6（`check-released-migrations.sh:27` のタグの列挙）と E16（呼び出し行）は、検査が何を数えるかを示すだけで、checkout の深さを示さない。実物は `.github/workflows/ci.yml:147-150` の `rust` job（:177 の検査はここ）が `fetch-depth: 0` で、`check-released-migrations.sh` 自身も浅い履歴なら「数えられない」と落ちる（:17-20）。`git merge-base --is-ancestor de49710d1 origin/main` は真。ci.yml:164 のコメント「checkout は浅く」は古い。したがって `de49710d1` は取り寄せなくても読め、IMP-07 の「直し忘れると main が赤」は今の CI では起きない（Task 9 の「足りなければ直す」で足りる）。`basis: observed` は不適で、書くなら「ci.yml:150 で全履歴」を根拠にした非該当。
- 直し方の案: D11 を `holds: yes` にして E に `ci.yml:150` を足し、IMP-07 は dismissed か削る。
- 処置: fixed: IMP-07 を消し、依存 D11 を holds: yes（E24 の fetch-depth: 0、de49710d1 は main の祖先）に直した

## R4 — 「追いついた」は位置の 1 本の外だし、P16 の根拠 E14 は送る順序を示さない
- 対象: impact.findings[IMP-04]、impact.dependencies[D12]、impact.memory[one_way_door 携帯]、impact.rules[R6]、premises P16
- 種類: 根拠 / 言い切り
- 指摘: (1) E14（`Outbox.kt:123` の `oldest()`）は doc コメントで「上限の見回りと知らせが使う」とある。「新しい記録が届いていれば、それより前は届いている」（design D10・P16）は送り出し側の読み順の話で、E14 は支えない。送りが古い順であることは `headStored`・`LocationService` の送り出しで確かめる必要がある（`head(limit, skip, maxVersion)` の skip・契約の版の飛ばしがあるので「新しいものだけ届いて古いものが残る」道が無いかも含めて）。(2) 携帯の未送信は位置・`heartbeats`・`drops`・`media-missing` が別の Outbox（`LocationService.kt:399-404,730,746,770`）で、`追いついた` は位置の Outbox だけを見る。memory の one_way_door は「未送信（位置・生存信号・破棄の報告）は戻らない。消す前に last-received で追いついたことを見る」と読め、位置が追いつけば生存信号・破棄の報告も追いついたかのように見える。生存信号は 6 時間ごと、破棄の報告は不定期なので、`追いついた` のまま未送信が残りうる。lost の harm は「最後の数分」と書くが、破棄の報告は「数分」で閉じない。(3) IMP-04 は「判定は助け」と軽くするが、表示が `追いついた` と出る誤りの向き（消してよいと見せる）は `まだ` が続く向きより重い。
- 直し方の案: 送り出しの順序を実物で確かめて E を差し替え、`追いついた` が位置だけであること・他の Outbox は見ないことを one_way_door と手順書の文に明記し、IMP-04 に偽の `追いついた` の向きを足す。
- 処置: fixed: E14 を送る順の根拠から外し（生存信号の列の行に替えた）、D12 を unconfirmed にした。IMP-04 の text・unknowns・harm と、取り消せない決定（携帯を消す）・lastrecv.4 に「判定は位置の列だけで、生存信号と破棄の報告の列は見ない」「重いのは誤って追いついたと出る向き」を書いた

## R5 — IMP-01 の「どれくらい困るか」が軽い。正典の Requirement との食い違いは spec に残る
- 対象: impact.findings[IMP-01].harm / options、impact.dependencies[D6]
- 種類: どれくらい困るか
- 指摘: harm の when は「Task 5 を直すとき」、link は「CH22 で本人が決めた範囲」、unknown は「検査が配る形の名前に依るか」。実物の正典（`openspec/specs/distribution/spec.md:3777`）は「配る形のサーバの zip を入れ、配る形の PC の収集アプリを設定せずに起こし 5 分置く」を求め、ST64 の spec の MODIFIED 4 本にこの Requirement は無い（`specs/distribution/spec.md:383-` の見出しで確認）。tasks の Task 5 は soak を試験の組み立てへ替える。結果は (a) archive 後の正典が配る形を 5 分動かすと書いたまま、台本は動かさない、(b) 配る形そのものの PC の収集アプリを外に繋がる状態で 5 分動かす確かめ（CH22 の目的）が CI から無くなる。who「本人だけ」は、この確かめが製品の配る物を見張る席である点を落としている。unknown の 2 つ目（置く段の検査が名前に依るか）は `soak-install.sh` を読めば分かることで、未確認のまま残す理由がない。options の 3 つ目（食い違いを受け入れる）は「下流から spec へ戻る辺が無い」ので、ここで決めないと下流の判断になる。
- 直し方の案: 選択肢 1 か 2 を決め、spec に MODIFIED を足す。harm の link に「配る形の収集アプリを 5 分動かす確かめが無くなる」を書き、`soak-install.sh` を読んで unknown を落とす。
- 処置: fixed: IMP-01 の harm を、CI から配る形の 5 分の確かめが消えること・#329 の型が確認バッチまで見えないこと・CH22 の本人の決定の範囲に書き直した。正典との食い違いは open.1 のまま

## R6 — IMP-05 / D2 の evidence が主張と別物
- 対象: impact.dependencies[D2]、impact.evidence[E20]、impact.findings[IMP-05]
- 種類: 根拠
- 指摘: 「一覧の答えが 64 KiB に収まる」の根拠に E20（`docs/handoff/ST63.md:3`「ラベルがどの番号を指すかの読み方」）を挙げているが、これは 64 KiB を示さない。実物の上限は `crates/update-check/src/lib.rs:8`（`MAX_RELEASES_JSON_BYTES = 64 * 1024`）で、取る件数は `crates/updater/src/lib.rs`（`RELEASES_URL` の `per_page=20`）。IMP-05 の「十数本に増えたとき」は 20 件固定の取り方と合わず、効くのは「1 リリースの大きさ」（資産 1 つ分の `browser_download_url`・`digest`・説明文）で、本数ではない。
- 直し方の案: E20 を lib.rs:8 と `RELEASES_URL` に替え、「20 件分の大きさ × 資産の増分」で見積もる形に書き直す。
- 処置: fixed: E20 を外し、E26（lib.rs:7 の 64 KiB）と E27（per_page=20）を根拠にした。IMP-05 の text・harm を 1 頁 20 件の形に直した

## R7 — 限定を落とした「見つけていない」が空欄の代わりに入っている
- 対象: impact.situations[rollback].cannot、impact.rules[R10].legit
- 種類: 言い切り
- 指摘: rollback の `cannot` と R10 の `legit` が「この分析では見つけていない」。rollback は守りを掛けないので、署名ファイルの無い前の版（0.1.x の署名なしの版）へ戻せるのは設計どおりの「できる」であり、`cannot` が空であることと矛盾しないが、「戻した先の版は署名を持たないことがある」という限定を落としている。移行後の本人の PC で戻したとき、前の版が署名無しだと、その版の PC の収集アプリは（0.1.x の範囲では守りが無いので）起きるが、新しい版は起きないという非対称が出る。situations の rollback `can` の文もここを書いていない（前の版の署名ファイルが「残っている」のは、前の版が署名つきのときだけ）。
- 直し方の案: rollback の `can` に「前の版が署名つきのときに限る」を足し、`cannot` に「署名の無い前の版へ戻すことは止めない」を書く。
- 処置: fixed: rollback の cannot を「前の版が 0.1.x なら守りの無いまま動く」に、R10 の legit を具体の文に直した

## R8 — 録画・使ってみる席の `claims` は main にあるものだけで確かめている
- 対象: impact.dependencies[D7]、impact.findings[IMP-06]
- 種類: 根拠
- 指摘: D7 の `holds: no` の根拠 E5（`tools/record-env.sh:203`）は `cargo build --release` の 1 行で、ST64 の後に「正式版の置き場で起こすと止まる」かはこの行からは言えない（試験の組み立て扱いか、正式版の系統の版番号になるかは `ashiato_build_stamp::channel` が決める。`crates/build-stamp/src/lib.rs:32` は `0.4.0` も `0.4.0-beta.2` も Official）。録画は本物の Windows を撮る席で、そこで起きない場合の被害（確認バッチの録画が撮れない）は IMP-06 の harm に書かれているが、E13（CH21 の design）の `tools/tsukau/` は main に無く（`git ls-tree origin/main` で 0 件）、「CH21 が先に merge したら」の分岐は予定を書いただけで、手当てが実在しない。
- 直し方の案: `record-env.sh` 側は Task 5 の検証に「署名ファイル無しで起きない」ことを Windows の実機で撮る手順を足し、CH21 は申し送りの先（`docs/handoff/CH21.md`）を今ある内容で書いておく。
- 処置: fixed: 依存 D7 を derived（D6・D8 を refs）にし、IMP-06 に「CH21 の tools/tsukau は今 main に無く、申し送りで手当てする」と書いた

## R9 — 高い重大度が 1 件も無いことは概ね妥当だが、IMP-03 の置き方は見直す余地がある
- 対象: impact.findings[IMP-03]、impact.overview、impact.problem
- 種類: 重大度
- 指摘: IMP-03 は、problem に挙げた 2026-11-19 の事故（本人の PC に PR の組み立てが入る）が、最初の本物のラベルまで 0.1.x のインストーラのまま起きうる、というこの Story の目的に直結する残りである。medium で「受け入れる」を既定にしているのは、Q6（本人の答え）に沿うので過ちではない。ただし `situations[mixed].cannot` と `scope.residual` では扱われても、`overview` の「この Story の後のインストーラでは止まる」は、配布済みの 0.1.x が本人の PC にある間は事故が止まらないという読みを前に出していない。high の基準（記録を捨てるか手で DB を触る以外に続けられない・気づけない・配った後では直せない）には当たらないので重大度は動かさなくてよいが、overview の先頭 1 文で「本人の機器が移るまでは今と同じ」と言う方が、本人が「同意する」ときの読みを間違えない。
- 直し方の案: overview の冒頭に「本人の機器が移るまでの間は 0.1.x のまま」を 1 文入れる（重大度はそのまま）。
- 処置: fixed: overview の冒頭に「本人の機器は移すまで今と同じ 0.1.x のまま動く」を入れた。IMP-03 は medium のまま（Q6 の答えに沿う）

