# CH46 実装タスク — 本番相当の実行時試験（まっさらな Windows・本物の量・異常終了と再起動）

読む順: `deep.md`（Q1〜Q15）→ `premises.md` → `proposal.md` → `design.md` → `specs/runtime-tests/spec.md` → このファイル → `docs/changes/CH46.md`。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名に書かない）。

**着手の前提**: `requires: [CH21, CH44]`。下流の入口が CH21（Sandbox の部品と `tools/tsukau/build-pc.sh`）と CH44（更新係の直し）を取り込んでいること:
`python3 scripts/story_deps.py included CH46 CH21` と `python3 scripts/story_deps.py included CH46 CH44` が rc=0。main に入るのは待たない（design D3）。

**どこで走る検証か**:
- 作業箱の中: 自己試験（`--self-test`）・Linux の本物の DB とサーバの試験（`volume-pc.sh`）・workflow の形の検査
- 本人の PC（作業箱の host_only。`tools/workbox.json`。Task 4.1 で足す）: Windows Sandbox（`sandbox-install.sh`）・エミュレータ（`volume-android.sh`）・`gh` で CI の run を引く証跡（`evidence-run.sh`）。
  Sandbox の外では何も入れず止めない（spec の「入れる・止める試験は…断る」）
- Windows の CI の runner: 異常終了の試験。下流の途中は feat ブランチを push できないので、この change の木を一時の枝 `runtime-check/<名前>` に push して `runtime-nightly.yml` の `push` の起動で走らせ、
  run の URL を証跡にし、終わったら枝を消す（design D11・D12）。PR の CI での確かめは「人間の確認待ち」の 14.1
- 今の版のまっさらな Windows の zip は、CH21 の `tools/tsukau/build-pc.sh`（本人の PC の Windows 側で組む。最長 40 分）で組む。PR の CI の zip は下流の途中には無い

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** bash は `echo '== Scenario: …'`、Kotlin と Rust はコメント（`// Scenario: …`）。印の名前は spec の `#### Scenario:` と**一字一句合わせる**（`scripts/check_scenarios.py` が突き合わせる）
- **製品のコードを変えない**: `crates/*/src`（`*_tests.rs` を除く）・`collector-android/app/src/main`・`web/src`・`migrations` に触れない。試験に要る差し込みが製品のコードに無ければ、足さずに A として返す（design D9 の反転条件）
- **既にある試験の判定を変えない・減らさない**: `install-check.sh`・`soak-install.sh` は入口の守りの読み込み（design D4）だけを足す。`ci.yml` と `tools/android-emulator.sh` は `notClass` に 1 つ足す・`chain` の job に自己試験の 1 段を足すだけ。`runtime_windows.rs`・smoke の縦串・携帯の既存の計測試験は触れない
- **本番に触れない**: 本人の PC で、Sandbox の外の `C:\ProgramData\ashiato`・`C:\Program Files\ashiato`・サービス・動いている収集アプリに触れる命令を走らせない。強制終了は試験が起こしたプロセスの番号だけ（`taskkill /PID`。`/IM` を新しく書かない）
- **本番の記録を読まない**: 本番の写しに統計のスクリプトを当てるのは最後の Task 13 だけ（Task 1 と Task 12 のレビューが通った後。design D7）。それまでは D8 の仮の値で通す。
  統計のスクリプトの出力は数と統計を取った日の日付だけ。戻した写しの DB に psql などで直接つながない。**本番の写しで落ちたら直さずに止め、A として本人に返す**（直してよいのは偽の写しの自己試験で落ちたときだけ）
- **統計の数を repo に書かない**: repo に書くのは `tools/runtime-tests/volumes.env` の丸めた量（有効数字 2 桁）と統計の日付だけ。統計の JSON・ログ・ledger・PR 本文・commit の本文に、ソースごと・日ごとの数を書かない
- **戻した版は main に置かない**: 戻した木は `$TMPDIR` の `git worktree`。Windows の runner が要るときだけ一時の枝 `runtime-check/<名前>` に push し、証跡を取ったら枝を消す（design D2・D12）
- **名前**: スクリプトは `tools/runtime-tests/<名前>.sh`（`guard.sh`・`report.sh`・`xfail.sh`・`stats.sh`・`sandbox-install.sh`・`sandbox-prs.sh`・`volume-pc.sh`・`volume-android.sh`・`crash-restart.sh`・`check-workflow.sh`・`check-reverted.sh`・`evidence-run.sh`・`self-test-all.sh`）。
  終了コードは 0 = 通った・1 = 落ちた・2 = 走らなかった・3 = 本番の守りで断った（spec）。各スクリプトは `--self-test` を持つ
- **触ってよいのは** `tools/runtime-tests/**`・`tools/release/install-check.sh` と `tools/release/soak-install.sh`（入口の数行）・`tools/verify-prep.sh`・`tools/workbox.json`・`tools/android-emulator.sh`（`notClass` の 1 つ）・
  `.github/workflows/runtime-nightly.yml`・`.github/workflows/ci.yml`（`notClass` の 1 つと `chain` の 1 段）・`crates/collector-windows/examples/`・`collector-android/app/src/androidTest/`・`docs/testing.md`・`docs/changes/CH46.md`・`openspec/changes/ch46-production-like-runtime-tests/**`。
  CH21 の部品（`tools/tsukau/`）に口が足りなければ、引数を足す形でだけ触れる（design D5）
- **長いコマンドは `scripts/quiet-run`**（cargo・gradle・エミュレータ・Sandbox・手元の Windows の組み立て）

## Task 1: 量の統計のスクリプトと、仮の量（design D7・D8。【Q4】【Q5】【Q6】）

