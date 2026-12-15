# CH43 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
CI と開発のスクリプト（tools/）の判定が、出力の大きさや命令の終わる順で結果を変えなくなる。一致しているのに落ちる偽の赤で自動 merge が止まることと、否定の形の検査が違反を見逃すことが、この change で書き換えた行から無くなる。

<!-- prose impact.overview -->
tools/ の pipefail のスクリプトのうち、この change で書き換えた「… | grep -q」の行は、Linux の GNU grep では文書どおり、出力の大きさや終わる順で判定が変わらなくなる。Windows の Git Bash で同じになるかは確かめていない（IMP-03）。できなくなるのは、否定の形の検査が競合で違反を見逃して通ることで、この分析の範囲ではほかに見つけていない。head・grep -m・awk の exit の同じ型と、merge の後に足された同じ形は対象の外で、偽の赤は残りうる。

<!-- prose impact.problem -->
確認バッチの後の PR #516 で、chain の job の install-check.sh --self-test が、一覧に名前があるのに「--list に無い Scenario の印」で落ち、自動 merge が止まった。同じ原因の直しはこれまで 6 回、1 か所ずつだった。

<!-- prose uses[U1].title -->
確認バッチの後、PR が偽の赤で止まらない

<!-- prose uses[U1].trigger -->
確認バッチを終えて PR を出したら、CI の chain の job が「--list に無い Scenario の印」で赤になり、自動 merge が止まった（PR #516 と同じ）。印は一覧にちゃんとある。

<!-- prose uses[U1].outcome -->
同じ偽の赤で CI を走らせ直したり、原因を調べ直したりしなくてよい

<!-- prose uses[U1].without -->
偽の赤のたびに CI を走らせ直し、同じ原因を 1 か所ずつ直す繰り返しが続く

<!-- prose uses[U1].steps[0].do -->
この change の後に、同じ PR の CI を走らせる

<!-- prose uses[U1].steps[0].see -->
chain の job の install-check.sh --self-test が、一覧の大きさや終わる順に関係なく通る

<!-- prose uses[U1].steps[1].do -->
自己試験の出力を見る

<!-- prose uses[U1].steps[1].see -->
大きな一覧での照合が 20 回とも通り、-q に戻した写しが落ちたことが試験の中で確かめられている

<!-- prose walkthroughs[W1].title -->
大きな一覧の先頭で一致したとき

<!-- prose walkthroughs[W1].scene -->
CI が install-check.sh --self-test を走らせ、--list の一覧から Scenario の名前を照合する。名前は一覧の先頭にある。

<!-- prose walkthroughs[W1].why -->
pipefail の下ではパイプの終了コードが「最後に失敗した命令」のもの。grep -q が先に終わると、まだ書いている左の命令が書き込みで失敗する。-q を外せば grep は最後まで読むので、この失敗が起きない。

<!-- prose walkthroughs[W1].figure.caption -->
照合の書き方と結果（一覧の大きさは説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
grep が一致で読むのをやめ、左の命令が書けずに失敗し、パイプ全体が失敗になる。名前はあるのに die に落ちる

<!-- prose walkthroughs[W1].cases[1].result -->
grep が最後まで読むので左は書き終えて成功し、照合は成功する

<!-- prose walkthroughs[W1].cases[2].result -->
名前があっても照合は失敗する。左の命令の失敗を判定から消さない

<!-- prose walkthroughs[W1].exceptions[0].text -->
値は説明用。依頼の行の実際の一覧は 5,917 バイトで、だから「ときどき」落ちる

<!-- prose walkthroughs[W2].title -->
否定の形の検査が違反を見つけるようになる

<!-- prose walkthroughs[W2].scene -->
Windows の CI で install-check.sh が「! sc.exe qc サービス | grep -Eiq 'docker|wsl' || die」のような検査を走らせる。

<!-- prose walkthroughs[W2].why -->
否定の形は、パイプの失敗を「語が無い」と読む。競合で左が落ちると、語があっても「無い」と読んでしまう。

<!-- prose walkthroughs[W2].figure.caption -->
違反の語が出力の先頭にあるとき

<!-- prose walkthroughs[W2].cases[0].result -->
grep -q が一致で終わり、左が書き込みで失敗してパイプが失敗、! で真になって検査が通る（手元で 200 回中 200 回見逃した）

