# CH51 spec-review

対象: `openspec/changes/ch51-resume-collection-after-boot/`（proposal / specs / design / tasks / explain / provisional）と `docs/changes/CH51.md`。
コードは読んだだけで、試験・エミュレータは走らせていない。

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch51-resume-collection-after-boot --strict` | rc=0（valid） |
| `python3 scripts/check_chain.py .` | rc=0（chain: OK。warn 1 件は FR-109 で、この change と関係しない） |
| `python3 scripts/check_scenarios.py . ch51-resume-collection-after-boot` | rc=1。担保の無い Scenario 11 件。全部この change の新しい Scenario で、実装の前なので想定どおり（tasks 3.2 が最後に見る） |
| `python3 scripts/review_triage.py . ch51-resume-collection-after-boot` | rc=0（指摘 0 件。このファイルを書く前） |
| `python3 scripts/spec_overlap.py candidates . ch51-resume-collection-after-boot` | rc=0、`[]` |
| `python3 scripts/evidence.py lint openspec/changes/ch51-resume-collection-after-boot` | rc=0 |
| `python3 scripts/provisional.py check openspec/changes/ch51-resume-collection-after-boot` | rc=1。D3 の別の席の確かめがまだ無い（merge gate の前の deep-review が書くもの。この段では想定どおり） |
| `python3 scripts/wording.py <spec.md> <design.md>` | rc=0（指摘なし） |

## 指摘

## R1. 通知から開いて裏の位置を許すと、位置の種別に上がらない
- 成果物: openspec/changes/ch51-resume-collection-after-boot/design.md
- 根拠: design.md:34 は「更新の後と同じ条件で `location` に上げる」。その条件は `LocationService.kt` の `onStartCommand` の `startedWithoutLocation = replacedStart && foregroundServiceType() == SPECIAL_USE` で、`foregroundServiceType()` は起こした時の種別ではなく**今の権限**から計算し直す（`foregroundServiceTypeFor` は裏の位置があれば `location` を返す）。一方 `MainActivity.kt:190-192`・`proceed()` は、裏の位置が無い端末で開くと、サービスを起こす前に裏の位置の権限を求める。そこで本人が許すと `startedWithoutLocation` が false になり、`startForeground(location)` が呼ばれず `specialUse` のまま残る。spec.md:9「位置の権限が許されていれば、位置の種別に上げ直して」に反する。通知を押した本人が最も通りやすい道で、試験は「権限の問いを戻るキーで閉じる」（tasks.md:40、spec.md:52）ので見つからない
- kind: technical
- 提案: 起こした時の種別を持ち、上げるかはその値で決めると design D2 に書く。「開いて裏の位置を許した場合も位置の種別に上がる」を Scenario と `Ch51BootTest` に足す。更新の後の側にも同じ穴がある（既存のコード）。tasks.md:8 が更新の側の種別の選び方を変えないとしているので、一緒に直すか受け皿へ回すかも決めて書く
- 処置: fixed D2

## R2. Android が断る場所のうち、サービスの中の `startForeground` が扱われていない
- 成果物: openspec/changes/ch51-resume-collection-after-boot/design.md
- 根拠: design.md:57（D4）と tasks.md:23 が捕まえるのは、受け手の `startForegroundService` が投げる例外だけ。種別が関わる拒否は、種別を渡す `startForeground`（`LocationService.kt:566` の `onCreate`）で起きる。同じファイルの 586 行のコメントも「`startForeground` が投げて `onCreate` ごと落ちる」と書いている。D4 の捕まえ方では受け手に届かず、プロセスごと落ちる（同じプロセスの気分の通知の判断も止まる）。design.md:11 が未確認とする「`location` / `specialUse` を始めてよいか」は、この場所の話。spec.md:11 と Scenario「再起動の後にサービスを起こすことを断られても…」は「断る」としか言わないので、受け手の側だけの試験で緑になる
- kind: technical
- 提案: `bootStart` のときの `onCreate` の `startForeground` の失敗も、異常終了させず・種類をログに残し・サービスを畳むと D4 に書く。Scenario の WHEN を「受け手から起こす時」と「前景に上がる時」の 2 つに分け、試験も 2 本にする
- 処置: fixed D4

## R3. 断られたときに本人へ知らせないことが、AI の決定として本人に見えていない
- 成果物: openspec/changes/ch51-resume-collection-after-boot/design.md
- 根拠: design.md:55-59 の D4 は自律の決定（仮の印なし）で、出所は正典 `subjective-log` と製造準備 A-2。この 2 つが覆うのは「異常終了させない」「ログに値を出さない」だけで、「収集が全部止まったままになることを本人に知らせない」は覆っていない。依頼の「なぜ」は「本人がアプリを開くまで収集が全部止まる。その間の位置は後から取り直せない」で、断られた端末ではその状態が知らせなしに残る。explain.md:20 は「このとき通知は出ません」と書くが、`## AI が決めたこと`（explain.md:29-31）には D3 しか無い
- kind: daily
- 提案: 断られたときも「収集が止まっています。開いてください」を出すかを決める。出さないなら D4 からその部分を分けて（仮）にし、`provisional.py add --look` で確認バッチに載せ、explain の「AI が決めたこと」にも書く
- 処置: fixed D3 仮

