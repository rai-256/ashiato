# ST31 の処置の fix report（settle が追記する）

## settle（R104〜R115）

### R104（fixed 16.1）
- `crates/installer/src/offsite.rs` に `enter_decision(key_json, default_sets, chosen_sets, key)` を足した。控えの指紋を読む → 既定と選んだ置き場から組の指紋を集める → 選んだ置き場のフォルダが無ければ「見えない」とみなす → `enter_allowed`、までを 1 つの関数にした。`main.rs` の `offsite-key enter` はこれを `?` で呼ぶ。`Err` なら引き継ぎを置く前に返る
- 試験（TempDir。印は純粋な関数の試験からこちらへ移した）:
  - `st31_key_enter_from_places_accepts_when_the_chosen_folder_is_missing`（Scenario「選んだ置き場が見えないときは…」）
  - `st31_key_enter_from_places_rejects_a_paper_matching_no_set`（Scenario「組の指紋を読めて…断る」）
- 壊して確かめた（作業ツリーで一時に変え、戻した）: `enter_decision` の `chosen_unseen = true` を `false` にすると、`st31_key_enter_from_places_accepts_when_the_chosen_folder_is_missing` が落ちた（`test result: FAILED. 1 passed; 1 failed`）
- 残り: `main.rs` 側に残ったのは `enter_decision(...)?` の 1 行だけ。ここで判定を握りつぶす形は、この階層の試験では拾わない（Windows の通しも、控えと違う紙の手順は足していない）

### R105（fixed 16.2）
- 原因（コードを読んで出した推論）: 3 段目の起動の最初の見直しで、送り手は 2 段目の失敗（`repo_mismatch`、1 時間を過ぎている）を試し直し、その時点で最新の完全（12-06）を送りにいく。この送りの途中で 02:00 の回が完全（12-13）を取ると、送りは `has_newer_full` で 12-13 へ移り、`last_sent` を 12-13 にする。その後、回の知らせが錠を待ってから同じ 12-13 をもう一度送る
  - 試験は `sent_on("2026-12-13")` の直後にスナップショットを数える。2 回目の送りの区切りが既に入っていれば数が合わない（code-verify が見た 5 つ）
  - CPU を絞って試し直しが遅れると、12-06 を送り切ってから 12-13 を送ることになり、120 秒を越えうる（code-verify が見た「入れ直した後の送りが来ない」）
- 直し（試験）: 3 段目は起動の後、まず試し直しの送り（`sent_on("2026-12-06")`）を待ってから回へ進め、`snapshots + 1` → `snapshots + 2` と数える。正しい紙で元の保管庫へ戻ることを、起き直した直後の試し直しでも確かめる形になった。`until` の時間切れの文に送りの状態（`status.json` の中身）を出す（code-verify の提案）
- 製品のコードは変えていない（試し直しが新しい完全へ移った後に、回の知らせが同じ組をもう一度送ることは残る。重複の除去で上げる量は小さく、写しが 1 つ増えるだけ）
- 走らせた: 下の「走らせた検証」

### R106（fixed D25）
- spec distribution の 11 行目と design D25 の 2. に「見えている組のどれかと打ち込んだ紙が合うときは、確かめられなかったことを示さない」を足し、実装（`chosen_unseen && !matches_a_set`）と字面を合わせた。`openspec validate --strict` は valid

### R107（fixed D29 仮）
- `docs/install.md` の `repo_missing` の段の後に、`repo_mismatch` の段を足した。意味・確かめ方（紙の指紋と状態 API の鍵の指紋を比べる）・戻し方（保管庫を作った紙で `offsite-key enter`。`offsite-repo new` や `--replace` で作り直さない）を書いた。`docs/backup-restore.md` の紙の節からそこを指す
- 仮の決定として design に D29（仮）を足し、`provisional.py add … --source review/code.md#R107` で台帳に載せた。`provisional-review.md` は書いていない（グラフが書く）

### R108（fixed 5.1）
- `restic.rs` の `output_until` に時間の上限を足した。越えたら子を打ち切って `TimedOut` を返し、`reason=restic_timeout` を warn に出す。呼び手は `SendFailed` に写すので、送りは `failing`（`send_failed`）になり、1 時間後に試し直す
- 上限（D の決定にはせず、定数の doc に理由を書いた）:
  - `QUICK_LIMIT` 30 分: `unlock`・`snapshots`・`cat config`・`stats`・`init`・`forget`
  - `LONG_LIMIT` 24 時間: `backup`・`check`・`prune`。量に比例する操作で、区切り 2 GiB は昼の上限 1024 KiB/s でも約 34 分
