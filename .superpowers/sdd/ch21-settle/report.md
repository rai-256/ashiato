# CH21 の処置の fix report（settle が追記する）

## settle（code-verify 第 4 回・/code-review の後。R73〜R76。2026-12-18）

### R75 —— fixed 8.1
- `tools/tsukau/pc/start-collector.ps1`: 起こす側（CH37 D8 の `launch_collector`）の終わりを最長 90 秒待ち、rc≠0 なら throw。rc=0 を「起動の結果を受け取った」として受け、5 秒後に CommandLine に `--collect` を持つ `ashiato-collector-windows.exe` が 1 つ以上あることを `Get-CimInstance Win32_Process` で見る。起こした直後に `$p.Handle` を持ち、終わった後も ExitCode を読めるようにした（commit b80a119e5）
- 走らせたもの: `scripts/verify-run 8.1`（b80a119e5。本物の Windows Sandbox）→ `[evidence] 8.1 PASS rc=0 639s`、probe は tail4/tail6/lan/ll=blocked・ext=reach。evidence.jsonl に記録。ログ `.superpowers/sdd/logs/20261218-004559-evidence-8.1-0-67e90f-vsol0unue.log`（冒頭の `fatal: bad object 34eff1a…` は evidence の前段の git の出力で、結果には効いていない）
- design の Risks に「main の取り込みで PC の相手が依る製品が変わったら 8.1 を走らせ直す」を 1 行足した

### R76 —— fixed 5.1
- `tools/verify-prep.sh` の席の部分: `timeout --foreground … python3 - … >"$seat_out" <<'PY' &` で後ろに起こし、TERM・INT・HUP の trap で `kill -<sig> $seat_pid`（timeout → 監督役 → 席の session）。`wait` は trap で戻るので `kill -0` の間 wait し直す。信号を受けたら「呼べなかった」の段落を書いてから `exit 128+sig`
- 自己試験 prep9（tools/tsukau/verify-batch.sh）: 上限 60 秒・猶予 20 秒で終わらない偽の席を起こし、準備の subshell の PID だけへ TERM。席の trap が走る・10 秒以内に終わる・席のプロセスが残らない・呼べなかった段落、を見る
- 再現: 直す前の版（`git show HEAD:tools/verify-prep.sh`、38ffa4974 の版と同じ）を置いて `--self-test` → prep9 の 3 件が NG（片付けが走らない・席のプロセスが残る・段落が無い）
- mutant: trap 3 行を消す → 同じ 3 件が NG

### R74 —— fixed 15.1
- 自己試験の `run_part` は準備の部分の標準出力と標準エラーを `$d/prep.out` に残す。prep4（切）と prep5（入）で `verify-batch.on` とホームのパスが無いことを見る
- mutant: `seat_sig=""; echo "switch: $seat_sw"` を足す → 2 件が NG

### R73 —— escalated（deep.md Q-S3・`deep-questions-r4.json`・`docs/briefs/CH21-deep-r4.html`）
- kind=premise。「PR がスイッチを入れられない」は ashiato2 の木の中のどの確かめでも守れない（木のコードが確かめより前にホストで動き、`verify-prep.sh` 自体も変えられる）。主張を狭めるか harness2 に依頼するかを本人に返した。spec の括弧の主張は答えまで元のまま
- 守る向きで閉じられる部分だけ直した: ホームのスイッチが symlink なら切（`[[ ! -f "$seat_sw" || -L "$seat_sw" ]]`）。spec の Requirement に「symlink でない」、Scenario「ホームのスイッチが確認バッチの木の中のファイルを指す symlink なら、切ったままとして扱う」、自己試験 prep8。design D41 の形の行と Risks に 1 行
- 再現: 直す前の版で prep8 の 2 件が NG。mutant（`-L` を外す）でも同じ 2 件が NG

