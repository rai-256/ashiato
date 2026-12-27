# 整合の確認 — FR-109 の「設定と DB の合言葉を本人が読める」を、issue #620 で正典 distribution に置き換えた（2026-12-28）

- 基準: `56f7133096485ace9d1ca81a15361cf389369d95`..`2d551e4ceac919cb6b87c936a48e2e7f55e0ef58`

base は枝の分かれ目（`git merge-base origin/main HEAD`）。`origin/main` はその後に #629（途切れの判定の問い合わせ）だけ進んでいて、この改訂とは関わらない。
DB の実体・写真・バックアップの置き場を本人が読めることは、この改訂では変えていない（issue #627）ので、指摘にしていない。
行き先は、改訂した側が 1 件ずつ埋めた。

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base 56f7133096485ace9d1ca81a15361cf389369d95`（改訂した要件 1 件・扉 0 項）:

- FR-109（改訂）: `docs/decisions.md:35,73`・`docs/handoff/ST32.md:19`・`docs/handoff/ST55.md:5,10,12,15`・`docs/handoff/ST60.md:16`・`docs/production-prep.md:73`・`docs/stories/INDEX.md:54,55,79,550,560,584`・`docs/stories/stories.json:717,758,1355,1451`・`docs/ui-direction.md:23`・`openspec/changes/ch51-resume-collection-after-boot/review/spec.md:11`・`openspec/changes/st27-ai-satellite/review/spec.md:12`・`openspec/specs/collection-coverage/spec.md:2409`・`openspec/specs/data-durability/spec.md:36,1644,3280,3752,3838,3918`・`openspec/specs/device-collection/spec.md:1612`・`openspec/specs/distribution/spec.md:1010,1011,1080,1168,1172,1252,1284,1491,1572,1608,1610,1650,1652,4436,4517,6349`

`python3 scripts/check_chain.py .`: `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`。warn は FR-109 の SHALL が 2 つ以上あること（base でも同じ本文）。

`consistency_triage.py` は、この監査を足す前の手元では OK（0 件）、同じ head の CI の `chain` では「整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-109」で FAIL。CI が正しい。
手元は、新しい印が項目の途中にあって後ろの ★ 2026-11-28・★ 2026-11-30 まで「最も新しい改訂」に含まれ、それが名指しする古い監査 2 本を（手元にだけ残る commit のため）並走した監査と数えて通していた。

ID を名指ししない食い違いは、`server.json`・`settings`・`API_TOKEN`・「本人が読める」・DB の役割の名前で全文を当たった（`openspec/changes/archive/` と `docs/audit/` は経緯として除いた）。

## 1. 改訂後の要件と、ほかの文書

## C1. これから作る ST60（Linux のサーバ）の完了の判定が「状態の置き場はサービスのアカウントと本人だけが読める」のままで、設定も本人が読める形で作られる
- 重大度: 中
- 文書: docs/stories/stories.json:1507
- 要件: FR-109, FR-131
- 根拠: stories.json:1507（`docs/stories/ST60.md:47` も同じ）「状態の置き場はサービスのアカウントと本人だけが読める」。改訂後の正典 distribution/spec.md:1161「設定のフォルダ（`settings`）の権限を、…サーバのサービスのアカウントの読み書きと管理者・SYSTEM だけにし、本人の普段の権限（管理者に上がらない）では開けないようにする」。ST60 の satisfies は FR-131 だけで、FR-109 の印は ST60.md に貼られない。`docs/handoff/ST60.md` にもこの改訂の申し送りが無い
- 直すところ: 新しい Story（まだ始まっていない ST60 の完了の判定に「設定のフォルダは管理者とサーバのサービスのアカウントだけが読める」を足して ST60.md を貼り直す）か、`docs/handoff/ST60.md` への申し送り（設定のフォルダと、様子だけを読む役割の接続の置き場を Linux でどう持つか）
- 機械: できない（完了の判定に要件の ID が無い。「本人だけが読める」の語で拾うことはできる）
- 行き先: handoff ST60: 設定のフォルダを除いて読むことと、2 つの置き場を分けることを申し送った（C1）

## C2. 「書きの権限が残らない」の Scenario 2 つが「2 つのサービスのアカウントのほかに書きを持つ項目が無い」のままで、改訂後の正しい形を不合格にする
- 重大度: 中
- 文書: openspec/specs/distribution/spec.md:1217
- 要件: FR-109
- 根拠: spec.md:1217（インストールの後）と :4598（`backup-dir` の後）「2 つのサービスのアカウントのほかに書きを持つ項目が無い」。同じ要求の :1161 は設定のフォルダを「サーバのサービスのアカウントの読み書きと管理者・SYSTEM だけ」にし、コードは管理者と SYSTEM に全部の権限を付ける（crates/installer/src/commands.rs の `administrators_entry`・`system_entry`）。様子を読む接続のフォルダも同じ（crates/installer/src/status_role.rs の `entries`）。:1162「ほかの置き場にはサーバのサービスのアカウントだけが書ける」も、サーバのサービスの項目が無い `status-reader` と合わない。:4598 の試験は今の形で落ちる（K1）
- 直すところ: その文書（:1217 と :4598 に「設定のフォルダと様子を読む接続のフォルダの、管理者と SYSTEM を除く」を足す。:1162 の「ほかの置き場」も、この 2 つを名指しで分ける）
- 機械: できない（正典の文の古さは見ない。:4598 は印つきの試験が Windows の CI で落ちて分かる）
- 行き先: fix: Scenario 2 つと「ほかの置き場」の文に、設定のフォルダと `status-reader` の例外を足した

## C3. 次に distribution のこの要求を直すときに足す、と申し送られた例外（共有の値を本人の画面に出す）が、要求を直したのに入っていない
- 重大度: 中
- 文書: openspec/specs/distribution/spec.md:1248
- 要件: FR-109, FR-110, FR-133
- 根拠: docs/handoff/ST60.md:42「`distribution` を次に MODIFIED する Story で、「共有の値は、ログインして合言葉を入れ直した本人の画面にだけ出す」例外を足すこと」。今回直した spec.md:1248 は「作った秘密を…にだけ置き、画面・端末の出力・ログ・記録・状態の置き場の外のファイルに出さない」のまま。一方 data-sensitivity/spec.md:669「画面は、ログインして画面の合言葉を入れ直したときだけ、収集アプリの設定の文字列を出す」。食い違い自体は前からあるが、今回の docs/install.md:117 で、`API_TOKEN` を設定のファイルから読む道をやめて「収集アプリの設定」の画面から出す道だけにしたので、正典が禁じると読める道が唯一の手順になった
- 直すところ: その文書（:1248 に申し送りどおりの例外を足し、`docs/handoff/ST60.md:42` に済んだことを書く）
- 機械: できない（申し送りの宛先が Story の番号でなく「次に直す Story」なので、宛先の検査が拾わない）
- 行き先: fix: 正典に例外を足し、`docs/handoff/ST60.md` に済みと書いた

## C4. 配る前の手順「本番の DB の手動の写しを取る」が、普段の権限の AI にはもうできない。参照先の文書にも取り方が無い
- 重大度: 中
- 文書: docs/release.md:232
- 要件: FR-109
- 根拠: release.md:221「本人の PC に入れる前と後（AI が行う。2026-12-06）」・:232「本番の DB の手動の写しを取り、別の物理ドライブ（D:）に写してハッシュを突き合わせる（`docs/backup-restore.md`）」。改訂後は、記録を読める DB の合言葉が普段の権限で開けない設定のフォルダにあり（distribution/spec.md:1161）、普段の権限で読める接続は「集計だけを読める」役割（:1221-1222）。docs/backup-restore.md は組から戻す手順だけで、手動の写しの取り方は無い（`手動`・`pg_dump`・`今すぐ` の語が 0 件）。この PR で更新した最初の配布の後から当たる
- 直すところ: その文書（手動の写しを、画面の「今すぐ取る」で取った組を写す形に替えるか、管理者の PowerShell で本人が行う段として書き分ける）
- 機械: できない
- 行き先: docs: `docs/release.md` の手順を、画面の「今すぐ取る」の組を写す形に替えた

## C5. 利用者向けの install.md に、前の版のインストーラを走らせると設定のフォルダが元の形に戻る、という注意が無い
- 重大度: 中
- 文書: docs/install.md:90
- 要件: FR-109, FR-119
- 根拠: docs/running.md:60「**前の版のインストーラを走らせない**（この役割を作る版より前なら、設定のフォルダが開いた形に戻り、集計も直らない）」。install.md:90 は同じ種類の注意を更新の置き場についてだけ書く（「CH44 を含む版より前の版のインストーラで入れ直す（更新し直す）と、更新の置き場に更新係の読みがまた付きます」）。正典 distribution/spec.md:3299 は「移行の後に止まった更新は、前の版のインストーラで走らせ直すと前の版で起きる」を正しい道として持つので、本人が前の版を走らせることはありうる。base の `remove_temporary_write_acl_commands` は設定のフォルダを状態の置き場の権限の受け継ぎに戻す
- 直すところ: その文書（:90 の段落に、設定のフォルダも同じで、この版以降のインストーラで入れ直せば絞られることを 1 文足す）。正典の :1161 か :1187 に「前の版のインストーラを走らせた後は、次にこの版以降を走らせるまで外れる」を断り書きで足すと、:3299 とも合う
- 機械: できない（配った後の古いインストーラの振る舞いで、今の版の試験は通らない）
- 行き先: docs: `docs/install.md` に注意を足した

## C6. 「更新と走らせ直しは DB の秘密を書き換えない」と、様子を読む役割の合言葉を毎回作り直すことが、同じ正典の中でぶつかる
- 重大度: 低
- 文書: openspec/specs/distribution/spec.md:3131
- 要件: FR-109, FR-114
- 根拠: :3131「更新の手順で、DB の秘密・設定（`server.json`・`owner.json`）・画面の合言葉・更新係の置き場を書き換えない（新しい版が要る鍵を足すことだけを許す）」・:1316（走らせ直し）「既にある DB・秘密・設定・画面の合言葉を上書きせず、足りないもの…だけを足す」。:1222「インストール・走らせ直し・前の版からの更新・`repair` で DB の役割を整える THE SYSTEM SHALL …役割 `ashiato_status` を同じ形に揃え、合言葉を作り直し」。コードは :1222 のとおり（crates/installer/src/main.rs の `save_status_password`）。:3131 の括弧が設定の 2 つのファイルを名指すので試験は割れないが、:1316 には括弧も無い
- 直すところ: その文書（:1316 と :3131 に「様子だけを読む役割 `ashiato_status` の合言葉は除く」を足す）
- 機械: できない
- 行き先: fix: 正典の 2 か所に `ashiato_status` の合言葉の例外を足した

## C7. 要求の題と最初の SHALL が、設定のフォルダと様子を読む接続のフォルダを例外にせずに「本人だけが読める」と言い切る
- 重大度: 低
- 文書: openspec/specs/distribution/spec.md:1160
- 要件: FR-109
- 根拠: 題 :1157「状態の置き場は、2 つのサービスのアカウントだけが書け、それとインストールした本人だけが読める」・:1160「2 つのサービスのアカウントに読み書き、インストールした本人に読みだけを付け」。続く :1161 は設定のフォルダに本人の読みを付けず、:1222 は `status-reader` に「ほかに開けるのは管理者と SYSTEM だけ」とサービスの項目を付けない。改訂前の :1160 は `owner.json` を括弧で例外にしていたが、今回その括弧が次の文へ移り、:1160 だけを読むと例外が見えない
- 直すところ: その文書（:1160 に「設定のフォルダと `status-reader` は次の文と『本番の様子は…』の要求のとおり」を足す。題は、ほかの文書が引くので変えなくてよい）
- 機械: できない
- 行き先: fix: 正典の最初の SHALL に、2 つの置き場への参照を足した

## C8. FR-109 の印は、本人が読める DB の合言葉が 1 つ残ることを書いていない
- 重大度: 低
- 文書: docs/requirements.md:1160
- 要件: FR-109
- 根拠: requirements.md:1160「FR-109 の「設定と DB の合言葉を本人が読める」を openspec/specs/distribution に置き換え（設定のフォルダは管理者とサーバのサービスだけ）」。正典 :1222 は、集計だけを読む役割の接続（合言葉を含む）を「本人が普段の権限で読めるファイル（`status-reader\reader.json`…）に置く」。印だけを読むと、`reader.json` が約束に反して見える
- 直すところ: requirements（印に「集計だけを読む役割の合言葉は `status-reader` に置き、本人が読める」を足し、ほかの印と同じく要求の題とこの監査のファイル名を書く。head の後に FR-109 の項を変えると、この監査の名前が無い印は `consistency_triage.py` の鮮度の判定で落ちうる）
- 機械: できない
- 行き先: requirements: FR-109 の印に `status-reader` とこの監査の名前を足した

## C9. production-prep.md が「DB の合言葉などの秘密は FR-109 の置き場の settings にある」と書き、2 つ目の置き場を挙げていない
- 重大度: 低
- 文書: docs/production-prep.md:73
- 要件: FR-109, FR-110
- 根拠: production-prep.md:73「DB の合言葉などの秘密は FR-109 の置き場の `settings` にある」。正典 distribution/spec.md:1248「作った秘密を状態の置き場の設定（件数・日時・種別だけを読む役割の合言葉は `status-reader\reader.json`）にだけ置き」
- 直すところ: その文書（「集計だけを読む役割の合言葉は `status-reader`」を足す）
- 機械: できない
- 行き先: docs: `docs/production-prep.md` に `status-reader` を足した

## 2. 文書とコード

## K1. Windows のバックアップの確かめが、設定のフォルダに管理者と SYSTEM の書きがあると落ちる判定のままで、CI の install-windows を止める
- 重大度: 中
- 文書: tools/release/backup-install.sh:1194
- 要件: FR-109
- 根拠: backup-install.sh:1194-1195 は「置き場を選んだ後に、書きの権限が残らない」で `"$STATE/settings"` も `assert_only_services_write` に渡す。その判定（:238-248）は、2 つのサービスのほかの主体に F・M などがあれば落とす。改訂後の設定のフォルダは、`backup-dir` の終わりに管理者と SYSTEM の全部の権限を持つ（crates/installer/src/commands.rs の `remove_temporary_write_acl_commands`）。判定の関数に今の形の 3 行を渡すと「settings に 2 つのサービスのほかの書きがある: BUILTIN\Administrators」で落ち、サービスの行だけなら通った（Linux で関数だけを走らせた）。install-check.sh の同じ繰り返しからは `settings` が外してあるが、こちらは残っている。前の head（6a49c19f7）の CI は、これより前の段（前の版の形を作る所）で落ちていて、ここまで届いていない
- 直すところ: コード（:1194 の一覧から `"$STATE/settings"` を外し、代わりに `lp_assert_settings_closed` を呼ぶ。正典 :4598 の文も C2 で一緒に直す）
- 機械: 捕まえられる（CI の `install-windows` の「毎日のバックアップに要る整えと組の確かめ」。今の head の回はまだ終わっていない）
- 行き先: fix: `backup-install.sh` の一覧から設定のフォルダを外し、形の全部を見る検査に替えた

## K2. インストーラのコメント 2 つが、設定のフォルダを「サービスの書きと本人の読みだけ」「本人なら読める。別の管理者なら読めない」と説明したまま
- 重大度: 低
- 文書: crates/installer/src/main.rs:4099
- 要件: FR-109
- 根拠: main.rs:4099「設定の置き場はサービスの書きと本人の読みだけなので、引き継ぎと設定を書く間だけ一時の書きを足す」・:1124「一時の書きを足す前に設定を読めるか試す（本人なら読める。別の管理者なら読めないので None）」。今の形は、サーバのサービスの書きと、管理者・SYSTEM の全部の権限で、本人の項目は無い（crates/installer/src/commands.rs の `settings_directory_acl_command`）。上がった管理者なら誰でも読め、本人は上がらないと読めない。振る舞いは壊れていない（:2925 の判定は読めなくても止めない）。前の版の形を読む最初の更新だけは、:1124 の説明がまだ当たる
- 直すところ: コード（コメント 2 つ。:1124 は「前の版の形なら」を足す）
- 機械: できない
- 行き先: fix: コメント 2 つを今の形に直した

## 未確認

- 本物の Windows での権限の形・本人の普段の権限で断られること・役割の断り。台本とコードを読んだだけで、今の head の Windows の CI はまだ終わっておらず、本番の PC は見ていない
- エクスプローラーの「続行」で足された権限が、同じ版の走らせ直しで元に戻ること（docs/install.md:119）。フォルダの項目を全部入れ替える命令はコードにあるが、「続行」を押した後の形から始める試験は見つからなかった
- K1 が本物の Windows で落ちること。判定の関数と、インストーラが付ける形をコードで突き合わせただけ
- 組から DB を戻した後に、同じ版の走らせ直しで様子を読む役割が揃うこと（docs/backup-restore.md:158）。走らせ直しが毎回その段を通ることはコードで見たが、戻した後の通しの試験は無い（文書自身も、通しの手順は本物の Windows で確かめていないと書いている）

## 触らなくてよいと判断したもの

- `docs/stories/ST30.md:36`・`ST31.md:39`・`ST55.md:28` の FR-109 の写しに新しい印が無い: 3 本とも archive 済みで、当時の要件の記録。`check_chain.py` も求めていない
- `docs/handoff/ST55.md:12` の「それと本人だけが読める」: 済んだ Story への申し送りで、経緯
- `docs/handoff/ST32.md`（C: を失った後の戻し方）: 設定が一緒に消えることだけを使っていて、誰が読めるかに依らない
- 正典 data-durability の書き出し・組の置き場（:149・:1631・:1778-1786・:3850）と `backups\controls.json`（distribution:6405・:6429）、更新係の置き場（:2316）の「本人が読める」: 今回変えていない置き場
- data-durability:1507・:2873 の「設定のファイルを写さない」が `reader.json` を挙げない: 写すのは DB・原本・書庫の写しだけと決めてあり、`status-reader` は入らない
- `repair` の要求（distribution:1366）が作り直す秘密に `ashiato_status` を挙げない: :1222 が `repair` を名指ししている
- distribution:1171 と install.md:127 の「管理者は所有権を取れば読める」: 設定のフォルダは所有権を取らずに読めるようになったが、管理者からは守れないという結論は変わらない
- `docs/backup-restore.md:37,47` が `server.json` を見るよう書く: 同じ文書の「要るもの」が管理者の PowerShell を求めている。§7 の直した手順が指す手順 3 の 1 行目・手順 6 の 2 行目も、本文と合っている
- `docs/storage.md:61`・`docs/decisions.md:74`・`docs/running.md:56-62`・README: 正典・コードと合っている
- 開発の Windows Sandbox の台本が設定のファイルを読むこと（`tools/tsukau/pc/install-server.ps1:67`・`tools/runtime-tests/sandbox-install.sh:34,199`）: どれも System で走らせていて、SYSTEM は今の形でも読める
- 走っている change（`st27-ai-satellite`・`ch51-resume-collection-after-boot`）: FR-109 が出るのは機械の出力の写しだけで、設定のフォルダも DB の接続も使わない。失われるもの: なし
- ADR `202612220000-give-ai-as-much-data-as-possible.md`: 本人が承認した衛星に渡す範囲の決定で、開発の道具が本番の DB に直に入ることの決定ではない。今回は本人の承認（issue #620）で絞っていて、ぶつからない
- 新しい Scenario 3 つと、置き換えた設定のフォルダの Scenario: 4 つとも試験の印がある（`tools/release/install-check.sh:1599,1604`・`crates/server/src/status_views_tests.rs:8,52`）
