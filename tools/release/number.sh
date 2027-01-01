#!/usr/bin/env bash
# 印を配布元へ作り（tag。番号の印 build-<番号> と、ラベルを付けた番号の記録のタグ v<番号>）、番号で組んだ配布物を配布元の下書きのリリースへ置く（place）。
# 番号の判定は version.sh number。ここは判定された番号を記録し、置くだけ（D1（仮）・D2（仮）・D7）。
# 上書き（--clobber）と公開はしない。
# tag は、書き込み用のデプロイ鍵（ASHIATO_TAG_KEY）を持つ job だけが走らせる（number.yml の tag・label.yml の record）。
# その job では、製品のコードも、番号の commit の台本も走らせない。鍵が無い・使えないときは止まり、ほかの資格情報では作らない。
# prune は、ラベルを一度も付けていない（記録のタグ v<番号> が無い）番号の下書きの配布物だけを 91 日を過ぎてから消す（D8・D19）。
# 下書きのリリース・タグ build-* は消さない。
set -euo pipefail
# 鍵は、鍵のファイルを書く所だけが使う。子の処理の環境へは渡さない
export -n ASHIATO_TAG_KEY

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
REMOTE="${ASHIATO_NUMBER_REMOTE:-origin}"
# GitHub の SSH のホスト鍵。相手をこの 3 つに固定する。
# 公式の文書（GitHub's SSH key fingerprints）の指紋と、https://api.github.com/meta の ssh_keys が同じ事を 2026-12-29 に見た。
# GitHub が鍵を替えたら push が止まるので、同じ 2 つを見比べてから PR で替える
GITHUB_HOST_KEYS='github.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl
github.com ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTYAAABBBEmKSENjQEezOmxkZMy7opKgwFB9nkt5YRrYMjNuG5N87uRgg6CLrbo5wAdT/y6v0mKV0U2w0WZ2YB/++Tpockg=
github.com ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABgQCj7ndNxQowgcQnjshcLrqPEiiphnt+VTTvDP6mHBL9j1aNUkY4Ue1gvwnGLVlOhGeYrnZaMgRK6+PKCUXaDbC7qtbW8gIkhL7aGCsOr/C56SJMy/BCZfxd1nWzAOxSDPgVsmerOBYfNqltV9/hWCqBywINIR+5dIg6JTJ72pcEpEjcYgXkE2YEFXV1JHnsKgbLWNlhScqb2UmyRkQyytRLtL+38TGxkxCflmO+5Z8CSSNY7GidjMIZ7Q4zMjA2n1nGrlTDkzwDCsw+wqFPGQA179cnfGWOWRVruj16z6XyvxvjJwbz0wQZ75XK5tKSb7FNyeIEs4TT4jk+S4dhPeAUC5y+bDYirYgM4GC7uEnztnZyaVWQ7B381AK4Qdrwt51ZqExKbQpTUNn+EjqoTwvqNj4kqx5QUCI0ThS/YkOxJCXmPUWZbhjpCg56i+2aB6CmK2JGhn57K5mj0MNdBXA4/WnwH6XoPWJzK5Nyu2zB3nAZp+S5hpQs+p1vN1/wsjk='

# 外から来た文の、run への命令の目印を崩す（理由は label.sh の同じ 2 行）
log_text() { LC_ALL=C sed -u -e 's/\r/ /g' -e ':again' -e 's/::/: :/g' -e 'tagain' -e 's/##\[/## [/g'; }
with_safe_stderr() { { "$@" 2>&1 1>&3 | log_text >&2; } 3>&1; }
die() { echo "NG: $*" >&2; exit 1; }
usage() {
  echo "使い方: $0 tag build <番号> <commit>|tag v <番号> <commit> <official|beta>|place <番号> <commit> <置き場>|complete <番号> <commit>|prune|--self-test" >&2
  exit 2
}

check_number() {
  [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "番号の形が違う: $1"
}

full_commit() {
  local commit
  commit=$(git -C "$ROOT" rev-parse --verify -q "$1^{commit}") || die "commit が無い: $1"
  [[ "$commit" =~ ^[0-9a-f]{40}$ ]] || die "commit が 40 桁でない: $commit"
  echo "$commit"
}

# 配布元の印 $1（build-<番号> か v<番号>）が指す commit（無ければ空）。軽い印でも注釈つきでも commit を返す
remote_tag_commit() {
  local name="$1" lines sha ref commit=""
  lines=$(git -C "$ROOT" ls-remote "$REMOTE" "refs/tags/$name" "refs/tags/$name^{}") || die "配布元の印を読めない"
  while read -r sha ref; do
    [[ -n "$sha" ]] || continue
    # 注釈つきの印は ^{} の行（commit）を優先する
    if [[ "$ref" == "refs/tags/$name^{}" || -z "$commit" ]]; then commit=$sha; fi
  done <<<"$lines"
  echo "$commit"
}

# デプロイ鍵で、参照 1 つだけを配布元へ push する。鍵のファイルは使う間だけ置き、落ちても残さない
push_with_key() {
  local refspec="$1" key="${ASHIATO_TAG_KEY:-}" ssh_command
  unset ASHIATO_TAG_KEY
  key="${key//$'\r'/}"  # Windows から貼った鍵の行末（CRLF のままだと鍵として読めない）
  [[ "${GITHUB_REPOSITORY:-}" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "リポジトリの名前（GITHUB_REPOSITORY）が無いか形が違い、印を作れない"
  [[ -n "${key//[[:space:]]/}" ]] \
    || die "印を作るデプロイ鍵 ASHIATO_TAG_KEY が無いか空。Environment number に置いてから走らせ直す（docs/release.md §3.2）。ほかの資格情報では作らない"
  # EXIT の trap は関数の外で走るので、置き場は local にしない（die で抜けても消す）
  key_dir=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/tag-key.XXXXXX")
  trap 'rm -rf "${key_dir:-}"' EXIT
  (umask 077; printf '%s\n' "$key" >"$key_dir/key")
  printf '%s\n' "$GITHUB_HOST_KEYS" >"$key_dir/known_hosts"
  ssh-keygen -y -P '' -f "$key_dir/key" >/dev/null 2>&1 || die "デプロイ鍵 ASHIATO_TAG_KEY を鍵として読めない（改行が欠けた・合言葉つき・別の値）。印を作らない"
  # 利用者と機械の設定・ほかの鍵・ssh-agent は使わない。相手のホスト鍵は上の 3 つだけを信じる
  ssh_command="ssh -F /dev/null -i $(printf %q "$key_dir/key") -o IdentitiesOnly=yes -o IdentityAgent=none -o BatchMode=yes"
  ssh_command+=" -o StrictHostKeyChecking=yes -o UserKnownHostsFile=$(printf %q "$key_dir/known_hosts") -o GlobalKnownHostsFile=/dev/null -o UpdateHostKeys=no"
  # 同じ名前の印が先にあれば、配布元がこの push を断る（D7）。強制はしない
  GIT_SSH_COMMAND="$ssh_command" GIT_TERMINAL_PROMPT=0 git -C "$ROOT" push -q "git@github.com:$GITHUB_REPOSITORY.git" "$refspec" \
    || die "デプロイ鍵で印を push できない: ${refspec##*refs/tags/}（鍵が登録されていない・書き込みを許していない・同じ名前の印が先にある）"
  rm -rf "$key_dir"
}

# 印を 1 つ作る。build は番号の印（軽い印）、v はラベルを付けた番号の記録のタグ（最初のラベルと日時を持つ注釈つき）。
# 渡された番号と commit は、ここで形と、main に直に並ぶ commit かを見る（前の job の答えをそのまま信じない）
tag() {
  local kind="$1" number="$2" commit="$3" label="${4:-}" name existing first_parent refspec
  [[ "$number" =~ ^(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*)){2}$ ]] || die "番号の形が違う: $number"
  [[ "$commit" =~ ^[0-9a-f]{40}$ ]] || die "commit が 40 桁でない: $commit"
  if [[ "$kind" == v ]]; then
    case "$label" in official | beta) ;; *) die "ラベルは official か beta: $label" ;; esac
    name="v$number"
  else
    name="build-$number"
  fi
  first_parent=$(git -C "$ROOT" rev-list --first-parent "refs/remotes/$REMOTE/main") || die "配布元の main の並びを手元で読めない"
  grep -qxF -- "$commit" <<<"$first_parent" || die "commit $commit は main に直に並ぶ commit でない。印を作らない"
  # 記録のタグは、番号の印が指す commit にだけ打つ
  if [[ "$kind" == v ]]; then
    existing=$(remote_tag_commit "build-$number")
    [[ "$existing" == "$commit" ]] || die "番号の印 build-$number が別の commit を指しているか無い: ${existing:-<無い>}（渡した commit $commit）"
  fi
  existing=$(remote_tag_commit "$name")
  if [[ -n "$existing" ]]; then
    [[ "$existing" == "$commit" ]] || die "印 $name は別の commit を指している: $existing（渡した commit $commit）"
    echo "OK: 印 $name は既にある"
    return 0
  fi
  refspec="$commit:refs/tags/$name"
  if [[ "$kind" == v ]]; then
    git -C "$ROOT" -c user.name='github-actions[bot]' -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
      tag -a -f -m "ashiato-label: $label $(now_utc)" "$name" "$commit" >/dev/null || die "記録のタグを作れない"
    refspec="refs/tags/$name:refs/tags/$name"
  fi
  push_with_key "$refspec"
  [[ "$(remote_tag_commit "$name")" == "$commit" ]] || die "印 $name が配布元で番号の commit を指していない"
  echo "OK: 印 $name を作った"
}

