# ST45 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
本人が承認した種類の記録だけを、衛星（AI を含む外のプログラム）が期間を指定して読めるようにする。消した場面の居場所や「出さない」とした記録は渡らず、何を渡したかは後から書き出しで確かめられる。

<!-- prose impact.overview -->
衛星の資格情報で、承認した種類の記録を期間とページで読めるようになる。「出さない」の印のある記録と消した記録は返らず、消した滞在の時間の座標と、位置を承認していない衛星への座標を含む欄は除き、読んだものは台帳に残る。一方、資格情報を発行した 2 つの AI には、この版に更新した日から最初の承認の種類が渡り、座標の見落とし（規則に無い書き方）は残る。

<!-- prose impact.problem -->
衛星は資格情報と承認を持てるが、記録を読む API が無い。読む API を作った日から、承認していない種類や消した場面の居場所が 1 件でも漏れれば戻らず、何を渡したかを残していなかった期間は後から作れない。

<!-- prose uses[U1].title -->
ローカル AI に先週の行動をまとめさせ、何を渡したかを後で確かめる

<!-- prose uses[U1].trigger -->
日曜の夜、自分の PC で動かしているローカル AI に「先週どこで何をしていたか」をまとめさせたい。病院に寄った火曜の滞在は消してある。

<!-- prose uses[U1].outcome -->
先週のまとめが得られ、消した場面の居場所は AI に渡っていないことと、実際に何が渡ったかを後から確かめられる

<!-- prose uses[U1].without -->
衛星の資格情報ではどのエンドポイントも 403 で、AI は記録を読めない

<!-- prose uses[U1].steps[0].do -->
設定画面の「衛星と資格情報」でローカル AI に資格情報を発行し、AI に設定する（承認は最初から位置・滞在などを持つ）

<!-- prose uses[U1].steps[0].see -->
節の頭に「承認した種類は衛星が読めます。読ませた記録は取り戻せません」

<!-- prose uses[U1].steps[1].do -->
ローカル AI が GET /satellite/v1/records?kind=stay と kind=location を先週の期間で呼ぶ

<!-- prose uses[U1].steps[1].see -->
AI 側に滞在と位置が 1,000 件ずつ返る。消した火曜の滞在と、その時間の位置は返らない

<!-- prose uses[U1].steps[2].do -->
ローカル AI が kind=photo も読む

<!-- prose uses[U1].steps[2].see -->
火曜の消した時間に撮った写真は、識別子と時刻だけで中身が {} になって返る

<!-- prose uses[U1].steps[3].do -->
月末に全記録を書き出し、satellite_read_records.jsonl を開く

<!-- prose uses[U1].steps[3].see -->
ローカル AI が読んだ記録の識別子・時刻と、除いた欄（erased-stay など）が 1 件ずつ並ぶ

<!-- prose walkthroughs[W1].title -->
消した滞在の時間に重なる記録を読む

<!-- prose walkthroughs[W1].scene -->
本人が 10:00〜11:00 の滞在を消した。位置・写真の位置などを承認したローカル AI が、その日の記録を種類ごとに読む。

<!-- prose walkthroughs[W1].why -->
本人は Q1 で「書き出しと同じ範囲」を選んだ。書き出しは緯度経度を持ちうるソースを中身を見ずに除き、持たないソースは座標の形で見る。読み出しも同じ分け方をし、重なりも書き出しと同じく幅で見る。

<!-- prose walkthroughs[W1].figure.caption -->
消した時間との重なりと渡るもの（時刻は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
承認どおり撮影位置が渡る

<!-- prose walkthroughs[W1].cases[1].result -->
題名ごと除かれる。地図でない文字も一緒に落ちる

<!-- prose walkthroughs[W1].cases[2].result -->
名前でも値の形でも見つからず、座標が渡る（IMP-02）

<!-- prose walkthroughs[W1].exceptions[0].text -->
期間に入るか（始まりの時刻）とは別の規則

<!-- prose walkthroughs[W1].exceptions[1].text -->
説明用の値。実際の記録の幅は確かめていない

<!-- prose walkthroughs[W2].title -->
外部 AI の資格情報を持ったまま、この版に更新する

<!-- prose walkthroughs[W2].scene -->
本人は以前、外部 AI に資格情報を発行して設定していた（ST38 の最初の承認のまま）。この Story を含む版にサーバを更新する。

