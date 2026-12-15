# distribution の書いた時点の正典（spec_merge.py snapshot。archive の 3-way の base。手で直さない）

### Requirement: 配った印 v* は、消せず、動かせない

THE SYSTEM SHALL 配布元に、印 `v*` の削除と、印 `v*` が指す commit の付け替えを拒む規則を持たせる。
THE SYSTEM SHALL 正式版とベータ版を公開する前に、その規則が配布元で有効になっていることを確かめ、有効でなければ公開しない。
THE SYSTEM SHALL 壊れた版を出したときは、印を消さずに次の版を出して直す手順を、配る手順の文書に持つ。

導出元: FR-105。FR-124（配った契約の版は受け付け続ける）・FR-129（配った移行は変えない）を印の側で守る。D2（仮）。review/deep.md R10。
印を消すと、配った移行の凍結と送信契約の版の比べが、その版について黙って外れる。

#### Scenario: 印の規則が入っていなければ、公開しない
- **GIVEN** 印 `v*` の削除と付け替えを拒む規則を持たない偽の配布元
- **WHEN** 公開の前の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、規則が無いことが示される

#### Scenario: 印の規則が入っていれば、公開の前の確かめを通る
- **GIVEN** 印 `v*` の削除と付け替えを拒む規則が有効な偽の配布元
- **WHEN** 公開の前の確かめを走らせる
- **THEN** 確かめの終了コードは 0

### Requirement: 番号を付けた組み立ては、番号の印と配布元の下書きのリリースに残し、上書きしない

WHEN 番号を付ける THE SYSTEM SHALL 組む前に、その commit を指す番号の印 `build-<番号>` を配布元に作り（同じ名前の印が既にあれば作らず、別の commit を指していれば止まる）、その後で、その commit から版番号に番号を渡して 4 つの配布物（サーバの Windows 向けと Linux 向け・携帯の APK・PC の収集アプリ）と、署名していない携帯の APK `ashiato-collector-<番号>-unsigned.apk` を組む。署名していない APK は、debug の鍵で署名した APK と同じ組み立ての印と versionCode を持つ。
THE SYSTEM SHALL 置く前に配布物の検査（組み立ての印・`.dirty`・資格情報・名前・版番号）を通し、落ちれば配布元へ何も書かない。
THE SYSTEM SHALL 組んだ配布物を、印 `build-<番号>` の下書き（draft）のリリース 1 つに置き、説明文に `ashiato-build: <番号> <commit の 40 桁>` の行を書く。下書きは公開せず、印 `v*` を作らない。
IF 同じ番号の下書きの説明文の commit が、置こうとする commit と違う THEN THE SYSTEM SHALL 何も置かずに止まる。
THE SYSTEM SHALL 番号を付けた組み立てを、どれも消さずに残す（番号ごとに 1 つの下書き）。
WHEN 同じ番号の下書きに決めた配布物が揃っている THE SYSTEM SHALL 何も組み直さず、何も置き直さない（置いた配布物を上書きしない）。揃っていなければ、欠けた配布物だけを同じ commit から組んで足す。
THE SYSTEM SHALL 番号を付けた組み立てに、CI のキャッシュの前の組み立てを使い回さず、番号を付けた組み立てを CI のキャッシュに保存しない。
THE SYSTEM SHALL 番号の印 `build-*` を、配った印（`v[0-9]*`）にも開発版の印にも数えない。
THE SYSTEM SHALL 番号を付ける job にだけ配布元へ書く権限を与え、その job は配布元の公開と印 `v*` の操作をしない。

導出元: FR-134, FR-104。premises の C1・C2・C5・C6・C8・P1・P4・P5・P16。D1（仮）・D2（仮）・D7。review/deep.md R3・R6・R7・R9。
CI の成果物は 90 日で消える（P1）ので、番号の組み立ては CI の成果物でなく配布元の下書きに残す。消し方は札を作る ST62 で決める（docs/handoff/ST62.md）。

#### Scenario: 番号の印を作る手順は、印を作る要求だけを出す
- **GIVEN** 印 `build-0.2.1` の無い偽の配布元
- **WHEN** commit C に番号 `0.2.1` の印を作る手順を走らせ、続けて同じ手順をもう一度走らせる
- **THEN** 1 回目は C を指す印 `build-0.2.1` を作る要求だけを出し、2 回目は要求を 1 つも出さずに終了コード 0 で終わる

#### Scenario: 番号を付けると、下書き 1 つに配布物を置く要求だけを出す
- **GIVEN** commit に番号 `0.2.1` の印があり、その番号で組んだ 4 つの配布物と署名していない携帯の APK `ashiato-collector-0.2.1-unsigned.apk` がある置き場
- **WHEN** 番号の組み立てを置く手順を、偽の配布元に向けて走らせる
- **THEN** 手順は印 `build-0.2.1` の下書きのリリースを 1 つ作って 5 つの配布物を置く要求だけを出し、印を作る要求・公開する要求・印 `v*` を作る要求を出さない
- **AND** 下書きの説明文に `ashiato-build: 0.2.1 <commit の 40 桁>` の行がある

