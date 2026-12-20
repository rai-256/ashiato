#!/usr/bin/env bash
# サーバの異常の通知に外の中継（押し通知・メール・チャット）の部品を使わないことを確かめる（CH39 / tasks 11.1）。
#
#   tools/check-no-push-relay.sh   # 自己試験（名前を 1 つ足した一時の写しで落ちる）の後に、この木を見る
# rc: 0 = 無い / 1 = ある（名前を出す）/ 2 = 見る相手が無いなど、検査にならない
#
# 携帯は組み立ての定義と解決済みの依存のロック、サーバと PC は Cargo.lock の crate 名を見る。
# 名前は一覧の製品名に加えて、中継の部品が名前に持ちやすい語（mail・push・apns・fcm・imap など）の部分一致で見る
# （一覧に無いメールの部品 `mail-send` などもここで当たる。review/code.md R7・design D17）。
# **限界**: どの語も名前に持たない部品と、標準の HTTP で中継の口を直に呼ぶコードは見つけない（依存の追加は security-review の席も見る）。
set -euo pipefail
cd "$(dirname "$0")/.."

# 部品の名前（大小を区別しない部分一致。拡張正規表現）。`a2` は APNs の
# クライアントなので、短い名前の部分一致にはせず Cargo crate 名の完全一致で見る。
pattern='firebase|google-services|play-services-gcm|onesignal|urbanairship|web-?push|lettre|smtp|sendgrid|mailgun|mailjet|postmark|javax\.mail|jakarta\.mail|android-mail|slack|twilio|teloxide|telegram|discord|serenity|mail|push|apns|fcm|imap|ntfy|gotify|webhook|matrix-sdk'

# 必ず在る相手（無ければ検査にならない）と、在れば見る相手
required=(collector-android/app/build.gradle.kts Cargo.lock)
optional=(collector-android/gradle/libs.versions.toml collector-android/build.gradle.kts collector-android/app/gradle.lockfile)

# 1 ファイルから当たった名前を出す。Cargo.lock は crate 名の行だけ、ほかは行の注記でない所を見る
hits_in() {
  case "$1" in
    *Cargo.lock) sed -n 's/^name = "\(.*\)"$/\1/p' "$1" ;;
    *) grep -vE '^[[:space:]]*(//|/\*|\*|#)' "$1" || true ;;
  esac | { grep -oiE "$pattern|^a2$" || true; } | sort -u
}

# $1 = 木の根
scan() {
  local root="$1" f name rc=0
  for f in "${required[@]}"; do
    [ -f "$root/$f" ] || { echo "error: $f が無い。検査にならない" >&2; return 2; }
  done
  for f in "${required[@]}" "${optional[@]}"; do
    [ -f "$root/$f" ] || continue
    while read -r name; do
      [ -n "$name" ] || continue
      echo "  NG $f: $name" >&2
      rc=1
    done < <(hits_in "$root/$f")
  done
  return "$rc"
}

self_test() {
  local dir f line out rc
  dir=$(mktemp -d)
  # shellcheck disable=SC2064
  trap "rm -rf '$dir'" EXIT
  for f in "${required[@]}" "${optional[@]}"; do
    case "$f" in
      *Cargo.lock) line='name = "lettre"' ;;
      *) line='implementation("com.google.firebase:firebase-messaging:1.0.0")' ;;
    esac
    rm -rf "${dir:?}/tree"
    for g in "${required[@]}" "${optional[@]}"; do
      mkdir -p "$dir/tree/$(dirname "$g")"
      if [ -f "$g" ]; then cp "$g" "$dir/tree/$g"; fi
    done
    printf '\n%s\n' "$line" >> "$dir/tree/$f"
    rc=0
    out=$(scan "$dir/tree" 2>&1) || rc=$?
    [ "$rc" = 1 ] && printf '%s' "$out" | grep -F "NG $f:" >/dev/null \
      || { echo "error: $f に足した名前で落ちない（rc=$rc: $out）" >&2; return 2; }
  done
  # 製品名の一覧に無いメールの部品も、語で当たる（review/code.md R7）
  for line in 'name = "mail-send"' 'name = "a2"' 'name = "serde"'; do
    rm -rf "${dir:?}/tree"
    for g in "${required[@]}" "${optional[@]}"; do
      mkdir -p "$dir/tree/$(dirname "$g")"
      if [ -f "$g" ]; then cp "$g" "$dir/tree/$g"; fi
    done
    printf '\n%s\n' "$line" >> "$dir/tree/Cargo.lock"
    rc=0
    scan "$dir/tree" >/dev/null 2>&1 || rc=$?
    case "$line" in
      *mail-send*|*'"a2"'*) [ "$rc" = 1 ] || { echo "error: Cargo.lock の中継 crate で落ちない（rc=$rc）" >&2; return 2; } ;;
      *) [ "$rc" = 0 ] || { echo "error: 中継でない crate で落ちる（rc=$rc）" >&2; return 2; } ;;
    esac
  done
  rm -f "$dir/tree/Cargo.lock"
  rc=0
  scan "$dir/tree" >/dev/null 2>&1 || rc=$?
  [ "$rc" = 2 ] || { echo "error: Cargo.lock が無くても通る（rc=$rc）" >&2; return 2; }
  echo "OK check-no-push-relay の自己試験"
}

self_test
rc=0
scan . || rc=$?
if [ "$rc" != 0 ]; then
  echo "error: 外の中継の部品がある（上の NG）" >&2
  exit "$rc"
fi
echo "== Scenario: サーバの異常の通知は外の中継の部品を使わない"
