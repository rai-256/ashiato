# ST62 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
ベータ版で試した番号を、組み直さずにそのまま正式版として公開できるようになる。本人がする操作は GitHub の承認 1 つで、承認するまで正式な鍵も配布元も動かない。最初の本物の公開は ST63・ST64 の後に本人が開く（推奨のまま進めた場合）。

<!-- prose impact.overview -->
本人の承認 1 つで、番号の下書きの配布物を組み直さずに正式版・ベータ版として公開できるようになる。できなくなるのは、タグ v* の push での公開と、-beta.N の版番号での公開。推奨のまま進めた場合、ST63・ST64 の後に変数 ASHIATO_LABELS_OPEN を開けるまで、ラベルの操作は配布元に何も置かない（変数は書き込みの権限で開けられ、守りの本体は本人の承認）。今の 0.1.x の機器はラベルを付けた番号を更新として出さない範囲にとどまる。

<!-- prose impact.problem -->
本人がベータ版で 1 週間試した 0.2.5 を正式版にしたいとき、今はタグ v* を push して組み直すので、試した物と出す物が別の組み立てになる。出す操作も、タグを作って push する手間がある（依頼 #352）。

<!-- prose uses[U1].title -->
ベータ版で 1 週間試した番号を、そのまま正式版にする

<!-- prose uses[U1].trigger -->
0.2.5 にベータ版のラベルを付けて 1 週間使い、問題が無かった。組み直さずに同じ物を正式版にしたい。

<!-- prose uses[U1].outcome -->
試した物とまったく同じ配布物が正式版になったと、SHA-256 と commit で確かめられる

<!-- prose uses[U1].without -->
タグ v0.2.5 を push して組み直すので、試した物と出す物が別の組み立てになる

<!-- prose uses[U1].steps[0].do -->
操作盤かエージェントに頼んで label.yml を op=move・label=official・number=0.2.5 で起こしてもらう

<!-- prose uses[U1].steps[0].see -->
run の名前「label move official 0.2.5」と、判定の要約（今の正式版 0.2.3 → 次 0.2.5・ベータ版は 0.2.5 のまま・効いている例外の一覧）

<!-- prose uses[U1].steps[1].do -->
GitHub の承認の画面で、要約を見て承認する

<!-- prose uses[U1].steps[1].see -->
承認の後の job が守りの設定を確かめ、検査を通し、公開リリース v0.2.5 の行を ashiato-labels: official beta に、v0.2.3 の行を空にする

<!-- prose uses[U1].steps[2].do -->
公開リリースの一覧を開く

<!-- prose uses[U1].steps[2].see -->
v0.2.5 が通常のリリースになり、配布物はベータ版で試したときと同じファイルのまま

<!-- prose walkthroughs[W1].title -->
ベータ版の番号を正式版にする・古い番号が断られる

<!-- prose walkthroughs[W1].scene -->
本人がベータ版で試した番号を正式版にしようとする。片方は main で移行を書き直す前の番号、もう片方は書き直した後の番号。

<!-- prose walkthroughs[W1].why -->
配った版どうしで移行の中身が違うと、どの版の DB かで中身が分かれる。付ける前に、その番号を配ったものとみなして全番号と main に照らすので、食い違う古い番号は断る。

<!-- prose walkthroughs[W1].figure.caption -->
ラベルを付ける前の照らし合わせ（番号と移行の名前は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
照らし合わせは通り、公開リリース v0.2.5 の配布物はそのまま。行が official beta になる

<!-- prose walkthroughs[W1].cases[1].result -->
移行の照らし合わせで落ち、何も置かない。正式版にするには新しい番号を待つ

<!-- prose walkthroughs[W1].exceptions[0].text -->
説明用の値。実際の番号と移行の構成は確かめていない

<!-- prose walkthroughs[W2].title -->
ベータ版を取り下げても、移行は配ったまま

<!-- prose walkthroughs[W2].scene -->
本人が 0.2.5 にベータ版を付けて試したところ、移行 M7 に誤りが見つかった。ベータ版を 0.2.4 へ戻し、0.2.5 を取り下げて M7 を直したい。

<!-- prose walkthroughs[W2].why -->
記録のタグは消さない決まりで、3 つの検査はこのタグを配った版として数える。取り下げは公開リリースを下書きへ戻すだけで、タグには触れない。

<!-- prose walkthroughs[W2].figure.caption -->
取り下げの後に残るもの（番号と移行の名前は説明用）

<!-- prose walkthroughs[W2].cases[0].result -->
凍結の検査は通る。次の番号でベータ版を付け直せる