- [x] 1.1 `tools/runtime-tests/stats.sh <写しの置き場>` を書く。使い捨ての `postgres:17` のコンテナ（`tools/backup-roundtrip.sh` と同じ立て方。名前に `$$` を入れる）に写しを戻し、
  決まった SQL でソースごとの件数・1 件の本文の大きさの分布（中央値・95 パーセンタイル・最大）・1 日の件数の最大・1 日の本文の合計の大きさの最大と、統計を取った日の日付 1 つを出し、JSON を `~/.local/state/ashiato2/runtime-tests/stats-<日付>.json` に書く。
  psql は `-X -q -t -A -v VERBOSITY=sqlstate`、標準エラーは `$TMPDIR` の一時のファイルに受けて `^[0-9A-Z]{5}$` の行だけを拾い、読んだら消す。戻しの道具の出力も一時のファイルに受けて終了コードだけを使う。`trap` でコンテナと volume を通っても落ちても消す。
  `--self-test` は、文字列・位置・時刻を持つ偽の記録の写しを自分で作り（`tools/seed.sh` と同じ偽データの形）、(a) 出力の JSON・標準出力・標準エラーに偽の値・記録の日付が現れない、
  (b) 型の変換の失敗（本文に行の値が載るエラー）を起こす壊した写しで、段の名前と 5 文字の SQLSTATE だけが出てその値の文字列が出ずに rc≠0、(c) どちらの後もコンテナと volume が残らない、を確かめる。
  `--check-volumes <ファイル>` は `volumes.env` の各行が `<名前>=<有効数字 2 桁以内の整数>` か `STATS_DATE=YYYY-MM-DD` だけかを見る。
  Scenario: `統計のスクリプトは、数と日付だけを出す`・`集計が落ちると、段の名前とエラーの種類だけを出す`・`使い捨ての DB は、通っても落ちても消える`・`repo に書く量は、丸めた値と統計の日付だけ`
  検証: `scripts/quiet-run stats -- tools/runtime-tests/stats.sh --self-test` rc=0
- [x] 1.2 `tools/runtime-tests/volumes.env` を design D8 の仮の値で書く（`PC_BACKLOG_ROWS=14000`・`PC_BODY_P50_BYTES`・`PC_BODY_P95_BYTES`・`PC_BODY_MAX_BYTES`・`PC_DAY_BYTES`・`PHONE_UNSENT_ROWS=20000`・`STATS_DATE`（CH34 の実測の日 `2026-12-05`））。
  大きさの値は CH34 の公開の実測（7,013 行・14.5 MB）から D8 の混ぜ方で決め、有効数字 2 桁に丸める。
  検証: `tools/runtime-tests/stats.sh --check-volumes tools/runtime-tests/volumes.env` rc=0

## Task 2: 入れる・止める試験の入口に、本番の守りを置く（design D4。【Q11】）

- [x] 2.1 `tools/runtime-tests/guard.sh` を書く（読み込んで使う部品。`runtime_guard` 関数）。Windows の上（`sc.exe` がある）で、`GITHUB_ACTIONS=true` でもなく利用者名が `WDAGUtilityAccount` でもないとき、
  `sc.exe query` を `ashiato-server`・`ashiato-db`・`ashiato-server-dev`・`ashiato-db-dev` に当て、どれかが登録されていれば理由の 1 行を出して rc=3 で終わる。
  `tools/release/install-check.sh` と `tools/release/soak-install.sh` の入口（引数を読んだ直後、何かを入れる・止める前。`--self-test`・`--list` では呼ばない）で読み込んで呼ぶ。ほかの行は変えない。
  `--self-test`（`guard.sh --self-test`）は偽の `sc.exe`（PATH の前に置く）で、正式版の登録あり → rc=3、開発版だけの登録あり → rc=3、`GITHUB_ACTIONS=true` → 通る、利用者名 `WDAGUtilityAccount` → 通る、登録なし → 通る、を確かめ、
  さらに登録ありのときに `install-check.sh <偽の zip>` と `soak-install.sh` が、偽の `msiexec`・`sc.exe create`・`taskkill.exe`・`icacls.exe` を 1 度も呼ばずに rc=3 で終わることを、偽の命令の記録で確かめる。
  Scenario: `本番のサービスが登録された PC で入れる試験を直に走らせると、何も入れずに断る`・`開発版のサービスだけが登録された PC でも、入れる試験を断る`・`Windows Sandbox の中では、本番の守りは断らない`・`CI の runner の中では、本番の守りは断らない`・
  `既にある試験のスクリプトは、本番の守りを読み込む行のほかに差分が無い`（この印は 2.1 の 3 つ目の検証の bash に `echo` で置く）
  検証: `tools/runtime-tests/guard.sh --self-test` rc=0
  検証: `tools/release/install-check.sh --self-test` rc=0
  検証: `bash -c 'echo "== Scenario: 既にある試験のスクリプトは、本番の守りを読み込む行のほかに差分が無い"; b=$(git merge-base origin/main HEAD) || exit 1; d=$(git diff -U0 "$b" -- tools/release/install-check.sh tools/release/soak-install.sh | grep -E "^[-+][^-+]") || exit 1; ! printf "%s\n" "$d" | grep -E "^-" && ! printf "%s\n" "$d" | grep -vE "runtime-tests/guard\.sh|runtime_guard"'` rc=0
  検証: `tools/release/soak-install.sh --self-test` rc=0

## Task 3: 受け皿への置き方と xfail の印の部品（design D11・D13。【Q9】【Q10】）

- [x] 3.1 `tools/runtime-tests/report.sh <試験の名前> <failed|not-run> <段の名前> <ログの URL か置き場>` を書く。ラベル `依頼`・`寝かせ中`・`実行時試験` の issue を、表題 `実行時試験: <試験の名前> が<落ちた|走らなかった>` で開く。
  同じ表題の開いた issue があれば `gh issue comment` で追記する。ラベル `実行時試験` が無ければ先に作る。本文は試験の名前・段の名前・結果の種類・ログへのリンクの 4 つの欄だけ。
  `--self-test` は偽の `gh`（命令の記録を取る）で、新しく開く・追記する・ラベルを作る・本文に 4 つの欄しか無い（ログの本文を渡しても写さない）を確かめる。
  Scenario: `夜間の試験が落ちると、受け皿に issue が開く`・`同じ試験がまた落ちると、開いた issue に追記する`・`受け皿の issue の本文に、記録の値を書かない`
  検証: `tools/runtime-tests/report.sh --self-test` rc=0
