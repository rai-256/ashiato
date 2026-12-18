# ST64 の処置の fix report（settle が追記する）

## settle（re-review 4 の後。code-verify 2 回目・security-review・/code-review の R30〜R42）

この回は 2 つの commit で直した。`6e6c1fc02`（R33〜R35・R37・R38・R40〜R42）と、その後の commit（R31・R32・R36 の直しと R30・R39 の処置）。

### R30（直しの報告が見出し 1 行だけ。処置は rejected: report.md は追跡外で commit できない）
- この節がその報告。R ごとに、変えたもの・走らせた試験の名前・その出力を書く（前の回の report.md は見出しだけだった）

### R31（CI `install-windows` の段 10 が「鍵を信じられない」で断られる）
- 原因（確かめた）: 失敗した run 50074181082 の試験の鍵（成果物 `package-windows-test-label-keys` を落として `openssl pkey … | tail -c 32 | base64` で読んだ）は `package-windows-test-new` が `+/8p8coaIBbM/CyfkukB6r3Dcmb1b1yBdQZrkZwVHqI=`。同じ台本の段 10 が通った前の run 50054938881 の鍵は `n6ntPmwL+iwRInn2U9V5xmDGikjcMIXc/fz+NxyESbA=`。Git Bash（MSYS）は、先頭の記号を飛ばして `/` から始まる環境変数の値を道とみなして書き換えてから Windows の実行ファイルへ渡すので、`+/…` の鍵はインストーラに届かない。台本もインストーラもこの 2 つの run の間で変わっていない
- 変えたもの: `tools/release/test-label-env.sh` の `use_test_label_key_for` が鍵を 16 進 64 文字で渡す（記号を含まないので書き換えに当たらない）。`crates/build-stamp/src/lib.rs` の `decode_label_test_public_key` が 16 進も受け取る（base64 も今までどおり。Rust の試験と録画は base64 のまま）。`tools/release/label-guard-install.sh` の段 10 は、中断させる install が守りで断られたら印の確かめより前に「中断させる install が署名ファイルの守りで断られた（試験の鍵が渡っていない）」で落ちる
- 走らせたもの: `cargo test -p ashiato-build-stamp st64_label` → `st64_label_test_key_accepts_hex_and_base64 ... ok`（失敗した run の鍵そのものを 16 進と base64 の両方で読む）。`tools/release/test-label-env.sh --self-test` rc=0（新しい段「試験の公開鍵は 16 進で渡す」）。base64 に戻す変異を入れると同じ self-test が rc=1、戻して rc=0。`tools/release/label-guard-install.sh --self-test` rc=0（新しい場合: 偽のインストーラが中断の install でだけ鍵を失うと、その理由の文で落ちることを見る）。`install-check.sh`・`soak-install.sh`・`update-apply-install.sh`・`owner-migration-rehearsal.sh`・`backup-install.sh` の `--self-test` も rc=0
- 見ていない: Windows の実地（CI の `install-windows`）。push はグラフが持つ

### R32（CI `owner-migration-windows` が原本の受け取りで 503）
- 原因（0.1.0 の木 `de49710d1` を読んで確かめた）: 0.1.0 のサーバは原本の置き場を状態の置き場の下の `media` に決める（`service.rs` の `installed_default_directories`）が、置き場そのものは作らない（`media.rs` の `put_inner`「置き場そのものは作らない（無ければここで落ちる）」）。0.1.0 のインストーラも作らない（`git grep media de49710d1 -- crates/installer/src` は 0 件）。入れた直後の 0.1.0 に原本を積むと `.incoming` を作れず 503 `storage_unavailable` になる
- 変えたもの: `tools/release/owner-migration-rehearsal.sh` に `prepare_old_media_dir` を足し、原本を積む前に `C:/ProgramData/ashiato/media` を作る。状態の置き場は継承を切ってサーバの書きと本人の読みだけを持つので、作る間だけ管理者にその置き場自身への書き（継承しない `(F)`）を足し、作った後に外す。media は継承でサーバの書きと本人の読みを持つ
- 走らせたもの: `tools/release/owner-migration-rehearsal.sh --self-test` rc=0（偽の HTTP の経路は置き場を作らない）
- 見ていない: Windows の実地（CI の `owner-migration-windows`）

### R33（台本の keystore の合言葉が字面）
- 変えたもの: `tools/android-st64-reinstall.sh` の使い捨ての keystore の合言葉を `openssl rand -hex 16` で実行のたびに作る
- 走らせたもの: `bash -c 'set -a; . ./.env; set +a; ./tools/check-db-secret.sh'` → 直す前は `NG tools/android-st64-reinstall.sh:104` rc=1、直した後 rc=0。`tools/android-st64-reinstall.sh --self-test` rc=0

