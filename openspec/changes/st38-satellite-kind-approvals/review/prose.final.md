# ST38 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
衛星（本体の外で動くアプリ。AI も含む）ごとに、どの種類の記録を読ませ・書かせてよいかを、設定画面で本人が承認・取り消しできるようになる。新しい衛星は何も承認していない状態から始まり、承認するときだけパスワードを入れ直す。

<!-- prose impact.overview -->
衛星ごと・種類ごと・読む / 書くごとの承認と、その単位になる種類の登録簿を作る。新しい衛星は何も承認せず、2 つの AI は要件の表のとおりの承認を持って始まる。できなくなること: 資格情報の発行はパスワードなしではできず、種類の名前は版 1 の間は変えられない。承認が実際に記録の受け渡しに効くのは、読み出しの API（ST45）・書き込み（ST39）・AI の経路（ST27）の後。

<!-- prose impact.problem -->
衛星（AI を含む）を登録して資格情報を渡せるようになったが、どの衛星にどの記録を渡してよいかを本人が決める手段が無い。このまま読み出しの API や AI の経路を作ると、渡す範囲を決める前に記録が外へ出る。

<!-- prose uses[U1].title -->
新しい衛星「旅行メモ」に位置と滞在だけを渡す

<!-- prose uses[U1].trigger -->
旅行の記録を地図に描く衛星「旅行メモ」を入れたい。でも写真やアプリの利用までは渡したくない。

<!-- prose uses[U1].outcome -->
旅行メモが読めるのは位置と滞在だけと決まる（実際に渡るのは読み出しの API ができてから）

<!-- prose uses[U1].without -->
どの衛星にどの記録を渡すかを決める手段が無く、読み出しの API を作れない

<!-- prose uses[U1].steps[0].do -->
設定の「衛星と資格情報」で「旅行メモ」を登録し、「資格情報を発行」でパスワードを入れて発行する

<!-- prose uses[U1].steps[0].see -->
値が 1 回だけ出る。欄には「宣言がまだ届いていません」

<!-- prose uses[U1].steps[1].do -->
値を旅行メモに設定する

<!-- prose uses[U1].steps[1].see -->
旅行メモが宣言を送り、どの画面にも「衛星の承認待ち 3」の帯が出る

<!-- prose uses[U1].steps[2].do -->
帯を押し、位置と滞在の読むを押してパスワードを入れる。写真の読むは「見送る」

<!-- prose uses[U1].steps[2].see -->
位置と滞在は承認済み、写真は見送り。帯が消える

<!-- prose uses[U2].title -->
外部 AI に渡す範囲を見直す

<!-- prose uses[U2].trigger -->
AI に記録を読ませる前に、外部 AI が何を読める設定になっているか確かめたい。

<!-- prose uses[U2].outcome -->
外部 AI に位置を渡さない設定になる。起動し直しても戻らない

<!-- prose uses[U2].without -->
更新しただけで決まった範囲を、本人が見直す口が無い

<!-- prose uses[U2].steps[0].do -->
設定の外部 AI の欄を開く

<!-- prose uses[U2].steps[0].see -->
位置・滞在など 8 種類が承認済み、検索・視聴の履歴などは「承認していない」

<!-- prose uses[U2].steps[1].do -->
位置の読むの切り替えを押す

<!-- prose uses[U2].steps[1].see -->
確認なしで承認していない位置に戻る

<!-- prose uses[U3].title -->
パスワードが漏れたかもしれないとき

<!-- prose uses[U3].trigger -->
画面のパスワードを他人に見られた気がする。その間に誰かが資格情報を発行していないか心配。

<!-- prose uses[U3].outcome -->
拾った人が発行した資格情報だけを止め、正しく設定した AI はそのまま使える

<!-- prose uses[U3].without -->
パスワードを変えても、先に発行された資格情報は使えたまま残る

<!-- prose uses[U3].steps[0].do -->
設定でパスワードを変える

<!-- prose uses[U3].steps[0].see -->
衛星の資格情報の一覧が新しい順に出る

<!-- prose uses[U3].steps[1].do -->
覚えの無い発行の日時の行だけを選び、「選んだ資格情報を取り消す」を押す