#### Scenario: 配布物の検査に落ちた置き場では、配布元へ何も書かない
- **GIVEN** 番号 `0.2.1` の置き場のうち 1 つの組み立ての印が `.dirty` を持つ置き場
- **WHEN** 番号の組み立てを置く手順を、偽の配布元に向けて走らせる
- **THEN** 手順は 0 でない終了コードで終わり、配布元へ書く要求を 1 つも出さない

#### Scenario: 署名していない APK は、debug の鍵の APK と同じ組み立て
- **GIVEN** 番号 `0.2.1` で組んだ `ashiato-collector-0.2.1.apk` と `ashiato-collector-0.2.1-unsigned.apk`
- **WHEN** 2 つの組み立ての印と versionCode を読む
- **THEN** 2 つは同じ組み立ての印 `0.2.1+<commit の 40 桁>` と同じ versionCode 20001 を持ち、署名していない方は署名を持たない

#### Scenario: 下書きの説明文の commit が違えば、何も置かずに止まる
- **GIVEN** 下書き `build-0.2.1` の説明文が commit A を指す偽の配布元
- **WHEN** commit B で番号 `0.2.1` の組み立てを置く手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、配布元へ書く要求を 1 つも出さない

#### Scenario: 番号を付けた配布物の印は、番号と commit を持つ
- **GIVEN** commit C に番号 `0.2.1` を付けて組んだ 4 つの配布物
- **WHEN** 配布物の検査を版番号 `0.2.1` で走らせる
- **THEN** 4 つの組み立ての印はどれも `0.2.1+<C の 40 桁>` で、`.dirty` を持たない

#### Scenario: 同じ番号の下書きに配布物が揃っていれば、置き直さない
- **GIVEN** 印 `build-0.2.1` の下書きに 5 つの配布物が揃っている偽の配布元
- **WHEN** 同じ commit で番号の組み立てを置く手順を走らせる
- **THEN** 手順は配布物を置く要求も消す要求も出さずに、終了コード 0 で終わる

#### Scenario: 下書きに欠けた配布物があれば、それだけを足す
- **GIVEN** 印 `build-0.2.1` の下書きに、PC の収集アプリの配布物だけが欠けている偽の配布元
- **WHEN** 同じ commit で番号の組み立てを置く手順を走らせる
- **THEN** 手順は PC の収集アプリの配布物を置く要求だけを出し、ほかの配布物を置き直さない

#### Scenario: 番号の印が別の commit を指していれば、何も置かずに止まる
- **GIVEN** 印 `build-0.2.1` が commit A を指す偽の配布元
- **WHEN** commit B で番号 `0.2.1` の組み立てを置く手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、配布元へ書く要求を 1 つも出さない

#### Scenario: 番号の印は、配った印に数えない
- **GIVEN** 配った印 `v*` が 0 個で、番号の印 `build-0.2.0` と `build-0.2.1` だけがある木
- **WHEN** 配った移行の検査と送信契約の版の検査を走らせる
- **THEN** どちらも配った印が 0 個として通る

#### Scenario: 番号付けの workflow は、前の組み立てを使い回さず、書く権限をその job にだけ持つ
- **WHEN** 番号付けの workflow を読む
- **THEN** 配布元へ書く権限（`contents: write`）を持つのは印を作る job と置く job だけで、CI のキャッシュから前の組み立てを引く手順も保存する手順も持たず、公開する手順と印 `v*` を作る手順を持たない
- **AND** 組み立ての job は印を作る job の後（`needs`）にある

### Requirement: 携帯の APK は、チャンネルごとに決めた識別子と鍵で署名する

THE SYSTEM SHALL 正式版とベータ版の携帯の APK を、アプリ識別子 `dev.ashiato.collector` と正式な鍵で署名する。
THE SYSTEM SHALL 開発版の携帯の APK を、アプリ識別子 `dev.ashiato.collector.dev` と、正式な鍵と別の開発版の鍵で署名する（扉 34）。
THE SYSTEM SHALL 正式な鍵を、印 `v*` の push の実行にだけ開いた置き場（配布用の Environment）から、開発版の鍵を開発版の予定の実行と main からの実行にだけ開いた置き場（開発版の Environment）から読み、PR の実行（同じリポジトリの枝からの PR を含む）には渡さない。正式な鍵は開発版の作り直しの実行にも渡さない。
THE SYSTEM SHALL PR の組み立ての携帯の APK を debug の鍵で署名し、正式な鍵も開発版の鍵も使わない。
IF 署名する鍵が置き場に無い THEN THE SYSTEM SHALL 署名しない APK を公開せず、そのリリースを公開しない（開発版は前の版のリリースを残し、落ちた理由に開発版の鍵が無いことを示す）。
IF 開発版の APK に署名するときに、開発版の鍵の指紋の期待値（開発版の Environment の変数）が渡されないか、渡した鍵の指紋と違う THEN THE SYSTEM SHALL 署名せずに失敗する。
THE SYSTEM SHALL 鍵を作る台本で、正式な鍵と開発版の鍵を RSA 4096 bit・有効期限 25 年以上で作り、作った鍵の種類・長さ・有効期限を読み直して確かめ、満たさなければ失敗する。

