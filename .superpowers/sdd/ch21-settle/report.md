# CH21 settle report

- R1: `tools/tsukau/public-title.sh --self-test` rc=0。ホーム表現・手元の実行結果の印・IPv6 を含む題を伏せる。
- R2: 手で呼ぶ席にだけ `adb` が残る条件を文書と携帯の案内に明記した。確認バッチの席だけが `phone.sh` を使う。
- R3: 候補の手動処置を testing.md と候補がある段落に記載。 `tools/tsukau/verify-batch.sh --self-test` rc=0。
- R4: 依頼の対応を処置 #338、`seat_hide` #337 に訂正した。
- R5: CIDR 全体が私用・CGNAT・リンクローカル・私設網と重なる場合を落とし、広い CIDR の自己試験を追加。 `tools/tsukau/env-hook.sh --self-test` rc=0。

- `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` rc=0。
- `python3 scripts/review_triage.py . ch21-trial-use-before-verify --no-verdict` は R1〜R5 を通過した。この回の対象外である R6〜R14 が未処置として残る。
