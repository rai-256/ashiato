# CH45 設定画面のバックアップ操作に使う状態（Task 11）。
# API を通して controls.json にだけ状態を置く。秘密値は要求本文にだけ渡し、標準出力へ出さない。
if [ "$MODE" = "normal" ]; then
  ch45_state_root="${ASHIATO_STATE_DIR:-${HOME:?HOME が必要}/.local/share/ashiato}"
  mkdir -p "$ch45_state_root/backups"
  umask 077
  jq -n '{frequency:"daily",hour:2,full_weekday:"sun",schedule_changed_at:null,
    local:{enabled:true,off_since:null,enabled_since:null},
    offsite:{enabled:true,off_since:null,enabled_since:null},
    retained:[{place:"",repository:"rest:https://old.example/repo"}],
    chosen_place_snapshot:null,offsite_url_snapshot:null}' \
    > "$ch45_state_root/backups/controls-dev.json"
  echo "normal: CH45 拠点内バックアップの状態と残っている写しを入れた"
fi