# 配布物の名前の版は <番号>-build（番号の下書きも公開リリースも。D6）。組み立ての印の版番号は <番号> のまま
expected_names() {
  local number="$1" asset="$1-build"
  printf '%s\n' \
    "ashiato-server-${asset}-linux-x86_64.tar.gz" \
    "ashiato-server-${asset}-windows-x86_64.zip" \
    "ashiato-collector-windows-${asset}-x86_64.zip" \
    "ashiato-collector-${asset}.apk" \
    "ashiato-collector-${asset}-unsigned.apk"
}

# 今の UTC の日時。自己試験だけが ASHIATO_NOW で差し替える
now_utc() { echo "${ASHIATO_NOW:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}"; }

place() {
  local number="$1" commit dir="$3" name tag_commit view err err_text rc body line want
  local -a names=() missing=() have=()
  check_number "$number"
  commit=$(full_commit "$2")
  [[ -d "$dir" ]] || die "配布物の置き場が無い: $dir"
  mapfile -t names < <(expected_names "$number")
  for name in "${names[@]}"; do
    [[ -f "$dir/$name" ]] || die "欠けた配布物: $name"
  done
  # 置く前に検査する。落ちれば配布元へ何も書かない（R10）
  "$ROOT/tools/release/check-artifacts.sh" "$dir" --allow-debug-key --expect-version "$number" --asset-version "$number-build" >/dev/null \
    || die "配布物の検査に落ちた。配布元へ何も書かない"

  tag_commit=$(remote_tag_commit "build-$number")
  [[ -n "$tag_commit" ]] || die "印 build-$number が配布元に無い（先に tag を走らせる）"
  [[ "$tag_commit" == "$commit" ]] || die "印 build-$number は別の commit を指している: $tag_commit（渡した commit $commit）"

  want="ashiato-build: $number $commit"
  # stderr は読んだらすぐ消す（RETURN の trap は die の exit で走らず、一時ファイルが残った。code.md R15）
  err=$(mktemp "${TMPDIR:-/tmp}/number-gh-err.XXXXXX")
  rc=0
  view=$(gh release view "build-$number" --json body,isDraft,assets 2>"$err") || rc=$?
  err_text=$(cat "$err"); rm -f "$err"
  if (( rc != 0 )); then
    grep -qi 'release not found' <<<"$err_text" || die "下書きを読めない: $err_text"
    gh release create "build-$number" --draft --title "$number" --target "$commit" --notes "$want"$'\n'"ashiato-built-at: $(now_utc)" >/dev/null
    have=()
  else
    [[ "$(jq -r '.isDraft' <<<"$view")" == true ]] || die "build-$number は下書きでない。何も置かない"
    body=$(jq -r '.body // ""' <<<"$view")
    # 90 日で配布物を消した番号は、同じ commit からでも組み直して下書きへ戻さない（D19）
    ! grep -q '^ashiato-pruned:' <<<"$body" || die "build-$number は配布物を消した番号。組み直さず、何も置かない"
    # 説明文の commit が渡した commit と違えば、前の commit の配布物を揃っていると読まずに止める（R3）
    line=$(grep -E '^ashiato-build: ' <<<"$body" | awk -v n=1 'NR<=n' || true)
    [[ "$line" == "$want" ]] || die "下書きの説明文が渡した commit と違う: ${line:-<行が無い>}（期待 $want）"
    mapfile -t have < <(jq -r '.assets[].name' <<<"$view")
  fi
  for name in "${names[@]}"; do
    local found=0 existing
    for existing in "${have[@]+"${have[@]}"}"; do [[ "$existing" == "$name" ]] && found=1; done
    (( found )) || missing+=("$dir/$name")
  done
  (( ${#missing[@]} == 0 )) && return 0
  gh release upload "build-$number" "${missing[@]}" >/dev/null
}

# 下書きに配布物が名前で全部揃っているか。揃っていれば complete=yes、そうでなければ complete=no を出す（読むだけ）。
# 配布物を消した印（説明文の ashiato-pruned: の行）がある下書きは complete=pruned。
# 下書きでない・説明文の commit が違う・読めない、はどれも no（組み立てと置く手順を飛ばさず、place に止めさせる）
complete() {
  local number="$1" commit view name have
  check_number "$number"
  commit=$(full_commit "$2")
  view=$(gh release view "build-$number" --json body,isDraft,assets 2>/dev/null) || { echo "complete=no"; return 0; }
  [[ "$(jq -r '.isDraft' <<<"$view")" == true ]] || { echo "complete=no"; return 0; }
  # 配布物を消した番号は、組み立てと置く手順を飛ばす（D19・D20）
  if jq -r '.body // ""' <<<"$view" | grep '^ashiato-pruned:' >/dev/null; then echo "complete=pruned"; return 0; fi
  jq -r '.body // ""' <<<"$view" | grep -xF "ashiato-build: $number $commit" >/dev/null || { echo "complete=no"; return 0; }
  have=$(jq -r '.assets[].name' <<<"$view")
  while IFS= read -r name; do
    grep -qxF "$name" <<<"$have" || { echo "complete=no"; return 0; }
  done < <(expected_names "$number")
  echo "complete=yes"
}

# 91 日（90 日 + 余白の 1 日）
PRUNE_AFTER_SECONDS=$((91 * 86400))

# prune が落ちた要求を、注釈と run の要約に書く（D20）。標準出力の ::error:: の行は GitHub の注釈になる
prune_failure() {
  local number="$1" request="$2" rc="$3" text="$4"
  # 要求は、下書きの説明文と配布物の名前を含む
  echo "::error::番号 $number の配布物を消す手順が落ちた: $(log_text <<<"$request")（終了コード $rc）"
  if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
    {
      echo "### 番号の下書きを消す手順が落ちた"
      echo "- 番号: $number"
      echo "- 落ちた要求: \`$request\`（終了コード $rc）"
      [[ -z "$text" ]] || echo "- 出力: $text"
    } >>"$GITHUB_STEP_SUMMARY"
  fi
}

# 正式版かベータ版のラベルを一度も付けていない番号の下書きの配布物を、作った日時から 91 日を過ぎたら消す（D8・D19）。
# 配布元の記録のタグ v<番号> が無い番号だけ。ラベルの操作を止める変数（ASHIATO_LABELS_OPEN）は見ない。
# 先に説明文へ ashiato-pruned: の行を足し、その後で配布物を 1 つずつ消す（途中で落ちても、走らせ直すと残りを消す）。
# 下書きのリリースとタグ build-* は消さない。落ちた要求は注釈と要約に書き、最後に 0 でない終了コードで終わる
prune() {
  local now_text now tags_out list tag number view body built_at built failures=0 name request rc err err_text
  local -a recorded=() have=()
  now_text=$(now_utc)
  now=$(date -u -d "$now_text" +%s) || die "今の日時を読めない: $now_text"
  if ! tags_out=$(git -C "$ROOT" ls-remote --refs --tags "$REMOTE" 'refs/tags/v*' 2>/dev/null); then
    echo "::warning::配布元の記録のタグを読めないので、何も消さない"
    return 0
  fi
  mapfile -t recorded < <(sed -n 's#^[0-9a-f]\{40\}[[:space:]]refs/tags/v\(.*\)$#\1#p' <<<"$tags_out")
  list=$(gh release list --limit 1000 --json tagName,isDraft 2>/dev/null) || { echo "::warning::下書きの一覧を読めないので、何も消さない"; return 0; }
  while IFS= read -r tag; do
    [[ "$tag" == build-* ]] || continue
    number="${tag#build-}"
    [[ "$number" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || continue
    local has_record=0 r
    for r in "${recorded[@]+"${recorded[@]}"}"; do [[ "$r" == "$number" ]] && has_record=1; done
    (( has_record )) && continue
    # 読めない下書き・日時を解せない下書きは消さないが、黙って飛ばさず注釈と要約に出す（code.md R15）
    request="gh release view $tag --json body,isDraft,assets"
    err=$(mktemp "${TMPDIR:-/tmp}/number-prune-err.XXXXXX"); rc=0
    view=$(gh release view "$tag" --json body,isDraft,assets 2>"$err" </dev/null) || rc=$?
    err_text=$(cat "$err"); rm -f "$err"
    if (( rc != 0 )); then prune_failure "$number" "$request" "$rc" "$err_text"; failures=$((failures + 1)); continue; fi
    [[ "$(jq -r '.isDraft' <<<"$view")" == true ]] || continue
    body=$(jq -r '.body // ""' <<<"$view")
    mapfile -t have < <(jq -r '.assets[].name' <<<"$view")
    if ! grep -q '^ashiato-pruned:' <<<"$body"; then
      built_at=$(grep -E '^ashiato-built-at: ' <<<"$body" | awk -v n=1 'NR<=n' | sed 's/^ashiato-built-at: //' || true)
      [[ -n "$built_at" ]] || continue
      if ! built=$(date -u -d "$built_at" +%s 2>/dev/null); then
        prune_failure "$number" "date -u -d '$built_at'（説明文の ashiato-built-at: の日時を解せない）" 1 ""
        failures=$((failures + 1)); continue
      fi
      (( now - built > PRUNE_AFTER_SECONDS )) || continue
      request="gh release edit $tag --notes <説明文に ashiato-pruned: の行を足す>"
      err=$(mktemp "${TMPDIR:-/tmp}/number-prune-err.XXXXXX"); rc=0
      gh release edit "$tag" --notes "$body"$'\n'"ashiato-pruned: $now_text" >/dev/null 2>"$err" </dev/null || rc=$?
      err_text=$(cat "$err"); rm -f "$err"
      if (( rc != 0 )); then prune_failure "$number" "$request" "$rc" "$err_text"; failures=$((failures + 1)); continue; fi
    fi
    for name in "${have[@]+"${have[@]}"}"; do
      [[ -n "$name" ]] || continue
      request="gh release delete-asset $tag $name --yes"
      err=$(mktemp "${TMPDIR:-/tmp}/number-prune-err.XXXXXX"); rc=0
      gh release delete-asset "$tag" "$name" --yes >/dev/null 2>"$err" </dev/null || rc=$?
      err_text=$(cat "$err"); rm -f "$err"
      if (( rc != 0 )); then prune_failure "$number" "$request" "$rc" "$err_text"; failures=$((failures + 1)); break; fi
    done
  done < <(jq -r '.[] | select(.isDraft) | .tagName' <<<"$list")
  (( failures == 0 )) || return 1
}

self_test() {
  local work out rc
  work=$(mktemp -d "${TMPDIR:-/tmp}/number-self-test.XXXXXX")
  trap 'rm -rf "${work:-}"' RETURN
  local bare="$work/origin.git" d="$work/tree" fake="$work/bin" calls="$work/gh-calls" state="$work/gh-state" pushes="$work/pushes"
  mkdir -p "$fake" "$state" "$work/tmp"
  : >"$calls"; : >"$pushes"
  # 試験の中の一時ファイルは $work/tmp に作らせ、最後に空かを見る（die で抜けても残さない。code.md R15）
  local outer_tmp="${TMPDIR:-}"
  export TMPDIR="$work/tmp"

  # 偽の配布元（git）。push ごとに更新した参照を控える
  git init -q --bare -b main "$bare"
  cat >"$bare/hooks/pre-receive" <<EOF
#!/usr/bin/env bash
while read -r old new ref; do echo "\$ref" >>"$pushes"; done
EOF
  chmod +x "$bare/hooks/pre-receive"

  # 偽の gh。下書きは \$state/release.json に持つ。要求は全部 \$calls に残す
  cat >"$fake/gh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >>"${NUMBER_FAKE_CALLS:?}"
state="${NUMBER_FAKE_STATE:?}"
case "$1 $2" in
  "release view")
    [[ -z "${NUMBER_FAKE_FAIL_VIEW:-}" ]] || { printf 'HTTP 502: view failed\n  ::error::fake\nx ##[error]fake\nx\r::error::fake\n' >&2; exit 42; }
    [[ -f "$state/release.json" ]] || { echo "release not found" >&2; exit 1; }
    cat "$state/release.json" ;;
  "release create")
    [[ ! -f "$state/release.json" ]] || exit 30
    notes=""; tag_name="$3"; shift 2
    while [[ $# -gt 0 ]]; do
      if [[ "$1" == --notes ]]; then notes="$2"; shift 2; else shift; fi
    done
    jq -n --arg body "$notes" --arg tag "$tag_name" '{tagName: $tag, isDraft: true, body: $body, assets: []}' >"$state/release.json" ;;
  "release list")
    if [[ -f "$state/release.json" ]]; then jq '[{tagName: .tagName, isDraft: .isDraft}]' "$state/release.json"; else echo '[]'; fi ;;
  "release edit")
    [[ -f "$state/release.json" ]] || exit 32
    notes=""; shift 3
    while [[ $# -gt 0 ]]; do
      if [[ "$1" == --notes ]]; then notes="$2"; shift 2; else shift; fi
    done
    jq --arg body "$notes" '.body = $body' "$state/release.json" >"$state/release.json.new"
    mv "$state/release.json.new" "$state/release.json" ;;
  "release delete-asset")
    [[ -z "${NUMBER_FAKE_FAIL_DELETE:-}" ]] || { echo "HTTP 500: delete failed" >&2; exit 41; }
    jq --arg n "$4" '.assets |= map(select(.name != $n))' "$state/release.json" >"$state/release.json.new"
    mv "$state/release.json.new" "$state/release.json" ;;
  "release upload")
    shift 2; shift   # tag
    for f in "$@"; do
      [[ "$f" != --* ]] || exit 31
      jq --arg n "$(basename "$f")" '.assets += [{name: $n}]' "$state/release.json" >"$state/release.json.new"
      mv "$state/release.json.new" "$state/release.json"
    done ;;
  *) exit 99 ;;
esac
EOF
  chmod +x "$fake/gh"

  # 偽の ssh。受けた接続を $ssh_log に残し、相手・ホスト鍵・鍵のファイル・環境を確かめてから、偽の配布元の受け口を起こす。
  # 登録してある鍵は $work/deploy だけ
  local ssh_log="$work/ssh-calls" deploy="$work/deploy" stranger="$work/stranger" tag_key
  : >"$ssh_log"
  ssh-keygen -q -t ed25519 -N '' -C '' -f "$deploy"; ssh-keygen -q -t ed25519 -N '' -C '' -f "$stranger"
  cat >"$fake/ssh" <<EOF
#!/usr/bin/env bash
set -euo pipefail
echo "\$*" >>"$ssh_log"
! env | grep -q 'ASHIATO_TAG_KEY' || { echo "鍵が環境にある" >>"$ssh_log"; exit 92; }
key=""; opts=""; config=""
while [[ \$# -gt 0 ]]; do
  case "\$1" in -i) key="\$2"; shift 2 ;; -F) config="\$2"; shift 2 ;; -o) opts+="\$2"\$'\n'; shift 2 ;; -*) shift ;; *) break ;; esac