- [x] 3.2 `tools/runtime-tests/xfail.sh` を書く。`xfail.sh apply <試験の名前> <rc>` は `tools/runtime-tests/xfail.txt`（`<試験の名前><TAB>#<番号>`。空のファイルで置く）を読み、
  印があり rc=1 なら「既知の失敗 #<番号>」を出して 0、印があり rc=0 なら「印が残っている」を出して 1、印が無ければ rc をそのまま返す（2・3 はそのまま）。
  `xfail.sh list` は印の一覧を Markdown の表で出す（job summary に貼る）。`xfail.sh --check` は番号の無い行を出して rc=1。`--self-test` は一時の表で上の全部の分かれ道を確かめる。
  Scenario: `印の付いた試験が落ちても、全体は通り、印の一覧が出る`・`印の付いた試験が通ってしまえば、落とす`・`issue の番号の無い印は、表の検査が落とす`
  検証: `tools/runtime-tests/xfail.sh --self-test` rc=0
  検証: `tools/runtime-tests/xfail.sh --check` rc=0
- [x] 3.3 `xfail.sh` に揺れる印を足す（design D13 の追記）。`xfail.txt` の行に 3 つ目の欄 `flaky` があれば、`apply` は rc=1 で「既知の失敗 #<番号>」、rc=0 で「再現しなかった（#<番号> は開いたまま）」を出して、どちらも 0 を返す（2・3 はそのまま）。
  3 つ目の欄が `flaky` 以外の語なら `--check` が落とす。`list` の表に種類（`ふつう`・`揺れる`）の列を足す。`--self-test` に、揺れる印の rc=0・rc=1、知らない種類の語の `--check` を足す。
  Scenario: `揺れる印の付いた試験が通っても、全体は通り、不具合は開いたまま残る`
  検証: `tools/runtime-tests/xfail.sh --self-test` rc=0
  検証: `tools/runtime-tests/xfail.sh --check` rc=0

## Task 4: まっさらな Windows の試験（design D2・D5・D14・D15。【Q3】【Q13】）

- [x] 4.1 `tools/workbox.json` の host_only に `tools/runtime-tests/(sandbox-install|volume-android|evidence-run)\\.sh` を足す（この後の Task の本人の PC の検証が作業箱の外で走るため）。
  網を切った Windows Sandbox（`.wsb` に `<Networking>Disable</Networking>`）の中で、CH21 の `install-server.ps1` で入れたサーバに、Sandbox の中から loopback で HTTP が届くかを 1 回確かめ、結果を `premises.md` に確かさ 5 の行（文頭「網を切った Sandbox」）として足す。
  届かなければ design D5 の反転条件のとおり CH21 の `block.ps1` で外と私設網を塞ぐ形に替え、design D5 の見出しの（仮）を外して理由を書く。
  検証: `bash -c 'python3 -c "import json,sys; d=json.load(open(\"tools/workbox.json\")); sys.exit(0 if any(\"runtime-tests/(sandbox-install\" in x for x in d[\"host_only\"]) else 1)"'` rc=0
  検証: `bash -c 'grep -n "網を切った Sandbox" openspec/changes/ch46-production-like-runtime-tests/premises.md | grep -q "| 5 |"'` rc=0
- [x] 4.2 `tools/runtime-tests/sandbox-install.sh [<commit> | --zips <置き場>] [--path fresh|upgrade|both] [--prev-zips <置き場>] [--commit <sha>]` を書く（この項目は新しく入れる経路 `fresh` を作る。前の版から更新する経路 `upgrade` は 4.3。既定の `both` は 4.3 の後に 2 つを順に通す。`--commit` は今の版の commit で、4.3 が前の版を選ぶのに使う）。`<commit>` なら `gh run list --commit` でその commit の CI の run を探して `package-windows-release` の成果物を落とし、`--zips` なら置き場の zip を使う。
  CH21 の `env-hook.sh` の up / down で Sandbox を立てて畳み（網は 4.1 の形）、段を順に走らせる: zip を広げる・インストーラ・DB の初期化・サーバが応える・収集アプリの起動（`wsb connect` で窓を開く）・
  記録が DB に入る（収集アプリが積んだ記録の行が 1 件以上）・原本の受け口が原本を 1 枚受け付ける（2xx）・更新係のアカウントが状態の置き場を読めない（`icacls C:\ProgramData\ashiato /T` に `NT SERVICE\ashiato-updater` が無い）。
  経路ごとの結果の行を必ず 1 行出す（`fresh: 通った`・`fresh: 落ちた（<段の名前>）`・`fresh: 走らなかった（<理由>）`。design D15）。段が通らなければ rc=1。Sandbox を起こせない・結果を回収できない・zip を取れないときは rc=2。最後に `xfail.sh apply` を通し、rc が 1 か 2 なら `report.sh` を呼ぶ（`--no-report` で呼ばない）。
  `--self-test` は、zip の目録から `vcruntime140_1.dll` を抜いた入力で DB の初期化の段の判定が落ちる（抜かない目録では通る）・段の判定の部品が偽の観測から正しく段の名前と `fresh:` の結果の行を出す・Sandbox を起こせない偽の `wsb` で rc=2 になる、を確かめる。
  Scenario: `まっさらな Windows に配る zip を入れると、PC の収集アプリの記録がサーバに届く`・`DLL の欠けた zip の目録を与えると、DB の初期化の段の判定が落ちる`・`Sandbox を起こせないときは、通ったと別の終了コードで終わり、受け皿に置く`
  検証: `tools/runtime-tests/sandbox-install.sh --self-test` rc=0
  検証: `bash -c 'z="$TMPDIR/ch46-zips"; scripts/quiet-run buildpc -- tools/tsukau/build-pc.sh "$z" && scripts/quiet-run sandbox -- tools/runtime-tests/sandbox-install.sh --no-report --path fresh --zips "$z"'` rc=0（本人の PC。host_only）
  絞った検証: `tools/runtime-tests/sandbox-install.sh --self-test` rc=0

