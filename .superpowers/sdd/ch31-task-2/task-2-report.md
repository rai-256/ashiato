# Task 2 実装報告

## 実装したこと

- `FeelView` の見出し上に対象日の一覧へ戻るリンクを追加した。日付なしは暦の今日、暦に無い日付の `FeelInvalid` には表示しない。
- ひとこと・未送信の値・送り直し待ち・送信中を離脱確認の判定対象にした。
- `role="alertdialog"` の画面内確認を追加し、残る側へのフォーカス、Escape、44 px の破棄操作、24 px の残る操作を実装した。
- 画面内の共通ナビ、上部帯、ログアウトから `FeelView` の離脱確認を通る `LeaveProvider` / `useLeave` を追加した。
- 送っていない入力がある間だけ `beforeunload` を登録した。ブラウザの戻る・進むは変更していない。
- 指定された 13 Scenario の e2e 台本と、確認判定のユニットテストを追加した。

## テスト結果

- `scripts/verify-run 2.1`: PASS、64 files / 574 tests。
- `scripts/verify-run 2.2`: PASS、79 e2e tests。
- focused e2e: PASS、13/13。
- Scenario 印の検査: PASS。

## TDD Evidence

### RED

先に `web/src/__tests__/FeelView.test.tsx` に戻るリンクと確認の期待を追加し、
`npx vitest run src/__tests__/FeelView.test.tsx --reporter=dot` を実行した。
戻るリンク未実装のため、`Unable to find an accessible element with the role "link" and name /一覧へ戻る/` で 2 件が失敗した。これは追加した振る舞いがまだ無いことによる期待どおりの失敗だった。

### GREEN

実装後、対象テストは `2 files passed / 70 tests passed`。
最終的に `scripts/verify-run 2.1` と `scripts/verify-run 2.2` がともに PASS した。

## 変更ファイル

- `web/src/FeelView.tsx`
- `web/src/leave.tsx`
- `web/src/Root.tsx`
- `web/src/SiteNav.tsx`
- `web/src/UpdateBand.tsx`
- `web/src/OutageBand.tsx`
- `web/src/ApprovalBand.tsx`
- `web/src/session.tsx`
- `web/src/messages.ts`
- `web/src/__tests__/FeelView.test.tsx`
- `web/e2e/ch31-feel-leave.spec.ts`
- `openspec/changes/ch31-shared-nav-plain-words/evidence.jsonl`

## 自己レビュー・懸念

- 既存の保存・送り直し・ひとことの挙動を変更せず、離脱判定だけを追加した。
- e2e 検証後も固定日付の記録が他テストへ影響しないよう、寸法・フォーカス Scenario は専用の未来日を使っている。
- `verify-run` はハーネスの updater / compile cache / Playwright cache の一時残留警告を出したが、検証結果は PASS だった。

## Fix round 1

### 対応

- F1: guard がある場合に action を二重実行しないよう `requestLeave` を修正。
- F2: `LeaveProvider` を `Gate` の外へ移し、ログアウトにも確認を適用。
- F3: 共通ナビ・帯・ログアウトからの送信中離脱で到着後に移れるよう待機状態を設定。
- F4: 上限超過と送り直し待ちの確認判定をユニットテストへ追加。
- F5: 前後の日・暦・ログアウトの各経路を送り直し待ちの e2e で検証。
- F6: 確認の添え書きを、実際に送れていない項目に応じて生成。
- F7: 送信中 e2e の書き込み対象を乱数で選ぶ遠い日へ変更。
- F8: 360 px と 1,280 px の両方で残る操作の寸法と activeElement を検証。
- F10: 外部リリースリンクの新しいタブ遷移を維持し、離脱確認の対象から除外。
- blur 起点の送信が確認操作を先に閉じないようにし、FR-36 の送信自体は維持。

### Fix round 1 の検証

- `scripts/verify-run 2.1 --focused`: PASS、72 tests。
- `scripts/verify-run 2.1`: PASS、64 files / 576 tests。
- `scripts/verify-run 2.2 --focused`: PASS、13 e2e tests、Scenario 印 PASS。
- `scripts/verify-run 2.2`: PASS、79 e2e tests。

### Fix round 1 の自己レビュー

変更範囲はレビューで開いていた F1〜F10 に限定した。`git diff --check` も通過しており、検証ログにはハーネスの一時キャッシュ残留警告があるが、テスト結果自体は PASS だった。