done
[[ "\$1" == git@github.com && "\$2" == "git-receive-pack 'o/throwaway.git'" && "\$config" == /dev/null ]] || exit 91
for o in StrictHostKeyChecking=yes IdentitiesOnly=yes IdentityAgent=none BatchMode=yes GlobalKnownHostsFile=/dev/null; do grep -qxF "\$o" <<<"\$opts" || exit 93; done
known="\$(sed -n 's/^UserKnownHostsFile=//p' <<<"\$opts")"
[[ "\$(ssh-keygen -lf "\$known" | cut -d' ' -f2 | sort | tr '\n' ' ')" == "$(printf '%s\n' SHA256:+DiY3wvvV6TuJJhbpZisF/zLDA0zPMSvHdkr4UvCOqU SHA256:p2QAMXNIC1TJYWeIOttrVc98/R1BUFWu3/LiyKgUfQM SHA256:uNiVztksCsDhcc0u9e8BujQXVUpKZIDTMczCvj3tD2s | sort | tr '\n' ' ')" ]] || exit 94
[[ "\$(stat -c %a "\$key")" == 600 && "\$(stat -c %a "\$(dirname "\$key")")" == 700 ]] || exit 95
[[ "\$(ssh-keygen -y -f "\$key" | cut -d' ' -f1,2)" == "$(cut -d' ' -f1,2 "$deploy.pub")" ]] || { echo "git@github.com: Permission denied (publickey)." >&2; exit 255; }
exec git-receive-pack "$bare"
EOF
  chmod +x "$fake/ssh"
  tag_key="$(cat "$deploy")"

  # 使い捨ての木。number.sh は自分の置き場の根の check-artifacts.sh を呼ぶので、偽の検査（.dirty の印を持つ置き場を落とす）を置く
  mkdir -p "$d/tools/release"
  cp "$ROOT/tools/release/number.sh" "$ROOT/tools/release/version.sh" "$ROOT/tools/release/changes.sh" "$d/tools/release/"
  echo 0 >"$d/tools/release/MAJOR"
  cat >"$d/tools/release/check-artifacts.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