<!-- prose uses[U3].steps[1].see -->
選んだ行が消え、自分で設定した AI の資格情報は残る

<!-- prose walkthroughs[W1].title -->
衛星の更新で種類が一時的に抜けたとき

<!-- prose walkthroughs[W1].scene -->
本人が承認済みの衛星「旅行メモ」（位置・滞在を読む）が、新しいバージョンで一時的に滞在を宣言から外し、次のバージョンで戻した。

<!-- prose walkthroughs[W1].why -->
宣言から外した種類の承認を残すと、衛星が後で同じ種類を宣言し直したとき、本人が見ないまま承認が生き返る。厳しい側（承認待ちからやり直す）に倒している（C4）。

<!-- prose walkthroughs[W1].figure.caption -->
宣言と滞在の状態（版の番号は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
宣言と承認の行は増えず、承認は生きたまま

<!-- prose walkthroughs[W1].cases[1].result -->
場所だけが承認待ち。位置と滞在は承認済みのまま

<!-- prose walkthroughs[W1].cases[2].result -->
滞在の承認は外した時点で取り消され、戻すと承認待ちから。本人が承認し直すまで滞在は止まる（IMP-02）

<!-- prose walkthroughs[W1].exceptions[0].text -->
2 つの AI は宣言を送らないので起きない

<!-- prose walkthroughs[W2].title -->
退避から戻すと、取り消した承認が戻る

<!-- prose walkthroughs[W2].scene -->
本人が更新の後に外部 AI の位置の承認を取り消した。その数日後、DB の不調で、取り消す前に取った退避から戻した。

<!-- prose walkthroughs[W2].why -->
承認は DB の行なので、退避から戻すと退避の時点の承認に戻る。起動のたびに全部の移行を当てるので、この Story より前の退避では「最初の承認を入れた」印も無く、最初の承認がもう一度入る。

<!-- prose walkthroughs[W2].figure.caption -->
戻した退避の時期と結果

<!-- prose walkthroughs[W2].cases[0].result -->
取り消しは残る

<!-- prose walkthroughs[W2].cases[1].result -->
取り消しが消え、外部 AI の位置が承認済みに戻る。画面で見直さない限り気づかない（IMP-01）

<!-- prose walkthroughs[W2].exceptions[0].text -->
戻す手順は ST32 が作る。いまは docs の手順で手で戻す（ST30）

<!-- prose model.caption -->
この Story が作るもの

<!-- prose sections.makes.tldr -->
衛星ごとに、読ませてよい・書かせてよい記録の種類を本人が設定画面で承認できるようにする。

<!-- prose sections.change.tldr -->
設定の衛星の欄に「承認」が付き、資格情報の発行にパスワードが要るようになる。

<!-- prose sections.lost.tldr -->
発行はパスワードなしではできず、種類の名前は版 1 の間は変えられない。

<!-- prose sections.uses.tldr -->
新しい衛星に位置と滞在だけを渡す、外部 AI の範囲を見直す、といった決め方ができる。

<!-- prose sections.watch.tldr -->
外部 AI は更新しただけで 8 種類を持つ。衛星が種類をいったん外すと承認し直しになる。

<!-- prose sections.findings.tldr -->
中くらいの 3 件（外部 AI の最初の承認・退避から戻すと承認が戻る・外した種類は承認し直し）と軽い 2 件。

<!-- prose sections.rest.tldr -->
記録を渡す API・書き込み・AI の経路は作らない。変えた後の一覧の組み方は AI に任せた。

<!-- prose features[kinds].summary -->
17 の種類を持ち、どの論理ソースもどれか 1 つに属する

<!-- prose features[kinds].tldr -->
承認の単位になる種類を 17 持ち、すべての論理ソースをどれか 1 つに属させる。知らないものは未分類。

<!-- prose points[kinds.1].text -->
種類は 17: 位置・滞在・場所・アプリ利用・ウィンドウ（題名）・ブラウザ履歴（URL）・健康・検索・視聴の履歴・稼働状況・写真・動画・写真の位置・スクリーンショット・主観・個人属性・人物・未分類。一覧は GET /kinds で読める

