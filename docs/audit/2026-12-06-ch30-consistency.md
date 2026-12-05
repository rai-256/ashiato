# 整合の確認 — CH30（動画の原本も自宅の原本の置き場に保存し、量を見張る）の spec の段が FR-5・FR-6・NFR-6・§範囲外「動画の原本の保存」に置き換えの 1 行を足した（2026-12-06）

- 基準: `8fa5fec5df16f4a85074e71fd403d14fc680d23d`..`47795398c2a70e7c576fca54b28c9d6c31db965e`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base 8fa5fec5d`（改訂した要件 3 件・扉 0 項）:

- FR-5（改訂）: `docs/changes/CH30.md:31`・`docs/handoff/ST45.md:25,30`・`docs/stories/INDEX.md:33`・`docs/stories/stories.json:219`・
  `openspec/changes/ch30-store-video-originals/`（deep.md:47・defaults.md:19・design.md:167・proposal.md:21・specs/device-collection/spec.md:12）・
  正典 `openspec/specs/device-collection/spec.md:1307,1358,1405,1536,1601`
- FR-6（改訂）: `docs/changes/CH30.md:31`・`docs/handoff/ST10.md:8,9,15`・`docs/handoff/ST31.md:39`・`docs/stories/INDEX.md:33`・`stories.json:220`・
  `ch30-store-video-originals/`（deep.md:47・defaults.md:19・design.md:167・proposal.md:21・specs/device-collection/spec.md:12,127,188）・正典 `device-collection/spec.md:1694,1799`
- NFR-6（改訂）: `docs/changes/CH30.md:31`・`docs/handoff/ST31.md:8,12`・`docs/reviews/ui-direction_review.md:1772`・`docs/stories/INDEX.md:33`・`stories.json:222`・`docs/ui-direction.md:87`・
  `ch30-store-video-originals/`（deep.md:47,49・defaults.md:19・design.md:167・proposal.md:21・specs/device-collection/spec.md:12,127,266）・正典 `device-collection/spec.md:1694,1987`

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-5, FR-6, NFR-6（この監査がそれに当たる）
- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂とは関わらない）
- 検査 10（判断より新しい訂正）は何も出していない。FR-5・FR-6・NFR-6 を satisfies に持つのは ST09 だけで、ST09 は change（archive 済み `2026-10-24-st09-media-capture`）を持つので対象外。
  さらに検査 10 は ★ の日付だけを訂正として数える（`scripts/reqparse.py:103` の `STAR.findall`）ので、★ を足さない「→ CH30」の 1 行は、凍結していない Story でも拾われない（下の C1 はその穴に当たる）

`python3 scripts/check_scenarios.py .`: FAIL 59 件は全部 `openspec/changes/ch30-store-video-originals/specs/` の Scenario（下流の前で印がまだ無い）。正典の Scenario の担保なしは 0 件。

走っている change（`openspec/changes/` の archive 以外）: `ch21-trial-use-before-verify`・`ch29-create-default-dirs`・`ch30-store-video-originals`（自身）・`st45-satellite-read-gate`。ほかに上流で作成中の `st31-offsite-encrypted-copy`（`origin/docs/st31-upstream`、`282ec7a6`）。
改訂が触れるのは st45（C11 に印）と st31（C8 に印）。ch21 は道具の change で重なる文書もコードも無い。ch29 は CH30 の前提（`requires`）で、動画にも空きにも触れない。
失われるもの: なし —— st45 は原本のファイルを渡す口を作らない（`st45-satellite-read-gate/specs/satellite-platform/spec.md:118`）。st31 は拠点外の形を後から決め直せ、拠点内の組は止めない（st31 design D19）。どちらも先読みの spec は無い。

## 1. 改訂後の要件と、ほかの文書

## C1. ST09 の表題と完了の判定が、置き換えた「動画は原本を送らない」をそのまま固定している
- 重大度: 中
- 文書: docs/stories/stories.json:234
- 要件: FR-5, FR-6, NFR-6
- 根拠: stories.json:234（ST09 の done）「動画を撮ると、メタデータだけ入り原本は転送されない」・:215（表題）「写真と動画をメタごと取り込み、写真は原本も置く」（`docs/stories/ST09.md:3,97`・`docs/stories/INDEX.md:33` も同じ）。改訂後は requirements.md:167「FR-6: → CH30（2026-12-06）で … 置き換え。以後は spec を正とする」、CH30 delta `specs/device-collection/spec.md:137`「Scenario: 動画を撮ると、Wi-Fi のときに原本が D-02 に入る」。CH30 は `satisfies: []`（`docs/changes/CH30.md:4`）なので、鎖の上では FR-6 は今も ST09 が満たし、その判定は「原本は転送されない」のまま。ST09 は archive 済みで新しく作られはしないが、`/stories` と鎖の検査が読むのはこの判定
- 直すところ: stories（ST09 の完了の判定の 2 行目に「→ CH30 で置き換え（動画の原本も送る）」の印を付けるか、FR-6 を ST09 の satisfies から CH30 の置き換えとして外す。表題の「写真は原本も置く」も同じ扱い）
- 機械: 安く捕まえられる（`check_chain.py` の検査 10 か 8 で、満たす要件の本文に「→ CH<NN>（日付）で … 置き換え」の行が判断の日より新しく入ったら、凍結した Story でも warn にする。いまは ★ の日付しか数えない）
- 行き先: leave: ST09 は archive 済みの Story の判断の記録で、置き換えは要件の → の行と正典（CH30 の delta）が持つ。ST09.md は生成物で、→ の行は FR-5・FR-6 の逐語として写っている

## C2. 正典の「新しく撮ったものの原本はどの通信でも、初回の過去ぶんは Wi-Fi のときだけ送る」の送る順が、CH30 の送る順とぶつかる（CH30 は触っていない）
- 重大度: 中
- 文書: openspec/specs/device-collection/spec.md:1744
- 要件: FR-4, FR-6
- 根拠: 正典 :1744「THE SYSTEM SHALL **送り待ちの原本を**、新しく保存されたものを先に、**過去ぶんは保存された時刻の新しい順に送る**」（:1746 導出元 FR-4）。対象を画像に限らない書き方で、CH30 の後は送り待ちに動画も載る（delta :5「動画の原本を、画像の原本と同じ送り待ちの台帳に積み」）。CH30 delta :7「新しく保存された画像 → 新しく保存された動画 → **過去ぶんの画像 → 過去ぶんの動画**の順に送る（過去ぶんどうしは保存された時刻の新しい順）」。過去ぶんの動画が過去ぶんの写真より新しく保存されていると、正典 :1744 は動画を先に、CH30 は写真を先に送る。CH30 は ADDED 2・MODIFIED 1・REMOVED 2（delta :1・:255・:309）で、この Requirement を MODIFIED にしていない。archive の後、同じ capability に 2 つの順が並ぶ。delta :12 は「FR-4 … を置き換える」と書く一方、FR-4 を導出元に持つこの Requirement は残る
- 直すところ: その文書（CH30 の delta で :1740 の Requirement を MODIFIED にし、:1744 の順を「画像の中で」に絞るか、CH30 の順に書き換える。CH30 の spec の段で直すのが安い）
- 機械: 安く捕まえられる（CH30 の Scenario「送り待ちは新しい写真・新しい動画・過去ぶんの写真・過去ぶんの動画の順に送られる」の試験の材料を、過去ぶんの動画の保存の時刻を過去ぶんの写真より新しくする形にする）
- 行き先: docs（CH30 の delta で「新しく撮ったものの原本はどの通信でも、初回の過去ぶんは Wi-Fi のときだけ送る」を MODIFIED にし、送る順の条項を画像の中の順に絞って動画を含む順を CH30 の Requirement へ指した）

## C3. 送信契約の文書（`docs/collector-contract.md`）が「動画の原本は送らない」「`video_not_accepted`」「欠けは画像の 3 ソースだけ」「`HEAD` は 200 / 404」のままで、CH30 はこの文書を直す先に挙げていない
- 重大度: 中
- 文書: docs/collector-contract.md:597
- 要件: FR-6
- 根拠: collector-contract.md:595 見出し「写真の原本の受け口」・:597「**動画の原本は送らない。**写真・画像の原本だけを…送る」・:603「`HEAD` … `200`、どちらかが無ければ `404`」・:616「`422` | `video_not_accepted` | … 動画の原本は受けない」・:632「`logical_source` | 画像のソース（`c01-photo` / `c01-screenshot` / `c01-image`）。動画は原本を置かないので欠けも無い」。CH30 delta :73・:79「空きが下限を割ると、原本の本文を書かずに送り直せる失敗を返す」「受け取り済みかの問い合わせで断る」（design D5「`HEAD` … 503 `{"error":"storage_low"}`」）・design D1「`Failure::VideoNotAccepted` は消す」・D4「サーバは `c01-video` の欠けを受ける」。CH30 の Impact（proposal.md の「文書」）は `docs/storage.md`・`docs/requirements.md`・`docs/handoff/ST10.md`・`ST31.md`・`CH30.md` で、`grep -rn collector-contract openspec/changes/ch30-store-video-originals/` は 0 件。API の説明 `docs/openapi.json:5575` の「動画は原本を置かないので欠けも無い」は `crates/server/src/media_missing.rs:35` の doc コメントから作られ、tasks は openapi を作り直すが、この文言を直すとは書いていない（作り直しても同じ文が出る）
- 直すところ: その文書（CH30 の tasks に、`docs/collector-contract.md` の原本の節を動画込み・`storage_low`（`HEAD` と `PUT` の 503）・`video_not_accepted` の扱い（前のサーバだけが返す。D13）に書き直す 1 項と、`media_missing.rs:35` の doc コメントを直す 1 行を足す）
- 機械: 安く捕まえられる（CH30 の tasks の検証に `! grep -n "動画の原本は送らない\|動画は原本を置かない" docs/collector-contract.md crates/server/src/media_missing.rs docs/openapi.json` を置く）
- 行き先: docs（CH30 の tasks に `docs/collector-contract.md` の原本の節と `media_missing.rs` の doc コメントを書き直す項目を足した）

## C4. CH30 の delta は「FR-4 を置き換える」と書くが、要件の FR-4 には置き換えの 1 行が無い
- 重大度: 中
- 文書: docs/requirements.md:157
- 要件: FR-4
- 根拠: CH30 delta `specs/device-collection/spec.md:12`「導出元: CH30（**FR-4**・FR-5・FR-6・NFR-6 を置き換える）」。requirements.md:157-161 の FR-4 は「その写真の原本を D-02 へ転送する」と ★ 2026-10-17「**新しく撮ったものはどの通信でも送り**、初回の過去ぶんは Wi-Fi のときだけ送る」のままで、→ の行が無い（`git diff 8fa5fec5d ca94d83d -- docs/requirements.md` は FR-5・FR-6・NFR-6・§範囲外の 4 か所だけ）。新しく撮った動画を Wi-Fi のときだけ送る（delta :6）のは FR-4 ★ の「どの通信でも」の外。`req_impact.py` は FR-4 を改訂と数えず、FR-4 を名指す箇所（正典 :1746 の導出元を含む。C2）がこの監査の一覧に入らない
- 直すところ: requirements（FR-4 に「→ CH30（2026-12-06）で … 置き換え（動画の原本の通信の条件と送る順）」の 1 行を足す）か、CH30 の delta :12 の導出元から FR-4 を外して「FR-4 の外（動画）」と書く。どちらにするかは改訂した側が決める
- 機械: 安く捕まえられる（delta の導出元の「… を置き換える」に挙げた ID と、requirements.md の「→ CH<NN>」の行を持つ ID を突き合わせる検査）
- 行き先: docs（CH30 の delta の導出元から FR-4 を外した。FR-4 は画像の原本の送りのまま）

## C5. FR-3 の ★（FR-72 の突き合わせは画像の全部）と FR-72 の本文が、ST10 への申し送り「動画も突き合わせの対象にする」とぶつかる
- 重大度: 中
- 文書: docs/requirements.md:156
- 要件: FR-3, FR-72, FR-6
- 根拠: requirements.md:156（FR-3 ★ 2026-10-17 補足 C10）「FR-72 の突き合わせは、**原本を送る画像の全部（カメラの写真・スクリーンショット・カメラ以外の画像）**に当てる」・:972（FR-72）「D-01 が持つ**写真の**内容ハッシュと D-02 のファイルを突き合わせ」。CH30 が書き直した `docs/handoff/ST10.md:9-10`「動画（`c01-video`）も原本と記録の突き合わせの対象にする（「原本を持たないソース」に入れない）」。どちらにも → の行は無い。ST10 は change が無く、上流は要件の FR-72 と FR-3 の ★ から作る。申し送りと要件のどちらを採るかが ST10 の上流に残る
- 直すところ: requirements（FR-3 の ★ C10 の 1 行に「→ CH30 で動画も原本を送る。突き合わせの範囲は動画を含む」を足す。FR-72 の「写真」は C10 の読み方に従うので本文は変えない）
- 機械: できない（ST10.md の申し送りの中身と要件の ★ の範囲の食い違いは ID で引けない）
- 行き先: handoff ST10（`docs/handoff/ST10.md` に C5 として、範囲を動画に広げるかは ST10 の上流で決めると書いた）

## C6. ST10 の申し送りの分け方に、端末から消えた後の「記録だけ送った動画」が入る箱が無い
- 重大度: 中
- 文書: docs/handoff/ST10.md:9
- 要件: FR-72, FR-6
- 根拠: ST10.md:9-11 は動画を「原本を持たないソース」から外し、分け方を (1) 報告済みの欠け・(2) 送信待ち（Wi-Fi 待ち）・`too_large`・空きの不足の間の「まだ届いていない」とする。CH30 design.md:58（D3）「端末から消えた動画は一覧に無いので足さない（記録だけが残る。**原本の欠けにはしない** —— 送り待ちに積んだことが無いので、欠けの報告の対象を広げない）」・delta :32「記録だけ送った動画が端末から消えていれば、送り待ちに足さない」。CH30 の前に記録だけ送り、CH30 の版が入る前に端末から消えた動画（実測の 17 本の一部になりうる）は、内容ハッシュを持つ記録があり、D-02 にファイルが無く、欠けの行も送り待ちも無い。ST10 の申し送りのどの箱にも入らず、毎週「不一致」として出続ける
- 直すところ: 凍結した Story への申し送り（`docs/handoff/ST10.md` に「CH30 の版より前に記録だけ送り、その後に端末から消えた動画は、欠けも送り待ちも無い。CH30 の版が入った日より前に受け取った `c01-video` の記録で原本の無いものは、不一致に数えず別に数える」を足す）。CH30 の側で、消えた動画を欠け `vanished` として 1 度だけ報告する案もある（D3 の反転）
- 機械: 安く捕まえられる（ST10 の試験の材料に、原本も欠けも送り待ちも無い `c01-video` の記録を 1 件置く）
- 行き先: handoff ST10（`docs/handoff/ST10.md` に C6 として、CH30 より前に記録だけ送って消えた動画を別に数えると書いた）

## C7. ST35（画面の取得）は「D-02 の容量」を壊してはいけないものに挙げるが、CH30 が作る空きの下限と見張りを知らされていない
- 重大度: 中
- 文書: docs/stories/stories.json（ST35 の breaks）
- 要件: FR-74, NFR-6
- 根拠: ST35 の breaks「ST09 のメディア格納と D-02 の容量」「ST30 のバックアップ（容量が桁で増える）」（`docs/stories/ST35.md:48`）。CH30 は原本の置き場のドライブに 10 GiB の下限を置くが、断るのは原本の受け口（`PUT` / `HEAD /media/originals`）だけ（delta :60 の Requirement「原本の置き場の空きが下限を割る間は、原本の受け取りだけを断る」・design D5「下限は DB とサーバが空き不足で止まらないためだけに置く」）。ST35 が別の経路で同じ置き場（または同じドライブ）に画面の画像を書けば、下限を割って DB の空きを食う。空きの見込み（design D8）の見積もりは `core.media_original` の受け取りの量だけを数える。`docs/handoff/ST35.md` は無く、CH30 の文書は ST35 を名指さない（`grep -n ST35 openspec/changes/ch30-store-video-originals/*.md` は 0 件）。ST35 は change が無い
- 直すところ: 凍結した Story への申し送り（`docs/handoff/ST35.md` を作り、「画面の画像を D-02 のドライブに書くなら、CH30 の空きの下限（10 GiB。`storage_low`）を同じく守り、空きの見込みの見積もりに画面の画像の量を足す」を置く）
- 機械: できない（まだ無い書き手の経路は ID で引けない）
- 行き先: handoff ST35（`docs/handoff/ST35.md` を作り、この監査を名指しした）

## C8. 【走っている change】ST31（上流で作成中）の拠点外の一時の写しと容量の見込みが、動画を数えず、CH30 の空きの線にも数えられていない
- 重大度: 低
- 文書: openspec/changes/st31-offsite-encrypted-copy/design.md（`origin/docs/st31-upstream`）:192
- 要件: NFR-9, FR-68, FR-70
- 根拠: st31 design :192「状態の置き場（C:）に**組の全部を解く空き**が要るので、C: が狭いと拠点外へ送れない回が続く（拠点外が退く）」（拠点内の暗号化を入れたとき。既定は切る）・:243「初回の量（P5 は推測で**約 40 GB**）」。CH30 の後は組に動画の原本も入り（CH30 design D8「毎週の完全は原本をもう 1 つ持つ」）、C: の空き 49 GiB（CH30 design の Context）では解く空きが先に尽きる。CH30 の線（design D8）は原本の受け取りとバックアップの組の見込みだけで、ST31 の一時の写しと restic の手元の目録を数えない。量と費用は `docs/handoff/ST31.md:37-43`（CH30 の C11）が送ったが、一時の写しの空きと CH30 の見張りの重なりは送っていない。また ST31.md:7（C8 の節）の「動画は原本を送らない」は、ST10.md:9 のような書き換えの印が無い
- 直すところ: 凍結した Story への申し送り（`docs/handoff/ST31.md` に「拠点外へ解く一時の写しは動画で大きくなる。CH30 の空きの見張りが一時の写しを数えるか、ST31 が CH30 の段（`backup_stopped`）を見て退くかを ST31 の上流で決める」を足し、:7 に CH30 の書き換えの印を付ける）。走っている change なので差し戻さない
- 機械: できない
- 行き先: handoff ST31（`docs/handoff/ST31.md` の CH30 の節に、この監査の C8 として足した）

## C9. 置き換えの 1 行が名指さない文に、「動画は原本を送らない」が残る
- 重大度: 低
- 文書: docs/requirements.md:1394
- 要件: NFR-6, NFR-9, FR-5
- 根拠: requirements.md:1391 の → は「次の一文と、動画の年 50 GB の見積もり」だけを置き換えるが、同じ NFR-6 の ★ 2026-10-17 :1394「（Q1。内訳は不明。**動画は原本を送らないので、一度に D-02 に載るのはそのうちの画像のぶん**）」は残る。NFR-9 の ★ :1407「写真と動画を合わせて約 29 GB **のうちの画像のぶん**が D-02 と拠点外へ一度に載り」・:1406「年 12 GB 前後で月 30 円程度の想定」は → の行が無い。FR-5 の → :164 は「次の ★ の『動画はメタだけを送り』」を名指すが、同じ ★ の :166「動画の中身は端末から消えたら何も残らない」は名指さない（同じ主張の帰結なので読めば分かる）
- 直すところ: requirements（NFR-6 の → の括弧を「次の一文・★ 2026-10-17 の『動画は原本を送らないので…』・動画の年 50 GB」に広げ、NFR-9 の ★ に「→ CH30 で動画も載る（`docs/handoff/ST31.md` の CH30 の節）」を 1 行足す）
- 機械: 安く捕まえられる（→ の行を持つ要件の本文に「動画は原本を送らない」「画像のぶん」が残っていないかの grep）
- 行き先: requirements（NFR-6 の → の括弧を ★ 2026-10-17 の「画像のぶん」の文まで広げ、NFR-9 に → CH30 の 1 行を足した。★ は足さない）

## C10. UI の方向の画面の表で、稼働状況（S-1）が CH30 の「原本の置き場」の欄とバックアップのドライブの行を受けていない
- 重大度: 低
- 文書: docs/ui-direction.md:17
- 要件: NFR-6
- 根拠: ui-direction.md:17「S-1 稼働状況 | どのソースがいつ動いていたか・各ソースの取り方と取得の間隔 | ST02, ST04, ST10, ST12, ST13, ST14, ST15」・:26-27「面を持たない Story（15 本）: … ST30, ST31 …」。CH30 delta `specs/data-durability/spec.md:165`「稼働状況の画面に、原本の置き場の量と空きと見込みを出す」（バックアップのドライブの行・`backup_stopped` の段を含む）。前例では画面の主目的の変更をこの表に ★ で足していた（:17 の ST13・:18 の ST23）
- 直すところ: その文書（S-1 の行に「★ 2026-12-06。CH30。原本の置き場の空き・残り日数・増え方」を足す）
- 機械: できない
- 行き先: docs（`docs/ui-direction.md` の S-1 の行に CH30 と、この監査の C10 を足した）

## C11. 【走っている change】原本の中の位置を「EXIF」とだけ書くが、D-02 に載る動画の位置は入れ物のメタにある
- 重大度: 低
- 文書: openspec/specs/data-sensitivity/spec.md:1062
- 要件: FR-6, FR-88, PERM-6
- 根拠: 正典 data-sensitivity :1062「写真・動画の原本のファイル（D-02）の中の **EXIF の位置**は…原本を渡すときに位置を落とすかは読み出しの口（ST45）が決める」・`docs/handoff/ST45.md:46`「**写真の原本**を渡す口を作るなら、…**EXIF の位置を落とした**ファイルを渡すか、原本を渡さない」・`st45-satellite-read-gate/design.md:83`「原本の中の EXIF の位置をどう落とすかもそのとき決める」。CH30 の後、D-02 には動画の原本が入り、その撮影位置は入れ物のメタ（記録の原文では `container.LOCATION`。`docs/handoff/ST38.md:51`「動画の入れ物の位置」）にあって EXIF ではない。原本を渡す口を作るときに EXIF だけを落とすと動画の位置が渡る。いまは原本を渡す口が無く（st45 の satellite-platform delta :118）、st45 もこの Story では作らない
- 直すところ: その文書（正典 :1062 と ST45.md:46 の「EXIF の位置」を「EXIF と動画の入れ物の位置」にする。st45 は走っているので印だけ）
- 機械: できない
- 行き先: handoff ST45（`docs/handoff/ST45.md` の原本の EXIF の行に、動画の入れ物の位置も落とすことを、この監査の C11 として足した。正典 data-sensitivity の文は原本を渡す口を作る Story が直す）

## C12. 要件の平易な一行（`tools/requirements_brief.py`）が FR-5・FR-6・NFR-6 を置き換え前の意味で出す
- 重大度: 低
- 文書: tools/requirements_brief.py:38
- 要件: FR-5, FR-6, NFR-6
- 根拠: requirements_brief.py:37「"FR-5": "動画も同じように記録する（情報だけ）"」・:38「"FR-6": "動画の原本は送らない（容量のため）"」・:131「"NFR-6": "写真の原本は年 6 GB 前後（動画は含めない）"」。docs/briefs/requirements.html（本人が読む「わかりやすい版」）に「AI の要約」としてこの文が出る。原文は → の行を含んで出るが、要約は逆を言う
- 直すところ: その文書（3 つの要約に「→ CH30 で置き換え。動画の原本も送る」を入れる）
- 機械: 安く捕まえられる（→ の行を持つ要件の PLAIN に「置き換え」か CH 番号が無ければ warn）

## 2. 文書とコード

確かめた文書の事実はどれもコードと合っていた（下の「触らなくてよいと判断したもの」）。食い違いの指摘は無い。

## 未確認

- C6 の「CH30 の版より前に記録だけ送り、端末から消えた動画」が本人の端末に何本あるか（実測の 17 本のうち端末に残っている本数）は数えていない
- C7 の ST35 が画面の画像を D-02 に書くかは、ST35 の breaks の文から読んだだけ（FR-74 の本文は置き場を言わない。:1250）
- C8 の st31 の一時の写しが動画込みでいくつになるか（P5 の 40 GB に動画 年 10〜30 GB を足した値）は確かめていない。st31 は `origin/docs/st31-upstream` の `282ec7a6` で読んだ
- 本番の実機で、携帯が `HEAD` の 503 を受けて行を残すこと（下の `headStep` の読み）は、コードで読んだだけで走らせていない
- `docs/production-prep.md` は「原本・D-02・容量・GB」で引き、動画の原本を前提にした行は見つからなかった。ほかの表現での前提は読んでいない

## 触らなくてよいと判断したもの

確かめて食い違わなかったもの（CH30 の design が「いまの形」として書く事実）:

- 締め出しの場所: 携帯 `OriginalLedger.kt:380-384` の `imageSha` が `c01-video` を外す・`MediaScanner.kt:460` の `queueOriginal` が `MediaKind.IMAGE` だけ。サーバ `media.rs:46`（`IMAGE_SOURCES`）・:328 / :552（`VideoNotAccepted` → 422）・:613 / :664（`IMAGE_SOURCES` を bind）・`media_missing.rs:106`（`IMAGE_SOURCES` に無いと断る）・`media_summary.rs:15,118,141,173`
- `HEAD` は 200 / 404 だけ（`media.rs:807-808`）。携帯の `headStep` は 200・404・426 以外を `Step.Retry(…, stop = true)` で行を残す（`OriginalUploader.kt:275-287`）。`PUT` の 503 も `else -> Step.Retry("server_$status", stop = true)`（:352-353）、422 は `name_refused` 以外を `hash_mismatch` として試し直す（:347-349。D13 の前提）
- 1 GiB を超える行は読まずに欠け `too_large`（`OriginalUploader.kt:293`）。`ST10.md:10` の「1 GiB を超える動画は原本の欠け `too_large`」は CH30 の後にこの道に乗る
- バックアップの余白 `(drive_bytes / MARGIN_DRIVE_DIVISOR).max(MIN_MARGIN_BYTES)`（`backup/plan.rs:32-34,659`）は正典 data-durability :1452「10 % と 20 GB の大きい方」と同じ。空きは `sysinfo` の `Disks`（`backup/run.rs:30,99`）で測る（D5 の「同じ測り方」の前提）
- `core.media_original` と `core.media_missing` は論理ソースを絞らない（`migrations/202610181200_media_capture.sql:53-73`）。`core.media_original_withheld`（`202612030900_withhold_mark.sql:152-157`）も内容ハッシュで結ぶだけで、動画の原本にもそのまま効く（移行を足さない D の前提）
- 外す 3 つの Scenario の印（`media_tests.rs:361`・`st30_tests.rs:2197`・`OriginalUploaderTest.kt:39`・`MediaCaptureInstrumentedTest.kt:248`・`tools/smoke.d/202610200900_st09-media-capture.sh:41`）は、どれも CH30 の tasks（tasks.md:18・:54・:118）が書き換えるか外すと名指している
- 正典の旧い Requirement の名前（「画像の原本は写しを作らず…」「S-01 は原本を受け口で受け…」「取った後に余白が残らないときは取らない」）を名指す箇所は、正典の見出し自身のほかに無い（archive・reviews・audit を除く）

改訂の後も成り立つもの:

- 正典 device-collection :1307 / :1358 / :1405 / :1536 / :1601（FR-5 を導出元に持つ取り込み・ソースの分け方・記録の欄・消えた事実・権限の待ち）: 記録の側の振る舞いで、原本を送るかに依らない。:1536 の「D-02 の原本を消さない」は動画の原本にも当たる
- 正典 device-collection :1920（原本の欠け）・:1865（置き場の並び）・:2019（滞在を消しても原本は消えない）・:2063（ログ）: 対象を画像に限らない書き方で、動画の原本にそのまま当たる
- 正典 data-durability :381・:598（書き出しに写真・動画の原本を入れない）: 原本が増えても成り立つ
- `docs/ui-direction.md:87`（1 日の記録の件数の写真 約 5.5。NFR-6 の年 2,000 枚）と `docs/reviews/ui-direction_review.md:1772`: 記録の件数で、置き換えたのは NFR-6 の動画の一文だけ。年 2,000 枚の前提は残る
- `docs/handoff/ST45.md:25,30`（動画は撮影位置を持つ。FR-5）: FR-5 の本文（位置を含む記録）は置き換えの外
- `docs/stories/INDEX.md:33`・`stories.json:219-222` の ST09 の satisfies: 一覧で、判定の文は C1 が受ける
- `web/src/messages.ts:57`・`web/e2e/settings-export.spec.ts:177`（書き出しに「写真・動画の原本」が入らない）: 書き出しの話で変わらない

走っている change が受けるもの（印だけ）:

- `st45-satellite-read-gate`: 原本のファイルを渡す口を作らない（defaults.md C10・satellite-platform delta :118「写真と動画の原本のファイル…を返さない」）。CH30 の `GET /media/storage` は `authorize` が衛星を断り、delta data-durability :160 の Scenario「衛星の資格情報では空きを読めない」がある。位置の語は C11
- `st31-offsite-encrypted-copy`: data-durability の Scenario は「余白の分」と書き、余白の値（10 % → 20 GiB）に依らない（`specs/data-durability/spec.md:409`）。量と費用は C11 の申し送りが届いている。一時の写しは C8
- `ch21-trial-use-before-verify`・`ch29-create-default-dirs`: 重なる Requirement もファイルも無い（ch29 は CH30 の `requires`）

経緯・申し送りで、本文ではないもの:

- requirements.md :164・:167・:1391・:1723 の → の行が「以後は spec を正とする」と指す `openspec/specs/` は、CH30 を archive するまで置き換え前の振る舞い（:1703「動画を撮るとメタだけが入り原本は送られない」・:1818「動画の原本は受け取られない」）を持つ。CH30 の archive で揃う間の食い違いで、直すものは無い
- `docs/briefs/CH30.html`・`CH30-deep.html`（「面 なし」を含む）: 機械が作る資料で、元は `docs/changes/CH30.md` と INDEX
- `openspec/changes/archive/2026-10-24-st09-media-capture/` の deep-questions.json（Q6 の「メタだけ」）: 決めた時点の記録
- 行き先: docs（`tools/requirements_brief.py` の FR-5・FR-6・NFR-6 の要約に → CH30 を入れた）
