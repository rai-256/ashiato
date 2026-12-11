## D1
- 判定: 確か
- 根拠: 3 つの検査が `v[0-9]*` を数えることを grep で確かめた（P9 は確かさ 2 だが、ここで辿り直した）: `tools/check-released-migrations.sh:27,34`（`--merged HEAD`。番号は main の commit にしか付かないので古い番号のタグも数える）・`tools/check-contract-version.sh:118-121`（最後のタグは `version.sh order` で選ぶ。`order` は D15 で消す `plan` と別の口で残る `tools/release/version.sh:535`、`v<x.y.z>` を受ける）・`tools/check-satellite-contract.sh:432-441`（注釈つきのタグを作った日時と commit の日時の遅い方を「配った日」にする → 打ち直さない注釈つきのタグが、最初にラベルを付けた日として FR-95 の起点になる）。タグの push で起きる workflow は `release.yml:4` だけで、D15 がこれを外す。条件 1: 記録は追記だけで、uncaptured / discarded / exported / rewrite-all のどれも起きない（タグそのものが外に出るのは、ラベルの操作そのものの帰結で、この選択の帰結ではない）。条件 2: 代償はタグ 1 つの作成だけ。条件 3: follows なし。条件 4: P9 のほかの土台は無い（P14 の「workflow の token が `creation` の規則を通れるか」が外れると apply がタグの前で落ちるが、D17 の書く順で走らせ直せば続きから進み、失うものは無い）。
  補足（判定を変えない）: タグが持つのは最初のラベルと日時だけで、その後の動き（ベータ版 → 正式版・前の番号へ戻す）の履歴は、上書きされる `ashiato-labels:` の行と run の名前にしか残らない。満たす要件（FR-124・FR-130・FR-95）が読むのは「一度でも付けたか」と「最初に配った日」だけで、履歴を読む要件は無い

## D2
- 判定: 確か
- 根拠: 条件 1: 断るだけで何も書かない（design D2・D16、tasks.md:75-76 で `--candidate` の 2 つの検査は配布物の取り寄せの後・書く前）。照らす相手は「記録のタグのある全番号と HEAD」なので、古い番号へ後から付ける（Q4）ときも、候補より新しいラベル付きの番号と HEAD の両方を見る。main の CI の検査（`check-released-migrations.sh:34-56`・`check-contract-version.sh:118-152`）は HEAD とタグを比べるので、候補を HEAD と照らしておけば、付けた後に main の CI が直せない赤になることも無い。条件 2: 断られた番号は新しい番号で出し直す（Q3 の答えと同じ道）。高くつかず、範囲を越えず、要件の本文を変えない（FR-135 ★ 2026-11-21 の C3 が「守りを札の操作へ移す」と言っている）。条件 3: follows なし。条件 4: rests_on に D1 が無い（D2 が言う「記録のタグのある全番号」は D1 が決めるタグ）。D1 の反転条件は「記録のタグを残したまま別の置き場を足す」なので、D1 が反転しても D2 の失わない理由は崩れない。そのため否にはしないが、台帳の rests_on には D1 を足すのが正しい

## D3
- 判定: 否
- 根拠: 条件 4（土台が rests_on に無い）と条件 1（`keeps` に書いた理由が成り立たない）。`keeps` の「記録は消えないので ST64 はそれで判定できる」は、記録が配布元のタグ（D1）にあるので、FR-136 の「問い合わせる案」と同じ形になる。`docs/requirements.md:1214`（FR-136 ★ 2026-11-21）は、その案は「網の無い PC では入れられない」と書いている。D3 が実際に何も失わないのは、Q6 の答え（最初の本物の公開は ST63・ST64 の後。D12 の変数がそれを守る）があるから。ST64 が記しを決める前に、本物の番号へ記しの無い配布物が出ることが無い。Q6 が反転してラベル付きの配布物が先に出れば、その配布物は記しを持たないまま外に出たことになり（exported）、組み直さずには記しを足せない（FR-135）。そうなると D3 の反転条件にある「記録で判定する」は、網の無い PC では効かない。rests_on は D1 だけで、Q6 / D12 が無い。
  直し方: rests_on に Q6（と D12）を足し、`keeps` を「最初の本物の公開が ST64 の後なので（Q6）、記しの無いラベル付きの配布物は外に出ない」に直す。中身の選択（記しを足さない）は、Q6 の答えのもとでは失わない