<!-- prose walkthroughs[W2].why -->
承認は ST38 で入っていて、読むエンドポイントが無かったので何も渡らなかった。この Story がエンドポイントを開けると、承認がそのまま効く。

<!-- prose walkthroughs[W2].figure.caption -->
外部 AI が読めるもの（版の名前は説明用）

<!-- prose walkthroughs[W2].cases[0].result -->
更新しても何も渡らない

<!-- prose walkthroughs[W2].cases[1].result -->
取り消した種類は更新の直後から 403

<!-- prose walkthroughs[W2].cases[2].result -->
更新した時点から 8 種類が読める（IMP-01）

<!-- prose walkthroughs[W2].exceptions[0].text -->
外部 AI の経路（MCP のツール）は ST27 が作る。この Story の時点で外部 AI が実際に呼ぶかは、資格情報を設定したかしだい

<!-- prose walkthroughs[W3].title -->
位置を承認していない衛星が PC の閲覧を読む

<!-- prose walkthroughs[W3].scene -->
閲覧の記録だけを承認した衛星「閲覧メモ」が、その日の browser-history を読む。位置は承認していない。

<!-- prose walkthroughs[W3].why -->
本人は Q4 で、位置を承認していない衛星には PC の URL や題名の座標も除く（書庫の閲覧と同じ扱い）を選んだ。部分だけ伏せると地図の場所の名前が残るので、欄ごと除く。

<!-- prose walkthroughs[W3].figure.caption -->
DB の記録と、渡る payload（URL は説明用）

<!-- prose walkthroughs[W3].cases[0].result -->
そのまま渡る

<!-- prose walkthroughs[W3].cases[1].result -->
url の欄ごと除かれ、場所の名前も渡らない

<!-- prose walkthroughs[W3].cases[2].result -->
見つからずに渡る（IMP-02）

<!-- prose walkthroughs[W3].exceptions[0].text -->
位置・滞在・場所の種類の記録は、その種類の承認で座標ごと渡る

<!-- prose model.caption -->
衛星が記録を読むときに通るもの

<!-- prose sections.makes.tldr -->
衛星が承認した種類の記録を期間で読めるエンドポイントと、読んだものを残す台帳を作る。

<!-- prose sections.change.tldr -->
衛星の資格情報で記録が読めるようになり、契約の版が 1.2 に、設定画面の文が変わる。

<!-- prose sections.lost.tldr -->
資格情報を発行しても何も渡らない状態は終わる。2 つの AI は更新した日から読める。

<!-- prose sections.uses.tldr -->
ローカル AI に先週をまとめさせ、何が渡ったかを書き出しで確かめられる。

<!-- prose sections.watch.tldr -->
座標を含む題名は欄ごと落ち、消した時間の写真は中身が空で渡る。期間は始まりの時刻。

<!-- prose sections.findings.tldr -->
重大なものは無い。中くらいの 4 件（最初の承認・座標の見落とし・戻したときの台帳と承認）を見てほしい。

<!-- prose sections.rest.tldr -->
台帳の画面・後から届いた記録の検出・原本の受け渡しは作らない。台帳の持ち方は AI に任せた。

<!-- prose features[read].summary -->
種類 1 つと期間で読み、1,000 件ずつ時刻の順に返る

<!-- prose features[read].tldr -->
衛星は GET /satellite/v1/records に種類と期間を渡し、1,000 件ずつ時刻の順に読む。

<!-- prose points[read.1].text -->
衛星は種類を 1 つと期間（from・to）を指定して読み、出来事の時刻の順（同じ時刻は識別子の順）に 1 回 1,000 件まで返る

<!-- prose points[read.2].text -->
期間に入るかは記録の始まりの時刻で決め、from 以上 to 未満で当てる。続けて読む 2 つの期間で同じ記録は 2 回返らない

<!-- prose points[read.3].text -->
前の日の 23 時に始まり翌日 1 時に終わる滞在は、翌日だけの期間では返らない（始まった日の期間で返る）

<!-- prose points[read.4].text -->
1,000 件を超える期間は next_cursor で続きを読む。次のページのあるレスポンスは 1,000 件ちょうどで、記録の無いレスポンスにカーソルは付かない