### R34（時計の遅れた携帯・位置の無い端末の出口）
- 変えたもの: `docs/owner-migration.md` §4 に段 3（ただの `まだ` が 15 分変わらず、位置の届いた時刻は新しいのに今からの分が 10 を越える → 時計の遅れ。消さずに時計を直し、開き直して待つ）を足し、`判定できない` の段に位置の行が無いとき（位置の権限・位置の収集を確かめる）を足した。`tools/check-owner-migration-doc.sh` が両方をアンインストールより前に要求し、`--self-test` が欠けた手順書を落とす
- 走らせたもの: `tools/check-owner-migration-doc.sh` rc=0、`--self-test` rc=0

### R35（vite 7.3.7 の勧告）
- 変えたもの: `cd web && npm update vite --package-lock-only` で `web/package-lock.json` の vite を 7.3.8 へ（`package.json` の `^7.1.0` の中）。design に D27（仮）
- 走らせたもの: `tools/check-vulns.sh` → 直す前は `npm vite 7.3.7 GHSA-p4f5-76q4-ffq7` rc=1、直した後 rc=0。`npm ci` の後 `npm run build` rc=0、`npx vitest run` → `Test Files 66 passed (66)`・`Tests 599 passed (599)`

### R36（13.1 のエミュレータの予行が rc=1）
- 原因の見立て: 携帯は 5 分ごとに束をまとめて送る（Sender.kt の「送信は 5 分ごと」）。`wait_drained` は読み直した記録が 90 秒届かなければ送り切ったとみなしていたので、送りの合間を送り切りと取り違え、位置がアプリの利用の後ろに詰まったまま測りの窓が始まった（code-verify の 2 回のログで、`wait_drained` の後もアプリの利用の送りが続き、位置の送りが無い）
- 変えたもの: `tools/android-st64-reinstall.sh` の `wait_drained` は、読み直した記録が送りの 1 周期を越えて（既定 360 秒）届かないことで送り切ったとみなす（判定を純粋な `judge_drained` に切り出した）。抜けた時刻と待った秒数をログに出す
- 走らせたもの: `tools/android-st64-reinstall.sh --self-test` rc=0（送りの合間の 90 秒・240 秒を送り切りとしない場合を足した）。`scripts/verify-run 13.1` → 3 本とも PASS（エミュレータの予行は rc=0・2759 秒。全文 `.superpowers/sdd/logs/20261218-114506-evidence-13.1-0-890d9e-vr8w8dtc0.log`）。予行の出力: `== 送り切った: 03:14:58Z（読み直した記録が 380 秒届いていない。待った 1140 秒）`・`== last-received: 追いついた`・`位置間隔_ms=60000`・`送信間隔_ms=181000`・`== Scenario: 鍵の違う版は、上書きでは入らない`・`== last-received: 別の端末の識別子で追いついた`・`== 入れ直した後: 写真類=2 アプリ利用=20689 同じ内容の組=0`。1 回目の送り切りまで 1140 秒かかった（読み直しの送りは 90 秒の判定を何度も越えて続いていた）ことが見立てと合う

### R37（控えの値に NUL があると束全体が 500）
- 変えたもの: `crates/server/src/rejected_item.rs` の `text_for_row` が控えに書く `device_id`・`logical_source` の NUL を U+FFFD に置き換える（4 つのエンドポイントの `track` が共通に通る）。直す途中で、NUL を持つ `logical_source` は ST03 からある登録簿の問い合わせ（`lib.rs` の `ingest.source_lookup`）でも 500 になることが分かった（一時の試験で、NUL の `logical_source` だけの束が 500、NUL の `device_id` だけの束は控えの直しで 400）。D20 の「1 件の失敗で束を落とさない」に沿って、NUL を持つ名前は問い合わせずに `unknown_source` で断る。控えを書けない DB の失敗は今までどおり 500（spec の Scenario「控えを書けなければ、要求全体を 500 で返し…」・D22（仮））
- 走らせたもの: `cargo test -p ashiato-server st64_rejected_` → `test result: ok. 20 passed; 0 failed`。新しい `st64_rejected_nul_in_device_values_does_not_fail_the_batch`（正しい 1 件・NUL の `logical_source`・NUL の `device_id` の束が 500 にならず、正しい 1 件を受け付け、控えは U+FFFD で 2 行。生存信号でも同じ）

