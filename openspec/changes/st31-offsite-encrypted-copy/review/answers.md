spec-digest: 5869df603a69720f5e2e628e175402b1dcacf7653b42863617e6af01c1eb2ebd
- Q12: 写った
- Q13: 写った
- Q14: 写った
答え以外の変更: あり（D23（仮）: Q14 の数え方の細部 —— 延ばす日数 E＝P から J までの日数 − 1 日・時計が戻れば E を減らす・控えの件の消し方・起動のときに ST30 の clock_jumps から補う、と spec data-durability の Scenario「PC を止めた後は、境目をまたぐ写しだけが止めた日数の分だけ長く残る」「時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない」「前の回の守りだけで残っている写しは、次に PC を止めても延びない」「時計が戻ったら、守りで足す日数も戻る」の値、design D9 の「数え方から出るもの」の代償 / D24（仮）: インストーラの offsite-repo new（distribution の Requirement と Scenario 2 本・D15 の表の行・tasks 4.4）と、控えた id を保管先の URL と組で控え URL を替えたら初めて繋ぐのと同じに扱うこと（spec data-durability の本文と Scenario「保管先の URL を替えると、新しい場所に初めて繋ぐのと同じに扱う」・tasks 5.2）/ D19（仮）: 反転条件「C: の空きが足りずに拠点外へ送れない回が続いたら区切りごとに解いて送る形を設計し直す」を足し、退けた案「D5 の 1 の一時の写しを送り終わるまで残す」を Q13 の後の D5（DB の一時の写しだけ）に合わせて書き直した / どの答えにも仮の決定にも当たらないもの: tasks 8.1 の外さない理由の並びで、古い語 order_mismatch を future_snapshot に直した（spec と design D9 は 6c1f218c1 の時点で既に future_snapshot。D9 は仮でない））
