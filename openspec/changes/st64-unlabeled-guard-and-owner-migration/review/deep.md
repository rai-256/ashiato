# ST64 deep-review（第 1 回の問い: Q1〜Q5・premises の P1〜P14・defaults の C1〜C6 と P1・P2）

2026-12-04。問いの一覧を見る前に、手順 1〜8 を Story・要件（FR-134〜FR-137・扉 34）・申し送り・ST62 の design（D3・D6・D7・D12・D18・D19）・既存コード（`crates/installer`・`crates/collector-windows`・`collector-android`）と、本人の機器の版（`de49710d1`・`dfdec6d15`）の木から組み直し、そのあとで突き合わせた。

| 手順 | 見つけたもの | R |
|---|---|---|
| 1 要件どうしの衝突 | FR-136 の「記しを足す」と FR-135 の「組み直さずに」（APK の署名だけを許す本文）・ST62 D18 / FR-137「失わずに」と Q4 の推奨 / FR-136 の守りと、FR-137 の移行を同じ Story の確認バッチで確かめること | R1・R2・R8 |
| 2 扉の幅 | FR-136「入っている」がプログラムだけか、残った状態（設定・D-01）を含むか / 「正式版の系統」が系統（`-dev.` の有無）か札の有無か / 扉 34「送り切ってから入れ直す」と Q4 の推奨 / 扉 34 の鍵を PC の署名に広げる（Q2） | R4・R5・R8・R14 |
| 3 新たに立つ一方通行 | 移行の最初の版に札を付けること＝公開（ST62 D6・D1）/ 携帯の入れ直しで消える未送信（`discarded`）と取れない間（`uncaptured`）/ 記しの形を配布物に焼くこと / C2 の「急ぎは札を付ける」が公開になること | R1・R2・R8・R12 |
| 4 日常 | 入れ直した携帯の権限と設定のやり直し（1 回）/ Q3 の推奨が誤判定で PC の記録を止めること / 原本の送り直し（Q5） | R10・R13 |
| 5 既存コードと要件 | インストーラは札も消した後の入れ直しも見ない（`update_plan.rs:13-26`・`main.rs:2368-2370`）/ `de49710d1` に ST58 の入れ替えと更新係が入っている（P5 の誤り）/ `--config-from-env` は正式版の置き場も指せる / 携帯の未送信には読み直せない破棄の報告もある | R3・R4・R5・R8 |
| 6 過去の取りこぼし | 「ST52 の完了の判定が、まだ起きていない本物の操作に乗る」（R1）/「他 Story の決定の波及」「中身が同じの比べ方」（R2）/「配った印の数え方が、木の見え方で変わる」（R11）/「更新・再起動の後に収集が再開しない」（R9）/「既存コードの振る舞いを確かめずに置いた」（R3）/「インストーラが止まった後に、記録を残したまま戻る道」（R6） | R1・R2・R3・R6・R9・R11 |
| 7 族の網羅 | Q3（PC の収集アプリがいつ見るか）の兄弟: サーバ側・入っている側の守り、守りを持たない古い組み立て / C6（サーバの更新の予行）の兄弟: PC の収集アプリの入れ替えの予行 / Q4（携帯の未送信）の兄弟: PC の収集アプリの未送信 | R6・R9 |
| 8 前提の確かさ | P5 が誤り（確かさ 3）/ P9（確かさ 3・推測）に Q4 の `loss` が乗り、points が言い切っている。手元に 2026-07-27 からの debug の鍵がある / P6（確かさ 2）に FR-137 の C-02 の未送信が乗る | R3・R7・R9 |

---