- [x] 4.3 `sandbox-install.sh` に前の版から更新する経路（`--path upgrade`。design D15）を足す。前の版は `--prev-zips` が無ければ、番号の下書き（`gh release list`）のうち、組んだ commit が今の版の commit（`<commit>` か `--commit`）と違い、その祖先にあるもので、
  番号を 3 つの数字として数で比べて最も大きいものを選び、サーバと PC の収集アプリの Windows の zip を `gh release download` で取る。今の版の commit が分からない（`--zips` で `--commit` が無い）ときは、この経路を走らなかったにする。
  新しく入れる経路とは別の Sandbox を立て（同時に 1 つだけ。新しく入れる経路の Sandbox を畳んでから）、段を順に走らせる:
  前の版を入れる（前の版の zip で、4.2 の zip を広げる〜記録が DB に入るまで）・収集アプリを止める・前の版の収集アプリの送りかけの分が DB に入り終わるのを待つ（行数が 2 回続けて変わらない）・更新する直前に DB の記録の行の識別子を Sandbox の中の一時のファイルに控える・今の版に更新する（今の版の `ashiato-setup.exe`）・
  今の版の収集アプリに入れ替えて起こす・更新する前の記録が残る（控えた識別子が全部ある）・更新の後の記録が入る（控えに無い行が 1 件以上）・原本の受け口が原本を 1 枚受け付ける・更新係のアカウントが状態の置き場を読めない。
  結果の行は `upgrade: 通った`・`upgrade: 落ちた（<段の名前>）`・`upgrade: 走らなかった（<理由>）` の 1 行。今の版に更新してから後の段が通らなければ落ちた。
  今の版の commit が分からない・前の版の配布物を取れない・前の版を入れる段が通らないときは走らなかった（前の版が入らないのは今の版の不具合ではない）。
  `both` では 2 つの経路を順に通し、どちらかが落ちたら rc=1、そうでなくどちらかが走らなかったら rc=2、両方通ったら rc=0。
  `--self-test` に足す: 全体の行数は増えたが控えた識別子が 1 つ欠けた偽の観測で「更新する前の記録が残る」の段が落ちる（全部ある観測では通る）・控えに無い行が 0 件の偽の観測で「更新の後の記録が入る」の段が落ちる（1 件ある観測では通る）・
  前の版を取れない偽の `gh` で `fresh: 通った` と `upgrade: 走らなかった（…）` の 2 行が出て rc=2・
  偽の `gh release list` と偽の祖先の関係から、今の版と同じ commit の番号と祖先でない番号を飛ばし、`0.9.0` と `0.10.0` が並ぶときに `0.10.0` を選ぶ。
  Scenario: `前の版を入れてから今の版に更新しても、更新する前の記録が残り、更新の後の記録も届く`・`更新する前の記録の行が 1 つでも欠けると、更新する前の記録が残るの判定が落ちる`・`更新の後に新しい記録の行が入らないと、更新の後の記録が入るの判定が落ちる`・`前の版の配布物を取れないときは、前の版から更新する経路を走らなかったとして、通ったと別の終了コードで終わる`
  検証: `tools/runtime-tests/sandbox-install.sh --self-test` rc=0
  検証: `tools/runtime-tests/sandbox-upgrade-local.sh` rc=0（本人の PC。host_only。前の版は `gh` で取る）
  絞った検証: `tools/runtime-tests/sandbox-install.sh --self-test` rc=0

  （訂正 2026-12-22: 検証の入口を「bash -c 'z="$TMPDIR/ch46-zips"; scripts/quiet-run buildpc -- tools/tsukau/build-pc.sh "$z" && scripts/quiet-run sandbox -- tools/runtime-tests/sandbox-install.sh --no-report --path upgrade --zips "$z" --commit "$(git rev-parse HEAD)"'」から上の入口に。受け入れ条件は変えない。理由: 旧コマンドは手元で組んだ配る zip だけを渡し --upgrade-zips を渡さない。R1 の直しで更新の経路は試験の組み立て（署名ファイルと公開鍵つき）を要するので、今のコードでは必ず upgrade: 走らなかった（更新に使う試験の組み立てが無い）rc=2 になる（review/code.md R19） 実証: evidence.jsonl 2026-12-22T04:10:16+00:00 FAIL。承認: machine: evidence.jsonl 2026-12-22T04:17:01+00:00 PASS。記録: plan-corrections.md）
## Task 5: 確認バッチの準備で、配る物を変えた PR ごとにまっさらな Windows の試験を走らせる（design D6。【Q2】）

- [x] 5.1 `tools/runtime-tests/sandbox-prs.sh <tag> <PR 番号…>` を書く。PR ごとに `gh pr view` で base と head を取り、`git diff --name-only <base>...<head> | tools/release/changes.sh code` が真の PR だけについて、
  その head の CI の `package-windows-release` を落として `sandbox-install.sh --zips <置き場> --commit <head の commit>`（既定の `both`。新しく入れる経路と前の版から更新する経路）を 1 つずつ順に走らせ、試験が出す `fresh:` と `upgrade:` の結果の行を読んで、PR ごとに 2 つの経路の結果（通った・落ちた（段の名前）・走らなかった（理由））を 1 行に並べて標準出力に出す。真の PR が無ければ「まっさらな Windows の試験: 走らせない（配る物を変える PR が無い）」を出す。
  自分の rc は試験の結果に依らず 0（引数の誤りだけ 2）。
  `tools/verify-prep.sh` に数行を足す: 確認バッチに入る PR の番号（`verify_batch.sh` が渡すもの。渡し方は CH21 の `verify-prep.sh` の形に合わせる）で `sandbox-prs.sh` を、CH21 の試用の段より前に呼び、出力を `manifest.md` の冒頭に写す。
  `sandbox-prs.sh` が起こせない・落ちたときは、理由の 1 行を `manifest.md` の冒頭に書いて準備を続ける（準備の rc を変えない）。
  `--self-test` は偽の `gh` と偽の `sandbox-install.sh` で、`crates/installer/` を変えた PR → 走らせる、`docs/` と `openspec/` だけの PR → 走らせず「走らせない」の行、2 つの PR → 順に 2 回（同時に 2 つ起こさない）、試験が rc=1・rc=2 でも自分は rc=0、偽の `sandbox-install.sh` が `fresh: 通った` と `upgrade: 走らなかった（前の版を取れない）` を出すと、その PR の出力の 1 行に 2 つの経路の結果が並び、`--commit` に PR の head が渡る、を確かめる。
  Scenario: `配る物を変えた PR が入った確認バッチの準備では、まっさらな Windows の試験が走る`・`配る物を変えない確認バッチの準備では、まっさらな Windows の試験を走らせない`・`まっさらな Windows の試験を起こせなくても、確認バッチの準備は続く`
  検証: `tools/runtime-tests/sandbox-prs.sh --self-test` rc=0