### 全体
- `tools/tsukau/verify-batch.sh --self-test` → rc=0（68 秒・171 行。`.superpowers/sdd/logs/20261218-010002-vb.log`）
- `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → `scenarios: OK`（verify-batch.sh の印に warn 無し）
- `python3 scripts/review_triage.py . ch21-trial-use-before-verify --no-verdict` → `triage: OK`
- 走らせていないもの: `env-hook.sh --self-test`（env-hook.sh は変えていない）。本物の確認バッチから外へ TERM を送る試し（自己試験の prep9 で代えた）。group への killpg の形の試験（trap で同じ道に入る。`--foreground` で timeout も同じ group に残る）

## settle（code-verify 第 5 回・security-review・/code-review の後。R77〜R82。2026-12-18）

コードの直しは 649c04243（tools/verify-prep.sh・tools/tsukau/verify-batch.sh・tools/tsukau/env-hook.sh・tools/emulator-start.sh・tools/tsukau/pc.sh・design・spec）。

### R77 —— fixed 5.1
- prep2 の偽の席の内側の bash が `inner.pid` に自分の PID を書き、準備が戻った後（最大 2 秒）その PID が生きていないことを check する
- `verify-prep.sh` の PDEATHSIG の注釈を「止めるのは直の子だけ。外から KILL されたら session の孫は残りうる」と書き直した。design の Risks に 1 行（受け入れる残り）
- mutant m1（`:197` の猶予に `+ 100000`）: 新しい check「TERM を無視する席の孫も、上限の後に session ごと KILL されて残らない」だけが NG（`verify-batch.sh --self-test` rc=1・NG 1 件）

### R78 —— fixed 5.1
- `run_part` が rc を `$d/prep.rc` に書き、挟んだ部分の後に `echo after >after`。prep9 で rc=143 と `after` が無いことを見る
- mutant m2（`exit $((128 + seat_sig))` の行を `:`）: 新しい check「止められた準備は 128+TERM で終わり、挟んだ部分の先へ進まない」だけが NG

### R79 —— fixed 15.1
- スイッチは通常のファイルで symlink でなく、`realpath -e` の実体のパスが `$(realpath -e "$HOME")/.local/state/ashiato2/tsukau/verify-batch.on` と一致するときだけ入
- 自己試験 prep8b（置き場のフォルダを木の `tools/tsukau` への symlink にし、木に通常のファイル）。spec の文に「途中のフォルダの symlink でも入らない」、design D41（仮）に実体のパスの照合と prep8b
- mutant m3（直す前の判定に戻す）: prep8b の 2 件が NG

### R80 —— fixed D22
- 箱は `setsid "$UNSHARE" …`、エミュレータは `emu_start` の `EMU_OWN_SESSION=1`（tools/emulator-start.sh）で up と別の session
- 自己試験 ph13: up を session の頭で起こし、ready の後に group へ TERM → 1 秒 → KILL（tsukau.py の kill_group と同じ）。箱とエミュレータが生きていて up と別の sid・その後の down が logcat -d → emu kill・`phone-logs/logcat.txt` があり・両方残らない・rc=0
- mutant m4（setsid と EMU_OWN_SESSION を外す）: ph13 の 2 件が NG

### R81 —— fixed D3
- down の collect-logs は `TSUKAU_PC_EXEC_LIMIT_S`（既定 120 秒。テストは `TSUKAU_TEST_PC_DOWN_LOG_S`）で打ち切る。pc.sh は `TSUKAU_PC_EXEC_LIMIT_S` を `TSUKAU_TEST_PC_EXEC_LIMIT_S` より先に読む
- 自己試験 dn4: 偽の wsb の exec が 60 秒戻らない形で、上限 2 秒で打ち切り、`stop --id sb-1` が呼ばれ、20 秒以内に終わり、`NOT-COPIED.txt` がある
- mutant m6（上限を外す）: dn4 が NG

### R82 —— fixed D39
- `emu_start` は `EMU_RECORD` があれば起こした直後に `<値>.start` → `<値>.pid` を書く。env-hook.sh の up は `EMU_RECORD="$STATE/emu"`
- 自己試験 ph14: 起動を終えない偽の端末で、emu.pid が置かれた後に up の group を止めて down。emu.start があり、down の後にエミュレータが生きていない、rc=0
- mutant m5（emu.start を起動の待ちの後に書く）: ph14 が NG。この mutant は偽のエミュレータ（`sleep 600`）を残したので PID を名指して止め、ph13・ph14 の後に落ちた回も残さない後始末を足した

### 全体
- `tools/tsukau/verify-batch.sh --self-test` → rc=0（2 分 10 秒）
- `tools/tsukau/env-hook.sh --self-test` → rc=0（後始末を足した後にもう一度。NG 0）
- `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → `scenarios: OK`（warn は web/src/__tests__/satellites.test.tsx の 1 件だけで CH21 と関係しない）
- mutant は `/tmp/ch21-settle/m1〜m6` に tools/ を写して 1 つずつ走らせた
- `scripts/verify-run 10.1`（649c04243。本物のエミュレータで 3 回）: 1 回目 FAIL（回 1 で「切る前に届かない 45/45 回・既定のネットワーク 100」の UNAVAILABLE。R62 と同じ型。socat のログにつながりの記録なし。同じ PC で別の Story の AVD `ashiato-api35` のエミュレータが動いていた）→ 直さずに 2 回目 PASS（rc=0・1350 秒）。ログ `.superpowers/sdd/logs/20261218-100649-evidence-10.1-0-d24467-v_mjkzx27.log`（FAIL）・`20261218-101851-evidence-10.1-0-d24467-v9hztt0tt.log`（PASS）。片付けの後に `ashiato-tsukau-api35` のエミュレータと箱は残っていない
- 走らせていないもの: 本物の Sandbox の 8.1（R81 で変えたのは down の写しの上限だけ）。本物の tsukau.py の席の後の `kill_group` → down の経路（自己試験 ph13 で代えた。real-check-android は up と down を直に呼ぶ）。1 回目の FAIL が R80 の setsid と関係ないことは、同じ commit で 2 回目が 3/3 通ったことでしか見ていない

