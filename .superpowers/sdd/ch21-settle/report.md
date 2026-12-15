# CH21 settle report

- R40: `scripts/verify-run 10.1` を sandbox 内で実行し、`/dev/kvm` 不可で `BLOCKED_INFRA` を記録した。sandbox 外の再実行も開始したが、この実行枠では PASS/FAIL の確定記録を得られなかったため、PASS を主張せず escalated とした。
- R41: `timeout --foreground` にして、戻らない偽の `wsb exec` が上限で rc=124 になる自己試験を加えた。
- R42: 非テスト環境変数の口を外し、ready の予算を `tsukau.json` から読み、インストーラの timeout 時も診断出力を消す前に返すようにした。
- R43: 空の `box.ns` を残さない原子的な記録へ変更した。
- R44: ExistingLogin が connect 直後には数秒間空で返る実測を premises と D4 に記録した。
- R45: Unicode の自己試験期待値を Python で作り、PC server port を共有化し、D22 の実引数と画面確認の再試行を整えた。

検証:

- `tools/tsukau/public-title.sh --self-test`: PASS（14 checks）
- `tools/tsukau/env-hook.sh --self-test`: 実行枠の終了までに後半ケースの完走結果を回収できず、完了判定には用いない。
- `scripts/verify-run 10.1`: BLOCKED_INFRA（sandbox 内では `/dev/kvm` を開けない）。

## settle（R46〜R55）

- R46: 引数ファイルの自己試験を通し番号の決め打ちから、偽の wsb が最後に書いたファイルを選ぶ形へ直した。
- R47: `timeout --foreground` の文字列ではなく、timeout 後に偽 wsb の PID が残らないことを自己試験で観測するようにした。
- R48 / R53 / R54: stack・box・emulator・socat の PID に `/proc` starttime を記録して一致しない PID へ信号を送らず、phone.sh は box の network namespace も照合するようにした。
- R49: 2026-12-12 と 12-15 の port 衝突の観測と再実行結果を premises.md に残した。
- R50: CI の rust job に 30 分の timeout を設定した。
- R51: 公開段落の候補 ID を `C[0-9]{1,4}` に限定し、その他を `C?` に丸める D38（仮）を追加した。
- R52: Sandbox の ID が確定できない場合にも start 前の一覧と started 印を残し、down は未知の新規 Sandbox を残りとして報告するようにした。
- R55: ExistingLogin の collector state path を共有へ渡し、System 側のログ収集が同じ path の collector.log を写すようにした。

検証:

- `tools/tsukau/env-hook.sh --self-test`: PASS（全自己試験の末尾 `env-hook.sh --self-test: 通った`）。
- `python3 scripts/review_triage.py . ch21-trial-use-before-verify --no-verdict`: PASS（`triage: OK`）。
- `bash -n tools/tsukau/env-hook.sh tools/tsukau/phone.sh tools/tsukau/verify-batch.sh tools/emulator-start.sh`: PASS。
- `tools/tsukau/verify-batch.sh --self-test`: 実行開始後、実行枠の 30 秒上限までのログでは prep の自己試験は PASS。完走結果は回収できず、PASS の根拠には用いない。

## settle（R47・R48・R56〜R58）

- R47: `setsid` で隔離した呼び出し中の偽 `wsb` が呼んだ側と同じ process group にいること、および group 停止後に残らないことを自己試験で観測した。`--foreground` を外すと PGID 比較が落ちる。
- R48: `box.ns` を読めない回は emulator/gradlew を呼ばず UNAVAILABLE になること、PC の `install-server.ps1` が共有された `pc/server-port.txt` を読むことを、偽の実行経路で確認した。
- R56: start 成功後に id と一覧差分を得られない回を、down が `sandbox:unknown` として rc≠0 で残すよう修正し、自己試験を追加した。
- R57: 不一致の `emu.start` を持つ生きた PID に down が信号を送らず、残りとして rc≠0 で返す自己試験を追加した。
- R58: `emu.start` が欠けた場合も PID を信用せず信号を送らないよう修正し、自己試験を追加した。

検証:

