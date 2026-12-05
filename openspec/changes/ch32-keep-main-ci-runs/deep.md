# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: same（振る舞いが変わらない）
- 申告の根拠: 依頼の (1)（main への push の CI を後の push で取り消さない）だけで足りるので、最小の方として (1) を選ぶ。製品のコードと番号付けの判定（tools/release/）には触れない。足りる理由: 取り消された commit の中身が後の番号に入る規則は、前の番号の印があれば正典（distribution の『取り消された merge の中身は、後の文書だけの merge の番号に入る』）がもう持っている。印が 1 つも無い間だけ親との差分で決めるので取りこぼすが、(1) で main の run が取り消されなくなれば、次に製品に触れる merge の run が成功した時点で最初の印が付き、以後は印からの差分で決まる。(2) は正典の Requirement『main の commit には、CI が通り、前の番号から製品が変わったときだけ次の番号を付ける』の『IF 番号の印がまだ 1 つも無い THEN … first-parent の親からの差分で決める』を書き換える（MODIFIED）ことになり振る舞いを変えるので選ばない。依頼の試験（version.sh の自己試験）は (2) のためのもので、(1) では main の push の run が push ごとに別の concurrency の group になり、後の push で取り消されないことを CI の定義の形の検査（tools/check-ci-*.sh、ci.yml から呼ぶ）で固定する。注意: group を ref のままにして cancel-in-progress だけを false にすると、待っている run が次の push で取り消される（GitHub の concurrency は待ちを 1 本しか持たない）ので、main の push は commit ごとの group にする。PR の二重トリガの畳みは今のまま。
- 触れる予定のパス: .github/workflows/ci.yml / tools/check-ci-*.sh / docs/testing.md / docs/changes/CH32.md / openspec/changes/ch32-keep-main-ci-runs/**