## settle（re-review 17 の後）: R66・R83

- 変えたもの: `openspec/changes/ch21-trial-use-before-verify/tasks.md` の 14.1 だけ。72748da11 が足した頭の `検証:` 行と `絞った検証:` の注釈行を消し、末尾の元の `検証:` 行から ` / \`python3 scripts/evidence.py check … --story\` rc=0` の 1 節を消した。ほかのコマンドの字面は元の行のまま（証跡の照合の字面を変えない）
- 頭の行を残さなかった理由: 1 本目の `bash -c '…"'` の後ろに閉じの backtick が無く、`evidence.declared()` が 3 本のうち 1 本しか拾っていなかった（HEAD の版で確認: `['bash -c \'out="$(tools/tsukau/env-hook.sh real-check-android)']`）
- 確かめ:
  - `evidence.declared()`（14.1）→ 3 本（real-check-android の Scenario の grep・`tools/tsukau/env-hook.sh --self-test`・premises の 7 行）。`focused()` → `[]`
  - `grep -n "evidence.py check.*--story" tasks.md` → :301 の手順の文（merge gate の説明）だけで、`検証:` 行には無い
  - `python3 scripts/evidence.py check openspec/changes/ch21-trial-use-before-verify --story` → `[OK] 証跡（Story, …）`
  - `python3 scripts/evidence.py check … --task 14` → `[FAIL]`: 3 本とも PASS が d720202 のコードに対するもので古い（649c04243 で env-hook.sh を変えた後に 14.1 を走らせ直していない）。この回は tasks.md しか変えていないので走らせ直していない（本物のエミュレータで 20 分余り）。Task gate の取り直しはグラフに任せる

## settle（final review の後）: R84〜R87

### R84 —— fixed D3
- tools/tsukau/env-hook.sh: up が `wsb connect` を起こした直後に `connect.start`、一時の口（listen_wsl の python と listen.ps1 の powershell）を起こした直後に `listener.<pid>.start` を書く。`close_listeners` と `down_pc` の connect の kill は `pid_is_ours` を通ったときだけ
- 自己試験 dn5（starttime の合わない生きた sleep を connect.pid と listeners.pids の 1 本目に、合う sleep を 2 本目に置く）・dn6（合う sleep を connect.pid に置く）。check「starttime が合わない connect と一時の口の PID は止めず、合うものだけを止める」
- mutant m7（照合を外す。/tmp/ch21-settle/m7 に tools/ を写した）: この check だけが NG

### R85 —— fixed D22
- tools/tsukau/env-hook.sh: 箱は `exec -a ashiato-tsukau-box sleep infinity`。本物の `setsid unshare --user --map-root-user --net bash -c 'exec -a ashiato-tsukau-box sleep 20'` で、ps の args が印で始まり snap の awk が `box:<pid>` を出すことを確かめた（その後そのプロセスを PID で止めた）
- tools/tsukau/verify-batch.sh: `snap` が印のプロセスを `box:<pid>` として数える。偽の ps に `FAKE_LEAVE_BOX` の行と印の無い `sleep infinity` の行を足した。自己試験 s16c「携帯の箱だけが残った段落」
- mutant m8（snap から box を外す）: s16c だけが NG

