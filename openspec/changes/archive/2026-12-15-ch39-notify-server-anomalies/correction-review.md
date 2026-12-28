# 機械が承認した検証コマンドの訂正の確かめ（code_verify 手 7）

## 7.3 2026-12-12T12:27:53+00:00
- 壊したもの: CH35 の PC の途切れの通知で「自分のソースの `not_sending` を通知から除く」を、何も除かない形にした（`crates/collector-windows/src/outage_notice.rs:99` の filter の条件の頭に `false &&` を足した。試験のファイルには触れていない。走らせた後に `git checkout` で戻し、壊す前と `git status --porcelain`・`git diff` がどちらも空で同じであることを `cmp` で確かめた）。参考: 先に「戻ったら通知を消す」（同じファイルの `:139` の `Dismiss`→`Nothing`）を壊したときは 77 本とも通り rc=0 だった。これは訂正のせいではない。旧と新はどちらも同じ `--lib ch35_` を走らせていて、違うのは本数の下限（90→77）だけなので、旧のコマンドでも同じく通る
- 実行: ./openspec/changes/ch39-notify-server-anomalies/check-ch35-unchanged.sh
- 結果: 落ちた