- 試験の組み立てでは thread ごとの差し込み（`restic::test_hooks::set_limit`）で上限を短くできる
- 試験:
  - `st31_restic_child_is_killed_when_it_exceeds_the_time_limit`: `sleep 30` の子が 300 ms で `TimedOut`
  - `st31_send_restic_that_never_answers_is_failing_and_retried`: 返事をしない restic で送りが `failing`・`send_failed` になり、`sending` が消え、`retry_after = now + 1h`
- 残り: restic がなぜ止まったかは分けていない（R108 の根拠のまま）

### R109（fixed 14.1）
- `crates/server/src/backup/mod.rs` に `offsite_sender_config` を足した。送り手の組の置き場を、いま組を書く置き場（`config.current_place()`。選んだ置き場が読めればそこ、外れていれば既定）から始める
- 送り手は `spawn_blocking` の中で作る。置き場の確かめと、前の一時の写しを消すことを worker の外で行う
- 成果物の `run.rs:319`（既定の置き場を `sets_dir` に入れる所）は変えていない。起動の後に置き場を読み直す所で直した
- 試験 `st31_offsite_sender_starts_from_the_readable_chosen_place`（DB つき）: 選んでいない間は既定、選んだ置き場が読めればそこ、フォルダを消すと既定

### R110（fixed 7.1）
- `send_latest` は、送れる完全が無い（無い・どれも今の鍵で読めない）とき `ResticError(SendFailed)`（文脈「送れる完全の組が無い」）を返す。`attempt` は `reason="sent"` を出さず、`failing`・`send_failed`・1 時間後の試し直しにする。spec data-durability の「ほか → `send_failed`」の種類の中
- 試験 `st31_send_without_a_usable_full_is_not_recorded_as_sent`: 増分だけの置き場で完全の知らせを受け、`failing`・`send_failed`、`last_sent` なし、`retry_after = now + 1h`

### R111（fixed 5.2）
- `target.rs` に `pinned_repository_with` と `pin_private` を足した。名前を 1 回だけ引き、全部が私設網なら、`http` は確かめた番地（IPv6 は `[...]`）を書いた URL を restic に渡す。`Restic::command` はこの URL を `-r` に渡す
- `https` は名前のまま渡す。証明書の名前の確かめが、名前の持ち主でない番地への接続を断る。パスワードは TLS の握手の後にだけ出る。番地を書くと証明書と合わず、送れない
- 番地で書いた URL もそのまま渡す
- 控え（`offsite/state.json` の `url`）は設定の URL のままで、比べ方は変えていない
- 試験 `st31_target_http_repository_is_pinned_to_the_checked_address`: 許す網を文書用の範囲（198.51.100.0/24・2001:db8:1::/48）にし、1 回目に許す網の番地、2 回目に 203.0.113.5 を答える名前解決で、2 回目を使わずに確かめた番地を書いた URL を返す。外の番地は `None`、IPv6 とポートの省略、番地の URL・https はそのまま

### R112（fixed 6.1）
- `run.rs` の 3 か所を `blocking(...)` の中へ移した
  - 前の完全の `encryption.json` を読む所（`previous_full_fingerprint`）
  - 親の組の `encryption.json` の `is_file`
  - `run_to` の `encrypt_key_missing` の状態の読み書き
- 試験は足していない（worker を止めないことを観測する試験は無い）。振る舞いが変わらないことは、`st31_` 全体と `st31_local_enc_flow_` が通ることで見た

### R113（fixed 6.1）
- `run.rs` に `staging_estimate(kind, db, set_estimate)` を足した。完全は DB の大きさ、増分は組の見込み（前の増分の 2 倍、無ければ DB）にした。暗号化する回の `state_estimate` はこれを使う
- 試験 `st31_local_enc_flow_incremental_staging_estimate_is_the_incremental_size`: DB 40 GiB・前の増分 0.5 GiB・同じドライブで、余白を除く空き 25 GiB の回が入る（前は 41 GiB を求めて入らなかった）

### R114（fixed 13.1）
- `offsite::new_key(typed)` を足した。試験の組み立ての打ち込みの差し込み（`ASHIATO_SETUP_TEST_KEY`）があれば、`offsite-key new` はその鍵を作った鍵とみなす（示した鍵をそのまま打ち直す形）。配る組み立ては `test_hook!` が `None` なので、今までどおり乱数
- `install-check.sh` の差し替えの鍵を、Crockford の字だけの `ZYXWVTSRQPNMKJHGFEDCBA9876543210` にした
- 試験 `st31_key_new_uses_the_typed_test_key_as_the_generated_key`: 差し込みの鍵を使い打ち直しが合う。差し込みが無い・読めないときは乱数。差し替えの鍵は `parse` が通り、前の鍵は通らない
- Windows の通しは走らせていない（PR の CI の `install-windows` が見る）

