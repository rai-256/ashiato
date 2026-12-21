# CH45 設定画面のバックアップ操作に使う状態（Task 11）。
# API を通して controls.json にだけ状態を置く。秘密値は要求本文にだけ渡し、標準出力へ出さない。
if [ "$MODE" = "normal" ]; then
  local_body=$(jq -nc --arg password "${WEB_PASSWORD:?WEB_PASSWORD が必要}" '{enabled:false, password:$password}')
  curl -sS -f "${READ[@]}" -X PUT "http://$BIND/backup/settings/local" \
    -H 'content-type: application/json' --data "$local_body" >/dev/null
  echo "normal: CH45 拠点内バックアップを切った状態を入れた"
fi
