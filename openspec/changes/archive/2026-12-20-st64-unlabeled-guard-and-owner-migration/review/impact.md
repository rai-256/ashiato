# impact-review — st64-unlabeled-guard-and-owner-migration

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium, IMP-04 medium, IMP-05 low, IMP-06 low, IMP-08 medium, IMP-09 medium, IMP-10 medium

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

## 第 2 回（2026-12-11。Q7・Q8 の後）

## R10 — 「起動し直すと古いものを当たり直す」が、どの層でも走らず、evidence にも無い
- 対象: impact.findings[IMP-04]、impact.verification、impact.dependencies[D16]、design.md D10（2 つで見る理由）・tasks.md Task 13.1
- 種類: 根拠 / 確かめ方
- 指摘: Q7 の守りの要は「サーバを移した後に携帯を起動し直す → 飛ばしの印が消え、先頭から当たり直す → その後に届いた位置で `追いついた`」だが、これを支える evidence が無い。E28〜E30 は「どの理由で捨てるか」だけで、「印は Sender の中の変数で、起動で消える」は引いていない（実物は `Sender.kt` の `skipped`（:167）と、`LocationService.kt:1105` 付近で起動のたびに Sender を作り直すこと）。読んだ限りでは、記録の置き場については成り立つ（`nextBatch` が `skipped` を除いた先頭 200 件を取るので、起動の後に新しい位置が受け付けられたなら、それより前の記録は少なくとも 1 回その起動の後に送られている）。ただし確かめ方の側が追っていない。`impact.verification` の 3 行に、断られて残った記録のある携帯を起動し直して `追いついた` を見る場面が無い。Task 13.1 は新しい木の携帯が「断られない」記録を送るだけで（P16 は「見ない」と書く）、Task 12 はサーバと PC。つまり本人が消す前に頼る判定の、携帯側の半分は、予行でも単体試験でも走らない。生存信号・破棄の報告・原本の欠けの報告の置き場は、起動の後に全部当たり直したかが P24 のまま（IMP-04 の unknowns にはある）。IMP-04 は medium のままでよいが、「消すと戻らない」の唯一の手当てがこの手順なので、確かめ方に行が無いのは見逃せない。
- 直し方の案: Task 13 に、サーバが記録を断る状態（登録簿に無いソース）で積み、サーバを直して起動し直し、控えが消えて `追いついた` になる段を足し、`verification` にその行を足す。D16 の evidence に `Sender.kt:167`・`:213` を足す。
- 処置: fixed: E36（Sender.kt:167 の飛ばしの印はメモリにだけある）を IMP-04 の evidence に足し、起動し直して当たり直す試験がどの Task にも無いことを IMP-04 の unknowns・verify と impact.verification の 1 行に書いた。ほかの 3 つの置き場は P24 のまま未確認として残す

## R11 — IMP-10 の選択肢 2 は D23 の理由と逆で、「失うものは増えない」は確かめていない。止まるのは上限で捨てた記録だけではない
- 対象: impact.findings[IMP-10].options[2]・.harm.link・impact.situations / rules[R11]
- 種類: 言い切り / 閉じ方
- 指摘: (1) `harm.link` の「記録はもう携帯に無いので、待っても失うものは増えない」は IMP-10 自身の `unknowns`（見分けられるか未確認）と食い違う。見分けられないことこそ問題で、本人が「捨てられたのだろう」と読んで入れ直すと、携帯に残っている記録を捨てる向きの失敗になる。(2) 選択肢 2「控えが破棄の報告の範囲に入っていれば入れ直してよい」は、design D23 が自分で退けた方法（読み直した写真・アプリの利用など、後から積んだ出来事の古い記録は範囲の内側でも捨てられずに残りうる）そのもの。このまま手順書に書くと消せない取り返しのつかない欠けを呼ぶ。(3) 止まるのは上限で捨てた記録に限らない。携帯は生存信号・破棄の報告・原本の欠けの報告を断られても捨てず（`LocationService.kt:1134`、`OriginalLedger.kt:420`、`Sender.kt:69` の既定）、保持の上限は記録の置き場だけにかかる（`Retention.kt` 冒頭）。サーバが永久に受け付けない 1 件（形の壊れた生存信号など）が携帯に残れば、携帯にも残ったまま判定が戻らない。直す相手のいる残り方と、直しようのない残り方が同じ「まだ（断った記録が残っている）」で出る。
- 直し方の案: 選択肢 2 を外す（または「範囲に入っていても残っている可能性がある」と書く）。`harm.link` の断定を unknown に移し、3 の残り方を IMP-10 か新しい IMP に足す。
- 処置: fixed: IMP-10 の選択肢から「破棄の報告の範囲に入っていれば入れ直してよい」を外し、本人が消すサブコマンドの案に替えた。harm.link を「見分けを誤ると携帯に残る記録を失う」に直し、本文・derived・evidence（E30・E38）に、捨てない 3 つの置き場で受け付けられない 1 件が残る場合を足した