THE SYSTEM SHALL 開発版の識別子 `dev.ashiato.collector.dev` の APK に正式な鍵を、そうでない APK に開発版の鍵を当てようとしたら、署名せずに失敗する。
導出元: 扉 34（識別子と署名鍵）。FR-106（開発版は別のアプリ）。ST52 の深掘り Q2・Q11（本人の答え。推奨と同じ）。ST52 の premises P2・P8・P12・review/deep.md R2・R3・R13・review/spec.md R10・review/code.md R26・D3（仮）・D21（仮）。
ST54 の premises の C4・C5・P15。鍵の置き場は扉 34 の「手元の USB と拠点外の 2 か所」に GitHub の Environment を足す（ST52 Q2。扉 34 ★ 2026-11-01。Environment の値は GitHub から取り出せないので、控えの代わりにはならない）。

#### Scenario: 正式版の APK は、正式な識別子と正式な鍵で署名されている
- **GIVEN** 使い捨ての正式な鍵
- **WHEN** 版番号 `0.4.0` で配る形に組み立てた携帯の APK に、署名する手順を当てる
- **THEN** APK のアプリ識別子は `dev.ashiato.collector` で、署名の証明書の指紋は使い捨ての正式な鍵の指紋と一致する

#### Scenario: 開発版の APK は、.dev の識別子と開発版の鍵で署名されている
- **GIVEN** 使い捨ての開発版の鍵
- **WHEN** 版番号 `0.4.0-dev.20261101` で配る形に組み立てた携帯の APK に、署名する手順を当てる
- **THEN** APK のアプリ識別子は `dev.ashiato.collector.dev` で、署名の証明書の指紋は使い捨ての開発版の鍵の指紋と一致し、正式な鍵の指紋と一致しない

#### Scenario: PR の組み立ての APK は debug の鍵で署名される
- **WHEN** PR の組み立てで携帯の APK を組む
- **THEN** APK の署名の証明書は debug の鍵のもの

#### Scenario: 識別子とチャンネルの鍵を取り違えると、署名しない
- **WHEN** 開発版の識別子の APK に正式な鍵を、正式な識別子の APK に開発版の鍵を当てて、署名する手順を走らせる
- **THEN** どちらも手順は 0 でない終了コードで終わり、署名された APK はできない

#### Scenario: 開発版の鍵の指紋の期待値が無ければ、開発版の APK に署名しない
- **GIVEN** 使い捨ての開発版の鍵と、版番号 `0.4.0-dev.20261102` で組み立てた携帯の APK
- **WHEN** 開発版の鍵の指紋の期待値を渡さずに、また別の回に別の鍵の指紋を渡して、署名する手順を走らせる
- **THEN** どちらも手順は 0 でない終了コードで終わり、署名された APK はできない

#### Scenario: 鍵の置き場は、印と main のそれぞれにだけ開いている
- **WHEN** 鍵の置き場の検査を配布元に向けて走らせる
- **THEN** 配布用の Environment の配る対象は印 `v*` だけで、開発版の Environment の配る対象は枝 `main` だけ。そうでなければ検査は 0 でない終了コードで終わる

#### Scenario: 鍵が置き場に無ければ、署名しない APK を公開しない
- **GIVEN** 正式な鍵の置き場が空の公開の手順
- **WHEN** 印 `v0.4.0` で携帯の APK に署名する手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、署名された APK はできず、公開の手順に渡す配布物が無い

#### Scenario: 開発版の鍵が置き場に無ければ、開発版は前の版のまま残る
- **GIVEN** 開発版の鍵の置き場が空で、前の開発版のリリースがある配布元を模した公開の手順（偽の `gh`）
- **WHEN** 開発版の公開の手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、出力に開発版の鍵が無いことを示し、リリースの配布物を入れ替える要求も印 `nightly` を動かす要求も出ない

#### Scenario: 鍵を作る台本は、決めた種類・長さ・有効期限の鍵だけを作る
- **WHEN** 鍵を作る台本を、使い捨ての置き場に向けて走らせる
- **THEN** できた鍵は RSA 4096 bit で、有効期限は作った日から 25 年以上先

#### Scenario: 鍵を作る台本は、決めた長さに満たない鍵を確かめで落とす
- **WHEN** 鍵を作る台本の確かめを、RSA 2048 bit の鍵に当てる
- **THEN** 確かめは 0 でない終了コードで終わる

### Requirement: 配布物は、本体の許諾・依存の許諾の一覧・対応するソースの場所を持つ