## D19
- 判定: 否
- 根拠: 条件 2（要件の本文と違うふるまいにする）と条件 3（本人の答えと逆の向き）。本人は Q2 で推奨「全部残す」をはっきり退け、「ラベルの無い番号は 90 日で消す」（gain「置き場の量が一定の幅に収まる」。deep-questions.json の Q2）を選び、FR-135 ★ 2026-12-03（`docs/requirements.md:1206`）は「90 日で消す」になった。D19 の「`ASHIATO_LABELS_OPEN` が 1 になるまで消さない」（design D19「いつから消し始めるか」・tasks.md:57・120）は、最初の本物の公開（ST63・ST64 の後。時期は決まっていない）まで全部残す。つまり、本人が退けた案を、時期を決めずに実質そのまま続けることになる。`cost` にも「置き場が月に約 1.7 GB 増え続ける」と書いてあり、答えの gain を打ち消している。しかも、この間に残した 90 日超えの番号には、変数を開けた後も `label.sh plan` がラベルを付けさせない（tasks.md:75）。そして次の番号付けの run で `prune` がまとめて消す。ラベルを付けられるようにするための保留でもない。失わない側でも、本人の答えを部分的に覆すのは仮で決めてよい範囲を越える。「最初の公開まで消さない」を残すなら、A として本人に聞く。
  ほかに確かめたこと（判定を重くする）:
  - tasks.md:58 は、組み立てと置く job の条件を `complete == 'no'` にすると書いている。しかし `.github/workflows/number.yml` の `complete` の手順は `if: steps.decide.outputs.reuse == 'yes'` のときだけ走るので、新しい番号（reuse が yes でない）では出力が空になり、`'' == 'no'` は偽になる。書いたとおりに作ると、新しい番号はどれも組まれず、下書きに置かれない（uncaptured。走らせ直せば同じ commit から組めるので戻せるが、気付くまで番号が空のまま増える）。条件は「`!= 'yes'` かつ `!= 'pruned'`」にする必要がある
  - 失わない理由は、P19（配布物を全部消しても下書きのリリースと説明文が残る。確かさ 2・公式文書の読み・tasks 11.6 で未確認）に依っている。外れると `ashiato-build:`・`ashiato-pruned:` の行が消え（discarded）、番号付けが同じ commit から組み直す（K1）。rests_on に P19 が無い（条件 4）
  - `prune` を `number` の job の最後に置くと、`prune` が落ちたときにその job が落ち、`needs: number` の build と place が飛ぶ（number.yml）。消す手順が落ちただけで、その run の番号の組み立てが置かれない。消すのと組むのを、互いに落とし合わない形にする必要がある