## R12 — IMP-09 の `verify` に当たる予行が tasks に無い。根拠の evidence も無い
- 対象: impact.findings[IMP-09].verify / .evidence、impact.dependencies[D21]、tasks.md Task 12.1
- 種類: 根拠 / 閉じ方
- 指摘: IMP-09 の verify は「CI の予行（owner-migration-windows）で、更新の後に 0.1.0 のサーバが知らない移行で止まることを見る」だが、Task 12.1 の手順は 0.1.0 を入れて新しい形へ更新し、そこで終わる。更新の後に 0.1.0 のサーバを起こす段は無い。IMP-09 も D21 も evidence が空で、「古いサーバが起きない」は要件の文（FR-117・FR-129）だけに立っている。実物では 0.1.0 の `lib.rs:309-312` の `migrate` が `migration_ledger::MigrateError` の ahead を返す形が見えるので、それを引けば足りる。ただし「更新が通った後は rollback が何もしない」の側は `main.rs:1672-1675`（更新の印が無ければ「戻すものはありません」）が支える。いまは verify が走らないので、`unknowns` にも書かれていない。
- 直し方の案: D21 / IMP-09 の evidence に上の 2 か所を足し、verify を Task 12 に実際に足す（更新の後に 0.1.0 のサーバを起こして止まることを見る段）か、予行はしないと verify に書く。
- 処置: fixed: IMP-09 の verify を「今の予行には更新の後に 0.1.0 のサーバを起こす段が無い」に直し、IMP-09 と D21 に E39（lib.rs:419 の ahead で終了コード 3）を足した

## R13 — 控えの書き込みの失敗が、中身の入力で起きうる。D22 は「その 1 件が後続を永久に止める」を作り直す
- 対象: impact.rules[R12]・impact.scenarios[S7]（not_when）・impact.dependencies（T9 の searched）・design.md D22
- 種類: 新しい帰結
- 指摘: これまで拒否は DB に何も書かなかったので、断られる 1 件は後続を止めなかった。`ingest.rs:178-183`・`:495-503`・`:640-650` は、DB に届くと 500 になる値（U+0000・空文字の識別子）を格納の前に断って、まさに「その 1 件が後続を永久に止める」を防いでいる。控えの行は、送られた論理ソース・端末の識別子・理由・`id` を書く。これらの文字列は拒否される 1 件のものなので、U+0000 や上限を超える長さを持ちうる（`unknown_source` などで断られた 1 件がその例）。書けなければ D22 は要求全体を 500 にし、収集アプリは何も取り除かずに送り直すので、その 1 件が同じ箱の後続を止める。S7 の `not_when`（権限の試験が全部の表に届く）と R12 は権限の失敗しか見ておらず、内容の失敗は spec・design・tasks のどれにも書いていない。T9 の `searched` も、取り込みの入力の検査（`validate`）を読んだとは書いていない。
- 直し方の案: 控えに書く文字列を、書く前に（NUL の除去・長さの上限で）必ず書ける形にすると仕様に足し、U+0000 を含む論理ソースで拒否された 1 件が控えられて 500 にならない Scenario を足す。足さないなら IMP を 1 つ足し、反転条件に「内容で書けない」を入れる。
- 処置: fixed: IMP-11（medium）を足した（控えに書けない値の 1 件が取り込みを止め続けうる。E40）。S7 の初期状態と起きる条件に足して IMP-11 に結んだ

