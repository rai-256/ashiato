# CH44 上流 — インストーラが更新係に状態の置き場の update フォルダの読みを付けている違反を直す

インストーラが `C:\ProgramData\ashiato\update` に更新係のアカウント（`NT SERVICE\ashiato-updater`）の読みを付けていて、正典 distribution の
「更新係のアカウントに、状態の置き場の読み書きを付けない」に反している（CH43 の PR #522 の CI run 49616288008 で見つかった）。
更新係のプログラムは update フォルダを開かないので、正典に例外は足さず、項目を外して既に入っている PC からも消す。

## 深掘りで本人が決めたこと

第 1 回の Q1・Q2 は答え待ち。仕様は推奨の答えで先に書いた（答えが違えば design の「答えに依る部分」の表の部分だけを差し替える）。

- Q1（推奨）: 版を上げる更新と、同じ版の走らせ直しの両方で消す
- Q2（推奨）: 判定の 1 行（`update-check-install.sh`）を CH43 と同じ字面で CH44 にも入れ、CH44 の CI で緑を見る。直す前の赤は CH43 の CI で出ている
- 前提: CH43 の深掘り Q5（2026-12-16）の本人の決定「別の change で直し、CH43 は待つ」

## 仮決め（design の（仮）。台帳 `provisional.jsonl`）

- D2（仮）: 消す命令は、更新の置き場があり更新係が登録されているときだけ、更新の置き場 1 つに `/remove:g` でかける（`/T` なし）。未登録の SID は icacls が 1332 で落ちる（ST58 の `ba0970130`。深掘りの時点の前提を spec の段で訂正した）
- D3（仮）: 既に入っている PC が直ることは、CI の更新の試験で先に項目を付けてから更新・走らせ直しをして確かめる（場面 2 つ）
- D4（仮）: 直す前の赤は CH43 の run と D3 の前準備で見て、CH44 の PR では緑を見る（Q2 の A の文もこの形に直してから本人に渡す）
- D6（仮）: 直す前の版のインストーラが項目を付け直すことは防がず、`docs/install.md` に 1 行書く

## capability

前倒しなし（`distribution` の MODIFIED 1。Requirement に 1 文と IF の 1 文、Scenario 4 本を足した）。

## tasks

4 Task（実装の項目 6）と人間の確認待ち 2（どちらも `> 物理: deploy`。PR の CI と、本番に入れた後の icacls の記録を AI が確かめる）。

## レビュー

- 深掘りの問いの検査（review/deep.md）: 5 件。fixed 4（問い・前提の表へ）・escalated 1（R5: update フォルダの ACL と状態の置き場の正典のずれは範囲の外に置くと note で本人に見せた）
- 仕様の検査（review/spec.md）: 10 件。fixed 9・escalated 1（R1: Q2 の A の文が design D4（仮）と食い違っていたので、本人に聞く前に問いを直した）

🤖 Generated with [Claude Code](https://claude.com/claude-code)
