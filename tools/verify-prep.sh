#!/usr/bin/env bash
# 確認バッチの成果物を作る（harness2 の scripts/verify_batch.sh が呼ぶ。単独でも使える）。
#
#   ./tools/verify-prep.sh <tag>
#     → dist/verify-<tag>/ashiato-server   サーバ（release）
#     → dist/verify-<tag>/web/             画面（vite build）
#     → dist/verify-<tag>/app-debug.apk    Android（JDK / SDK が ~/.local/opt にあるとき）
#     → dist/verify-<tag>/run.sh           DB → サーバ → 画面 → 偽データ を 1 コマンドで起動
#     → dist/verify-<tag>/manifest.md      起動手順（確認手順書の冒頭に載る）
#
# **確認しないといけないタイミングで、できる準備は全部ここでやる。** エミュレータが繋がっていれば APK も入れる
# （実機には入れない。debug の鍵の版が本人の携帯に入らないように。ST53 D14）。
# 人間がやるのは run.sh を叩いて、手順書のとおりに見ることだけ。
set -euo pipefail
cd "$(dirname "$0")/.."
tag="${1:?使い方: $0 <tag>}"
shift
verify_prs=("$@")
if [ "${#verify_prs[@]}" -eq 0 ] && [ -n "${VERIFY_BATCH_PRS:-}" ]; then
  read -r -a verify_prs <<<"$VERIFY_BATCH_PRS"
fi
if [ "${#verify_prs[@]}" -eq 0 ]; then
  # harness2 の現行 verify_batch.sh は tag だけを渡すため、同じ統合木に
  # 残る「verify: #<番号> …」の merge commit も受け渡しとして読む。
  mapfile -t verify_prs < <(git log --format='%s' origin/main..HEAD 2>/dev/null \
    | sed -n 's/^verify: #\([0-9][0-9]*\) .*/\1/p')
fi
out="dist/verify-$tag"
# 回ごとの compose の project（design D13）。DB の容器と置き場が回ごとに分かれ、前の回の DB を新しい版が書き換えない
project="ashiato-verify-$(printf '%s' "$tag" | tr 'A-Z' 'a-z' | tr -c 'a-z0-9\n-' '-')"
mkdir -p "$out"
note() { echo "  $*"; }

# CH46 D6: 配る物を変えた PR の Sandbox 試験は、通常の準備より先に終えて
# manifest の冒頭へ置く。試験の失敗・起動不能は確認バッチの準備を止めない。
sandbox_prs_note=""
if [ -x tools/runtime-tests/sandbox-prs.sh ]; then
  sandbox_prs_rc=0
  sandbox_prs_note=$(tools/runtime-tests/sandbox-prs.sh "$tag" "${verify_prs[@]}" 2>&1) || sandbox_prs_rc=$?
  if [ "$sandbox_prs_rc" -ne 0 ] || [ -z "$sandbox_prs_note" ]; then
    sandbox_prs_note="まっさらな Windows の試験: 起こせなかった（sandbox-prs.sh rc=$sandbox_prs_rc）"
  fi
else
  sandbox_prs_note="まっさらな Windows の試験: 起こせなかった（sandbox-prs.sh が無い）"
fi

# 確認バッチの作業ツリー（`<repo>-verify`。2026-10-14 から main の checkout と別）には `.env` が無い。
# main の checkout の `.env` を写す —— 画面の合言葉と API の合言葉が、人間と端末が知っているもののまま。
# DB の port は tools/ports.sh が作業ツリーごとに差し替える（.env の値はそのまま使える）。main にも無ければ作る
if [ ! -f .env ]; then
  main_root="$(cd "$(git rev-parse --path-format=absolute --git-common-dir)/.." && pwd)"
  if [ "$main_root" != "$PWD" ] && [ -f "$main_root/.env" ]; then
    (umask 077; cp "$main_root/.env" .env)
    echo "== .env を main の checkout から写した"
  else
    ./tools/env-init.sh
  fi