THE SYSTEM SHALL サーバの Linux 版・Windows 版、PC の収集アプリ、携帯の APK の 4 つの配布物に、次の 3 つのファイルを入れる。tar / zip では根に、APK では `assets/licenses/` に置く。
- `LICENSE`: 木の `LICENSE` と同じ中身（追加の許可を含む）
- `THIRD-PARTY-NOTICES.txt`: その配布物に入る依存の一覧。部品ごとに `== <名前> <版>` の見出し・`License: <式>` の行・許諾の全文と著作権の表示を書く
- `SOURCE.txt`: 対応するソースの場所
THE SYSTEM SHALL `THIRD-PARTY-NOTICES.txt` の依存に、次のものを入れる。
- サーバ: 実行ファイル（Windows 版はサーバと更新係の `ashiato-updater.exe` の両方）に入る Rust の部品、組み込んだ画面に入る Node の部品（開発だけの部品を除く）、Rust の標準ライブラリ（`rust-std`）
- PC の収集アプリ: 実行ファイルに入る Rust の部品と、Rust の標準ライブラリ（`rust-std`）
- 携帯の APK: `releaseRuntimeClasspath` の部品と、名指しの Google のライブラリが中に持つ第三者の一覧（各 aar の `third_party_licenses.txt` の中身。見出し `(gms の中の第三者)`）
IF ある部品の許諾の全文も著作権の表示も見つからない THEN THE SYSTEM SHALL 依存の一覧を組まずに、組み立てを落とす。
THE SYSTEM SHALL `SOURCE.txt` に、リポジトリの場所を書く。正式版・ベータ版の公開の組み立てでは、それに加えて印 `v<版番号>` を書く。それ以外の組み立てでは、組み立てた木の 40 桁の commit を書く。開発版と main への push の組み立てでは main の commit、PR の組み立てでは PR の head の commit になる（PR の CI が使い回した Windows の配布物では、それを組んだ commit になる）。
THE SYSTEM SHALL PR の組み立てを、PR の head の commit そのものから組む（GitHub が作る、head とその時の main を合わせた merge の commit からは組まない）。`SOURCE.txt` の commit・組み立ての印・組んだソースが同じ commit を指す。
WHEN PR の CI が、組み立ての入力（鍵）が同じ前の組み立ての Windows の配布物を使い回す THE SYSTEM SHALL その配布物の `SOURCE.txt` と組み立ての印を書き換えずに上げ、どちらもそれを組んだ commit（同じ PR の前の push の head か main の commit。ほかの PR の組み立ては使わない）を指したままにする。
THE SYSTEM SHALL 配布物の検査で、期待する版番号と、配布物の `LICENSE` と比べる `LICENSE` を、配布物を組んだのと同じ commit の中身から取る。PR の CI の配布物を検査する job は、ほかの job と同じく head とその時の main を合わせた木で走り、期待値だけを PR の head の commit（main への push では push した commit）から取る。使い回した Windows の配布物では、期待値を取る head と配布物を組んだ commit が別になる。THE SYSTEM SHALL 版番号の出所（`Cargo.toml`）と `LICENSE` を組み立ての鍵に入れ、その 2 つが head と同じ中身のときだけ使い回す（head から取った期待値が、組んだ commit の中身と同じになる）。
IF 公開の組み立てに渡された印が `v<版番号>` と違う THEN THE SYSTEM SHALL 配布物を作らずに組み立てを落とす。
THE SYSTEM SHALL 3 つのファイルを組み立ての台本の中で入れる。正式版・ベータ版だけでなく、開発版・main への push・PR の組み立てにも同じ手順で入れる。
IF 配布物のどれかに 3 つのファイルのどれかが無い、`LICENSE` が期待する `LICENSE`（配布物を組んだ commit の `LICENSE`）と違う、サーバと PC の収集アプリの一覧に `rust-std` の項が無い、または携帯の APK の一覧に Google のライブラリの第三者の一覧が無い THEN THE SYSTEM SHALL 配布物の検査を落とし、その配布物を公開しない。
THE SYSTEM SHALL 配布物の検査で、`SOURCE.txt` を次の決まりで見る。合わなければ検査を落とす。
- 正式版・ベータ版として公開する配布物の検査（debug の鍵を許さない、チャンネルが `release` か `beta` の検査）: `v<期待する版番号>`
- 開発版の検査（チャンネルが `nightly` の検査）と、debug の鍵を許す検査（PR・main への push の組み立てと下書きの配布物の検査）: 組み立ての印と同じ 40 桁の commit

導出元: FR-127（本体の許諾と依存の許諾の一覧を同梱する。対応するソースは同じ印のリポジトリで示す）。深掘り Q6・Q7（第 1 回の推奨）。review/deep.md R5・R6・R7・R10 の C。review/spec.md R1・R2・R5・R11・R16。D8・D9・D16・D18。深掘り Q13・Q14・Q15（第 2 回）・Q16（第 3 回）・Q17（第 4 回）。FR-127 ★ 2026-11-02・★ 2026-11-03・★ 2026-11-03（第 3 回）・★ 2026-11-17（CH17 の深掘り第 1 回 Q2。本人の答え）。
★ ST57: サーバの Windows 版の一覧に、更新係の実行ファイルに入る Rust の部品を足した（review/spec.md R11）。
動く印 `nightly` は翌日に別の commit を指すので、開発版の写しには動かない commit を書く（Q7）。配った写しに書いた場所は、後から直せない。

#### Scenario: 4 つの配布物は、許諾・依存の一覧・ソースの場所を持つ
- **WHEN** 配る形の 4 つの配布物の置き場に、配布物の検査を当てる
- **THEN** 4 つのどれにも `LICENSE`・`THIRD-PARTY-NOTICES.txt`・`SOURCE.txt` があり（携帯の APK は `assets/licenses/` の下）、検査の終了コードは 0