<!-- prose walkthroughs[W2].cases[1].result -->
タグ v0.2.5 が残るので、移行の凍結の検査が main の CI で落ちる

<!-- prose walkthroughs[W2].exceptions[0].text -->
説明用の値。取り下げの GitHub の振る舞いはまだ確かめていない（IMP-06）

<!-- prose model.caption -->
ラベルの操作の流れ

<!-- prose sections.makes.tldr -->
本人の承認 1 つで、番号の下書きの配布物を組み直さずに正式版・ベータ版として公開する。

<!-- prose sections.change.tldr -->
外へ出す道がタグの push から、ラベルの操作の承認に変わる。

<!-- prose sections.lost.tldr -->
タグ v* の push での公開と、-beta.N の版番号での公開ができなくなる。

<!-- prose sections.uses.tldr -->
ベータ版で 1 週間試した番号を、承認 1 つでそのまま正式版にする。

<!-- prose sections.watch.tldr -->
一度ラベルを付けた番号の移行は、取り下げても書き換えで直さない。0.1.x の機器は更新に気づかない。

<!-- prose sections.findings.tldr -->
重大な問題はこの分析では見つけていない。中程度 5 件・軽い 3 件で、多くは本人の確認待ちで確かめる。

<!-- prose sections.rest.tldr -->
ラベルを読む更新の確認（ST63）と、本人の機器の移し方（ST64）は作らない。

<!-- prose features[move].summary -->
本人の承認 1 つで、番号の下書きを組み直さずに公開する

<!-- prose features[move].tldr -->
本人が承認すると、番号の下書きの配布物を同じファイルのまま、番号ごとの公開リリースへ置く。

<!-- prose points[move.1].text -->
GitHub Actions の手動実行 label.yml でラベル（official / beta）と番号を選ぶ。承認の後の job が下書きの配布物を取り寄せ、公開リリース v<番号> に置く。サーバと PC の配布物は下書きと SHA-256 が同じ

<!-- prose points[move.2].text -->
携帯の APK は、その番号に初めてラベルを付けるときに、署名していない APK へ正式な鍵の署名を足す。2 つ目のラベル（ベータ版 → 正式版）では署名し直さず、同じファイルを使う

<!-- prose points[move.3].text -->
正式な鍵を読むのは承認の後の job で、そのとき走るのは main の workflow とスクリプト。main に入った変更が鍵を読み出す手順を足せば、承認した回に鍵が外に出うる（Q1 のどちらの案にも残る）

<!-- prose points[move.4].text -->
書く途中で落ちたら、走らせ直すと揃っていない所だけを足す。置いた配布物は上書きしない

<!-- prose features[check].summary -->
main の番号で配布物が揃い、移行・送信契約・脆弱性の検査を通るものだけ

<!-- prose features[check].tldr -->
下書きに配布物が揃った main の番号だけに付けられる。検査に落ちれば何も置かない。

<!-- prose points[check.1].text -->
付けられるのは、タグ build-<番号> が main の祖先を指し、下書きの説明文の commit が同じで、5 つの配布物が揃い配布物の検査を通る番号だけ

<!-- prose points[check.2].text -->
古い番号へ付ける前に、その番号をラベル付きとみなし、ラベルのある全番号と main の HEAD を相手に移行と送信契約の版を照らす。食い違えば断る。main 側で、まだ配っていない移行を書き直した後だと、その前の番号には付けられない

<!-- prose points[check.3].text -->
脆弱性の検査は配る 4 つの配布物の許諾の一覧に載る依存だけを、その番号の commit のロックファイルで見る。例外は検査するときの main の osv-scanner.toml を使い、効いた行を判定の要約に出す。判定と承認の後の両方で走る

<!-- prose features[record].summary -->
初めて付けた番号に、消さない注釈つきのタグ v<番号> を打つ

<!-- prose features[record].tldr -->
初めてラベルを付けた番号に、注釈つきのタグ v<番号> を打ち、二度と消さない。

<!-- prose points[record.1].text -->
初めてのラベルで、その番号の commit に注釈つきのタグ v<番号>（注釈 ashiato-label: <ラベル> <日時>）を打つ。2 つ目のラベルでは打ち直さない

<!-- prose points[record.2].text -->
3 つの検査はこのタグを今の数え方（v[0-9]*）で配った版として数える。衛星の API の検査は注釈の日付を最初に配った日（6 か月の起点）として読む。最初にタグを打った番号で送信契約の版 1 が閉じる

<!-- prose points[record.3].text -->
記録のタグはラベルを他の番号へ動かしても取り下げても消えない。一度ベータ版を付けた番号の移行と送信契約は、以後ずっと配った版として固まる

