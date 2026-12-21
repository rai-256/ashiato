# CH45 設定画面のバックアップ操作に使う状態（Task 11）。
# 拠点内を切った状態・拠点外を入れた状態・残っている写し・鍵を、同じ seed で再現する。
# 鍵の本文は標準出力へ出さない（画面へは指紋だけが出る）。ドライブの一覧は e2e が
# /backup/drives の GIVEN として固定し、Windows の実ドライブを Linux で偽装しない。
if [ "$MODE" = "normal" ]; then
  ch45_state_root="${ASHIATO_STATE_DIR:-${HOME:?HOME が必要}/.local/share/ashiato}"
  mkdir -p "$ch45_state_root/backups"
  mkdir -p "$ch45_state_root/offsite"
  umask 077
  jq -n '{frequency:"daily",hour:2,full_weekday:"sun",schedule_changed_at:null,
    local:{enabled:false,off_since:"2026-12-10T00:00:00Z",enabled_since:null},
    offsite:{enabled:true,off_since:null,enabled_since:null},
    retained:[{place:"",repository:"rest:https://old.example/repo"}],
    chosen_place_snapshot:null,offsite_url_snapshot:null}' \
    > "$ch45_state_root/backups/controls.json"
  # 32 文字の Crockford base32。秘密そのものはログへ出さない。
  printf '%s' '0123456789ABCDEFGHJKMNPQRSTVWXYZ' > "$ch45_state_root/offsite/key"
  echo "normal: CH45 拠点内を切った状態、拠点外の鍵、残っている写しを入れた"
fi