<!-- prose points[read.5].text -->
誤ったリクエストは順に invalid_query → unknown_kind → field_only_kind → not_approved → invalid_cursor で拒否される。承認の有無は種類の名前が正しいときだけ答える。知らないパラメータは無視する

<!-- prose points[read.6].text -->
承認はページごとに確かめる。続きを読む途中で承認を取り消すと、次のページは 403 になる

<!-- prose points[read.7].text -->
画面で 1 件にまとめて見える重複の行（同じ内容の行・2 台の PC から届いた同じ訪問）は、まとめずに行ごとに返る

<!-- prose points[read.8].text -->
後から届いた記録（書庫の読み込みで過去の時刻に入るもの）を見つけるエンドポイントは無い。衛星は期間を読み直す

<!-- prose points[read.9].text -->
API キーや画面のログインでは通らない（403 not_satellite）。資格情報の無いリクエストは 401

<!-- prose features[approve].summary -->
読む承認のある種類だけが返り、無ければ件数も返らない

<!-- prose features[approve].tldr -->
衛星が読めるのは、本人が読む承認を与えた種類だけ。承認が無ければ 403 で件数も返らない。

<!-- prose points[approve.1].text -->
衛星がその種類の有効な読む承認を持つときだけ、その種類に今属する論理ソースの記録を返す。最初の 2 つの AI も承認の行だけで決める

<!-- prose points[approve.2].text -->
承認していない種類（未分類を含む）は 403 not_approved。件数も中身も返らない

<!-- prose points[approve.3].text -->
本人が取り消すと次のリクエストから返らない。それまでに渡った記録は戻らない

<!-- prose points[approve.4].text -->
外部 AI は ST38 の最初の承認で位置・滞在・場所・アプリ利用・ウィンドウ・ブラウザ履歴・健康・稼働状況を持つ。資格情報を発行していれば、この Story を入れた日からそれらが読める（IMP-01）

<!-- prose points[approve.5].text -->
製品の種類を本人が選び直したら、選び直した後の種類の承認で返る

<!-- prose points[approve.6].text -->
衛星が記録を読む経路はこのエンドポイントだけ。主観の /feelings など内部の API は、承認があっても衛星の資格情報では 403

<!-- prose points[approve.7].text -->
衛星が自分で書いた記録（ST39）も、読む承認が無ければ返さない

<!-- prose features[withhold].summary -->
「出さない」の印・消した記録は、承認があっても返らない

<!-- prose features[withhold].tldr -->
「出さない」の印のある記録と消した記録は、どの承認があっても返らず、返さなかったことも知らせない。

<!-- prose points[withhold.1].text -->
「出さない」の印のある記録・消した記録・本文ごと消した記録は返らない。レスポンスの件数・カーソル・エラーのどれにも、返さなかったことは表れない

<!-- prose points[withhold.2].text -->
同じ内容ハッシュの行や 2 台の PC から届いた同じ訪問のうち 1 行でも印を持てば、全部の行が返らない。消した行だけが印を持つ場合も同じ

<!-- prose points[withhold.3].text -->
書庫の位置は格納の後に別の処理で印が付く。その前でも、印の時間帯か消した滞在の時間に入れば返らない

<!-- prose features[fields].summary -->
記録は渡し、承認していない種類の欄と座標の欄を除く

<!-- prose features[fields].tldr -->
記録そのものは渡し、承認していない種類の欄と、位置を承認していない衛星には座標を含む欄を欄ごと除く。

<!-- prose points[fields.1].text -->
欄の表で別の種類に属する欄は、その種類を承認していなければ除く（写真の撮影位置は「写真の位置」の承認で決まる）

<!-- prose points[fields.2].text -->
位置を承認していない衛星には、位置・滞在・場所以外の種類の記録から、座標の名前の欄（lat・lon など）と座標を見つけた値の欄を、どの深さでも除く

<!-- prose points[fields.3].text -->
PC の閲覧の URL と題名・ウィンドウの題名と URL・主観のひとことも、座標を含めば位置を承認していない衛星には除く（書庫の閲覧と同じ扱い）

<!-- prose points[fields.4].text -->
座標は部分だけ伏せず、その値を持つキーごと除く。配列の中の文字列に座標があれば配列ごと除く

<!-- prose points[fields.5].text -->
座標の見つけ方は書き出しと同じ形を、渡す欄の文字列ごとに当てる。原文に無く解析した値にだけある座標も見つける