#### Scenario: 配布物の LICENSE が木の LICENSE と違えば、公開しない
- **GIVEN** サーバの Linux 版の tar の `LICENSE` を、AGPL の全文だけのものに差し替えた配布物の置き場
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`LICENSE` が違う配布物の名前が示される

#### Scenario: 許諾のファイルが欠けた配布物は、公開しない
- **GIVEN** サーバの Linux 版の tar から `THIRD-PARTY-NOTICES.txt` を抜いた配布物の置き場
- **WHEN** 配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、欠けたファイルと配布物の名前が示される

#### Scenario: Rust の実行ファイルの依存の一覧は、標準ライブラリを含む
- **WHEN** サーバと PC の収集アプリの配布物の `THIRD-PARTY-NOTICES.txt` を読む
- **THEN** どちらにも `== rust-std ` の見出しの項（`License: MIT OR Apache-2.0`）がある

#### Scenario: サーバの依存の一覧は、画面に入る Node の部品を含み、開発だけの部品を含まない
- **WHEN** サーバの配布物の `THIRD-PARTY-NOTICES.txt` を読む
- **THEN** `react` の項があり、`vitest` の項は無い

#### Scenario: 許諾の全文も著作権の表示も見つからない部品があれば、組み立てが落ちる
- **GIVEN** 許諾のファイルも作者の欄も持たず、許諾の式の全文の写しも無い部品を 1 つ持つ、偽の依存の一覧
- **WHEN** 依存の一覧を組む
- **THEN** 組む手順は 0 でない終了コードで終わり、その部品の名前が示され、依存の一覧のファイルはできない

#### Scenario: 携帯の APK の依存の一覧は、Google のライブラリの中の第三者を含む
- **WHEN** 携帯の APK の `assets/licenses/THIRD-PARTY-NOTICES.txt` を読む
- **THEN** `play-services-location` の aar の `third_party_licenses.txt` から取り出した、`(gms の中の第三者)` の見出しの項がある

#### Scenario: 正式版の配布物のソースの場所は、その版の印
- **GIVEN** 印 `v0.4.0` の公開の組み立て
- **WHEN** 配布物の `SOURCE.txt` を読む
- **THEN** `SOURCE.txt` はリポジトリの場所と印 `v0.4.0` を持つ

#### Scenario: 印が版番号と違う公開の組み立ては、配布物を作らずに落ちる
- **GIVEN** 版番号 `0.4.0` で、印として `v0.4.1` を渡した組み立て
- **WHEN** `SOURCE.txt` を組む
- **THEN** 手順は 0 でない終了コードで終わり、`SOURCE.txt` はできない

#### Scenario: 開発版と main への push の配布物のソースの場所は、組み立てた commit
- **GIVEN** main の commit を checkout した木で、印を渡さない組み立て（開発版か main への push の組み立て）
- **WHEN** 配布物の `SOURCE.txt` を読む
- **THEN** `SOURCE.txt` はリポジトリの場所と、組み立ての印と同じ 40 桁の commit を持ち、`nightly` の文字を持たない

#### Scenario: PR の組み立ての配布物のソースの場所は、PR の head の commit
- **GIVEN** main と合わせていない枝の commit（PR の head）を checkout した木で、印を渡さない組み立て
- **WHEN** 配布物の `SOURCE.txt` と組み立ての印を読む
- **THEN** `SOURCE.txt` はリポジトリの場所と、その head の 40 桁の commit を持ち、組み立ての印も同じ commit を持つ

#### Scenario: 組み立ての commit が 40 桁の 16 進でなければ、配布物を作らずに落ちる
- **GIVEN** 印を渡さず、組み立ての印の commit の上書き（`ASHIATO_BUILD_COMMIT`）に `main` を渡した組み立て
- **WHEN** `SOURCE.txt` を組む
- **THEN** 手順は 0 でない終了コードで終わり、`SOURCE.txt` はできない

#### Scenario: PR の配布物は、PR の head の commit から組まれ、同じ commit の期待値で検査される
- **WHEN** CI の配る形を組む job（サーバの Linux 版・携帯の APK と、Windows の 2 つ）と、その配布物を検査する job の checkout と検査の呼び出しを、workflow の検査で読む
- **THEN** 組む 2 つの job は、PR では PR の head の commit を、main への push では push した commit を checkout する
- **AND** 検査する job の作業の checkout は `ref` を持たない（合わせた木）
- **AND** 検査する job は、期待する版番号と比べる `LICENSE` を、組む 2 つの job と同じ commit を別の置き場に checkout したものから検査に渡す

#### Scenario: 配布物の LICENSE は、渡した期待する LICENSE と比べる
- **GIVEN** 台本の木の `LICENSE` と違う `LICENSE` のファイル（配布物を組んだ commit の `LICENSE` に当たる）と、その `LICENSE` を持つ配布物の置き場
- **WHEN** そのファイルを期待する `LICENSE` として渡して配布物の検査を当て、次に渡さずに当てる
- **THEN** 渡したときは検査の終了コードは 0、渡さないときは 0 でない終了コードで終わり、`LICENSE` が違うことが示される