## D20
- 判定: 確か
- 根拠: 条件 1（失うものは無い）を、workflow と台本を辿って確かめた。
  - 組む条件: `.github/workflows/number.yml` の `complete` の手順は `if: steps.decide.outputs.reuse == 'yes'` のときだけ走り、組み立て・置く job は今も `complete != 'yes'` で、空の答えのときは組む。消した番号は印 `build-<番号>` を残すので（spec distribution:593、D19）、`tools/release/version.sh:209-215` で必ず `reuse=yes` になり、`complete` の手順が走って `pruned` を返す。だから `complete != 'yes' && complete != 'pruned'` を条件にすると、新しい番号（空の答え）は組み、消した番号は組まない。どちらの向きにも取りこぼしは無い。`number.sh place` も `ashiato-pruned:` の行で止まるので（tasks.md:56）、二重に守られている。
  - 消す手順が落ちたとき: `continue-on-error: true` は手順の失敗を job の結論に出さない。`number` の job の `outputs` は、それより前の `decide`・`complete` の手順で決まっている。したがって `needs: number` の build-linux・build-windows・place は飛ばされず、番号の組み立ては置かれる（uncaptured は起きない）。失敗の向きは「消さない」側だけで、`ashiato-pruned:` の行を足した後に落ちても、残りは次の run が消す（tasks.md:57）。その番号は `label.sh plan` が断る（tasks.md:75）ので、残った配布物が外へ出ることも無い（exported は起きない）。discarded は Q2 の答えがもともと消すと決めた分だけで、この選択で増えない。rewrite-all は起きない。
  - 条件 2: 代償は「prune が落ちても run は緑で、注釈と要約にだけ出る」だけ。番号付けの workflow の中で閉じていて、要件の本文を変えない。FR-135 ★ 2026-12-03 の「90 日で消す」に、失敗の知らせ方の定めは無い（`docs/requirements.md:1202-1210`）。新しい workflow や書く権限を持つ job も足さない（design D19「どこで走らせるか」・spec distribution:794）。Story の範囲を越えない。
  - 条件 3: `follows` なし。Q11 の答え（この change が入った時から消す・変数を見ない）とは、spec distribution:591・595 で同じ向き。
  - 条件 4: 土台は P19・D19・Q11 で、どれも `rests_on` に挙がっている。P19 が外れて下書きごと消えても、D20 の 2 点（組む条件・失敗で組み立てを止めない）の「失わない」は崩れない（崩れるのは D19 の消した印のほう）。ほかの土台は見つからなかった。Q2 は D19 を通して載っている。
  補足（判定を変えない）: 反転条件の「続けて落ちても気づかれない」は、置き場の量が増えるだけで、失うものは無い。ただし Q2 の gain（量が一定の幅に収まる）を黙って削るので、確認バッチで run の注釈を見る手順があるとよい

## D21
- 判定: 確か
- 根拠: 条件 1（失うものは無い）を、台本と workflow を辿って確かめた。
  - 外した検査の先で書くのは、承認の後の `label.sh retract`（`tools/release/label.sh:303-326`）だけ。書き込みは `gh release edit v<番号> --draft=true` の 1 つで、記録のタグにも下書き `build-<番号>` にも触れない。git の配布元も使わない（`retract` と `plan_retract`（115-131 行）の中に `git` の呼び出しは無い）。uncaptured は起きない（何も取り込まない）。exported は起きない（配っている物を減らす向きで、新しい物を外に置かない）。rewrite-all も起きない。
  - discarded: 取り下げて下書きへ戻した `v<番号>` は、90 日で消す手順の対象に入らない。`tools/release/number.sh:172` が `build-*` 以外の下書きを飛ばし、さらに記録のタグのある番号も飛ばす（175-177 行）。そのため、取り下げた番号の配布物が後で消えることは無い。
  - 承認と守りは残る: `label.yml` の `apply` は `needs: plan` と Environment `release` を持つ。`retract` は書く前に `check-guards.sh` の rules・environments・approvals（309-312 行）と変数（307 行）を見直し、書いた後に `verify_labels` を走らせる。判定の側でも、番号の形（`plan` 140 行の `check_number`）と変数（143 行）は、取り下げへ分かれる前に見る。
  - 実行: `tools/release/label.sh --self-test` で rc=0。「取り下げの判定は、ラベルを持つ公開リリースと、無い公開リリースを断る」と、検査を落としても取り下げの判定が通る試験（1066 行。`LABEL_FAKE_FAIL` を変えながら回す）が通った。
  - 条件 2: 代償は、使わない入力 `label` が workflow で必須のまま残ること（`label.yml:14-18`）だけ。高くつかない。番号付けとラベルの workflow の中で閉じていて、要件の本文も変えない（`docs/requirements.md` に、取り下げにも付けるときの検査を掛けるとする定めは無い。`grep -n 取り下げ docs/requirements.md` は 0 件）。
  - 条件 3: Q9 の答え「取り下げを用意する」（`deep-answers-1.txt:10`）の gain は「問題のある版を、ST63 より前の組み立てにも届かなくできる」。勧告の出た版ほど取り下げが要るので、付けるときの検査を外す D21 は Q9 と同じ向き。外さなければ、review/code.md R1 の実測（`check-vulns.sh` を落とすと `plan retract` が rc=1）のとおり、gain が一番要る場面で効かない。
  - 条件 4: 土台は D14（下書きへ戻す・タグを残す。GitHub の振る舞いは確かさ未確認で tasks 11.3 に載っている）・D13・Q9。どれも `rests_on` にある。D12（変数）は判定に残っているが、D12 が反転しても止まる側に倒れるだけで、D21 の「失わない」は崩れない。ほかの土台は見つからなかった。
  補足（判定を変えない）: 台帳の行の `keeps`・`cost` が null。失わない理由は design D21 の本文にある（`design.md:210`）が、台帳だけを読む確認バッチでは理由が見えない。self-test の後の `git status` に ` D .superpowers/sdd/st62-settle/report.md` が出ている。self-test が消したものかは確かめていない（この確かめの前の状態は見ていない）