## R4. 「位置以外の収集を再開する」の Scenario が、位置以外の収集を測っていない
- 成果物: openspec/changes/ch51-resume-collection-after-boot/specs/device-collection/spec.md
- 根拠: spec.md:6 は「位置以外のソース（アプリ利用・生存信号など）を取り続ける」。Scenario「携帯は裏の位置の権限が無くても…」（:29）が見るのは種別と**位置のソース**の生存信号だけ。「位置の権限が無い携帯は…」（:41）と「通知の権限が無い携帯も…」（:47）は種別と通知だけで、生存信号も見ない。サービスが前景に上がった後、何も積まなくても 3 本とも緑になる。揃える先の正典 `distribution` の同じ 3 本（`openspec/specs/distribution/spec.md:2937` `:2944` `:2950`）は、どれも「生存信号が未送信に積まれる」を持つ
- kind: technical
- 提案: エミュレータの 2 本に「再起動の後に作られた、位置以外のソース（アプリ利用）の生存信号が未送信に積まれる」を足し、tasks 2.1 の 2・3 回目の見るものにも写す。通知の権限の 1 本も、生存信号が積まれることまで見る
- 処置: fixed specs/device-collection/spec.md

## R5. 要求の本文にあって、どの Scenario も見ていない約束が 2 つある
- 成果物: openspec/changes/ch51-resume-collection-after-boot/specs/device-collection/spec.md
- 根拠: spec.md:8 の「押すと収集アプリを開く」と「この通知を切った端末では出ず」（通知のチャンネルを切った場合）。Scenario「…開くよう 1 回通知する」（:31-35）は文と数だけを見る。「通知の権限が無い携帯も…」（:43-47）は権限の無い場合だけ。tasks 1.1 の Scenario 外の試験（tasks.md:26）にも無い。通知の行き先が欠けても全部の試験が緑になる
- kind: technical
- 提案: 「通知を押すと収集アプリの画面が開く」を Scenario に足す（Robolectric で `contentIntent` の行き先を見られる）。チャンネルを切った場合は、Scenario を足すか tasks 1.1 の試験の一覧に足す
- 処置: fixed specs/device-collection/spec.md

## R6. 更新と再起動の印が両方あるときの通知の選び方が、design にしか無い
- 成果物: openspec/changes/ch51-resume-collection-after-boot/design.md
- 根拠: design.md:32「両方の印があるときは更新の後として扱い、更新の通知だけを出す」は観測できる振る舞い。design は archive で正典に移らない。spec.md:8 は「再起動の後に位置を除いた種別で起こした」なら再起動の後の通知を 1 回出すと言い切るので、この場合は spec と design が食い違う。tasks.md:26 は design の側を試験にする
- kind: technical
- 提案: spec.md:8 に「更新の後の再開も重なったときは、更新の後の通知だけを出す」の例外と Scenario を足す
- 処置: fixed specs/device-collection/spec.md

## R7. OS がサービスを立て直すと位置以外も止まりうる限界が、proposal と explain に無い
- 成果物: openspec/changes/ch51-resume-collection-after-boot/explain.md
- 根拠: design.md:71 は「今の立て直しと同じ形になる」とだけ書く。立て直し（`START_STICKY`）では印が無いので、裏の位置の権限が無くても種別は `location` になる（`foregroundServiceTypeFor(false, false, true, false)`。`St58PackageReplacedTest` の「印なしは裏の権限に左右されず位置権限で location」）。`MainActivity.kt:190` のコメントは「背景が無いと、START_STICKY で立て直されたとき位置を取れずに収集が止まる」と書いている（コードとコメントを読んだだけで、起こしてはいない）。そうなると spec.md:6「位置以外のソースを取り続ける」も成り立たない。proposal.md の「残る限界」と explain.md は、位置を「使用中のみ許可」の携帯で位置以外が続くとだけ書いている
- kind: technical
- 提案: 限界を proposal の「残る限界」と explain の「うまくいかないとき」に 1 行で書き、spec.md:6 の「取り続ける」がどこまでか（サービスが動いている間）を書く。立て直しの直しは範囲の外（design.md:17）なので、要るなら受け皿へ回す
- 処置: fixed explain.md

