# CH31 深掘りの問いの独立検査

対象: `openspec/changes/ch31-shared-nav-plain-words/deep-questions.json`（Q1〜Q5）。
材料: `docs/changes/CH31.md`（「決定済み」「確認済みの事実」は聞き直さない前提で読んだ）、`lane.json` / `lane-verdict.json`、`premises.md`、`proto.html`、
正典 `browsing-views` / `collection-coverage` / `external-ingestion` / `satellite-platform` / `subjective-log`、`web/src` の該当部品、`docs/ui-direction.md`、issue #43。
手順 1〜8 は問いの一覧を読む前にやり、そのあとで突き合わせた。

## 手順ごとの記録（問いを読む前）

**手順 1（要件どうしの衝突）** —— この change は `satisfies: []` だが、触る画面の振る舞いは正典が決めている。この change の手で、次の 6 か所と食い違いうる。
- `browsing-views`「ルートは今日の 1 日の画面で、日を移れる」は、行き先を **1 日の画面の上**に置くと書いている（spec.md:346、Scenario 380–386）。下に固定するとこの本文を書き換えることになる → R5
- `browsing-views`「一覧は作り直した基準を出す」は、基準を一覧の上に文字で出すと書き、Scenario は「半径 50 m / 10 分」という字面で確かめている（spec.md:246–256）→ R6
- `collection-coverage` のひとスクロールの予算（640 / 1,280 px。spec.md:843–846、960–968）。行き先の行を足すと格子が下がる。予算は実寸でもう超えている → R2
- `subjective-log` は、送れなかった値とひとことを消さないと決めている（spec.md:763・765・910）。気分を書く画面に行き先を置くと、画面を離れたときにそれが捨てられる道ができる → R1
- `satellite-platform` は、衛星の識別子を画面に出すと決めている（spec.md:339・345）。F3 の「設定の衛星の識別子」を消すと、この本文を書き換えることになる → R10
- `external-ingestion` は、「直近に置いた書庫」の箱を 160 px 以下にし、読めなかったことを省かないと決めている（spec.md:818–820）。箱の中に手順を開く欄を足すと、この上限に当たる → R9

**手順 2（扉の幅）** —— この change に扉は無い。依頼の「骨格と表面の既存の決定は変えない」には、解釈の幅が 1 か所ある。2026-10-12 の表面の決定の逐語（`docs/ui-direction.md:128`）が「画面の並び（導線・ボタンの置き場）も今のまま」と言っていて、依頼の項目 1 と字面で食い違う → R16

**手順 3（新たに立つ一方通行）** —— 列の型・保存形式・鍵の計算に触る変更は無い。lane の paths は `web/src` と文書だけで、API にも移行にも触らない（`lane.json`）。
一方通行は 1 つだけ見つけた。気分を書く画面に行き先を常に置くと、送っていない入力を捨てる道が毎日の操作の中にできる（`discarded`）→ R1

**手順 4（日常に影響する選択）** —— 行き先の並びは毎日目に入る（Q1）。過去の日を見ているときに「今日」を押して戻れるかどうかは、毎日の操作の回数に効く → R3

**手順 5（既存コードとの突き合わせ）**
- 設定の画面の戻り道は `href="#/"`（1 日の画面）なのに、文字が `common.toCoverage`（「稼働状況へ」）になっている（`web/src/SettingsView.tsx:167`、`web/src/messages.ts:22`）。共通の並びに置き換えれば消える不具合なので、問いは要らない。ただし Q1 の context は「設定は見出しの行の右に 1 日の画面だけ」と書いていて、文字が食い違っていることには触れていない
- 稼働状況の達成の表の「0.00」は、収集を始めていて分母が 0 の行で出る（`web/src/AchievementPanel.tsx:70`、`crates/server/src/coverage.rs:1321`）→ R7
- 「成功条件 1 の達成」は画面に表示される文字ではなく、`aria-label` にしか使われていない（`web/src/AchievementPanel.tsx:21`）→ R8
- 読み出しに失敗したときの文が、内部のエラーコード（`status_500`・`unexpected_shape`）をそのまま画面に出している（`web/src/messages.ts:309・442・571・625`）→ R12
- ログイン画面の入力欄は、2026-10-12 から既に他の画面と同じ配色になっている（`git log -S"inputStyle(c)" -- web/src/session.tsx` → c20ef7ee3）→ R13

