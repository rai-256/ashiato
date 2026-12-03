# 機械が承認した検証コマンドの訂正の確かめ（手 7）

## 1.1 2026-12-03T03:53:31+00:00
- 壊したもの: 2 通り、1 つずつ壊して走らせた。(a) `tools/release/dll-import-exceptions.txt:12` の使わない言語の拡張の行（`pgsql/lib/pgxml.dll	libxslt.dll`）を消した。訂正で数え方を変えた所（pgxs の 9 行を除いて 10 を数える）が狭まっていないかを見るため。(b) `tools/release/fake-pe.py:108` の `dlls = args[2:]` を `args[2:][:-1]` にして、読み込む DLL の最後の 1 つを書かないようにした
- 実行: ./openspec/changes/ch28-bundle-vcruntime140-1/verify-1.1.sh
- 結果: 落ちた
- 補足: (a) rc=1・`使わない言語の拡張の行が 10 でない: 9`。(b) rc=1（`DLL Name:` が 3 でない `test` で `set -e` で止まる。メッセージは無い）。壊す前は rc=0・`OK: 1.1`。どちらも戻した後、`git status --porcelain` と `git diff` が壊す前と同じこと（cmp で一致。md5 13e54095…・c3fbef92…）、rc=0 に戻ることを確かめた。新しい入口は pgxs の 9 行の中身は数えない。その行を守るのは 4.2（本物の zip を本番の表で通す。code.md 手 4 で 19/19 の行の削除が rc=1）
