# tools/smoke.d/

Story ごとの `tools/smoke.sh` の節。`tools/smoke.sh` の末尾が名前の順に、同じ shell の中で `.` で読む。

- 名前は `YYYYMMDDHHMM_st<NN>-<slug>.sh`（作成時刻。移行と同じく連番にしない —— 並走する Story が番号を取り合う）
  change の節は `YYYYMMDDHHMM_ch<NN>-<slug>.sh`
- 使える変数・関数は `tools/smoke.sh` の末尾の注記のとおり。節の中で `exit` しない（後ろの節が走らない。落とすときは `exit 1` だけ）
- `tools/smoke.sh` の本体には書き足さない（並走する Story がみな末尾を取り合い、どの 2 本を合わせても衝突した。2026-10-15）。
  `feat/st*` が本体の末尾（最後の節の後ろ）に書き足すと `tools/check-shared-appends.sh` が落とす（途中の既存の節の中身を直すのは通す。**本体の途中に新しい節の見出し**（`# ==== ST<NN>` / `echo "== ST<NN>:` など）を足しても落とす。読む口のかたまりをそのまま動かすだけは通す）