fi
# 写した `.env` の COMPOSE_FILE は同じ形でも、subnet のファイル（docker-compose.subnet.yml）はこの木の値で作り直す（ch06 / design D7）
./tools/env-init.sh

echo "== サーバ（release）"
cargo build -q --release -p ashiato-server --bin ashiato-server
cp target/release/ashiato-server "$out/ashiato-server"

echo "== 画面（build）"
# npm ci は毎回。node_modules があっても dev 依存が欠けていることがある（実測 2026-09-12: vitest と
# @testing-library/react が無く tsc -b が落ちた。CI は毎回 npm ci なので気付かない）
(cd web && npm ci --silent >/dev/null && npm run build --silent >/dev/null)
rm -rf "$out/web" && cp -r web/dist "$out/web"

echo "== Android（APK）"
apk=""; android_note="ビルドしていない（~/.local/opt/jdk21 が無い。tools/android-env.sh を見る）"
if [ -f tools/android-env.sh ] && [ -d "$HOME/.local/opt/jdk21" ]; then
  # shellcheck disable=SC1091
  . ./tools/android-env.sh
  base_url="$(grep -hs '^ashiato.baseUrl=' "$HOME/.gradle/gradle.properties" | tail -1 | cut -d= -f2- || true)"
  if [[ "$base_url" =~ ^http://([^/:?#]+|\[[^]]*\]) ]] && ! [[ "${BASH_REMATCH[1]}" =~ ^(localhost|127\.[0-9.]+|\[::1\])$ ]]; then
    android_note="APK を作っていない。ashiato.baseUrl が平文で loopback でない。docs/network.md の移行の 5 を済ませる"
  elif (cd collector-android && ./gradlew -q :app:assembleDebug >/dev/null 2>&1); then
    cp collector-android/app/build/outputs/apk/debug/app-debug.apk "$out/app-debug.apk"
    apk="$out/app-debug.apk"
    # shellcheck disable=SC1091
    . ./tools/verify-prep-device.sh
    # エミュレータへ入れられなくても準備は止めない。手順書に APK の場所と失敗を書いて続ける
    if placed="$(install_on_emulators "$apk" 2>&1)"; then
      android_note="\`$apk\` を作った。$(printf '%s' "$placed" | paste -sd ' ' -)"
    else
      android_note="\`$apk\` を作ったが、エミュレータへ入れられなかった（$(printf '%s' "$placed" | paste -sd ' ' -)）。手で入れて確かめる"
    fi
  else
    android_note="gradle が落ちた。\`cd collector-android && ./gradlew :app:assembleDebug\` で確かめる"
  fi
fi
note "$android_note"

# ---- run.sh（ビルド済みのものを起動する。ソースからは何も作らない）
# 起動の実体は tools/stack.sh。**人間が見るものと e2e が見るものを同じ起動にする**ため、
# ここでは「どのビルド済みを使うか」だけを渡す（2026-09-18）。
cat > "$out/run.sh" <<EOF
#!/usr/bin/env bash
# 確認バッチ $tag の起動。DB → サーバ（release）→ 偽データ → 画面（build 済み）。Ctrl-C で全部止まる。
#   SEED=max ./dist/verify-$tag/run.sh     # 偽データの量: normal（既定）/ max / empty
set -euo pipefail
cd "\$(dirname "\$0")/../.."
export COMPOSE_PROJECT_NAME="$project"
export SERVER_BIN="dist/verify-$tag/ashiato-server"
export WEB_DIST="dist/verify-$tag/web"
exec ./tools/stack.sh up
EOF
chmod +x "$out/run.sh"

# 手順書に載せる DB の 1 行は、この回の project の DB を指す（run.sh と同じ `$project`。既定の project の DB は別物）
dbq="COMPOSE_PROJECT_NAME=$project docker compose exec -T db psql -U ashiato -d ashiato -tAc"

# ---- 測り直しの間隔を見直す材料（ST05 / design D4 の反転条件）。人間には聞かない。数を残すだけ。
# `c01-clock` の直近 7 日の `trigger = retry` が `hourly` の半分を超えるなら、測り直しを 5 分から 15 分にする。
# DB は回ごと（ST48 / design D13）で、この回の DB は run.sh が初めて作る（まだ空）。端末の測定は前の回の DB に分かれて
# 入っているので、前の回の DB（`ashiato-verify-*`）と ST48 より前の既定の project の DB を 1 つずつ起こして数え、足して判定する
# （止まっていた DB は数えた後に止め直す。待ち受けの port が回をまたいで同じなので、同時には起こさない）。review/code.md R27
clock_sql="select coalesce(sum((payload->>'trigger'='retry')::int),0) as retry, coalesce(sum((payload->>'trigger'='hourly')::int),0) as hourly from core.event where logical_source='c01-clock' and payload->>'kind'='clock-skew' and event_time > now() - interval '7 days'"
clock_note="数えていない（docker が無い、または数えられる DB が 1 つも無い）。run.sh の後に、この回の DB で数える: \`$dbq \"$clock_sql\"\`"
if command -v docker >/dev/null; then
  default_project="$(docker compose config 2>/dev/null | sed -n 's/^name: //p' | awk -v n=1 'NR<=n')"
  n_retry=0 n_hourly=0 counted=()
  for p in $( { docker ps -a --filter label=com.docker.compose.service=db \
                  --format '{{.Label "com.docker.compose.project"}}' 2>/dev/null || true; } \
                | grep -xE "ashiato-verify-.*|${default_project:-^$}" | sort -u); do
    running="$(docker ps -q --filter "label=com.docker.compose.project=$p" --filter label=com.docker.compose.service=db)"
    if [ -z "$running" ] && ! COMPOSE_PROJECT_NAME="$p" docker compose up -d --wait db >/dev/null 2>&1; then
      continue
    fi
    counts="$(COMPOSE_PROJECT_NAME="$p" docker compose exec -T db psql -U ashiato -d ashiato -tAF ' ' -c "$clock_sql" 2>/dev/null || true)"
    [ -n "$running" ] || COMPOSE_PROJECT_NAME="$p" docker compose stop db >/dev/null 2>&1 || true
    [ -n "$counts" ] || continue
    read -r r h <<<"$counts"
    n_retry=$((n_retry + r)) n_hourly=$((n_hourly + h)) counted+=("$p")
  done
  if [ "${#counted[@]}" -gt 0 ]; then
    # 反転条件の判定（retry > hourly/2 ⇔ 2*retry > hourly）。hourly が 0 のときは比が出ないので判定しない。
    if [ "$n_hourly" -eq 0 ]; then
      verdict="hourly が 0 件なので比は出ない（数えた DB に本物の端末の測定が届いていない。偽データの DB では判定できない）"
    elif [ $((2 * n_retry)) -gt "$n_hourly" ]; then
      verdict="**反転条件に当たった**: \`retry\` が \`hourly\` の半分を超えた。測り直しを 5 分から 15 分にする（design D4）"
    else
      verdict="反転条件には当たっていない（\`retry\` は \`hourly\` の半分以下。測り直しは 5 分のまま）"
    fi
    clock_note="DB ${#counted[@]} 個（${counted[*]}）の直近 7 日の合計は \`retry\` = $n_retry 件 / \`hourly\` = $n_hourly 件。$verdict"
  fi
fi
note "c01-clock: $clock_note"

# ---- manifest.md（確認手順書の冒頭に載る。段落ごとに 1 つの note になる）
cat > "$out/manifest.md" <<EOF
$sandbox_prs_note

起動: \`./dist/verify-$tag/run.sh\` —— DB → サーバ（release、ビルド済み）→ 画面（build 済み）→ 偽データ（SEED=normal|max|empty）。Ctrl-C で全部止まる。

画面 \`http://127.0.0.1:5180\`（\`WEB_PORT\` で変えられる）/ API は \`.env\` の BIND（既定 \`127.0.0.1:18787\`）。port が使用中なら run.sh がその場で止まる。どの画面がどの URL かは \`docs/screens.md\`。

画面を開くと合言葉のログインが出る（\`.env\` の \`WEB_PASSWORD\`。\`API_TOKEN\` とは別の値）。読む・作り直すのは画面の合言葉でログインして（\`tools/web-login.sh\`）。API の合言葉は送るだけ。

スマホ・端末から届かせるなら \`https://<手元の網のホスト名>:<port>\`（\`tailscale serve\` の HTTPS。手順は \`docs/network.md\`）（\`.env\` の \`ALLOWED_HOSTS\`） ——  **IP ではなくホスト名**（\`tailscale serve\` はホスト名で振り分けるので、IP 宛は tailscale 自身が 404 を返す。実測 2026-09-16: 収集アプリが \`error=server_404\` を出し続けた）。

確認に使う 1 行（手順書の問いが「手順書の…を叩く」と書いているもの）——
作り直し: \`cookie="\$(tools/web-login.sh http://127.0.0.1:18787)"; curl -sS -H "\$cookie" -H 'content-type: application/json' -X POST http://127.0.0.1:18787/stays/rebuild -d '{"radius_m":30}'\`（戻すときは \`100\`。範囲外の値は 400 で、基準も滞在も変わらない）。
位置が変わっていないこと: \`$dbq "select count(*), md5(string_agg(content_hash, ',' order by content_hash)) from core.event where logical_source='c01-location'"\`（作り直しの前後で同じ値）。

Android: $android_note。接続先は \`~/.gradle/gradle.properties\` の \`ashiato.baseUrl\`（\`collector-android/README.md\`）。

時計のずれの測り直し（\`c01-clock\`）: $clock_note

この回の DB（project \`$project\`）は、確認を終えても消えずに残る（次の回は別の DB に立つ。本体で消した記録も、この DB からは消えない）。消すなら: \`COMPOSE_PROJECT_NAME=$project docker compose down -v\`（この回に電話が送った記録も消える）。design D13・deep.md Q6。

成果物: \`$out/\`（ashiato-server / web / $( [ -n "$apk" ] && echo app-debug.apk || echo "APK なし" ) / run.sh）。ソースは verify ブランチの head。
EOF

# ---- 使ってみる席（CH21）
# 席の呼び出しが落ちても・終わらなくても準備は続ける。上限は台本が出す
# 内側の合計 9,360 秒に、作業ツリー・初期化・片付けの 600 秒を足す。
# 監督役は後ろで起こして wait で待ち、準備に届いた TERM・INT・HUP を trap で
# 前面の timeout へ渡す（timeout は監督役へ、監督役は新しい session の
# verify-batch へ渡す）。外から準備だけが止められても、席と立てた相手を
# 上限まで残さない（review/code.md R76）。timeout は --foreground で準備と
# 同じ process group に置き、group へ送られた信号も直に受ける。
# 席を呼ぶのは、準備を走らせる利用者のホームのスイッチが通常のファイルで、
# 実体のパスがホームの下のその場所そのもののときだけ（既定は呼ばない。ファイルや
# 途中のフォルダが symlink で確認バッチの木の中を指していれば、実体のパスが
# ずれるので切。木の中の同じ名前のファイルや値は読まない。design D41（仮）・
# review/code.md R73・R79）。`~/.local` などが dotfiles の管理による正当な
# symlink でも同じく切になる（安全側。docs/testing.md §4.7 に書いた。R87）。
seat_sw="$HOME/.local/state/ashiato2/tsukau/verify-batch.on"
seat_sig=""
seat_on=""
if [[ -f "$seat_sw" && ! -L "$seat_sw" ]]; then
  seat_home="$(realpath -e -- "$HOME" 2>/dev/null || true)"
  seat_real="$(realpath -e -- "$seat_sw" 2>/dev/null || true)"
  [[ -z "$seat_home" || "$seat_real" != "$seat_home/.local/state/ashiato2/tsukau/verify-batch.on" ]] || seat_on=1
fi
if [[ -z "$seat_on" ]]; then
  seat_para="使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）"
else
  seat_out="$(mktemp)"
  timeout --foreground -k "${TSUKAU_TEST_PREP_KILL_S:-60}" "${TSUKAU_TEST_PREP_LIMIT_S:-9960}" python3 - tools/tsukau/verify-batch.sh "$tag" >"$seat_out" <<'PY' &
import ctypes
import os
import signal
import subprocess
import sys
import time

def die_when_parent_dies():
    # timeout の KILL はこの監督役だけに届く。監督役が強制終了されたら、Linux に
    # 直の子の verify-batch の強制終了を頼む。届くのは直の子だけで、その session の
    # 孫（tsukau.py・env-hook.sh up・claude -p など）は残りうる。準備の外から KILL
    # されたときの残りは受け入れる（review/code.md R77。上限で打ち切るときは、
    # 下の stop_child と主処理が session ごと KILL する）。
    ctypes.CDLL(None).prctl(1, signal.SIGKILL)

child = subprocess.Popen(
    sys.argv[1:], start_new_session=True, preexec_fn=die_when_parent_dies
)

stop = []  # [signum, KILL の期限]。最初の信号でだけ埋める

def stop_child(signum, _frame):
    # ハンドラの中では wait しない。主処理の child.wait() が非再入の
    # _waitpid_lock を持ったまま割り込まれるので、ここで待つと子が終わって
    # いても回収できない（final の R28）。TERM を送って期限を残し、主処理に戻す。
    if stop:
        return
    # TERM の後に自分だけを終えると、timeout の KILL が子の session へ
    # 届かない。cleanup に猶予を与え、外側より先に子の process group を
    # KILL する。その間に監督役自体が死んだときの保険は直の子の強制終了だけ（上）。
    kill_after_s = max(float(os.environ.get("TSUKAU_TEST_PREP_KILL_S", "60")) - 5, 0.1)
    stop.extend([signum, time.monotonic() + kill_after_s])
    try:
        os.killpg(child.pid, signal.SIGTERM)
    except ProcessLookupError:
        pass

signal.signal(signal.SIGTERM, stop_child)
signal.signal(signal.SIGHUP, stop_child)
signal.signal(signal.SIGINT, stop_child)
# 期限つきの wait は lock を取れなければ待たずに戻るので、信号の後も回る
while True:
    try:
        rc = child.wait(timeout=0.2)
        break
    except subprocess.TimeoutExpired:
        if stop and time.monotonic() >= stop[1]:
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            rc = child.wait()
            break
sys.exit(128 + stop[0] if stop else rc)
PY
  seat_pid=$!
  trap 'seat_sig=15; kill -TERM "$seat_pid" 2>/dev/null || true' TERM
  trap 'seat_sig=2; kill -INT "$seat_pid" 2>/dev/null || true' INT
  trap 'seat_sig=1; kill -HUP "$seat_pid" 2>/dev/null || true' HUP
  # trap の付いた信号で wait は先に戻る。監督役が片付けて終わるまで待ち直す
  seat_rc=0; wait "$seat_pid" || seat_rc=$?
  while kill -0 "$seat_pid" 2>/dev/null; do seat_rc=0; wait "$seat_pid" || seat_rc=$?; done
  trap - TERM INT HUP
  seat_para="$(cat "$seat_out")"; rm -f "$seat_out"
  if [[ "$seat_rc" -ne 0 || -z "$seat_para" || -n "$seat_sig" ]]; then
    seat_para="使ってみる席: 呼べなかった（\`tools/tsukau/verify-batch.sh\` が非 0 で終わったか、上限で打ち切った）"
  fi
fi
printf '\n%s\n' "$seat_para" >> "$out/manifest.md"
# 外から止められたら、席を片付けた後に準備も止まる
[[ -z "$seat_sig" ]] || exit $((128 + seat_sig))
# ---- 使ってみる席の終わり

echo "== 出来た: $out/"
ls -1 "$out"
