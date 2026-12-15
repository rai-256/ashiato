# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: same（振る舞いが変わらない）
- 申告の根拠: web/package-lock.json の開発用の間接依存 cross-spawn（eslint が ^7.0.6 で使う）を 7.0.6 から 7.1 系へ上げるだけ。7.1 系の依存（path-key・shebang-command・which）の指定は 7.0.6 と同じなので、ほかの項目は動かない見込み。配る画面には入らず、web/package.json・eslint の版・例外の表（osv-scanner.toml）・製品のコード・API・移行に触れないので、製品の振る舞いは変わらない。何を・どこまで・完了の判定は依頼で決まっている
- 触れる予定のパス: web/package-lock.json / docs/changes/CH27.md

# 深掘り（下流・第 1 回）

> /code-review の R4（review/code.md）: この枝の commit のうち、本文に「なぜ」が無いものがある。CLAUDE.md の commit の規則（`feat:` / `fix:` / `docs:` / `chore:` + 日本語 1 行、本文に「なぜ」）に合わない。直すには履歴を書き換える（後の commit の番号が全部変わる）ので、settle の席は直さず本人に返す。問いは `deep-questions-r1.json`・`docs/briefs/CH27-deep-r1.html`。

### Q1. 本文に「なぜ」が無い commit を、merge の前に書き直すか（R4）

- 問い: Task agent が作った commit 7bac122e3（`docs(ch27): Task 1 の検証の証跡を置く`。本文は Co-Authored-By だけ）の本文に理由を足してから merge するか、そのまま merge するか。
- 答え: そのまま merge する（書き直さない）（本人の選択。推奨と同じ。補足なし。deep-answers-1.txt）
- loss: discarded
- 出所: review/code.md R4・CLAUDE.md「git」
- 推奨: そのまま merge する（書き直さない）。中身は evidence.jsonl に 5 行を足しただけで、理由は直前の ae9d39478 の本文と tasks.md の検証の節で読める。書き直すと、後の commit の番号が変わり、evidence.jsonl の `head` と review/code.md の `HEAD` の行がもう無い commit を指す
- 族「規則の形に合わない commit の本文が main に入る」: Task agent の commit 7bac122e3 → 本人の答え済み（Q1「そのまま merge する」）／グラフが作る commit（640cb4e3f・23a58c8eb・a9bb0cf36・db8a8fdf1・25d1791cb。本文が空）→ 本人の決定済み（harness2#278「過去の commit は書き換えない」・作る側を直す）／ST61 の題「wip」→ 本人の答え済み（ST61 第 2 回 Q5「そのまま merge する」）
- rebase 後の番号（review/code.md R5）: この節の commit は、その後の rebase で番号が変わった。7bac122e3 → a025bdd46、ae9d39478 → 238753567、640cb4e3f → f845abdd4、23a58c8eb → 8920ccfab、a9bb0cf36 → 60cfa6173、db8a8fdf1 → 2c1dbca9e、25d1791cb → e0f8c7248（題で突き合わせた）。答えの決め手（理由は直前の commit で読める・手間が無い）は今の番号でも成り立つ。deep-questions-r1.json は問いの記録なので旧番号のまま
