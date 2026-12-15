# CH28 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
VC ランタイムの入っていないまっさらな Windows でも、配るサーバの zip から入れて DB とサーバが起きるようにする。zip に入れ忘れた DLL は、配る前の検査が読む側と DLL の名前を示して止める。

<!-- prose impact.overview -->
VC ランタイムの無い Windows でも、配るサーバの zip に vcruntime140_1.dll が入り、同梱の PostgreSQL が起きる見込みになる（確認バッチで確かめる）。配る前の検査は zip の全部の exe・dll の読み込む DLL を見るようになり、読み込みの表に載る欠けは名前を示して止まる。代わりに、PostgreSQL や Visual Studio を上げたとき、名前の一覧や例外の表を直すまで配布物の検査が通らないことがある。

<!-- prose impact.problem -->
CH21 の本物の Sandbox（VC ランタイム未導入の Windows 11）で、配る形のサーバの zip を入れると initdb.exe が 0xC0000135 で落ちた。本人の PC と CI の Windows には VC ランタイムが入っていて、いまの検査も 2 つの名前しか見ないので、誰も気づけなかった。

<!-- prose uses[U1].title -->
VC ランタイムの無い新しい PC にサーバを入れる

<!-- prose uses[U1].trigger -->
買ったばかりの Windows の PC にサーバを入れたい。いまの zip では initdb.exe が 0xC0000135 で落ち、インストールが失敗した。

<!-- prose uses[U1].outcome -->
Visual C++ の再頒布パッケージを別に入れなくても、zip だけでサーバが動く

<!-- prose uses[U1].without -->
Microsoft の VC ランタイムを自分で探して入れるまで、インストールが失敗し続ける

<!-- prose uses[U1].steps[0].do -->
配るサーバの zip を展開し、ashiato-setup.exe install を走らせる

<!-- prose uses[U1].steps[0].see -->
pgsql/bin に vcruntime140_1.dll があり、initdb.exe が DB を初期化する

<!-- prose uses[U1].steps[1].do -->
サービスの一覧を見る

<!-- prose uses[U1].steps[1].see -->
ashiato-db と ashiato-server が動いている

<!-- prose uses[U2].title -->
PostgreSQL を上げる PR で、新しい DLL の欠けに気づく

<!-- prose uses[U2].trigger -->
同梱の PostgreSQL を上げる PR を出した。新しいバージョンの dll が zip に入っていない DLL を読むようになったかもしれない。

<!-- prose uses[U2].outcome -->
本物の Windows に入れる前に、どの DLL が欠けたかが分かる

<!-- prose uses[U2].without -->
今回のように、まっさらな Windows に入れて initdb.exe が落ちるまで欠けに気づかない

<!-- prose uses[U2].steps[0].do -->
PR の CI の package-artifacts を見る

<!-- prose uses[U2].steps[0].see -->
「NG: pgsql/bin/<読む側>: <DLL の名前> が読む側から見える置き場にも Windows の一覧にも無い」の行で落ちている

<!-- prose uses[U2].steps[1].do -->
docs/release.md の直し方を見て、名前の種類で直す先を決める

<!-- prose uses[U2].steps[1].see -->
VC ランタイムなら build.sh の並び、Windows の DLL なら確かめてから一覧、使わない拡張なら例外の表

<!-- prose walkthroughs[W1].title -->
msvcp140.dll が読む vcruntime140_1.dll の欠け

<!-- prose walkthroughs[W1].scene -->
まっさらな Windows に、配るサーバの zip を入れる。zip の pgsql/bin の msvcp140.dll は vcruntime140_1.dll を読む。

<!-- prose walkthroughs[W1].why -->
いまの検査は決め打ちの 2 つの名前しか見ず、msvcp140.dll が何を読むかを見ていなかった。新しい検査は読み込みの表から辿るので、読み込みの表に載る欠けは、人が名前を思い出さなくても検査で落ちて見える。ただし、見つかった名前を build.sh の並び・Windows の一覧・例外の表に足すのは人が行う。

<!-- prose walkthroughs[W1].figure.caption -->
zip の中身と、検査とインストールの結果

<!-- prose walkthroughs[W1].cases[0].result -->
検査は通り、まっさらな Windows で initdb.exe が DLL の欠けで落ちる

<!-- prose walkthroughs[W1].cases[1].result -->
3 つがそろい、検査も通る

<!-- prose walkthroughs[W1].cases[2].result -->
検査が読む側と DLL の名前を示して落ち、配る前に止まる