<!-- prose points[kinds.2].text -->
移行が入れる 27 本の論理ソースは表のとおりの種類に入る（滞在・訪問は滞在、経路・移動・生の信号は位置、カメラ以外の画像は写真）。種類を指さずに足された論理ソースは未分類に入る

<!-- prose points[kinds.3].text -->
種類の名前（location・stay など英小文字）は、衛星が宣言で名指しする文字列。宣言の API が main に入った日から、衛星向けの契約の版 1 では変えられない。画面に出る表示名は後から変えられる

<!-- prose points[kinds.4].text -->
この Story より前の移行が足した、表に無い論理ソース（走っている Story のもの）も、移行の終わりで未分類に埋めてから種類を必須にする。空のまま必須にすると起動が止まるため

<!-- prose features[mya].summary -->
製品名で決め、知らない製品は未分類。本人が選び直せる

<!-- prose features[mya].tldr -->
書庫で見つかった Google の製品は、YouTube・検索・Chrome だけを検索・視聴の履歴に入れ、ほかは未分類から本人が選ぶ。

<!-- prose points[mya.1].text -->
書庫の取り込みが製品の論理ソースを足すとき、製品名が YouTube・検索・Search・Google 検索・Chrome のどれかに完全一致すれば検索・視聴の履歴、それ以外は未分類に入れる。移行の前からある製品の行も同じ一覧で埋める

<!-- prose points[mya.2].text -->
設定画面で製品の種類を選び直せる（PUT /sources/{logical_source}/kind）。未分類以外へ選ぶと、その種類を承認済みの衛星へ製品の記録が渡るようになるので、承認と同じくパスワードを入れ直す。未分類へ戻すのは確認なし

<!-- prose points[mya.3].text -->
選び直した種類は書庫を取り込み直しても移行を当て直しても戻らない。マイアクティビティ以外の論理ソース（携帯の位置など）は選び直せない（409）

<!-- prose features[fields].summary -->
居た位置・URL の座標・撮影位置は別の種類に属する

<!-- prose features[fields].tldr -->
検索・視聴の履歴の居た位置と URL の座標は「位置」、写真の撮影位置は「写真の位置」として扱う欄の表を持つ。

<!-- prose points[fields.1].text -->
検索・視聴の履歴（マイアクティビティ・YouTube・Chrome の書庫）の記録のうち、端末が居た位置（locationInfos）と、どの文字列の欄に入った座標も「位置」に属する。位置を承認していない衛星には抜いて渡す前提で表を持つ

<!-- prose points[fields.2].text -->
写真・画像・スクリーンショット・動画の緯度経度と、原文の EXIF の GPS のタグ・動画の位置・写真の一覧の緯度経度は「写真の位置」に属する。写真の位置は欄だけの種類で、論理ソースは属さない

<!-- prose points[fields.3].text -->
マイアクティビティの製品を別の種類（たとえば外部 AI が最初から読めるブラウザ履歴）に選び直しても、その製品の居た位置と座標は位置のまま。表を種類でなく論理ソースの名前で引くため

<!-- prose points[fields.4].text -->
写真・動画の原本のファイルの中の EXIF の位置は、記録の欄ではないので表に載せない。原本を渡すときに位置を落とすかは ST45 が決める

<!-- prose features[init].summary -->
更新した時点で、外部 AI 8 種類・ローカル AI 15 種類を読む承認を持つ

<!-- prose features[init].tldr -->
外部 AI とローカル AI は要件の表のとおりの読む承認を移行で 1 回だけ持つ。外部 AI に検索・視聴の履歴は渡さない。

<!-- prose points[init.1].text -->
外部 AI: 位置・滞在・場所・アプリ利用・ウィンドウ・ブラウザ履歴・健康・稼働状況の 8 種類を読む承認。ローカル AI: それに検索・視聴の履歴・写真・動画・写真の位置・スクリーンショット・主観・個人属性を足した 15 種類。人物と未分類はどちらにも承認しない。書く承認は無い

<!-- prose points[init.2].text -->
外部 AI に最初から承認した種類は、AI の経路（ST27）と読み出しの API（ST45）ができた時点で、本人が何もしなくても外へ出る。それまでに取り消せば出ない。出た後に取り消しても、出た分は戻らない

