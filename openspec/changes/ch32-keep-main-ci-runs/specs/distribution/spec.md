## ADDED Requirements

### Requirement: main への push の CI は、後の push で取り消されない

THE SYSTEM SHALL main への push の CI の run を、後の main への push で取り消さず、待たせもしない（main への push の run は commit ごとに別の同時実行の組に入る）。
THE SYSTEM SHALL PR の CI の run は今のまま、同じ PR の ref ごとの組に入れ、同じ PR に後の push が来たら走っている run を取り消す。
THE SYSTEM SHALL CI の定義のこの形を、検査の台本で確かめる。形が崩れた CI の定義では、検査は 0 でない終了コードで終わる。

導出元: CH32。design D1（仮）・D2（仮）。premises P1・P2・P3。
製品のコードを変える merge の run が、数分後の文書だけの merge の push で取り消されると、番号付けが走らず、番号の印が 1 つも無い間は製品の変更が番号に乗らない（依頼の事実 2026-12-05）。
組を ref のままにして取り消しだけを止める形は採らない —— 同じ組の待ちは 1 本しか持てず、待っている run が次の push で取り消される（premises P1）。

#### Scenario: main への push の run は commit ごとの組に入り、PR の run は ref ごとの組のまま
- **WHEN** 検査の台本が CI の定義を読む
- **THEN** workflow の単位の同時実行の組は、main への push では commit の SHA を含む名前、PR では今と同じ `ci-` に ref を続けた名前になり、走っている run を取り消す設定は今のまま
- **AND** どの job も自分の同時実行の組を持たない

#### Scenario: 同時実行の組の形が崩れた CI の定義では、検査が落ちる
- **WHEN** 検査の台本が、次のどれか 1 つに崩した CI の定義の写しを読む: 組を ref だけに戻す（今の形）・組を ref のままにして取り消しだけを止める・PR も commit ごとの組にする・同時実行の組を消す・job に同時実行の組を足す
- **THEN** どの写しでも検査は 0 でない終了コードで終わる

#### Scenario: 今の CI の定義で検査が通る
- **WHEN** 検査の台本が、この change の後の `.github/workflows/ci.yml` を読む
- **THEN** 検査は終了コード 0 で終わる
