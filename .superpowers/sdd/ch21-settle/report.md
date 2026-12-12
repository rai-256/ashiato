# CH21 settle report

- R1: `tools/tsukau/public-title.sh --self-test` rc=0。ホーム表現・手元の実行結果の印・IPv6 を含む題を伏せる。
- R2: 手で呼ぶ席にだけ `adb` が残る条件を文書と携帯の案内に明記した。確認バッチの席だけが `phone.sh` を使う。
- R3: 候補の手動処置を testing.md と候補がある段落に記載。 `tools/tsukau/verify-batch.sh --self-test` rc=0。
- R4: 依頼の対応を処置 #338、`seat_hide` #337 に訂正した。
- R5: CIDR 全体が私用・CGNAT・リンクローカル・私設網と重なる場合を落とし、広い CIDR の自己試験を追加。 `tools/tsukau/env-hook.sh --self-test` rc=0。

- R6: 前回の候補について、件数と ID を伏せた題として手順書へ再掲するようにした。 `tools/tsukau/verify-batch.sh --self-test` rc=0。
- R7: 準備の上限で、無限待ちする子台本へ TERM が届くことを自己試験で観測するようにした。 `tools/tsukau/verify-batch.sh --self-test` rc=0。
- R8: Sandbox の残りを調べる `wsb list` を Windows 側の cwd から呼び、WindowsApps の fallback も使うようにした。 `tools/tsukau/verify-batch.sh --self-test` rc=0。
- R9: 画面だけでなく API `/healthz` も ready 前に必須とし、API 不健康時の自己試験を追加した。 `tools/tsukau/env-hook.sh --self-test` rc=0。
- R10: tsukau 以外の有効な外向き Allow 規則を全て無効化し、残存時は失敗するようにした。 `tools/tsukau/env-hook.sh --self-test` rc=0。

- `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` rc=0。
- `python3 scripts/review_triage.py . ch21-trial-use-before-verify --no-verdict` は R1〜R5 を通過した。この回の対象外である R6〜R14 が未処置として残る。

- R11: `tools/verify-prep.sh` の外側 timeout に cleanup 用 600 秒の余白を追加した。`bash -n tools/verify-prep.sh` rc=0。
- R12: `wsb start` 出力に id が無い場合、start 前後の list 差分が 1 件だけであることを要求した。競合する Sandbox を模した自己試験を追加した。
- R13: `pc/wrap.ps1` が例外前の出力を Tee-Object で保持し、wrap-error を追記するようにした。
- R14: `pc.sh` の PowerShell 引数を共有ファイル経由に変更し、空白・メタ文字を command line で解釈させないようにした。
- `tools/tsukau/env-hook.sh --self-test` と `tools/tsukau/verify-batch.sh --self-test` を quiet-run で起動した。実行環境の 30 秒コマンド待機上限により完走結果は取得できなかったため、最終判定は re-review に委ねる。`bash -n tools/verify-prep.sh tools/tsukau/env-hook.sh tools/tsukau/pc.sh` rc=0、`git diff --check` rc=0。
# settle（2026-12-12）

- R13: `wrap.ps1` を `ForEach-Object` による逐次捕捉へ替え、throw 前の出力を保持するようにした。
- R15〜R20: 上限と Scenario 正典、前回候補の公開表現、題の伏せ方、携帯の案内、PC 引数の振る舞い検査を修正した。
- 検証: `tools/tsukau/public-title.sh --self-test`、`tools/tsukau/verify-batch.sh --self-test`、`tools/tsukau/env-hook.sh --self-test` は完走。`python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` は `scenarios: OK`。

- R21: `tools/verify-prep.sh` の外側 timeout を新しい session の先頭に移し、上限で `verify-batch.sh` と内側 timeout の子の両方に TERM が届くようにした。`tools/tsukau/verify-batch.sh --self-test` rc=0（90 秒）。
- R22: 圧縮末尾とラベル直後を含む IPv6 を伏せる正規表現に直し、3 つの漏洩例を自己試験に追加した。`tools/tsukau/public-title.sh --self-test` rc=0（22 秒）。
- R23: 手で呼ぶ席の端末操作もその回を名指す `phone.sh` のみとする記述に CH21.md と testing.md を統一した。`tools/tsukau/env-hook.sh --self-test` rc=0（77 秒）。