#### Scenario: PR の組み立てと下書きの配布物の検査は、head の commit のソースの場所で通る
- **GIVEN** `SOURCE.txt` が組み立ての印と同じ 40 桁の commit（PR の head）を持つ配布物の置き場
- **WHEN** debug の鍵を許す配布物の検査（PR の組み立てと下書きの検査）を当てる
- **THEN** 検査の終了コードは 0

#### Scenario: debug の鍵を許す検査でも、組み立ての印の commit でないソースの場所の配布物は落ちる
- **GIVEN** `SOURCE.txt` に、commit でなく印 `v0.4.0` を持つ配布物の置き場と、`Commit: main` を持つ配布物の置き場と、7 桁の短い commit を持つ配布物の置き場と、組み立ての印と違う 40 桁の commit を持つ配布物の置き場
- **WHEN** それぞれに debug の鍵を許す配布物の検査を当てる
- **THEN** 4 つとも検査は 0 でない終了コードで終わり、`SOURCE.txt` が決まりと合わないことが示される

#### Scenario: ソースの場所がチャンネルの決まりと合わない配布物は、公開しない
- **GIVEN** `SOURCE.txt` に印でなく commit を持つ配布物の置き場
- **WHEN** `--channel beta --expect-version 0.4.0-beta.1` で配布物の検査を当てる
- **THEN** 検査は 0 でない終了コードで終わり、`SOURCE.txt` が決まりと合わないことが示される

#### Scenario: サーバの Windows 版の依存の一覧は、更新係だけが持つ部品を含む
- **WHEN** サーバの Windows 版の配布物の `THIRD-PARTY-NOTICES.txt` を読み、更新係の実行ファイルの依存の木と突き合わせる
- **THEN** 更新係だけが持つ暗号化した接続の部品（`rustls` など。サーバは持たない）の項がある

#### Scenario: 使い回した Windows の配布物は、組んだ commit のソースの場所と印のまま上げる
- **GIVEN** この repo の CI の定義
- **WHEN** Windows の配布物の job の手順を読む
- **THEN** 配布物の置き場に書く手順（インストーラの試験と配布物の組み立て。`SOURCE.txt` と組み立ての印はここで作られる）は前の組み立てを引けなかったときだけ走り、成果物を上げる手順は引いた置き場を書き換えずにそのまま上げる

### Requirement: 正式な鍵を読む公開は、本人の承認を経る

THE SYSTEM SHALL 配布用の Environment `release` に、本人を必須の承認者として付け、管理者が承認を飛ばせない設定にする。承認されるまで、その Environment を使う公開の job は始まらず、正式な鍵も渡らない。
THE SYSTEM SHALL 本人が印を打って本人が承認する運用を止めない（自分の承認を禁じる設定を求めない）。
THE SYSTEM SHALL AI のエージェントが使う資格情報を、リポジトリの管理の権限と公開の承認の権限を持たないものにする。
THE SYSTEM SHALL 本人が鍵を置く手順の順を「エージェントの資格情報の切り替え → ルールセットと承認者 → 鍵」にする。
THE SYSTEM SHALL 守りの確かめの台本に、2 つの副コマンドを持たせる。どちらも、満たさなければ 0 でない終了コードで終わる。
- `approvals`: `release` に必須の承認者が付き、本人がその中にいて、管理者が承認を飛ばせないことを確かめる
- `agent-credential`: 今の資格情報がリポジトリの管理者でないことを確かめる
THE SYSTEM SHALL 正式版とベータ版の公開の job で、署名の前に `approvals` を通し、通らなければ署名も公開もしない。
THE SYSTEM SHALL 公開の job の中の確かめが守りの本体でないことを、手順の文書に書く。job の定義は印の commit の中の workflow で、書き換えられるため。守りの本体は、GitHub が job を始める前に効く承認である。

導出元: ST52 の IMP-01（印を push できる人が main を通さずに正式な鍵を読めるかもしれない。後の Story で扱う → ST53）。扉 34。深掘り Q3（第 1 回の推奨）。premises P7・P8・P11・P12。review/deep.md R4。D11（仮）。
一度読まれた鍵は、読まれなかったことにできない。鍵を替えると配った APK は上書きできなくなり、全員に入れ直しを頼むことになる（ST52 の P2）。
公開の承認の権限は API から読めないので、資格情報がそれを持たないことは確認バッチで確かめる（tasks の「人間の確認待ち」）。

#### Scenario: 承認者の無い配布用の Environment では、公開の前の確かめが落ちる
- **GIVEN** `release` に保護の規則が無い偽の配布元
- **WHEN** `approvals` の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、必須の承認者が無いことが示される

#### Scenario: 管理者が承認を飛ばせる設定では、公開の前の確かめが落ちる
- **GIVEN** `release` に本人が必須の承認者として付いているが、管理者が承認を飛ばせる偽の配布元
- **WHEN** `approvals` の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、管理者が承認を飛ばせることが示される