<!-- prose walkthroughs[W1].exceptions[0].text -->
起動した後に名前で読む DLL は、この検査では見えない

<!-- prose walkthroughs[W2].title -->
zip にあっても、読む側から見えない DLL

<!-- prose walkthroughs[W2].scene -->
zip の根の ashiato-setup.exe が libpq.dll を読むように変わった。libpq.dll は pgsql/bin にだけある。

<!-- prose walkthroughs[W2].why -->
Windows は読む側の exe の置き場と System32 などから DLL を探す。zip のどこかにあるだけでは足りないので、読む側ごとに見える置き場を決めて照らす。

<!-- prose walkthroughs[W2].figure.caption -->
読む側と DLL の置き場（説明用の組み合わせ）

<!-- prose walkthroughs[W2].cases[0].result -->
Windows は根の exe の置き場を探すので、起動で DLL が見つからない。検査はここで落とす

<!-- prose walkthroughs[W2].cases[1].result -->
PostgreSQL は拡張の依存を postgres.exe の置き場から探すので見つかる。検査も通す

<!-- prose walkthroughs[W2].exceptions[0].text -->
組み合わせは説明用。いまの main の根の exe は libpq.dll を読まない

<!-- prose model.caption -->
この change が足すもの

<!-- prose sections.makes.tldr -->
サーバの zip に vcruntime140_1.dll を足し、zip の DLL の欠けを配る前の検査が名前で止める。

<!-- prose sections.change.tldr -->
zip の pgsql/bin に DLL が 1 つ増え、配布物の検査が全部の exe・dll の読み込みを見るようになる。

<!-- prose sections.lost.tldr -->
空のファイルで偽の zip を作れなくなり、道具のバージョンを上げると一覧を直すまで検査が落ちうる。

<!-- prose sections.uses.tldr -->
VC ランタイムの無い新しい PC にも zip だけでサーバを入れられる見込みになる。

<!-- prose sections.watch.tldr -->
zip にあっても読む側から見えない置き場なら落ちる。名前で読む DLL は検査で見えない。

<!-- prose sections.findings.tldr -->
重大な問題は見つけていない。中程度が 3 件（道具のバージョンの更新・一覧の誤り・ST30 との順）。

<!-- prose sections.rest.tldr -->
拡張は zip から外さず、PostgreSQL のバージョンも変えない。例外の範囲と許諾の突き合わせは AI の仮。

<!-- prose features[bundle].summary -->
vcruntime140_1.dll を足して 3 つにする

<!-- prose features[bundle].tldr -->
pgsql/bin に vcruntime140_1.dll を足し、VC ランタイムを決め打ちの 3 つにする。

<!-- prose points[bundle.1].text -->
build.sh は Visual Studio の再頒布の置き場から vcruntime140.dll・vcruntime140_1.dll・msvcp140.dll の 3 つを pgsql/bin に写す。1 つでも置き場に無ければ組み立てが落ちる（いまと同じ）。

<!-- prose points[bundle.2].text -->
VC ランタイムは決め打ちの名前で、読み込みから自動では選ばない。Visual Studio が上がって新しい DLL を読むようになると、読み込みの検査が落ち、人が build.sh の並びに足す。

<!-- prose points[bundle.3].text -->
pgsql.lock の誤った注記（「VCRUNTIME140_1.dll は pgAdmin だけが読む」）を実物に合わせて直す。version・url・sha256・executables・dlls は変えない。

<!-- prose features[check].summary -->
zip の全部の exe・dll の読み込む DLL が見つかるかを見る

<!-- prose features[check].tldr -->
zip の全部の exe・dll の読み込む DLL を、zip の中か Windows の一覧で見つけられなければ落とす。

<!-- prose points[check.1].text -->
新しい tools/release/check-dll-imports.sh が zip を展開し、名前が .exe・.dll で終わる全部のファイルの読み込みの表を集める。名前は大文字と小文字を区別せずに比べる。

<!-- prose points[check.2].text -->
読む DLL が見つかったとみなすのは、読む側から見える置き場の zip の中にあるか、Windows の一覧（windows-system-dlls.txt と api-ms-win- で始まる名前）にあるとき。

<!-- prose points[check.3].text -->
zip にあっても、読む側から見えない置き場なら落ちる。根の exe は zip の根、pgsql/bin と pgsql/lib は pgsql/bin を見る。pgsql/lib の dll が pgsql/lib にだけある DLL を読んでも落ちる。