## R14 — 控えは記録を消す操作で消えず、消す手段も無い。形 A の扉として載っていない
- 対象: impact.memory[5]（data_flow）、design.md D24、spec の Scenario「記録を消しても、控えは残る」
- 種類: 新しい帰結
- 指摘: 控えは端末・論理ソース・出来事の時刻を持つ（ソースがアプリの利用や位置のとき、いつ何をしていたかの印になる）。本人が「記録を消す」と、その記録は消えるが、断られた 1 件の控えは残る。さらに `id` の読めない・端末の読めない控えは受け付けられることが無いので、どの経路でも消えない（D21）。承認するのは本人だが、「消したものが完全には消えない」は私的データの扉で、`memory` では data_flow の 1 行（「記録を消す操作では消えない」）に埋もれ、`one_way_door` ではない。D24 は反転条件を持つが、消す手段が（手で DB を触る以外）無いことは書かない。
- 直し方の案: この行を one_way_door にし、「控えを消す操作は無い」「どれだけ残るか」を unknown に書く。または記録を消す操作で同じ端末・ソース・期間の控えも消す。
- 処置: fixed: memory に one_way_door の 1 行（控えは記録を消す操作で消えず、消す手段も無い）を足した

## R15 — 控えの表の量と、取り込みの受け口の費用を数えていない
- 対象: impact.targets[T8]・[T9].searched、impact.dependencies[D16〜D21]
- 種類: 依存の見落とし
- 指摘: 控えは受け付けられるまで消えず、期限も上限も無い。位置のソースが断られ続ければ 1 分に 1 行、90 日で 13 万行近く（携帯の上限で捨てられた分は消えない。R11）で、携帯は `nextBatch` が全部断られたときに全件を当たり直す（`Sender.kt:236-240`）ので、控えの回数と最後の時刻の更新が 5 分ごとに最大 200 行、各 1 件 1 トランザクションで走る。取り込みの 1 件ごとのトランザクションの費用・`last-received` の読みの費用・バックアップの大きさは、T8・T9 の searched に無く、Risks も「書き込みが増える」とだけ書く。D23 の「拒否が数か月直らないか、置き場が 2 GB に達したときだけ」は量の見積もりでもない。PC の収集アプリは断られたものを（6 つの理由も）全部残して送り直す（`sender.rs:4`）ので、PC の端末の行も同じように増え、`last-received` に PC の端末が「まだ」で並びうる（D17 は判定に使わないとだけ書く）。
- 直し方の案: `unknowns` に量の見積もりを書く（または試験で 1 万行の控えがあるときの取り込みと `last-received` の時間を取る）。PC の端末の扱いを D17 に 1 文足す。
- 処置: fixed: 依存 D22（取り込みの費用。holds: unknown・E41・確かめ方つき）と coverage.not_examined の 1 行を足し、D17 に PC の端末の行の扱いを足した

## R16 — 言い換えた「できる」と、証拠の無い主張が 2 つ
- 対象: impact.situations[mixed].can、impact.dependencies[D16]
- 種類: 言い切り / 根拠
- 指摘: `mixed.can`「0.1.x の携帯が断られたものも、新しいサーバが控える」は、起動し直すまで携帯は印のついた記録を送り直さないので、そのとおりになるのは起動の後だけ（`carryover.cannot` は書くが、`can` に限定が無い）。D16 の「生存信号と破棄の報告は捨てない」に当たる evidence は E30（破棄の報告）だけで、生存信号は `Sender.kt:69` の既定の値（`false`）で、`LocationService.kt` の 1 つの Sender には `dropPermanentlyRejected` が書かれていない。
- 直し方の案: `mixed.can` に「サーバを移した後に携帯を起動し直してから」を足す。D16 の evidence に `Sender.kt:69` を足す。
- 処置: fixed: situations[mixed].can に「起動し直して当たり直した後だけ」の限定を足し、D16 の evidence に E37（Sender.kt:69 の既定値）と E38 を足した

## 重大度のまとめ（第 2 回）
- high にすべきものは見つからなかった。IMP-09（戻せない）は、直しの版を待てばよい（記録は携帯と PC に残る）ので medium で足りる。IMP-10 は、止まるだけで失うのは R11 の見分けの誤りが起きたときだけ。IMP-04 は、手順の核が確かめられていない（R10）ので medium のうち重い側。R13 は、起きうる入力が確かめられたら medium 以上。
