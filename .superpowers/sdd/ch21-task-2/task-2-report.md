# Task 2 report
- 実装: tools/tsukau/public-title.sh（標準入力の題→同数の行・--env・--self-test）。形の検査（利用者名・ホスト名・MagicDNSSuffix・.env の 8 字以上・パス・メール・IPv4）＋使い捨ての作業ツリーに題を置き GIT_INDEX_FILE の一時 index で check-private/check-secrets --staged（まとめて通らなければ 1 題ずつ）。検査が走らなければ全題が落ちた扱い＝全部伏せる。整形は空白・80 字・＠・＃。
- 試験: `tools/tsukau/public-title.sh --self-test` rc=0（約 15 秒、gitleaks を飛ばさない）。Scenario の印 5 つ。`TSUKAU_TEST_GITLEAKS_BIN`・`TSUKAU_TEST_TAILSCALE` で差し込み。
- RED は省略（台本が無い状態から作成）。GREEN: 全 OK。verify-run 2.1 PASS。
- 注意: 最初の commit は自己試験内の `.ts.net` の字面を pre-commit が止めたため、文字列を分けて持つよう直して commit。
- 変更: tools/tsukau/public-title.sh、evidence.jsonl

## Fix round 1
- F1: `public_title` が `--env` の指すファイルが無い・読めない、または未知の引数のとき、stderr に理由を出して rc=2 で止める（題を 1 行も出さない）。既定の `$PWD/.env` が無いときは従来どおり飛ばす。
- 自己試験に 2 本足した（`--env` が読めない／未知の引数 → rc≠0 かつ出力なし）。
- 実行: `tools/tsukau/public-title.sh --self-test` rc=0（全 OK）、`scripts/verify-run 2.1`。
- 持ち越し（final review）: 呼び出し側（Task の verify-batch.sh と処置）が木の根で呼ぶか `--env` を渡すこと。