<!-- prose points[init.3].text -->
最初の承認は「入れた」印を見て 1 回だけ入れる。本人が取り消した最初の承認は、移行を当て直しても起動し直しても戻らない

<!-- prose points[init.4].text -->
外部 AI の検索・視聴の履歴は後から画面で承認できる。AI の承認していない種類の状態は「承認していない」で、承認待ちに出ない

<!-- prose features[declare].summary -->
衛星が資格情報で宣言を送り、増えた種類だけが承認待ちになる

<!-- prose features[declare].tldr -->
衛星は自分の資格情報で読む種類・書く種類を宣言し、増えた種類だけが承認待ちになる。宣言から外した種類の承認は取り消す。

<!-- prose points[declare.1].text -->
衛星は PUT /satellite/v1/declaration に {read: [種類…], write: [{kind, origin}…]} を送り、宣言を置き換える。応答は種類ごとの状態（approved / pending / dismissed）だけ。GET で今の状態を読める

<!-- prose points[declare.2].text -->
宣言が増えたら増えた種類だけが承認待ち。承認済みの種類は止めない。見送った種類は承認待ちから外れ、宣言から外されてもう一度宣言されるまで戻らない

<!-- prose points[declare.3].text -->
衛星が宣言からいったん外した種類の承認は取り消される。もう一度宣言しても承認待ちから始まり、本人がパスワードで承認し直すまで止まる。書く種類の分類（収集した・本人が書いた・派生させた）だけを変えた場合も同じ

<!-- prose points[declare.4].text -->
本人が承認を取り消した種類は「見送り」になり、承認待ちに戻らない（帯が出続けない）

<!-- prose points[declare.5].text -->
知らない種類・未分類・分類の値の誤り・形の合わない本文は 400、最初の 2 つの AI の資格情報は 409 で拒否し、宣言を変えない。宣言できるのは本体の種類だけ（衛星が作る種類は ST39）

<!-- prose points[declare.6].text -->
衛星向けの契約は版 1.1 になり、宣言の 2 つの API を載せる。自分を確かめる API（/satellite/v1/me）の応答は変えない。版の値 1.0 を名指ししていた ST42 の Scenario は 1.1 に直した

<!-- prose features[approve].summary -->
承認はパスワードを入れ直し、締める操作は確認なし

<!-- prose features[approve].tldr -->
承認・資格情報の発行・未分類からの選び直しはパスワードを入れ直す。取り消し・見送る・外すは確認なしで効く。

<!-- prose points[approve.1].text -->
承認は POST /satellites/{id}/approvals に {kind, direction, password}。宣言された種類だけを承認でき、宣言していない種類と未分類は 409。パスワードが違えば 403 で何も変えず、ログインは保つ。書く承認も同じ

<!-- prose points[approve.2].text -->
パスワードの失敗の回数は、ログイン・発行・承認・選び直し・パスワードを変える API で 1 つにまとめて数える（1 分に 10 回まで）。承認で間違え続けると、ログインも一時的に断られる

<!-- prose points[approve.3].text -->
取り消しはパスワードなしで効く。見送った種類と取り消した種類も、宣言されている限り後から承認できる

<!-- prose points[approve.4].text -->
衛星を外すと、その衛星の承認を全部取り消し、宣言を外す。同じ識別子で登録し直しても、承認も宣言も無い状態から始まる

<!-- prose points[approve.5].text -->
宣言と承認は行で持ち、消さない（取り消し・見送るは時刻と理由を付けるだけ）。今の承認は行の取り消しの印で決めるので、サーバの時計が戻っても取り消しは効く。種類・欄・宣言・承認は全記録の書き出しに入る

<!-- prose points[approve.6].text -->
承認・取り消し・見送る・発行・選び直しの求めは、通したものも断ったものも読み出しの記録に 1 行ずつ残る。入れたパスワードは記録にもログにも残らない

<!-- prose points[approve.7].text -->
承認しても、読み出しの API（ST45）と書き込み（ST39）ができるまで衛星は記録を読めず書けない。設定の節の冒頭にそう出す

<!-- prose features[screen].summary -->
衛星の欄に宣言された種類を並べ、承認待ちを頭に寄せる

