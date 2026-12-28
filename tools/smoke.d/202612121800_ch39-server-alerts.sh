# smoke.sh の change の節（tools/smoke.d/ の決まりは README.md）。CH39 の縦串。
# ================================================================ サーバの異常の一覧（CH39 / tasks 11.1）
# 縦串のサーバは ASHIATO_BACKUP=off（smoke.sh の本体）なので、判定済みで異常は 0 件。

echo "== CH39: 収集アプリの資格情報で GET /server-alerts が ready と空の一覧を返す"
ch39_body="$ARCHIVE_ROOT/smoke.server-alerts.body"
ch39_code=$(curl -s "${AUTH[@]}" -o "$ch39_body" -w '%{http_code}' "http://$BIND/server-alerts?device_id=c01-smoke")
[ "$ch39_code" = "200" ] || { echo "GET /server-alerts が $ch39_code: $(cat "$ch39_body")"; exit 1; }
jq -e '.status == "ready" and .alerts == []' "$ch39_body" >/dev/null \
  || { echo "ready と空の一覧でない: $(cat "$ch39_body")"; exit 1; }

echo "== CH39: 資格情報を付けない GET /server-alerts は 401"
ch39_code=$(curl -s -o /dev/null -w '%{http_code}' "http://$BIND/server-alerts?device_id=c01-smoke")
[ "$ch39_code" = "401" ] || { echo "資格情報なしの GET /server-alerts が $ch39_code"; exit 1; }