### R38（定期起動が守りで毎回落ちる）
- 変えたもの: `crates/collector-windows/src/main.rs` で、定期起動の「何もしない」（D11。収集も送信も始めない）を守りより先に見る。`guard_official_startup` は開発版では何も読まずに返り、台本・置き場を読めないときは落とさず先へ渡す（続く `Config::from_launch` が同じ読みで落ち、収集を始める前に終わる）。`tools/release/label-embed-check.sh` は守りの確かめを `--scheduled` から `update-check off` に替えた（一度も収集していない置き場の定期起動は守りより前に終わるため）
- 走らせたもの: `cargo test -p ashiato-collector-windows --test st64_label_guard` → `test result: ok. 11 passed`。新しい `st64_guard_never_collected_scheduled_start_stays_quiet`（署名ファイルが無くても終了コード 0・`unlabeled_build` を出さず・置き場を作らない）。定期起動で守りを見ていた既存の試験は、一度収集した置き場（`last-seen.txt`）にしてから見る形に直した。`tools/release/label-embed-check.sh --self-test` rc=0。Windows 向け clippy（`-p ashiato-setup -p ashiato-collector-windows --target x86_64-pc-windows-gnu --all-targets -- -D warnings`）rc=0

### R39（中断した更新の再開より前の守り）
- rejected。守りを再開より前に掛けるのは spec:105・Scenario（spec:167）・design D5 の表が決めたこと。出口は断る文言が名指しする署名ファイルを置くことと、守りを掛けない `rollback`（code.md の処置に file:line）

### R40（初めてのインストールの後、プログラムの置き場に署名ファイルが無い）
- 変えたもの: `crates/installer/src/main.rs` の `verify_install_label` は、確かめない初めてのインストール（正式版の系統が何も入っていない PC）でも、横かダウンロードに通る署名ファイルがあればそれを返し、入れ終えた後にプログラムの置き場へ並べる（無い・通らないときは今までどおり何も置かずに進む）。判定は `install_guard::places_label_on_fresh_install`。`tools/release/update-check-install.sh` は試験の署名ファイルを手で `$PROGRAM` へ写すのをやめ、初めてのインストールの後に置かれていることを確かめる
- 走らせたもの: `cargo test -p ashiato-setup st64_` → `st64_guard_fresh_install_places_a_passing_signature ... ok`・`17 passed`。`tools/release/update-check-install.sh --self-test` rc=0
- 見ていない: Windows の実地（CI の `install-windows` の更新係の段）

### R41（`last-received` の出力が cp932 の窓で化ける）
- 再現: `python3 -c` で `{"kind":"status","status":"まだ"}\n` の UTF-8 を cp932 として厳密に読むと `縺ｾ縺…` になり、読みが通ってしまう（`追いついた` 単体は通らないが、`まだ` は通る）
- 変えたもの: `crates/installer/src/main.rs` の `last-received` の出力を `console::decode_tail_output`（Rust の子の UTF-8 を先に見る）で読む。`console.rs` の Windows の試験 `st64_last_received_line_is_kept_on_932` が、その行を 932 で読んで変わらないこと、値の読み（コード頁を先に見る）では化けることを固定する
- 走らせたもの: Windows 向け clippy（上と同じ）rc=0。Windows の試験そのものは Linux では走らない

### R42（恒久の拒否の後も前の控えが残る）
- 変えたもの: `rejected_item.rs` の `track` / `track_in_tx` は、記録を携帯が捨てる理由（6 つ）で拒否したとき、控えない代わりに同じ記録（同じ内容の鍵）の前の控えを消す。生存信号などほかのエンドポイントは今までどおり控える
- 走らせたもの: `cargo test -p ashiato-server st64_rejected_` の中の新しい `st64_rejected_permanent_rejection_clears_earlier_record`（6 つの理由それぞれで、`unknown_source` の控えが消える。生存信号は残る）ok

### 全体
- `scripts/verify-run 14.1` → 3 本とも PASS（`check_scenarios.py` は `scenarios: OK`。fmt・workspace の clippy（`-D warnings`）・`cargo test --workspace` は rc=0、3991 passed・0 failed、1135 秒。検査 7 本も rc=0）。最初の 1 回は、足した build-stamp の試験の `format!` の集め方を clippy が咎めて rc=101 になったので、`fold` と `write!` に直して走らせ直した
- `python3 scripts/review_triage.py . st64-unlabeled-guard-and-owner-migration --no-verdict` → `triage: OK`