<!-- prose points[record.4].text -->
ラベルを付けた配布物に、FR-136 の「ラベルを付けた」記しは足さない（中身の指紋を変えない）。最初の本物の公開は ST64 の後なので、記しの無いラベル付きの配布物は外に出ない。記しの形は ST64 が決める

<!-- prose features[labels].summary -->
公開リリースの説明文の行で、ラベルがどの番号を指すかを表す

<!-- prose features[labels].tldr -->
公開リリースの説明文の行 ashiato-labels: で、どのラベルがどの番号を指すかを表す。

<!-- prose points[labels.1].text -->
ラベルを動かすと、前の公開リリースの行から外し、先の行に足す。書いた後に全部の公開リリースを読み直し、正式版が付けた後にちょうど 1 つ・ベータ版が 1 つまでを確かめる

<!-- prose points[labels.2].text -->
正式版を一度も持ったことの無い公開リリースは先行公開（prerelease）。正式版を付けると通常のリリースになり、正式版が去っても戻さない

<!-- prose points[labels.3].text -->
ラベルは前の番号へも動かせる。判定の要約に「前の番号へ戻す」と今と次の番号を出す。正式版がベータ版より新しい番号へ動くと、ベータ版も同じ番号へ動く（ベータ版を一度も付けていなければ付かない）。ベータ版を経ずに正式版を付けられる

<!-- prose points[labels.4].text -->
今の更新の確認（ST57。本人の PC と携帯の 0.1.x）は <番号>-build の名前を新しい版に数えないので、ラベルを付けても「更新あり」は出ない。ラベルを読む確認は ST63、本人の機器の入れ替えは ST64

<!-- prose features[guards].summary -->
承認の前に判定を見せ、承認の後に配布元の設定を確かめてから書く

<!-- prose features[guards].tldr -->
判定は読むだけで鍵を持たない。承認の後に、配布元の設定を確かめてから書く。

<!-- prose points[guards.1].text -->
判定の job は Environment も鍵も持たず、承認の job の前にある。書く要求を出さない。要約にラベル・今の番号・次の番号・効いている例外を出す

<!-- prose points[guards.2].text -->
承認の後の job は、書く前に、承認者が本人の Environment release（配る対象は枝 main）・v* と build-* の作成・削除・付け替えを拒むルールセット・管理者が承認を飛ばせない設定を確かめる。落ちれば鍵を使わず何も書かない

<!-- prose points[guards.3].text -->
ルールセットの例外の一覧は workflow の token では読めないので、例外が GitHub Actions だけかは、本人が管理者の資格情報で check-guards.sh owner を走らせて確かめる

<!-- prose points[guards.4].text -->
設定を全部入れても、書き込みの権限があれば下書きを公開にすることと、公開リリースの説明文（ラベルの行）を書き換えることはできる。エージェントの資格情報も今は書き込みの権限を持つ

<!-- prose points[guards.5].text -->
リポジトリ変数 ASHIATO_LABELS_OPEN が 1 でなければ、ラベルの操作は何も書かずに終わる。変数を開けるのは最初の公開の前に本人。誤って開かないための仕掛けで、守りの本体は承認

<!-- prose features[ops].summary -->
ラベルの無い公開リリースは下書きへ戻せる。急ぎの修正は次の番号。ラベルの無い番号は 90 日で消す

<!-- prose features[ops].tldr -->
ラベルの無い公開リリースは下書きへ戻せる。急ぎの修正は main で直して次の番号へ動かす。

<!-- prose points[ops.1].text -->
取り下げ（label.sh retract）は、ラベルの行が空の公開リリースを本人の承認を経て下書きへ戻す。記録のタグと下書き build-* は消さない。ラベルが付いていれば断る（先に動かす）

<!-- prose points[ops.2].text -->
正式版の急ぎの修正は main で直して次の番号へ正式版のラベルを動かす。別の枝は作らない。出したくない変更が main に入っていれば、main で戻してから次の番号を待つ

<!-- prose points[ops.3].text -->
番号の下書きとタグ build-* は上書きしない。下書きを作るときに、作った日時の行 ashiato-built-at: を説明文に書く。ラベルを付けた番号の下書きは消さない。下書きの配布物の名前は <番号>-build にする

<!-- prose points[ops.4].text -->
正式版かベータ版のラベルを一度も付けていない番号（記録のタグ v<番号> の無い番号）は、作った日時から 91 日を過ぎると、番号付けの job の最後で下書きの配布物を消す。下書きのリリース・説明文の行・タグ build-* は残す。消した配布物は戻らない