## R1. 抜け: 本人の PC と携帯を、いつ・どの組み立てで移すか。ST64 の確認バッチの組み立ては札が無く、同じ組み立ての守りが PC への入れを止め、携帯は 2 回入れ直しになる
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/deep-questions.json（問いが無い）・defaults.md（P2）
- 根拠: defaults.md P2「本人の PC と携帯を移す手順は…確認バッチの『人間の確認待ち』に置く（物理: realdata）」。確認バッチの組み立ては PR の組み立てで、札を一度も付けていない（FR-136 の本文が名指しする組み立て）。ST64 が入れる守り（C5・C2 は抜け道なし）は、`0.1.0`（正式版の系統。`update_plan.rs:19` の `channel` で `-dev.` が無い）の上にそれを入れるのを止める。携帯の新しい形の正式な鍵の APK は札を付けるときにしか作られない（ST62 design D7）。最初の本物の札は ST63・ST64 の後（ST62 design D12（仮））。確認バッチで携帯を移すなら debug の鍵の新しい形の APK になり、0.1.x の鍵とも正式な鍵とも違う（premises P9）ので、確認で 1 回、札の後に 1 回、計 2 回消して入れ直す（FR-137 ★「手で 1 回入れ直す程度は受け入れる」を超える）。Story の完了の判定の 2 つ目・3 つ目（本人の PC を移した後も記録が残る・携帯を入れ直す前に 0 件を確かめる）は、ST64 が merge され ST63 も入り札を付けるまで起きない操作に乗る。`upstream_misses.py report` の族「ST52 の完了の判定が、まだ起きていない本物の操作に乗る」
- kind: conflict
- loss: uncaptured
- 提案: A の問いを足す。「本人の機器を移すのは、最初の本物の札を付けた後（ST63・ST64 の merge の後）にし、ST64 の完了は CI の予行（C6）で判定して、本人の機器の移行は後の手順（申し送り）にする」か「確認バッチで移す（携帯は 2 回入れ直す・PC には守りの例外が要る＝C2 と衝突）」か。どちらを採っても P2 と完了の判定の書き方を直す
- 処置: fixed: Q6（本人の機器を移す時期。A・uncaptured）を足した。推奨は「最初の本物のラベルの後に移し、この Story の完了は CI の予行で判定する」。defaults P2 を書き直した

## R2. Q1 の推奨（札を付けるときに署名を足す）は、PC の配布物のバイトを変える。ST62 D18 と FR-135 の本文に当たるのに、配布物を変えない「別の署名ファイル」の案が選択肢に無い
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/deep-questions.json（Q1 の options・Q2 の context）
- 根拠: ST62 design D18「サーバの 2 つと PC の収集アプリ: 公開リリースの配布物の SHA-256 が、下書きの同じ名前の配布物の SHA-256 と同じ」（D18 は（仮）でない完了の判定。ST62 の下流は走っている）。FR-135（docs/requirements.md:1204）は「携帯の APK の正式な鍵の署名は…足してもよい（中身の組み直しではない）」と APK だけを許す。FR-136 ★ 2026-11-21 補足（docs/requirements.md:1214）が「配布物へ記しを足す案は…FR-135 の『組み直さずに』…に当たる」と既に書いている。Q2 の context は署名の形を「zip の中に署名のファイルを置くか、実行ファイルそのものに署名するか」の 2 つに限り、どちらも zip のバイトを変える。一方、公開リリースに別の配布物（`<配布物>.sig` のような、配布物の SHA-256・番号・commit に対する署名）を置けば、配布物のバイトは変わらず D18 も FR-135 の本文もそのまま、網の無い PC でも zip と一緒に落とせば確かめられる。さらに別のファイルなら、固定（immutable releases）を入れない間は公開済みのリリースへ後から足せる（ST62 D6・D13）ので、Q1 の B・C の「後から署名の形に変えても、出した番号は見分けられない」（`irreversible`・`why`）も成り立たなくなる。署名を足す処は ST62 の `label.sh apply`（D4・D7）で、ST62 は ST64 より先に入る（`requires: [ST62]`）
- kind: conflict
- 提案: Q1 に「公開リリースに別の署名ファイルを置く（配布物は変えない）」の案を足し、得と代償（2 つ落とす手間・1 本のリリースの配布物が増え ST62 P17 の 64 KiB に近づく・Q3 の「起動のたびに見る」には exe の横に置き続ける必要）を書く。A の cost には「ST62 の D18（完了の判定）と FR-135 の本文を変える。ST62 の `label.sh` に PC の署名を足す（ST62 の後に ST64 が直すか、ST62 に戻すか）」を明記する。B・C の `irreversible` と Q1 の `why` は、別ファイルの形なら後から足せることを踏まえて書き直す（足せるなら `loss: exported` は外れうる）
- 処置: fixed: Q1 に「別の署名ファイルを置く」を足して推奨にし、配布物の中に入れる案の cost に ST62 D18 と FR-135 の本文の書き直しを書いた。別ファイルなら公開の後にも足せるので、Q1 を B（open）に直し why を書き直した