**手順 6（過去の取りこぼし）** —— `upstream_misses.py report` の観点のうち 2 つが当てはまる。
「画面の寸法を根拠にした Scenario は proto を描いて測る」（ST02 Q30）は R2 に当たり、問いの「約 40 px」は測っていない。
「処置が Requirement の本文や Scenario を変えるなら kind を premise にして返す」（ST59 Q4）は R5・R6・R10 に当たる。時計・保存場所・書庫の観点は、この change に当てはまらない。

**手順 7（族の網羅）** —— Q1 の「今いる画面の示し方」には兄弟がある。過去の日の 1 日の画面、`#/master/places`、`#/settings/satellites`、暦に無い日付の 2 つの画面がそれで、どれも決まっていない → R3。
Q1 の「気分を書く画面からの戻り方」の兄弟には「戻るときに送っていない入力をどうするか」がある → R1。
Q4 の「作り手の言葉」の兄弟は 2 つある。エラーコードは R12、達成の文の中の「分母」は R8。

**手順 8（前提の確かさ）** —— `premises.md` は「外の形式に依る決定なし」と書いている。しかし R1 の扱いは、ブラウザが「リンクを押したとき、移る前に欄の blur を起こすか」に依る。携帯の実物では確かめていない → R15

## 突き合わせ（一覧との対応）

| 手順で見つけた論点 | 一覧 | 指摘 |
|---|---|---|
| 気分の画面を離れると送っていない入力が捨てられる | 無い | R1（抜け） |
| ひとスクロールの予算をさらに超える | Q1 の points に「予算に効く」とだけある | R2 |
| 今いる画面の判定（過去の日・タブ・下位のアドレス） | 無い | R3（抜け） |
| ログアウトの行の位置 | 無い。Q1 は帯を一番上としている | R4 |
| 下に固定すると正典の本文が変わる | Q1 に書かれていない | R5 |
| 基準の文の Scenario の字面 | Q2（「仕様はそのまま」と書いている） | R6 |
| 分母 0 の行の表示 | Q3 の context が誤っている | R7 |
| 達成の文の「分母」・aria-label | Q3 | R8 |
| 書庫の箱の 160 px | Q4 | R9 |
| 衛星の識別子は正典が出すと決めている | Q4 の案「全部消す」の cost に無い | R10 |
| 全画面を洗う規則の線引き・並走する ST45 | Q5 | R11 |
| エラーコード | 無い | R12（抜け） |
| ログイン画面の今の状態 | Q1 | R13・R14 |

---

## R1. 気分を書く画面に行き先を置くと、送っていない値とひとことが黙って捨てられる道ができる。この扱いを決める問いが無い
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: web/src/FeelView.tsx:101-103（`draft`・`pending` はコンポーネントの state にしか無い）/ web/src/FeelView.tsx:343（快–不快を押していないとき、ひとことは「送らずに持っておき」）/ web/src/FeelView.tsx:307（上限を超えている間は送らずに保持）/ openspec/specs/subjective-log/spec.md:763・765（押した値とひとことを消さない）/ openspec/specs/subjective-log/spec.md:910（届かなかった値は送り直しを待つ）/ web/src/main.tsx:13・web/src/Root.tsx:51（ハッシュが変わると FeelView はアンマウントされる）
- kind: conflict
- loss: discarded
- 提案: 問いを 1 つ足す（A。`loss: discarded`）。次の 3 つの状態のときに共通の並びか「← 一覧へ戻る」を押したらどうするかを問う ——（a）快–不快を押す前に入れたひとこと（b）2,000 字を超えて保持しているひとこと（c）届かずに送り直しを待っている値。選択肢は「確かめてから移る」「移る前に送る・控える」「捨てる（今の戻るボタンと同じ）」。
  Q1 の「気分を書く画面からの戻り方」の points にもこの関係を 1 行書く。