<!-- prose points[ops.5].text -->
迷う所は消さない側に倒す: 作った日時の行が無い下書き（この変更より前の物）と、記録のタグを読めないときは消さない。変数 ASHIATO_LABELS_OPEN は見ない。この変更が main に入った後に組んだ番号は、最初の本物の公開（ST63・ST64 の後）より前でも 91 日で消える

<!-- prose points[ops.6].text -->
消した番号（説明文に ashiato-pruned: の行がある）は、番号付けを走らせ直しても組み直さない。ラベルの判定は、消した番号と、記録のタグが無く 90 日を過ぎた番号を、配布物を取り寄せる前に断る。記録のタグのある番号は 90 日を過ぎても断らない（前の番号へ戻せる）

<!-- prose points[ops.7].text -->
消す手順が落ちても、番号の job は落とさず、組み立てと置く job は走る。落ちたことは run の注釈（::error::）と要約に、番号と落ちた要求で出る。消し損ねた分は次の番号付けの run でまた消す

<!-- prose features[artifacts].summary -->
配布物は許諾と commit で示すソースの場所を持つ。タグ push の公開は外す

<!-- prose features[artifacts].tldr -->
正式版・ベータ版の SOURCE.txt は組み立てた commit を示す。タグの push で公開する道は外す。

<!-- prose points[artifacts.1].text -->
ラベルを付けた配布物のソースの場所は、その番号を組んだ commit の 40 桁。許諾と依存の一覧の決まりは今のまま

<!-- prose points[artifacts.2].text -->
開発版は nightly の 1 つの先行公開のリリースのまま。どのリリースも決めた名前の 4 つの配布物を同じ版番号で並べ、<番号>-build の名前の 4 つはラベルの配布物の検査を通る

<!-- prose points[artifacts.3].text -->
携帯の APK の識別子と鍵の決まり（正式版・ベータ版は dev.ashiato.collector、開発版は .dev）は今のまま。正式な鍵の置き場は枝 main にだけ開き、ラベルの操作の承認の後にだけ渡す

<!-- prose points[artifacts.4].text -->
タグ v* の push で組んで公開する release.yml と、その判定 version.sh plan を外す。タグの push で起きる workflow は置かない（記録のタグの push で古い組み立てが走らないように）

<!-- prose impact.scenarios[S1].result -->
判定で断られ、何も置かない

<!-- prose impact.scenarios[S1].lost -->
0.2.3 をそのまま正式版にすること

<!-- prose impact.scenarios[S2].result -->
何も書かずに終わる

<!-- prose impact.scenarios[S2].lost -->
ST63・ST64 の前に配ること

<!-- prose impact.scenarios[S3].result -->
例外が workflow の token に効けば通る。効かなければ番号付けが止まる（確かめていない）

<!-- prose impact.scenarios[S3].lost -->
番号付けとラベルの操作（効かない場合）

<!-- prose impact.scenarios[S4].result -->
main の CI が落ちる

<!-- prose impact.scenarios[S4].lost -->
M7 をその場で直すこと

<!-- prose impact.scenarios[S5].result -->
判定で、配布物を取り寄せる前に断られ、何も置かない

<!-- prose impact.scenarios[S5].lost -->
0.2.3 の組み立てをそのまま正式版にすること

<!-- prose impact.rules[R1].legit -->
ラベルの無い古い番号を正式版にしたいとき、その後 main で未配布の移行を書き直していると断られる

<!-- prose impact.rules[R2].legit -->
推奨のままなら、本人が ST63・ST64 の前に本当に配りたくなっても出せない（変数を開ければ出せる）

<!-- prose impact.rules[R3].legit -->
例外が workflow の token に効かないと、作成を拒む規則を入れれば番号付けとラベルの操作がタグを作れず、入れなければ守りの確認が落ちてラベルの操作が止まる（効くかは確かめていない）

<!-- prose impact.rules[R4].legit -->
ベータ版で誤りが見つかった番号を取り下げても、その移行と送信契約の形は書き換えで直さず、新しい移行・新しい版で直すことになる

<!-- prose impact.rules[R5].legit -->
タグの push で出す道は無くなるが、配布元にまだリリースが無く、代わりにラベルの操作がある

<!-- prose impact.rules[R6].legit -->
正当な利用で止まる場面は、この分析では見つけていない（ラベルを外すだけの操作は作らない）

<!-- prose impact.rules[R7].legit -->
ベータ版にもしなかった 3 か月より前の番号を、後から正式版にしたくなっても付けられない。新しい番号で出し直す（本人が選んだ代償）

<!-- prose impact.findings[IMP-01].title -->
ラベルの行は、書き込みの権限で承認を経ずに書き換えられる

