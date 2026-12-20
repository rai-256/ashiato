# CH30: 動画の原本も D-02 に入る・原本の置き場の量の読み出しの縦串。tools/smoke.sh の末尾が `.` で読む
# 端末の側は計測テスト（MediaCaptureInstrumentedTest）が見る。ここは本物のサーバに、収集側が送る形の記録と動画のバイトを送り、
# D-01 の行と D-02 のファイル（撮影の年/月のフォルダ）を見る。ST09 の縦串の変数と関数（media_record / media_put）をそのまま使う

ch30_video_file="collector-android/app/src/test/resources/media/video-gps.mp4"
ch30_video_sha=$(sha256sum "$ch30_video_file" | cut -d' ' -f1)

# Scenario: 動画を撮ると、原本が D-02 に入る
echo "== CH30. 動画の記録を送り、原本を PUT して、D-01 の行と D-02 の撮影の年/月のフォルダのファイル（バイト一致）を見る"
code=$(post "$(media_record 30000001-0000-4000-8000-000000000001 c01-video "$ch30_video_sha" video-gps.mp4)")
[ "$code" = "200" ] || { echo "動画の記録が $code"; exit 1; }
[ "$(jq -r '.[0].accepted' /tmp/smoke.body)" = "true" ] || { echo "動画の記録が受理されない: $(cat /tmp/smoke.body)"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='c01-video' AND payload->>'sha256'='$ch30_video_sha';")" = "1" ] \
  || { echo "動画の記録が D-01 に 1 行入っていない"; exit 1; }
code=$(media_put "$ch30_video_sha" "$ch30_video_file")
[ "$code" = "201" ] || { echo "動画の原本の PUT が 201 でない: $code: $(cat /tmp/smoke.media.body)"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.media_original WHERE sha256='$ch30_video_sha';")" = "1" ] \
  || { echo "動画の受け取りの行が 1 つ無い"; exit 1; }
# 記録の出来事の時刻は 2026-09-08 02:00Z（Asia/Tokyo）→ 2026/09 のフォルダ
placed=$(find "$ASHIATO_MEDIA_DIR/2026/09" -type f -name '*video-gps*')
[ "$(printf '%s\n' "$placed" | grep -c .)" = "1" ] || { echo "撮影の年/月のフォルダに動画のファイルが 1 つでない: $placed"; exit 1; }
cmp "$ch30_video_file" "$placed" || { echo "D-02 の動画のバイトが端末のファイルと違う"; exit 1; }
[ -z "$(find "$ASHIATO_MEDIA_DIR/.incoming" -type f 2>/dev/null)" ] || { echo ".incoming に書きかけが残った"; exit 1; }
[ "$(curl -s "${AUTH[@]}" -o /dev/null -w '%{http_code}' -I "http://$BIND/media/originals/$ch30_video_sha?user_id=$MEDIA_USER")" = "200" ] \
  || { echo "受け取り済みの動画の問い合わせ（HEAD）が 200 でない"; exit 1; }

# 印なし（読み出しの口の形と、場所を出さないこと。Scenario は ch30_tests.rs と e2e が担保する。code.md R34）
echo "== CH30. GET /media/storage がレベルとドライブの行を返し、置き場の場所を出さない"
ch30_body="$ARCHIVE_ROOT/smoke.storage.body"
code=$(curl -s "${AUTH[@]}" -o "$ch30_body" -w '%{http_code}' "http://$BIND/media/storage?user_id=$MEDIA_USER")
[ "$code" = "200" ] || { echo "GET /media/storage が $code: $(cat "$ch30_body")"; exit 1; }
case "$(jq -r '.level' "$ch30_body")" in
  ok|soon|backup_stopped|refusing) ;;
  *) echo "レベルが読めない: $(cat "$ch30_body")"; exit 1 ;;
esac
[ "$(jq -r '.drives | length' "$ch30_body")" -ge 1 ] || { echo "ドライブの行が無い: $(cat "$ch30_body")"; exit 1; }
[ "$(jq -r '.drives[0] | has("name") and has("free_bytes") and has("total_bytes")' "$ch30_body")" = "true" ] \
  || { echo "ドライブの行に名前・空き・大きさが無い"; exit 1; }
if grep -qF "$ASHIATO_MEDIA_DIR" "$ch30_body" || grep -qF "video-gps" "$ch30_body" || grep -qF "$ch30_video_sha" "$ch30_body"; then
  echo "GET /media/storage に置き場の場所かファイル名・ハッシュが出ている"; exit 1
fi

# Scenario: 起動すると空きが 1 つ測られて残る
echo "== CH30. 起動した本物のサーバが、状態の置き場の storage/free-history*.json に起動の後の空きを 1 行残している"
# 状態の置き場は tools/smoke.sh が一時の場所（$ARCHIVE_ROOT/state）に向けている（開発者の本物の置き場に書かない。code.md R31）
ch30_state="${ASHIATO_STATE_DIR:?tools/smoke.sh が ASHIATO_STATE_DIR を一時の場所に向ける}"
case "$ch30_state" in "$ARCHIVE_ROOT"/*) ;; *) echo "縦串の状態の置き場が一時の場所でない"; exit 1 ;; esac
ch30_history=$(ls -t "$ch30_state"/storage/free-history*.json 2>/dev/null | awk -v n=1 'NR<=n')
[ -n "$ch30_history" ] || { echo "空きの記録のファイルが $ch30_state/storage に無い（起動時の監視が配線されていない）"; exit 1; }
# 前の回のファイルが残っていても通らないように、このサーバの起動より後に測った行があることを見る
ch30_started=$(stat -c %Y "/proc/$SRV")
ch30_latest=$(jq -r '[.drives[][] | .at | sub("\\.[0-9]+"; "") | fromdateiso8601] | max // 0' "$ch30_history")
[ "$ch30_latest" -ge $((ch30_started - 5)) ] \
  || { echo "空きの記録に、このサーバの起動より後の行が無い（最後の行 $ch30_latest・起動 $ch30_started）"; exit 1; }
if grep -qF "$ASHIATO_MEDIA_DIR" "$ch30_history"; then echo "空きの記録に置き場の場所が出ている"; exit 1; fi