## Task 6: PC の送信とサーバの取り込みを本物の量で通す（design D8・D9。【Q6】【Q7】）

- [x] 6.1 `crates/collector-windows/examples/volume_backlog.rs` を書く（`send_byte_limit_smoke` と同じ形で、製品の送信の部品を直に回す）。`volumes.env` の件数と大きさで D8 の混ぜ方の未送信を、
  一時の置き場（本物の未送信の置き場の JSONL と `.enq.jsonl`）に積み、送信の部品で流しきって、送った件数・413 の応答の数・置き場に残った件数を 1 行で出す。
  `tools/runtime-tests/volume-pc.sh` を書く: `tools/stack.sh` と同じ形で本物の DB とサーバを立て、例を走らせ、DB の行数が積んだ件数と同じ・識別子の重複が 0・置き場に残った件数が 0・413 が 0 なら rc=0、どれかが外れたら外れた項目を出して rc=1。最後に `xfail.sh apply`。
  `--self-test` は 413 を返す偽の受け口（スクリプトの中で立てる小さな HTTP の受け口）と、重複・欠けのある偽の DB の観測で、判定がそれぞれ落ちることを確かめる。
  Scenario: `最大の溜まりの 2 倍の PC の未送信が、本物のサーバに欠けも重複も無く届く`
  検証: `tools/runtime-tests/volume-pc.sh --self-test` rc=0
  検証: `scripts/quiet-run volume -- tools/runtime-tests/volume-pc.sh` rc=0
  絞った検証: `scripts/quiet-run ex -- cargo build -q -p ashiato-collector-windows --example volume_backlog` rc=0

## Task 7: 携帯の未送信を本物の量で、古い控えのまま、利用者と同じ起動で通す（design D9・D14・D16。【Q1】【Q7】【Q14】）

- [x] 7.1 `collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/Ch46VolumeInstrumentedTest.kt` を書く（足場は `OutboxTestSupport.kt` を共有する）。
  計測の引数 `ashiatoVolumeRows` の件数の未送信を、年齢の控えを 91 日前にして置き、**`MainActivity` を開いて**収集アプリを起こし（既にある `launchMainSkippingSetup()`。design D16）、端末の中の受け口（`FakeIngestServer`）へ送らせ、受け付けた件数が置いた件数と同じ・捨てた件数が 0 を確かめる。引数が無ければ失敗する（既定の件数で黙って走らない）。
  送信のサービス（`LocationService`）を試験から直に起こさない（いまの木の `startForegroundService` で直に起こす形は、この項目で `MainActivity` を開く形に替える）。`MainActivity` の起動が応えない（`Input dispatching timed out`）なら、それは落ちた（rc=1）として扱い、試験の側で避けない。
  `UsageVolumeInstrumentedTest` と同じく、`.github/workflows/ci.yml` の `android-instrumented` と `tools/android-emulator.sh` の `notClass` に `dev.ashiato.collector.Ch46VolumeInstrumentedTest` を足して毎回の実行から外す。
  `tools/runtime-tests/volume-android.sh [--rows <件数>]` は APK と試験の APK を組んで入れ、`am instrument -e class dev.ashiato.collector.Ch46VolumeInstrumentedTest -e ashiatoVolumeRows <件数>` で直に呼ぶ。件数は `--rows` が無ければ `volumes.env` の `PHONE_UNSENT_ROWS`（`--rows` は 10.2 の CH33 の証跡だけが使う。design D17）。
  rc を 0/1/2（エミュレータが起きない・組めないは 2）に揃え、印を当てる前に `試験の rc=<n>` を 1 行出してから `xfail.sh apply` を通す（10.2 の証跡はこの行の rc を写す。design D17）。`--self-test` に、`--rows` が正の整数でないと rc=2 で走らなかったにすることを足す。
  `--self-test` の rc は xfail の印を当てずにそのまま返す（印を足した後も自己試験が落ちないように）。同じ末尾を持つ `volume-pc.sh`・`crash-restart.sh` も同じ形に揃える（印を当てるのは本物の試験の実行だけ）。
  Scenario: `90 日より古い控えの未送信を本物の量で積んでも、携帯は捨てずに送る`（Kotlin のコメント）・`携帯の量の試験は、利用者と同じ起動の画面を開いて起こし、送信のサービスを直に起こさない`（この印は 7.1 の 2 つ目の検証の bash に `echo` で置く）
  検証: `tools/runtime-tests/volume-android.sh --self-test` rc=0
  検証: `bash -c 'echo "== Scenario: 携帯の量の試験は、利用者と同じ起動の画面を開いて起こし、送信のサービスを直に起こさない"; f=collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/Ch46VolumeInstrumentedTest.kt; grep -q "launchMainSkippingSetup" "$f" && ! grep -nE "start(Foreground)?Service\\(" "$f"'` rc=0
  検証: `bash -c 'grep -q "Ch46VolumeInstrumentedTest" .github/workflows/ci.yml && grep -q "Ch46VolumeInstrumentedTest" tools/android-emulator.sh'` rc=0
  検証: `bash -c 'f="$TMPDIR/xfail.txt"; printf "volume-android\t#1\nvolume-pc\t#1\ncrash-restart\t#1\n" >"$f"; export RUNTIME_TESTS_XFAIL_FILE="$f"; tools/runtime-tests/volume-android.sh --self-test && tools/runtime-tests/volume-pc.sh --self-test && tools/runtime-tests/crash-restart.sh --self-test'` rc=0（印がある状態でも自己試験が通る。design D13）
  `volume-android.sh --self-test` に、印のある一時の表で偽の試験の rc=0 を通すと `試験の rc=0` の行が出てから「印が残っている」で rc=1 になる場合を足す（design D13・D17）。
  絞った検証: `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:compileDebugAndroidTestKotlin` rc=0
