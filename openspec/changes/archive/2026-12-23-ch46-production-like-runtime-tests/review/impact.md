# impact-review — ch46-production-like-runtime-tests

seen: IMP-01 medium, IMP-02 medium, IMP-03 low, IMP-04 low

## R1 — IMP-02 の「確かめていない」が、設計の中にある数字で既に狭められる
- 対象: impact.findings[IMP-02].derived / .unknowns / D5
- 種類: 根拠
- 指摘: derived は「(1) の 2 回・(2)・(3) で約 50 分」だが、design.md:117 の見積もりどおり 1 場面が最大 10 分＋待ち 5 分なら 4 回で最大 60 分で、50 分は下限寄りの値。組み立てを同じ job で足すと、同じ design.md:71 が CH21 の Windows 側の組み立てを「最長 40 分」と書いているので、60＋40 で 90 分を超える筋が設計の中から言える。unknowns は「組み立ての所要時間は確かめていない」だけで、この数字を持っていない。また design.md:172 は「job の上限は 60 分（Windows の crash-restart だけ 90 分）」、go.json の D5 は「90 分」で、上限の書き方が揃っている。既存の ci.yml:771 の Windows job は 125 分で、90 分の根拠は書かれていない。
- 直し方の案: derived を「最大 60 分＋組み立て」に直し、組み立ての 40 分という既存の数字を unknowns に書く。組み立てを別 job にする案を options に足す。
- 処置: fixed: IMP-02 の derived を「最大 60 分、組み立てに最長 40 分を当てれば 90 分を超える」に直し、unknowns に 40 分の出所を書き、組み立てを別の job に分ける案を options に足した

## R2 — D2 / lost の evidence E2 が、主張の行を指していない
- 対象: impact.dependencies[D2].evidence, impact.lost[0]
- 種類: 根拠
- 指摘: E2 の loc は tools/workbox.json:25 の `"host_only": [` の行で、install-check.sh を名指すのは :30 の `tools/release/(build|install-check)\.sh`。さらに lost.before は soak-install.sh も同じ扱いに書いているが、host_only の並びに soak-install は無い（名指しは build / install-check / sandbox-probe など）。「soak-install.sh を本人の PC で直に確かめられた」は host_only からは言えない。
- 直し方の案: E2 を :30 の行に直し、lost.before から soak-install.sh を外すか、別の根拠（呼ぶ側）を挙げる。
- 処置: fixed: E2 を tools/workbox.json:30 の行に直し、lost.before から soak-install.sh を外した

## R3 — 同じ危険を持つ他の台本が守りの対象に入っていない（依存の見落とし）
- 対象: impact.targets[T1], impact.rules[R1].target, spec の「入れる・止める試験は…断る」
- 種類: 依存の見落とし
- 指摘: 守りの対象は install-check.sh・soak-install.sh と tools/runtime-tests/ のスクリプトだけ（spec の該当 Requirement の冒頭）。ところが tools/release/update-check-install.sh は、本番と同じ `C:/ProgramData/ashiato` を使い（:12）、掃除で所有者を取って `rm -rf 'C:/ProgramData/ashiato'` まで行う（:156-159）。update-apply-install.sh・backup-install.sh も同じ類の Windows の実地の台本で（docs/testing.md:200）、CH44 が update-*.sh に触れている。R1 の target は「試験の誤りで本番の置き場・秘密・DB を壊すこと」だが、本番の入った PC でこれらを走らせれば同じことが起きる。T1 の searched は install-check.sh・soak-install.sh の名前だけで、同じ置き場を使う台本を探していない。lost・situations は「本人の PC での直の確かめ」を失うと書くが、update-* は失わないまま残る。
- 直し方の案: 守りを update-check-install.sh・update-apply-install.sh・backup-install.sh にも掛けるか、掛けないと決めて理由を residual に書く（本人へ聞く A の問いになりうる）。
- 処置: fixed: IMP-05（medium・observed）として足し、依存 D9・根拠 E12（update-check-install.sh:159）・scope.residual に書いた。守りを広げるかは仕様の範囲なので、この段では spec を変えずに IMP の案（仕様を直す／受け入れる）にした