dir="$1"; [[ -d "$dir" ]] || exit 2
[[ "$2 $3 $5" == "--allow-debug-key --expect-version --asset-version" && "$6" == "$4-build" ]] || exit 3
! grep -rqF '.dirty' "$dir" || { echo "NG: .dirty の印がある" >&2; exit 1; }
EOF
  chmod +x "$d/tools/release/check-artifacts.sh"
  mkdir -p "$d/crates/server/src"; echo 'fn main() {}' >"$d/crates/server/src/lib.rs"
  git -C "$d" init -q -b main; git -C "$d" config user.email t@example.com; git -C "$d" config user.name t
  git -C "$d" add .; git -C "$d" commit -q -m base
  git -C "$d" remote add origin "$bare"
  echo 1 >>"$d/crates/server/src/lib.rs"; git -C "$d" add -A; git -C "$d" commit -q -m "change"
  # main に入っているが、直に並ばない commit（merge した枝の中）
  git -C "$d" checkout -q -b topic; git -C "$d" commit -q --allow-empty -m topic; local c_side; c_side=$(git -C "$d" rev-parse HEAD)
  git -C "$d" checkout -q main; git -C "$d" merge -q --no-ff -m "merge topic" topic
  git -C "$d" push -q origin main
  : >"$pushes"
  local c_a c_b number=0.2.1
  c_b=$(git -C "$d" rev-parse HEAD); c_a=$(git -C "$d" rev-parse HEAD^)
  local ns="$d/tools/release/number.sh"

  # 置き場（5 つの配布物。中身は検査の偽が見る印だけ）
  local good="$work/good" dirty="$work/dirty" name
  mkdir -p "$good" "$dirty"
  while IFS= read -r name; do printf '%s+%s\n' "$number" "$c_b" >"$good/$name"; done < <(expected_names "$number")
  cp "$good"/* "$dirty/"; printf '%s+%s.dirty\n' "$number" "$c_b" >"$dirty/ashiato-collector-$number.apk"

  # 印を作る手順。鍵は TAG_KEY（既定は登録してある鍵。- なら環境に置かない）
  run_tag() {
    local key="${TAG_KEY-$tag_key}"
    if [[ "$key" == - ]]; then env -u ASHIATO_TAG_KEY -u RUNNER_TEMP PATH="$fake:$PATH" GITHUB_REPOSITORY=o/throwaway "$ns" tag "$@"
    else env -u RUNNER_TEMP PATH="$fake:$PATH" GITHUB_REPOSITORY=o/throwaway ASHIATO_TAG_KEY="$key" "$ns" tag "$@"; fi
  }
  # 偽の gh の下で走らせる。要求は $calls、配布元の状態は $state
  run_gh() { PATH="$fake:$PATH" NUMBER_FAKE_CALLS="$calls" NUMBER_FAKE_STATE="$state" "$@"; }
  reset_gh() { rm -f "$state/release.json"; : >"$calls"; }
  expect_fail() { # <理由の語> -- コマンド…
    local word="$1"; shift 2
    if out=$("$@" 2>&1); then echo "$out"; return 1; fi
    grep -q "$word" <<<"$out" || { echo "$out"; return 1; }
  }
  no_writes() { # gh の書く要求が 1 つも無い
    ! grep -Eq '^release (create|upload|edit|delete)' "$calls" || { cat "$calls"; return 1; }
  }

  echo "== Scenario: 番号の印を作る手順は、印を作る要求だけを出す"
  out=$(run_tag build "$number" "$c_b" 2>&1) || { echo "$out"; return 1; }
  ! grep -qF "$(sed -n 2p "$deploy")" <<<"$out" || { echo "鍵の中身が出力に出た"; return 1; }
  [[ "$(git -C "$bare" rev-parse "refs/tags/build-$number")" == "$c_b" ]] || { echo "印が C を指さない"; return 1; }
  [[ "$(cat "$pushes")" == "refs/tags/build-$number" ]] || { echo "印の要求だけでない"; cat "$pushes"; return 1; }
  : >"$pushes"; : >"$ssh_log"
  # 印が既にあれば、鍵を使わずに終わる（走らせ直し）
  run_tag build "$number" "$c_b" >/dev/null 2>&1 || return 1
  [[ ! -s "$pushes" && ! -s "$ssh_log" ]] || { echo "2 回目が要求を出した"; return 1; }

  echo "== Scenario: デプロイ鍵が無い・空・読めない・登録されていないときは、印を作らずに止まる"
  local case_key word
  for case_key in - '' $' \n' not-a-key "$(sed 2d "$deploy")" "$(cat "$stranger")"; do
    # 止まる段も見る（後の段が別の理由で止めるだけだと、前の確かめが外れても気づかない）
    case "$case_key" in
      - | '' | $' \n') word='無いか空' ;;
      "$(cat "$stranger")") word='push できない' ;;
      *) word='鍵として読めない' ;;
    esac
    : >"$ssh_log"
    if out=$(TAG_KEY="$case_key" run_tag build 0.2.2 "$c_b" 2>&1); then echo "$out"; echo "使えない鍵を通した"; return 1; fi
    grep -q "デプロイ鍵.*$word" <<<"$out" || { echo "$out"; echo "別の理由で止まった（$word のはず）"; return 1; }
    [[ ! -s "$pushes" && -z "$(git -C "$bare" tag --list build-0.2.2)" ]] || { echo "使えない鍵で印ができた"; return 1; }
    # 鍵の中身も置き場も出さない
    ! grep -qE 'PRIVATE KEY|not-a-key' <<<"$out" || { echo "鍵の中身が出力に出た"; return 1; }
    [[ -z "$(ls -A "$work/tmp")" ]] || { echo "鍵のファイルが残った"; return 1; }
  done
  echo "== 行末が CRLF の鍵（Windows から貼った物）でも、印を作れる"
  TAG_KEY="$(sed 's/$/\r/' "$deploy")" run_tag build 0.2.8 "$c_b" >/dev/null 2>&1 || { echo "行末が CRLF の鍵を読めない"; return 1; }
  git -C "$bare" tag -d build-0.2.8 >/dev/null; : >"$pushes"

  echo "== Scenario: 印を作る手順は、番号の形・commit の形・main に直に並ぶ commit かを見る"
  local case_args
  for case_args in "build 0.2.2 $c_side" "build 0.2.2 main" "build 0.2.2 ${c_b:0:12}" "build 0.2 $c_b" "build 0.02.2 $c_b" "build 0.2.2:x $c_b" \
      "v $number $c_a beta" "v 0.2.2 $c_b beta" "v $number $c_b nightly"; do
    # shellcheck disable=SC2086
    if out=$(run_tag $case_args 2>&1); then echo "$out"; echo "形の違う引数を通した: $case_args"; return 1; fi
    grep -q '^NG: ' <<<"$out" && [[ ! -s "$pushes" ]] || { echo "$out"; return 1; }
  done

  echo "== Scenario: 記録のタグを作る手順は、番号の印の commit に、ラベルと日時を持つ注釈つきの印を 1 つだけ作る"
  out=$(run_tag v "$number" "$c_b" beta 2>&1) || { echo "$out"; return 1; }
  [[ "$(cat "$pushes")" == "refs/tags/v$number" && "$(git -C "$bare" cat-file -t "refs/tags/v$number")" == tag ]] || { cat "$pushes"; return 1; }
  [[ "$(git -C "$bare" rev-parse "refs/tags/v$number^{commit}")" == "$c_b" ]] || return 1
  git -C "$bare" tag -l --format='%(contents)' "v$number" | grep '^ashiato-label: beta ' >/dev/null || return 1
  : >"$pushes"
  run_tag v "$number" "$c_b" official >/dev/null 2>&1 || return 1
  [[ ! -s "$pushes" ]] || { echo "記録のタグを打ち直した"; return 1; }
  git -C "$d" tag -d "v$number" >/dev/null; git -C "$bare" tag -d "v$number" >/dev/null

  echo "== Scenario: 番号の印が別の commit を指していれば、何も置かずに止まる"
  reset_gh
  expect_fail '別の commit' -- run_gh "$ns" place "$number" "$c_a" "$good" || return 1
  no_writes || return 1
  [[ ! -f "$state/release.json" ]] || return 1
  # tag も別の commit を指す印を作り直さない
  expect_fail '別の commit' -- run_tag build "$number" "$c_a" || return 1
  [[ ! -s "$pushes" ]] || return 1

  echo "== Scenario: 配布物の検査に落ちた置き場では、配布元へ何も書かない"
  reset_gh
  if out=$(run_gh "$ns" place "$number" "$c_b" "$dirty" 2>&1); then echo "$out"; return 1; fi
  [[ ! -s "$calls" ]] || { echo "配布元への要求が出た"; cat "$calls"; return 1; }
  [[ ! -s "$pushes" ]] || return 1

  echo "== Scenario: 番号を付けると、下書き 1 つに配布物を置く要求だけを出す"
  reset_gh
  run_gh "$ns" place "$number" "$c_b" "$good" >/dev/null 2>&1 || return 1
  [[ "$(grep -c '^release create' "$calls")" == 1 ]] || { cat "$calls"; return 1; }
  grep -q "^release create build-$number --draft --title $number --target $c_b --notes ashiato-build: $number $c_b\$" "$calls" || { cat "$calls"; return 1; }
  [[ "$(grep -c '^release upload' "$calls")" == 1 ]] || { cat "$calls"; return 1; }
  [[ "$(jq '.assets | length' "$state/release.json")" == 5 ]] || return 1
  jq -e --arg w "ashiato-build: $number $c_b" '(.body | split("\n")[0]) == $w' "$state/release.json" >/dev/null || return 1
  # 置き場の絶対パス（TMPDIR 由来で v<数字> などを含みうる）は見ず、要求の頭の 3 語（release <動詞> <印>）だけを見る
  ! cut -d' ' -f1-3 "$calls" | grep -E 'clobber|release edit|release delete|v[0-9]|tag|push' >/dev/null || { cat "$calls"; return 1; }
  ! grep -Eq -- '--clobber' "$calls" || { cat "$calls"; return 1; }
  [[ ! -s "$pushes" ]] || return 1

  echo "== Scenario: 同じ番号の下書きに配布物が揃っていれば、置き直さない"
  : >"$calls"
  run_gh "$ns" place "$number" "$c_b" "$good" >/dev/null 2>&1 || return 1
  no_writes || return 1

  echo "== 下書きに配布物が名前で揃っているかを、読むだけで答える"
  : >"$calls"
  [[ "$(run_gh "$ns" complete "$number" "$c_b")" == complete=yes ]] || { echo "揃っているのに yes でない"; return 1; }
  no_writes || return 1
  # 件数が 5 でも名前が違えば揃っていない
  jq '.assets[0].name = "other.bin"' "$state/release.json" >"$state/r.new"
  cp "$state/release.json" "$state/r.keep"; mv "$state/r.new" "$state/release.json"
  [[ "$(run_gh "$ns" complete "$number" "$c_b")" == complete=no ]] || { echo "名前違いを揃っていると読んだ"; return 1; }
  [[ "$(run_gh "$ns" complete "$number" "$c_a")" == complete=no ]] || { echo "別の commit を揃っていると読んだ"; return 1; }
  mv "$state/r.keep" "$state/release.json"
  no_writes || return 1

  echo "== Scenario: 下書きに欠けた配布物があれば、それだけを足す"
  : >"$calls"
  jq --arg n "ashiato-collector-windows-$number-build-x86_64.zip" '.assets |= map(select(.name != $n))' "$state/release.json" >"$state/r.new"
  mv "$state/r.new" "$state/release.json"
  run_gh "$ns" place "$number" "$c_b" "$good" >/dev/null 2>&1 || return 1
  [[ "$(grep -c '^release upload' "$calls")" == 1 ]] || { cat "$calls"; return 1; }
  grep -q "^release upload build-$number $good/ashiato-collector-windows-$number-build-x86_64.zip\$" "$calls" || { cat "$calls"; return 1; }
  ! grep -Eq '^release (create|edit|delete)|clobber' "$calls" || return 1

  echo "== Scenario: 下書きの説明文の commit が違えば、何も置かずに止まる"
  : >"$calls"
  jq --arg b "ashiato-build: $number $c_a" '.body = $b' "$state/release.json" >"$state/r.new"; mv "$state/r.new" "$state/release.json"
  jq 'del(.assets[0])' "$state/release.json" >"$state/r.new"; mv "$state/r.new" "$state/release.json"
  expect_fail '説明文' -- run_gh "$ns" place "$number" "$c_b" "$good" || return 1
  no_writes || return 1

  echo "== 下書きでない（公開済みの）release には、配布物が欠けていても何も置かない"
  # 人が下書きを公開した後に番号付けが走り直したとき（code-verify R5）。揃い方も揃っていないと答える
  reset_gh
  jq -n --arg b "ashiato-build: $number $c_b" '{isDraft: false, body: $b, assets: []}' >"$state/release.json"
  expect_fail '下書きでない' -- run_gh "$ns" place "$number" "$c_b" "$good" || return 1
  no_writes || return 1
  jq -n --arg b "ashiato-build: $number $c_b" '{isDraft: false, body: $b, assets: []}' >"$state/release.json"
  while IFS= read -r name; do
    jq --arg n "$name" '.assets += [{name: $n}]' "$state/release.json" >"$state/r.new"; mv "$state/r.new" "$state/release.json"
  done < <(expected_names "$number")
  [[ "$(run_gh "$ns" complete "$number" "$c_b")" == complete=no ]] || { echo "公開済みの release を揃っていると読んだ"; return 1; }
  jq '.isDraft = true' "$state/release.json" >"$state/r.new"; mv "$state/r.new" "$state/release.json"
  [[ "$(run_gh "$ns" complete "$number" "$c_b")" == complete=yes ]] || { echo "下書きに戻すと揃っていると読まない"; return 1; }
  no_writes || return 1

  echo "== 手元に同じ名前の印が別の commit を指して残っていても、配布元には渡した commit で作る"
  git -C "$d" tag build-0.2.9 "$c_a"
  run_tag build 0.2.9 "$c_b" >/dev/null 2>&1 || return 1
  [[ "$(git -C "$bare" rev-parse refs/tags/build-0.2.9)" == "$c_b" ]] || { echo "手元の印の commit で作った"; return 1; }
  git -C "$d" tag -d build-0.2.9 >/dev/null; git -C "$bare" tag -d build-0.2.9 >/dev/null

  echo "== 配布元が push を受けたのに印が無ければ、できた事にしない"
  mkdir -p "$bare/hooks"; printf '#!/bin/sh\ngit update-ref -d refs/tags/build-0.2.9\n' >"$bare/hooks/post-receive"; chmod +x "$bare/hooks/post-receive"
  if out=$(run_tag build 0.2.9 "$c_b" 2>&1); then echo "$out"; echo "無い印を、できた事にした"; return 1; fi
  grep -q '配布元で番号の commit を指していない' <<<"$out" || { echo "$out"; return 1; }
  rm "$bare/hooks/post-receive"

  echo "== Scenario: 番号を付けても main の commit は増えない"
  # 製品に触れる merge を足した木で、判定（version.sh number）→ 印 → 置くを走らせ、main は前と同じ
  git -C "$d" checkout -q -b feat/p
  echo 2 >>"$d/crates/server/src/lib.rs"; git -C "$d" add -A; git -C "$d" commit -q -m "product"
  git -C "$d" checkout -q main
  git -C "$d" merge -q --no-ff -m "Merge pull request #7 from o/feat/p" feat/p
  git -C "$d" push -q origin main
  local before after next
  before=$(git -C "$d" rev-parse main); : >"$pushes"; reset_gh
  next=$(cd "$d" && tools/release/version.sh number HEAD | sed -n 's/^number=//p')
  [[ -n "$next" ]] || return 1
  run_tag build "$next" "$before" >/dev/null 2>&1 || return 1
  after=$(git -C "$d" rev-parse main)
  [[ "$before" == "$after" && "$(git -C "$bare" rev-parse main)" == "$before" ]] || { echo "main の commit が変わった"; return 1; }
  [[ "$(cat "$pushes")" == "refs/tags/build-$next" ]] || { echo "記録が印だけでない"; cat "$pushes"; return 1; }


  # ---- 90 日で消す（D8・D19・D20）。今の日時は ASHIATO_NOW で固定する ----
  local now_s=2026-12-04T00:00:00Z
  ago() { date -u -d "$now_s - $1" +%Y-%m-%dT%H:%M:%SZ; }
  set_draft() { # <作った日時（空なら行を書かない）> <消した印 0|1> <配布物の数>
    local built="$1" pruned="$2" count="$3" body names_json
    body="ashiato-build: $number $c_b"
    [[ -z "$built" ]] || body+=$'\n'"ashiato-built-at: $built"
    [[ "$pruned" != 1 ]] || body+=$'\n'"ashiato-pruned: 2026-12-01T00:00:00Z"
    names_json=$(expected_names "$number" | awk -v n="$count" 'NR<=n' | jq -R '{name: .}' | jq -s '.')
    jq -n --arg body "$body" --arg tag "build-$number" --argjson assets "$names_json" '{tagName: $tag, isDraft: true, body: $body, assets: $assets}' >"$state/release.json"
    : >"$calls"; : >"$pushes"
  }
  run_prune() { run_gh env -u ASHIATO_LABELS_OPEN ASHIATO_NOW="$now_s" "$@" "$ns" prune; }
  no_prune_writes() { no_writes && [[ ! -s "$pushes" ]]; }
  record_tag() { git -C "$d" tag "v$number" "$c_b" && git -C "$d" push -q origin "refs/tags/v$number"; : >"$pushes"; }
  drop_record_tag() { git -C "$d" tag -d "v$number" >/dev/null; git -C "$bare" tag -d "v$number" >/dev/null; }

  echo "== Scenario: 下書きを作るときに、作った日時の行を書く"
  reset_gh
  run_gh "$ns" place "$number" "$c_b" "$good" >/dev/null 2>&1 || return 1
  grep -q "^release create build-$number --draft --title $number --target $c_b --notes ashiato-build: $number $c_b\$" "$calls" || { cat "$calls"; return 1; }
  grep -Eq '^ashiato-built-at: [0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$' "$calls" || { cat "$calls"; return 1; }
  jq -e --arg w "ashiato-build: $number $c_b" '(.body | split("\n")) as $l | $l[0] == $w and ($l | map(startswith("ashiato-built-at: ")) | any)' "$state/release.json" >/dev/null || { jq . "$state/release.json"; return 1; }

  echo "== Scenario: ラベルを一度も付けていない番号の下書きは、91 日を過ぎると配布物だけを消す"
  set_draft "$(ago '92 days')" 0 5
  run_prune >/dev/null 2>&1 || return 1
  [[ "$(grep -c '^release edit' "$calls")" == 1 && "$(grep -c '^release delete-asset' "$calls")" == 5 ]] || { cat "$calls"; return 1; }
  [[ "$(grep -n '^release edit' "$calls" | awk -v n=1 'NR<=n' | cut -d: -f1)" -lt "$(grep -n '^release delete-asset' "$calls" | awk -v n=1 'NR<=n' | cut -d: -f1)" ]] || { cat "$calls"; return 1; }
  grep -q "^release edit build-$number --notes ashiato-build: $number $c_b\$" "$calls" || { cat "$calls"; return 1; }
  grep -q '^ashiato-built-at: ' "$calls" && grep -q '^ashiato-pruned: ' "$calls" || { cat "$calls"; return 1; }
  jq -e '(.assets | length) == 0 and (.body | contains("ashiato-pruned:")) and .isDraft' "$state/release.json" >/dev/null || return 1
  ! grep -Eq '^release (delete|create|upload) |v[0-9]|clobber' "$calls" || { cat "$calls"; return 1; }
  [[ ! -s "$pushes" ]] || return 1

  echo "== Scenario: 記録のタグのある番号の下書きは、91 日を過ぎても消さない"
  set_draft "$(ago '92 days')" 0 5
  record_tag
  run_prune >/dev/null 2>&1 || { drop_record_tag; return 1; }
  drop_record_tag
  no_prune_writes || return 1

  echo "== Scenario: 90 日を過ぎていない番号の下書きは消さない"
  set_draft "$(ago '89 days')" 0 5
  run_prune >/dev/null 2>&1 || return 1
  no_prune_writes || return 1

  echo "== Scenario: 90 日を過ぎて 91 日を過ぎていない番号の下書きは、余白の間は消さない"
  set_draft "$(ago '90 days - 12 hours')" 0 5
  run_prune >/dev/null 2>&1 || return 1
  no_prune_writes || return 1

  echo "== Scenario: 作った日時の行の無い下書きは消さない"
  set_draft "" 0 5
  run_prune >/dev/null 2>&1 || return 1
  no_prune_writes || return 1

  echo "== Scenario: 記録のタグを読めなければ、下書きを消さない"
  set_draft "$(ago '92 days')" 0 5
  run_gh env ASHIATO_NOW="$now_s" ASHIATO_NUMBER_REMOTE="$work/missing-origin.git" "$ns" prune >/dev/null 2>&1 || return 1
  no_prune_writes || return 1

  echo "== Scenario: 変数が開いていなくても、ラベルの無い 91 日を過ぎた下書きを消す"
  set_draft "$(ago '92 days')" 0 5
  [[ -z "${ASHIATO_LABELS_OPEN:-}" ]] || return 1
  run_prune >/dev/null 2>&1 || return 1
  grep -q '^release edit' "$calls" && [[ "$(grep -c '^release delete-asset' "$calls")" == 5 ]] || { cat "$calls"; return 1; }

  echo "== Scenario: 消し始めた後に落ちた下書きは、走らせ直すと残りの配布物を消す"
  set_draft "$(ago '92 days')" 1 2
  run_prune >/dev/null 2>&1 || return 1
  [[ "$(grep -c '^release delete-asset' "$calls")" == 2 ]] || { cat "$calls"; return 1; }
  ! grep -Eq '^release (edit|create|upload|delete) ' "$calls" || { cat "$calls"; return 1; }
  [[ "$(jq '.assets | length' "$state/release.json")" == 0 ]] || return 1

  echo "== Scenario: 消す手順が落ちると、注釈と要約に何が落ちたかを書く"
  set_draft "$(ago '92 days')" 0 5
  local summary="$work/tmp/summary.md" prune_rc=0
  : >"$summary"
  out=$(run_gh env ASHIATO_NOW="$now_s" NUMBER_FAKE_FAIL_DELETE=1 GITHUB_STEP_SUMMARY="$summary" "$ns" prune 2>/dev/null) || prune_rc=$?
  [[ "$prune_rc" != 0 ]] || { echo "落ちた消す手順の終了コードが 0"; return 1; }
  grep -q '^::error::' <<<"$out" || { echo "$out"; return 1; }
  grep -qF "$number" "$summary" && grep -qF 'delete-asset' "$summary" || { cat "$summary"; return 1; }
  rm -f "$summary"

  echo "== 配布元の返事が run への命令の形でも、命令として読まれない形にして出す"
  if out=$(NUMBER_FAKE_FAIL_VIEW=1 run_gh "$ns" place "$number" "$c_b" "$good" 2>&1); then echo "$out"; return 1; fi
  grep -q '下書きを読めない: HTTP 502' <<<"$out" && [[ "$(grep -o 'error' <<<"$out" | grep -c '')" == 3 ]] || { echo "$out"; return 1; }
  if grep -qE $'^[[:space:]]*::|##\\[|\r' <<<"$out"; then echo "$out"; echo "返事の文が run への命令として読まれる"; return 1; fi

  echo "== 読めない下書き・作った日時を解せない下書きは消さず、注釈と要約に出す（code.md R15）"
  set_draft "$(ago '92 days')" 0 5
  : >"$summary"; prune_rc=0
  out=$(run_gh env ASHIATO_NOW="$now_s" NUMBER_FAKE_FAIL_VIEW=1 GITHUB_STEP_SUMMARY="$summary" "$ns" prune 2>/dev/null) || prune_rc=$?
  [[ "$prune_rc" != 0 ]] || { echo "下書きを読めないのに消す手順の終了コードが 0"; return 1; }
  grep -q '^::error::.*release view' <<<"$out" || { echo "$out"; return 1; }
  grep -qF "$number" "$summary" && grep -qF 'HTTP 502' "$summary" || { cat "$summary"; return 1; }
  no_prune_writes || return 1
  set_draft $'not-a-date ##[error]fake\r::error::fake' 0 5
  : >"$summary"; prune_rc=0
  out=$(run_gh env ASHIATO_NOW="$now_s" GITHUB_STEP_SUMMARY="$summary" "$ns" prune 2>/dev/null) || prune_rc=$?
  [[ "$prune_rc" != 0 ]] || { echo "日時を解せないのに消す手順の終了コードが 0"; return 1; }
  grep -q '^::error::.*not-a-date' <<<"$out" || { echo "$out"; return 1; }
  # 注釈は台本が書いた 1 行だけ。説明文の中の、run への命令の形は崩す
  if [[ "$(grep -c '' <<<"$out")" != 1 ]] || grep -qE $'##\\[|\r|.::error' <<<"$out"; then echo "$out"; echo "説明文が run への命令として読まれる"; return 1; fi
  grep -qF 'not-a-date' "$summary" || { cat "$summary"; return 1; }
  no_prune_writes || return 1
  rm -f "$summary"

  echo "== Scenario: 消した番号は、番号付けを走らせ直しても組み直さない"
  set_draft "$(ago '92 days')" 1 0
  [[ "$(run_gh "$ns" complete "$number" "$c_b")" == complete=pruned ]] || { echo "消した番号が pruned でない"; return 1; }
  : >"$calls"
  if out=$(run_gh "$ns" place "$number" "$c_b" "$good" 2>&1); then echo "$out"; return 1; fi
  no_prune_writes || return 1

  echo "== Scenario: 番号付けの台本は、止まっても一時ファイルを残さない"
  [[ -z "$(ls -A "$work/tmp")" ]] || { echo "一時ファイルが残った:"; ls -A "$work/tmp"; return 1; }
  if [[ -n "$outer_tmp" ]]; then export TMPDIR="$outer_tmp"; else unset TMPDIR; fi

  echo "OK: 番号の印と下書きへの置き場を確認した"
}

run_command() { case "${1:-}" in
  tag)
    case "${2:-}:$#" in build:4) tag build "$3" "$4" ;; v:5) tag v "$3" "$4" "$5" ;; *) usage ;; esac ;;
  place) [[ $# == 4 ]] || usage; place "$2" "$3" "$4" ;;
  complete) [[ $# == 3 ]] || usage; complete "$2" "$3" ;;
  prune) [[ $# == 1 ]] || usage; prune ;;
  *) usage ;;
esac; }
if [[ "${1:-}" == --self-test ]]; then self_test; else with_safe_stderr run_command "$@"; fi