#### Scenario: 本人が承認者で管理者が飛ばせなければ、公開の前の確かめを通る
- **GIVEN** `release` に本人が必須の承認者として付き、管理者が承認を飛ばせず、自分の承認を禁じる設定が無い偽の配布元
- **WHEN** `approvals` の確かめを走らせる
- **THEN** 確かめの終了コードは 0

#### Scenario: 本人が承認者にいなければ、公開の前の確かめが落ちる
- **GIVEN** `release` の必須の承認者が本人でない利用者だけの偽の配布元
- **WHEN** `approvals` の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わる

#### Scenario: 管理者の資格情報では、エージェントの資格情報の確かめが落ちる
- **GIVEN** リポジトリの権限が `admin: true` と返る偽の配布元
- **WHEN** `agent-credential` の確かめを走らせる
- **THEN** 確かめは 0 でない終了コードで終わり、管理者の権限があることが示される

#### Scenario: 管理者でない資格情報では、エージェントの資格情報の確かめを通る
- **GIVEN** リポジトリの権限が `admin: false`・`maintain: false`・`push: true` と返る偽の配布元
- **WHEN** `agent-credential` の確かめを走らせる
- **THEN** 確かめの終了コードは 0

#### Scenario: 公開の job は、署名の前に承認者を確かめる
- **WHEN** 守りの確かめで、公開の workflow を読む
- **THEN** 公開の job の手順で、`check-guards.sh approvals` が署名の手順（`sign-apk.sh`）より前にある。そうでなければ確かめは 0 でない終了コードで終わる

### Requirement: 印（タグ）の名前で 3 つのチャンネルに分けて配り、印は番号を付けた commit にだけ付ける

WHEN 印 `v<MAJOR>.<MINOR>.<PATCH>` が配布元に push される THE SYSTEM SHALL その版を通常のリリース（正式版）として公開する。
WHEN 印 `v<MAJOR>.<MINOR>.<PATCH>-beta.<N>` が push される THE SYSTEM SHALL その版を先行公開（pre-release）のリリース（ベータ版）として公開する。
THE SYSTEM SHALL 開発版を、印 `nightly` の付いた 1 つの先行公開のリリースとして持ち、作り直すたびに印をその commit へ動かし、リリースの配布物を入れ替える（開発版のリリースは 1 つだけ）。
THE SYSTEM SHALL 1 つのリリースに、サーバ（画面を含む。Windows x86_64 向けと Linux x86_64 向けの 2 つ）・携帯の収集アプリの APK・PC の収集アプリ（Windows x86_64 向け）を、同じ版番号で並べる（正式版・ベータ版・開発版のどれも 4 つ）。
THE SYSTEM SHALL 配布物の名前を `ashiato-server-<版番号>-windows-x86_64.zip`・`ashiato-server-<版番号>-linux-x86_64.tar.gz`・`ashiato-collector-<版番号>.apk`（開発版は `ashiato-collector-dev-<版番号>.apk`）・`ashiato-collector-windows-<版番号>-x86_64.zip` にし、版をまたいで変えない（後の Story が版の確認で名前を読む）。
THE SYSTEM SHALL 印 `v*` の commit に番号の印 `build-<番号>` が無い、または印の版番号の `<MAJOR>.<MINOR>.<PATCH>` がその番号と違えば公開しない（印は、その番号を付けた commit を指すときだけ公開する）。
THE SYSTEM SHALL 配布物が 1 つでも組めなければ公開しない（正式版とベータ版はリリースを作らない。開発版は前の版のリリースを残す）。開発版の置き場に正式版の名前の APK（`ashiato-collector-<版番号>.apk`）があれば公開しない。
THE SYSTEM SHALL 印 `v*` を、main の祖先の commit に付いたときだけ公開する（修正の枝の例外は持たない）。
THE SYSTEM SHALL 配った移行の凍結と送信契約の版の検査が数える「配った印」を `v[0-9]*` の印に限り、開発版の印 `nightly` と番号の印 `build-*` を数えない。
IF 印の判定を走らせる木が浅い（履歴が途中で切れていて、印の commit が main の祖先かを決められない）THEN THE SYSTEM SHALL 祖先を見る前に判定を通さず、出力に「履歴が浅い」を示す（公開しない）。
THE SYSTEM SHALL チャンネルごとの枝を持たない（正式版もベータ版も開発版も main から作る）。

導出元: FR-104, FR-105, FR-106, FR-134。ST52 の深掘り Q7・Q10（推奨）・Q4（本人の答え: ST54 まで開発版に携帯の APK を入れない。ST54 で期限が来て、開発版も 4 つにした）。ST52 の premises の C2・C7・C9・P17・review/deep.md R8・D23（仮）・D24（仮）。
ST54 の premises の C3（開発版のリリースは携帯の APK を含めて 4 つ。ST52 の申し送り）。
★ ST61: 札の形（ST62）ができるまでの移る間、印の版番号を出所の版でなく、印の commit に付けた番号と比べる形にした（premises の C7・D11。review/deep.md R8）。修正の枝の例外を外した（FR-105 ★ 2026-11-21）。旧い本文は「印の版番号の MAJOR.MINOR.PATCH が、印の commit の出所の版と違えば公開しない」。

