# CH32 の設計

軽い路（`reason: same`）。決めることは、CI の同時実行の組の形・依頼の (1) と (2) のどちらで直すか・費用の 3 つ。どれも ci.yml の数行を戻せば元に戻る（`loss` なし）。

## Decisions

### D1（仮）. main への push は commit ごとの組、PR は ref ごとの組。字面を 1 つに決める

ci.yml の workflow の単位の `concurrency` を、次の字面にする（`cancel-in-progress` は今の `true` のまま）:

```yaml
concurrency:
  group: ${{ github.event_name == 'push' && format('ci-push-{0}', github.sha) || format('ci-{0}', github.ref) }}
  cancel-in-progress: true
```

- main への push は `ci-push-<SHA>` の組に入る。組は commit ごとに違うので、後の push の run が前の run を取り消さず、待たせもしない（premises P2）。
  `cancel-in-progress: true` は、組の中にほかの run が無いので main の push には効かない
- PR（`pull_request`）は今と同じ `ci-refs/pull/<番号>/merge` の組に入り、同じ PR に後の push が来れば走っている run を取り消す（PR の二重トリガの畳みは今のまま）
- `on` は `push: { branches: [main] }` と `pull_request` だけなので、`push` は main への push に限られる
- 採らない形: 組を ref のままにして `cancel-in-progress: false` だけにする。同じ組の待ちは 1 本しか持てず、コードの merge の run が走っている間に
  文書だけの merge と次の merge が続くと、待っている方が取り消される（premises P1）。取り消される run が変わるだけで、不具合は残る
- 検査 `tools/check-ci-ch32-concurrency.sh` はこの字面と完全に一致するかを見る（式を解釈しない。字面を決めておけば、検査と実装が食い違わない）。
  job の単位の `concurrency` が無いことも見る（job に組があると、workflow の組と別に取り消しが起きうる）

反転条件: GitHub が組の待ちを 2 本以上持てる設定を出し、それで main の run を取り消さずに順に流せるなら、そちらへ替えてよい（今は採らない）。

### D2（仮）. 依頼の (1) だけで直し、(2)（印が無い間の比べる起点の見直し）はしない

依頼は「どちらか一方で十分なら最小の方を選び、理由を書く」とした。(1) を選ぶ。

- 足りる理由: (1) の後は、製品に触れる merge の run が後の push で取り消されない。その run が成功すると、番号付けは first-parent の親からの差分で製品の変化を見つけ、
  最初の番号を付ける（正典 distribution の `IF 番号の印がまだ 1 つも無い` の文）。それより前の取り消された merge の中身も、その commit の木に入っているので番号に乗る。
  一度印が付けば、以後は印からの差分で決まり、取り消し・失敗の後の文書だけの merge にも番号が付く（正典の Scenario「取り消された merge の中身は、後の文書だけの merge の番号に入る」）
- この change 自身が `.github/workflows/ci.yml` と `tools/` に触れるので、製品の変更に数える（premises P5）。この change の merge の run が成功すれば、それが最初の番号になる見込み
- (2) を選ばない理由: 正典の Requirement「main の commit には、CI が通り、前の番号から製品が変わったときだけ次の番号を付ける」の `IF 番号の印がまだ 1 つも無い THEN … first-parent の親からの差分で決める` を書き換える（MODIFIED）ことになり、番号付けの振る舞いが変わる。軽い路では扱えない
- 依頼の試験（`version.sh` の自己試験で、文書だけの commit に番号が付く）は (2) の試験なので書かない。(1) は、直す前の ci.yml で落ち、直した後に通る形の検査で固定する（tasks 1.1・1.2）
- 残る穴: 印が 1 つも無い間に、(a) 製品に触れる merge の run が**落ちた**、または (b) 番号付けの順番待ち（`number.yml` の組 `number`。待ちは 1 本）で、製品に触れる commit の番号付けが後の文書だけの commit の番号付けに入れ替わった、
  のどちらかが起きると、その中身は次に製品に触れる merge の run が成功するまで番号に乗らない。(b) は前の番号付けが走っている間にしか起きない

反転条件: この change の merge の後、製品に触れる merge の run が成功したのに `build-*` の印が 1 つも付かない（確認バッチ 4.1 (2)）なら、(2) を別の change で扱う（通常の路。正典の文を書き換えるので本人の判断が要る）。

### D3（仮）. 費用の増え方を受け入れる

これまで後の push で途中で止まっていた main の run が、最後まで走る。

- コードの merge X の直後に文書だけの merge Y が来ると、Y の run は「前に成功した main の push の run」の commit からの差分で出し分ける（`ci.yml` の `prev` の段・`tools/release/changes.sh base`）。
  X の run がまだ走っていれば基準は X より前の成功になり、差分に X のコードが入るので、Y でもコードの job が走る（premises P6）。X と Y の両方でコードの job が最後まで走る
- これまでも Y はコードの job を走らせていた（取り消された X を試すため。正典の Scenario「取り消された run の後の文書だけの merge でも、コードの job が走る」）。増えるのは X の run が最後まで走る分
- Actions の月の枠を使い切ったことがある（ci.yml の注記。2026-09-19）

反転条件: main の run の分が月の枠を圧迫する（月の途中で枠の残りが半分を切る）なら、文書だけの merge の run が、走っている main の run の commit を基準に含めてコードの job を省く形を、別の change で考える。