- [x] 7.2 本人の PC のエミュレータで `volume-android.sh`（本物の量）を 1 回走らせる。`MainActivity` の起動が応えずに落ちたら（design D16。2026-12-20 に 2 回再現）、
  `tools/runtime-tests/report.sh volume-android failed 起動 <ログの置き場>` で受け皿に issue を開き（同じ表題の issue が開いていれば追記になる。その番号を使う）、`tools/runtime-tests/xfail.txt` に `volume-android<TAB>#<その番号>` の 1 行を足す。
  ログは `$TMPDIR` に置き、repo に入れない。製品のコード（`collector-android/app/src/main`）は直さない（Global Constraints）。
  通ったなら（落ちなかったなら）印を足さずに、通ったことを ledger に書く。
  2026-12-20 追記: 2 回落ちて #553 の印を付けた後、3 回目は通った。不具合はときどき起きるので、`xfail.txt` の `volume-android` の行を揺れる印（`volume-android<TAB>#553<TAB>flaky`。3.3）に替える。#553 は閉じない。通った回を直った根拠にしない。
  検証: `scripts/quiet-run emu -- tools/runtime-tests/volume-android.sh` rc=0（本人の PC。host_only。印があれば既知の失敗として rc=0）
  検証: `tools/runtime-tests/xfail.sh --check` rc=0
  検証: `bash -c 'tools/runtime-tests/volume-android.sh --self-test && tools/runtime-tests/volume-pc.sh --self-test && tools/runtime-tests/crash-restart.sh --self-test'` rc=0（印を足した後も自己試験が通る）

## Task 8: 異常終了と再起動の試験（design D10。【Q12】）

- [x] 8.1 `tools/runtime-tests/crash-restart.sh <サーバの zip> <収集アプリの zip>` を書く（Windows の CI の runner で走る。入口で `guard.sh`。zip は試験の組み立て `package.sh windows … --test-build`）。配る形で入れ、
  まず同じ名前の別のプロセス（収集アプリの exe を別の置き場に写して起こす）を立てて番号を控え、spec の 3 つの場面を順に走らせる（各場面で積む未送信は 400 件まで）:
  (1) 未送信を積んで収集アプリを起こし、DB の行数が増え始めたら起こしたプロセスの番号で強制終了 → 25 秒後に起こす／同じく強制終了 → 5 分後に起こす。止める前の識別子が全部 1 行ずつ DB にある・起こした後の記録がある・5 分の方で止まっていた期間の記録が 1 件ある。
  (2) 束を送っている最中にサーバのプロセス（`sc.exe queryex ashiato-server` の番号）を強制終了し、サービスを起こし直す。止める前の識別子が全部 1 行ずつ DB にある。
  (3) サーバのサービスを止め、`.enq.jsonl` に 7 時間前の積んだ時刻を書いた未送信を置いて、`ASHIATO_COLLECTOR_TEST_TOAST_LOG` を付けて収集アプリを起こし、書き出しに「記録が届いていない」の行が 1 つある。
  最後に控えた別のプロセスの番号がまだ生きている。通らなかった場面の名前を 1 行出して rc=1。zip が無い・入れられないは rc=2。最後に `xfail.sh apply`。
  `--self-test`（Linux で走る）は場面の判定の部品を偽の観測で確かめる: 重複がある・欠けがある・止まっていた期間の記録が無い・通知の行が無い・起こした収集アプリが断った（CH37 の型の観測）・別のプロセスが消えた、のそれぞれで落ち、
  さらに偽の `taskkill.exe` に `/IM` が 1 度も渡らないことを確かめる。
  Scenario: `送信の最中に PC の収集アプリを強制終了し、すぐ起こしても記録が続く`・`数分おいて起こしても記録が続き、止まっていた期間が残る`・
  `取り込みの最中にサーバを強制終了して起こし直しても、欠けも重複も無く届く`・`サーバが止まったまま未送信が 6 時間を超えると、PC が届いていないことを知らせる`・`強制終了は、試験が起こしたプロセスにだけ向く`
  検証: `tools/runtime-tests/crash-restart.sh --self-test` rc=0
  （本物の Windows での実行は Task 9 の workflow を `runtime-check/<名前>` の枝で走らせ、Task 10 の証跡で見る）

## Task 9: 夜間の実行時試験の workflow（design D11）

