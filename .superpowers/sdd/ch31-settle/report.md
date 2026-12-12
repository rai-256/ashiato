# CH31 settle report

- R1–R4, R6, R8–R14: 共通の並びからの離脱、送信中の状態、リンクの既定操作、ARIA、文言を修正し、対応する unit/e2e を補強した。
- R5: D16（仮）として、途切れの帯から重複する稼働状況リンクを外した。
- R7: deep Q7 と質問 HTML を作成して escalated。ログアウトで書きかけを失わせるかは本人の選択が必要。
- R15: 既存履歴の書き換えを求める指摘のため rejected。`git log --format=%s 5a99e38..HEAD` で対象が履歴であることを確認した。

検証:

- `scripts/quiet-run ch31-settle-unit -- bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/DayView.test.tsx src/__tests__/archive-heading.test.tsx'` — rc=0、25 tests passed。
- `scripts/quiet-run ch31-settle-e2e-r2 -- bash -c '… npm run test:e2e -- ch31-feel-leave.spec.ts ch31-nav.spec.ts ch31-plain-words.spec.ts ch31-day-criteria.spec.ts ch31-archive-shape.spec.ts'` — 実行中のログを確認中。

## 2026-12-12 — 答えの後の見直し

- R7: deep Q7 の本人の答え「確かめを残す」を確認した。共用端末で「このまま残る」を選ぶと認証の印が残ることも本人が受けたため、design D6・仕様・実装は変更しない。`review/code.md` の処置を、未回答ではなく回答済みの根拠へ更新した。

検証:

- `python3 scripts/review_triage.py . ch31-shared-nav-plain-words --no-verdict` — rc=0（`triage: OK`）。

## 2026-12-13 — final review 2 の指摘（R37〜R41）

- R37: 気分画面の `WhyDetails` を `role="status"` の外へ移し、知らせの読み上げに「詳しく」を混ぜないようにした。
- R38: FeelView、MasterView の主張フォーム・種類名フォームで、知らない種別が本文でなく「詳しく」にだけ出る描画回帰試験を追加した。
- R39: `leave.tsx` と `FailureDetails.tsx` に SPDX 頭書きを追加した。
- R40: `places.rejectedOther` の字下げを同じオブジェクト内の鍵にそろえた。
- R41: 保留した値があるときは、ひとことを元の文に戻して欄を離れても `keepNote` が送信を続けるようにし、回帰試験を追加した。

検証:

- `scripts/quiet-run ch31-settle-r37-r41-unit -- bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/FeelView.test.tsx src/__tests__/master-form.test.tsx'` — rc=0、2 files / 73 tests passed（ログ `.superpowers/sdd/logs/20261213-053855-ch31-settle-r37-r41-unit.log`）。

## 2026-12-13 — re-review 4 の未処置と新しい壊れ

- R3 / R25 / R27: `networkidle` は継続通信のため完了しないことを再現した。画面ごとの本文読み出し完了と2フレームを待つ共通処理へ置き換え、全画面の測定を実行できるようにした。
- R28: 送り直し待ちの値がある状態で、上限超過のひとことを欄から離すと送り直しを消していた。ひとことだけを保留するときは既存の送り直しを保持し、直したひとことの送信中も確認に値・送り直し待ちを出すようにした。

検証:

- `scripts/quiet-run ch31-feel-unit -- bash -lc 'cd web && npx vitest run src/__tests__/FeelView.test.tsx'` — rc=0、47 tests passed。
- `scripts/quiet-run ch31-nav-e2e -- bash -lc 'cd web && env -u HARNESS_VERIFY npm run test:e2e -- ch31-nav.spec.ts'` — rc=0、16 passed。既にこの木で起動済みのテスト用stackを再利用した。
- `scripts/quiet-run ch31-feel-e2e -- bash -lc 'cd web && env -u HARNESS_VERIFY npm run test:e2e -- ch31-feel-leave.spec.ts'` — rc=0、18 passed。既にこの木で起動済みのテスト用stackを再利用した。

- 再確認（settle の席で走らせ直し）: `scripts/quiet-run ch31-feel-unit -- bash -lc 'cd web && npx vitest run src/__tests__/FeelView.test.tsx'` — rc=0、47 passed（ログ `.superpowers/sdd/logs/20261213-024543-ch31-feel-unit.log`）。
- 再確認: `scripts/quiet-run ch31-nav-e2e -- bash -lc 'cd web && env -u HARNESS_VERIFY npm run test:e2e -- ch31-nav.spec.ts ch31-feel-leave.spec.ts'` — rc=0、34 passed（1.5m。ログ `.superpowers/sdd/logs/20261213-024554-ch31-nav-e2e.log`）。`open()` の `networkidle` で止まる本は無い。

## 2026-12-13 — re-review 3 の未処置と新しい壊れ

