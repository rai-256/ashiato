# CH34: 収集アプリの送信を、サーバの本文の上限に収まる束で送る縦串。tools/smoke.sh の末尾が `.` で読む

# Scenario: 2.5 MB ぶん溜まった未送信が、本物の取り込み口に全部受け付けられる
echo "== Scenario: 2.5 MB ぶん溜まった未送信が、本物の取り込み口に全部受け付けられる"
cargo build -q -p ashiato-collector-windows --example send_byte_limit_smoke
ch34_out=$(./target/debug/examples/send_byte_limit_smoke "http://$BIND" "$API_TOKEN") \
  || { echo "2.5 MB ぶんの未送信を送り切れなかった"; exit 1; }
ch34_device=${ch34_out%% *}
ch34_total=${ch34_out##* }
[ -n "$ch34_device" ] && [ -n "$ch34_total" ] || { echo "台本の出力が読めない: $ch34_out"; exit 1; }
ch34_rows=$(psql -c "SELECT count(*) FROM core.event WHERE device_id='$ch34_device';")
[ "$ch34_rows" = "$ch34_total" ] || { echo "積んだ件数だけ行が入っていない: $ch34_total 件積んで $ch34_rows 行"; exit 1; }
