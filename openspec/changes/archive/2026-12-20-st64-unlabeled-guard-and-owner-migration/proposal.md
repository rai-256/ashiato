## Why

2026-11-19 に、PR の組み立てを本人の PC に入れていたことから、同じ番号で中身の違う物が入った。今のインストーラは系統（版番号の `-dev.` の有無）と版の文字しか見ず、ラベル（要件の「札」。正式版・ベータ版がどの番号を指すか。ST62）を一度も付けていない組み立ても正式版の上に入れる（依頼 #352・FR-136）。
本人の PC と携帯はラベルの無い 0.1.x で記録を集め続けていて、ST62 の新しい形（番号とラベル）へ移る道が無い。携帯は debug の鍵の組み立てなので、正式な鍵の版へは入れ直しになる（FR-137）。

## What Changes

本人の答え（deep.md Q1〜Q8。どれも推奨と同じ側。Q4 は補足で「どの鍵か分からない」。Q7・Q8 は第 2 回）に従う。

- **ラベルの署名ファイル**（Q1・Q2。D1・D2（仮）・D3（仮））: 番号に初めてラベルを付けるとき、ST62 の `label.sh apply` が、配布物とは別の署名ファイル `ashiato-label-<番号>-build.sig` を公開リリースに置く。中身は番号・commit・Windows の 4 つの実行ファイルの SHA-256 と、新しく作る PC の署名の鍵（Ed25519）の署名。配布物は下書きと同じバイトのまま。秘密の鍵は承認の後の移動の手順にだけ渡し、公開鍵は `tools/release/label-keys/` に置いて配る組み立てに組み込む
- **インストーラの守り**（Q1。D5）: 正式版の系統の部品（設定・D-01・サーバ・PC の収集アプリの置き場のどれか）が入っている PC では、サブコマンド install が何も書く前に自分の署名ファイルを確かめ、通らなければ理由を示して止まる。何も入っていない PC と開発版は確かめない。rollback・uninstall は止めない。抜け道の引数は持たない
- **PC の収集アプリの守り**（Q3。D6（仮））: 正式版の系統で正式版の置き場から起こすと、どの起動の引数でも起動のたびに実行ファイルの横の署名ファイルで自分を確かめ、通らなければ収集を始めずに通知で理由を示す
- **PC の収集アプリの入れ替え（ST58）が署名ファイルも運ぶ**（D7）: 無い公開リリースでは入れ替えない
- **試験の鍵**（D4（仮）・D8）: 試験の組み立てだけが試験用の環境変数で使い捨ての公開鍵を信じる。`package.sh windows --test-build` は PC の収集アプリも組み、試験の鍵の署名ファイルを置く。CI の Windows の試験・録画の環境・使ってみる席は試験の鍵で通す
- **本人の機器の移行**（Q5・Q6。D9〜D14）: 凍結の検査に本人の機器に入った 0.1.0 の commit を数える。インストーラのサブコマンド `last-received` で端末ごと・種類ごとに最後に届いた時刻と、サーバが断って控えているものと、「追いついた」かを出す（控えが残っていれば `まだ`）。手順書 `docs/owner-migration.md`（サーバ → PC の収集アプリ → 携帯）。CI の Windows で 0.1.0 からの移り方を、エミュレータで携帯の入れ直しを毎回予行する。本人の機器は最初の本物のラベルの後に本人が移す（この Story の確認バッチでは移さない）
- **拒否の控え**（Q7。D20・D21（仮）〜D24（仮））: 携帯はサーバに断られたものを捨てずに飛ばし、新しいものを先に送るので、新しい位置が届いても古いものが携帯に残っていることがある。サーバの 4 つのエンドポイント（記録・生存信号・破棄の報告・原本の欠けの報告）が、携帯が捨てずに残す 1 件ごとの拒否を新しい表 `core.rejected_item`（移行 1 つ）に控え、受け付けたら消す。携帯が捨てる記録の 6 つの理由は控えない。最後の数分の原本の欠けの報告は、入れ直しで消えるのを受け入れる（Q8）
- **BREAKING**: 正式版の系統の入った PC には、ラベルを一度も付けていない組み立て（PR・main の CI の成果物・手元の組み立て）のサーバが入らない。ラベルを一度も付けていない正式版の系統の PC の収集アプリは、何も入っていない PC でも正式版の置き場からは起きない（PC の収集アプリでは起動が入れることに当たる。D6（仮））

## Capabilities

### New Capabilities

（なし）

### Modified Capabilities

- `distribution`: 署名ファイルの作り方・配る組み立ての信じる鍵・インストーラと PC の収集アプリの守り・入れ替えが署名ファイルを運ぶこと・本人の機器に入った移行の凍結・最後に届いた時刻を出すコマンド・0.1.0 からの移り方の予行を足す（ADDED 8 本・Scenario 69 本）。
  ST62 の delta の 4 本を書き直す（MODIFIED）: 承認して公開する Requirement（走らせ直しで揃える物に署名ファイルを足す）・記録のタグの Requirement（移行の凍結がタグに加えて commit の一覧も数える）・ラベルの行の Requirement（公開リリースの中身の Scenario に署名ファイルを足す）・配布物の Requirement（ラベルを付けた公開リリースは配布物とは別に署名ファイルを持つ）。

