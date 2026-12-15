# CH38 —— 衛星が本体の導いた結果（滞在の場所・場所ごとの期間・日ごとの稼働）を読めるようにする

change: `openspec/changes/ch38-satellite-derived-reads/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D2（仮）. 材料は承認・印・欄の除去を当てた後の値で、読めない記録は使わない
- D3（仮）. 読み出しの関数を 2 つの呼び方に分け、導いた結果のエンドポイントも同じ関数を通す
- D5（仮）. 台帳の表に列を足す（エンドポイント・使った種類・記録の行の役割）
- D6（仮）. `used` の行の表現のハッシュは、記録を読むエンドポイントで返したときのバイト列から作る
- D7（仮）. 当て方は `places.rs` の純粋な関数を使い、材料の組み方だけを足す
- D8（仮）. 最初に居た日と比べた期間の始まりは、本体が導いた滞在だけから計算する
- D10（仮）. 場所ごとの期間はページで区切らず、最初に居た日の順に並べる
- D11（仮）. 滞在の場所のカーソルはエンドポイントを持ち、記録を読むエンドポイントのカーソルと混ぜない
- D12（仮）. 滞在の場所の 1 ページの場所の材料は、読める場所の記録の全部
- D13（仮）. 名前の無い所は本体の画面と同じまとめ方で作り、まとまりに最初に入った滞在の識別子で呼ぶ
- D14（仮）. 滞在の場所の 1 ページの計算には、そのページの最後の滞在までに始まる滞在を全部使う

全 Task の ledger に `Ruling:` の行は無い。

## Task

7 Task のうち、埋めた Task は 7 本。

残した項目:
- 8.1（人間の確認待ち（確認バッチが持つ））: 8.1 本人の DB で、本体が導いた滞在（`s01-stay`・`origin='derived'`・消していないもの）の全期間の件数と、本体の場所の記録（`s01-place`）の件数を数え、`GET /satellite/v1/place-periods` 1 回あたりの台帳の `used` の行の数（滞在の数＋場所の記録の数）と、`GET /satellite/v1/stay-places` で直近の 1 週を読む 1 ページあたりの `used` の行の数（そのページの最後の滞在までに始まる滞在の数＋場所の記録の数。D14（仮））と、場所ごとの期間の `places` の件数（登録した場所と名前の無い所の合計。D10（仮））とバイト（1 行 271 B で見積もる）を design の「Risks」に「1 回の量:」で始まる行として書く。lookback が週に 1 回ずつ呼ぶとしたときの年の量が ST45 の年 約 48 GB の 1 割を超えるなら、D5（仮）の形は保ち、`docs/handoff/ST31.md` に申し送る（design D5（仮）・D10（仮）・D12（仮）・D14（仮））

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_ledger_ && test "$(cargo test -p ashiato-server ch38_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head 1786b4d）
- 1.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_ && test "$(cargo test -p ashiato-server st45_ -- --list 2>/dev/null | grep -c ": test$")" -ge 78'` → rc=0（PASS・head 1786b4d）
- 1.1 `tools/check-migrations.sh` → rc=0（PASS・head 1786b4d）
- 1.1 `scripts/quiet-run immutable -- tools/check-immutable.sh` → rc=0（PASS・head 1786b4d）
- 2.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_gate_ && test "$(cargo test -p ashiato-server ch38_gate_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head 120e70d）
- 2.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_ && test "$(cargo test -p ashiato-server st45_ -- --list 2>/dev/null | grep -c ": test$")" -ge 78'` → rc=0（PASS・head 120e70d）
- 3.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_calc_ && test "$(cargo test -p ashiato-server ch38_calc_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8 && scripts/quiet-run ct -- cargo test -p ashiato-server places_tests:: && test "$(cargo test -p ashiato-server places_tests:: -- --list 2>/dev/null | grep -c ": test$")" -ge 150'` → rc=0（PASS・head f000a43）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_stay_places_ && test "$(cargo test -p ashiato-server ch38_stay_places_ -- --list 2>/dev/null | grep -c ": test$")" -ge 14'` → rc=0（PASS・head ce673f8）
- 4.1 `scripts/quiet-run contract -- tools/check-satellite-contract.sh` → rc=0（PASS・head ce673f8）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_ && test "$(cargo test -p ashiato-server st42_ -- --list 2>/dev/null | grep -c ": test$")" -ge 36 && scripts/quiet-run ct -- cargo test -p ashiato-server st38_declare_ && test "$(cargo test -p ashiato-server st38_declare_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` → rc=0（PASS・head ce673f8）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_place_periods_ && test "$(cargo test -p ashiato-server ch38_place_periods_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` → rc=0（PASS・head 1779c0c）
- 5.1 `scripts/quiet-run contract -- tools/check-satellite-contract.sh` → rc=0（PASS・head 1779c0c）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_ && test "$(cargo test -p ashiato-server st42_ -- --list 2>/dev/null | grep -c ": test$")" -ge 36'` → rc=0（PASS・head 1779c0c）
- 5.1 `bash -c 'cargo run -q -p ashiato-server --bin satellite_api -- contract 1 | jq -e ".info.version == \"1.3\" and (.paths | has(\"/satellite/v1/stay-places\")) and (.paths | has(\"/satellite/v1/place-periods\"))" >/dev/null'` → rc=0（PASS・head 1779c0c）
- 6.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_audit_ && test "$(cargo test -p ashiato-server ch38_audit_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15 && scripts/quiet-run ct -- cargo test -p ashiato-server access_ && test "$(cargo test -p ashiato-server access_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` → rc=0（PASS・head cf7e747）
- 7.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` → rc=0（PASS・head 7c45527）

## レビュー（`review/code.md`）

- 指摘 16 件（fixed 15・rejected 1）
- 処置の re-review: 3 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