- 処置: escalated — Q6（A。loss: discarded）を足した。推奨は「確かめてから移る」

## R2. 共通の並びを上の行に置くと、稼働状況のひとスクロールの予算からさらに外れる。予算をどう扱うかを問いが決めていない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: openspec/specs/collection-coverage/spec.md:843-846・960-968（640 / 1,280 px）/ web/e2e/archive-layout.spec.ts:141-160（実寸で既に超えている。`test.fail` が D20（仮）、絶対値の 1,280 px は D23（仮）で見ていない）/ web/src/__tests__/one-scroll.test.tsx:60（`render(<App />)` で `Root` と `Gate` を含まない。並びを `Root` に置くと、jsdom の勘定は増えた高さを数えない）/ web/src/App.tsx:111-112（「行を増やすと、ひとスクロールの勘定に効く」）
- kind: conflict
- 提案: Q1 の案「上の行」に cost を 1 行足す —— 「稼働状況の要件『ひとスクロール以内』からさらに外れる。選ぶと予算を変える判断になる」（ST12 Q9 と同じ書き方）。「約 40 px」は proto ではなく実際の画面で測った値に直す。
  稼働状況だけは見出しの行に置く、予算から並びの行を除いて数える、といった扱いを、Q1 の選択肢か design のどちらで決めるかを明記する。
- 処置: escalated — Q1（見た目の問い）。points と context に、予算は実寸で既に超えていること・上の行は並びの行を除いて数えるよう仕様を書き換えること（推奨）・高さは測っていないことを書いた。「約 40 px」は消した

## R3. 「今いる画面」を何で判定するかが決まっていない。過去の日を見ているときは「今日」を押せなくなる
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: Q1 の推奨「今いる画面は太字と下線で示し、リンクにしない」/ openspec/changes/ch31-shared-nav-plain-words/proto.html の `navHtml`（`here = state.page`。1 日の画面なら、日付に依らず「今日」をリンクにしない）/ web/src/Root.tsx:43-66（`#/day/YYYY-MM-DD`・`#/master/places`・`#/settings/satellites`・暦に無い日付の 2 つの画面）
- kind: daily
- 提案: Q1 の選択肢に次の決め方を足す。`#/day/<過去の日>` では「今日」をリンクのまま残すか（推奨の候補）。`#/master/places` と `#/settings/satellites` はどの項目を今いる画面とするか。暦に無い日付の画面と FeelInvalid に並びを置くか。
  B（推奨つき）で足りる。
- 処置: escalated — Q1 の draft に今いる画面の判定（今日の 1 日の画面だけが「今日」・場所のタブはマスタ管理・衛星の節は設定・暦に無い日付ではどれも違う）を推奨として書き、本人が Q1 で選ぶ

## R4. 前提が誤り: いちばん上にあるのは帯ではなく、ログアウトの行。proto もその行を描いていない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: web/src/main.tsx:13（`<Gate><Root /></Gate>`）/ web/src/session.tsx:61（`Gate` は全画面の先頭に、右寄せのログアウトの `header` を置く）/ web/src/Root.tsx:20-27（帯は `Root` の中なので、ログアウトの行より下になる）/ Q1 の points 3・figure・proto（帯 → 並び → 見出し。ログアウトの行が無い）
- kind: premise
- 提案: Q1 の points 3 を「上からログアウトの行・帯の順に並んでいる」に直す。ログアウトを共通の並びの行に入れて 1 行にまとめるか、別の行のまま残すかを Q1 の選択肢に足す。
  2 行になると R2 の予算に効く。
- 処置: fixed deep-questions.json —— Q1 の points と draft をログアウトの行 → 帯 → 並びの順に直し、proto にもログアウトの行を描いた