<!-- prose features[screen].tldr -->
衛星の欄に宣言された種類だけを読む・書くの切り替えで並べ、承認待ちを頭に寄せる。承認待ちがあればどの画面にも帯を出す。

<!-- prose points[screen.1].text -->
「衛星と資格情報」の各衛星の欄に「承認」を置き、宣言された種類だけを読む・書くの切り替えで並べる。承認待ちは欄の頭に寄せ、見出しに「承認待ち N」。2 つの AI は未分類を除く 16 種類の読むを並べる

<!-- prose points[screen.2].text -->
承認する切り替えを押すと、その場にパスワードの欄・「承認」「やめる」・「承認を取り消しても、それまでに衛星が持ち出した写しは戻らない」が開く。違うパスワードならパスワードが違うと出て、切り替えは戻る

<!-- prose points[screen.3].text -->
種類を押すと中身（属する論理ソースと欄）が開く。承認待ちの種類には「見送る」がある

<!-- prose points[screen.4].text -->
承認待ちが 1 件以上あれば、どの画面でも見出しの上に「衛星の承認待ち N」の帯を出し、押すと設定の衛星の節へ移る。承認・見送り・取り消しの後に読み直す

<!-- prose points[screen.7].text -->
衛星ごとの小節（外部 AI・ローカル AI・読書ログ…）は、見出しを押すと畳まれ、もう一度押すと開く。Enter と Space でも操作できる。畳んでも見出しの名前・「最初から」・「承認待ち N」は出たまま

<!-- prose points[screen.8].text -->
畳んだことは覚えない。設定画面を読み込み直したときや、ほかの画面から戻ったときは、どの小節も開いている。畳んでも中身は捨てないので、発行した値や入力途中の承認の確認は、開き直すと残っている

<!-- prose points[screen.5].text -->
宣言がまだ届いていない衛星の欄には「宣言がまだ届いていません（資格情報を衛星に設定すると届きます）」と出し、切り替えは出さない

<!-- prose points[screen.6].text -->
設定画面の「衛星と資格情報」の後に、マイアクティビティの製品の種類を選び直す欄を置く

<!-- prose features[cred].summary -->
発行にパスワードが要り、変えた後に資格情報を見直せる

<!-- prose features[cred].tldr -->
資格情報の発行に画面のパスワードの入れ直しが要る。パスワードを変えた後は、衛星の資格情報の一覧から選んで取り消せる。

<!-- prose points[cred.1].text -->
発行の API（POST /satellites/{id}/credentials）は本文に今のパスワードが要る。無いか違えば 403 で発行しない。画面の発行の欄にもパスワードの入力が付く

<!-- prose points[cred.2].text -->
発行を呼ぶ既存のスクリプト（縦串・録画・e2e）はパスワードを付けるまで落ちる。この Story の Task で一緒に直す

<!-- prose points[cred.3].text -->
画面のパスワードを変え終えると、同じ節に取り消していない衛星の資格情報の一覧（衛星の名前・資格情報の名前・発行の日時・最後に使われた時刻）が出る。選んで「選んだ資格情報を取り消す」を押すと、確認なしでまとめて取り消す

<!-- prose points[cred.4].text -->
一部を取り消せなかったら、その行を残して「取り消せなかった資格情報があります」と出す。資格情報が無ければ「衛星の資格情報はありません」。別の画面へ移ると一覧は出ない（衛星の節でいつでも取り消せる）

<!-- prose impact.scenarios[S1].result -->
10 回目の後は、正しいパスワードでも承認・発行・ログインが 1 分断られる

<!-- prose impact.scenarios[S1].lost -->
その 1 分のあいだ、ほかの端末からのログイン

<!-- prose impact.scenarios[S2].result -->
画面からは種類を選べず、承認もできない。仕様は画面以外で直す手順を定めていない。直すまでどの衛星にも渡らない

<!-- prose impact.scenarios[S2].lost -->
その論理ソースを衛星に渡すこと（外へは出ない側）

<!-- prose impact.scenarios[S3].result -->
滞在は承認していない状態を経て承認待ちになる。本人が承認し直すまで止まる