## settle（R43〜R46。final review 3 回目の指摘）

### R43（R41 の試験がどこでも走らない）
- 再現: `.github/workflows/ci.yml` の Windows の `ashiato-setup` の試験の step は `cargo test -p ashiato-setup ch14_` だけで、`st64_last_received_line_is_kept_on_932`（`#[cfg(windows)]`）は名前の絞りで外れていた。2 つ目の assert（`まだ` の行を値の読みで読むと化ける）は、`だ` の UTF-8 の末尾 0xA0 を cp932 の厳密な読みが通すかに依る（Python の cp932 は通すが、Windows の表は確かめていない）
- 変えたもの: `package-windows` の job に、`ch14_` の step の次（最初の `package.sh windows` より前）へ `cargo test -p ashiato-setup st64_last_received_line` を下限 1 本の `-- --list` つきで足した。試験は、5 つの判定の値の行が 932 で変わらないことを見て、化ける例は 0xA0 を含まない `ま`（E3 81 BE → `縺ｾ`。cp932 の表で決まった並び）にして、化けた後の値を等号で固定した
- 走らせたもの: `cargo clippy --target x86_64-pc-windows-gnu -p ashiato-setup -p ashiato-collector-windows --all-targets -- -D warnings` rc=0（コンパイルまで）。`tools/check-ci*.sh` 全部 rc=0。`python3 -c` で `{"kind":"status","status":"ま"}\n` の UTF-8 を cp932 で読むと `{"kind":"status","status":"縺ｾ"}\n`
- 見ていない: 試験そのものの実行（Windows の CI の `package-windows` で走る）

### R44（時計が進む前の古い位置が残る携帯は `まだ` になり、手順書に出口が無い）
- 再現（サーバの試験で）: 30 分前の位置と半年先の位置の両方がある端末は、判定が `まだ`、位置の行の今からの分が `先` になる（新しい試験 `st64_last_received_old_and_future_positions_not_caught_up_and_saki`）
- 変えたもの: `docs/owner-migration.md` の「4. 携帯を移す」に、判定が `まだ` のまま変わらず位置の行が `先` のときの段（4）を足した（消さない・時計を直す・強制停止して開き直す・時刻を控え直す・`追いついた` まで待つ・表の 5 分の目安は使えない）。後ろの段は 1 つずつ繰り下げた。`tools/check-owner-migration-doc.sh` がその段（アンインストールより前・`まだ`・`先`・消さない・時計・開き直し・待つ）を見て、`--self-test` に段の無い手順書と消さない旨の無い手順書を落とす例を足した。spec の手順書の Requirement に 1 文と Scenario 2 つ（サーバの判定と手順書）を足し、design に D28（仮）と反転条件を書いて台帳に載せた（`--follows Q9`）
- 走らせたもの: `cargo test -p ashiato-server st64_last_received` → 22 passed（新しい試験を含む）。`tools/check-owner-migration-doc.sh` rc=0・`--self-test` rc=0。`openspec validate --strict` valid。`HX_CHANGE=… check_scenarios.py` `scenarios: OK`

### R45（守りの doc コメントが R38 の後の順と逆・D6 の例外が書かれていない）
- 変えたもの: `crates/collector-windows/src/main.rs` の `guard_official_startup` の doc コメントを、定期起動の「何もしない」の判定（CH37 D11）の後・設定の読み込みと引数の振り分けの前、の順に直した。design に D29（仮）（何もしない定期起動は守りより先に終わる。本人が止めた・もう動いているときはログへ 1 行。反転条件つき）を書き、台帳に載せた
- 走らせたもの: Windows 向け clippy（上と同じ）rc=0

### R46（小さな残り）
- (1) `tools/release/owner-migration-rehearsal.sh` の `prepare_old_media_dir` は、管理者の書きを足す前に状態の置き場の ACL を `icacls /save` で控え、置き場を作った後に `icacls C:\ProgramData /restore` で戻す（`/remove:g` で 0.1.0 が付けていたかもしれない管理者の許可まで外さない）。`--self-test` rc=0。Windows の実地（CI の `owner-migration-windows`）は見ていない
- (2) F2: `tools/check-owner-migration-doc.sh` は、段の 1 行目でなく段の全文（次の番号つきの項目・空行・見出しの手前まで。`block_of`）を照らす。`--self-test` に、段を折り返した（続きを字下げした次の行へ送った）正しい手順書を通す例を足した。F3: 試験の名前を `st64_last_received_only_future_created_cannot_judge` にした（Scenario「…しか無ければ、判定できない」に合わせた）。F1（試験の直の INSERT）は届いた時刻を固定する理由（`core.event.ingest_time` は書き換えられない）が試験のコメントにあるので、そのまま
- (3) `tools/release/label-embed-check.sh` の `export` を `local -x` にした（子には渡り、`check_embedded` を出たら消える。`bash -c 'f(){ local -x A=1; bash -c "echo in:\$A"; }; f; echo "out:${A-unset}"'` → `in:1` `out:unset`）。`--self-test` rc=0
- 全体: `cargo fmt --all -- --check` rc=0、`cargo clippy -p ashiato-server -p ashiato-setup -p ashiato-collector-windows --all-targets -- -D warnings` rc=0