### R115（fixed 7.1）
- `SenderConfig` に `local_encryption_requested`（設定の `ASHIATO_BACKUP_ENCRYPT`）を足した。`Sender::new` は、前の状態が `encrypt_key_missing` で、鍵が無く、**まだ暗号化を求めているとき**だけそれを持ち越す。切った後は `configuration_status()` に戻る
- 試験 `st31_send_key_missing_is_not_kept_after_local_encryption_is_turned_off`: 求めている間は `encrypt_key_missing`、切った後は `not_configured`

### 走らせた検証（この回。最後の木で）
- `cargo test -p ashiato-server st31_`（rest-server つき。`tools/st31-offsite-env.sh up/down`）: `test result: ok. 165 passed; 0 failed`（前の 158 + この回の 7 本）。R105 の試験の直しと fmt より前の木
- `cargo test -p ashiato-server --lib st31_key_reenter_`（R105 を直した後）を 5 回: 通常 3 回（49.4・46.7・42.8 秒）、`taskset -c 0` で 2 回（43.2・47.3 秒）。5 回とも `1 passed`
- 11.1 と同じ形（rest-server つき）の `cargo test --workspace`: rc=0。server の lib は `3021 passed; 0 failed; 4 ignored`（672 秒）、installer は `209 passed` と `25 passed`。ログは `.superpowers/sdd/logs/20261218-115733-ws.log`
- `cargo test -p ashiato-setup`: `209 passed`・`25 passed`
- `cargo clippy --workspace --all-targets -- -D warnings` rc=0、`--target x86_64-pc-windows-gnu` も rc=0
- `cargo fmt --all -- --check` rc=0、`openspec validate st31-offsite-encrypted-copy --strict` valid
- `check_scenarios.py` OK、`install-check.sh --self-test` 0、`--check-coverage openspec/changes/st31-offsite-encrypted-copy` 0（122 Scenario）、`check-offsite.sh` 0、`check-log-private.sh` 0
- `provisional.py check` は D28・D29 の確かめが無いことで rc=1。`provisional-review.md` はグラフの `provisional_review` が書くもので、この席は書かない
- 走らせていないもの: Windows の実機と CI の `install-windows`（R114 の直しは本物の Windows では通していない）
- commit の前の検査（手元の網の番地を入れない）に合わせ、R111・R110・R115 の試験の番地を文書用の範囲と名前に替えた（振る舞いは同じ）。替えた後に `st31_target_`（11 passed）・`st31_send_without_a_usable`（1）・`st31_send_key_missing`（1）、`cargo fmt --check`、server の clippy を走らせ直して通った

## settle（R116〜R118。final review の後）

### R116 — fixed 7.1
- `crates/server/src/offsite/sender.rs` `send_set`: 保管庫の識別を確かめた後に `snapshots` を 1 回読み、この組の `set=<名前>` と `full` を持つスナップショットがあれば、空きの見込み・組を解く写し（materialize）・区切りと全体の送りを飛ばし、区切りの外し（forget）・確かめ（check）・保持・状態だけをやり直す。空きの見込みと materialize は、この判断の後へ移した（私設網の確かめは前のまま先）。区切りの `existing` は同じ `snapshots` の結果から作る。最後の一時の写しの消去は、写しがあるときだけ
- 試験 `st31_send_retry_after_a_failed_check_does_not_send_the_full_again`（rest-server つき）: `check` だけ終了コード 1 を返す包みで、送り → 1 時間後の試し直し。全体の送り 1 回・区切りの送り直し無し・`check` 2 回・`full` 1 つを確かめる
- ガードを `if !already_full || true` に替えると落ち（`sender.rs:2093` で panicked）、戻すと通ることを確かめた

### R117 — fixed D30 仮
1. `send_latest_available`: 移る先の新しい完全が無ければ `send_failed` を返す（`Ok(())` で `sent` と記録しない）。試験 `st31_send_set_gone_without_a_newer_full_is_not_recorded_as_sent`（組を選んだ後に組のフォルダを消して `send_set`）。`Ok(())` に戻すと落ちることを確かめた
2. `crates/server/src/offsite/restic.rs`: `run_with_paths` の打ち切りの失敗を `unfinished_failure(kind, failure)` で決める（NotFound → unreachable、TimedOut の check → verify_failed・prune → prune_failed、ほかは send_failed）。試験 `st31_restic_timed_out_check_and_prune_keep_their_failure_kind`。上限（30 分・24 時間）と番地の固定（http は確かめた先頭の番地・https は名前のまま）を design.md D30（仮）に反転条件つきで書き、`provisional.py add … --id D30 --source review/code.md#R117` で台帳に載せた（`provisional-review.md` は書いていない。`provisional.py check` は D28〜D30 の別の席の確かめが無いことで rc=1。グラフの provisional_review が書く）
3. `docs/install.md` の `repo_mismatch` の段: 指紋を比べても正しい紙は見分けられない（控えは保管庫を作った鍵でない）と書き、紙を 1 枚ずつ `offsite-key enter` で入れて次の送り（最長 1 時間後）の結果を状態 API で見る手順に替えた。design.md D29（仮）の「確かめ方」も合わせた