<!-- prose points[fields.6].text -->
書き出しの形に無い座標の書き方（前置きの付いた名前の数値 start_lat など）は見落とす（IMP-02）

<!-- prose points[fields.7].text -->
欄を除いても DB の記録は書き換えない。位置を承認した衛星には文字列の座標も座標の名前の欄も渡る

<!-- prose features[erased].summary -->
消した滞在の時間に重なる記録は、ソースを問わず座標を渡さない

<!-- prose features[erased].tldr -->
本人が消した滞在の時間に重なる記録は、どの承認があっても座標を渡さない。書き出しと同じ範囲にする。

<!-- prose points[erased.1].text -->
消した滞在の時間に入る記録のうち、書き出しが緯度経度を持つとみなす論理ソース（写真・動画・場所・位置など。一覧に無い新しいソースも）の記録は、payload を {} にして渡す

<!-- prose points[erased.2].text -->
緯度経度を持たないと決めた論理ソース（ウィンドウ・閲覧・主観など）は、座標の名前の欄と座標を見つけた欄だけを除き、ほかの欄は渡す

<!-- prose points[erased.3].text -->
「時間に入る」は記録の幅で見る。消した時間の前に始まっても、幅（動画の長さ・次の記録まで）が重なれば除く。期間の当て方（始まりの時刻）とは別の規則

<!-- prose points[erased.4].text -->
消した時間の写真・動画・場所は、記録の識別子と時刻だけが渡り、幅や長さなど座標でない欄も渡らない

<!-- prose points[erased.5].text -->
除く範囲はリクエストのときの消した滞在で決める。滞在を戻すと次から座標を渡す。作り直しで消えた滞在の時間では除かない

<!-- prose features[shape].summary -->
版 1 の記録の形（10 個のフィールド）だけを渡す

<!-- prose features[shape].tldr -->
記録は 10 個のフィールドだけで渡り、原文・端末の識別子・内容ハッシュは渡らない。この形は版 1 の間変えられない。

<!-- prose points[shape.1].text -->
記録は id・logical_source・kind・event_time・end_time・tz_offset_min・tz_id・origin・schema_version・payload だけを持つ

<!-- prose points[shape.2].text -->
end_time は記録の終わりの時刻の列だけから作る。動画の長さ（duration_ms）しか持たない記録の end_time は null

<!-- prose points[shape.3].text -->
欄を除いたこと・除いた欄の名前は、記録にもレスポンスにも出ない

<!-- prose points[shape.4].text -->
前の版・文字起こし・写真と動画の原本・消去の台帳は、このエンドポイントでは返らない

<!-- prose features[ledger].summary -->
読んだリクエストと返した記録を追記のみの台帳に残す

<!-- prose features[ledger].tldr -->
衛星が何を読んだかを、リクエスト 1 行と記録 1 件 1 行で追記のみの台帳に残し、全記録の書き出しで確かめる。

<!-- prose points[ledger.1].text -->
リクエスト 1 回に 1 行（書いた順の番号・時刻・衛星・資格情報の 1 本・種類・期間・カーソルの位置・結果・件数・サーバの版）を残す

<!-- prose points[ledger.2].text -->
返した記録 1 件に 1 行（記録の識別子・内容ハッシュ・渡した表現のハッシュ・除いた欄の場所と理由）を残す

<!-- prose points[ledger.3].text -->
拒否したリクエスト・0 件のリクエスト・引数の誤りも、結果の種別つきで残る。読めなかった引数の文字列は残さない

<!-- prose points[ledger.4].text -->
台帳と読み出しの記録（ST28）は同じトランザクションで、レスポンスの前に書く。書けなければ記録を返さず 500 にし、結果 internal の行だけを書き直す

<!-- prose points[ledger.5].text -->
commit の後にレスポンスを届けられなかったときは、渡っていない読み出しが台帳に残る（多めに残ることはあり、少なく残ることは無い）

<!-- prose points[ledger.6].text -->
台帳は追記のみで、更新・削除・切り詰めを拒む。衛星の識別子の文字列・資格情報の値・記録の中身は持たない

<!-- prose points[ledger.7].text -->
台帳は記録の読み出しの API にも衛星にも出ず、全記録の書き出しに 2 つのファイル（satellite_read_requests.jsonl・satellite_read_records.jsonl）で入る

