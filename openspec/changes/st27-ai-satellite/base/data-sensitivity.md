# data-sensitivity の書いた時点の正典（spec_merge.py snapshot。archive の 3-way の base。手で直さない）

### Requirement: 外部 AI とローカル AI は、最初の承認を 1 回だけ持つ

THE SYSTEM SHALL 移行で、「外部 AI」に `location`・`stay`・`place`・`app-usage`・`window`・`browser-history`・`health`・`operation` の読む承認を入れる。
THE SYSTEM SHALL 移行で、「ローカル AI」に `location`・`stay`・`place`・`app-usage`・`window`・`browser-history`・`health`・`search-watch`・`operation`・`photo`・`video`・`photo-location`・`screenshot`・`subjective`・`attribute` の読む承認を入れる。
THE SYSTEM SHALL 「外部 AI」に `search-watch` を承認しない。どちらの AI にも `person` と `unclassified` を承認せず、書く承認を入れない。
THE SYSTEM SHALL 最初の承認を、「最初の承認を入れた」印を見て 1 回だけ入れ、移行を当て直しても（起動し直しても）入れ直さない。本人が取り消した最初の承認は戻さない。
THE SYSTEM SHALL 最初の 2 つの AI を、宣言を送らなくても `unclassified` を除くすべての種類を読むと宣言した衛星として扱い、承認待ちに数えない。
THE SYSTEM SHALL 最初の 2 つの AI の、承認していない種類（最初から承認しなかった種類と、本人が取り消した種類）の状態を「承認していない」（`not_approved`）にする。

導出元: FR-88 / PERM-3〜PERM-6。深掘り Q1（推奨: 外部 AI に検索・視聴の履歴を最初は承認しない。後から画面で承認できる）・C3。review/deep.md R8。D8（仮）。
外部 AI に最初から承認した種類は、AI の経路（ST27）と読み出しの口（ST45）ができた時点で外へ出る。取り消せば、その後は出ない（出た分は戻らない。PERM-12）。
最初の承認を「生きた承認が無ければ入れる」形にすると、本人が取り消した承認が次の起動で戻る。印で 1 回だけにする。

#### Scenario: 移行の後、2 つの AI の承認は最初の表のとおり

- **WHEN** すべての移行を当てた DB で、画面のログインで衛星の一覧を読む
- **THEN** 「外部 AI」の読む承認は 8 種類、「ローカル AI」の読む承認は 15 種類で、種類の組は上のとおり、外部 AI の `search-watch` は承認されておらず、書く承認はどちらにも無い

#### Scenario: 取り消した最初の承認は、移行を当て直しても戻らない

- **GIVEN** 本人が「外部 AI」の `location` の読む承認を取り消した
- **WHEN** すべての移行をもう一度当て、サーバを起動し直して衛星の一覧を読む
- **THEN** 「外部 AI」の `location` は承認されておらず、ほかの 7 種類の承認は残っている

#### Scenario: 移行を当て直しても最初の承認は増えない

- **WHEN** すべての移行を 2 回当てた DB で、承認の行を数える
- **THEN** 承認の行は 23 行（外部 AI 8・ローカル AI 15）である

#### Scenario: 外部 AI に検索・視聴の履歴を後から承認できる

- **WHEN** 画面のログインで、正しいパスワードを付けて「外部 AI」に `search-watch` の読む承認を求める
- **THEN** 応答は 200 で、衛星の一覧の「外部 AI」の `search-watch` は承認されている

#### Scenario: 移行の後、衛星の承認待ちの件数は 0

- **WHEN** すべての移行を当てた DB で、画面のログインで衛星の一覧を読む
- **THEN** `pending_total` は 0 で、「外部 AI」の `search-watch` と `person` の読むの状態は `not_approved` である

#### Scenario: 外部 AI の承認を取り消すと、承認していない状態になり、承認待ちは増えない

- **WHEN** 「外部 AI」の `location` の読む承認を取り消し、衛星の一覧を読む
- **THEN** 「外部 AI」の `location` の読むの状態は `not_approved` で、`pending_total` は 0 のまま

### Requirement: 衛星には、読む承認のある種類の記録だけを返す