- [x] 9.1 `.github/workflows/runtime-nightly.yml` を書く。起動は `schedule`（`0 16 * * *`）・`pull_request`（`paths: tools/runtime-tests/**`・`.github/workflows/runtime-nightly.yml`）・`push`（`branches: runtime-check/**`）。
  `permissions: contents: read`（issue の job だけ `issues: write`）。action は既存の workflow と同じ commit で固定する。
  job: `volume-pc`（ubuntu-24.04。`volume-pc.sh`）・`volume-android`（ubuntu-24.04。CI の `android-instrumented` と同じ立て方で `volume-android.sh`）・
  `crash-restart`（windows-latest。同じ job の中で `tools/release/package.sh windows … --test-build` を組み、`crash-restart.sh` を走らせる。`timeout-minutes: 90`）・
  `issues`（`needs` の 3 つの後に `if: always() && github.event_name == 'schedule'`。各 job の結果を artifact で受け、rc=1 は `report.sh … failed`、rc=2 と job の失敗・取り消しは `report.sh … not-run`）。ほかの job は `timeout-minutes: 60`。
  各 job は結果を job summary に 1 試験 1 行で出し、`xfail.sh list` の表を貼る。`nightly.yml` の `plan` の出力に依らない（組まない夜も走る）。
  `tools/runtime-tests/check-workflow.sh <workflow>` を書き、上の 4 つの job・3 つの起動・`needs: plan` が無いこと・`issues` の job だけが `issues: write` を持ち `schedule` のときだけ走ることを確かめる。`--self-test` で欠けた workflow が落ちることを確かめる。
  Scenario: `夜間の組み立てが組まない夜も、夜間の実行時試験は走る`
  検証: `tools/runtime-tests/check-workflow.sh --self-test` rc=0
  検証: `tools/runtime-tests/check-workflow.sh .github/workflows/runtime-nightly.yml` rc=0

## Task 10: 戻した版で落ちることを示し、証跡に残す（design D2・D12。【Q8】）

- [x] 10.1 `tools/runtime-tests/check-reverted.sh <evidence/reverted.md>` を書く。7 つの節（`## CH28`・`## CH29`・`## CH44`・`## CH34`・`## CH33`・`## CH35`・`## CH37`）それぞれに
  `- 戻し方:`・`- 戻した版: … rc=1`（CI の run の URL のときは `rc=1` の代わりに `failure`）・`- 今の版: … rc=0`（または `success`）・`- 落ちた段:`（空でない）の 4 行があれば rc=0、欠けた節と行を出して rc=1。`--self-test` で欠けた入力が落ちることを確かめる。
  `tools/runtime-tests/evidence-run.sh <枝の名前>` を書く（host_only）: 今の木か戻した木を `runtime-check/<枝の名前>` に push し、その push の `runtime-nightly.yml` の run を待って URL と結論（success/failure）と落ちた場面を出し、枝を消す。
  Scenario: `証跡のスクリプトは、7 件の戻した版と今の版の結果が揃っていることを確かめる`
  検証: `tools/runtime-tests/check-reverted.sh --self-test` rc=0
- [x] 10.2 design D2 の表のとおり、7 件それぞれを戻した版（`$TMPDIR` の `git worktree` で直しの commit を `git revert --no-commit`。CH28 は zip から DLL を抜く。CH34 は D2 の条件で型を作り出す側に替えることがある）で組み、
  当てた試験を走らせて落ちること、今の版（この change の木）で通ることを記録し、`openspec/changes/ch46-production-like-runtime-tests/evidence/reverted.md` に書く。
  まっさらな Windows の 3 件は本人の PC の Sandbox（戻した木で `tools/tsukau/build-pc.sh` を走らせて組んだ zip を、CH28・CH29 は `sandbox-install.sh --no-report --path fresh --zips`、CH44 は前の版から更新する経路 `--path upgrade --zips … --prev-zips … --commit …`。design D12・D18）、
  CH34 は `volume-pc.sh`（戻した木の例。両方の版に同じ小さめの量のファイルを `RUNTIME_TESTS_VOLUMES` で渡し、その量を `- 戻し方:` に書く。design D18）、CH33 は `volume-android.sh --rows <件数>`（戻した木の APK と今の木の APK。件数は今の版で `MainActivity` 経由の起動が通る件数で、`- 戻し方:` に書く。design D17。xfail の印は `volume-android` の名前に付くので、証跡の rc は 7.1 が印を当てる前に出す `試験の rc=<n>` の行を写す）、CH35・CH37 は `evidence-run.sh`（戻した木と今の木をそれぞれ `runtime-check/` の枝で）。
  戻す commit が衝突したら型を作り出す側に替え、その旨を `- 戻し方:` に書く。戻した木と組んだ物と一時の枝は、終わったら消す。
  検証: `tools/runtime-tests/check-reverted.sh openspec/changes/ch46-production-like-runtime-tests/evidence/reverted.md` rc=0
  検証: `bash -c 'test -z "$(git ls-remote --heads origin "runtime-check/*")"'` rc=0（一時の枝が残っていない）
- [x] 10.3 `tools/runtime-tests/self-test-all.sh` を書き、`tools/runtime-tests/` の全スクリプトの `--self-test` を順に走らせる（Docker が要る `stats.sh` は Docker が無ければ飛ばしたと 1 行出す。CI の `chain` では飛ばさない）。
  `.github/workflows/ci.yml` の `chain` の job に 1 段足して呼ぶ。
  Scenario: `自己試験は、作り出した型で判定が落ちることを毎回確かめる`
  検証: `tools/runtime-tests/self-test-all.sh` rc=0

## Task 11: 文書と範囲の確かめ（design D14）

- [x] 11.1 `docs/testing.md` に節 `## 5.5 本番相当の実行時試験（CH46）` を足し、3 種の試験の置き場（Sandbox・夜間）・走らせ方・終了コード・xfail の表・受け皿のラベル・本番の守りを書く。
  `docs/changes/CH46.md` の「完了の判定」の各項目に、確かめた Task の番号を添える。
  Scenario: `この change の差分に、製品のコードが無い`（この印は 11.1 の 1 つ目の検証の bash に `echo` で置く）
  検証: `bash -c 'echo "== Scenario: この change の差分に、製品のコードが無い"; base=$(git merge-base origin/main HEAD) || exit 1; out=$(git diff --name-only "$base" -- crates collector-android/app/src/main web/src migrations | grep -vE "^crates/[^/]+/(examples|tests)/|_tests\.rs$" || true); [ -z "$out" ] || { echo "製品のコードに差分: $out"; exit 1; }'` rc=0
  検証: `bash -c 'base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; if printf "%s\n" "$files" | grep -vE "^(tools/runtime-tests/|tools/release/(install-check|soak-install)\.sh|tools/verify-prep\.sh|tools/workbox\.json|tools/android-emulator\.sh|tools/tsukau/|\.github/workflows/(runtime-nightly|ci)\.yml|crates/collector-windows/examples/|collector-android/app/src/androidTest/|docs/testing\.md|docs/changes/CH46\.md|openspec/changes/ch46-production-like-runtime-tests/|docs/briefs/CH46|\.superpowers/|$)"; then echo "範囲の外に触れた"; exit 1; fi'` rc=0