## R5. 案「携帯は下に固定」を選ぶと browsing-views の本文と Scenario を書き換えることになるが、Q1 にそれが書かれていない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: openspec/specs/browsing-views/spec.md:346（「1 日の画面の上に稼働状況とマスタ管理への行き先を置き」）/ openspec/specs/browsing-views/spec.md:380-386（Scenario「1 日の画面の上にある…行き先を選ぶ」）
- kind: premise
- 提案: Q1 の context か、案「携帯は下に固定」の説明に「選ぶと正典の『ルートは今日の 1 日の画面で、日を移れる』の本文を書き換える」と書く（Q2 が仕様の書き換えを明示しているのと同じ扱い）。
- 処置: fixed deep-questions.json —— Q1 の context と proto の案の説明に、下に固定する案は 1 日の画面の「上に行き先を置く」仕様を書き換えることを書いた

## R6. 前提が誤り: Q2 の「言い換えて残すなら仕様はそのまま」は成り立たない。Scenario が「半径 50 m / 10 分」という字面で確かめている
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: openspec/specs/browsing-views/spec.md:253-261（THEN「一覧の上に『半径 50 m / 10 分』と出る」「その基準が添えてある」）/ web/src/__tests__/DayView.test.tsx:99・144-148（字面の照合）/ Q2 の推奨の文「滞在は、半径 100 m の中に 10 分以上とどまった時間です」（「半径 100 m / 10 分」を含まない）
- kind: premise
- 提案: Q2 の points 3 と推奨の gain を直す。「言い換えるなら Requirement の本文はそのままで、Scenario の字面（2 本）を書き換える」とする。
  字面を変えずに前後へ説明を足す案（「半径 100 m / 10 分（この範囲に 10 分以上いた所を滞在にしている）」）も選べるようにする。
- 処置: fixed deep-questions.json —— Q2 の points を「出す場所の決まりは変わらず、確かめ方の字面だけ直す」に直した

## R7. 前提が誤り: 対象の日が 0 の行は、今は「未開始」ではなく「0.00」と出る。推奨の切り上げでは「必要な日 0」なのに達成していない、と読める行が出る
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: web/src/AchievementPanel.tsx:70（「未開始」は `collection_started_on === null` のときだけ。始めていて分母が 0 なら `threshold.toFixed(2)` = 「0.00」）/ crates/server/src/coverage.rs:1321（`met` は `denominator > 0` を要る）/ Q3 の context「対象の日が 0 の行は今と同じく『未開始』と出す」
- kind: premise
- 提案: Q3 の context を事実に合わせる（今は「0.00」と出る。依頼の F3 にある 0.00 はこの行）。始めていて対象の日が 0 の行に何を出すか（「まだ数える日が無い」など）を、推奨の案の中で決める。
  切り上げた「0」と「届かない」が同じ行に並ばないようにする。
- 処置: fixed deep-questions.json —— Q3 の points に「対象の日 0 の行は今 0.00」を書き、推奨では必要な日を「—」と出すと context に書いた

## R8. Q3 の対象から、達成の文の中の「分母」が漏れている。「成功条件 1 の達成」は画面に表示される文字ではない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: web/src/messages.ts:320-321（「5 本すべてが分母の 95 % 以上」「分母の 95 % に届かないソースがある」）/ web/src/AchievementPanel.tsx:21（`m.label` は `aria-label` だけ）/ Q3 の points 3「表の上の『成功条件 1 の達成』は…」
- kind: premise
- 提案: Q3 の推奨の gain に、合否の文の「分母」も同じ言葉に直すことを書く。points 3 は「画面には出ていない。読み上げの名前（aria-label）として残っている」に直す。
  Q5 の推奨の試験は「分母」を見ないので、Q3 で拾わないと残る。
- 処置: fixed deep-questions.json —— Q3 の context に合否の文の「分母」を足し、「成功条件 1 の達成」は読み上げだけに使われていると直した