### R86 —— fixed tasks.md
- Global Constraints の一覧に `tools/emulator-start.sh`（D39・R59・R80・R82）を足し、ci.yml の行に `timeout-minutes: 60`（R50・R60）を足した。`git diff ab25d0f --stat` の製品以外のファイルと照らした。`[x]` と検証の行は変えていない

### R87 —— fixed 15.1
- docs/testing.md §4.7「入れ方」と tools/verify-prep.sh の注釈に、途中のフォルダが正当な symlink でも切になることを足した。判定のコードは変えていない

### 走らせたもの（HEAD の作業ツリー）
- `scripts/quiet-run vb -- tools/tsukau/verify-batch.sh --self-test` → rc=0（82 秒。.superpowers/sdd/logs/20261218-112049-vb.log）
- `scripts/quiet-run eh -- tools/tsukau/env-hook.sh --self-test` → rc=0（.superpowers/sdd/logs/20261218-112213-eh.log）
- `tools/test-android-emulator.sh` → rc=0、`tools/tsukau/public-title.sh --self-test` → rc=0
- `python3 scripts/review_triage.py . ch21-trial-use-before-verify --no-verdict` → triage: OK
- shellcheck はこの PC に無く走らせていない。本物の Sandbox（8.1）とエミュレータ（10.1）はこの回は走らせていない（変えたのは PID の照合・箱の argv[0]・snap の数え方・文書）

## settle（R88〜R90）

### R88（fixed D22）
- 直す前の再現: `snap` の awk を `/ashiato-tsukau-box|sleep infinity|-avd/` に広げた mutant で `tools/tsukau/verify-batch.sh --self-test` → rc=0。env-hook.sh の箱を `exec sleep infinity` に戻した mutant で `tools/tsukau/env-hook.sh --self-test` → rc=0（指摘どおり）
- 変えたもの: tools/tsukau/verify-batch.sh —— 偽の ps に `FAKE_LEAVE_OTHER`（打ち切りの後にだけ `4246 sleep infinity` と `4247 … -avd ashiato-api35 -port 5556` を出す）を足し、s16b がそれを使う（check 名「ほかの AVD のエミュレータと印の無い sleep infinity は残りに数えない」）。s16c の注釈を直した。tools/tsukau/env-hook.sh —— ph13 に「箱のプロセスの args は ashiato-tsukau-box で始まる」の check
- 直した後の mutant: awk の mutant → verify-batch `--self-test` rc=1（`NG: ほかの AVD のエミュレータと印の無い sleep infinity は残りに数えない`）。`exec -a` を外す mutant → env-hook `--self-test` rc=1（`NG 箱のプロセスの args は ashiato-tsukau-box で始まる`）

### R89（fixed D3）
- 直す前の再現: up の `proc_start … >` 3 か所（listener.$pid.start・listener.$lpid.start・connect.start）を消した mutant で env-hook `--self-test` → rc=0（指摘どおり）
- 変えたもの: tools/tsukau/env-hook.sh —— pc3（PC の up が通る回）の直後に `starts_ok3` の check「up は connect.start と、一時の口ごとの listener.<pid>.start（WSL 側と Windows 側の 2 つ以上）を書き、確かめの後に一時の口は 1 つも生きていない」
- 直した後の mutant: 同じ 3 か所を消す → rc=1（`NG up は connect.start と、…`）

### R90（fixed D22）
- 変えたもの: specs/verify-environment/spec.md の「片付けに残りがあるとみなす」の列挙に箱（印 `ashiato-tsukau-box`）を足した。design.md D22 に「箱の印」の項を足した
- `openspec validate ch21-trial-use-before-verify --strict` → valid

### 走らせたもの（直した木）
- `tools/tsukau/verify-batch.sh --self-test` → rc=0（`verify-batch --self-test: ok`）
- `tools/tsukau/env-hook.sh --self-test` → rc=0（`env-hook.sh --self-test: 通った`。新しい 2 つの check が OK）
- shellcheck はこの PC に無く走らせていない。本物の Sandbox（8.1）とエミュレータ（10.1）は走らせていない（変えたのは試験と文書だけで、製品側の台本の振る舞いは変えていない）