WHEN 衛星が記録をリクエストする THE SYSTEM SHALL その衛星がその種類の有効な読む承認（取り消していない承認の行）を持つときだけ、その種類に今属する論理ソースの記録を返す。最初の 2 つの AI も、宣言の行でなく承認の行だけで決める。
THE SYSTEM SHALL 論理ソースの種類を本人が選び直した後は、選び直した後の種類の承認で決める。
THE SYSTEM SHALL 衛星が記録とそこから導いた結果を読む経路を、衛星向けの記録を読むエンドポイント（`satellite-platform`「衛星は承認した種類の記録を、種類と期間を指定して読める」）と、導いた結果のエンドポイント（`satellite-platform`「衛星は滞在ごとに、どの登録した場所に当たるかを読める」「衛星は登録した場所ごとに、最初と最後に居た日と合計の時間を読める」）だけにし、どちらも承認・印・欄の除去・台帳を同じ 1 つの関数で当てる。
WHEN 衛星が導いた結果をリクエストする THE SYSTEM SHALL 結果の材料にする種類（滞在の場所と場所ごとの期間は `stay` と `place`）の全部に有効な読む承認があるときだけ結果を返し、1 つでも無ければ 403 `{"error": "not_approved"}` で、件数も中身も返さない。
THE SYSTEM SHALL 導いた結果を、その衛星に記録を読むエンドポイントが返す記録（「出さない」の印のある記録・消した記録を除き、欄を除いた後の解析した値）だけから計算し、記録の原文と、衛星に返さない記録を計算に使わない。内部の API（主観の `/feelings`・`/feelings/reminder` を含む）は、衛星の資格情報では今どおり 403 で拒否する。

導出元: FR-63 / FR-102 / PERM-11 / 扉 #15。C1・C2・C3・C14。申し送り `docs/handoff/ST45.md`（st17 C2・st38 C8）。design D1・D2・D3。
承認は種類ごとに与え、種類ごとに取り消せる（PERM-11）。承認は持ち出しの許可を兼ねる（FR-63 ★ 2026-10-11）。取り消せば次のリクエストから返さない（渡った分は戻らない。PERM-12）。
衛星が自分で書いた記録も、読む承認が無ければ返さない（C14。衛星の書き込みは ST39）。
承認・印・欄の除去・台帳は、サーバの中の 1 つの関数で当てる（design D2）。

★ CH38（defaults.md C6・C7・C8・C17。design D3（仮）・D4）: 導いた結果のエンドポイントを足し、経路を 2 種類に広げた。導いた結果は衛星が承認済みの記録から自分で計算できる範囲を越えないので、新しい種類（承認の単位）を作らず、材料の種類の承認で決める。原文から計算すると、消した滞在の時間に作った場所の名前のように、記録を読むエンドポイントでは渡らないものが結果に入るので、承認・印・欄の除去を当てた後の値から計算する。後の AI の経路（ST27 の MCP のツール）も同じ関数を通す（`docs/handoff/ST27.md`）。

#### Scenario: 承認した種類の記録だけが返り、承認していない種類は返らない

- **GIVEN** 衛星「旅行メモ」が `location` の読む承認を持ち、`stay` は承認していない。同じ日に位置の記録と滞在がある
- **WHEN** 「旅行メモ」がその日の `location` をリクエストし、続けて `stay` をリクエストする
- **THEN** 1 回目は位置の記録だけを返し、2 回目は 403 `not_approved` で滞在を含まない

#### Scenario: 承認を取り消すと、次のリクエストから返らない

- **GIVEN** 衛星「旅行メモ」が `location` の読む承認を持ち、その日の位置の記録を 1 回読んだ
- **WHEN** 本人が `location` の読む承認を取り消し、「旅行メモ」が同じリクエストを送る
- **THEN** 2 回目は 403 `not_approved` である

#### Scenario: 種類を選び直した製品の記録は、選び直した後の種類の承認で返る

- **GIVEN** 衛星「旅行メモ」が `browser-history` の読む承認を持ち `search-watch` は承認していない。製品「ショッピング」の論理ソースは `search-watch` にあり、その日に 2 件の記録がある
- **WHEN** 「旅行メモ」がその日の `browser-history` をリクエストし、本人が「ショッピング」の論理ソースを `browser-history` に選び直してから、もう一度同じリクエストを送る
- **THEN** 1 回目に「ショッピング」の記録は無く、2 回目に「ショッピング」の 2 件がある

#### Scenario: 外部 AI は最初の承認に無い種類を読めない

- **GIVEN** 最初の承認のままの「外部 AI」と、その日の YouTube の視聴の記録（`search-watch`）・主観の記録（`subjective`）
- **WHEN** 「外部 AI」の資格情報で、その日の `search-watch` と `subjective` をリクエストする
- **THEN** どちらも 403 `not_approved` である

#### Scenario: 衛星の資格情報では主観の内部の API は通らない

