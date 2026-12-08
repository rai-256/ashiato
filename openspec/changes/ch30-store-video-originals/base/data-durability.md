# data-durability の書いた時点の正典（spec_merge.py snapshot。archive の 3-way の base。手で直さない）

### Requirement: 取った後に余白が残らないときは取らない

WHEN 組を取る THE SYSTEM SHALL 写す見込みの大きさを足しても、置き場のドライブに余白（ドライブの大きさの 10 % と 20 GB の大きい方）が残るかを先に確かめる。
IF 余白が残らない THEN THE SYSTEM SHALL その回を取らず、空きが足りない失敗として状態とログに残す。

導出元: NFR-5（記号データは年 3〜6 GB）・FR-66・FR-67。defaults.md C4。premises P12（本人の PC の空きは測っていない）。

#### Scenario: 余白が残らない回は取らずに失敗として残す

- **GIVEN** 置き場のドライブの空きが、写す見込みの大きさと余白の和より小さい
- **WHEN** 取る時刻に達する
- **THEN** 組はできず、状態の最後の失敗の種類は `no_space` である

#### Scenario: 小さいドライブでは 20 GB の余白が効く

- **GIVEN** 置き場のドライブが 100 GB で、写す見込みを足した後の空きが 19 GB
- **WHEN** 取る時刻に達する
- **THEN** 組はできず、最後の失敗の種類は `no_space` である

#### Scenario: 大きいドライブでは 10 % の余白が効く

- **GIVEN** 置き場のドライブが 500 GB で、写す見込みを足した後の空きが 40 GB
- **WHEN** 取る時刻に達する
- **THEN** 組はできず、最後の失敗の種類は `no_space` である

#### Scenario: 余白が残る回は取る

- **GIVEN** 置き場のドライブが 100 GB で、写す見込みを足した後の空きが 21 GB
- **WHEN** 取る時刻に達する
- **THEN** 組が取れる