- `record-envelope`: 4 つのエンドポイントが、携帯の収集アプリが捨てずに残す 1 件ごとの拒否を控え、受け付けたら消す（ADDED 1 本・Scenario 16 本）。1 件ごとの結果の形・状態符号・冪等は変えない。

capability の照合（`docs/stories/INDEX.md`）: ST64 は `distribution` に割り当て済み。PC の収集アプリの起動の守りと入れ替えも、配布と入れ方の規則（FR-136）なので `desktop-collection` でなく `distribution` に置く（ST58 の PC の入れ替えも `distribution` にある）。最後に届いた時刻を出すコマンドは、本人の機器を新しい形へ移す手順（FR-137）の一部なので `distribution` に置く（`collection-coverage` の途切れの判定は変えない）。拒否の控えは取り込みのエンドポイントの振る舞いで、1 件ごとの拒否の正本が `record-envelope` にある（整合の確認 `docs/audit/2026-12-10-st64-fr137-consistency.md` の C4）ので、`record-envelope` に ADDED を 1 本足す。表は Story の capability の割当なので INDEX の行は足さず、訂正の注記を置く（ST62 と同じ形）。前倒しは無い。

## Impact

- **コード**: `crates/installer`（守り・`last-received` サブコマンド・署名ファイルを置く）・`crates/collector-windows`（起動の守り・入れ替えが署名ファイルを落とす）・`crates/server`（`ashiato-server last-received`。読むだけ。4 つのエンドポイント `/ingest`・`/heartbeat`・`/drops`・`/media/missing` が拒否を控えて消す。書き出しの分類に控えの表を足す）・`migrations/`（控えの表 `core.rejected_item` の移行 1 つと `ORDER` の 1 行。移行を当てた D-01 では前の版のサーバが起きない。ST58 の戻しが退避から戻すのは更新の途中で移行が落ちたときだけなので、更新が通った後は前の版へ戻せない（design の Risks））・署名の確かめの共有の部品（インストーラと PC の収集アプリが同じ規則を使う。`crates/update-check` か新しい小さな crate。下流が決める）。依存は `Cargo.lock` に既にある `ring` を直に使う（P18）
- **道具**: `tools/release/label.sh`（署名ファイルを作って置く・鍵の照らし合わせ）・新しい `tools/release/label-key.sh`・`tools/release/label-keys/`・`tools/release/owner-installed.txt`・`tools/release/label-format`・新しい `tools/release/label-guard-install.sh`・新しい `tools/check-owner-migration-doc.sh`・`tools/release/package.sh`・`build.sh`（試験の組み立てで PC の収集アプリも組む・試験の鍵）・`check-artifacts.sh`（差し込みの名前・署名ファイルの確かめ）・`check-guards.sh`（鍵の secret を渡す先）・`tools/check-released-migrations.sh`・`install-check.sh`・`update-check-install.sh`・`update-apply-install.sh`・`soak-install.sh`・`tools/record-env.sh`・新しい `tools/release/owner-migration-rehearsal.sh`・新しい `tools/android-st64-reinstall.sh`
- **CI**: `.github/workflows/label.yml`（鍵の secret）・`ci.yml`（新しい job `owner-migration-windows`・`install-windows` の段の zip・自己試験の呼び出し）
- **文書**: 新しい `docs/owner-migration.md`・`docs/release.md`（鍵を作る順・§7 を手順書へ向ける）・`docs/install.md`・`docs/collector-setup.md`（署名ファイルを zip と一緒に落とす）・`docs/handoff/ST63.md`（入れ替えが署名ファイルを運ぶ）・`docs/handoff/ST60.md`（Linux のサーバの守り）・CH21 の使ってみる席が main に無ければ `docs/handoff/CH21.md`
- **走っている change との重なり**: `st62-promote-labels`（gate 済み・archive 前）の `label.sh`・`label.yml`・`check-guards.sh`・`check-artifacts.sh`・`check-released-migrations.sh` に積む。spec は `d5f98f1` の delta を MODIFIED で読む（`deps.json`）。ST62 が先に merge される前提で、下流は ST62 の gate 済みの実装を取り込んでから触る。
  `ch21-trial-use-before-verify` は `package.sh windows` の配る形の zip を Sandbox で起こすので、ST64 の後は PC の収集アプリが起きない（D8。差し戻さない）。`st30-daily-weekly-backup` は `check-artifacts.sh` の自己試験に触れる（後から入る側が rebase で追従）。`st24`・`st38` とは触るものが重ならない
- **できなくなること**: 正式版の系統の入った PC で、配る形のラベルの無い組み立て（PR・main の成果物・手元の組み立て）を入れて試すこと（サーバは何も入っていない PC で、PC の収集アプリは試験の組み立てで試す）。配る形のラベルの無い PC の収集アプリを、何も入っていない PC を含め、正式版の置き場で起こすこと。ラベル付きの PC の収集アプリを署名ファイル無しで展開して起こすこと。署名の鍵が漏れたとき、外す PR より前の commit の組み立てに署名される余地（D3（仮））。急ぎでラベルの無い組み立てを入れる抜け道（ベータ版のラベルを付けて出す。D19）。公開鍵を入れる前の番号に、最初の本物のラベルを付けること（D3）
