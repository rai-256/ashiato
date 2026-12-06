## ADDED Requirements

### Requirement: main への push の CI は、後の push で取り消されない

THE SYSTEM SHALL main への push の CI の run を、commit ごとに別の同時実行の組に入れる。取り消しと待ちは同じ組の中でだけ起きるので、main への push の run は後の main への push で取り消されず、待たされもしない。
THE SYSTEM SHALL PR の CI の run を、`ci-` に PR の ref を続けた名前の組に入れ、同じ PR に後の push が来たら走っている run を取り消す（`cancel-in-progress: true`）。
THE SYSTEM SHALL CI の定義のこの形を検査のスクリプトで確かめ、そのスクリプトとその自己試験を、毎回走る `chain` の job から呼ぶ。形が崩れた CI の定義では、検査は 0 でない終了コードで終わる。

導出元: CH32。design D1（仮）・D2（仮）。premises P1・P2・P3。
製品のコードを変える merge の run が、数分後の文書だけの merge の push で取り消されると、番号付けが走らず、番号の印が 1 つも無い間は製品の変更が番号に乗らない（依頼の事実 2026-12-05）。
組を ref のままにして取り消しだけを止める形は採らない —— 同じ組の待ちは 1 本しか持てず、待っている run が次の push で取り消される（premises P1）。
GitHub の上で実際に取り消されず待たされないことは、CI の定義からは確かめられない。merge の後に main の run の結論と開始の時刻で見る（tasks 4.1）。

#### Scenario: main への push の run は commit ごとの組に入る
- **WHEN** 検査のスクリプトが CI の定義を読む
- **THEN** workflow の単位の同時実行の組は、字面が `${{ github.event_name == 'push' && format('ci-push-{0}', github.sha) || format('ci-{0}', github.ref) }}` と一致する
- **AND** この字面は、main への push では `ci-push-` に commit の SHA を続けた名前になり、PR では `ci-refs/pull/<番号>/merge` になる

#### Scenario: PR の run は ref ごとの組で、後の push が来れば取り消される
- **WHEN** 検査のスクリプトが CI の定義を読む
- **THEN** workflow の単位の同時実行の組は `cancel-in-progress: true` を持つ
- **AND** 組の字面の PR の側は `format('ci-{0}', github.ref)` で、同じ PR の run は同じ組に入る

#### Scenario: job は自分の同時実行の組を持たない
- **WHEN** 検査のスクリプトが CI の定義を読む
- **THEN** `jobs` のどの job も `concurrency` を持たない

#### Scenario: 毎回走る job が、形の検査とその自己試験を呼ぶ
- **WHEN** 検査のスクリプトが CI の定義を読む
- **THEN** `chain` の job は、`./tools/check-version.sh` を走らせる段の直後に、形の検査の自己試験と形の検査を走らせる段をちょうど 1 つ持つ

#### Scenario: 同時実行の組の形が崩れた CI の定義では、検査が落ちる
- **WHEN** 検査のスクリプトが、次のどれか 1 つに崩した CI の定義の写しを読む: 組を `ci-${{ github.ref }}` に戻す・組を `ci-${{ github.ref }}` にして `cancel-in-progress: false` にする・正しい組の字面のまま `cancel-in-progress: false` にする・PR も commit ごとの組にする・同時実行の組を消す・job に同時実行の組を足す・`chain` の job から形の検査を呼ぶ段を消す
- **THEN** どの写しでも検査は 0 でない終了コードで終わる

#### Scenario: repo の CI の定義で検査が通る
- **WHEN** 検査のスクリプトが、repo の `.github/workflows/ci.yml` を読む
- **THEN** 検査は終了コード 0 で終わる