<!-- prose impact.scenarios[S3].lost -->
承認し直すまでの間の滞在の受け渡し

<!-- prose impact.scenarios[S4].result -->
外部 AI の位置が承認済みに戻る

<!-- prose impact.scenarios[S4].lost -->
取り消しの決定（本人が画面で見直すまで気づかない）

<!-- prose impact.scenarios[S5].result -->
マップは旅行メモの承認の欄に出ない。先にマップを位置に選び直し（パスワード）、そのとき位置を承認済みの衛星（旅行メモ・ローカル AI）すべてに渡る対象に入る

<!-- prose impact.scenarios[S5].lost -->
マップだけを特定の衛星に渡すこと（種類の単位でしか選べない）

<!-- prose impact.rules[R1].legit -->
本人がパスワードを思い出せないとき・打ち間違いが続いたとき、その 1 分はログインも断られる

<!-- prose impact.rules[R2].legit -->
未分類に入った論理ソースを衛星に渡したい本人は、先に種類を選び直す必要がある（マップなら選び直しでパスワードを 1 回多く入れる）

<!-- prose impact.rules[R3].legit -->
衛星のバージョンがいったん種類を外して戻すと、本人が承認し直すまでその種類が止まる

<!-- prose impact.rules[R4].legit -->
登録し直した衛星は承認し直す（意図どおり）

<!-- prose impact.rules[R5].legit -->
この分析では、正当な衛星が止まる場面を見つけていない（衛星が作る種類は ST39）

<!-- prose impact.rules[R6].legit -->
本体の論理ソースが未分類に入ったとき、本人は画面から種類を選べない。仕様は画面以外で直す手順を定めていない

<!-- prose impact.rules[R7].legit -->
表示名は変えられる。この分析では正当な利用が止まる場面を見つけていない

<!-- prose impact.rules[R8].legit -->
この Story の後も、承認した衛星はまだ記録を読めない（意図どおり。ST45・ST39 の後）

<!-- prose impact.rules[R9].legit -->
退避から戻したときは印ごと戻るので、この規則では守れない（IMP-01）

<!-- prose impact.rules[R10].legit -->
位置を承認していない衛星は、検索・視聴の履歴を承認しても居た位置を受け取らない（意図どおり）

<!-- prose impact.rules[R11].legit -->
本体の開発者は版 1 の種類の名前と宣言の形を変えるには版 2 を出す（意図どおり）

<!-- prose impact.rules[R12].legit -->
押し間違えた取り消しはパスワードを入れて承認し直せば戻る。資格情報は発行し直して衛星に設定し直す

<!-- prose impact.rules[R13].legit -->
本人が帯に気づくまで、更新した衛星の新しい種類は使えない（意図どおり）

<!-- prose impact.rules[R14].legit -->
DB に書けない間は、承認も発行もできない（DB が書けないなら本体も動かない）

<!-- prose impact.findings[IMP-01].title -->
退避から戻すと、退避の後に取り消した承認が戻る

<!-- prose impact.findings[IMP-01].text -->
承認は DB の行なので、取り消す前の退避から戻すと取り消しが消え、承認が生きた状態に戻る。この Story より前の退避なら、起動時の移行が最初の承認をもう一度入れる。中くらいにしたのは、ST27・ST45 より前は何も渡らず、戻す手順（ST32）もまだ無いため。

<!-- prose impact.findings[IMP-02].title -->
衛星が種類をいったん外すと、承認し直すまで止まる

<!-- prose impact.findings[IMP-02].text -->
衛星のバージョンの不具合や作り直しで種類が宣言から一度抜けると、その種類の承認は取り消され、本人が帯を見てパスワードで承認し直すまで受け渡しが止まる。

<!-- prose impact.findings[IMP-03].title -->
本体の論理ソースが未分類に入ると、画面から種類を選べない

<!-- prose impact.findings[IMP-03].text -->
後の Story の移行が種類を書き忘れた論理ソースは未分類に入り、選び直しはマイアクティビティの製品に限るので、移行で直すまでどの衛星にも渡らない。

<!-- prose impact.findings[IMP-04].title -->
発行を呼ぶ既存のスクリプトは、直すまで落ちる

