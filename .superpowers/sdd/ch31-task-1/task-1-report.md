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
