# CH32 の前提

| 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|
| P1. workflow の `concurrency` は、同じ組に走っている run 1 つと待っている run 1 つまでしか持たない。新しい run が組に入ると、待っている run は取り消される（`cancel-in-progress: false` でも） | design D1（組を ref のままにして `cancel-in-progress` だけを false にする形を採らない理由） | GitHub の公式文書を読む | 「同じ組で走るのは 1 つ・待つのも 1 つで、新しいものが入ると待っているものは取り消される」と書いてある | 公式文書（https://docs.github.com/en/actions/writing-workflows/choosing-what-your-workflow-does/control-the-concurrency-of-workflows-and-jobs） | 2 |
| P2. 組の名前が run ごとに違えば、ほかの run を取り消さず、待ちもしない | design D1（main の push を commit ごとの組にする） | 同じ公式文書 | 取り消しと待ちは同じ組の中でだけ起きる | 公式文書（同上） | 2 |
| P3. 今の main で、製品のコードを変える merge の CI が、後の文書だけの merge の push で取り消されている | この change が直す不具合そのもの | 依頼の事実（2026-12-05 に本人が確認。例 fe6369e00 #421・5ebfc81f1 #409）と、`.github/workflows/ci.yml` の `group: ci-${{ github.ref }}`・`cancel-in-progress: true` | ci.yml の 6〜8 行目がそのとおり | 実物（ci.yml）＋依頼 | 3 |
| P4. 番号の印が 1 つも無い間、番号付けは first-parent の親からの差分で「製品が変わったか」を決める | design D2（(1) だけで足りる理由と、足りない場合） | 正典 `openspec/specs/distribution/spec.md` の Requirement「main の commit には、CI が通り、前の番号から製品が変わったときだけ次の番号を付ける」 | `IF 番号の印がまだ 1 つも無い THEN … first-parent の親からの差分で決める` | 正典 | 2 |
| P5. この change 自身の差分（`.github/workflows/ci.yml`・`tools/check-ci-ch32-*.sh`）は「製品」に数える | 完了の判定 6（この change の merge の run が成功すれば最初の番号が付く見込み） | `echo .github/workflows/ci.yml \| tools/release/changes.sh code` | rc=0（製品） | 実物（2026-12-05 に走らせた） | 4 |
| P6. 文書だけの merge の run は、前に成功した main の run の commit からの差分で出し分ける。コードの merge の run が走っている間は、その前の成功が基準になり、コードの job も走る | design D3（費用） | `.github/workflows/ci.yml` の `prev` の段と `tools/release/changes.sh base` を読む | `status=success&per_page=1` の最新の成功の commit を基準にし、祖先なら差分を取る | 実物（ci.yml の `prev`・changes.sh の `base()`） | 3 |

失われるもの（`loss`）のある決定は無い（CI の定義の 1 か所を変えるだけで、戻せば元に戻る）。