<!-- prose impact.findings[IMP-04].text -->
縦串・録画・e2e が資格情報をパスワードなしで発行している。この Story の Task 4・Task 9 が一緒に直す。

<!-- prose impact.findings[IMP-05].title -->
外部 AI は更新しただけで 8 種類を読む承認を持つ

<!-- prose impact.findings[IMP-05].text -->
移行が外部 AI に 8 種類（位置・ブラウザ履歴・健康・アプリ利用など）の読む承認を入れる。ST27・ST45 ができた日から、本人が何もしなくても外部 AI へ渡り、渡った分は取り消しても戻らない。稼働状況には健康データの権限の状態も入る。中くらいにしたのは、ST27・ST45 まで何も渡らず、その間に画面で取り消せるため。

<!-- prose impact.scope.covers[0].text -->
本体の 17 の種類と、すべての論理ソースの種類

<!-- prose impact.scope.covers[1].text -->
衛星ごと・種類ごと・読む / 書くごとの承認・取り消し・見送り・承認待ち

<!-- prose impact.scope.covers[2].text -->
設定画面の承認の欄・承認待ちの帯・パスワードを変えた後の資格情報の一覧

<!-- prose impact.scope.covers[3].text -->
衛星向けの契約の宣言の API（版 1.1）

<!-- prose impact.scope.preconditions[0].text -->
製品名の一覧は完全一致で照らし、論理ソースの名前では照らさない

<!-- prose impact.scope.preconditions[1].text -->
選び直せるのはマイアクティビティの製品だけ。未分類以外へはパスワードの入れ直しが要る

<!-- prose impact.scope.preconditions[2].text -->
宣言できるのは本体の種類（未分類を除く）だけ。2 つの AI は宣言を送らない

<!-- prose impact.scope.preconditions[3].text -->
欄の表は論理ソースの名前の形で引き、写真の位置は欄だけの種類

<!-- prose impact.scope.preconditions[4].text -->
最初の承認は 1 回だけ入れ、取り消したものは移行を当て直しても戻らない

<!-- prose impact.scope.preconditions[5].text -->
失敗の数えは、画面のパスワードを照らすすべての API で 1 つ

<!-- prose impact.scope.preconditions[6].text -->
今の承認は行の取り消しの印で決め、時刻の比較では決めない

<!-- prose impact.scope.preconditions[7].text -->
発行・承認・選び直しの読み出しの記録は、通したものも断ったものも 1 行ずつ

<!-- prose impact.scope.preconditions[8].text -->
パスワードを変えた後の一覧は、変え終えた直後だけ出る（別の画面へ移ると出ない）

<!-- prose impact.scope.preconditions[9].text -->
承認待ちの帯は 1 件以上のときだけ出る

<!-- prose impact.scope.preconditions[10].text -->
衛星向けの URL パス（/satellite/…）のほかでは、衛星の資格情報の求めを 403 で拒否する

<!-- prose impact.scope.preconditions[11].text -->
種類は 17 だけ（衛星が作る種類は ST39）。名前は登録した後に変えない

<!-- prose impact.scope.preconditions[12].text -->
移行は種類が空の行だけを埋める（選び直した種類を戻さない）

<!-- prose impact.scope.preconditions[13].text -->
承認待ちになるのは増えた種類だけ。見送った種類は外されてもう一度宣言されるまで戻らない

<!-- prose impact.scope.preconditions[14].text -->
2 つの AI の欄は未分類を除く 16 種類の読むだけを並べる

<!-- prose impact.scope.preconditions[15].text -->
衛星の資格情報で通るのは、自分を確かめる API と宣言の API だけ（節の冒頭にも出す）

<!-- prose impact.scope.excludes[0].text -->
記録を実際に渡すこと・欄を抜くこと（ST45）、衛星の書き込み（ST39）、AI の経路（ST27）

<!-- prose impact.scope.excludes[1].text -->
原本のファイルの中の EXIF の位置（ST45）

<!-- prose impact.scope.residual[0].text -->
退避から戻すと承認が退避の時点に戻る（IMP-01）

<!-- prose impact.scope.residual[1].text -->
製品名の一覧が実物の書庫の表記と違うと、検索の製品が未分類に落ちる（外へは出ない側）

