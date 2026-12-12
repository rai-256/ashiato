# CH21 settle report

- R40: `scripts/verify-run 10.1` を sandbox 内で実行し、`/dev/kvm` 不可で `BLOCKED_INFRA` を記録した。sandbox 外の再実行も開始したが、この実行枠では PASS/FAIL の確定記録を得られなかったため、PASS を主張せず escalated とした。
- R41: `timeout --foreground` にして、戻らない偽の `wsb exec` が上限で rc=124 になる自己試験を加えた。
- R42: 非テスト環境変数の口を外し、ready の予算を `tsukau.json` から読み、インストーラの timeout 時も診断出力を消す前に返すようにした。
- R43: 空の `box.ns` を残さない原子的な記録へ変更した。
- R44: ExistingLogin が connect 直後には数秒間空で返る実測を premises と D4 に記録した。
- R45: Unicode の自己試験期待値を Python で作り、PC server port を共有化し、D22 の実引数と画面確認の再試行を整えた。

検証:

- `tools/tsukau/public-title.sh --self-test`: PASS（14 checks）
- `tools/tsukau/env-hook.sh --self-test`: 実行枠の終了までに後半ケースの完走結果を回収できず、完了判定には用いない。
- `scripts/verify-run 10.1`: BLOCKED_INFRA（sandbox 内では `/dev/kvm` を開けない）。