<!-- prose impact.findings[IMP-01].text -->
公開リリースの説明文は書き込みの権限で編集できる。この Story の label.sh も今のラベルをこの行から読むので、書き換えられると判定の要約と「初めてなら署名」の判定が狂う。ST63 の更新の確認が信じれば、承認を経ずにラベルが動いて見える

<!-- prose impact.findings[IMP-02].title -->
0.1.x の機器は、ラベルを付けた番号に気づかず、公開リリースが増えると一覧を読めなくなる

<!-- prose impact.findings[IMP-02].text -->
<番号>-build はプレリリースの版として読まれ、「更新あり」が出ない。公開リリースは消さないので、サーバの更新係と PC は一覧の 64 KiB の上限を、nightly と合わせて 5〜6 本前後で超える見込み

<!-- prose impact.findings[IMP-03].title -->
取り下げても、その番号の移行と送信契約は配ったまま固まる

<!-- prose impact.findings[IMP-03].text -->
ベータ版を一度付けた番号は、取り下げても記録のタグが残る。その番号の移行と送信契約の誤りは、書き換えでなく新しい移行・新しい版で直すことになる

<!-- prose impact.findings[IMP-04].title -->
未配布の移行を書き直した後は、その前の番号にラベルを付けられない

<!-- prose impact.findings[IMP-04].text -->
古い番号へ付ける前の照らし合わせが、main の HEAD と中身の違う移行を見て断る。新しい番号で出し直すことになる

<!-- prose impact.findings[IMP-05].title -->
承認の後に走る main の中身が、正式な鍵を読み出しうる

<!-- prose impact.findings[IMP-05].text -->
本人が承認した回には、その時の main の label.yml とスクリプトが鍵を受け取る。Q1 の案 A / B で鍵を開く場所が変わるが、この経路はどちらにも残る

<!-- prose impact.findings[IMP-06].title -->
取り下げが GitHub でどう効くかを確かめていない

<!-- prose impact.findings[IMP-06].text -->
公開リリースを下書きへ戻す API が、タグを残したまま効くか、一覧から消えるかは確かめていない

<!-- prose impact.findings[IMP-07].title -->
タグの作成を拒むルールセットが、番号付けのタグ作成も止めうる

<!-- prose impact.findings[IMP-07].text -->
例外を GitHub Actions にしたとき workflow の token に効くかを確かめていない。効かなければ、作成を拒む規則を入れると番号付けとラベルの操作がタグを作れず、入れないと守りの確認が落ちてラベルの操作が止まる

<!-- prose impact.findings[IMP-08].title -->
承認の画面に判定の要約が出るかを確かめていない

<!-- prose impact.findings[IMP-08].text -->
判定の要約が承認の画面から見えなければ、本人は run の名前（label move official 0.2.5）だけを見て承認することになる

<!-- prose impact.scope.covers[0].text -->
本物の配布元と使い捨てのリポジトリの両方で、ラベルの操作と取り下げ

<!-- prose impact.scope.covers[1].text -->
ラベルを付けた番号を、移行・送信契約・衛星の API の検査が配った版として数えること

<!-- prose impact.scope.preconditions[0].text -->
ラベルを付けられるのは、main の番号で下書きに配布物が揃っているものだけ

<!-- prose impact.scope.preconditions[1].text -->
書くのは本人の承認の後だけ。守りの設定と変数 ASHIATO_LABELS_OPEN がそろっている場合に限る

<!-- prose impact.scope.preconditions[2].text -->
古い番号は、ラベルのある全番号と main の HEAD に照らして食い違わない場合だけ。脆弱性の検査は配る物に入る依存に限る

<!-- prose impact.scope.preconditions[3].text -->
ラベルの数は、正式版は付けた後ちょうど 1 つ・ベータ版は 1 つまでに限る

<!-- prose impact.scope.preconditions[4].text -->
消すのは、記録のタグ v<番号> が無く、作った日時の行から 91 日を過ぎた番号の下書きの配布物だけ。変数 ASHIATO_LABELS_OPEN に依らず、この変更が main に入った後の番号付けの run から消す

<!-- prose impact.scope.excludes[0].text -->
ラベルを読む更新の確認・開発版のラベル（ST63）

<!-- prose impact.scope.excludes[1].text -->
本人の 0.1.x の機器の移し方と、ラベルの無い組み立てを正式版の上に入れない守り（ST64）

<!-- prose impact.scope.residual[0].text -->
書き込みの権限で、下書きの公開とラベルの行の書き換えはできたまま残る（IMP-01）

<!-- prose impact.scope.residual[1].text -->
承認の後に走る main の中身が鍵を読み出しうる経路は残る（IMP-05）