## R4 — R1 の正当な利用の影響が、開発版だけの PC で直に確かめる手段を残さない書き方になっている
- 対象: impact.rules[R1].legit, impact.situations[normal].cannot
- 種類: 言い切り
- 指摘: 「Sandbox の試験で代える」（lost.after・S1.decision）と書くが、Sandbox の試験が走るのは確認バッチの準備のうち配る物を変えた PR があるときだけ（R5・D6）。本人が今すぐ手で zip を確かめたい場面は、`手でも呼べる` の口はあるが、それが Sandbox を起こせる PC（Pro 以上）かは確かめていない。「代える」は確かめていない代替を言い切っている。
- 直し方の案: 「代える」を「Sandbox の手で呼ぶ口で代える見込み（Sandbox が使える PC のとき）」に直し、使えない場合を unknown に書く。
- 処置: fixed: lost.after・S1・situations.normal・guard.3 の「代える」を「Sandbox が使える PC なら代える見込み」に直し、使えない PC の代わりを lost の unknown に書いた

## R5 — IMP-04 の guess が、設計の前提と片方だけ噛み合っている
- 対象: impact.findings[IMP-04]
- 種類: 重大度
- 指摘: IMP-04 は、Sandbox の中で守りを持つスクリプトを System の権限で走らせる段が下流に「あるかは決まっていない」と書き、同時に「いまの設計では Sandbox の中は CH21 の PowerShell の部品が入れる」とも書く。それなら本件は起きない見込みが強く、impact の中の D4（守りの見分け方）の「WDAGUtilityAccount で止めない」は Sandbox の中では使われない記述になる。一方、spec の守りの Requirement は Sandbox の中を例外に書いたままで、その例外が要る場面が無いなら、守りの例外の Scenario が実物と噛み合わない。重大度は low で妥当だが、「前提が外れれば消える」だけでなく「Sandbox の中を例外に置く理由」を決める必要がある。
- 直し方の案: 本件を「Sandbox の中で守りを呼ぶ設計は取らない」と決めて spec の例外を削るか、呼ぶなら System の権限での見分け方を先に確かめる、のどちらかに寄せる。
- 処置: kept: spec の Sandbox の例外は仕様の範囲で、この段では変えない。IMP-04 の options を「Sandbox の中で守りを呼ぶ段は作らない（例外は将来の見分けとして残る）」と「作るなら先に確かめる」の 2 つに寄せた

## R6 — IMP-03 の「本人の PC のアカウント名が出る」が、IMP の他の欄と食い違う
- 対象: impact.findings[IMP-03].harm, impact.memory
- 種類: どれくらい困るか
- 指摘: harm.link は「本人の PC のアカウント名」と言い切っているが、パスにアカウント名が入るのは Windows の場合のうち home 配下に置いたとき（WSL の /home/<名前>）に限り、design は置き場として ~/.local/state/ashiato2/ を使う（D7）。さらに memory の形 A（受け皿の issue）は「試験の名前・段の名前・結果の種類・ログへのリンクだけ」と決めていて、パスを書く余地を spec が既に閉じている（spec:162, :180-182）。IMP-03 はこの閉じ方との関係に触れず、spec の決まりを破る経路として扱うか、決まりの内側の話とするかが曖昧。
- 直し方の案: IMP-03 を「spec の『リンクだけ』をパスで破る誤り」として書き、どちらが正しいかを options に入れる。
- 処置: fixed: IMP-03 を spec の「リンクだけ」と tasks 3.1 の「URL か置き場」の食い違いとして書き直し、どちらに寄せるかを options にした。harm の言い切りを「home の名前を含みうる」に弱めた

## R7 — 一部の閉じ方の材料が「確かめてから」だけで、いま進めた場合の帰結が書かれていない
- 対象: impact.findings[IMP-01].options, impact.findings[IMP-02].options
- 種類: 閉じ方
- 指摘: どちらも options の 1 つ目は「下流の最初に確かめる」、2 つ目は「受け皿に届くことで足りるとする」。後者は、走らなかった・時間切れが毎回・毎晩 issue に追記される状態が続く（IMP-01 は配る物を変える PR ごと、IMP-02 は毎晩）のを受け入れる内容で、追記の件数の上限や、人が何をいつ見て止めるかが書かれていない。いま進めて安全と言える「手当て」にあたるものが無い。
- 直し方の案: 受け入れる案に「同じ表題への追記が n 回続いたら本人へ返す」などの手当てを書くか、確かめてから進める案を既定にする。
- 処置: fixed: IMP-01 の受け入れる案に「追記が 3 回続いたら本人が受け皿で寝かせるか直す依頼にする」を、IMP-02 の受け入れる案に「時間切れの追記は本人が受け皿で寝かせる」を書いた