## R9. Q4 の推奨（「どうすれば？」を開くと手順が出る）は、書庫の箱の 160 px の上限と「読めなかったことは省かない」に当たる。開く場所が決まっていない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: openspec/specs/external-ingestion/spec.md:818-820（箱は 160 CSS px 以下・省くときも読めなかったことは省かない）/ openspec/specs/collection-coverage/spec.md:846（予算は箱の高さを 160 px まで除いて数える）/ web/src/messages.ts:352
- kind: conflict
- 提案: Q4 の推奨の gain に、手順を開く場所を書く（箱の外の下に開く、箱の中なら上限の 160 px に数える、など）。開いた手順で読めなかったことの行を押し出さないこと、開いた高さを予算に数えるかも書く。
- 処置: escalated — Q4。context に、開くのは押したときだけで、開いた直後の箱は今より短く 160 px の上限と「省かない」決まりは変わらないと書いた

## R10. Q4 の案「全部消す」の cost に、正典の本文を書き換えることが書かれていない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: openspec/specs/satellite-platform/spec.md:339（小節に「衛星の名前・識別子」を入れる）/ openspec/specs/satellite-platform/spec.md:345（外した衛星を名前と識別子で並べる）/ web/src/SatellitesPanel.tsx:231・422
- kind: premise
- 提案: 案「全部消す」の cost に「正典の『設定画面に「衛星と資格情報」の節がある』の本文を書き換える」を足す。推奨の「識別子は今のまま残す」は正典どおりなので、その旨を gain に書く。
- 処置: fixed deep-questions.json —— Q4 の案「全部消す」の cost に、衛星の識別子を画面に出す仕様を書き換えることを足した

## R11. Q5 の推奨の規則は、範囲外の箇所と正当な数値にも当たる。線引きが決まっていない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: web/src/places.ts:177・web/src/PlaceForms.tsx:209（場所の候補の座標を小数 4 桁で出す）/ web/src/messages.ts:247（衛星の登録を断る文「『c03-』のような…前置き」は、利用者が入れた識別子への説明）/ web/src/messages.ts:280（承認の欄の「含まれる論理ソース」。依頼は承認の欄を範囲外にしている）/ openspec/changes/st45-satellite-read-gate/tasks.md:113（並走する ST45 が `messages.ts` の衛星の節を書き換える）
- kind: conflict
- 提案: Q5 の推奨の案に、規則の対象外を書く —— 座標（場所の画面）・利用者が入れた値を引用した断りの文・承認の欄（範囲外）。衛星の節の文言には触らない（ST45 と同じ行を取り合わない）ことも書く。
  後から足す画面にも効かせる規則なら、置き場（`docs/ui-direction.md` の節か ADR か）も決める。
- 処置: escalated — Q5。context に規則から外すもの（衛星の登録の形の説明・承認の欄（ST45 と重なる）・場所の候補の座標）を書き、本人が範囲として選ぶ

## R12. 内部のエラーコード（status_500 など）がそのまま画面に出ていることが、Q4 にも Q5 の規則にも入っていない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: web/src/messages.ts:309・311・442・489・494・571・625・638（`（${why}）` を文に埋め込む）/ web/src/App.tsx:86（`why` は `status_${res.status}`）/ web/src/MasterView.tsx:82（`unexpected_shape`）
- kind: technical
- 提案: Q4 の「内部の名前」の対象か Q5 の規則に、エラーコードを入れるかを足す（言い換えて、コードは開いたときだけ出す、など）。B（推奨つき）で足りる。
- 処置: fixed deep-questions.json —— Q4 の context と Q5 の規則にエラーの名前を足した（利用者の言葉で出し、名前は開いたときだけ）

## R13. 前提: ログイン画面の入力欄は既に他の画面と同じ配色になっている。残っている違いは 44 px / 24 px の下限で、Q1 の推奨がそれを外すかどうかが分からない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: web/src/session.tsx:19・132-145（`inputStyle(c)` / `primaryStyle(c)` に `INPUT_FLOOR = { minHeight: 44, fontSize: 24 }` を重ねている）/ `git log -S"inputStyle(c)" -- web/src/session.tsx` → c20ef7ee3（2026-10-12。issue #43 は 2026-10-04）/ openspec/changes/archive/2026-10-04-st28-private-network-only/design.md:147（ST28 D10「44 px の押す面・24 px の文字の下限」）/ web/src/WebPasswordChangePanel.tsx:76-79（下限なし）
- kind: premise
- 提案: Q1 の context に、今の入力欄の状態を書く（配色は揃っていて、違うのは寸法だけ）。推奨の「設定の合言葉の変更と同じ見た目」が ST28 D10 の 44 px / 24 px を外すのか残すのかを draft に明記する。
- 処置: fixed deep-questions.json —— Q1 の context と draft に、色は揃っていて残る違いは 44 px の高さと位置であること、推奨では 44 px（ST28 の決定）を残すことを書いた