## R3. 前提が誤り: P5「ST58 は `de49710d1` に入っていない」。本人の PC の 0.1.0 には、ST58 の PC の収集アプリの入れ替えとサーバの更新係が入っている
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/premises.md（P5・P6）・defaults.md（C6）
- 根拠: `git merge-base --is-ancestor 8509b659c de49710d1` → 真（`8509b659c verify: #306 feat/st58-update-apply-rollback を確認バッチ 20261118-0905 に入れる`）。`git show de49710d1:crates/collector-windows/src/update_apply.rs` の 1 行目「PC 収集アプリの版別入れ替え。旧プロセスを止めてから新プロセスを確認し、失敗時は戻す」と `versions_dir`（:27-35）・`take_handoff`（:82）。`git show de49710d1:crates/updater/src/lib.rs` は「更新係の一回の確認と、結果の永続化」。`git log de49710d1 -- crates/installer/src/update_plan.rs` に `fix(st58)` が 3 本。P5 が見たのは archive の commit（`98d9a19c8`、20:36。`de49710d1` の後）で、実装の merge ではない。`de49710d1..HEAD` の `crates/installer` の差分は `commands.rs` の注釈 4 行だけ
- kind: premise
- 提案: P5 を「ST55・ST57・ST58 は入っている（実装は確認バッチ 20261118-0905 で入った）」に直し、C6 の理由（「ST58 が入っていないので」）を書き直す。P6 には、0.1.0 の PC の収集アプリが `versions\<版>` と受け渡しのファイル（`update-handoff.json` など）を持つ形で動いていることと、手で入れ替えるときにこの置き場と自動起動の台本がどう扱われるかを足す（R9）。0.1.0 の更新係が公開リリースを読む道は ST62 D6（`-build` の名前を正式版に数えない）に乗るので、P13 と並べて前提に挙げる
- 処置: fixed: premises P5 を「ST55・ST57・ST58 は入っている」に直し、P15（0.1.0 の PC の収集アプリの入れ替えの置き場と自動起動）を足した。defaults C6 の理由を書き直した

## R4. C2（抜け道を持たない）が、C6 の予行・CI の更新の試験・Q3 の context の除外と食い違う
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/defaults.md（C2・C5・C6）・deep-questions.json（Q3 の context）
- 根拠: C6 は「CI の Windows で `de49710d1` の組み立てを入れてから新しい形の版で更新し」とするが、CI の新しい形の版は札が無く、`0.1.0` は正式版の系統なので C5 の条件に当たり、C2 では止めを外せない。CI はいまも札の無い同じ系統どうしの更新を試験している（`.github/workflows/ci.yml:681` の `--test-build` で 0.4.0→0.5.0 などを組み、`:689` で入れる）。Q3 の context は「試験の印（`--config-from-env`）を付けた起動は対象にしない」とするが、この印は誰でも付けられ、置き場も環境変数から読む（`crates/collector-windows/src/config.rs:126-130`・`:49-51`）ので、正式版の置き場を指したまま札の無い PC の収集アプリを起こせる —— C2 が塞ぐと言う抜け道そのもの。扉の幅: FR-136 の「正式版の系統の S-01 か C-02 が入っている」を、系統（`-dev.` の有無。いまの `version_action`）で読むか、札の付いた組み立てが入っていることで読むかで、試験の機械と本人の PC の両方の扱いが変わる
- kind: conflict
- 提案: C2 に「試験の組み立てをどう通すか」を書く（例: `--test-build` の組み立てにだけ試験用の公開鍵を組み込み、試験用の鍵で署名した物だけを通す。止めを外す引数は持たない）。Q3 の context の `--config-from-env` の除外は外すか、正式版の置き場を指したときは除外しないと書く。「正式版の系統が入っている」の読みを C5 に書く（失わない側に倒すなら系統で読む）
- 処置: fixed: defaults C2 に試験の通し方（試験用の公開鍵を試験の組み立てにだけ組み込む）と、正式版の置き場を指す --config-from-env も止めることを書いた。Q3 の context を直した。系統の読み方を C5 に書いた