## settle（R47〜R49。final review 4 回目の指摘）

### R47（手順書の検査が、3 つの段のどれでも「携帯の時計を直す」を観測していない）
- 再現: 前の版の検査に、各段（§4 の 3・4・6）から「携帯の時計（設定の日付と時刻の自動設定）を直します。」を消した手順書を通すと、どれも rc=0 だった（reviewer の結果と同じ）
- 変えたもの: `tools/check-owner-migration-doc.sh` は、3 つの段とも、段を探す語と別の「時計…を直します」の文（`fix_clock='時計[^。]*を直します'`）を照らす。この形は探す語（`時計が遅れ`・`時計が進んでいます`）にも「時計を直した後も」「時計を直しても」にも当たらない。時計の遅れの段には前はこの照らしが無かったので足した。`--self-test` に、3 段それぞれからその文を消すと落ちる例を足した（消せたことを `cmp` で確かめる）
- 走らせたもの: 3 段それぞれから文を消した手順書 → `NG: 時計の遅れの段に、時計を直す旨が無い`／`NG: 時計の進みの段に、時計を直す旨が無い`／`NG: 判定できないときの段に、時計を直す旨が無い`（どれも rc=1）。`tools/check-owner-migration-doc.sh` rc=0、`--self-test` rc=0

### R48（`block_of` が探す語の行から読む）
- 再現: §4 の 3・4 を「携帯の時計が遅れています。」「携帯の時計が進んでいます。」の前で折り返した正しい手順書を、前の版（`git show HEAD:…`）に通すと `NG: 時計の遅れの段に、ただの まだ の判定が無い`（rc=1）
- 変えたもの: `block_of` は、渡された行から上へ、番号つきの項目の行か、空行・見出しの次の行まで戻ってから段を読む。読んだ行は字下げを外して 1 行につなぐ（折り返した文も 1 つの文として照らす。R47 の `fix_clock` が行をまたいでも当たる）。`--self-test` に、3 段とも探す語の前で折り返した正しい手順書を通す例を足した（3 行増えたことを確かめる）
- 走らせたもの: 同じ折り返しの手順書を新しい版に通すと `OK: owner-migration.md`。`--self-test` rc=0

### R49（小さな残り）
- (1) `crates/server/src/st64_tests.rs` のコメントを「手順書の §4 の 4」に直した（コメントだけ）
- (2) `docs/owner-migration.md` §4 の 4 を「判定がただの `まだ` のまま 15 分待っても変わらず」にし（§4 の 3 と同じ目安）、段の終わりに「時計を直して開き直した後も 15 分待って `まだ` のままなら、送れていない。消さずに位置の権限・位置の収集を確かめて直し、開き直してから待つ」を足した。検査は時計の進みの段で `[0-9]+ 分待` と `位置の権限` を照らす。`--self-test` に、この段から位置の権限を外すと落ちる例を足した。段に「携帯のアプリを消さず、」が 2 回出るようになったので、既存の `bad-ahead-erases` の置き換えを `g` にした（1 つ目だけ消すと 2 つ目で通ってしまうため）。design の D28（仮）に、この目安と出口を 1 文足した（判定・要件は変えない）
- (3) `tools/release/owner-migration-rehearsal.sh` の `prepare_old_media_dir` は、ACL の控えを予行の作業の置き場（`$work/old-state-acl`。呼び出し元の EXIT の trap が消す）に置く。`seed_server` から `$work` を渡す。途中で die しても控えは残らない
- 走らせたもの: `bash -n` rc=0、`scripts/quiet-run rehearsal -- tools/release/owner-migration-rehearsal.sh --self-test` ok（偽の模擬はこの関数を通らない。Windows の実地は CI の `owner-migration-windows` で見る。ここでは見ていない）。`cargo fmt -p ashiato-server --check` rc=0