## Task 12: 統計のスクリプトが、権限の設定を戻さずに写しを戻す（design D7。【Q15】）

- [x] 12.1 `tools/runtime-tests/stats.sh` の `pg_dump` のカスタム形式の写しを戻す `pg_restore` に `--no-acl` を足す（`--no-owner --no-acl --exit-on-error`）。ほかの戻し方（`pg_basebackup` の写し・平文の SQL）と集計の SQL は変えない。
  `--self-test` に足す: 偽の記録の写しを作る DB で、使い捨ての DB に無いロール（`ch46_absent_reader` など。偽の写しを作った後、戻す側のコンテナには作らない）を作って記録の表に `GRANT SELECT` し、カスタム形式で書き出した写しで統計のスクリプトが rc=0 で通り、出力の JSON が数と日付だけ、の場合。
  あわせて、戻しの段で SQLSTATE の形の行が無いときは、いまの代わりの値 `XX000` ではなく戻しの道具の終了コードを出す（spec の「SQLSTATE か終了コード」と design D7 のとおり。`戻し: rc=<n>` の形）。`--self-test` の (b) の場合（SQLSTATE が出る）は変えない。`--self-test` に、SQLSTATE の形の行を出さずに戻しの道具が落ちる場合（壊れた写し。`PGDMP` で始まり中身が壊れたファイル）で `戻し: rc=<n>` の形が出て `XX000` が出ない、を足す。
  この項目では本番の写しに当てない（Task 13。このレビューが通ってから）。
  Scenario: `使い捨ての DB に無いロールへの権限の設定を含む写しでも、統計を取る`
  検証: `scripts/quiet-run stats -- tools/runtime-tests/stats.sh --self-test` rc=0
  検証: `bash -c 'grep -A2 "pg_restore" tools/runtime-tests/stats.sh | grep -q -- "--no-acl"'` rc=0

## Task 13: 本番の写しで統計を取り直し、量を置き換える（design D7・D8。【Q5】【Q15】。Task 1 と Task 12 のレビューが通った後）

- [x] 13.1 D: にある本番の手動の写し（`/mnt/d/ashiato-backup/db/ashiato-db-20261212-1431.dump`。2026-12-20 に戻しの段が `XX000` で落ちたものと**同じ写し**。design D7）の形・権限・戻すのに要るものを、読み取りだけ（`ls`・`icacls`）で確かめ、`premises.md` の「本番の DB の手動の写し」の行を確かさ 4 に更新する。
  戻すのに鍵・パスワード・本人の操作が要ると分かったら、ここで止めて A として返す（design D7。Q5 の C に倒す）。`tools/runtime-tests/stats.sh` に Task 12 のレビューの後の差分があれば、走らせずに止める。
  別の写しに替えない。`tools/runtime-tests/stats.sh <その写し>` を 1 回走らせる。落ちたら直さずに止め、落ちた段と SQLSTATE だけを添えて A として返す（`--no-acl` でも落ちたときも同じ。別の直しを試さない）。
  通ったら JSON から design D8 の式で量を決め、`tools/runtime-tests/volumes.env` の値と `STATS_DATE` を置き換える。統計の JSON の中身は ledger にも PR 本文にも写さない（量の名前と丸めた値だけ）。
  置き換えた量で `volume-pc.sh` を走らせ直す（携帯は夜間の workflow が置き換えた量で走る）。
  検証: `tools/runtime-tests/stats.sh --check-volumes tools/runtime-tests/volumes.env` rc=0
  検証: `bash -c 'grep -n "本番の DB の手動の写し" openspec/changes/ch46-production-like-runtime-tests/premises.md | grep -q "| 4 |"'` rc=0
  検証: `scripts/quiet-run volume -- tools/runtime-tests/volume-pc.sh` rc=0

## 人間の確認待ち（確認バッチ）

物理の理由の付いたものだけ。Scenario は上の Task と、`runtime-check/` の枝の run が見る。

- [ ] 14.1 この change の PR の CI で、`ci`（`chain` の自己試験を含む）と、`pull_request` で起きた `runtime-nightly.yml` の `volume-pc`・`volume-android`・`crash-restart` が緑になり、`issues` の job は走らない（skipped）。AI が CI の記録で確かめる。済みの条件:
  `gh run list --workflow runtime-nightly.yml --event pull_request --branch <この change の枝> --limit 1 --json conclusion --jq '.[0].conclusion'` が `success`
  > 物理: deploy —— PR の CI は publish の後でしか走らない
- [ ] 14.2 merge の後の最初の夜に、`runtime-nightly.yml` が予定で走り、3 つの試験が緑か、落ちたなら受け皿に `実行時試験` の issue が開いている。AI が CI の記録で確かめる。済みの条件:
  `gh run list --workflow runtime-nightly.yml --event schedule --limit 1 --json conclusion,databaseId` の run があり、緑か、`gh issue list --label 実行時試験 --state open` にその夜の試験の issue がある
  > 物理: deploy —— 予定の起動は main に入った後でしか起きない
- [ ] 14.3 merge の後、配る物を変えた PR が入った最初の確認バッチで、`dist/verify-<tag>/manifest.md` の冒頭にまっさらな Windows の試験の PR ごとの結果の行（新しく入れる経路と前の版から更新する経路の 2 つの結果）があり、落ちた・走らなかったなら受け皿に issue がある。AI が置き場と issue で確かめる。
  > 物理: deploy —— 確認バッチの準備は、merge の後の確認バッチでしか起きない