## R5. 「入っている」の幅: プログラムを消して状態だけ残った PC は、いまのインストーラが「いつものインストール」に進む。C5 の「何も入っていない PC は止めない」と C6 の代わりの手順が、守りを素通りする道になる
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/defaults.md（C5・C6）
- 根拠: `crates/installer/src/main.rs:2368-2370` —「消した後の入れ直し（状態は残り、プログラムは無い）は比べる版が無い。更新ではなく、前の記録の上で続けるいつものインストールに進む」。版を比べる（＝守りを置ける）のは `present(&commands::server_executable(layout))` のときだけ。C6 は更新が通らなければ「『アプリと機能』で消してから入れ直す（記録の置き場は残る）」を手順にするとし、C5 は「何も入っていない PC…は止めない」。この 2 つを合わせると、正式版の D-01 と設定が残った PC に、札の無い組み立てを入れて D-01 に当てられる（2026-11-19 と同じ形）
- kind: conflict
- 提案: C5 に「プログラムが無くても、正式版の系統の設定（`server.json`・`owner.json`）か D-01 が残っていれば『入っている』と数える」を足す（止める側で失わない。C のままでよい）。止めるのは何も書かない前（サービスを止める・プログラムを動かす前）であることも C5 に書く
- 処置: fixed: defaults C5 に「設定・D-01・PC の収集アプリの置き場が残っていれば入っていると数える」と「何も書かない前に止める」を書いた

## R6. 族の抜け: 守りを入れる側（これから入れるインストーラ）にだけ置くと、守りを持たない組み立ては止まらない。Q3 は PC の収集アプリだけを問い、サーバ側の兄弟が無い
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/deep-questions.json（Q1・Q3）・defaults.md
- 根拠: サーバの zip は `ashiato-setup.exe` を中に持ち（`tools/release/build.sh:104-115`）、入れる判定は入れる側のインストーラの `version_action` が持つ（`update_plan.rs:13-26`）。ST64 より前の組み立て —— 本人の 0.1.x、`0.0.x` の PR の成果物、ST61 の番号付けが ST64 の merge までに作る番号の下書き —— のインストーラは守りを持たないので、それを走らせれば今のまま更新に進む。番号の下書きは手で落とせ（申し送りの ST61 R9）、ST62 D19 は `ashiato-built-at:` の行の無い下書き（ST62 の change より前の物）を消さない（openspec/changes/st62-promote-labels/design.md:179）。Q3 は PC の収集アプリについて「起動のたびに見るか、入れる操作のときだけか」を問うが、サーバについて入っている側（動いているサーバ・更新係・D-01）が札の無い入れ替えに気づくかは問いにも C にも無い。Story の「壊してはいけないもの」には古い S-01 が新しい D-01 を書き換えない守り（FR-117・FR-129）があり、入っている側に印を置く道の候補になる
- kind: technical
- 提案: defaults か design の D に「守りを持たない古い組み立てをどう扱うか」を足す（例: ST64 が D-01 に移行を 1 つ足し、古いサーバは知らない移行のある D-01 に触れない守りで起きない → 更新の戻しで元に戻る、を CI で確かめる。あるいは FR-136 が受けるのは ST64 より後の組み立てだけと書き、要件の本文との差を示す）。Q3 の兄弟として、サーバの起動時に自分の記しを見るかを Q3 と並べるか、C に置く
- 処置: fixed: defaults C7 を足した（守りを持たない古い組み立ては FR-117・FR-129 と ST58 の戻しで受け、FR-136 が止めると言えるのはこの Story の守りを持つ組み立てだけと design・GO 資料に書く）。Q3 の兄弟（サーバ）は、サーバのインストーラが入れるたびに必ず見るので問いにしない