- **GIVEN** 衛星「ローカル AI」が `subjective` の読む承認を持つ
- **WHEN** 「ローカル AI」の資格情報で `GET /feelings` と `GET /feelings/reminder` を呼ぶ
- **THEN** どちらも 403 で、本文は内部の API のエラーの 1 つの文字列で、主観の記録を含まない

#### Scenario: 導いた結果は、材料の種類の片方だけの承認では返らない

- **GIVEN** 衛星「旅行メモ」が `stay` の読む承認を持ち、`place` は承認していない。登録した場所「カフェ」と、そこに当たる滞在がある
- **WHEN** 「旅行メモ」が `GET /satellite/v1/stay-places` を滞在のある期間で呼び、続けて `GET /satellite/v1/place-periods` を呼ぶ
- **THEN** どちらも 403 で、本文は `{"error": "not_approved"}` で、場所の識別子も名前も件数も含まない

#### Scenario: 「出さない」の印のある滞在は、導いた結果の計算に入らない

- **GIVEN** 衛星「旅行メモ」が `stay` と `place` の読む承認を持ち、登録した場所「カフェ」に当たる滞在が 11-02 と 11-05 の 2 件あり、11-02 の滞在に「出さない」の印がある
- **WHEN** 「旅行メモ」が 11-01 から 11-08 の期間で `GET /satellite/v1/stay-places` を呼び、続けて `GET /satellite/v1/place-periods` を呼ぶ
- **THEN** 1 回目は 11-05 の滞在の 1 件だけを持ち、2 回目の「カフェ」の最初に居た日と最後に居た日はどちらも 11-05 で、合計の分は 11-05 の滞在の分だけである

#### Scenario: 原文には名前があっても、衛星に中身を返さない場所の記録の名前は渡らない

- **GIVEN** 衛星「旅行メモ」が `stay` と `place` の読む承認を持つ。場所「カフェ」は座標の記録と名前の記録を 1 件ずつ持ち、名前の記録が場所の記録の中で最後に書いたもので、その後の時間の滞在を本人が消したので、名前の記録は記録を読むエンドポイントで `payload` が `{}` で返る。名前の記録を書く前の日に「カフェ」に当たる滞在がある
- **WHEN** 「旅行メモ」が `GET /satellite/v1/place-periods` を呼び、その別の日の期間で `GET /satellite/v1/stay-places` を呼ぶ
- **THEN** 1 回目に「カフェ」の識別子も名前 `カフェ` も無く、2 回目のその滞在の `place_kind` は `unnamed` で `place_name` は `null` である

#### Scenario: 導いた結果のエンドポイントは、衛星でない資格情報では通らない

- **WHEN** API キー（内部の API の合言葉）を付けたリクエストと、資格情報の無いリクエストで、それぞれ `GET /satellite/v1/place-periods` を呼ぶ
- **THEN** 1 つ目は 403 で本文は `{"error": "not_satellite"}`、2 つ目は 401 で本文は `{"error": "unauthorized"}` で、どちらも場所を含まない

#### Scenario: 名前の記録に「出さない」の印がある場所は、その名前で返らない

- **GIVEN** 衛星「旅行メモ」が `stay` と `place` の読む承認を持ち、登録した場所「病院」は名前の記録と座標の記録を 1 件ずつ持ち、名前の記録に「出さない」の印がある。「病院」に当たる滞在が 1 件ある
- **WHEN** 「旅行メモ」がその滞在の期間で `GET /satellite/v1/stay-places` を呼び、続けて `GET /satellite/v1/place-periods` を呼ぶ
- **THEN** 1 回目のその滞在の `place_kind` は `unnamed` で、`place_id` はその滞在の識別子、`place_name` は `null` で、2 回目に「病院」の識別子も名前 `病院` も無い

#### Scenario: 本人が消した滞在は、導いた結果の計算に入らない

- **GIVEN** 衛星「旅行メモ」が `stay` と `place` の読む承認を持ち、登録した場所「カフェ」に当たる滞在が 2026-04-01 と 04-08 の 2 件あり、本人が 04-01 の滞在を消した
- **WHEN** 「旅行メモ」が 04-01 から 04-09 の期間で `GET /satellite/v1/stay-places` を呼び、続けて `GET /satellite/v1/place-periods` を呼ぶ
- **THEN** 1 回目は 04-08 の滞在の 1 件だけを持ち、2 回目の「カフェ」の `first_day` は `2026-04-08` で、`since` も `2026-04-08` である