<!-- prose points[ledger.8].text -->
退避から戻すか、移行を戻すと、その後の台帳の行は消える（IMP-03）。取り消した承認も戻る（IMP-06）

<!-- prose features[contract].summary -->
衛星向けの契約を 1.2 に上げ、設定画面の文を直す

<!-- prose features[contract].tldr -->
衛星向けの契約に記録を読むエンドポイントを足して版を 1.2 にし、設定画面の節の頭の文を直す。

<!-- prose points[contract.1].text -->
衛星向けの契約・版の一覧・確かめるエンドポイントが返す版を 1.2 にする（エンドポイントを足すだけ）

<!-- prose points[contract.2].text -->
衛星の資格情報で 2xx を返すのは、確かめる・宣言する・記録を読むエンドポイントだけ。記録を書くエンドポイントはまだ無い

<!-- prose points[contract.3].text -->
設定画面の「衛星と資格情報」の節の頭に、承認した種類は衛星が読めること・読ませた記録は戻らないこと・書き込みはまだできないことを出す

<!-- prose points[contract.4].text -->
承認した種類を衛星が読むことは、記録の写しを拠点外に置くことに数えない。サーバは今どおり外へ送る部品を持たない

<!-- prose impact.scenarios[S4].result -->
消せない。仕様は台帳を小さくする手順を定めていない（持ち方を替える案は D18 の反転条件）

<!-- prose impact.scenarios[S4].lost -->
台帳を削って DB を小さくすること

<!-- prose impact.scenarios[S1].result -->
地図のページの記録は url の欄が無く、題名だけが渡る

<!-- prose impact.scenarios[S1].lost -->
地図のページの URL と、その中の場所の名前

<!-- prose impact.scenarios[S2].result -->
3 枚の記録は識別子と時刻だけで、幅も撮影位置も無い

<!-- prose impact.scenarios[S2].lost -->
その時間の写真の中身（座標でない欄も）

<!-- prose impact.scenarios[S3].result -->
500 で記録は返らない

<!-- prose impact.scenarios[S3].lost -->
障害が直るまで、承認した衛星も記録を読めない

<!-- prose impact.rules[R1].legit -->
本人が承認し忘れた種類も読めない（承認すれば読める）

<!-- prose impact.rules[R2].legit -->
オフセットの無い時刻を送る衛星は拒否される（オフセットを付ければ通る）

<!-- prose impact.rules[R3].legit -->
なし（本人の決定どおり）

<!-- prose impact.rules[R4].legit -->
地図でないページの題名や URL も、座標を含めば一緒に渡らない

<!-- prose impact.rules[R5].legit -->
消した時間の写真の幅や動画の長さなど、座標でない欄も渡らない

<!-- prose impact.rules[R6].legit -->
台帳の表が書けない障害の間、承認した衛星も何も読めない

<!-- prose impact.rules[R7].legit -->
台帳が大きくなっても、古い行を消して減らせない

<!-- prose impact.rules[R8].legit -->
なし（同じ記録は記録を読むエンドポイントから読める）

<!-- prose impact.rules[R9].legit -->
なし（契約を生成し直せば通る）

<!-- prose impact.rules[R10].legit -->
なし（版 1 だけで、外す予定も無い）

<!-- prose impact.rules[R11].legit -->
なし（この Story は宣言の振る舞いを変えない）

<!-- prose impact.rules[R12].legit -->
なし（文だけ）

<!-- prose impact.findings[IMP-01].title -->
2 つの AI の最初の承認が、この版に更新した日から効く

<!-- prose impact.findings[IMP-01].text -->
ST38 は「記録が渡るのは ST27 からで、その GO の前に承認を見直す」として外部 AI の 8 種類を受け入れた。読むエンドポイントはこの Story で開くので、資格情報を発行してあれば、ST27 を待たずに更新した日から渡る。

<!-- prose impact.findings[IMP-02].title -->
規則に無い書き方の座標は見落として渡る

<!-- prose impact.findings[IMP-02].text -->
座標は名前（lat・lon など）と書き出しの値の形で探す。start_lat のような前置きの付いた名前の数値や、数値と文字列の混ざった配列の座標は見つからず、位置を承認していない衛星と、消した時間の緯度経度を持たないソースから渡る。