## R7. 前提の確かさ: Q4 の `loss` は P9（確かさ 3・推測「使い捨ての鍵は残っていない」）に乗るが、手元に 2026-07-27 から残っている debug の鍵があり、本人の携帯の APK がどこで組まれたかは確かめていない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/premises.md（P9）・deep-questions.json（Q4 の points[0]・context）
- 根拠: `~/.android/debug.keystore`（作成 2026-07-27、`keytool -list -v` の SHA256 `54:B0:2D:70:BC:1E:E4:1C:22:DF:5C:9B:CC:AF:D3:BC:2D:E7:7A:99:E2:B1:4C:16:FF:15:84:2B:EE:B2:13:6C`）。P9 の確かめ方は「その commit の ci.yml が ubuntu の runner で組む」だが、`git show dfdec6d15:.github/workflows/ci.yml` の android の job は `:app:assembleDebug`（debug の型）だけで APK を上げない。本人の携帯の APK は release の型を debug の鍵で署名したもの（FR-137 ★）で、`ASHIATO_APK_UNSIGNED=1` を立てる nightly・release の workflow では作られない（`git show dfdec6d15:.github/workflows/nightly.yml:40`・`release.yml:55`）。作られうるのは CI の `release-package`（`--allow-debug-key`。`dfdec6d15:ci.yml:671-673`）か手元の `tools/release/build.sh apk` で、どちらかは記録が無い。Q4 の points[0] は「使い捨ての鍵で署名してあり」と言い切っている。鍵が手元の物と同じなら、(a) 同じ鍵で versionCode が 10,099 より大きい中間の版（未送信の件数を出す・送り切る）を上書きで入れる道、(b) APK 署名 v3 の鍵の付け替え（debug の鍵 → 正式な鍵の系譜）で消さずに移る道が開き、Q4 の選択肢が変わる（(b) は debug の鍵の証明書が正式な APK の系譜に残る —— `exported`）
- kind: premise
- loss: uncaptured
- 提案: Q4 を出す前に P9 を 5 に上げる: 本人の携帯の `dev.ashiato.collector` の署名の証明書（`adb shell pm dump dev.ashiato.collector` の signatures、または `adb pull` した APK を `apksigner verify --print-certs`）を、上の手元の鍵と、残っていれば `dfdec6d15` の run の `release-package` の APK と照らす。手元の鍵と同じなら Q4 に (a)・(b) を選択肢として足す。違えば P9 の結果を「実物で照らした」に書き直す。points[0] の言い切りは確かめるまで「推測」と書く
- 処置: fixed: CI の run 44295995181 の成果物から 0.1.0 の APK を取り寄せて照らした（de6296097be7…。手元の 54b02d70bc1e… と違う）。premises P9 を 4 に直した。本人の携帯は実物を照らす問い Q4（premise）にし、手元の鍵だった場合の案（同じ鍵の中間の版）を Q5 に足した。鍵の付け替えは案にしない理由を Q5 の context に書いた

## R8. Q4 の推奨は FR-137 の本文（失わずに移す）と扉 34（送り切ってから入れ直す）を緩める。失うものの種類は `discarded` が主で、読み直せないものに破棄の報告が抜けている
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/deep-questions.json（Q4）
- 根拠: FR-137 の本文「C-01・C-02 の手元の未送信の記録を失わずに移す」（docs/requirements.md:1217）、扉 34 の 2026-11-21 訂正「未送信を送り切ってから入れ直す」（docs/requirements.md:1973-1974）。Q4 の context は「書き直す」のを ★ の注と完了の判定だけとするが、推奨の `irreversible`「未送信のまま残っていても分からず、消える」は本文の SHALL に当たる。消えるのは取った後の未送信（`discarded`）で、`uncaptured` は消してから設定し直すまでの間だけ。points[2]「読み直せないのは位置と生存信号」だが、`dfdec6d15` の `DropReport.kt:60` の破棄の報告（FR-9）も未送信に積まれ（`Outboxable`）、読み直せない —— 消えると、捨てたこと自体がサーバに残らない
- kind: irreversible
- loss: discarded
- 提案: Q4 の推奨を選ぶと要件の本文（FR-137 の SHALL と扉 34 の手順）を変えることを context と推奨の cost に書く。`loss` を `discarded` にする（取れない間は `irreversible` の文に残す）。points[2] に破棄の報告を足す
- 処置: fixed: 携帯の問い（今の Q5）の loss を discarded にし、推奨を採ると FR-137 の本文と扉 34 の手順を書き直すことを context に書いた。points に破棄の報告を足した