- R23: 滞在の行の値の送信中を別に数え、離れる確かめに未送信の値を添えるようにした。
- R24: ひとことだけが上限を超えた場合は、保存済みの値を保留中の値として数えないようにした。
- R25: 全画面の末尾を測る前に network idle と本文の可視を待つようにした。
- R26: 過去の e2e は `20261213-015406-ch31-settle-e2e-r2.log` のとおり 43 本中 40 passed・3 failed であり、「試験本体は未実行」という以前の記録は誤りだった。今回も完走していない e2e は PASS として扱わない。

検証:

- `scripts/quiet-run ch31-r23-r24-red -- bash -c 'cd web && npx vitest run src/__tests__/FeelView.test.tsx'` — rc=1。追加した R23 / R24 の回帰テストが、修正前の各誤った表示で失敗することを確認した。
- `scripts/quiet-run ch31-settle-typecheck -- bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/FeelView.test.tsx'` — rc=0、46 tests passed。
- `scripts/quiet-run ch31-settle-r23-r25-e2e -- bash -c '… npm run test:e2e -- ch31-nav.spec.ts ch31-feel-leave.spec.ts'` — e2e の完走結果は得ていないため PASS と記録しない。

## 2026-12-12 — re-review 1 の未処置と新しい壊れ

- R3: PC の位置、24 px・横スクロール、気分の確かめの 2 ボタンを、正典が指定する範囲で e2e に追加した。
- R5 / R16: 正典 `collection-coverage` の帯リンクを復元し、CH31 の重複リンク規則には帯を例外として明記した。
- R17: DB を共有する e2e の書き込み日を毎回異なる遠い日にした。
- R18: ひとことと値を同時に含む送信を両方の送信中として数え、確認の一覧に両方を出すようにした。
- R19: 確かめの外へ移ったフォーカスを次の Tab で確かめの先頭へ戻すようにした。
- R15: 既存コミットの題を直すには履歴を書き換える必要があり、プロジェクトのコミット題規約との優先を Q8 として本人へ戻した。

検証:

- `scripts/quiet-run ch31-settle-unit -- bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/outage-band.test.tsx src/__tests__/FeelView.test.tsx'` — rc=0、52 tests passed。
- `scripts/quiet-run ch31-settle-e2e-r18 -- bash -c '… npm run test:e2e -- ch31-feel-leave.spec.ts --grep "値の送信中"'` — rc=0、1 passed。
- `scripts/quiet-run ch31-settle-unit-final -- bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/outage-band.test.tsx src/__tests__/FeelView.test.tsx'` — rc=0、52 tests passed。
- `scripts/quiet-run ch31-settle-e2e-final -- bash -c '… npm run test:e2e -- ch31-nav.spec.ts ch31-feel-leave.spec.ts'` — rc=0、32 passed。
- `scripts/quiet-run ch31-settle-e2e-r16 -- bash -c '… npm run test:e2e -- ch35-outage-band.spec.ts --grep "途切れがあると 1 日"'` — rc=0、1 passed。

## 2026-12-13 — 答えの後の見直し（Q8）

- R15: deep Q8 の本人の答え「既存の履歴を残す」を確認した。既存 commit の題を変えるには履歴を書き換え、レビューと検証の証跡が指す commit ID を変えてしまうため、処置を `rejected` に更新した。以後の commit は `CLAUDE.md` の題の形に従う。

検証:

- `git log --format='%s' 5a99e38..HEAD` — scope 付きの題は既存 commit にあり、Q8 の対象であることを確認した。

## 2026-12-13 — re-review 2 の未処置と新しい壊れ

- R3: 携帯幅で頁末尾を確認する対象を `SCREENS` の全画面に広げ、並びのリンクにフォーカス輪郭が出ることも測るようにした。
- R17: ひとこと送信中に並びから離れる Scenario も毎回異なる遠い日付を使うようにした。
- R18: 上限超過で保留した値を、欄を直してひとことと送るときは値を含む送信として数え、確認に両方を出すようにした。
- R20: 途切れの帯の稼働状況リンクを `requestLeave` 経由にし、書きかけで押すと確かめが出る e2e を追加した。
- R21: 滞在の行の送信を日の値の送信中として数えないようにした。
- R22: Q8 が既存履歴を保つ決定であることを再現し、履歴を書き換えず `rejected` とした。

検証:

- `cd web && npx tsc --noEmit` — rc=0。
- `cd web && npx vitest run src/__tests__/outage-band.test.tsx src/__tests__/FeelView.test.tsx` — rc=0、2 files / 52 tests passed。
- `scripts/quiet-run ch31-settle-e2e-r2 -- bash -c '… npm run test:e2e -- ch31-nav.spec.ts ch31-feel-leave.spec.ts ch35-outage-band.spec.ts'` — テスト用ポート `127.0.0.1:19200` が先行のサーバにより使用中で、stack 起動時に `Address already in use`（試験本体は未実行）。
- `python3 scripts/review_triage.py . ch31-shared-nav-plain-words --no-verdict` — rc=0（`triage: OK`）。

## 2026-12-13 — re-review 5 の NOT ADDRESSED（R25）