## D22
- 判定: 確か
- 根拠: 条件 1（失うものは無い）。
  - 止まる側は何も書かない: `check_remote_matches_repo`（`tools/release/label.sh:60-70`）は、書く入口の `apply` で最初に呼ばれる（336 行。守りの確かめ・取り寄せ・署名・`git push`（419 行）より前）。`plan move` でも、変数の後・印の読み取りの前に呼ばれる（145 行）。違えば `die` するので、どの書き込みにも届かない。
  - self-test（rc=0）の「git の配布元が渡したリポジトリと違えば、ラベルの操作は何もしない」で確かめた（915-923 行）。`--repo o/other apply` と `GITHUB_REPOSITORY=o/other plan move` の両方が止まり、`no_remote_writes`・`no_writes` が通る。「渡したリポジトリにだけ要求を出す」では、push の宛先（`remote.origin.url`）も `--repo` と同じことを見ている（886-888 行）。review/code.md R3 の「試験は push の宛先を数えていない」は直っている。
  - 選ばなかった側（`--repo` から git の配布元を作り直す）は、`refs/remotes/<remote>/main` の祖先を見る判定（`label.sh:155-156`）が読めなくなる。止まる側を選んだことで、本物の配布元へ消さない決まりの記録のタグ `v<番号>` を打つ経路（exported・取り消せない）が塞がれる。
  - 本番の workflow が止まって組み立ての記録を取りこぼすこと（uncaptured）は無い。止まるのはラベルの操作だけで、番号付け（`number.sh`）には掛からない。止まっても走らせ直せば続きから進む。
  - 条件 2: 代償は、手元で通すときに使い捨ての clone から走らせる手間だけ。`tasks.md:129`（11.1）と `docs/release.md:156` に書いてある。要件の本文は変えず、Story の範囲も越えない。
  - 条件 3: `follows` なし。
  - 条件 4: 土台は D17（スクリプトの形）と D1（記録のタグ）で、どちらも `rests_on` にある。
  補足（判定を変えない）: 前提の確かさで 1 つ残る。`label.yml` の run では `actions/checkout` が `origin` を `https://github.com/<owner>/<repo>` で置き、`GITHUB_REPOSITORY` と一致するので止まらない、という前提。これは実物で見ていない（tasks 11.2 の通しで見る）。外れても本番のラベルの操作がどれも止まるだけで、失うものは無い（止まる側）