## R9. 族の抜け: C6 はサーバの更新だけを予行し、PC の収集アプリの 0.1.0 からの入れ替え（未送信を持ったまま）を誰も確かめない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/defaults.md（C6）・premises.md（P6）
- 根拠: FR-137 は C-02 の手元の未送信も守る。P6 は正典の文を読んだだけ（確かさ 2・「0.1.0 の置き場の形で新しい版が読めるかは走らせていない」）。0.1.0 の PC の収集アプリは ST58 の `versions\<版>` と受け渡しのファイルを持つ（R3）。新しい形の版には Q3 の起動時の判定が入りうる。自動起動の台本は exe の場所と値を持ち（`crates/collector-windows/src/autostart.rs:30`・`:85` `rewrite_existing_for_setup`）、手で入れ替えた後に古い exe を指したまま・起きないままになりうる（`upstream_misses.py report` の族「更新・再起動の後に収集が再開しない」）。Story の完了の判定は「PC の収集アプリの未送信も届く」を求める
- kind: technical
- 提案: C6 に、CI の Windows で `de49710d1` の PC の収集アプリを起こして未送信を積み（送り先を止めて）、新しい形の版へ本人と同じ手順で入れ替え、未送信が届き自動起動が新しい exe を指すことを確かめる、を足す。P6 は走らせるまで確かさ 2 のまま、C-02 の移し方の手順（止める・置き換える・起こす）を P2 の手順書に書く
- 処置: fixed: defaults C6 に、0.1.0 の PC の収集アプリに未送信を積んで手順書どおりに入れ替え、未送信が届き自動起動が新しい実行ファイルを指すことを CI で確かめる、を足した

## R10. Q3 の推奨（起動のたびに見る）は Q1 の記しの形を縛り、誤判定のときに PC の記録を取らない側に倒れる。その関係が問いに無い
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/deep-questions.json（Q3・Q1）
- 根拠: PC の収集アプリは zip から取り出した exe 1 つで動く（`tools/release/build.sh:230`）。起動のたびに自分の記しを確かめるには、記しが exe に入っている（exe のバイトが変わる → ST62 D18・R2）か、exe の横に署名ファイルを置き続ける必要がある。zip の単位の署名は起動時には見えない。Q3 の推奨の cost「判定の不具合で止めてしまうと、その間は窓・入力・アドレスバーの記録が取れない」は取れない間（`uncaptured`）で、推奨がその側にある
- kind: conflict
- 提案: Q3 の context に「起動のたびに見るなら、記しは exe と一緒に残る形（exe への署名か横の署名ファイル）に限る」と書き、Q1 の答えとの組み合わせを示す。推奨のままにするなら、誤判定で止めたときに何を取らないかと、止める代わりに知らせて取り続ける案を cost / 選択肢に書く
- 処置: fixed: Q3 の context に「起動のたびに見るなら、記しは実行ファイルの横の署名ファイル（Q1 の推奨）に限る」を書き、推奨の cost に通知と CI の試験を足した。止めずに知らせて取り続ける案は FR-136 の「入れずに止める」に反するので足さない

## R11. C1（`de49710d1` を凍結の検査に数える）の作り方が決まっていない。印 `v0.1.0` で作ると、ST62 の札の記録・衛星の 6 か月の起点と取り違える
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/defaults.md（C1）
- 根拠: 凍結の検査は `v[0-9]*` の印を数える（premises P3、`tools/check-released-migrations.sh:27-35`）。ST62 D1 は注釈つきの印 `v<番号>` を「札を付けた番号の記録」とし、衛星の検査がその注釈の日付を FR-95 の 6 か月の起点に読む。0.1.0 に `v0.1.0` を打てば、0.1.0 を札付きと読む（FR-136 の判定を印で見る作りなら 0.1.0 が通る）。印や ref で数えると、浅い clone の CI では見えない（`upstream_misses.py report` の族「配った印の数え方が、木の見え方で変わる」）
- kind: technical
- 提案: C1 に作り方を書く（例: リポジトリの中のファイルに `de49710d1` を書き、凍結の検査がそれも数える。`v*` の印は使わない）。失わない側なので C のままでよい
- 処置: fixed: defaults C1 に作り方（リポジトリの中のファイルに commit を書く。v* の印は使わない）を書いた