- `bash -n tools/tsukau/env-hook.sh tools/tsukau/pc.sh tools/emulator-start.sh`: PASS。
- `tools/tsukau/env-hook.sh --self-test`: PASS（92 秒、88 checks。ログ: `.superpowers/sdd/logs/20261215-215901-ch21-settle-selftest-2.log`）。

## settle（R59〜R63）

- R59: 共有の `emu_start` が PID starttime を `EMU_START` に記録するようにし、CH21 外の呼び手も `emu_stop_own` で自分のエミュレータを停止できるよう直した。設計判断は D39 に記録した。
- R60: rust CI job の上限を、直近の実測を収める 60 分に変更した。
- R61: `box.ns` を読む前に失敗した回も、PID と starttime が一致するときだけ箱を停止するよう直し、ph4b の自己試験に箱が残らない確認を足した。
- R62: 現行作業木で本物確認を取り直した。8.1 は `wsb` 不在で FAIL、10.1 は sandbox 内の `/dev/kvm` 不可で BLOCKED_INFRA。sandbox 外の 10.1 も開始したが、この実行枠では完了結果を回収できなかったため、PASS は主張しない。いずれも `evidence.jsonl` に追記済み。
- R63: 起動台本を止められない場合の明示的な診断と、Sandbox 共有ファイルから読む collector state path の `C:\Users\` 配下検証を追加した。

検証:

- `bash -n tools/emulator-start.sh tools/tsukau/env-hook.sh`: PASS。
- `tools/tsukau/env-hook.sh --self-test`: PASS（ph4b を含む。ログ: `.superpowers/sdd/logs/20261215-221712-ch21-settle-env-selftest.log`）。
- `env ASHIATO_TEST_ONLY=keep-cleanup tools/test-android-emulator.sh`: PASS（2 秒。ログ: `.superpowers/sdd/logs/20261215-221957-ch21-settle-emulator-cleanup.log`）。
- `scripts/verify-run 8.1`: FAIL（`wsb` が無い。ログ: `.superpowers/sdd/logs/20261215-222006-ch21-settle-verify-8-1.log`）。
- `scripts/verify-run 10.1`: BLOCKED_INFRA（sandbox 内で `/dev/kvm` を開けない。ログ: `.superpowers/sdd/logs/20261215-222041-ch21-settle-verify-10-1.log`）。

## settle（R62 の取り直し・R64・R65）

- R64: `emu_stop_own` が止めた後に `EMU_START` も空にした（9982e4304）。
- R65: R47 の試験で、残りの判定（`exalive`）を group への TERM の後・KILL の前に取り、残っていれば偽 wsb と group を KILL してから runner を待つ（9982e4304）。KILL の後に判定すると TERM が届かない回も通るので、判定は KILL の前に置いた。
- R62: この席は `/dev/kvm`（kvm group）と `wsb.exe`（WindowsApps）を使えるので、本物の確かめを取り直した。
  - 8.1: 9982e4304 で PASS（856 秒）。R55 の道を確かめに入れるため、`real-check-pc` に「down の後に `pc-logs/collector.log` が写っている」を足した（92bd5fd2e）。その HEAD で再び PASS（797 秒。ログ: `.superpowers/sdd/logs/20261215-225002-evidence-8.1-0-67e90f-v3o2wz4ef.log`）。
  - 10.1: 5e181dda4 で 3/3 回 PASS（799 秒）。続く 14.1 の `real-check-android` は回 3 が「切る前にホストの loopback の別名の宛先に届かない」の UNAVAILABLE で落ちた（2026-12-12 の回 1 と同じ型。置き場 `/tmp/ch21-rp.aighFW` に socat・エミュレータの異常は無かった）。起動の完了の後も端末の網が立つまで時間のかかる回があるので、切る前の待ちを 5 回から 45 回（2 秒ごと）に延ばし、落ちたときは既定のネットワークを出すようにした（d7202022f。spec の本文は変えていない）。
  - d7202022f で: 10.1（`real-check-android` 3/3 回・premises の 7 行）PASS、14.1 の `real-check-android`・`--self-test`・premises の 7 行（box.ns）PASS。
  - 残り（ハーネスの欠陥）: 14.1 の最後の `python3 scripts/evidence.py check … --story` は、5e181dda4 の回に記録された自分自身の FAIL を「最新の証跡」として読むので、他がすべて PASS でも落ち続ける（`evidence.py` の `problems` が自分のコマンドを除かない。harness2 9f05084ba437 で確認）。evidence.jsonl は追記だけなので、この枝では解けない。

検証:

- `tools/tsukau/env-hook.sh --self-test`: PASS（88 秒。R64・R65 の後と、待ちを延ばした後の 2 回）。
- `env ASHIATO_TEST_ONLY=keep-cleanup tools/test-android-emulator.sh`: PASS。
- `scripts/verify-run 8.1` / `10.1` / `14.1`: 上のとおり（evidence.jsonl に追記）。
# settle fix report（2026-12-16）

- R66: Task 14.1 が Story gate 自身の FAIL を循環して読む検証を完了証跡から外し、D40 に理由と残す直接検証を記録した。
- R67: 箱内の emulator / adb の `TMPDIR` を `<state>/tmp` に隔離し、down で消すようにした。
- R68: proposal の影響範囲を D39 の実装に一致させた。
- R69: 切る前の網の待機と adb timeout を ready timeout の残りで上限化した。
- テスト: `bash -n tools/tsukau/env-hook.sh` は rc=0。`scripts/quiet-run ch21-env-hook-self-test-r69 -- tools/tsukau/env-hook.sh --self-test` は実行環境の30秒上限で完走結果を取得できず（ログ: `.superpowers/sdd/logs/20261216-003707-ch21-env-hook-self-test-r69.log`）、次の判定席で再実行が必要。

## settle（R70〜R72）

- R70: 切る前の網の待ちの自己試験は、余白 30 秒を除いて 1〜2 秒が残る予算を使い、`toybox nc` が 1 回だけ呼ばれることを確認する形へ直した。`PHONE_NET_TRIES` は `TSUKAU_TEST_PHONE_NET_TRIES` で独立に上書きできる。
- R71: spec に無い 2 つのコメントを `Scenario:` 印から `自己試験:` に替えた。
- R72: R69 の未完走記録を置き換え、今回の自己試験完走結果を記録した。

検証:

- `bash -n tools/tsukau/env-hook.sh`: PASS。
- `scripts/quiet-run ch21-settle-r70-selftest-r3 -- tools/tsukau/env-hook.sh --self-test`: PASS（rc=0、170 秒、90 checks。ログ: `.superpowers/sdd/logs/20261216-005750-ch21-settle-r70-selftest-r3.log`）。
- `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify`: PASS（rc=0。CH21 の spec に無い Scenario 印は 0 件）。

## settle（R69 の直し直し。re-review 14 の NOT ADDRESSED）

- 自己試験の残り秒を、起動までの経過秒に左右されない形にした。`ready_left()`（tools/tsukau/env-hook.sh:35）を足し、`TSUKAU_TEST_ELAPSED` で経過秒を固定できるようにした。ph12 は `TSUKAU_TEST_READY_BUDGET=900 TSUKAU_TEST_ELAPSED=869` で、残りは常に 1 秒になる。前の予算 3 秒の形は 0 回になり、予算 35 秒の形は経過秒しだいで 0〜2 回になりうるので、どちらも使わない。
- `PHONE_NET_TRIES` は `TSUKAU_TEST_PHONE_NET_TRIES` で上書きでき、`PHONE_TRIES`（`TSUKAU_TEST_TRIES`）とは別に変えられる。偽の端末の試験では既定を 1 にした（ph11 が 45 回 × 2 秒を待たない）。ph12 だけ 45 を渡し、「1/45 回」を確かめる。

検証:

- `bash -n tools/tsukau/env-hook.sh`: PASS。
- `scripts/quiet-run ch21-settle-r69-selftest -- tools/tsukau/env-hook.sh --self-test`: PASS（rc=0、77 秒、90 行。`OK 切る前に届かない回は ready_timeout_s の残りが 1 秒なら 1 回で打ち切り…`。ログ: `.superpowers/sdd/logs/20261216-080029-ch21-settle-r69-selftest.log`）。
- mutant（試した後の `[ "$remaining" -gt 2 ] || break` を `true` に替えたもの）: rc=1。NG は ph12 の 1 行だけ（ログ: `.superpowers/sdd/logs/20261216-080150-ch21-settle-r69-mutant.log`）。確かめた後、元に戻した。
