spec-digest: b95c4724676e68356008e096eccc503a337bd22c8adb215f159ec3e20002cc00
- Q4: 写った
答え以外の変更: あり（D3（仮）の作り直し: 資格情報の置き場を「外部 AI 用とローカル AI 用の 2 つの名前」から「本人が付けた名前（`--credential-name`。英小文字・数字・`-` の 1〜32 文字、既定 `default`）ごと」に変えた。spec の Requirement「資格情報の置き場」の本文と Scenario `名前を付ければ、別の資格情報を別の置き場に入れられる`・`使えない名前は断る`・`名前を指定すると、その名前の資格情報で読む`、design の D1 の起動の引数・Migration の `credential clear [--credential-name]`、tasks の Task 2 の引数と名前の検査と本数（-ge 8 → 10）、proposal の「資格情報は本人が付けた名前ごとに置け」、provisional.jsonl の D3 の chosen・rests_on）
答え以外の変更の決定: D3