- R20: 偽の `wsb` のログを引数ごとのファイルへ分け、空白・`;`・`$` を含む 3 引数が `cmp` で完全一致する自己試験に替えた。`wrap.ps1` の逐次捕捉・catch のエラー記録・実行文に `Tee-Object -Variable` が無い契約も検査する。`tools/tsukau/env-hook.sh --self-test` rc=0（76 秒）。
- 検証: `scripts/verify-run 13.1` は sandbox 内で `/dev/kvm` により 2 本が BLOCKED_INFRA となった後、sandbox 外で再実行して rc=0（203 秒）。

- R24: `public-title.sh` の IPv6 判定から圧縮形を必須にする先読みを外し、展開形も伏せるようにした。3 つの再現例はすべて `（題は手元の結果に）` となることを確認した。`tools/tsukau/public-title.sh --self-test` rc=0（23 秒）。

- R11: 外側の準備上限を 9,960 秒（内側 9,360 秒 + cleanup 600 秒）にし、自己試験で余白を確認した。
- R21: Python の監督役が batch の新しい process group へ TERM を渡し、内側 `timeout --foreground` を同じ group に残した。前面の内側 timeout を待たず 2 秒の上限で片付く自己試験を追加した。
- R25: 圧縮 IPv6 と 3 区切り以上の展開 IPv6 は伏せ、`12:34:56` は残す判定と自己試験を追加した。
- 検証: `scripts/verify-run 5.1` rc=0（sandbox 外で 90 秒）。`tools/tsukau/public-title.sh --self-test` rc=0（20 秒）。

- R26: 外側の準備上限 9,960 秒（内側 9,360 秒 + cleanup 600 秒）を spec、Task 5.1、Scenario 名で統一した。`python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` rc=0。
- R27: Python 監督役は TERM 後に子の cleanup を待ち、猶予を越えたら batch の process group を KILL して回収する。監督役が外側の KILL で死ぬ場合も親終了連動で batch を終了する。TERM を無視する内側 timeout を使う縮小自己試験は rc=0、7 秒で完走した。
- 検証: `scripts/verify-run 5.1` は sandbox 内で self-test が `/dev/kvm` により BLOCKED_INFRA、再実行の sandbox 外の証跡は取得できなかった。`bash -n tools/verify-prep.sh` と Scenario 突合は rc=0。

# settle（2026-12-12 re-review 6 の後）