- R25: `web/e2e/ch31-nav.spec.ts` の `open()` の待ちを、`#/settings/satellites` と `#/feel` にも当てた。
  - 設定（`#/settings*`）: `export-start` の有効に加え、`satellites-section` の `data-list` が `ok` になるまで待つ。`data-list={list.at}` を `web/src/SatellitesPanel.tsx` の section に足した（一覧が届くと高さが変わり、`#/settings/satellites` は届いた後に scrollIntoView するため）。
  - 気分（`#/feel*`）: `feel-loading` が 0 件、かつ `feel-view[data-ready='true']` か `feel-invalid` が 1 件になるまで待つ（以前は `#/feel/2026-09-12` だけ）。

検証:

- `cd web && npx tsc --noEmit` — rc=0。
- `scripts/quiet-run ch31-settle-e2e-r25 -- bash -c 'cd web && npm run test:e2e -- ch31-nav.spec.ts'` — rc=0、16 passed（ログ `.superpowers/sdd/logs/20261213-025027-ch31-settle-e2e-r25.log`）。
- `scripts/quiet-run ch31-settle-e2e-r25-load -- bash -c 'cd web && npm run test:e2e -- ch31-nav.spec.ts --grep "本文末尾|下端に固定" --repeat-each 3 --workers 3'` — rc=0、6 passed（並走の負荷下。ログ `.superpowers/sdd/logs/20261213-025302-ch31-settle-e2e-r25-load.log`）。

## 2026-12-13 — final review の指摘（R29〜R36）

- R29: `FeelView.tsx` の確かめの一覧の文言 3 つを `messages.ts` の `feel.leavePart` へ移した。`ch31-day-criteria.spec.ts` の `Array<T>` を `T[]` にした。
- R30: `OutageBand.tsx` のリンクに base の style（`color: inherit`・下線・`minHeight: MIN_TARGET_PX` ほか）と `MIN_TARGET_PX` の import を戻した（`requestLeave` の onClick は残す）。
- R31: `ch31-plain-words.spec.ts` の材料に対象の日 0 のソース（達成の先頭）と `named_source: "c01-photo"` の引き継いだソース（稼働状況の 2 番目）を足し、`#/coverage` で「写真 を引き継ぎ」と「—」が出たことを確かめてから検査する。全画面の検査は `waitLoaded()` で読み込み完了の印を待つ。
- R32: マスタ・場所・気分の `rejectedOther` を種別の名前を含まない「受け付けられませんでした」にし、知らない種別の名前は `WhyDetails`（「詳しく」）の中だけに出す。`attributes.ts` に `Problem`・`rejectionProblem`・`kindRejectionProblem`、`places.ts` の `outcomeMessage` は `Problem` を返す。MasterView（主張・種類の名前）・PlaceForms・FeelView の描画を合わせた。
- R33: `noteDirty` の比べる相手を `lastNote` にした（`day`/`phase`/`latest`/`lastNote` を前へ移した）。
- R34: 保留した値の印を `heldValue` の state でも持ち、`valueDirty` に含めた。
- R35: `currentDestination` を `dayFromHash` で判定するようにした。
- R36: PC の並びの測定で途切れの帯を必ず出し、帯が 1 件以上あることを確かめてから比べる。

検証:

- `cd web && npx tsc --noEmit` — rc=0。
- `cd web && npm run lint`（`eslint src e2e --max-warnings 0`）— rc=0（修正前は 5 errors）。
- `cd web && npx vitest run` — 589 tests passed。
- `scripts/quiet-run ch31-settle-e2e-r29-36 -- … npm run test:e2e -- ch31-plain-words.spec.ts ch31-nav.spec.ts ch31-feel-leave.spec.ts ch31-day-criteria.spec.ts ch35-outage-band.spec.ts` — rc=0、53 passed（ログ `.superpowers/sdd/logs/20261213-031032-ch31-settle-e2e-r29-36.log`）。
- 壊した版の確認: `FeelView.tsx` を HEAD の版（`m.rejectedOther(kind)` だけ新しい messages に合わせた）に戻して `ch31-feel-leave.spec.ts --grep "保留したまま離れる|元に戻したら"` — rc=1、2 failed（R34・R33 の e2e がどちらも落ちる。ログ `.superpowers/sdd/logs/*ch31-settle-e2e-r33-34-break2.log`）。その後、修正版に戻して `cmp` で一致を確かめた。
- `scripts/quiet-run ch31-settle-e2e-r29-36-final -- … npm run test:e2e -- ch31-feel-leave.spec.ts ch31-plain-words.spec.ts master.spec.ts places.spec.ts feel.spec.ts` — rc=0、79 passed（修正版で build し直したログ。`.superpowers/sdd/logs/20261213-*-ch31-settle-e2e-r29-36-final.log`）。
- `python3 scripts/review_triage.py . ch31-shared-nav-plain-words --no-verdict` — rc=0（`triage: OK`）。