## R8. 再起動の台本の手順どおりだと、待ちが成り立たないか、再起動の前の状態を見る
- 成果物: openspec/changes/ch51-resume-collection-after-boot/tasks.md
- 根拠: tasks.md:34 は待ちに `tools/emulator-start.sh` を使い、動いている端末があればそれを使うとする。`emu_wait_boot` と `emu_wait_device` は最初に `emu_pid_alive` を見て、自分が起こした PID が無ければ「エミュレータが起動の途中で終わった」で落ちる（`tools/emulator-start.sh:36-38` `:135` `:162`）。CI と `android-emulator.sh` からの呼び出し（tasks 2.3）は、どちらも「動いている端末」の側。また tasks.md:37 は `sys.boot_completed=1` だけを合図にするが、`adb reboot` の直後は再起動の前の `1` をまだ読みうる。位置は 1 回の `geo fix` だけが書かれている（tasks.md:39）が、`tools/android-st64-reinstall.sh:247-254` は 20 秒ごとに流し直している
- kind: technical
- 提案: 動いている端末での再起動の待ちは台本の中に持つ（上限つき）と書く。再起動したことは `/proc/sys/kernel/random/boot_id` が変わったことで確かめ、その後の `sys.boot_completed=1` を待つ。位置は再起動の後も流し続ける
- 処置: fixed 2.1

## R9. 「入れた後に AI が確かめること」が tasks に無く、確認の一覧に載らない
- 成果物: openspec/changes/ch51-resume-collection-after-boot/tasks.md
- 根拠: `docs/changes/CH51.md` の完了の判定に「入れた後に AI が確かめること: 本人の携帯が次に再起動した後、…アプリを開かなくても続いているか」がある。`verify_checklist.py:322-367` が拾うのは、tasks の項目の下の `> 物理: deploy`。tasks.md には「人間の確認待ち」の節も `> 物理:` の行も無い（CH44・CH46 の tasks には有る）。explain.md:36 が「エミュレータでは分かりません」とする実機の動きを確かめる項目は、これだけ
- kind: technical
- 提案: tasks に「人間の確認待ち（確認バッチ）」の節を足し、この 1 件を `> 物理: deploy` で置く。済みの条件（どの記録を見て、いつからいつまでに何があれば済みか）も書く
- 処置: fixed 4.1

## 観点ごとの確かめ

- 観点 1（本人の決定が正典に写っているか）: 該当なし（確かめた範囲: 依頼の「何を・利用者から見て・どこまで」の 3 つを specs と突き合わせた。起動の完了で自分で始める＝spec.md:5、裏で取れない設定なら通知＝:8、繋ぎ先が未設定なら始めない＝:12 と Scenario :73。本人の決定に数値は無い。`docs/requirements.md` へ戻すものは無く、凍結の後に足された約束も無い）
- 観点 2（Scenario が検証可能か）: R2・R4・R5。ほかに Scenario「…開くと位置の収集を再開する」（:49-53）は 1 本に 4 つの主張（同じプロセス・種別・位置の記録・通知）を持つ。tasks.md:40 が 4 つとも見ると書いているので、指摘にはしない
- 観点 3（置き場）: R6。specs に関数名・ファイル名は無い。`BOOT_COMPLETED` は Android の公開の名前で、実装の名前ではない。proposal の Capabilities（`device-collection` の ADDED だけ）と `specs/` のフォルダは一致。前倒しは無い
- 観点 4（tasks の検証）: R8・R9。全部の項目に検証コマンドと rc がある。後の Task を前提にする項目は無い（確かめた範囲: 1.1 → 1.2 → 2.1 → 2.2 → 2.3 → 3.1 → 3.2 → 3.3）。tasks の 1.1 の 7 本と 2.1 の 5 本（1 本は両方）で、spec の 11 本を全部覆う
- 観点 5（change の判定）: 完了の判定は書かれている。「壊してはいけないもの」のうち、先に開いた収集・気分の通知・送り先の未設定は Scenario があり、更新の後の再開は既存の試験を書き換えずに通す形（tasks 1.2）。specs は依頼の範囲を越えていない
- 観点 6: 対象外（`--answers` でない）
- 観点 8（文）: 該当なし（確かめた範囲: spec.md・design.md の全文を読み、`wording.py` も rc=0）
- 観点 9（explain）: R3・R7。通知の文・権限ごとの動き・解錠と強制停止の限界は、specs・design・正典 `distribution` と一致。並行する change の値は混ざっていない
- 観点 10（振り分け）: R3。D1・D2・D5 の出所は決定を覆う（D2 の両方の印の扱いだけは R6）。D3 は（仮）・反転条件・`look` がそろっている。事前に聞くべきなのに AI が決めたものは見つからなかった

## 観点 7: 走っている change との前提関係

観点 7: 該当なし（spec_overlap.py candidates が 0 件）
