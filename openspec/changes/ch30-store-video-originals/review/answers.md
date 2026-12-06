spec-digest: f8a6250eb5ec66d529fc0d6918cbe0e6c63c5fc7ec35d76ecfa843d09a987d4f
- Q3: 写った
- Q4: 写った
答え以外の変更: あり（D9（仮）の通知チャネルの表示名を「保存の空き」から「自宅への保存」に変え、空きの通知のチャネルの条項を送れない大きい動画の通知と共有する形に直した・送れない大きい動画の通知の出し方の細部（件数が最後に鳴らした件数より増えたときだけ音・空きと同じチャネル storage に別の通知で出す・文面・起動し直しても同じ件数では鳴らない・出せなくても続ける）を D16（仮）として置き、data-durability の新しい Requirement の条項と Scenario 9 本・tasks 8.2 に写した・同じ Requirement を変える CH33 との順（requires に CH33）を D17（仮）として置いた（spec-review の観点 7・R15））
答え以外の変更の決定: D9 D16 D17

## 確かめた後の直し（spec-review の R1〜R4 への処置）

- R1（空きの通知の「他の通知とも別のチャネル」と D16（仮）の同じチャネルの食い違い）
  - 処置: fixed specs/data-durability/spec.md（空きの通知の条項を「常駐・途切れ・写真の取得とは別の、自宅への保存のチャネル（送れない大きい動画の通知と共有）」に直し、新しい Requirement に同じチャネルで出す 1 文を足した。D9 D16）
- R2（起動し直し・出せないときの Scenario が無い）
  - 処置: fixed specs/data-durability/spec.md・tasks 8.2（Scenario「収集アプリを起動し直しても同じ件数では鳴らない」「送れない大きい動画の通知を出せなくても収集は止まらない」を足し、印と数えを 9 本以上に）
- R3（1 つの Scenario に主張が 2 つ）
  - 処置: fixed tasks 8.2（Scenario は既存の空きの通知と同じ形のまま残し、THEN の 2 つの主張をどちらも assert すると書いた）
- R4（保存から 24 時間以上たって見つけた動画の Scenario が無い）
  - 処置: fixed specs/device-collection/spec.md・tasks 6.1（Scenario「保存から 24 時間以上たって見つけた動画の原本はモバイル通信では送られない」を足し、数えを 13 本以上に）。Q3 の答え（過去ぶんは写真と同じく Wi-Fi のときだけ）の写し
- R15（観点 7: CH33 が同じ Requirement を MODIFIED にしている）
  - 処置: fixed D17 仮（docs/changes/CH30.md の requires に CH33 を足した。design D17（仮）・台帳）
