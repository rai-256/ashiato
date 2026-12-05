# 整合の確認 — FR-66・FR-67 に ST30 の深掘り第 4 回 Q15 の答え（推奨と同じ: 警告を出して続け、仕様に書き足す）の例外を ★ で足した（2026-12-02）

- 基準: `49fbb732b7ebbf1e47b332b87b7a2ff73f2de9c8`..`186aac5616fe09d1fe84ff156f7ca917f54ace20`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base 49fbb732b7ebbf1e47b332b87b7a2ff73f2de9c8`（改訂した要件 2 件・扉 0 項）:

- FR-66（改訂）: `docs/collector-contract.md:509`・`docs/handoff/ST23.md:142`・`docs/handoff/ST33.md:8`・`docs/production-prep.md:74`・`docs/stories/INDEX.md:54,114`・`docs/stories/stories.json:712`・
  `openspec/changes/st30-daily-weekly-backup/`（`deep-questions-r4.json:127`・`deep-questions.json:90,95,101`・`deep.md:145,175,179`・`proposal.md:6,13,33`・`provisional-review.md:63`・`review/deep.md:9,19,84`・`specs/data-durability/spec.md:14,98,131,211,424,455,476,517,590`・`specs/distribution/spec.md:14,86`）・
  `openspec/specs/desktop-collection/spec.md:167`・`openspec/specs/distribution/spec.md:3700,3701`
- FR-67（改訂）: `docs/handoff/ST31.md:9`・`docs/stories/INDEX.md:54`・`docs/stories/stories.json:713`・
  `openspec/changes/st30-daily-weekly-backup/`（`deep-questions-r4.json:127`・`deep.md:145,175,179`・`proposal.md:6,13,33`・`provisional-review.md:63`・`review/deep.md:9,19`・`specs/data-durability/spec.md:14,98,131,211,424,455,476,517,590`・`specs/distribution/spec.md:86`）

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-66, FR-67（この監査がそれに当たる）
- [warn] SHALL が 2 つ以上ある FR 1 件（要件を割る）: FR-109（この改訂の前からある。2026-11-28 の FR-109 の改訂で本文に「ただし…」を足したもの）
- 検査 10（判断の日より新しい訂正）は何も出していない。FR-66・FR-67 を satisfies に持つのは ST30 だけで、ST30 は change を持つので検査の外（`scripts/check_chain.py:217` の `has_change`）。下の C1 はその穴に当たる

`req_impact.py` は FR-66・FR-67 を名指ししない箇所（インストーラの `configure_backup_database` が名前を見る利用者・走らせ直しと入れ直しの道、FR-68・FR-70・FR-71 の本文）を出さない。下の K1・K2・C3 はそこから拾った。
名指しした箇所のうち `docs/collector-contract.md:509`・`openspec/specs/desktop-collection/spec.md:167`・`docs/handoff/ST23.md:142`・`docs/handoff/ST33.md:8`・`docs/handoff/ST31.md:9`・`docs/production-prep.md:74`・`docs/stories/INDEX.md:114` は読み、例外で前提が崩れないことを確かめた（末尾の「触らなくてよい」）。

走っている change（`openspec/changes/` の archive 以外）は `ch21-trial-use-before-verify`・`st30-daily-weekly-backup`・`st42-satellite-api-contract`。
この改訂を受けるのは `st30-daily-weekly-backup` だけで、その中の食い違いは末尾の「走っている change が受けるもの（印だけ）」に置き、差し戻しを書かない。
本人の答えは `deep-answers-4.txt` と `deep.md` の Q14・Q15 に記録済みで、仕様へ写すのはグラフの次の段（`spec --answers Q14,Q15`）。写すものは `deep.md` の「当初案を覆したもの（第 4 回）」に名指しされている（失われるもの: なし）。

## 1. 改訂後の要件と、ほかの文書

## C1. ST30 の完了の判定が「毎日の増分と毎週の完全が自動で取れる」と例外なしに固定し、判断の日（2026-11-28）が ★ 2026-12-02 より古い
- 重大度: 低
- 文書: docs/stories/stories.json:727
- 要件: FR-66, FR-67
- 根拠: stories.json:727「"毎日の増分と毎週の完全バックアップが自動で取れる"」・:730「"judged": "2026-11-28"」。requirements.md:944「**例外: インストールした本人の利用者名を Windows の文字コード（ANSI のコード頁）で表せない PC で、バックアップの準備（写しの役割と DB の設定）が無いまま更新したときは、その PC ではこのバックアップを取得しない。**」（:946 も同じ）。`make_story.py` が貼り直した ST30.md（:20-24）は ★ を引用するが、完了の判定は stories.json のまま。`check_chain.py` の検査 10 は ST30 を change のある Story として見ない（:217）ので、判断の日の古さを出さない
- 直すところ: leave（例外は本人が選んだ代償で、ふつうの PC では判定のとおり取れる。判定の文に例外を足すなら stories.json の done に「（利用者名を Windows の文字コードで表せない PC の更新を除く）」を足し、judged を 2026-12-02 にする）
- 機械: 安く捕まえられる（検査 10 を change のある Story にも warn で広げる —— 2026-11-23 の C2・2026-11-28 の C4 と同じ穴）
- 行き先: leave: 例外は本人が Q15 で選んだ代償で、ふつうの PC では完了の判定のとおり取れる。判定の文は変えない（例外は FR-66・FR-67 の ★ と、spec --answers Q15 が書く IF が持つ）

## C2. 正典 distribution の「移行の前の退避は 1 つだけ残す」の理由が「毎日の拠点内のバックアップ（FR-66）は別にある」で、例外の PC ではその前提が無い
- 重大度: 低
- 文書: openspec/specs/distribution/spec.md:3701
- 要件: FR-66, FR-119
- 根拠: distribution/spec.md:3700「導出元: FR-119（退避は FR-66 とは別）。深掘り Q7（推奨: 更新が通ったら、その回の 1 つだけを残す）」・:3701「戻すのに要るのはその回の退避だけで、毎日の拠点内のバックアップ（FR-66。30 日残す）は別にある。2 つ前より古い更新の前の写しは無くなる（Q7 の不可逆）。」。改訂後の FR-66 の ★（requirements.md:944）は、準備の無いまま更新した例外の PC ではこのバックアップを取得しないとする。その PC では、更新が通るたびに古い退避が消え、手元に残る DB の写しは直前の更新の前の 1 つだけになる
- 直すところ: leave（Q15 の代償「準備の無い PC では組が取れない」に含まれる。足すなら distribution の :3694 の Requirement の説明に ★ ST30 で「例外の PC（FR-66 の ★ 2026-12-02）では毎日の組が無い」を 1 文足す）
- 機械: できない
- 行き先: leave: Q15 の代償（準備の無い PC では組が取れない）に含まれ、正典の Requirement の振る舞いは変わらない。説明の 1 文は ST30 の archive の後に必要なら足す

## C3. 例外は FR-66・FR-67 にだけ書かれ、それに依る FR-68・FR-70・FR-71 と ST31・ST32 の申し送りに書かれていない
- 重大度: 低
- 文書: docs/requirements.md:947
- 要件: FR-68, FR-70, FR-71
- 根拠: requirements.md:947「**FR-68**: WHEN 完全バックアップが完成する THE SYSTEM SHALL 暗号化した写しを拠点外の保管先へ送る。」・:950「**FR-70**: THE SYSTEM SHALL バックアップを、拠点内に 30 日分、拠点外に 12 か月分保持する。」・:951「**FR-71**: WHEN 前回の復元テストから 6 か月が経過する THE SYSTEM SHALL 復元テストの実施を利用者に促す。」。どれにも ★ 2026-12-02 は無い。例外の PC では完全が完成しない（FR-68 は起きない）・拠点内に組が 0（FR-70 は満たさない。FR-70 は ST30 の satisfies）・復元テストを促しても戻す組が無い（FR-71）。`docs/handoff/ST31.md`・`docs/handoff/ST32.md` にもこの PC の扱いは無い（`grep -n 文字コード docs/handoff/ST3[12].md` は 0 件）
- 直すところ: requirements（FR-70 に「FR-66 の ★ 2026-12-02 の PC では拠点内の組を持たない」を ★ で足す）か leave（FR-68・FR-71 は起点の組が無ければ働かないだけで、食い違いではない）
- 機械: できない（★ の例外が他の FR の前提を外すことを結ぶ検査は無い）
- 行き先: requirements（FR-70 に ★ 2026-12-02 でこの監査を名指しして足した。FR-68・FR-71 は起点の組が無ければ働かないだけで食い違いではないので leave）

## C4. INDEX の ST30 の行の満たす要件に FR-109 が無い（stories.json と ST30.md には ある）
- 重大度: 低
- 文書: docs/stories/INDEX.md:54
- 要件: FR-109
- 根拠: INDEX.md:54「| [ST30](ST30.md) | 毎日と毎週のバックアップが回る | 4 | FR-66, FR-67, FR-70, NFR-5 | ST09 | 20, 23 |」。stories.json:711-717「"satisfies": ["FR-66", "FR-67", "FR-70", "FR-109", "NFR-5"]」・ST30.md:4「satisfies: [FR-66, FR-67, FR-70, FR-109, NFR-5]」。この改訂の前（2026-11-28 の監査 C4 で FR-109 を足したとき）からの食い違い
- 直すところ: その文書（INDEX.md:54 に FR-109 を足す）
- 機械: 安く捕まえられる（`check_chain.py` で INDEX の Story の行の要件の欄と stories.json の satisfies を突き合わせる）
- 行き先: docs（INDEX.md:54 の ST30 の行に FR-109 を足した）

## 2. 文書とコード

## K1. ★ は名前を見る相手を「インストールした本人」とするが、コードは更新を管理者として走らせた利用者の名前（`whoami`）を見る
- 重大度: 中
- 文書: docs/requirements.md:944
- 要件: FR-66, FR-67
- 根拠: requirements.md:944「**例外: インストールした本人の利用者名を Windows の文字コード（ANSI のコード頁）で表せない PC で、…** … 初めてのインストールと、表せる名前の PC には当たらない。」（:946 も同じ）。コードは `crates/installer/src/main.rs:823`「`let ident_bytes = match console::repair_ident_bytes(&invoking_account()?) {`」で、`invoking_account` は :743-749「実行した利用者の名前（`whoami`）」= 管理者に上がったプロセスの利用者。インストールした本人は別に `--owner-sid`（:3764-3765）で渡り、更新の道では `owner_sid`（:1909-1911）として `configure_backup_database` の `owner` に入るが、名前の判定には使わない。標準の利用者が別の管理者の資格で UAC を通すと、2 つは別人になる。そのとき (a) 本人の名前を表せても、上がった管理者の名前を表せなければ準備を飛ばす（★ の「表せる名前の PC には当たらない」と逆）、(b) 本人の名前を表せなくても、表せる名前の管理者で更新すれば準備は通る（★ の「その PC では取得しない」は PC で決まらず、走らせた利用者で決まる）。(b) は例外の PC の本人が取れる逃げ道でもあるが、★ にも警告の文（`crates/installer/src/backup_setup.rs:105`「前に整っていなければ、この PC のバックアップは取れません」）にも出ない
- 直すところ: requirements（★ の主語を「更新を走らせた（管理者に上がった）利用者の名前」にし、「その PC では」を「その更新では（表せる名前の管理者で更新し直せば整う）」の形にする）。spec --answers Q15 が書く IF の主語も同じにする
- 機械: できない
- 行き先: requirements（FR-66・FR-67 の ★ の主語を「走らせた（管理者に上がった）利用者の名前」にし、表せる名前の管理者で走らせ直せば整うことを書いた）。spec --answers Q15 が書く IF も同じ主語にする（deep.md 第 4 回に名指し）

## K2. ★ は例外を「更新したとき」とするが、コードは同じ版の走らせ直しと、消した後の入れ直しでも同じく準備を飛ばして続ける
- 重大度: 低
- 文書: docs/requirements.md:944
- 要件: FR-66, FR-67
- 根拠: requirements.md:944「バックアップの準備（写しの役割と DB の設定）が無いまま**更新したとき**は、…初めてのインストールと、表せる名前の PC には当たらない。」。`configure_backup_database` は更新の道（`crates/installer/src/main.rs:1911`）のほか、インストールの道で DB をいまあるまま使う回（:2937-2939「`if !init_database { configure_backup_database(…) }`」）からも呼ばれ、`init_database` は :2851「`!database_exists || !roles_done`」。正典 distribution の「消しても記録の置き場は残る」の Requirement（change の `specs/distribution/spec.md:484`「WHEN 消した後にもう一度インストールする THE SYSTEM SHALL 残った状態の置き場の DB と秘密の上で、走らせ直しと同じに続ける。」）により、ST30 より前の版で入れて消した PC に入れ直すと、DB と `.installer-roles-complete` が残るので `init_database` は偽になり、利用者には「入れ直し（インストール）」でも例外に当たる。deep.md Q15 の問いは「更新・同じ版の走らせ直しで」と書いており、★ だけが狭い
- 直すところ: requirements（★ の「更新したとき」を「更新・同じ版の走らせ直し・記録を残したまま消した後の入れ直しのとき」にする）
- 機械: できない
- 行き先: requirements（★ の範囲を「更新・同じ版の走らせ直し・記録を残したまま消した後の入れ直し」にした）

## 走っている change が受けるもの（印だけ）

`st30-daily-weekly-backup`（次の段 `spec --answers Q14,Q15` が受ける。差し戻しは書かない。失われるもの: なし —— 答えは `deep-answers-4.txt` と `deep.md` にある）:

- `specs/distribution/spec.md:3-11` の「インストールと更新は、毎日の増分に要る DB の設定と写しを取る役割を整える」に、名前を表せない利用者の IF が無い（`deep.md` の「当初案を覆したもの（第 4 回）」Q15 の 1 行目に名指し済み）。K1・K2 の主語と範囲（走らせた利用者・走らせ直しと入れ直し）を IF に写すかの印
- `specs/data-durability/spec.md:3-12` の「サーバは毎日の増分と毎週の完全のバックアップを自動で取る」に例外が無い（同 Q15 の 3 行目に名指し済み）
- `design.md:168` D25（仮）「この段が落ちたら、移行の失敗と同じく前の版へ戻す」が D56 の例外を持たない（同 Q15 の 2 行目に名指し済み）。コードの注記 `crates/installer/src/main.rs:1906-1907`（「落ちたら移行の失敗と同じく前の版へ戻る」）と :820-821（「D56（仮）」）も同じ時点の語
- 準備を飛ばして更新を続ける道を走らせる試験が無い。あるのは警告の文の単体（`crates/installer/src/backup_setup.rs:121` `st30_setup_skipped_notice_names_the_reason_and_the_consequence`）だけで、`configure_backup_database` の飛ばす枝（main.rs:823-829）を通る試験は `crates/installer`・`tools/release`・`.github` に無い（`grep -rn skipped_notice` の結果）。`deep.md` Q15 は「IF の Scenario を足す。コードは変えない」とし、Q14 と違い試験の Task を書いていない。Scenario を足すと印の付く試験が要る
- Q14（D52 の飛んだ間を 2 日 → 1 日）は要件に触れず、`deep.md` の「当初案を覆したもの（第 4 回）」に D52・D50・D53・Scenario・Task が名指しされている。ST30 の完了の判定（stories.json:728）の「PC を 2 日を超えて止めた後」は D18・D23（仮）の境目で、Q14 は変えない（`deep.md` Q14 の 2 行目）

## 未確認

- ★ の「失敗にすると前の版へ戻り、以後どの更新も通らない」: design D56・review/code.md R25 の推論で、Windows で確かめた記録を見つけていない
- K1 の、標準の利用者が別の管理者の資格で UAC を通したときに `whoami` が管理者の名前を返すこと: Windows の既知の振る舞いとして書いた。この repo の試験では確かめていない。本人の PC がその使い方かも分からない
- 例外の PC で、準備が一部だけ整っている形（役割はあるが `summarize_wal` の塊が無い、など）のときの振る舞い: `configure_backup_database` は飛ばすので部分のまま残るが、サーバ側でどう倒れるか（毎回完全に落ちるか）は読んでいない

## 触らなくてよいと判断したもの（理由つき）

- ★ の「毎日の失敗は状態に残る」: 役割が無いと `pg_basebackup` が通らず（`crates/server/src/backup/run.rs:1506-1527`、合言葉が無ければ `PGPASSWORD` を渡さない）、`DbCopyFailed`（:1142-1143）が `status.last_failure` に入る（:753-763）。述べたとおり
- ★ の「初めてのインストールには当たらない」: DB を作る回は `run_psql` で役割を作り（`crates/installer/src/main.rs:2951-2958`）、対応表を通らない。述べたとおり（入れ直しは K2）
- ★ の「更新は警告を出して続け」: 飛ばす枝は警告を標準エラーに出して `Ok(())` を返す（main.rs:823-829）。上がった窓は終わる前に Enter を待つ（:3695-3699）ので警告は読める
- `docs/collector-contract.md:509`・`openspec/specs/desktop-collection/spec.md:167`: 「送ってから消すと、消す前にバックアップへ入る」—— 例外の PC では入らないだけで、除外の判定を送る前に置く理由は変わらない
- `docs/handoff/ST23.md:142`・`docs/handoff/ST33.md:8`・`docs/handoff/ST31.md:9`: 増分に残った写しの扱い・書き出しの読み方・費用の試算で、例外の PC では対象が減るだけ
- `docs/production-prep.md:74`: 「取れることではなく戻せることを 1 回確かめる」の縦串は例外の PC を前提にしない
- `docs/stories/INDEX.md:114` の訂正（2026-11-27）: 役割と設定をインストーラが作る理由（管理者の合言葉を保存しない）は改訂で変わらない
- 語の揺れ: ★ の「写しの役割」と change の spec の「写しを取る役割」は同じもの（`ashiato_backup`）を指し、名前を変えた概念ではない
