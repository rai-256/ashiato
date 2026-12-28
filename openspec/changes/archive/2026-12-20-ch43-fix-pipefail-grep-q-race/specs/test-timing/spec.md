## ADDED Requirements

### Requirement: install-check.sh の --list の名前の照合は、grep が先に読み終えても結果を変えない

THE SYSTEM SHALL `tools/release/install-check.sh` の `--list` の名前の照合を、pipefail の下で、grep が入力を最後まで読む形で行う
（`-q`・`--quiet`・`--silent` と、早く抜ける `-m`・`-l`・`-L` を付けず、標準出力を捨てる）。
照合は、一覧に名前の行があれば成功・無ければ失敗とし、一覧を出す命令が失敗したときは、名前の行があっても失敗とする（いまの pipefail の判定と同じ）。
一覧の大きさと、一覧を出す命令と grep のどちらが先に終わるかで、照合の結果を変えない。
`install-check.sh --self-test` は、この照合を大きな一覧で確かめ、照合を `grep -q` の形に戻すと同じ入力で落ちることも確かめる。
あわせて、同じ形の否定の判定（`! <命令> | grep <語> >/dev/null`）が、大きな出力の先頭の語を見つけることを確かめる（CI の grep がこの形で入力を最後まで読むことの確かめ）。
導出元: CH43

#### Scenario: 大きな一覧の先頭の名前でも、--list の名前の照合は通る

- **WHEN** 先頭の行が照合する名前で、その後に 20,000 行が続く一覧を、`install-check.sh --self-test` が `--list` の名前の照合と同じ関数で、pipefail の下で 20 回照合する
- **THEN** 20 回とも照合は成功する

#### Scenario: 一覧に無い名前は、--list の名前の照合で失敗する

- **WHEN** 20,000 行の一覧のどの行とも一致しない名前を、同じ関数で照合する
- **THEN** 照合は失敗する

#### Scenario: パイプの左の命令が失敗したら、名前が一致していても照合は失敗する

- **WHEN** 照合する名前の行を出した後で終了コード 3 で終わる命令の出力を、同じ関数で pipefail の下で照合する
- **THEN** 照合は失敗する

#### Scenario: 照合を grep -q の形に戻すと、大きな一覧の照合が落ちる

- **WHEN** `install-check.sh --self-test` が、照合の関数の中の 1 行だけを `grep -Fxq` の形に戻した使い捨ての写し（関数の外は元と同じ）を作り、その写しの関数で、先頭の行が一致する 20,000 行の一覧を pipefail の下で 20 回照合する
- **THEN** 1 回以上、照合が失敗する

#### Scenario: 最後まで読む形の否定の判定は、大きな出力の先頭の語を見つける

- **WHEN** 先頭の行に探す語があり、その後に 20,000 行が続く出力を、`install-check.sh --self-test` が否定の形の判定（`! <出力> | grep <語> >/dev/null`）に pipefail の下で 20 回通す
- **THEN** 20 回とも、語があると判定する（否定の判定は偽になる）

### Requirement: 先に読み終える命令を書き換えた形は、pipefail の下で大きな出力でも落ちず、書き換える前と同じ行を返す

THE SYSTEM SHALL `tools/` のスクリプトで `| head -n <X>` を書き換えた形（`awk -v n=<X> 'NR<=n'`）と、`| awk '…{…; exit}'` を書き換えた形
（プログラムの先頭に `_done { next }` を足し、`exit` を `_done = 1; next` に替えた形）が、pipefail の下で、左の命令の出力の大きさに関わらず成功し、
書き換える前と同じ行（先頭の `<X>` 行・最初に一致した行）を返すことを、`install-check.sh --self-test` で確かめる。
導出元: CH43

#### Scenario: head を書き換えた形は、大きな出力でも落ちない

- **WHEN** 先頭の行の後に 20,000 行が続く出力を、`install-check.sh --self-test` が `awk -v n=1 'NR<=n'` に pipefail の下で 20 回通す
- **THEN** 20 回とも終了コードは 0 である

#### Scenario: head を書き換えた形は、大きな出力の先頭の行だけを返す

- **WHEN** 先頭の行の後に 20,000 行が続く出力を、`install-check.sh --self-test` が `awk -v n=1 'NR<=n'` に pipefail の下で通す
- **THEN** 出力は先頭の 1 行と同じである

#### Scenario: awk の exit を書き換えた形は、大きな出力でも落ちない

- **WHEN** 先頭の行に探す語があり、その後に 20,000 行が続く出力を、`install-check.sh --self-test` が `awk '_done { next } /<語>/ { print; _done = 1; next }'` に pipefail の下で 20 回通す
- **THEN** 20 回とも終了コードは 0 である

#### Scenario: awk の exit を書き換えた形は、最初に一致した行だけを返す

- **WHEN** 探す語を含む行が先頭と途中に 1 つずつある 20,000 行を超える出力を、`install-check.sh --self-test` が `awk '_done { next } /<語>/ { print; _done = 1; next }'` に pipefail の下で通す
- **THEN** 出力は先頭の、最初に一致した 1 行と同じである