<!-- prose walkthroughs[W2].cases[1].result -->
今と同じく通る

<!-- prose walkthroughs[W2].cases[2].result -->
赤になる。この PR で起きたら止めて本人に聞く（IMP-01）

<!-- prose walkthroughs[W2].exceptions[0].text -->
Windows の Git Bash で左がネイティブの .exe のときも同じ競合が起きるかは確かめていない（IMP-03）

<!-- prose model.caption -->
この change が直すもの

<!-- prose sections.makes.tldr -->
tools/ の「… | grep -q」を、grep が最後まで読む形に書き換え、偽の赤と見逃しを無くす。

<!-- prose sections.change.tldr -->
偽の赤で自動 merge が止まらなくなり、否定の形の検査が違反を見逃さなくなる。

<!-- prose sections.lost.tldr -->
否定の形の検査が、競合でたまたま通ることは無くなる。違反があれば赤になる。

<!-- prose sections.uses.tldr -->
確認バッチの後の PR が、--list の照合の偽の赤で止まらない。

<!-- prose sections.watch.tldr -->
隠れていた違反が Windows の CI で赤になったら、止めて本人に聞く。

<!-- prose sections.findings.tldr -->
中程度が 3 件（merge が止まりうる・後の同じ形が残る・Windows は未確認）。重大は無い。

<!-- prose sections.rest.tldr -->
head・grep -m・awk の exit と、CI への常設は作らない。試験の置き場は AI に任せた。

<!-- prose features[match].summary -->
照合を関数にまとめ、grep が最後まで読む形にする

<!-- prose features[match].tldr -->
依頼の 1874 行を、grep が最後まで読む関数に替える。判定の意味は今と同じ。

<!-- prose points[match.1].text -->
install-check.sh の --list の照合を 1 つの関数にまとめ、中は「grep -Fx -- 名前 >/dev/null」で照合する。

<!-- prose points[match.2].text -->
一覧に無い名前は、今と同じく失敗する。

<!-- prose points[match.3].text -->
依頼の例のプロセス置換（grep -q … < <(…)）は使わない。左の命令が失敗しても照合が成功になり、判定が甘くなるため。

<!-- prose features[selftest].summary -->
自己試験が、直す前の形で落ち、直した形で通ることを毎回見る

<!-- prose features[selftest].tldr -->
install-check.sh の自己試験が、大きな一覧で競合を再現し、直した形と戻した形を毎回比べる。

<!-- prose points[selftest.1].text -->
先頭が一致する名前で、その後に 20,000 行が続く一覧を、直した関数で 20 回照合し、20 回とも成功する。

<!-- prose points[selftest.2].text -->
自分自身の写しの関数の 1 行だけを grep -Fxq に戻し、同じ入力で 20 回照合して 1 回以上落ちることを見る。依頼の「直す前に落ちる」を試験が毎回確かめる。

<!-- prose points[selftest.3].text -->
否定の形（! 出力 | grep 語 >/dev/null）が、大きな出力の先頭の語を 20 回とも見つけることも見る。

<!-- prose points[selftest.4].text -->
この試験が見るのは install-check.sh の照合と、試験の中で書いた式だけ。tools/ のほかの書き換えた行は試さない（そちらは洗い出しのスクリプトと、この PR の CI で確かめる）。

<!-- prose points[selftest.5].text -->
CI で「-q に戻した写しが 1 回も落ちなかった」で赤になったら、入力を 200,000 行に増やす。直した関数の側が CI で落ちたら、直し方の前提が崩れているので止めて本人に聞く。

<!-- prose features[sweep].summary -->
pipefail の下の「… | grep -q」約 160 行を同じ規則で書き換える

<!-- prose features[sweep].tldr -->
tools/ の pipefail のスクリプトにある「… | grep -q」を全部、同じ 1 行の書き換えで直す。

<!-- prose points[sweep.1].text -->
1 行の中で、grep の -q（-Fxq の q も）と --quiet・--silent を外し、grep の引数の直後に >/dev/null を置く。同じ grep に -m・-l・-L があれば、それも外す（残すと直らない）。

<!-- prose points[sweep.2].text -->
見るのは、自分で pipefail を立てるスクリプトと、それが「.」で読む節（tools/check-immutable.d/ など）。行をまたぐパイプもつないで読む。

