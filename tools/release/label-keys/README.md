# PC 用ラベル署名の公開鍵

ここには、本人が `tools/release/label-key.sh new` で作った公開鍵を、作成日を名前にした `.pub` ファイルとして置きます。

公開鍵は OpenSSL の Ed25519 SubjectPublicKeyInfo PEM（`-----BEGIN PUBLIC KEY-----`）です。秘密鍵はリポジトリへ置かず、`ASHIATO_LABEL_KEY` に保管します。