## R12. C2 の「急ぎはベータ版の札を付ける」は、その組み立てを公開リリースにし、消せない記録の印を打つ。C2 にその代償が書かれていない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/defaults.md（C2）
- 根拠: ST62 D6「番号ごとに 1 つの公開リリース」、D1「打ち直さない」記録の印 `v<番号>`、D14 の取り下げは下書きへ戻すだけで印は残る。札を付けるには `ASHIATO_LABELS_OPEN` が開いていること（D12（仮））と承認（D4）が要る。抜け道を持たないことは、本人の PC に入れたい組み立てを必ず外に出すことと同じになる
- kind: irreversible
- loss: exported
- 提案: C2 の理由に「急ぎの組み立ても公開リリースとして外に出る（取り下げても記録の印は残る）。最初の本物の札（ST62 D12）の前は使えない」を書く。抜け道を持たない側は守りの面で失わないので C のままでよいが、代償を defaults に残す
- 処置: fixed: defaults C2 に代償（急ぎの組み立ても公開リリースとして外に出る・最初の本物のラベルの前は使えない）を書いた

## R13. 不要: Q5（原本の送り直し）は失うものが無く、片方は一度きりの移行のための API。仮で決めてよい
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/deep-questions.json（Q5）
- 根拠: Q5 の `why`「どちらを選んでも記録は同じになる」、推奨の cost は電池と通信量の一度きり。もう一方は「サーバに API を 1 つ足し、携帯に聞く手順を足す。一度きりの移行のために作る」。土台の P11（確かさ 2）は重ならないことにしか効かない
- kind: daily
- 提案: Q5 を問いから外し、defaults.md の P（仮。反転条件: 本人の写真の量で送り直しが数日を超えると分かったら）に移す
- 処置: fixed: 原本の送り直しを問いから外し、defaults P3（仮・反転条件つき）にした

## R14. Q2 の推奨は扉 34 の鍵の使い道を PC へ広げる。漏れたときの害は Android 側で取り消せないのに、cost が「両方に及ぶ」だけ
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/deep-questions.json（Q2）
- 根拠: 扉 34（docs/requirements.md:1962-1975）は鍵を APK の署名のために置き、「鍵を失うと…上書き更新できない」。ST62 D7 は `tools/release/sign-apk.sh`（APK の署名の道具）で使う。PC の配布物に同じ鍵で署名するには、同じ秘密の鍵を別の署名の道具・形式で読む手順が増える。Q2 の `why`（後から鍵を替えても戻る）は PC 側の話で、扉 34 の鍵が漏れたときの Android 側（利用者全員の入れ直し）は戻らない
- kind: conflict
- 提案: Q2 の推奨の cost に「扉 34 の鍵を APK 以外にも使う（扉の範囲を広げる）。漏れたときの Android 側の害は取り消せない」を書く。Q1 が別ファイルの署名になるなら、Q2 の前提（PC に組み込む公開鍵）と一緒に見直す
- 処置: fixed: Q2 の推奨を「PC の署名のための鍵を新しく作る」に変え、携帯の正式な鍵を使う案の cost に、漏れたときの携帯の側の害は取り消せないことを書いた

## R15. 説明の無い言葉: Q1・Q2 の points に Story と扉の番号が出ている
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/deep-questions.json（Q1 の points[0]・Q2 の points[0]）
- 根拠: Q1 points[0]「…1 バイトも変わらない（ST62）」、Q2 points[0]「…仕組みがある（扉 34・ST62）」。Story と要件の扉の番号は、ST64 を知らない開発者に通じない（`skills/story-upstream/SKILL.md` の「人間に見せる文の書き方」）
- kind: technical
- 提案: 「（ラベルの操作を作る別の変更）」「（携帯の署名の鍵の置き方の決定）」のように中身で言い換え、番号は context に回す
- 処置: fixed: Q1・Q2 の points から Story と扉の番号を外し、中身で書いた（番号は context に回した）

---

確かめて該当が無かったもの:
- C3（入れ直した携帯は別の端末）: 途切れの判定は端末でなく論理ソースごと（`crates/server/src/outage.rs:51`「ソースの名前ごと」）で、古い端末の識別子が残っても途切れが鳴り続けない。端末の識別子のコメントは `DeviceId.kt` にある。問わなくてよい
- C4（サーバ → PC の収集アプリ → 携帯）: `de49710d1..HEAD` で `migrations/` と `crates/server/src/contract_version.rs` は変わっていない（`git diff --name-status`）。0.1.x の収集アプリの送る形を新しいサーバが受ける前提は崩れていない。問わなくてよい
- 手順 4 の常時通知・電池: Q5（R13）と Q3（R10）以外に、この Story が毎日に足すものは見つからなかった（見た範囲: Story の完了の判定・FR-136 の止め方・defaults の P1 の道具）