<!-- prose impact.findings[IMP-03].title -->
退避から戻すか前の版へ戻すと、台帳の行が消える

<!-- prose impact.findings[IMP-03].text -->
台帳は DB の中だけにあるので、退避から戻すとその後の行が消える。前の版へ戻す道具は無く、手で移行を戻すと台帳ごと消える。何が渡ったかの記録は、ほかに残らない。

<!-- prose impact.findings[IMP-06].title -->
退避から戻すと、取り消した承認が戻り、衛星がまた読める

<!-- prose impact.findings[IMP-06].text -->
ST38 は「ST45 より前は何も渡らない」として、この問題を中くらいの重さにした。この Story でその前提が終わり、戻した直後から、取り消した種類を衛星がまた読める。本人は画面で承認を見るまで気づかない。中くらいのままにするのは、戻す道具が ST32 まで無く、手で DB を戻すときだけ起きるため。

<!-- prose impact.findings[IMP-04].title -->
後から届いた記録を、衛星は期間を読み直さないと見落とす

<!-- prose impact.findings[IMP-04].text -->
収集アプリが圏外の後に遅れて送った記録・作り直しの滞在・書庫の読み込みは、過去の時刻に記録を足す。新しく届いた記録を見つけるエンドポイントは無いので、一度読んだ期間を読み直さない衛星は見落とす。

<!-- prose impact.findings[IMP-05].title -->
設定画面の「位置に属する欄」に、PC と主観の欄が出ない

<!-- prose impact.findings[IMP-05].text -->
PC の閲覧・ウィンドウ・ひとことの座標は欄の表に足さず、読み出しの関数の規則で除く。画面の「位置に属する欄」には出ないので、画面の表示と実際に除く欄がずれる（除く側が広い）。

<!-- prose impact.scope.covers[0].text -->
衛星向けの記録を読むエンドポイント（GET /satellite/v1/records）から渡る記録と、その台帳

<!-- prose impact.scope.covers[1].text -->
衛星の資格情報での内部の API の拒否と、契約の版 1.2

<!-- prose impact.scope.preconditions[0].text -->
記録が返るのは、衛星が有効な資格情報とその種類の読む承認を持つときだけ

<!-- prose impact.scope.preconditions[1].text -->
座標の欄を除くのは、位置を承認していない衛星に、位置・滞在・場所でない種類の記録を渡すときだけ

<!-- prose impact.scope.preconditions[2].text -->
消した滞在の時間で除くのは、本人が消した滞在だけ（作り直しで消えた滞在を除く）。リクエストのときの状態で決める

<!-- prose impact.scope.preconditions[3].text -->
期間に入るかは始まりの時刻だけで決める

<!-- prose impact.scope.preconditions[4].text -->
書庫の隙間の照合は、滞在の印が付く範囲（その時間の位置）の記録だけに当てる

<!-- prose impact.scope.preconditions[5].text -->
台帳は追記のみで、ハンドラまで届いたリクエストだけを残す（401・not_satellite は読み出しの記録だけ）

<!-- prose impact.scope.preconditions[6].text -->
衛星の資格情報で 2xx を返すのは、衛星向けの契約に載ったエンドポイントだけ

<!-- prose impact.scope.preconditions[7].text -->
台帳を書き出しに入れるのは全記録の書き出しだけで、画面と衛星には出さない

<!-- prose impact.scope.preconditions[8].text -->
拠点外に置かない例外は、承認した種類を衛星が読むことと、既にある例外だけ

<!-- prose impact.scope.preconditions[9].text -->
宣言・状態・版の一覧・エラーレスポンスの形は ST38 のまま（版の値だけ 1.2）

<!-- prose impact.scope.excludes[0].text -->
台帳を本人が見る画面（後の Story）

<!-- prose impact.scope.excludes[1].text -->
後から届いた記録を見つけるエンドポイント・前の版・文字起こし・原本を渡すエンドポイント

<!-- prose impact.scope.excludes[2].text -->
AI の MCP のツール（ST27）と衛星の書き込み（ST39）

<!-- prose impact.scope.residual[0].text -->
規則に無い書き方の座標は見落とす（IMP-02）

<!-- prose impact.scope.residual[1].text -->
退避から戻すと台帳の行が消え（IMP-03）、取り消した承認が戻る（IMP-06）