#### Scenario: 浅い木では、印の判定は通らない
- **GIVEN** 番号 `0.4.0` を付けた（印 `build-0.4.0` のある）main の commit に印 `v0.4.0` を付けた木を、深さ 1 で clone した木
- **WHEN** その印を配るときの判定を走らせる
- **THEN** 終了コードは 0 でなく、出力に「履歴が浅い」を含む（main の祖先でないとも、公開してよいとも判定しない）

#### Scenario: 正式版の印は、通常のリリースと判定される
- **GIVEN** 番号 `0.4.0` を付けた main の commit
- **WHEN** その commit に印 `v0.4.0` を付けて配るときの判定を走らせる
- **THEN** リリースの種類は通常のリリース（先行公開でない）で、版番号は `0.4.0`

#### Scenario: 1 つのリリースの配布物は、決めた名前の 4 つで、同じ版番号を持つ
- **GIVEN** 版番号 `0.4.0` を渡して組み立てた配布物の置き場
- **WHEN** 配布物の検査を走らせる
- **THEN** 配布物は `ashiato-server-0.4.0-windows-x86_64.zip`・`ashiato-server-0.4.0-linux-x86_64.tar.gz`・`ashiato-collector-0.4.0.apk`・`ashiato-collector-windows-0.4.0-x86_64.zip` の 4 つで、どの組み立ての印の版番号も `0.4.0`

#### Scenario: 開発版のリリースの配布物は、開発版の APK を含む 4 つで、同じ版番号を持つ
- **GIVEN** 版番号 `0.4.0-dev.20261102` を渡して組み立て、開発版の鍵で署名した配布物の置き場
- **WHEN** 開発版の配布物の検査を走らせる
- **THEN** 検査の終了コードは 0 で、配布物は `ashiato-server-0.4.0-dev.20261102-windows-x86_64.zip`・`ashiato-server-0.4.0-dev.20261102-linux-x86_64.tar.gz`・`ashiato-collector-dev-0.4.0-dev.20261102.apk`・`ashiato-collector-windows-0.4.0-dev.20261102-x86_64.zip` の 4 つ

#### Scenario: 開発版の置き場に携帯の APK が無ければ、検査は落ちる
- **GIVEN** 上の 4 つから `ashiato-collector-dev-0.4.0-dev.20261102.apk` を除いた置き場
- **WHEN** 開発版の配布物の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、欠けた `ashiato-collector-dev-0.4.0-dev.20261102.apk` の名前が示される

#### Scenario: 開発版の置き場に正式版の名前の APK があれば、検査は落ちてその名前を示す
- **GIVEN** 開発版の 4 つに `ashiato-collector-0.4.0-dev.20261102.apk` を足した置き場
- **WHEN** 開発版の配布物の検査を走らせる
- **THEN** 検査は 0 でない終了コードで終わり、足した APK の名前が示される

#### Scenario: ベータ版の印で、先行公開のリリースになる
- **GIVEN** 番号 `0.4.0` を付けた main の commit
- **WHEN** 印 `v0.4.0-beta.2` で配るときの判定を走らせる
- **THEN** リリースの種類は先行公開で、版番号は `0.4.0-beta.2`

#### Scenario: 印の版とその commit の番号が違えば公開しない
- **GIVEN** 番号 `0.4.0` を付けた main の commit
- **WHEN** 印 `v0.5.0-beta.1` で配るときの判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、リリースは作られない

#### Scenario: 番号の無い commit の印は公開しない
- **GIVEN** 番号 `0.4.0` を付けた commit の後に、番号を付けていない commit を足した main の木
- **WHEN** 番号の無い commit の印 `v0.4.0` で配るときの判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、印の commit に番号が無いことが示される

#### Scenario: main の祖先でない commit の印は公開しない
- **GIVEN** main の祖先でない枝の commit
- **WHEN** その commit の印 `v0.4.0-beta.3` で配るときの判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わり、main の祖先でないことが示される

#### Scenario: 修正の枝の印も、main の祖先でなければ公開しない
- **GIVEN** 印 `v0.3.0` から切った枝 `release/0.3` の commit
- **WHEN** その commit の印 `v0.3.1` で配るときの判定を走らせる
- **THEN** 判定は 0 でない終了コードで終わる

#### Scenario: 配布物が 1 つでも欠ければ公開しない
- **GIVEN** 4 つの配布物のうち PC の収集アプリが無い置き場
- **WHEN** 配布物をそろえて公開する手順を走らせる
- **THEN** 手順は 0 でない終了コードで終わり、欠けた配布物の名前が示され、リリースは作られない

#### Scenario: 決めた形でない印は、どのチャンネルにも配らない
- **WHEN** 印 `v0.4.0-rc.1`・`v0.4`・`release-0.4.0` で配るときの判定を走らせる
- **THEN** どれも判定は 0 でない終了コードで終わる

#### Scenario: 開発版の印は、配った印に数えない
- **GIVEN** 配った印 `v*` が 0 個で、開発版の印 `nightly` だけがある木
- **WHEN** 配った移行の検査と送信契約の版の検査を走らせる
- **THEN** どちらも配った印が 0 個として通る