<!-- prose points[check.4].text -->
起動した後に名前で読み込む DLL（PostgreSQL が拡張を読むときなど）は読み込みの表に載らないので、この検査では見えない。まっさらな Windows に入れて確かめる。

<!-- prose points[check.5].text -->
objdump が PE として読めない exe・dll は飛ばさずに落とす。objdump が Windows の PE を読めない、または postgres.exe から読み込みが 1 つも取れないときも落とす（黙って通さない）。読み込みの表を持たない PE（ICU のデータの dll）は通す。

<!-- prose points[check.6].text -->
Windows の一覧に vcruntime・msvcp・concrt で始まる名前が無いことを自己試験が見る。入れると今回の欠けを通してしまうから。

<!-- prose points[check.7].text -->
今回の欠け（msvcp140.dll が読む vcruntime140_1.dll を抜いた zip）で、検査は msvcp140.dll と VCRUNTIME140_1.dll の名前を示して落ちる。

<!-- prose points[check.8].text -->
根の 3 つの exe が VC ランタイムの名前の文字を持てば落ちる、いまの検査は残す。

<!-- prose features[exc].summary -->
Perl・Python・Tcl・XSLT の拡張 10 個だけを表で通す

<!-- prose features[exc].tldr -->
ashiato が使わない言語の拡張 10 個が読む、zip に無い DLL を例外の表で通す。

<!-- prose points[exc.1].text -->
例外の表 dll-import-exceptions.txt に、plperl など 4 つ → perl540.dll、plpython3 など 4 つ → python312.dll、pltcl.dll → tcl86t.dll、pgxml.dll → libxslt.dll の 10 行を持つ。表に無い組は落ちる。

<!-- prose points[exc.2].text -->
例外の拡張が zip にあり、もうその DLL を読まないか、DLL が置き場か一覧で見つかるなら、古くなった例外として落とす。zip に無い場所の行は見ない。

<!-- prose points[exc.3].text -->
自己試験は本番の表に依らず、試験用の表（plfake.dll と fakelang.dll）で例外の規則を確かめる。PostgreSQL を上げても自己試験は書き直さない。

<!-- prose features[notice].summary -->
許諾の files: の行と zip の VC ランタイムを比べる

<!-- prose features[notice].tldr -->
許諾の一覧の VC ランタイムの名前と、zip の pgsql/bin の VC ランタイムを突き合わせる。

<!-- prose points[notice.1].text -->
THIRD-PARTY-NOTICES.txt の == Microsoft Visual C++ Runtime の files: の行の名前と、zip の pgsql/bin の vcruntime・msvcp・concrt で始まる DLL の名前が同じ集まりであることを見る。違えば多い名前・足りない名前を示して落ちる。

<!-- prose features[selftest].summary -->
読み込みの表を持つ小さな偽の PE を試験の中で作る

<!-- prose features[selftest].tldr -->
自己試験の exe・dll は読み込みの表を持つ小さな偽物を試験の中で作る。本物の DLL は repo に入れない。

<!-- prose points[selftest.1].text -->
check-artifacts.sh と draft.sh の自己試験の偽の zip は、空の dll と文字列だけの exe から、fake-pe.py で作る偽の PE に替わる。いまの目印の文字列（組み立てのバージョン・更新係の宛先など）は末尾に残し、strings で読める。

<!-- prose points[selftest.2].text -->
本物の Microsoft・EDB の DLL や exe を試験の材料として repo に入れない。公開の repo の履歴に入ると、消すには履歴の書き直しが要る。

<!-- prose points[selftest.3].text -->
壊した zip を使う試験（試験の差し込み・宛先の無い更新係など）も偽の PE で作り、落ちた理由の文言で確かめる。新しい検査の「PE として読めない」で落ちて、元の試験が確かめていないのに緑になるのを避ける。

<!-- prose features[real].summary -->
確認バッチで Sandbox に入れて確かめる

<!-- prose features[real].tldr -->
機械の検査で見えないものは、確認バッチでまっさらな Windows Sandbox に入れて確かめる。着手は止めない。

<!-- prose points[real.1].text -->
CH28 の入った main で組んだ zip を、VC ランタイムの無い Windows Sandbox で ashiato-setup.exe install し、initdb.exe が落ちずに 2 つのサービスが動くかを確認バッチで見る。

<!-- prose points[real.2].text -->
本物の組んだ zip（Rust の exe と Visual Studio の置き場の VC ランタイムの実物を含む）には、PR の CI の package-artifacts が新しい検査を当てる。手元では本物の PostgreSQL 17.12-1 に偽の VC ランタイムを足した zip で本番の一覧と例外の表を確かめる。