### R118 — escalated
- kind=premise で、`review_triage.py` は premise を fixed で閉じさせない（人間に返す）。Q10（状態の API とログだけ）は CH39 の異常の一覧ができる前の答えなので、前提が変わったものとして deep.md 第 8 回 Q21・`deep-questions-r8.json`・`docs/briefs/ST31-deep-r8.html`（`ask_wizard.py` rc=0。止める 1）で問う。推奨は「ST31 では足さず、後の change で足す」
- R118 の `loss` は enum の外の文だったので（triage の FAIL）、deep.md Q19 と同じ読みで `uncaptured —— ` を前に足した。reviewer の文はそのまま残した。`成果物`・`根拠` は変えていない

### 走らせたもの
- `cargo test -p ashiato-server st31_`（rest-server つき。`tools/st31-offsite-env.sh up`）: `test result: ok. 168 passed; 0 failed`（前の 165 本 + この回の 3 本）。ログは `.superpowers/sdd/logs/20261218-125000-st31all.log`
- `cargo clippy -p ashiato-server --all-targets -- -D warnings`: rc=0。`cargo fmt --all -- --check`: rc=0
- `python3 scripts/review_triage.py . st31-offsite-encrypted-copy --no-verdict`: `triage: OK`
- workspace 全体の `cargo test` はこの回は走らせていない

## settle（答えの後の見直し。深掘り第 8 回 Q21 の後）

### R118 — escalated（答えに沿って処置の文を書き直した）
- deep.md Q21 の答え: 推奨と同じ「ST31 では足さず（Q10 のまま状態の API とログ）、後の change で足す」
- 答えは既に `design.md` の Non-Goals（22 行目）に写っている（commit e450c53ef。`spec --answers Q21` の段）。コードは変えない（`server_alert*` に `offsite` を足さない）
- `review/code.md` R118 の `処置:` を、答えと写した先を引く文に書き直した。loss（uncaptured）があるので `review_triage.py` は escalated 以外で閉じさせない —— 動詞は escalated のまま。`成果物`・`根拠` は変えていない
- コードを変えていないので、テストは走らせていない
- `python3 scripts/review_triage.py . st31-offsite-encrypted-copy --no-verdict`: `triage: OK`（rc=0）

## settle（R119・R120。5 回目の final review の後）

### R119 — fixed 7.1
- `crates/server/src/offsite/sender.rs` `send_set`: 全体の送りが `gone_while_sending` と `sent_or_removed` を通り終えた後に `record_full_sent` で `offsite/full-sent`（`<組名> seq=<n>`。一時のファイルから rename）を書く。書けなければ警告だけ（印が無ければ試し直しは送り直すだけで安全側）
- 送りを飛ばすのは、保管庫にこの組（組名と `seq`）の `full` があり、かつ `full_sent_recorded` が真のときだけ。印が無いのに `full` があれば、`forget_ids` でその `full` を外してから区切りと全体を送る
- 試験 `st31_send_retry_after_a_failed_removal_does_not_count_an_unreadable_full`（rest-server つき）: `--tag full` の `backup` は本物を走らせてから終了コード 3、最初の `forget` だけ終了コード 1 の包み。1 回目 Err・外しが落ちた印あり → 1 時間後の試し直しが Err、`last_failure=source_unreadable`、`last_sent` 無し、全体の送り 2 回、保管庫の `full` 0 本
- ガードを `!this_full.is_empty() || true` に替えると `sender.rs:2229`（試し直しが Err であること）で落ち、戻すと通ることを確かめた
- 区切りの扱いは変えていない（理由は code.md の処置）

### R120 — fixed 7.1
1. 飛ばしの根拠と送り直す前に外す `full` を、組名と `seq` の両方で絞った（印も同じ）
2. `Interrupted` の種類は直さない（停止は確かめ・保持の失敗でない。理由は code.md の処置）

### 走らせたもの
- `cargo test -p ashiato-server st31_`（rest-server つき）: `test result: ok. 169 passed; 0 failed`（ログ `.superpowers/sdd/logs/20261218-172734-ct.log`）
- `cargo clippy -p ashiato-server --all-targets -- -D warnings` rc=0、`--target x86_64-pc-windows-gnu` rc=0、`cargo fmt --all -- --check` rc=0、`check_scenarios.py` OK
- 走らせていないもの: `cargo test --workspace`、本物の Windows
