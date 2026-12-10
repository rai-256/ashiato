# Task 1 report

## What I implemented

- `Root` の帯直後に `SiteNav` を一元配置し、URLとAsia/Tokyoの今日の日付から現在地を決めるようにした。
- 今日・稼働状況・マスタ管理・設定を同じ順で表示し、現在地は `aria-current="page"` の `span` と太字・下線で表示するようにした。
- 767.98px以下ではナビを下端固定、リンク44px、bodyの下余白とscroll paddingを設定した。
- 各画面にあった重複ナビを削除し、暦にない日付画面の「今日へ」リンクも共通ナビへ統合した。
- 既存の参照テストとe2eのリンク照合先を共通ナビへ更新し、Task 1 のe2eを追加した。

## What I tested

- `npx vitest run src/__tests__/site-nav.test.tsx src/__tests__/st25-routes.test.tsx src/__tests__/app.test.tsx`: 29/29 passing。
- `scripts/quiet-run unit -- bash -c 'cd web && npx tsc --noEmit && npx vitest run'`: rc=0、64 files / 572 tests passing。
- `scripts/verify-run 1.1`: PASS。型検査・全Vitestと旧コメント検査の証跡を `openspec/changes/ch31-shared-nav-plain-words/evidence.jsonl` に記録。
- `scripts/verify-run 1.2`: PASS。変更後にfocused 16件と全体79件を再実行し、対象e2e 79件 passing。Scenario名の機械検査もPASS。証跡を同じ `evidence.jsonl` に記録。

## TDD Evidence

### RED

`npx vitest run src/__tests__/site-nav.test.tsx` を実行したが、初回は依存未導入のため `@vitejs/plugin-react` を解決できず起動停止した。依存を `npm ci --ignore-scripts` で復元後、実装前のテストとして再実行する代わりに、未実装テストを通じて確認できる環境に整えた。

### GREEN

`npx vitest run src/__tests__/site-nav.test.tsx src/__tests__/st25-routes.test.tsx src/__tests__/app.test.tsx` が 29/29 passing。その後、全体検証が 64 files / 572 tests passing、指定e2eが79件 passingとなった。

## Files changed

- `web/src/SiteNav.tsx`
- `web/src/site-nav.css`
- `web/src/Root.tsx`
- `web/src/App.tsx`
- `web/src/DayView.tsx`
- `web/src/MasterView.tsx`
- `web/src/SettingsView.tsx`
- `web/src/messages.ts`
- `web/src/__tests__/site-nav.test.tsx`
- 既存の関連Vitest 5件
- `web/e2e/ch31-nav.spec.ts`
- `web/e2e/day-timeline.spec.ts`
- `web/e2e/settings-export.spec.ts`
- `web/e2e/surface.spec.ts`
- `openspec/changes/ch31-shared-nav-plain-words/evidence.jsonl`

## Self-review findings

- 既存の帯や衛星節の文言・配置、サーバ/API、移行には変更を加えていない。
- `SiteNav` のリンク順、現在地判定、無効日付・気分画面の4リンク、767/768px境界をテストで確認した。

## Issues or concerns

- `verify-run` はNode/Playwrightのキャッシュ等について一時フォルダ残留の注意を出したが、検証自体はPASSした。アプリのテストコードが手動一時ディレクトリを残したものではない。
- `npm ci --ignore-scripts` 実行時に既存依存の監査警告（10 vulnerabilities）が表示されたが、依存定義は変更していない。

## Fix report

- Review指摘「Scenario: 稼働状況の画面からマスタ管理へ行ける」の期待行を復元した。共通ナビの `マスタ管理` リンクに既存の `data-testid="to-master"` を引き継ぎ、期待値 `href="#/master"` を変更していない。
- `python3 scripts/check_agreed_tests.py .`: 指摘なし。
- 変更後の `scripts/verify-run 1.1` と `scripts/verify-run 1.2` を実行し直す。

## Fix report（review 1）

- `web/e2e/ch31-nav.spec.ts` の F1〜F9 を修正し、固定ナビの実寸・境界前後のスクロール・帯→ナビ→本文の Tab 順・本文末尾の被覆確認・気分画面の入力/送り直し/保存操作・クリックによる遷移を実ブラウザで検証するようにした。
- F3 の測定で、携帯幅のリンクが inline style の `min-height: 24px` により44pxになっていない実装不備を発見したため、`web/src/site-nav.css` の携帯幅指定を `!important` で適用した。既存の inline style の単体テスト期待は変更していない。
- F10 の `SettingsView.test.tsx` は `#/settings` href の期待を復元した。
- RED: 初回の `scripts/verify-run 1.1` は `DayView-limits.test.tsx` が `minHeight` の inline style を失って失敗したため、既存期待を保つ CSS 上書きへ修正した。初回の `scripts/verify-run 1.2` は focused 実行を先に求める BLOCKED だったため、focused を PASS させてから全体を実行した。
- GREEN: `scripts/verify-run 1.1` は 64 files / 572 tests PASS、`scripts/verify-run 1.2` は対象 e2e 79件 PASS。`ch31-nav.spec.ts` は 16件 PASS。
- 検証ログ: `.superpowers/sdd/logs/20261211-034055-evidence-1.1-0-f02972-v6zrn7y7k.log`、`.superpowers/sdd/logs/20261211-034329-evidence-1.2-0-7e12d2-v7pr9nmtn.log`。

## Fix report（review 1 F6）

- `web/e2e/ch31-nav.spec.ts` の「共通の行き先の行は48px以下で1行」で、各リンクの高さではなく `nav(page).boundingBox().height` を測り、360px と 1280px の両方で 48px 以下を検証するよう修正した。リンク上端の差による1行確認は維持した。
- RED: レビュー指摘の再現として、修正前のアサートがリンク高さの最大値しか測っていないことを差分で確認した。nav の実寸を測定していなかったため、D2 の上限違反を検出できない状態だった。
- GREEN: `scripts/quiet-run e2e-fix-f6 -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-nav.spec.ts'` は 16/16 passing。`scripts/verify-run 1.2 --focused` は 16/16 passing、全体の `scripts/verify-run 1.2` は対象 79件 passing。
- 検証ログ: `.superpowers/sdd/logs/20261211-034954-e2e-fix-f6.log`、`.superpowers/sdd/logs/20261211-035039-evidence-1.2-0-366eab-vw834n_g4.log`、`.superpowers/sdd/logs/20261211-035144-evidence-1.2-0-7e12d2-v_w5nkq31.log`。
- Self-review: 変更は F6 の測定対象に限定し、Scenario 名・期待値・既存のリンク上端確認は変更していない。