## R14. 不要: Q1 のログイン画面の選択肢「今のまま左上」は、依頼が中央と決めている
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: docs/changes/CH31.md:31（「3. ログイン画面を中央に置き…（#43 を閉じる）」）/ openspec/changes/ch31-shared-nav-plain-words/proto.html:164（login の案 left（「比べる用。#43 は閉じない」）
- kind: defer
- 提案: Q1 の choices から「今のまま左上」を外す。比べる用として proto に残すなら、選べる案ではないと分かる書き方にする。
- 処置: fixed deep-questions.json —— ログイン画面の「今のまま左上」を choices と proto から外した

## R15. 外の振る舞いに依る前提が premises.md に無い: 携帯でリンクを押したとき、移る前にひとことの欄の blur が起きるか
- 成果物: openspec/changes/ch31-shared-nav-plain-words/premises.md
- 根拠: openspec/changes/ch31-shared-nav-plain-words/premises.md:3（「外の形式に依る決定なし」）/ web/src/FeelView.tsx:408（ひとことを送るきっかけは `onBlur` だけ。React はアンマウントでは onBlur を呼ばない）
- kind: premise
- 提案: R1 の問いを足すなら、premises.md に 1 行足す。携帯のブラウザ（Android の Chrome）で、ひとことの欄にいるまま共通の並びのリンクを押したとき、blur が hashchange より先に起きるか。確かさは実物で確かめるまで 4 未満とする。
- 処置: fixed premises.md —— blur の前提を確かさ 1 で表に書き、Q6 の推奨はこれに依らないこと・loss のある決定を載せないことを書いた。Q6 の context にも 1 行

## R16. 依頼の「骨格と表面の既存の決定は変えない」と、表面の決定の逐語「導線・ボタンの置き場も今のまま」が字面で食い違う
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: docs/ui-direction.md:128（2026-10-12 の逐語「画面の並び（導線・ボタンの置き場）も今のまま」）/ docs/changes/CH31.md:29-32（項目 1 で行き先を変え、項目 4 で「骨格と表面の既存の決定は変えない」）
- kind: conflict
- 提案: 問いは要らない（項目 1 は本人の依頼）。下流が逐語を書き換えないよう、design に 1 行置く —— 新しい「画面をまたぐ枠」の節で、2026-10-12 の決定の導線の部分をこの節が置き換えると書き、逐語には手を入れない。
- 処置: rejected: 食い違いは本人の新しい決定が解いている —— `docs/changes/CH31.md` の依頼の項目 1・4（2026-12-05）が共通の行き先の置き場を決め直すと言い、`docs/ui-direction.md:128` の「画面の並びも今のまま」は 2026-10-12 の表面の作り直しの範囲を言う逐語。問いは要らない。spec の段で design に「新しい節がこの部分を置き換える」と書き、逐語には手を入れない

## R17. 開発の文になっていない語・説明の無い語がある
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep-questions.json
- 根拠: Q1 の choices「塗った丸い札」/ Q3 の context「『成功条件 1 の達成』の札」/ Q4 の points 2「登録簿の表示名」/ .harness2/skills/story-upstream/SKILL.md:27-30（札はハーネスの中だけの語。プロジェクト固有の語は初出で説明する）
- kind: technical
- 提案: 「塗りつぶしのバッジ（ピル）」「aria-label」と書く。「登録簿」は「ソースの一覧（サーバが持つソースごとの表示名の表）」のように、その場で言い換える。
- 処置: fixed deep-questions.json —— 「札」を「アクセントで塗る」・読み上げの文言に、「登録簿」を「ソースの表示名」に直した