<!-- prose points[sweep.3].text -->
「| head」「| grep -m」（-q なし）「| awk '…{exit}'」は同じ原因で落ちるが、この change では直さない。見つけても触らない。

<!-- prose points[sweep.4].text -->
標準入力を中で grep -q する関数や別のスクリプトをパイプの右に置く形（changes.sh の deps など）は、洗い出しに入れない。いまの呼び手は <<< で渡すか中で読み切っているので競合しない。

<!-- prose points[sweep.5].text -->
文字列の中の式（check-guards.sh の自己試験が偽の ci.yml を作る置換文など）は書き換えない。除外の一覧に理由つきで書く。

<!-- prose features[ci].summary -->
洗い出しはこの change でだけ使い、赤は止めて本人に聞く

<!-- prose features[ci].tldr -->
洗い出しはこの change の確認にだけ使い、Windows の CI が本物の違反で赤になったら止めて本人に聞く。

<!-- prose points[ci.1].text -->
否定の形の判定を直すと、いまは競合で隠れている違反が出うる。install-windows がそれで赤になったら、判定を戻さず、製品にも触れず、止めて本人に聞く。

<!-- prose points[ci.2].text -->
洗い出しのスクリプトは CI に常設しない。この change の merge の後に別の change が同じ形を足しても、偽の赤が出るまで気づかない。

<!-- prose points[ci.3].text -->
洗い出しのスクリプトは、残りの行が 0 か・変わった行が書き換えの規則どおりか・書き換えたスクリプトの自己試験が通るかを見る。merge の前に main へ rebase した木でもう一度走らせる。

<!-- prose impact.scenarios[S1].result -->
install-windows が赤になり、AI は判定を戻さず止めて本人に聞く

<!-- prose impact.scenarios[S1].lost -->
この change の merge が、製品を直す別の change を待つ

<!-- prose impact.rules[R1].legit -->
この分析では、正当な利用を止める場面を見つけていない（今の pipefail の判定と同じ）

<!-- prose impact.rules[R2].legit -->
違反が出れば、この change の merge は製品を直す別の change を待つ

<!-- prose impact.findings[IMP-01].title -->
隠れていた違反で、この change の merge が止まりうる

<!-- prose impact.findings[IMP-01].text -->
否定の形が違反を見つけて赤になったら、この change だけでは緑に戻せない。主な場所は install-windows だが、chain の job の自己試験（label.sh・number.sh など）にも否定の形がある。

<!-- prose impact.findings[IMP-02].title -->
後から merge された change の同じ形が残る

<!-- prose impact.findings[IMP-02].text -->
CH21・ST31・ST64・CH39 は同じスクリプトに触れる予定。この change の後に merge され、新しい「… | grep -q」を足しても、洗い出しは CI に無いので止まらない。

<!-- prose impact.findings[IMP-03].title -->
Windows の Git Bash で直るかは確かめていない

<!-- prose impact.findings[IMP-03].text -->
競合の再現の試験は Linux の chain の job で走る。Windows 側の書き換えた行が本当に競合しなくなるかは、試験では見ない。

<!-- prose impact.scope.covers[0].text -->
install-check.sh の --list の名前の照合（正典の約束として、自己試験が毎回確かめる）

<!-- prose impact.scope.covers[1].text -->
tools/ の pipefail のスクリプトと、それが「.」で読む節にある「… | grep -q」の行（この change の完了の判定としてだけ）

<!-- prose impact.scope.preconditions[0].text -->
照合が pipefail の下で走るとき。一覧を出す命令が失敗したときは、名前があっても失敗

<!-- prose impact.scope.preconditions[1].text -->
grep が -q も -m・-l・-L も無いとき最後まで読むこと（Linux は文書どおり、Windows は確かめていない）

<!-- prose impact.scope.excludes[0].text -->
head・grep -m（-q なし）・awk の exit の同じ型

<!-- prose impact.scope.excludes[1].text -->
中で grep -q する関数をパイプの右に置く間接の形

<!-- prose impact.scope.excludes[2].text -->
この change の merge の後に足された同じ形

<!-- prose impact.scope.residual[0].text -->
隠れていた違反で merge が止まりうる（IMP-01）

<!-- prose impact.scope.residual[1].text -->
後から足された同じ形は CI で止まらない（IMP-02）

<!-- prose impact.scope.residual[2].text -->
Windows の Git Bash で直るかは未確認（IMP-03）