<!-- prose points[real.3].text -->
Windows の一覧の 17 個がまっさらな Windows にあるかは、名前からの知識で、まだ確かめていない。確認バッチで外れが見つかれば、一覧から外して同梱する。

<!-- prose impact.scenarios[S1].result -->
package-artifacts が落ち、merge gate が CI の緑を待って止まる

<!-- prose impact.scenarios[S1].lost -->
直すまで、その PR を merge できない。nightly ビルドとリリースも同じ検査で止まる

<!-- prose impact.scenarios[S2].result -->
自己試験が「PE として読めない」で落ちる

<!-- prose impact.scenarios[S2].lost -->
ST30 が足す exe を fake-pe.py で作り直すまで、ST30 の CI が赤

<!-- prose impact.scenarios[S3].result -->
配布物の検査が古くなった例外と、表に無い組の両方で落ちる

<!-- prose impact.scenarios[S3].lost -->
例外の表を直すまで、PR を merge できない

<!-- prose impact.rules[R1].legit -->
Windows に本当にある DLL を新しく読むようになった PostgreSQL や Visual Studio を上げると、一覧に足すまで正しい zip も止まる

<!-- prose impact.rules[R2].legit -->
自己試験の偽の zip に空の exe を足す change（ST30）も止まる

<!-- prose impact.rules[R3].legit -->
PostgreSQL を上げて拡張が言語の処理系を読まなくなったとき、正しい zip でも一度止まる

<!-- prose impact.rules[R4].legit -->
build.sh が同じ並びから両方を書くので、組み立てが正しければ止まらない

<!-- prose impact.rules[R5].legit -->
正しい zip も止まるが、検査が働かない状態なので、止まることが意図どおり

<!-- prose impact.rules[R6].legit -->
この分析では見つけていない（Rust の 3 つは VC ランタイムを静的に持つ）

<!-- prose impact.findings[IMP-01].title -->
道具のバージョンが上がると、関係の無い PR やnightly ビルドの検査が落ちうる

<!-- prose impact.findings[IMP-01].text -->
runner の Visual Studio や同梱の PostgreSQL のバージョンが変わり、読み込む DLL が変わると、その PR と無関係な PR・nightly ビルド・リリースの配布物の検査が、名前の一覧・例外の表・build.sh の並びを直すまで落ちる。runner の objdump が Windows の PE を読めないときも、同じ場所が全部落ちる。

<!-- prose impact.findings[IMP-02].title -->
機械の検査が通っても、まっさらな Windows で落ちる道が残る

<!-- prose impact.findings[IMP-02].text -->
Windows の一覧に、まっさらな Windows に無い DLL が入っていても検査は通る。名前で読む DLL も見えない。CI の Windows は VC ランタイム入りなので、確かめは確認バッチのまっさらな Sandbox だけになる。

<!-- prose impact.findings[IMP-03].title -->
ST30 と後から merge する側の自己試験が落ちる

<!-- prose impact.findings[IMP-03].text -->
ST30 の作業ブランチは自己試験の偽の zip に空の exe を 4 つ（pg_basebackup・pg_combinebackup・pg_verifybackup・pg_waldump）足し、check_windows_contents の CH28 が書き換える場所にも行を足している。後から merge する側には、同じ行の衝突と、空の exe が「PE として読めない」で落ちる赤の両方が起きる。nocrt の試験と 4 つの exe を外す試験も偽の PE に替える対象。

<!-- prose impact.scope.covers[0].text -->
サーバの Windows の zip の全部の exe・dll の、読み込みの表に載る DLL

<!-- prose impact.scope.preconditions[0].text -->
読み込みの表は Linux の objdump（pei-x86-64）で読める。Windows の一覧は repo の名前と api-ms-win- で始まる名前。例外は表に載った (拡張, DLL) の組に限る

<!-- prose impact.scope.excludes[0].text -->
起動した後に名前で読む DLL（LoadLibrary）。PC の収集アプリ・Linux の配布物・APK

<!-- prose impact.scope.residual[0].text -->
PR の CI で新しい検査が当たるのは release の zip だけで、install-windows が入れる試験用の zip（test-old・test-new）は通らない

<!-- prose impact.scope.residual[1].text -->
一覧の誤りと名前で読む DLL の欠けは、確認バッチのまっさらな Windows でだけ見える（IMP-02）

<!-- prose impact.scope.residual[2].text -->
道具のバージョンが上がると、直すまで配布物の検査が落ちる（IMP-01）