- R15: spec.md:379 の Requirement を「`Container: allow outbound` を含め `tsukau` の組のほかの有効な外向き許可の規則を全部切る・印は `outbound-allow=off`・断る理由に `Container: allow outbound` と `outbound-allow=off`」に、Scenario（:432-434）の GIVEN/THEN を同じ印と理由に直した。design.md:83（D6）も `outbound-allow=off` に揃えた。`tools/tsukau/env-hook.sh` の断る理由 2 か所に `Container: allow outbound` を足し、偽の台本で断る試験（pc14）にこの Scenario の印を付け直して、理由に両方の語があることを確かめるようにした。`tools/tsukau/env-hook.sh --self-test` rc=0（69 秒。pc14 の OK 行に両方の語）。`python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → `scenarios: OK`。
- R28: 再現した（上限 2 秒・猶予 20 秒・`sleep 100` の子で rc=0 elapsed=22）。`stop_child` は最初の信号でだけ group に TERM を送り期限を残して戻る。主処理は `child.wait(timeout=0.2)` の繰り返しで待ち、期限を過ぎたら group を KILL して回収する。直した後: 同じ再現で elapsed=2、TERM を無視する子は猶予 15 秒の後に KILL されて elapsed=17、監督役に TERM を直に送ると rc=143 で 0 秒。自己試験に prep2b（上限 2・猶予 20・`sleep 100`、elapsed<=8）を足し、HEAD の verify-prep.sh では `NG: TERM で終わる子は、外側の KILL を待たずに片付く` で落ち、直した版で `verify-batch --self-test: ok` を確かめた。
- 検証: `scripts/verify-run 5.1` PASS（self-test 67 秒・`bash -n`・印の数）。`python3 scripts/review_triage.py . ch21-trial-use-before-verify --no-verdict` → `triage: OK`。

# settle（2026-12-12 re-review 7 の後）

- R29: 再現した（監督役の TERM を KILL に替えても prep2・prep2b は ok）。`tools/tsukau/verify-batch.sh` の test_prep に prep2c（上限 2・猶予 20、batch と内側の timeout の子がそれぞれ TERM の trap で印を書く）を足し、`batch-term` と `inner-term` の両方と rc=0 を確かめる。`tools/tsukau/verify-batch.sh --self-test` → `verify-batch --self-test: ok`（64 秒）。`killpg(..., SIGTERM)` を SIGKILL に替えた verify-prep.sh では prep2c の 2 つが NG で `--self-test: 失敗`（その後 verify-prep.sh は元に戻した。`git status` で変更は verify-batch.sh だけ）。

# settle（2026-12-12 final review の後。R30〜R39）

- R31: A（loss: exported）として escalated。deep.md に「settle（final review の後）」Q-S1 を (未回答) で足し、`deep-questions-r2.json` と `docs/briefs/CH21-deep-r2.html`（`ask_wizard.py` rc=0。止める 1）を作った。
- R32: 再現（`check_scenarios.py` が env-hook.sh に警告 4 件。R20 の 2 件と同じ形の 2 件）。4 か所の `# Scenario:` を `# 試験（spec の Scenario ではない）:` にした。直した後 env-hook.sh の警告 0 件・`scenarios: OK`。印の数は 69（Task 9 の下限 59）。
- R33: verify-batch.sh:537 の組み立てを `timeout --foreground` にした。
- R34: design.md:110・172・217 の前・391、tasks.md の Global Constraints を直した。docs/briefs/CH21-issue.md は `issue_body.py CH21` で作り直した（git の無視する生成物）。
- R35: build-pc.sh。rsync の除外（.gitignore・.claude/settings.local.json・.superpowers）と --delete-excluded（.git は P で守る）。同じ rsync を手元で空の置き場へ走らせ、.superpowers・docs/briefs が写らず、写し側の .git/x が残ることを確かめた。flock の錠、背景で待って上限と信号で Windows 側を taskkill /T、RUSTFLAGS を空に。
- R36: public-title.sh。直す前の版で `a\rb` の 2 行が 3 行、`TOKEN=inline-secret-value # 注` の値が素通しになることを再現。read_titles 1 つに、作業ツリーを一時の置き場の下に、行内の注釈を除く。`public-title.sh --self-test` → 14 件 OK（新しい 2 件を含む）。
- R37: verify-batch.sh の (1)〜(8)。`verify-batch.sh --self-test` → ok。(3)(4) の直しを外した版では `NG: 落ちた確かめ直しの段落は「確かめ直した」を付けない`・`NG: 範囲を決められない回の目録の範囲は空` で落ちることを確かめ、元に戻した（cmp で一致）。
- R38: env-hook.sh の (1)〜(10)。`env-hook.sh --self-test` → 79 件 OK（新しい試験: 起動待ちの残り・目録の全体・木が無い片付け・powershell.exe が落ちる・box.ns の名前空間が違う PID）。
- R39: pc.sh の wsb exec に timeout、install-server.ps1 のインストーラを Start-Process + WaitForExit(600 秒) + taskkill /T に（Windows の PowerShell で findstr・ping を代わりに当て、rc=1 / rc=0 と出力の写し、2 秒で killed を確かめた）、encoding の行を消した、wsb_bin を tools/tsukau/wsb-bin.sh 1 つに（PATH=/usr/bin:/bin でも %LOCALAPPDATA% から wsb.exe を出した）。pw.txt は反証（中身はこの回だけの乱数で、すぐ消す。効かない umask を外してコメントに）。
- commit: a75bf39f6（コード）。
- R30: `scripts/verify-run 8.1` を a75bf39f6 で走らせ FAIL（塞ぐ確かめ・インストールは通過、収集アプリの起動で UNAVAILABLE。collector.out が空 = ExistingLogin の exec で wrap.ps1 が起きていない）。原因は connect 後の決め打ち 5 秒のうちに利用者のセッションができていないこと。env-hook.sh に session.ps1 で待つ仕掛けを足した（fa3e51465）。本物の Sandbox で session.ps1 → session=ready を確かめ、`scripts/verify-run 8.1` → PASS（fa3e51465）。
- 検証（fa3e51465）: `scripts/verify-run 13.1` PASS（check_scenarios・自己試験 3 本・tsukau.py check）、`scripts/verify-run 5.1` PASS、`scripts/verify-run 9.1` PASS。
- commit: a75bf39f6（R32〜R39 のコード）、fa3e51465（R30 のセッションを待つ直し）、この commit（処置・deep.md の Q-S1・deep-questions-r2.json・証跡）。
