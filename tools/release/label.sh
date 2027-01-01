#!/usr/bin/env bash
# ラベル（正式版 official・ベータ版 beta）を番号へ動かす操作のうち、読むだけの判定 plan（ST62 D4・D10・D11・D12・D16・D19）。
# plan は配布元へ何も書かない（タグ・リリース・変数・push の要求を出さない）。承認の前に走り、結果は run の要約に出る。
# 組み直さない（build.sh・cargo・gradlew を呼ばない）。配布物は番号の下書き build-<番号> から取り寄せる。
# apply は承認の後の段（ST62 D1・D6・D7・D13・D17・D18）: 守りの確かめ → plan → 取り寄せ・署名 → 公開リリースの下書きに置く。
# 記録のタグ v<番号> はここでは作らない。apply の後に、デプロイ鍵だけを持つ別の job が作る（number.sh tag v）。
# publish はその後の段: apply が照らした物が置いてあり、記録のタグが番号の commit を指すことを見て、公開し、ラベルの行を書く。署名の鍵もデプロイ鍵も持たない。
# 走らせ直すと、揃っていない所から続ける（置いた配布物は上書きしない）。要求の宛先は --repo（既定は GITHUB_REPOSITORY）だけ。
# 使い方: label.sh [--repo <owner/repo>] plan <move|retract> <official|beta> <番号> | apply <official|beta> <番号> | publish <official|beta> <番号> | retract <番号> | verify-labels | --self-test
set -euo pipefail
# 署名の鍵と合言葉は、それを使う手順（sign-apk.sh と PC の署名）にだけ渡す。守りの確かめ・判定・gh・git などの子の処理へは渡さない。
# 渡し忘れを防ぐ物で、守りの本体は、届く台本に守っていない場所のコードを走らせない事（check-guards.sh の isolated_python）
export -n ASHIATO_LABEL_KEY ASHIATO_SIGNING_KEYSTORE_B64 ASHIATO_SIGNING_STORE_PASSWORD ASHIATO_SIGNING_KEY_ALIAS ASHIATO_SIGNING_KEY_PASSWORD

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
REMOTE="${ASHIATO_LABEL_REMOTE:-origin}"
# 自己試験で署名した APK の指紋を読む（android_tool・apk_cert_sha256）。RETURN の trap を持つ関数の中で source しない
. "$ROOT/tools/release/android-tools.sh"
# 正式な証明書の照合番号（docs/release.md §5）
OFFICIAL_CERT_FILE="$ROOT/tools/release/official-cert.sha256"
# 番号の組み立ての出どころの証明（.github/workflows/attest.yml が付ける）の種類の名前。リポジトリの名前が変わっても変えない印
ORIGIN_PREDICATE="https://github.com/rai-256/ashiato/number-build/v1"
# 90 日を過ぎた番号はラベルを付けない（D19）
EXPIRE_SECONDS=$((90 * 86400))

# 外から来た文（検査の出力・gh と git の返事・説明文・配布物の名前）を、GitHub の run への命令として読ませない。
# runner は、行頭の空白を落としてから :: を、行の途中でも ##[ を目印として読み、CR も行の区切りにする
# （actions/runner の src/Runner.Common/ActionCommand.cs）。字下げでは防げないので目印を崩す。
# with_safe_stderr は、命令 $@ の標準エラー（子の処理の分も）を通す。標準出力と終了コードはそのまま。
# 鍵を持つ台本に読み込む物を増やさないため、label.sh・number.sh・check-guards.sh に同じ 2 行を置く
log_text() { LC_ALL=C sed -u -e 's/\r/ /g' -e ':again' -e 's/::/: :/g' -e 'tagain' -e 's/##\[/## [/g'; }
with_safe_stderr() { { "$@" 2>&1 1>&3 | log_text >&2; } 3>&1; }
die() { echo "NG: $*" >&2; exit 1; }
usage() {
  echo "使い方: $0 [--repo <owner/repo>] plan <move|retract> <official|beta> <番号> | apply <official|beta> <番号> | publish <official|beta> <番号> | retract <番号> | verify-labels | --self-test" >&2
  exit 2
}

check_number() {
  [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "番号の形が違う: $1"
}

# 番号の commit が、main に直に並ぶ commit（first-parent）か。PR の枝の途中の commit は main の祖先でも通さない。
# 番号付け（version.sh number）が番号を付けるのも first-parent の commit だけ
check_main_commit() {
  local number="$1" commit="$2" line
  line=$(git -C "$ROOT" rev-list --first-parent "refs/remotes/$REMOTE/main") || die "配布元の main の並びを手元で読めない"
  grep -qxF -- "$commit" <<<"$line" || die "印 build-$number の commit $commit は main に直に並ぶ commit でない（first-parent の上に無い）"
}

# 番号の順と main の commit の順が合うか。決まりは 1 つ: この番号より小さい番号の印のうち main にある物は、全部、この番号の commit より前にある。
# 出どころの証明は、番号の入った名前・中身・commit を結ぶ。番号付けは既にある印の番号をそのまま使うので、番号と commit の対応はここで印を見て確かめる
check_number_order() {
  local number="$1" commit="$2" list line sha ref other
  line=$(git -C "$ROOT" rev-list --first-parent "refs/remotes/$REMOTE/main") || die "配布元の main の並びを手元で読めない"
  # この番号の commit と、それより新しい commit
  line=$(awk -v c="$commit" '{print} $0 == c {exit}' <<<"$line")
  list=$(git -C "$ROOT" ls-remote "$REMOTE" 'refs/tags/build-*') || die "配布元の番号の印の一覧を読めない"
  while read -r sha ref; do
    other="${ref#refs/tags/build-}"; other="${other%^\{\}}"
    [[ "$other" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && "$(compare_numbers "$other" "$number")" == -1 ]] || continue
    ! grep -qxF -- "$sha" <<<"$line" || die "番号の順と main の commit の順が合わない: 小さい番号 $other の commit $sha が、$number の commit $commit より前にない"
  done <<<"$list"
}

# 取り寄せた配布物 $3/<名前>… が、main の番号付けがこの番号の commit から組んだ物かを、GitHub の出どころの証明で照らす。
# 見るのは 5 つ: 証明を付けた workflow（attest.yml）・枝 main・GitHub の用意した runner・番号の commit・配布物の名前と SHA-256。
# 1 つでも違うか、証明が無いか、証明を読めなければ止まる
verify_origin() {
  local number="$1" commit="$2" dir="$3" name out sha
  shift 3
  [[ -n "${GH_REPO:-}" ]] || die "リポジトリの名前（--repo か GITHUB_REPOSITORY）が無く、配布物の出どころを照らせない"
  (( $# > 0 )) || die "出どころを照らす配布物が無い"
  check_main_commit "$number" "$commit"
  for name in "$@"; do
    [[ -f "$dir/$name" ]] || die "出どころを照らす配布物が無い: $name"
    out=$(gh attestation verify "$dir/$name" --repo "$GH_REPO" \
      --cert-identity "https://github.com/$GH_REPO/.github/workflows/attest.yml@refs/heads/main" --source-ref refs/heads/main \
      --deny-self-hosted-runners --predicate-type "$ORIGIN_PREDICATE" --limit 1000 --format json) \
      || die "配布物 $name が main の番号付けの組み立てだという証明が無い（中身・workflow・枝のどれかが違うか、証明を読めない）。署名も公開もしない"
    sha=$(sha256sum "$dir/$name" | cut -d' ' -f1)
    jq -e --arg run "number $commit" --arg name "$name" --arg sha "$sha" \
      'any(.[].verificationResult.statement; .predicate.number_run_title == $run and any(.subject[]; .name == $name and .digest.sha256 == $sha))' <<<"$out" >/dev/null \
      || die "配布物 $name の証明が、番号 $number の commit $commit の組み立ての物でない。署名も公開もしない"
  done
}

# 今の UTC の日時。自己試験だけが ASHIATO_NOW で差し替える
now_utc() { echo "${ASHIATO_NOW:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}"; }

# 公開リリースに置く 4 つの名前。版は <番号>-build（number.sh の expected_names と同じ。D6）
public_names() {
  local asset="$1-build"
  printf '%s\n' \
    "ashiato-server-${asset}-linux-x86_64.tar.gz" \
    "ashiato-server-${asset}-windows-x86_64.zip" \
    "ashiato-collector-windows-${asset}-x86_64.zip" \
    "ashiato-collector-${asset}.apk"
}

label_signature_name() { echo "ashiato-label-$1-build.sig"; }

check_label_key_commit() {
  local tree="$1" key_dir pub_file generated_pub format
  [[ ! -L "$tree/tools" && ! -L "$tree/tools/release" && ! -L "$tree/tools/release/label-keys" && ! -L "$tree/tools/release/label-format" ]] \
    || die "番号の commit の公開鍵か署名ファイルの形の版が、記号のリンクになっている"
  key_dir="$tree/tools/release/label-keys"
  mapfile -t pub_files < <(find "$key_dir" -maxdepth 1 -type f -name '*.pub' -print 2>/dev/null | sort)
  (( ${#pub_files[@]} > 0 )) || die "番号の commit に公開鍵が無い組み立てなので、ラベルを付けられない"
  [[ -n "${ASHIATO_LABEL_KEY:-}" ]] || return 0
  format=$(tr -d '[:space:]' <"$tree/tools/release/label-format" 2>/dev/null || true)
  [[ "$format" == 1 ]] || die "番号の commit の署名ファイルの形の版が違う（$format）"
  # 番号の commit の木の外に置く（木にある同じ名前のリンクをたどって書かない）
  pub_file="$work/label-public"
  printf '%s\n' "$ASHIATO_LABEL_KEY" | openssl pkey -pubout >"$pub_file" 2>/dev/null \
    || die "ASHIATO_LABEL_KEY の公開鍵を作れない"
  for generated_pub in "${pub_files[@]}"; do
    if cmp -s "$pub_file" "$generated_pub"; then rm -f "$pub_file"; return 0; fi
  done
  die "番号の commit が今の署名の鍵を知らない組み立てなので、何も書かない"
}

# 番号の下書きの 5 つ（公開リリースの 4 つ + 署名していない APK）
expected_names() {
  public_names "$1"
  echo "ashiato-collector-$1-build-unsigned.apk"
}

# 配布元の参照が指す commit（無ければ空）。注釈つきの印は ^{} の行（commit）を優先する
remote_ref_commit() {
  local ref="$1" lines sha name commit=""
  lines=$(git -C "$ROOT" ls-remote "$REMOTE" "$ref" "$ref^{}") || die "配布元の印を読めない"
  while read -r sha name; do
    [[ -n "$sha" ]] || continue
    if [[ "$name" == "$ref^{}" || -z "$commit" ]]; then commit=$sha; fi
  done <<<"$lines"
  echo "$commit"
}

# git の配布元（REMOTE）が、gh の宛先（GH_REPO。--repo か GITHUB_REPOSITORY）と同じリポジトリかを確かめる（R3・R9）。
# 違えば、印と記録のタグを別のリポジトリで読み書きしないよう、何も書かずに止まる。GH_REPO が無ければ見ない（gh も手元の配布元へ向く）。
# URL は設定の生の値で比べる（insteadOf で書き換えた先ではなく、どのリポジトリを指すつもりか）
check_remote_matches_repo() {
  [[ -n "${GH_REPO:-}" ]] || return 0
  local url want got
  url=$(git -C "$ROOT" config --get "remote.$REMOTE.url" 2>/dev/null || true)
  [[ -n "$url" ]] || url="$REMOTE"
  want=$(tr 'A-Z' 'a-z' <<<"${GH_REPO%.git}")
  got=$(sed -nE 's#^(https://([^@/]+@)?github\.com/|ssh://git@github\.com/|git@github\.com:)([^/]+/[^/]+)$#\3#p' <<<"$url")
  got=$(tr 'A-Z' 'a-z' <<<"${got%.git}")
  [[ -n "$got" && "$got" == "$want" ]] \
    || die "git の配布元 $REMOTE（$url）が --repo のリポジトリ $GH_REPO と違う。印と記録のタグを別の場所で読み書きしないよう、何もしない（ASHIATO_LABEL_REMOTE で $GH_REPO を指す remote を渡す）"
}

# 番号を 3 つの数字で比べる。左が新しければ 1・同じなら 0・古ければ -1
compare_numbers() {
  local -a a b
  local i
  IFS=. read -ra a <<<"$1"; IFS=. read -ra b <<<"$2"
  for i in 0 1 2; do
    if (( 10#${a[i]} > 10#${b[i]} )); then echo 1; return; fi
    if (( 10#${a[i]} < 10#${b[i]} )); then echo -1; return; fi
  done
  echo 0
}

# ラベルを持つ公開リリースの番号（説明文の行 ashiato-labels: にある。無ければ空。複数なら全部）。読むだけ
numbers_of_label() {
  local label="$1" list tag view body line
  list=$(gh release list --limit 1000 --json tagName,isDraft) || die "リリースの一覧を読めない"
  while IFS= read -r tag; do
    [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || continue
    view=$(gh release view "$tag" --json body) || die "公開リリース $tag を読めない"
    body=$(jq -r '.body // ""' <<<"$view")
    line=$(grep -E '^ashiato-labels:' <<<"$body" | awk -v n=1 'NR<=n' || true)
    [[ -n "$line" ]] || continue
    if grep -qwF -- "$label" <<<"${line#ashiato-labels:}"; then echo "${tag#v}"; fi
  done < <(jq -r '.[] | select(.isDraft | not) | .tagName' <<<"$list")
}

# 公開リリース v<番号> の説明文の行 ashiato-labels: に、ラベルを持つ番号（無ければ空）。読むだけ
number_of_label() { numbers_of_label "$1" | sed -n 1p; }

# 依存の脆弱性の検査（check-vulns.sh --number）の出力から、この番号の検査で効いた例外の行を取り出す（R10）。
# 行は「ID<TAB>依存 版<TAB>期限」。無ければ空
used_exceptions() {
  awk -F'\t' '/^== 効いた例外$/ { on = 1; next } /^== / { on = 0 } on && NF >= 3 { print $1 " 期限 " $3 "（" $2 "）" }' <<<"$1"
}

# 判定の要約を $GITHUB_STEP_SUMMARY（無ければ標準出力）へ出す
emit_summary() {
  local target="${GITHUB_STEP_SUMMARY:-}"
  if [[ -n "$target" ]]; then echo "$1" >>"$target"; else echo "$1"; fi
}

# 取り下げの判定（ST62 D21）。番号の形・変数・公開リリース v<番号> があること・ラベルの行が空なことだけを見る。
# 配布物・凍結と契約・依存の脆弱性の検査は通さない（取り下げは配っている物を減らすだけ。勧告の出た番号ほど取り下げが要る）
plan_retract() {
  local number="$1" release_tag="v$1" rel line words state
  rel=$(view_release "$release_tag")
  [[ -n "$rel" ]] || die "公開リリース $release_tag が無い"
  line=$(jq -r '.body // ""' <<<"$rel" | grep -E '^ashiato-labels:' | awk -v n=1 'NR<=n' || true)
  words="${line#ashiato-labels:}"
  [[ -z "${words//[[:space:]]/}" ]] || die "$release_tag はラベルを持つ（$line）。先にラベルを別の番号へ動かす"
  if [[ "$(jq -r '.isDraft' <<<"$rel")" == true ]]; then state="既に下書き（承認の後も何も書かない）"; else state="公開中（承認の後に下書きへ戻す）"; fi
  emit_summary "$(
    echo "### ラベルの判定"
    echo "- 操作: retract"
    echo "- 取り下げる番号: $number"
    echo "- 公開リリース $release_tag: $state・ラベルの行は空"
    echo "- 記録のタグ $release_tag と下書き build-$number: 残す"
    echo "- 配布物の検査・凍結と契約の検査・依存の脆弱性の検査: 取り下げでは見ない"
  )"
}

plan() {
  local op="$1" label="$2" number="$3"
  local shallow tag_commit view body line built_at built now now_text dir tree name have record_tag
  local current beta_current exceptions vulns_out
  local -a missing=() assets=() names=()
  case "$op" in move | retract) ;; *) die "操作は move か retract: $op" ;; esac
  case "$label" in official | beta) ;; *) die "ラベルは official か beta: $label" ;; esac
  check_number "$number"

  # D12: 変数が開いていなければ何もしない
  [[ "${ASHIATO_LABELS_OPEN:-}" == 1 ]] || die "変数 ASHIATO_LABELS_OPEN が開いていない（1 でない）。何も書かない"
  if [[ "$op" == retract ]]; then plan_retract "$number"; return 0; fi
  check_remote_matches_repo

  # 浅い木は祖先を決められない
  shallow=$(git -C "$ROOT" rev-parse --is-shallow-repository) || die "履歴が浅いかを確かめられない"
  [[ "$shallow" != true ]] || die "履歴が浅いので、番号が main の祖先かを決められない"

  # D16: タグ build-<番号> が main の祖先
  tag_commit=$(remote_ref_commit "refs/tags/build-$number")
  [[ -n "$tag_commit" ]] || die "番号 $number の印 build-$number が配布元に無い（番号が無い）"
  git -C "$ROOT" cat-file -e "$tag_commit^{commit}" 2>/dev/null || die "印 build-$number の commit $tag_commit が手元に無い"
  git -C "$ROOT" rev-parse --verify -q "refs/remotes/$REMOTE/main" >/dev/null || die "配布元の main を手元で読めない"
  git -C "$ROOT" merge-base --is-ancestor "$tag_commit" "refs/remotes/$REMOTE/main" \
    || die "印 build-$number の commit $tag_commit は main の祖先でない"
  check_main_commit "$number" "$tag_commit"
  check_number_order "$number" "$tag_commit"

  # 下書きの説明文の commit とタグの commit が同じ
  view=$(gh release view "build-$number" --json body,isDraft,assets 2>/dev/null) || die "下書き build-$number を読めない"
  [[ "$(jq -r '.isDraft' <<<"$view")" == true ]] || die "build-$number は下書きでない"
  body=$(jq -r '.body // ""' <<<"$view")
  line=$(grep -E '^ashiato-build: ' <<<"$body" | awk -v n=1 'NR<=n' || true)
  [[ "$line" == "ashiato-build: $number $tag_commit" ]] \
    || die "下書きの説明文の commit が印の commit と違う: ${line:-<行が無い>}（印 $tag_commit）"

  # D19: 消した番号・ラベルの無い 90 日を過ぎた番号は、配布物を取り寄せる前に断る
  ! grep -q '^ashiato-pruned:' <<<"$body" || die "番号 $number は配布物を消した番号（ashiato-pruned:）。ラベルを付けない"
  record_tag=$(remote_ref_commit "refs/tags/v$number")
  if [[ -z "$record_tag" ]]; then
    built_at=$(grep -E '^ashiato-built-at: ' <<<"$body" | awk -v n=1 'NR<=n' | sed 's/^ashiato-built-at: //' || true)
    # 行の無い下書き（この change より前に作った下書き）は、90 日を数えられないので断る（R7）。
    # リリースの created_at は commit の日時を表す（P19）ので代わりに使わない。新しい番号で出し直す
    [[ -n "$built_at" ]] || die "下書き build-$number に作った日時の行（ashiato-built-at:）が無く、90 日を過ぎたかを決められない。ラベルを付けない"
    now_text=$(now_utc)
    now=$(date -u -d "$now_text" +%s) || die "今の日時を読めない: $now_text"
    built=$(date -u -d "$built_at" +%s) || die "作った日時を読めない: $built_at"
    (( now - built <= EXPIRE_SECONDS )) || die "番号 $number は作ってから 90 日を過ぎた番号（$built_at）。ラベルを付けない"
  fi

  # 5 つの配布物
  mapfile -t assets < <(jq -r '.assets[].name' <<<"$view")
  while IFS= read -r name; do
    have=0
    for line in "${assets[@]+"${assets[@]}"}"; do [[ "$line" == "$name" ]] && have=1; done
    (( have )) || missing+=("$name")
  done < <(expected_names "$number")
  (( ${#missing[@]} == 0 )) || die "下書き build-$number に配布物が欠けている: ${missing[*]}"

  # EXIT の trap は関数の外で走るので、置き場は local にしない（die で抜けても消す）
  work=$(mktemp -d "${TMPDIR:-/tmp}/label-plan.XXXXXX")
  trap 'rm -rf "${work:-}"' EXIT
  dir="$work/assets"; tree="$work/tree"
  mkdir -p "$dir" "$tree"
  gh release download "build-$number" --dir "$dir" >/dev/null || die "下書き build-$number の配布物を取り寄せられない"
  # 中身を開く検査より前に、出どころを照らす
  mapfile -t names < <(expected_names "$number")
  verify_origin "$number" "$tag_commit" "$dir" "${names[@]}"
  "$ROOT/tools/release/check-artifacts.sh" "$dir" --allow-debug-key --expect-version "$number" --asset-version "$number-build" >/dev/null \
    || die "配布物の検査に落ちた"

  # その番号の commit で、凍結と契約と脆弱性を見る
  "$ROOT/tools/check-released-migrations.sh" --candidate "$tag_commit" >/dev/null || die "配った移行の凍結の検査に落ちた"
  "$ROOT/tools/check-contract-version.sh" --candidate "$tag_commit" >/dev/null || die "送信契約の版の検査に落ちた"
  git -C "$ROOT" archive "$tag_commit" | tar -x -C "$tree" || die "番号の commit の木を取り出せない"
  check_label_key_commit "$tree"
  vulns_out=$("$ROOT/tools/check-vulns.sh" --number "$number" --artifacts "$dir" --tree "$tree") || die "配る物に入る依存の脆弱性の検査に落ちた"$'\n'"$vulns_out"

  # 今のラベルの行（D10・D11）
  current=$(number_of_label "$label")
  beta_current=$(number_of_label beta)
  exceptions=$(used_exceptions "$vulns_out")

  emit_summary "$(
    echo "### ラベルの判定"
    echo "- 操作: $op"
    echo "- ラベル: $label"
    echo "- 今の番号: ${current:-なし}"
    echo "- 次の番号: $number"
    echo "- 次の番号の commit: $tag_commit（$(git -C "$ROOT" show -s --format=%cI "$tag_commit")）"
    if [[ "$op" == move ]]; then
      if [[ -z "$current" ]]; then
        echo "- 向き: 初めて付ける"
      else
        case "$(compare_numbers "$number" "$current")" in
          -1) echo "- 前の番号へ戻す: $current → $number" ;;
          0) echo "- 向き: 同じ番号（動かない）" ;;
          *) echo "- 向き: 新しい番号へ進める" ;;
        esac
      fi
      if [[ "$label" == official && -n "$beta_current" && "$(compare_numbers "$number" "$beta_current")" == 1 ]]; then
        echo "- ベータ版のラベルも $number へ動く（今は $beta_current）"
      else
        echo "- ベータ版のラベルは動かない"
      fi
    fi
    echo "- 配布物の出どころの証明: main の番号付けが commit $tag_commit から組んだ物（5 つとも）"
    echo "- 配布物の検査・凍結と契約の検査・依存の脆弱性の検査: 通った"
    echo "- 効いた例外（この番号の依存の脆弱性の検査で使った行）:"
    if [[ -n "$exceptions" ]]; then sed 's/^/  - /' <<<"$exceptions"; else echo "  - なし"; fi
  )"
}

# リリースの JSON（isDraft・isPrerelease・body・assets）。無ければ何も出さない（読めないときは落ちる）
view_release() {
  local out
  if out=$(gh release view "$1" --json isDraft,isPrerelease,body,assets 2>&1); then printf '%s\n' "$out"; return 0; fi
  grep -qi 'not found' <<<"$out" || die "リリース $1 を読めない: $out"
}

# 説明文 $1 の行 ashiato-labels: に、ラベル $2 を足す（add）か外す（remove）。official・beta の順に並べる
body_with_label() {
  local body="$1" label="$2" action="$3" line words w has new=""
  line=$(grep -E '^ashiato-labels:' <<<"$body" | awk -v n=1 'NR<=n' || true)
  words="${line#ashiato-labels:}"
  for w in official beta; do
    has=0
    if [[ -n "$words" ]] && grep -qwF -- "$w" <<<"$words"; then has=1; fi
    if [[ "$w" == "$label" ]]; then if [[ "$action" == add ]]; then has=1; else has=0; fi; fi
    if (( has )); then new+=" $w"; fi
  done
  if [[ -n "$line" ]]; then
    awk -v nl="ashiato-labels:$new" '/^ashiato-labels:/ && !done { print nl; done = 1; next } { print }' <<<"$body"
  elif [[ -n "$body" ]]; then
    printf '%s\nashiato-labels:%s\n' "$body" "$new"
  else
    printf 'ashiato-labels:%s\n' "$new"
  fi
}

# 公開リリース $1（v<番号>）のラベルの行を直す。変わらなければ何も書かない
edit_label_line() {
  local tag="$1" label="$2" action="$3" view body new
  view=$(view_release "$tag")
  [[ -n "$view" ]] || die "リリース $tag が無い"
  body=$(jq -r '.body // ""' <<<"$view")
  new=$(body_with_label "$body" "$label" "$action")
  [[ "$new" != "$body" ]] || return 0
  gh release edit "$tag" --notes "$new" >/dev/null || die "リリース $tag のラベルの行を書けない"
}

# 全部の公開リリースのラベルの行を読み、数の決まりを確かめる。official は通常のリリースが 1 つも無ければ 0・あればちょうど 1、beta は 1 つまで
verify_labels() {
  local list tag pre view body line words normal=0 official=0 beta=0 official_tags="" beta_tags=""
  list=$(gh release list --limit 1000 --json tagName,isDraft,isPrerelease) || die "リリースの一覧を読めない"
  while IFS=$'\t' read -r tag pre; do
    [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || continue
    if [[ "$pre" == false ]]; then normal=$((normal + 1)); fi
    view=$(gh release view "$tag" --json body) || die "公開リリース $tag を読めない"
    body=$(jq -r '.body // ""' <<<"$view")
    line=$(grep -E '^ashiato-labels:' <<<"$body" | awk -v n=1 'NR<=n' || true)
    words="${line#ashiato-labels:}"
    [[ -n "$line" && -n "$words" ]] || continue
    if grep -qwF official <<<"$words"; then official=$((official + 1)); official_tags+=" $tag"; fi
    if grep -qwF beta <<<"$words"; then beta=$((beta + 1)); beta_tags+=" $tag"; fi
  done < <(jq -r '.[] | select(.isDraft | not) | [.tagName, ((.isPrerelease // false) | tostring)] | @tsv' <<<"$list")
  if (( normal == 0 )); then
    (( official == 0 )) || die "通常のリリースが無いのに official を持つ公開リリースがある:$official_tags"
  else
    (( official == 1 )) || die "official を持つ公開リリースがちょうど 1 つでない（$official 個）:$official_tags"
  fi
  (( beta <= 1 )) || die "beta を持つ公開リリースが 2 つ以上ある:$beta_tags"
  echo "OK: ラベルの数の決まりを確かめた（official $official・beta $beta）"
}

# 取り下げ（D14）。ラベルの無い公開リリースだけを下書きへ戻す。記録のタグと下書き build-<番号> は消さない。
# 先に守りの確かめ（apply と同じ 3 つ）。ラベルの行が空でなければ「先にラベルを別の番号へ動かす」で落ちる。
# move の apply と揃え、承認の後にも変数 ASHIATO_LABELS_OPEN を見直し、書いた後にラベルの数の決まりを読み直す（code.md R14）
retract() {
  local number="$1" name rel line words release_tag repo_args=()
  check_number "$number"
  release_tag="v$number"
  [[ "${ASHIATO_LABELS_OPEN:-}" == 1 ]] || die "変数 ASHIATO_LABELS_OPEN が開いていない（1 でない）。何も書かない"
  if [[ -n "${GH_REPO:-}" ]]; then repo_args=(--repo "$GH_REPO"); fi
  for name in rules environments approvals; do
    "$ROOT/tools/release/check-guards.sh" "$name" "${repo_args[@]+"${repo_args[@]}"}" >/dev/null \
      || die "取り下げの前の守りの確かめに落ちた: $name。何も書かない"
  done
  rel=$(view_release "$release_tag")
  [[ -n "$rel" ]] || die "公開リリース $release_tag が無い"
  line=$(jq -r '.body // ""' <<<"$rel" | grep -E '^ashiato-labels:' | awk -v n=1 'NR<=n' || true)
  words="${line#ashiato-labels:}"
  [[ -z "${words//[[:space:]]/}" ]] || die "$release_tag はラベルを持つ（$line）。先にラベルを別の番号へ動かす"
  if [[ "$(jq -r '.isDraft' <<<"$rel")" == true ]]; then
    echo "OK: $release_tag は既に下書き"
  else
    gh release edit "$release_tag" --draft=true >/dev/null || die "$release_tag を下書きへ戻せない"
    echo "OK: $release_tag を下書きへ戻した（記録のタグと build-$number は残す）"
  fi
  verify_labels
}

# 前の回が置いた署名ファイル $1 が、番号 $2・commit $3 と手元の zip のもので、今の公開鍵 $4・main にある公開鍵・番号の commit にある公開鍵のどれかで通るか。
# 番号の commit の鍵も見るのは、新旧 2 つの公開鍵を持つ commit に前の鍵でラベルを付け、後で前の鍵を main から外した時のため
# （今の鍵を知らない commit は、その前に check_label_key_commit が断る）
check_placed_signature() {
  local file="$1" number="$2" commit="$3" public="$4" server="$5" collector="$6" key old_dir="$work/commit-keys"
  mkdir -p "$old_dir"
  while IFS= read -r key; do
    git -C "$ROOT" show "$commit:$key" >"$old_dir/$(basename "$key")" || die "番号の commit の公開鍵 $key を読めない"
  done < <(git -C "$ROOT" ls-tree --name-only "$commit" tools/release/label-keys/ | grep '\.pub$')
  if [[ "$(sed -n '2,3p' "$file")" == "number $number"$'\n'"commit $commit" ]]; then
    for key in "$public" "$ROOT"/tools/release/label-keys/*.pub "$old_dir"/*.pub; do
      [[ -f "$key" ]] || continue
      if "$ROOT/tools/release/check-artifacts.sh" label-verify "$file" "$key" "$server" "$collector" >/dev/null 2>&1; then return 0; fi
    done
  fi
  die "公開リリースに置いてある署名ファイル $(basename "$file") が、番号 $number の物として通らない。公開もラベルの変更もしない"
}

# $1 の <名前>…（$2 から）の「<SHA-256>:<名前>」を空白でつないだ 1 行。apply が照らした物を、公開の段へ job の出力で渡す
placed_line() {
  local dir="$1" name sha line=""
  shift
  for name in "$@"; do
    sha=$(sha256sum "$dir/$name" | cut -d' ' -f1)
    [[ "$sha" =~ ^[0-9a-f]{64}$ ]] || die "$name の SHA-256 を取れない"
    line+="${line:+ }$sha:$name"
  done
  echo "$line"
}

# リリース $1 の配布物を $3 へ取り寄せ、名前も中身も、apply が照らした物の一覧 $2（placed_line の形）と同じかを見る
check_placed() {
  local tag="$1" expected="$2" placed="$3" name got
  local -a names=()
  mkdir -p "$placed"
  gh release download "$tag" --dir "$placed" >/dev/null || die "$tag に置いた配布物を取り寄せ直せない。公開しない"
  mapfile -t names < <(tr ' ' '\n' <<<"$expected" | cut -d: -f2-)
  [[ "$(ls -A "$placed" | sort)" == "$(printf '%s\n' "${names[@]}" | sort)" ]] || die "$tag に置いた配布物の名前が、決めた物と違う。公開しない: $(ls -A "$placed" | tr '\n' ' ')"
  for name in "${names[@]}"; do
    got=$(placed_line "$placed" "$name")
    [[ " $expected " == *" $got "* ]] || die "$tag に置いた $name が、照らした物と違う。公開しない"
  done
}

# 走らせ直した run（2 回目から）は、後から起こしたラベルの操作が 1 つでも終わっていれば止まる（終わった後に走らせ直されている物も、終わった物に数える）。
# job だけを走らせ直すと承認は取り直されないので、古い承認で、後の操作（別の番号へ動かす・取り下げ）を巻き戻さないため
check_not_superseded() {
  [[ "${GITHUB_RUN_ATTEMPT:-1}" != 1 ]] || return 0
  local newer
  [[ "${GITHUB_RUN_NUMBER:-}" =~ ^[0-9]+$ && -n "${GH_REPO:-}" ]] || die "走らせ直した run の番号が読めない。何もしない"
  newer=$(gh api "repos/$GH_REPO/actions/workflows/label.yml/runs?per_page=100" | jq --argjson n "$GITHUB_RUN_NUMBER" '[.workflow_runs[] | select(.run_number > $n and (.status == "completed" or (.run_attempt // 1) > 1))] | length') \
    || die "ラベルの操作の run の一覧を読めない。何もしない"
  [[ "$newer" == 0 ]] || die "この run より後に起こしたラベルの操作が終わっている。古い承認では書かない。label.yml を新しく起こす"
}

# 承認の後の段。書く順は「公開リリースを先行公開の下書きとして作り配布物を置く（ここまで apply）→ 記録のタグ（number.sh tag v）→ 公開 → ラベルの行 → リリースの種類（publish）」。
# 組み直さない（build.sh・cargo・gradlew を呼ばない）。配布物は番号の下書きから取り寄せる
apply() {
  local label="$1" number="$2" channel tag_commit record rel release_tag
  local repo_args=() dir draft_dir unsigned_apk name have signed=0 placed
  local label_key_file label_public_file signature_name signature_have=0 signature_path server_zip collector_zip
  local -a names=() drafts=() missing=() place=()
  case "$label" in official | beta) ;; *) die "ラベルは official か beta: $label" ;; esac
  check_number "$number"
  release_tag="v$number"
  check_remote_matches_repo
  check_not_superseded
  if [[ "$label" == official ]]; then channel=release; else channel=beta; fi
  if [[ -n "${GH_REPO:-}" ]]; then repo_args=(--repo "$GH_REPO"); fi

  # D13: 配布元の守りを確かめる。落ちれば鍵を使わず何も書かない
  for name in rules environments approvals; do
    "$ROOT/tools/release/check-guards.sh" "$name" "${repo_args[@]+"${repo_args[@]}"}" >/dev/null \
      || die "承認の後の守りの確かめに落ちた: $name。鍵を使わず何も書かない"
  done
  # 判定をもう一度（承認の間に配布元が変わっていないか）。plan は自分の一時置き場を持つので、サブシェルで走らせる
  ( plan move "$label" "$number" )

  tag_commit=$(remote_ref_commit "refs/tags/build-$number")
  [[ -n "$tag_commit" ]] || die "番号 $number の印 build-$number が配布元に無い"
  # 記録のタグが別の commit を指していれば、何も書かずに止まる（D1）
  record=$(remote_ref_commit "refs/tags/$release_tag")
  [[ -z "$record" || "$record" == "$tag_commit" ]] \
    || die "記録のタグ $release_tag が別の commit $record を指す（番号の commit は $tag_commit）。何も書かない"

  # EXIT の trap は関数の外で走るので、置き場は local にしない（die で抜けても消す）
  work=$(mktemp -d "${TMPDIR:-/tmp}/label-apply.XXXXXX")
  trap 'rm -rf "${work:-}"' EXIT
  dir="$work/public"; draft_dir="$work/draft"
  mkdir -p "$dir" "$draft_dir"
  # 鍵を使う前に、正式な証明書の照合番号と、下書きの 5 つの出どころを照らす。判定が見た物でなく、ここで取り寄せた物を照らし、
  # 署名にも公開にも同じ物を使う（判定の後に下書きを差し替えられても、照らしていない物を使わない）
  official_cert_sha256 "$OFFICIAL_CERT_FILE" >/dev/null || die "正式な証明書の照合番号のファイル tools/release/official-cert.sha256 が無いか形が違う。署名しない"
  gh release download "build-$number" --dir "$draft_dir" >/dev/null || die "下書き build-$number の配布物を取り寄せられない"
  mapfile -t drafts < <(expected_names "$number")
  verify_origin "$number" "$tag_commit" "$draft_dir" "${drafts[@]}"
  unsigned_apk="$draft_dir/ashiato-collector-$number-build-unsigned.apk"
  # 公開リリースが既にあれば、決めた名前（4 つの配布物と署名ファイル）のほかの物があるだけで止まる
  signature_name=$(label_signature_name "$number")
  mapfile -t names < <(public_names "$number")
  rel=$(view_release "$release_tag")
  if [[ -n "$rel" ]]; then
    while IFS= read -r have; do
      [[ -z "$have" ]] || printf '%s\n' "${names[@]}" "$signature_name" | grep -xF -- "$have" >/dev/null || die "$release_tag に、決めた名前でない配布物がある: $have。署名も公開もしない"
    done < <(jq -r '.assets[].name' <<<"$rel")
  fi
  label_key_file="$work/label-key.pem"; label_public_file="$work/label-key.pub"
  [[ -n "${ASHIATO_LABEL_KEY:-}" ]] || die "ASHIATO_LABEL_KEY が無い。署名ファイルを作らない"
  # 鍵のファイルは、使う間だけ置く
  (umask 077; printf '%s\n' "$ASHIATO_LABEL_KEY" >"$label_key_file")
  "$ROOT/tools/release/label-key.sh" pub "$label_key_file" >"$label_public_file" || die "ASHIATO_LABEL_KEY の公開鍵を作れない"
  rm -f "$label_key_file"

  # 置く 4 つを集める。公開リリースが既に持つ物はそこから（触れない）、無い物は下書きから。携帯の APK は署名していない APK に署名する（D7）
  for name in "${names[@]}"; do
    have=0
    if [[ -n "$rel" ]] && jq -e --arg n "$name" '.assets[] | select(.name == $n)' <<<"$rel" >/dev/null; then have=1; fi
    if (( have )); then
      gh release download "$release_tag" --dir "$dir" --pattern "$name" >/dev/null || die "$release_tag の $name を取り寄せられない"
      # 前の回が置いた物も、そのまま信じない。携帯の APK は正式な鍵の署名を下の配布物の検査が見る
      [[ "$name" == *.apk ]] || verify_origin "$number" "$tag_commit" "$dir" "$name"
    elif [[ "$name" == *.apk ]]; then
      ASHIATO_SIGNING_KEYSTORE_B64="${ASHIATO_SIGNING_KEYSTORE_B64:-}" ASHIATO_SIGNING_STORE_PASSWORD="${ASHIATO_SIGNING_STORE_PASSWORD:-}" \
        ASHIATO_SIGNING_KEY_ALIAS="${ASHIATO_SIGNING_KEY_ALIAS:-}" ASHIATO_SIGNING_KEY_PASSWORD="${ASHIATO_SIGNING_KEY_PASSWORD:-}" \
        "$ROOT/tools/release/sign-apk.sh" "$unsigned_apk" official "$dir/$name" >/dev/null \
        || die "携帯の APK に署名できない。公開リリースも記録のタグも作らない"
      signed=1
      missing+=("$name")
    else
      cp "$draft_dir/$name" "$dir/$name" || die "下書き build-$number の $name を写せない"
      missing+=("$name")
    fi
  done
  if [[ -n "$rel" ]] && jq -e --arg n "$signature_name" '.assets[] | select(.name == $n)' <<<"$rel" >/dev/null; then
    gh release download "$release_tag" --dir "$dir" --pattern "$signature_name" >/dev/null \
      || die "$release_tag の $signature_name を取り寄せられない"
    signature_have=1
  fi
  if (( ${#missing[@]} )) && [[ -n "$rel" && "$(jq -r '.isDraft' <<<"$rel")" != true ]]; then
    die "公開した $release_tag に配布物が欠けている（公開の後に足さない）: ${missing[*]}"
  fi

  # 署名した APK は署名していない APK と、署名のファイル以外が同じ（D18）
  if (( signed )); then
    "$ROOT/tools/release/check-artifacts.sh" apk-same "$dir/ashiato-collector-$number-build.apk" "$unsigned_apk" >/dev/null \
      || die "署名した APK の中身が署名していない APK と違う"
  fi
  server_zip="$dir/ashiato-server-$number-build-windows-x86_64.zip"
  collector_zip="$dir/ashiato-collector-windows-$number-build-x86_64.zip"
  if (( signature_have )); then
    check_placed_signature "$dir/$signature_name" "$number" "$tag_commit" "$label_public_file" "$server_zip" "$collector_zip"
  else
    (umask 077; printf '%s\n' "$ASHIATO_LABEL_KEY" >"$label_key_file")
    signature_path=$(cd "$dir" && "$ROOT/tools/release/label-key.sh" sign "$label_key_file" "$number" "$tag_commit" "$server_zip" "$collector_zip")
    rm -f "$label_key_file"
    "$ROOT/tools/release/check-artifacts.sh" label-verify "$signature_path" "$label_public_file" "$server_zip" "$collector_zip" >/dev/null \
      || die "署名ファイルの検査に落ちた。公開リリースも記録のタグも作らない"
  fi
  "$ROOT/tools/release/check-artifacts.sh" "$dir" --channel "$channel" --expect-version "$number" --asset-version "$number-build" --expect-commit "$tag_commit" >/dev/null \
    || die "ラベルを付ける配布物の検査に落ちた"

  # ---- ここから配布元へ書く ----
  # 公開リリース（無ければ先行公開の下書きとして作る）と、足りない配布物（上書きしない）
  if [[ -z "$rel" ]]; then
    gh release create "$release_tag" --draft --prerelease --target "$tag_commit" --title "$release_tag" --notes "ashiato-labels:" >/dev/null \
      || die "公開リリース $release_tag を作れない"
  fi
  if (( ${#missing[@]} )); then
    place=()
    for name in "${missing[@]}"; do place+=("$dir/$name"); done
    gh release upload "$release_tag" "${place[@]}" >/dev/null || die "$release_tag へ配布物を置けない"
  fi
  if (( ! signature_have )); then
    gh release upload "$release_tag" "$signature_path" >/dev/null || die "$release_tag へ署名ファイルを置けない"
  fi

  # 記録のタグと公開は、この後の 2 つの job が行う。番号の commit と、照らした 5 つの名前と SHA-256 を渡す
  placed=$(placed_line "$dir" "${names[@]}" "$signature_name")
  if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
    printf 'commit=%s\nplaced=%s\n' "$tag_commit" "$placed" >>"$GITHUB_OUTPUT"
  else
    printf 'commit=%s\nplaced=%s\n' "$tag_commit" "$placed"
  fi
}

# 記録のタグができた後の段。apply が照らした物（ASHIATO_LABEL_COMMIT・ASHIATO_LABEL_PLACED）のとおりに置いてある下書きだけを公開し、ラベルの行を書く
publish() {
  local label="$1" number="$2" commit="${ASHIATO_LABEL_COMMIT:-}" placed="${ASHIATO_LABEL_PLACED:-}" release_tag="v$2"
  local name rel prerelease beta_current prev held_list repo_args=()
  local -a names=() held=() move_labels=()
  case "$label" in official | beta) ;; *) die "ラベルは official か beta: $label" ;; esac
  check_number "$number"
  [[ "$commit" =~ ^[0-9a-f]{40}$ ]] || die "承認の後の段が渡す番号の commit が無いか形が違う。公開しない"
  # 決めた 5 つの名前（4 つの配布物と署名ファイル）が、この順で、SHA-256 つきで渡っているか
  mapfile -t names < <(public_names "$number"; label_signature_name "$number")
  [[ "$placed" =~ ^[0-9a-f]{64}:[^\ ]+(\ [0-9a-f]{64}:[^\ ]+)*$ && "$(tr ' ' '\n' <<<"$placed" | cut -d: -f2-)" == "$(printf '%s\n' "${names[@]}")" ]] \
    || die "承認の後の段が照らした配布物の一覧が無いか形が違う。公開しない"
  check_remote_matches_repo
  check_not_superseded
  if [[ -n "${GH_REPO:-}" ]]; then repo_args=(--repo "$GH_REPO"); fi
  for name in rules environments approvals; do
    "$ROOT/tools/release/check-guards.sh" "$name" "${repo_args[@]+"${repo_args[@]}"}" >/dev/null \
      || die "公開の前の守りの確かめに落ちた: $name。何も書かない"
  done
  # 判定をもう一度（変数 ASHIATO_LABELS_OPEN もここで見る）。この段だけを後から走らせ直しても、移行・契約・脆弱性・番号の順を、書く時の main と配布元に照らす
  ( plan move "$label" "$number" )
  [[ "$(remote_ref_commit "refs/tags/build-$number")" == "$commit" ]] || die "番号の印 build-$number が、承認した commit $commit を指していない。公開しない"
  # タグの無いまま公開すると、GitHub が別の形のタグを作ろうとする。必ず記録のタグを見てから公開する
  [[ "$(remote_ref_commit "refs/tags/$release_tag")" == "$commit" ]] || die "記録のタグ $release_tag が無いか、番号の commit $commit を指していない。公開しない"
  rel=$(view_release "$release_tag")
  [[ -n "$rel" ]] || die "公開リリース $release_tag の下書きが無い"

  # 動かすラベル。正式版がベータ版より新しい番号へ動くなら、ベータ版も同じ番号へ動く（D11）
  move_labels=("$label")
  if [[ "$label" == official ]]; then
    beta_current=$(number_of_label beta)
    if [[ -n "$beta_current" && "$(compare_numbers "$number" "$beta_current")" == 1 ]]; then move_labels+=(beta); fi
  fi

  # 置いてある物を取り寄せ直し、照らして署名した物と同じ 5 つだけかを、公開とラベルの変更の直前に見る（公開済みのリリースにラベルを足すときも同じ）
  work=$(mktemp -d "${TMPDIR:-/tmp}/label-publish.XXXXXX")
  trap 'rm -rf "${work:-}"' EXIT
  check_placed "$release_tag" "$placed" "$work/placed"
  if [[ "$(jq -r '.isDraft' <<<"$rel")" == true ]]; then
    gh release edit "$release_tag" --draft=false >/dev/null || die "$release_tag を公開できない"
  fi

  # ラベルの行。先に足し、前の公開リリースから外す
  for name in "${move_labels[@]}"; do
    edit_label_line "$release_tag" "$name" add
    # 一覧はコマンド置換で受ける（プロセス置換だと読めないときの die が握りつぶされ、前の番号から外さずに進む。R8）
    held_list=$(numbers_of_label "$name") || die "ラベル $name を持つ公開リリースの一覧を読めない。前の番号から外せていない"
    held=()
    [[ -z "$held_list" ]] || mapfile -t held <<<"$held_list"
    for prev in "${held[@]+"${held[@]}"}"; do
      [[ "$prev" != "$number" ]] || continue
      edit_label_line "v$prev" "$name" remove
    done
  done

  # 正式版を付けたら通常のリリースにする（去った後は戻さない）
  if [[ "$label" == official ]]; then
    prerelease=$(view_release "$release_tag" | jq -r '.isPrerelease')
    if [[ "$prerelease" != false ]]; then
      gh release edit "$release_tag" --prerelease=false >/dev/null || die "$release_tag を通常のリリースにできない"
    fi
  fi

  verify_labels
}

self_test() {
  local work out rc
  work=$(mktemp -d "${TMPDIR:-/tmp}/label-self-test.XXXXXX")
  trap 'rm -rf "${work:-}"' RETURN
  local bare="$work/origin.git" d="$work/tree" fake="$work/bin" calls="$work/gh-calls" state="$work/gh-state" pushes="$work/pushes"
  local stubs="$work/stub-calls" repos="$work/gh-repos" unsigned_fixture="$work/unsigned-fixture.apk"
  local label_private server_zip_fixture collector_zip_fixture
  mkdir -p "$fake" "$state/rel" "$state/assets" "$work/tmp"
  : >"$calls"; : >"$pushes"; : >"$stubs"; : >"$repos"
  export LABEL_FAKE_REPOS="$repos"
  # 自己試験を走らせている run（CI の走らせ直しなど）の番号を、試す手順に見せない
  unset GITHUB_RUN_ATTEMPT GITHUB_RUN_NUMBER
  local outer_tmp="${TMPDIR:-}"
  export TMPDIR="$work/tmp"

  git init -q --bare -b main "$bare"
  cat >"$bare/hooks/pre-receive" <<EOF
#!/usr/bin/env bash
while read -r old new ref; do echo "\$ref" >>"$pushes"; done
EOF
  chmod +x "$bare/hooks/pre-receive"

  # 偽の gh。リリースは $state/rel/<タグ>.json、配布物は $state/assets/<タグ>/、api の答えは $state/api/<パス>。
  # 要求は全部 $calls に、宛先（GH_REPO）は $repos に残す。書く要求のうち知らないものは 98 で断る
  cat >"$fake/gh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >>"${LABEL_FAKE_CALLS:?}"
printf '%s\n' "${GH_REPO:-}" >>"${LABEL_FAKE_REPOS:?}"
state="${LABEL_FAKE_STATE:?}"
edit_json() { jq "$@" "$f" >"$f.new" && mv "$f.new" "$f"; }
if [[ -n "${LABEL_FAKE_FAIL_CALL:-}" ]] && grep -Eq -- "$LABEL_FAKE_FAIL_CALL" <<<"$*"; then echo "HTTP 502" >&2; exit 1; fi
case "$1" in
  attestation)
    # 本物の gh と同じく、証明の repo・workflow と枝（証明書の名前）・枝・種類が全部合う物だけを JSON で返す。1 つも無ければ 1 で終わる。
    # 証明は $state/attest/<sha256>.json の並び。自前の runner の物は --deny-self-hosted-runners があれば数えない
    [[ "$2" == verify ]] || exit 98
    file="$3"; shift 3; repo=""; identity=""; ref=""; type=""; hosted=0
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --repo) repo="$2"; shift 2 ;; --cert-identity) identity="$2"; shift 2 ;; --source-ref) ref="$2"; shift 2 ;;
        --predicate-type) type="$2"; shift 2 ;; --deny-self-hosted-runners) hosted=1; shift ;; --limit | --format) shift 2 ;; *) exit 98 ;;
      esac
    done
    f="$state/attest/$(sha256sum "$file" | cut -d' ' -f1).json"
    [[ -f "$f" ]] || { echo "HTTP 404: Not Found" >&2; exit 1; }
    jq -e --arg repo "$repo" --arg id "$identity" --arg ref "$ref" --arg type "$type" --argjson hosted "$hosted" \
      '[.[] | select(.repo == $repo and ($id == "" or .identity == $id) and ($ref == "" or .ref == $ref) and .statement.predicateType == $type and ($hosted == 0 or .hosted))
        | {verificationResult: {statement: .statement}}] | if length == 0 then empty else . end' "$f" || { echo "verifying with issuer" >&2; exit 1; } ;;
  api)
    f="$state/api/$(printf '%s' "$2" | tr '/?=&' '____')"
    [[ -f "$f" ]] || exit 1
    cat "$f" ;;
  release)
    case "$2" in
      view)
        [[ -f "$state/rel/$3.json" ]] || { echo "release not found" >&2; exit 1; }
        cat "$state/rel/$3.json" ;;
      list)
        # 一覧の読みが、ラベルの行を書いた後から落ちる配布元（R8）
        if [[ -n "${LABEL_FAKE_LIST_FAIL_AFTER_NOTES:-}" ]] && grep -Eq '^release edit .* --notes' "${LABEL_FAKE_CALLS:?}"; then echo "HTTP 502" >&2; exit 1; fi
        jq -s '[.[] | {tagName: .tagName, isDraft: .isDraft, isPrerelease: (.isPrerelease // false)}]' "$state"/rel/*.json ;;
      download)
        tag="$3"; shift 3; out=""; pat=""
        while [[ $# -gt 0 ]]; do
          case "$1" in --dir) out="$2"; shift 2 ;; --pattern) pat="$2"; shift 2 ;; *) shift ;; esac
        done
        if [[ -n "$pat" ]]; then cp "$state/assets/$tag/$pat" "$out/"; else cp "$state/assets/$tag"/* "$out/"; fi
        # 置いた後に公開リリースの下書きが差し替わる配布元
        if [[ "${LABEL_FAKE_SWAP_PLACED:-}" == content && "$tag" == v* && -z "$pat" ]]; then for a in "$out"/*.zip; do printf x >>"$a"; done; fi
        if [[ "${LABEL_FAKE_SWAP_PLACED:-}" == extra && "$tag" == v* && -z "$pat" ]]; then printf x >"$out/extra.exe"; fi
        # 判定（1 回目）の後に下書きが差し替わる配布元
        if [[ -n "${LABEL_FAKE_SWAP_SECOND_DOWNLOAD:-}" && "$tag" == build-* && "$(grep -c "^release download $tag" "$LABEL_FAKE_CALLS")" -ge 2 ]]; then
          for a in "$out"/*.zip; do printf x >>"$a"; done
        fi ;;
      create)
        tag="$3"; shift 3; draft=false; pre=false; notes=""
        while [[ $# -gt 0 ]]; do
          case "$1" in
            --draft) draft=true; shift ;;
            --prerelease) pre=true; shift ;;
            --notes) notes="$2"; shift 2 ;;
            --target | --title) shift 2 ;;
            *) shift ;;
          esac
        done
        [[ ! -f "$state/rel/$tag.json" ]] || { echo "already exists" >&2; exit 1; }
        jq -n --arg tag "$tag" --arg body "$notes" --argjson d "$draft" --argjson p "$pre" \
          '{tagName: $tag, isDraft: $d, isPrerelease: $p, body: $body, assets: []}' >"$state/rel/$tag.json"
        mkdir -p "$state/assets/$tag" ;;
      upload)
        tag="$3"; shift 3; f="$state/rel/$tag.json"
        [[ -f "$f" ]] || exit 1
        for a in "$@"; do
          [[ "$a" != --* ]] || continue
          [[ ! -e "$state/assets/$tag/$(basename "$a")" ]] || { echo "asset already exists" >&2; exit 1; }
          cp "$a" "$state/assets/$tag/"
          edit_json --arg n "$(basename "$a")" '.assets += [{name: $n}]'
        done ;;
      edit)
        tag="$3"; shift 3; f="$state/rel/$tag.json"
        [[ -f "$f" ]] || exit 1
        while [[ $# -gt 0 ]]; do
          case "$1" in
            --draft=false) edit_json '.isDraft = false'; shift ;;
            --draft=true) edit_json '.isDraft = true'; shift ;;
            --prerelease=false) edit_json '.isPrerelease = false'; shift ;;
            --prerelease=true) edit_json '.isPrerelease = true'; shift ;;
            --notes) edit_json --arg b "$2" '.body = $b'; shift 2 ;;
            *) exit 98 ;;
          esac
        done ;;
      *) exit 98 ;;
    esac ;;
  *) exit 98 ;;
esac
EOF
  chmod +x "$fake/gh"

  # 偽の ssh。記録のタグの push を偽の配布元で受ける（鍵とホスト鍵の扱いは number.sh の自己試験が見る）
  printf '#!/usr/bin/env bash\n[[ "${*: -1}" == "git-receive-pack '"'o/throwaway.git'"'" ]] || exit 91\nexec git-receive-pack "%s"\n' "$bare" >"$fake/ssh"
  chmod +x "$fake/ssh"
  ssh-keygen -q -t ed25519 -N '' -C '' -f "$work/deploy"

  # 使い捨ての木。label.sh は自分の置き場の根の検査を呼ぶので、偽の検査（呼ばれた引数を控える）を置く
  mkdir -p "$d/tools/release" "$d/migrations"
  cp "$ROOT/tools/release/label.sh" "$ROOT/tools/release/android-tools.sh" "$ROOT/tools/release/label-key.sh" "$ROOT/tools/release/label-format" "$ROOT/tools/release/number.sh" "$d/tools/release/"
  mkdir -p "$d/tools/release/label-keys"
  label_private="$($ROOT/tools/release/label-key.sh test "$work")"
  cp "$work/label-test-key.pub" "$d/tools/release/label-keys/20261212.pub"
  # 鍵を使わない子の処理が、環境変数か置いたままのファイルで鍵を受け取れば控える
  local leaks="$work/leaks" leak_probe
  leak_probe="if env | grep -Eq '^ASHIATO_(LABEL_KEY|TAG_KEY|SIGNING_)' || ls \"$work/tmp\"/label-apply.*/label-key.pem >/dev/null 2>&1; then echo \"\$0 \$*\" >>\"$leaks\"; fi"
  { sed -n 1p "$fake/gh"; printf '%s\n' "$leak_probe"; sed 1d "$fake/gh"; } >"$fake/gh.new"
  chmod +x "$fake/gh.new"; mv "$fake/gh.new" "$fake/gh"
  local stub
  for stub in tools/check-released-migrations.sh tools/check-contract-version.sh tools/check-vulns.sh; do
    cat >"$d/$stub" <<EOF
#!/usr/bin/env bash
echo "$stub \$*" >>"$stubs"
$leak_probe
[[ -z "\${LABEL_FAKE_FAIL:-}" || "\${LABEL_FAKE_FAIL}" != "$stub" ]] || {
  printf 'crates.io foo 1.0.0 RUSTSEC-fake\n  ::error::fake\nx ##[error]fake\nx\r::error::fake\n'
  printf 'NG: 偽の検査が落ちた\n  ::error::fake\nx ##[error]fake\nx\r::error::fake\n' >&2; exit 1; }
EOF
    chmod +x "$d/$stub"
  done
  # 依存の脆弱性の検査は、この番号で効いた例外を 1 行だけ出す（表の 2 行のうち GHSA-test-aaaa-bbbb だけが当たる）
  printf '%s\n' 'echo "番号 \$2: 配る物に入る依存 1 件を検査"' 'echo "== 効いた例外"' "printf 'GHSA-test-aaaa-bbbb\\tfoo 1.0.0\\t2027-01-15\\n'" >>"$d/tools/check-vulns.sh"
  # 配布物の検査: apk-same は本物へ渡す。判定（--allow-debug-key）は 5 つ、承認の後の検査は 4 つ（署名していない APK は無い）を見る
  cat >"$d/tools/release/check-artifacts.sh" <<EOF
#!/usr/bin/env bash
echo "tools/release/check-artifacts.sh \$*" >>"$stubs"
$leak_probe
[[ -z "\${LABEL_FAKE_FAIL:-}" || "\${LABEL_FAKE_FAIL}" != tools/release/check-artifacts.sh ]] || { echo "NG: 偽の検査が落ちた" >&2; exit 1; }
if [[ "\$1" == apk-same ]]; then exec "$ROOT/tools/release/check-artifacts.sh" "\$@"; fi
if [[ "\$1" == label-verify ]]; then exec "$ROOT/tools/release/check-artifacts.sh" "\$@"; fi
if [[ " \$* " == *" --allow-debug-key "* ]]; then
  [[ "\$(find "\$1" -maxdepth 1 -type f ! -name '*.sig' | wc -l)" == 5 ]] || exit 1
else
  [[ "\$(find "\$1" -maxdepth 1 -type f ! -name '*.sig' | wc -l)" == 4 ]] || exit 1
  ! ls "\$1" | grep -q -- '-unsigned.apk' || exit 1
fi
EOF
  chmod +x "$d/tools/release/check-artifacts.sh"
  # 署名の手順は本物の写し（照合番号は使い捨ての木のファイルから読む）。呼ばれたことだけ控える
  cp "$ROOT/tools/release/sign-apk.sh" "$d/tools/release/sign-apk.real.sh"
  cat >"$d/tools/release/sign-apk.sh" <<EOF
#!/usr/bin/env bash
echo "tools/release/sign-apk.sh \$*" >>"$stubs"
exec "$d/tools/release/sign-apk.real.sh" "\$@"
EOF
  chmod +x "$d/tools/release/sign-apk.sh"
  mkdir -p "$work/server-fixture" "$work/collector-fixture"
  for name in ashiato-setup.exe ashiato-server.exe ashiato-updater.exe; do printf '%s\n' "$name" >"$work/server-fixture/$name"; done
  printf '%s\n' ashiato-collector-windows.exe >"$work/collector-fixture/ashiato-collector-windows.exe"
  (cd "$work/server-fixture" && zip -q "$work/server-fixture.zip" *.exe)
  (cd "$work/collector-fixture" && zip -q "$work/collector-fixture.zip" *.exe)
  server_zip_fixture="$work/server-fixture.zip"; collector_zip_fixture="$work/collector-fixture.zip"
  # 守りの確かめは本物（偽の gh の api に答えさせる）
  cp "$ROOT/tools/release/check-guards.sh" "$d/tools/release/"
  # 組み立ての命令は、呼ばれたら落ちる
  local trap_cmd
  for trap_cmd in tools/release/build.sh; do
    printf '#!/usr/bin/env bash\necho "BUILD %s" >>"%s"\nexit 97\n' "$trap_cmd" "$stubs" >"$d/$trap_cmd"; chmod +x "$d/$trap_cmd"
  done
  for trap_cmd in cargo gradlew; do
    printf '#!/usr/bin/env bash\necho "BUILD %s" >>"%s"\nexit 97\n' "$trap_cmd" "$stubs" >"$fake/$trap_cmd"; chmod +x "$fake/$trap_cmd"
  done
  # 配った移行の凍結の検査の本物（Scenario「ラベルを別の番号へ動かした後も…」で、使い捨ての木に向けて走らせる）
  cp "$ROOT/tools/check-released-migrations.sh" "$d/tools/check-released-migrations.real.sh"
  printf '202601010000_first\n' >"$d/migrations/ORDER"
  printf 'select 1;\n' >"$d/migrations/202601010000_first.sql"
  cat >"$d/osv-scanner.toml" <<'EOF'
[[IgnoredVulns]]
id = "GHSA-test-aaaa-bbbb"
ignoreUntil = "2027-01-15"
reason = "届かない: 試験"

[[IgnoredVulns]]
id = "GHSA-test-cccc-dddd"
ignoreUntil = "2027-02-01"
reason = "届かない: この番号には当たらない行"
EOF
  git -C "$d" init -q -b main; git -C "$d" config user.email t@example.com; git -C "$d" config user.name t
  git -C "$d" add .; git -C "$d" commit -q -m base
  # git の配布元は gh の宛先 o/throwaway と同じリポジトリを指す（URL は github のまま、中身は使い捨ての bare へ書き換える）
  git -C "$d" remote add origin https://github.com/o/throwaway.git
  git -C "$d" config "url.$bare.insteadOf" https://github.com/o/throwaway.git
  git -C "$d" push -q origin main
  local ls="$d/tools/release/label.sh" now_s=2026-12-04T00:00:00Z
  ago() { date -u -d "$now_s - $1" +%Y-%m-%dT%H:%M:%SZ; }

  # 番号 <n> を作る: main に commit を足し、印 build-<n> を配布元へ置く
  mknum() {
    echo "$1" >"$d/num-$1"; git -C "$d" add -A; git -C "$d" commit -q -m "num $1"
    git -C "$d" push -q origin main
    git -C "$d" tag "build-$1" HEAD; git -C "$d" push -q origin "refs/tags/build-$1"
    git -C "$d" rev-parse HEAD
  }
  # 下書き build-<n>: <n> <commit> [作った日時（none で行を書かない）] [消した印 0|1] [配布物の数]
  mkdraft() {
    local n="$1" c="$2" built="${3:-$(ago '1 days')}" pruned="${4:-0}" count="${5:-5}" body names tag="build-$1"
    body="ashiato-build: $n $c"
    [[ "$built" == none ]] || body+=$'\n'"ashiato-built-at: $built"
    [[ "$pruned" != 1 ]] || body+=$'\n'"ashiato-pruned: 2026-12-01T00:00:00Z"
    names=$(expected_names "$n" | awk -v n="$count" 'NR<=n' | jq -R '{name: .}' | jq -s '.')
    jq -n --arg body "$body" --arg tag "$tag" --argjson assets "$names" '{tagName: $tag, isDraft: true, body: $body, assets: $assets}' >"$state/rel/$tag.json"
    mkdir -p "$state/assets/$tag"; rm -f "$state/assets/$tag"/*
    local f
    while IFS= read -r f; do
      case "$f" in
        ashiato-server-*-windows-x86_64.zip) cp "$server_zip_fixture" "$state/assets/$tag/$f" ;;
        ashiato-collector-windows-*-x86_64.zip) cp "$collector_zip_fixture" "$state/assets/$tag/$f" ;;
        *-unsigned.apk) cp "$unsigned_fixture" "$state/assets/$tag/$f" ;;
        ashiato-collector-*-build.apk) printf 'debug-key-apk %s\n' "$n" >"$state/assets/$tag/$f" ;;
        *) printf '%s\n' "$n" >"$state/assets/$tag/$f" ;;
      esac
    done < <(expected_names "$n" | awk -v n="$count" 'NR<=n')
    for f in "$state/assets/$tag"/*; do [[ ! -f "$f" ]] || attest "$f" "$c"; done
  }
  # 配布物 $1 に、main の attest.yml が commit $2 の番号付けの組み立てに付けた証明を足す。残りの引数 <項目>=<値> で 1 つだけ違う証明にする
  attest() {
    local file="$1" commit="$2" repo=o/throwaway wf=attest.yml ref=refs/heads/main hosted=true name sha kv f
    name=$(basename "$file"); shift 2
    for kv in "$@"; do local "$kv"; done
    sha=$(sha256sum "$file" | cut -d' ' -f1); f="$state/attest/$sha.json"
    mkdir -p "$state/attest"; [[ -f "$f" ]] || echo '[]' >"$f"
    jq --arg repo "$repo" --arg id "https://github.com/$repo/.github/workflows/$wf@$ref" --arg ref "$ref" --argjson hosted "$hosted" --arg type "$ORIGIN_PREDICATE" \
      --arg title "number $commit" --arg name "$name" --arg sha "$sha" \
      '. += [{repo: $repo, identity: $id, ref: $ref, hosted: $hosted, statement: {predicateType: $type, predicate: {number_run_title: $title}, subject: [{name: $name, digest: {sha256: $sha}}]}}]' "$f" >"$f.new" && mv "$f.new" "$f"
  }
  # 公開リリース v<n>（ラベルの行つき）
  mkpublic() {
    local pre=true
    [[ "$2" != *official* ]] || pre=false
    jq -n --arg tag "v$1" --arg body "ashiato-labels: $2" --argjson pre "$pre" '{tagName: $tag, isDraft: false, isPrerelease: $pre, body: $body, assets: []}' >"$state/rel/v$1.json"
  }
  # 4 つの配布物を持つ公開リリース v<n>（<公開 0|1>。ラベルの行は <labels>。official を持てば通常のリリース）
  mkrelease() {
    local n="$1" labels="$2" public="${3:-1}" pre=true f body="ashiato-labels:${2:+ $2}"
    [[ "$labels" != *official* ]] || pre=false
    jq -n --arg tag "v$n" --arg body "$body" --argjson draft "$([[ "$public" == 1 ]] && echo false || echo true)" --argjson pre "$pre" \
      --argjson assets "$(public_names "$n" | jq -R '{name: .}' | jq -s '.')" \
      '{tagName: $tag, isDraft: $draft, isPrerelease: $pre, body: $body, assets: $assets}' >"$state/rel/v$n.json"
    mkdir -p "$state/assets/v$n"
    while IFS= read -r f; do
      case "$f" in
        ashiato-server-*-windows-x86_64.zip) cp "$server_zip_fixture" "$state/assets/v$n/$f" ;;
        ashiato-collector-windows-*-x86_64.zip) cp "$collector_zip_fixture" "$state/assets/v$n/$f" ;;
        *.apk) printf 'release-key-apk %s\n' "$n" >"$state/assets/v$n/$f" ;;
        *) printf '%s\n' "$n" >"$state/assets/v$n/$f" ;;
      esac
    done < <(public_names "$n")
  }
  record_tag() { git -C "$d" tag "v$1" "$2"; git -C "$d" push -q origin "refs/tags/v$1"; }
  # 説明に ashiato-label: <ラベル> を持つ注釈つきの記録のタグ
  record_tag_annotated() { git -C "$d" tag -a -m "ashiato-label: $3 2026-12-01T00:00:00Z" "v$1" "$2"; git -C "$d" push -q origin "refs/tags/v$1"; }
  # 配布元の守り（偽の gh の api の答え）。規則はどれもそろっている
  good_guards() {
    local o="$state/api" repo=o/throwaway
    rm -rf "$o"; mkdir -p "$o"
    key() { printf '%s' "$1" | tr '/?=&' '____'; }
    echo '[{"id":1,"target":"tag","enforcement":"active"},{"id":2,"target":"tag","enforcement":"active"}]' >"$o/$(key "repos/$repo/rulesets?per_page=100")"
    echo '{"id":1,"target":"tag","enforcement":"active","conditions":{"ref_name":{"include":["refs/tags/v*"],"exclude":[]}},"rules":[{"type":"deletion"},{"type":"non_fast_forward"},{"type":"creation"}]}' >"$o/$(key "repos/$repo/rulesets/1")"
    echo '{"id":2,"target":"tag","enforcement":"active","conditions":{"ref_name":{"include":["refs/tags/build-*"],"exclude":[]}},"rules":[{"type":"deletion"},{"type":"non_fast_forward"},{"type":"creation"}]}' >"$o/$(key "repos/$repo/rulesets/2")"
    echo '{"branch_policies":[{"type":"branch","name":"main"}]}' >"$o/$(key "repos/$repo/environments/release/deployment-branch-policies")"
    echo '{"branch_policies":[{"type":"branch","name":"main"}]}' >"$o/$(key "repos/$repo/environments/nightly/deployment-branch-policies")"
    echo '{"branch_policies":[{"type":"branch","name":"main"}]}' >"$o/$(key "repos/$repo/environments/number/deployment-branch-policies")"
    echo '{"protection_rules":[{"type":"required_reviewers","reviewers":[{"type":"User","reviewer":{"login":"o"}}]}],"can_admins_bypass":false}' >"$o/$(key "repos/$repo/environments/release")"
  }
  reset_world() {
    rm -rf "$state/rel" "$state/assets" "$state/attest"; mkdir -p "$state/rel" "$state/assets"
    # 使い捨ての鍵の照合番号（枝を行き来すると消えるので毎回置く）
    printf '%s\n' "$official_cert" >"$cert_file"
    for t in $(git -C "$bare" tag --list 'v[0-9]*'); do git -C "$bare" tag -d "$t" >/dev/null; git -C "$d" tag -d "$t" >/dev/null 2>&1 || true; done
    : >"$calls"; : >"$pushes"; : >"$stubs"; : >"$repos"
    good_guards
  }
  # 偽の gh の下で、変数を開けて判定を走らせる（$@ は label.sh への引数）
  run_plan() { env -u GITHUB_STEP_SUMMARY GITHUB_REPOSITORY=o/throwaway PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN=1 ASHIATO_NOW="$now_s" "$ls" "$@" 2>&1; }
  # 配布元へ書く要求（gh の作る・変える・消す・置く・API の書き、git の push）が無い
  no_writes() {
    ! grep -Eq '^release (create|edit|upload|delete)|^api |POST|PATCH|DELETE|^variable |^secret ' "$calls" || { cat "$calls"; return 1; }
    [[ ! -s "$pushes" ]] || { cat "$pushes"; return 1; }
  }
  expect_fail() { # <出力に含む語> -- label.sh への引数…
    local word="$1"; shift 2
    if out=$(run_plan "$@"); then echo "$out"; return 1; fi
    grep -q -- "$word" <<<"$out" || { echo "$out"; return 1; }
  }

  local c5 c3 c7 c6
  # 番号の付かない、番号より前の commit（番号の順の場面が使う）
  git -C "$d" commit -q --allow-empty -m 'before numbers'
  c3=$(mknum 0.2.3); c5=$(mknum 0.2.5); c6=$(mknum 0.2.6); c7=$(mknum 0.2.7)

  # 署名していない APK の実物（aapt2 で作る最小の APK。識別子は dev.ashiato.collector）と、使い捨ての正式な鍵
  local aapt2 android_jar signer official_cert official_b64 store_pw=self-test-password
  aapt2=$(android_tool aapt2) || { echo "aapt2 が無い"; return 1; }
  android_jar=$(ls -d "${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"/platforms/*/android.jar 2>/dev/null | sort -V | tail -n1)
  [[ -f "$android_jar" ]] || { echo "android.jar が無い"; return 1; }
  cat >"$work/AndroidManifest.xml" <<'EOF'
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="dev.ashiato.collector"><application/></manifest>
EOF
  "$aapt2" link -o "$unsigned_fixture" --manifest "$work/AndroidManifest.xml" -I "$android_jar" >/dev/null || { echo "最小の APK を作れない"; return 1; }
  signer=$(android_tool apksigner) || { echo "apksigner が無い"; return 1; }
  printf '%s\n' "$store_pw" | "$ROOT/tools/release/make-key.sh" official "$work/official.jks" >/dev/null || return 1
  official_b64=$(base64 -w0 "$work/official.jks")
  official_cert=$(keytool -J-Duser.language=en -J-Duser.country=US -list -v -keystore "$work/official.jks" -storepass "$store_pw" 2>/dev/null \
    | sed -n 's/^\s*SHA256: //p' | tr -d ':' | tr 'A-F' 'a-f' | awk -v n=1 'NR<=n')
  [[ -n "$official_cert" ]] || { echo "使い捨ての鍵の指紋を読めない"; return 1; }
  local cert_file="$d/tools/release/official-cert.sha256"

  # 承認の後を、label.yml の job の順（apply → record → publish）に走らせる（$@ は <ラベル> <番号>）。偽の配布元は o/throwaway。
  # 段ごとに、その job が持つ物だけを渡す: 署名の鍵は apply、デプロイ鍵は record だけ。前の段が落ちれば次は走らない
  local gh_output="$work/gh-output"
  run_apply() { run_sign "$@" && run_record "$@" && run_publish "$@"; }
  run_record() {
    env PATH="$fake:$PATH" GITHUB_REPOSITORY=o/throwaway ASHIATO_NOW="$now_s" ASHIATO_TAG_KEY="$(cat "$work/deploy")" \
      "$d/tools/release/number.sh" tag v "$2" "$(sed -n 's/^commit=//p' "$gh_output")" "$1" 2>&1
  }
  run_publish() {
    env -u GITHUB_STEP_SUMMARY -u GITHUB_REPOSITORY PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN="${PUBLISH_OPEN:-1}" ASHIATO_NOW="$now_s" \
      ASHIATO_LABEL_COMMIT="${PUBLISH_COMMIT-$(sed -n 's/^commit=//p' "$gh_output")}" ASHIATO_LABEL_PLACED="${PUBLISH_PLACED-$(sed -n 's/^placed=//p' "$gh_output")}" \
      "$ls" --repo o/throwaway publish "$@" 2>&1
  }
  # apply の段。鍵を渡す（照合番号は環境変数でなくファイルから読む）
  run_sign() {
    : >"$gh_output"
    env -u GITHUB_STEP_SUMMARY -u GITHUB_REPOSITORY GITHUB_OUTPUT="$gh_output" PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN=1 ASHIATO_NOW="$now_s" \
      ASHIATO_LABEL_KEY="${LABEL_TEST_LABEL_KEY-$(cat "$label_private")}" \
      ASHIATO_SIGNING_KEYSTORE_B64="${LABEL_TEST_KEYSTORE_B64-$official_b64}" ASHIATO_SIGNING_STORE_PASSWORD="$store_pw" \
      ASHIATO_SIGNING_KEY_ALIAS=ashiato-official ASHIATO_SIGNING_KEY_PASSWORD="$store_pw" "$ls" --repo o/throwaway apply "$@" 2>&1
  }
  # 配布元へ書く要求（リリースの作成・変更・配布物・削除、git の push）が無い
  no_remote_writes() {
    ! grep -Eq '^release (create|edit|upload|delete)' "$calls" || { cat "$calls"; return 1; }
    [[ ! -s "$pushes" ]] || { cat "$pushes"; return 1; }
  }
  # 公開リリース v<n> の説明文の行と、フィールド
  label_line() { jq -r '.body' "$state/rel/v$1.json" | grep '^ashiato-labels:' || true; }
  rel_field() { jq -r "$2" "$state/rel/v$1.json"; }
  sha_of() { sha256sum "$1" | cut -d' ' -f1; }
  called() { grep -q -- "$1" "$stubs"; }

  echo "== Scenario: 下書きに配布物が欠けた番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c5"
  jq '.assets |= map(select(.name | startswith("ashiato-collector-windows-") | not))' "$state/rel/build-0.2.5.json" >"$state/r.new" && mv "$state/r.new" "$state/rel/build-0.2.5.json"
  expect_fail 'ashiato-collector-windows-0.2.5-build-x86_64.zip' -- plan move official 0.2.5 || return 1
  no_writes || return 1

  echo "== Scenario: 下書きの説明文の commit とタグの commit が違う番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c3"
  expect_fail '説明文' -- plan move beta 0.2.5 || return 1
  no_writes || return 1

  echo "== Scenario: 番号の無い番号にはラベルを付けない"
  reset_world
  expect_fail '番号が無い' -- plan move official 0.2.9 || return 1
  no_writes || return 1

  echo "== Scenario: main の祖先でない commit の番号にはラベルを付けない"
  reset_world
  git -C "$d" checkout -q -b side; echo s >"$d/side"; git -C "$d" add -A; git -C "$d" commit -q -m side
  local cside; cside=$(git -C "$d" rev-parse HEAD)
  git -C "$d" tag build-0.2.4 "$cside"; git -C "$d" push -q origin refs/tags/build-0.2.4
  git -C "$d" checkout -q main
  mkdraft 0.2.4 "$cside"
  : >"$pushes"
  expect_fail 'main の祖先でない' -- plan move official 0.2.4 || return 1
  no_writes || return 1

  echo "== Scenario: 浅い木では、ラベルの判定は通らない"
  reset_world; mkdraft 0.2.5 "$c5"
  local shallow="$work/shallow"
  git clone -q --depth 1 "file://$bare" "$shallow" 2>/dev/null
  mkdir -p "$shallow/tools/release"; cp "$ls" "$shallow/tools/release/"
  [[ "$(git -C "$shallow" rev-parse --is-shallow-repository)" == true ]] || { echo "浅い木にならなかった"; return 1; }
  git -C "$shallow" remote set-url origin https://github.com/o/throwaway.git
  git -C "$shallow" config "url.file://$bare.insteadOf" https://github.com/o/throwaway.git
  if out=$(env -u GITHUB_STEP_SUMMARY GITHUB_REPOSITORY=o/throwaway PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN=1 "$shallow/tools/release/label.sh" plan move official 0.2.5 2>&1); then echo "$out"; return 1; fi
  grep -q '履歴が浅い' <<<"$out" || { echo "$out"; return 1; }
  no_writes || return 1

  echo "== Scenario: 変数が開いていなければ、ラベルの操作は何も書かない"
  reset_world; mkdraft 0.2.5 "$c5"
  if out=$(PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" env -u ASHIATO_LABELS_OPEN -u GITHUB_STEP_SUMMARY "$ls" plan move beta 0.2.5 2>&1); then echo "$out"; return 1; fi
  grep -q '開いていない' <<<"$out" || { echo "$out"; return 1; }
  no_writes || return 1

  echo "== Scenario: 判定の要約は、ラベルと今の番号と次の番号と効いている例外を出す"
  reset_world; mkdraft 0.2.5 "$c5"; mkpublic 0.2.3 official
  out=$(run_plan plan move official 0.2.5) || { echo "$out"; return 1; }
  for w in official 0.2.3 0.2.5 GHSA-test-aaaa-bbbb 2027-01-15; do grep -q -- "$w" <<<"$out" || { echo "要約に $w が無い"; echo "$out"; return 1; }; done
  # 例外の表の行のうち、この番号の検査で効いた行だけを出す（R10）
  ! grep -q -- 'GHSA-test-cccc-dddd' <<<"$out" || { echo "この番号に当たらない例外を要約に出した"; echo "$out"; return 1; }
  # 判定が見るのは、その番号の commit で呼ぶ 3 つの検査と、取り寄せた配布物の検査
  grep -q "check-released-migrations.sh --candidate $c5" "$stubs" && grep -q "check-contract-version.sh --candidate $c5" "$stubs" \
    && grep -q 'check-vulns.sh --number 0.2.5 --artifacts' "$stubs" \
    && grep -q 'check-artifacts.sh .* --allow-debug-key --expect-version 0.2.5 --asset-version 0.2.5-build' "$stubs" || { cat "$stubs"; return 1; }

  echo "== Scenario: 判定の要約は、前の番号へ戻すことと今と次の番号を示す"
  reset_world; mkdraft 0.2.3 "$c3"; mkpublic 0.2.5 official; mkpublic 0.2.3 ""
  out=$(run_plan plan move official 0.2.3) || { echo "$out"; return 1; }
  grep -q '前の番号へ戻す' <<<"$out" && grep -q 0.2.5 <<<"$out" && grep -q 0.2.3 <<<"$out" || { echo "$out"; return 1; }

  echo "== Scenario: 判定の要約は、ベータ版のラベルも動くことを示す"
  reset_world; mkdraft 0.2.7 "$c7"; mkpublic 0.2.5 beta; mkpublic 0.2.3 official
  out=$(run_plan plan move official 0.2.7) || { echo "$out"; return 1; }
  grep -q 'ベータ版のラベルも 0.2.7 へ動く' <<<"$out" || { echo "$out"; return 1; }

  echo "== Scenario: 判定の要約は、GITHUB_STEP_SUMMARY があればそのファイルへ書く"
  reset_world; mkdraft 0.2.5 "$c5"
  local gss="$work/step-summary"; : >"$gss"
  out=$(GITHUB_STEP_SUMMARY="$gss" GITHUB_REPOSITORY=o/throwaway PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN=1 ASHIATO_NOW="$now_s" "$ls" plan move official 0.2.5 2>&1) || { echo "$out"; return 1; }
  grep -q 'GHSA-test-aaaa-bbbb' "$gss" || { echo "要約がファイルへ行かなかった"; cat "$gss"; return 1; }
  ! grep -q 'GHSA-test-aaaa-bbbb' <<<"$out" || { echo "要約が標準出力にも出た"; return 1; }

  echo "== Scenario: 判定の手順は、配布元へ書く要求を出さない"
  reset_world; mkdraft 0.2.5 "$c5"; mkpublic 0.2.3 official
  run_plan plan move official 0.2.5 >/dev/null || return 1
  grep -q '^release download build-0.2.5' "$calls" || { echo "取り寄せの要求が無い"; cat "$calls"; return 1; }
  no_writes || return 1

  echo "== Scenario: ベータ版を経ずに正式版のラベルを付けられる"
  reset_world; mkdraft 0.2.5 "$c5"
  out=$(run_plan plan move official 0.2.5) || { echo "$out"; return 1; }
  ! grep -q 'ベータ版のラベルも' <<<"$out" || { echo "$out"; return 1; }

  echo "== Scenario: 消した番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c5" "$(ago '92 days')" 1 0
  expect_fail '消した番号' -- plan move beta 0.2.5 || return 1
  no_writes || return 1
  ! grep -q '^release download' "$calls" || { cat "$calls"; return 1; }

  echo "== Scenario: ラベルの無い 90 日を過ぎた番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c5" "$(ago '90 days - 12 hours')"
  expect_fail '90 日を過ぎた' -- plan move beta 0.2.5 || return 1
  no_writes || return 1
  ! grep -q '^release download' "$calls" || { cat "$calls"; return 1; }

  echo "== 90 日を過ぎていない（89 日と 12 時間前の）番号にはラベルを付けられる"
  reset_world; mkdraft 0.2.5 "$c5" "$(ago '89 days - 12 hours')"
  out=$(run_plan plan move beta 0.2.5) || { echo "$out"; return 1; }

  echo "== Scenario: 作った日時の行の無い下書きの番号には、記録のタグが無ければラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c5" none
  expect_fail 'ashiato-built-at:）が無く' -- plan move official 0.2.5 || return 1
  no_writes || return 1
  ! grep -q '^release download' "$calls" || { cat "$calls"; return 1; }
  # 記録のタグのある番号は消されないので、行が無くても断らない
  reset_world; mkdraft 0.2.5 "$c5" none; record_tag 0.2.5 "$c5"
  : >"$pushes"
  out=$(run_plan plan move official 0.2.5) || { echo "$out"; return 1; }

  echo "== Scenario: 記録のタグのある番号には、90 日を過ぎても正式版のラベルを戻せる"
  reset_world; mkdraft 0.2.5 "$c5" "$(ago '120 days')"; record_tag 0.2.5 "$c5"; mkpublic 0.2.7 official
  : >"$pushes"
  out=$(run_plan plan move official 0.2.5) || { echo "$out"; return 1; }
  grep -q '前の番号へ戻す' <<<"$out" || { echo "$out"; return 1; }
  no_writes || return 1

  echo "== 検査が落ちた番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c5"
  local s
  for s in tools/release/check-artifacts.sh tools/check-released-migrations.sh tools/check-contract-version.sh tools/check-vulns.sh; do
    if out=$(LABEL_FAKE_FAIL="$s" run_plan plan move official 0.2.5); then echo "$s が落ちても通った"; return 1; fi
    no_writes || return 1
  done

  # ---- 配布物の出どころの証明と、正式な証明書の照合番号 ----
  # 下書きの 1 つ（$1 = 名前の一部）の証明を消し、<項目>=<値> だけが違う証明に置き換える（項目が無ければ証明なし）
  replace_attest() {
    local file; file=$(ls "$state/assets/build-0.2.5"/*"$1"); shift
    rm -f "$state/attest/$(sha_of "$file").json"
    if [[ $# -gt 0 ]]; then attest "$file" "${attest_commit:-$c5}" "$@"; fi
  }
  # 判定も承認の後の段も落ち、署名の手順も配布元へ書く要求も出ない（$1 = 出力に含む語）
  refuses() {
    local word="$1" kind
    for kind in plan apply; do
      : >"$pushes"; : >"$calls"; : >"$stubs"
      if [[ "$kind" == plan ]]; then
        if out=$(run_plan plan move beta 0.2.5); then echo "$out"; echo "判定が通した: $case_name"; return 1; fi
      elif out=$(run_apply beta 0.2.5); then echo "$out"; echo "承認の後の段が通した: $case_name"; return 1; fi
      grep -q -- "$word" <<<"$out" || { echo "$out"; echo "断った理由が違う（$kind）: $case_name"; return 1; }
      ! called 'sign-apk.sh' || { echo "署名の手順を呼んだ: $case_name"; return 1; }
      no_remote_writes || return 1
    done
  }
  local case_name asset attest_commit
  echo "== Scenario: 出どころの証明が無い・中身・workflow・枝・リポジトリ・runner・commit・名前が違う配布物には、署名も公開もしない"
  for asset in linux-x86_64.tar.gz windows-x86_64.zip collector-windows-0.2.5-build-x86_64.zip collector-0.2.5-build.apk unsigned.apk; do
    case_name="$asset の証明が無い"; reset_world; mkdraft 0.2.5 "$c5"; replace_attest "$asset"; refuses '証明が無い' || return 1
    case_name="$asset の中身が 1 バイト違う"; reset_world; mkdraft 0.2.5 "$c5"; printf x >>"$(ls "$state/assets/build-0.2.5"/*"$asset")"; refuses '証明が無い' || return 1
  done
  for case_name in wf=number.yml wf=evil.yml ref=refs/heads/h3/x ref=refs/tags/main repo=o/other hosted=false; do
    reset_world; mkdraft 0.2.5 "$c5"; replace_attest windows-x86_64.zip "$case_name"; refuses '証明が無い' || return 1
  done
  case_name="別の commit の組み立て"; reset_world; mkdraft 0.2.5 "$c5"; attest_commit=$c3 replace_attest windows-x86_64.zip wf=attest.yml; refuses 'の組み立ての物でない' || return 1
  case_name="別の名前の配布物"; reset_world; mkdraft 0.2.5 "$c5"; replace_attest windows-x86_64.zip name=ashiato-server-0.2.3-build-windows-x86_64.zip; refuses 'の組み立ての物でない' || return 1

  echo "== Scenario: 判定の後に差し替えた下書きの配布物には、署名しない"
  # 取り寄せの 2 回目（承認の後の段が署名に使う物）だけ中身が変わる配布元
  reset_world; mkdraft 0.2.5 "$c5"; : >"$pushes"; : >"$calls"; : >"$stubs"
  if out=$(LABEL_FAKE_SWAP_SECOND_DOWNLOAD=1 run_apply beta 0.2.5); then echo "$out"; return 1; fi
  grep -q '証明が無い' <<<"$out" && [[ "$(grep -c '^release download build-0.2.5' "$calls")" == 2 ]] || { echo "$out"; cat "$calls"; return 1; }
  ! called 'sign-apk.sh' || { cat "$stubs"; return 1; }
  no_remote_writes || return 1

  echo "== Scenario: 前の回が公開リリースの下書きに置いた配布物も、出どころを照らしてから使う"
  reset_world; mkdraft 0.2.5 "$c5"; mkrelease 0.2.5 "" 0; printf x >>"$state/assets/v0.2.5/ashiato-server-0.2.5-build-windows-x86_64.zip"
  : >"$pushes"; : >"$calls"
  if out=$(run_apply beta 0.2.5); then echo "$out"; return 1; fi
  grep -q '証明が無い' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1

  echo "== Scenario: 公開リリースの下書きに決めた名前でない配布物があれば、署名も公開もしない"
  reset_world; mkdraft 0.2.5 "$c5"; mkrelease 0.2.5 "" 0; printf x >"$state/assets/v0.2.5/extra.exe"
  jq '.assets += [{name: "extra.exe"}]' "$state/rel/v0.2.5.json" >"$state/r.new" && mv "$state/r.new" "$state/rel/v0.2.5.json"
  : >"$pushes"; : >"$calls"; : >"$stubs"
  if out=$(run_apply beta 0.2.5); then echo "$out"; return 1; fi
  grep -q '決めた名前でない配布物がある: extra.exe' <<<"$out" || { echo "$out"; return 1; }
  ! called 'label-key.sh\|sign-apk.sh' && no_remote_writes || return 1

  echo "== Scenario: 公開リリースの下書きに置いてある署名ファイルが通らなければ、公開しない"
  reset_world; mkdraft 0.2.5 "$c5"; mkrelease 0.2.5 "" 0; cp "$state/assets/build-0.2.5/ashiato-server-0.2.5-build-linux-x86_64.tar.gz" "$state/assets/v0.2.5/"
  local placed_sig stranger; placed_sig="$(label_signature_name 0.2.5)"; printf 'garbage\n' >"$state/assets/v0.2.5/$placed_sig"
  jq --arg n "$placed_sig" '.assets += [{name: $n}]' "$state/rel/v0.2.5.json" >"$state/r.new" && mv "$state/r.new" "$state/rel/v0.2.5.json"
  : >"$pushes"; : >"$calls"
  if out=$(run_apply beta 0.2.5); then echo "$out"; return 1; fi
  grep -q '番号 0.2.5 の物として通らない' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1
  # 番号と commit の行は正しく、知らない鍵で署名した物。次に、正しい鍵で別の番号に署名した物
  stranger="$("$ROOT/tools/release/label-key.sh" test "$work/stranger-key")"
  for case_name in stranger number; do
    if [[ "$case_name" == stranger ]]; then f="$stranger"; n=0.2.5; else f="$label_private"; n=0.2.4; fi
    f="$(cd "$work" && "$ROOT/tools/release/label-key.sh" sign "$f" "$n" "$c5" "$state/assets/build-0.2.5/ashiato-server-0.2.5-build-windows-x86_64.zip" "$state/assets/build-0.2.5/ashiato-collector-windows-0.2.5-build-x86_64.zip")" || return 1
    mv "$f" "$state/assets/v0.2.5/$placed_sig"
    : >"$pushes"; : >"$calls"
    if out=$(run_apply beta 0.2.5); then echo "$case_name: $out"; return 1; fi
    grep -q '番号 0.2.5 の物として通らない' <<<"$out" || { echo "$case_name: $out"; return 1; }
    no_remote_writes || return 1
  done

  echo "== Scenario: 置いた後に公開リリースの下書きの中身が変われば、公開しない"
  reset_world; mkdraft 0.2.5 "$c5"; : >"$calls"
  for case_name in content extra; do
    reset_world; mkdraft 0.2.5 "$c5"; : >"$calls"
    if out=$(LABEL_FAKE_SWAP_PLACED="$case_name" run_apply beta 0.2.5); then echo "$out"; return 1; fi
    if [[ "$case_name" == content ]]; then f='照らした物と違う。公開しない'; else f='決めた物と違う。公開しない'; fi
    grep -q "$f" <<<"$out" || { echo "$out"; return 1; }
    ! grep -q -- '--draft=false' "$calls" && [[ "$(rel_field 0.2.5 .isDraft)" == true ]] || return 1
    git -C "$d" push -q origin :refs/tags/v0.2.5; git -C "$d" tag -d v0.2.5 >/dev/null
  done

  echo "== Scenario: 承認の後の段だけでは、記録のタグも公開もラベルの行もできない"
  reset_world; mkdraft 0.2.5 "$c5"
  out=$(run_sign beta 0.2.5) || { echo "$out"; return 1; }
  [[ ! -s "$pushes" && "$(rel_field 0.2.5 .isDraft)" == true && "$(label_line 0.2.5)" == "ashiato-labels:" ]] || { cat "$pushes"; return 1; }
  ! grep -q '^release edit' "$calls" || { cat "$calls"; return 1; }

  echo "== Scenario: 記録のタグが無い・別の commit を指すなら、公開しない"
  local placed_ok commit_ok
  placed_ok=$(sed -n 's/^placed=//p' "$gh_output"); commit_ok=$(sed -n 's/^commit=//p' "$gh_output")
  publish_refuses() { # <出力に含む語>。公開もラベルの行も書かない
    : >"$calls"
    if out=$(run_publish beta 0.2.5); then echo "$out"; echo "公開の段が通した: $1"; return 1; fi
    grep -q -- "$1" <<<"$out" || { echo "$out"; return 1; }
    ! grep -q '^release edit' "$calls" && [[ "$(rel_field 0.2.5 .isDraft)" == true ]] || { cat "$calls"; return 1; }
  }
  publish_refuses '記録のタグ v0.2.5 が無いか' || return 1
  record_tag 0.2.5 "$c3"; publish_refuses '記録のタグ v0.2.5 が無いか' || return 1
  git -C "$d" push -q origin :refs/tags/v0.2.5; git -C "$d" tag -d v0.2.5 >/dev/null
  run_record beta 0.2.5 >/dev/null || return 1

  echo "== Scenario: 公開の段は、変数・守り・承認の後の段が渡した物を見直してから書く"
  PUBLISH_OPEN=0 publish_refuses '開いていない' || return 1
  PUBLISH_COMMIT='' publish_refuses 'commit が無いか' || return 1
  PUBLISH_COMMIT="$c3" publish_refuses '承認した commit' || return 1
  PUBLISH_PLACED='' publish_refuses '一覧が無いか' || return 1
  PUBLISH_PLACED="${placed_ok% *}" publish_refuses '一覧が無いか' || return 1
  PUBLISH_PLACED="$(tr ' ' '\n' <<<"$placed_ok" | sed '1s/^.\{64\}/'"$(printf '%064d' 0)"'/' | paste -sd' ')" publish_refuses '照らした物と違う' || return 1
  f="$state/api/$(printf '%s' 'repos/o/throwaway/rulesets/1' | tr '/?=&' '____')"; mv "$f" "$work/ruleset-away"
  publish_refuses '守りの確かめに落ちた: rules' || return 1
  mv "$work/ruleset-away" "$f"
  # 承認の後に、番号の検査が落ちるようになった（後から出た脆弱性など）
  LABEL_FAKE_FAIL=tools/check-vulns.sh publish_refuses '偽の検査が落ちた' || return 1

  echo "== Scenario: 記録のタグの後で止まった操作は、公開の段だけを走らせ直せる"
  # 2 回目の run。後から起こしたラベルの操作が終わっていれば、古い承認では書かない
  local runs_file
  runs_file="$state/api/$(printf '%s' 'repos/o/throwaway/actions/workflows/label.yml/runs?per_page=100' | tr '/?=&' '____')"
  export GITHUB_RUN_ATTEMPT=2 GITHUB_RUN_NUMBER=7
  publish_refuses '一覧を読めない' || return 1
  echo '{"workflow_runs":[{"run_number":8,"status":"completed"},{"run_number":7,"status":"in_progress"}]}' >"$runs_file"
  publish_refuses '古い承認では書かない' || return 1
  echo '{"workflow_runs":[{"run_number":8,"status":"queued","run_attempt":2},{"run_number":7,"status":"in_progress"}]}' >"$runs_file"
  publish_refuses '古い承認では書かない' || return 1
  if out=$(run_sign beta 0.2.5); then echo "$out"; echo "古い承認の走らせ直しで署名の段が通った"; return 1; fi
  grep -q '古い承認では書かない' <<<"$out" || { echo "$out"; return 1; }
  printf 'commit=%s\nplaced=%s\n' "$commit_ok" "$placed_ok" >"$gh_output"
  echo '{"workflow_runs":[{"run_number":8,"status":"queued"},{"run_number":7,"status":"in_progress"},{"run_number":6,"status":"completed"}]}' >"$runs_file"
  : >"$pushes"
  out=$(run_publish beta 0.2.5) || { echo "$out"; return 1; }
  unset GITHUB_RUN_ATTEMPT GITHUB_RUN_NUMBER
  [[ ! -s "$pushes" && "$(rel_field 0.2.5 .isDraft)" == false && "$(label_line 0.2.5)" == "ashiato-labels: beta" ]] || { cat "$calls"; return 1; }

  echo "== Scenario: 承認の後の段と公開の段は、書く途中のどこで止まっても、やり直すと同じ所に着く"
  local stop
  for stop in '^release create' '^release upload .*\.zip' '^release upload .*\.sig' \
      '^release edit v0.2.6 --draft=false' '^release edit v0.2.6 --notes' '^release edit v0.2.5 --notes' '^release edit v0.2.6 --prerelease=false'; do
    reset_world; mkdraft 0.2.6 "$c6"; mkrelease 0.2.5 "official beta"
    if [[ "$stop" == *edit* ]]; then
      run_sign official 0.2.6 >/dev/null && run_record official 0.2.6 >/dev/null || return 1
      if out=$(LABEL_FAKE_FAIL_CALL="$stop" run_publish official 0.2.6); then echo "$out"; echo "公開の段が止まらない: $stop"; return 1; fi
      # 止まった時も、前の番号のラベルは、次の番号に付くまで外れない
      [[ "$(label_line 0.2.5) $(label_line 0.2.6)" == *official* ]] || { echo "正式版のラベルがどこにも無い: $stop"; return 1; }
      out=$(run_publish official 0.2.6) || { echo "$out"; echo "やり直せない: $stop"; return 1; }
    else
      if out=$(LABEL_FAKE_FAIL_CALL="$stop" run_sign official 0.2.6); then echo "$out"; echo "承認の後の段が止まらない: $stop"; return 1; fi
      [[ -z "$(git -C "$bare" tag -l v0.2.6)" && "$(label_line 0.2.5)" == "ashiato-labels: official beta" ]] || { echo "$stop で止まったのに、印かラベルが動いた"; return 1; }
      out=$(run_apply official 0.2.6) || { echo "$out"; echo "やり直せない: $stop"; return 1; }
    fi
    [[ "$(label_line 0.2.6)" == "ashiato-labels: official beta" && "$(label_line 0.2.5)" == "ashiato-labels:" ]] || { label_line 0.2.6; label_line 0.2.5; return 1; }
    [[ "$(rel_field 0.2.6 .isDraft) $(rel_field 0.2.6 .isPrerelease) $(rel_field 0.2.6 '.assets | length')" == "false false 5" ]] || { cat "$state/rel/v0.2.6.json"; return 1; }
  done

  # 4 つのうち 1 つだけ置いて止まった下書き。足りない物だけを足す
  local kept
  reset_world; mkdraft 0.2.6 "$c6"; run_sign beta 0.2.6 >/dev/null || return 1
  kept=$(basename "$(ls "$state/assets/v0.2.6"/*.tar.gz)")
  find "$state/assets/v0.2.6" -type f ! -name "$kept" -delete
  jq --arg n "$kept" '.assets = [{name: $n}]' "$state/rel/v0.2.6.json" >"$work/partial.json"; mv "$work/partial.json" "$state/rel/v0.2.6.json"
  out=$(run_apply beta 0.2.6) || { echo "$out"; echo "一部だけ置いた下書きからやり直せない"; return 1; }
  [[ "$(label_line 0.2.6) $(rel_field 0.2.6 .isDraft) $(rel_field 0.2.6 '.assets | length')" == "ashiato-labels: beta false 5" ]] || { cat "$state/rel/v0.2.6.json"; return 1; }

  echo "== Scenario: 記録のタグができて公開できなかった番号を捨てても、次の番号にラベルを付けられる"
  reset_world; mkdraft 0.2.5 "$c5"; mkdraft 0.2.6 "$c6"
  run_sign beta 0.2.5 >/dev/null && run_record beta 0.2.5 >/dev/null || return 1
  # 落ちた依存の名前が run に出る。検査の文が run への命令の形でも、命令として読まれない形にして出す
  LABEL_FAKE_FAIL=tools/check-vulns.sh publish_refuses '^crates\.io foo 1\.0\.0 RUSTSEC-fake$' || return 1
  [[ "$(grep -c 'error' <<<"$out")" == 6 ]] || { echo "$out"; echo "検査の文が run に出ない"; return 1; }
  if grep -qE $'^[[:space:]]*::|##\\[|\r' <<<"$out"; then echo "$out"; echo "検査の文が run への命令として読まれる"; return 1; fi
  out=$(run_plan plan move beta 0.2.6) || { echo "$out"; echo "捨てた番号の後の判定が通らない"; return 1; }
  grep -qx -- '- 今の番号: なし' <<<"$out" || { echo "$out"; echo "捨てた番号を今の番号に数えた"; return 1; }
  out=$(run_apply beta 0.2.6) && out=$(run_apply official 0.2.6) || { echo "$out"; return 1; }
  [[ "$(label_line 0.2.6)" == "ashiato-labels: official beta" && "$(rel_field 0.2.6 .isDraft)" == false ]] || return 1
  # 捨てた番号は、下書きのまま。記録のタグは残る
  [[ "$(label_line 0.2.5)" == "ashiato-labels:" && "$(rel_field 0.2.5 .isDraft)" == true && -n "$(git -C "$bare" tag -l v0.2.5)" ]] || return 1

  echo "== Scenario: 公開済みのリリースの配布物が、承認の後の段の後に変われば、ラベルを足さない"
  local placed_file
  for case_name in content extra missing; do
    reset_world; mkdraft 0.2.5 "$c5"
    run_apply beta 0.2.5 >/dev/null || return 1
    run_sign official 0.2.5 >/dev/null && run_record official 0.2.5 >/dev/null || return 1
    placed_file="$state/assets/v0.2.5/ashiato-server-0.2.5-build-linux-x86_64.tar.gz"
    case "$case_name" in content) printf x >>"$placed_file" ;; extra) printf x >"$state/assets/v0.2.5/extra.exe" ;; missing) rm "$placed_file" ;; esac
    : >"$calls"
    if out=$(run_publish official 0.2.5); then echo "$out"; echo "変わった配布物（$case_name）にラベルを足した"; return 1; fi
    grep -Eq '(照らした|決めた)物と違う。公開しない|に置いた ashiato-server-0.2.5-build-linux-x86_64.tar.gz が、照らした物と違う' <<<"$out" || { echo "$out"; return 1; }
    ! grep -q '^release edit' "$calls" && [[ "$(label_line 0.2.5)" == "ashiato-labels: beta" && "$(rel_field 0.2.5 .isDraft)" == false && "$(rel_field 0.2.5 .isPrerelease)" == true ]] || { cat "$calls"; return 1; }
  done

  echo "== Scenario: 照合番号のファイルが無い・空・形が違う・別の番号なら、署名も公開もしない"
  for case_name in missing empty bad other; do
    reset_world; mkdraft 0.2.5 "$c5"; : >"$pushes"; : >"$calls"; : >"$stubs"
    case "$case_name" in
      missing) rm -f "$cert_file" ;;
      empty) : >"$cert_file" ;;
      bad) printf '%s x\n' "$official_cert" >"$cert_file" ;;
      other) printf '%064d\n' 0 >"$cert_file" ;;
    esac
    # 正しい番号を環境変数で渡しても通らない
    if out=$(ASHIATO_EXPECT_CERT_SHA256="$official_cert" run_apply beta 0.2.5); then echo "$out"; echo "照合番号のファイルが $case_name なのに通した"; return 1; fi
    grep -Eq '照合番号のファイル|APK に署名できない' <<<"$out" || { echo "$out"; return 1; }
    # ファイルが読めないなら、署名の手順を呼ぶ前に止まる
    [[ "$case_name" == other ]] || ! called 'sign-apk.sh' || { echo "照合番号のファイルが $case_name なのに署名の手順を呼んだ"; return 1; }
    no_remote_writes || return 1
  done

  echo "== Scenario: main の祖先でも、main に直に並ばない commit の番号にはラベルを付けない"
  git -C "$d" checkout -q -b topic; echo t >"$d/topic"; git -C "$d" add topic; git -C "$d" commit -q -m topic
  local ctopic; ctopic=$(git -C "$d" rev-parse HEAD)
  git -C "$d" checkout -q main; git -C "$d" merge -q --no-ff -m 'merge topic' topic; git -C "$d" push -q origin main
  git -C "$d" tag build-0.2.8 "$ctopic"; git -C "$d" push -q origin refs/tags/build-0.2.8
  reset_world; mkdraft 0.2.8 "$ctopic"
  expect_fail '直に並ぶ commit でない' -- plan move beta 0.2.8 || return 1
  no_writes || return 1
  git -C "$d" tag -d build-0.2.8 >/dev/null; git -C "$d" push -q origin :refs/tags/build-0.2.8

  echo "== Scenario: 番号の順と main の commit の順が合わない番号にはラベルを付けない"
  # 小さい番号の印がどれも同じ commit に無い形にする（0.2.3 の 1 つ前の commit に置く）
  local before; before=$(git -C "$d" rev-parse "$c3^")
  git -C "$d" tag build-9.9.9 "$before"; git -C "$d" push -q origin refs/tags/build-9.9.9
  reset_world; mkdraft 9.9.9 "$before"
  expect_fail '順が合わない' -- plan move beta 9.9.9 || return 1
  no_writes || return 1
  # 間に別の番号の印を置いて、すぐ下の番号とは順が合うようにしても断る
  git -C "$d" tag build-9.9.8 "$(git -C "$d" rev-parse "$before^")"; git -C "$d" push -q origin refs/tags/build-9.9.8
  : >"$pushes"; : >"$calls"
  expect_fail '順が合わない' -- plan move beta 9.9.9 || return 1
  no_writes || return 1
  git -C "$d" tag -d build-9.9.9 build-9.9.8 >/dev/null; git -C "$d" push -q origin :refs/tags/build-9.9.9 :refs/tags/build-9.9.8

  # ---- 承認の後の段 apply（ST62 D1・D6・D7・D13・D17・D18）----
  local f n tagobj before
  reset_world; mkdraft 0.2.5 "$c5"
  out=$(run_apply beta 0.2.5) || { echo "$out"; return 1; }

  echo "== Scenario: 初めてのラベルで、署名ファイルを公開の前に置く"
  [[ "$(jq -r '.assets | map(.name) | map(select(endswith(".sig"))) | length' "$state/rel/v0.2.5.json")" == 1 ]] || { cat "$state/rel/v0.2.5.json"; return 1; }
  [[ -s "$state/assets/v0.2.5/ashiato-label-0.2.5-build.sig" ]] || return 1
  grep -q '^release upload v0.2.5 .*ashiato-label-0.2.5-build.sig' "$calls" || { cat "$calls"; return 1; }

  echo "== Scenario: 署名ファイルは、4 つの実行ファイルの SHA-256 と番号を持ち、公開鍵で通る"
  "$ROOT/tools/release/check-artifacts.sh" label-verify "$state/assets/v0.2.5/ashiato-label-0.2.5-build.sig" "$work/label-test-key.pub" \
    "$state/assets/build-0.2.5/ashiato-server-0.2.5-build-windows-x86_64.zip" \
    "$state/assets/build-0.2.5/ashiato-collector-windows-0.2.5-build-x86_64.zip" >/dev/null || return 1

  echo "== Scenario: 署名ファイルを置いても、配布物は下書きと同じファイルのまま"
  echo "== Scenario: 承認の後に、下書きの配布物を同じファイルのまま公開リリースへ置く"
  for f in ashiato-server-0.2.5-build-linux-x86_64.tar.gz ashiato-server-0.2.5-build-windows-x86_64.zip ashiato-collector-windows-0.2.5-build-x86_64.zip; do
    [[ "$(sha_of "$state/assets/v0.2.5/$f")" == "$(sha_of "$state/assets/build-0.2.5/$f")" ]] || { echo "$f が下書きと違う"; return 1; }
  done

  echo "== Scenario: ラベルの操作は、組み立ての命令を呼ばない"
  ! called '^BUILD ' || { cat "$stubs"; return 1; }
  [[ -f "$d/tools/release/build.sh" ]] || { echo "偽の build.sh が無い"; return 1; }

  echo "== Scenario: 初めてのラベルで、署名していない APK に正式な鍵の署名を足す"
  called 'tools/release/sign-apk.sh .*official' || { cat "$stubs"; return 1; }
  [[ "$(apk_cert_sha256 "$signer" "$state/assets/v0.2.5/ashiato-collector-0.2.5-build.apk")" == "$official_cert" ]] || { echo "署名の指紋が使い捨ての正式な鍵と違う"; return 1; }
  "$ROOT/tools/release/check-artifacts.sh" apk-same "$state/assets/v0.2.5/ashiato-collector-0.2.5-build.apk" "$state/assets/build-0.2.5/ashiato-collector-0.2.5-build-unsigned.apk" >/dev/null \
    || { echo "署名のファイル以外の中身が違う"; return 1; }

  echo "== Scenario: 公開リリースに debug の鍵の APK と署名していない APK を置かない"
  ! grep '^release upload' "$calls" | grep -- '-unsigned' >/dev/null || { cat "$calls"; return 1; }
  [[ "$(jq -r '.assets | map(.name) | map(select(endswith("-unsigned.apk"))) | length' "$state/rel/v0.2.5.json")" == 0 ]] || return 1
  ! grep -q '^debug-key-apk' "$state/assets/v0.2.5/ashiato-collector-0.2.5-build.apk" || { echo "debug の鍵の APK を置いた"; return 1; }

  echo "== Scenario: 正式版のラベルを持ったことの無い公開リリースは先行公開"
  [[ "$(rel_field 0.2.5 '.isPrerelease')" == true && "$(rel_field 0.2.5 '.isDraft')" == false ]] || { cat "$state/rel/v0.2.5.json"; return 1; }
  [[ "$(rel_field 0.2.5 '.assets | map(.name) | sort | join(",")')" == "$( { public_names 0.2.5; label_signature_name 0.2.5; } | sort | paste -sd, )" ]] || { cat "$state/rel/v0.2.5.json"; return 1; }
  [[ "$(label_line 0.2.5)" == "ashiato-labels: beta" ]] || { label_line 0.2.5; return 1; }

  echo "== Scenario: ラベルの操作のスクリプトは、渡したリポジトリにだけ要求を出す"
  [[ -s "$repos" && "$(sort -u "$repos")" == o/throwaway ]] || { sort -u "$repos"; return 1; }
  # 記録のタグの push も同じリポジトリへ出た（偽の ssh は o/throwaway だけを受ける）
  grep -qx 'refs/tags/v0.2.5' "$pushes" || { cat "$pushes"; return 1; }
  [[ "$(git -C "$d" config --get remote.origin.url)" == https://github.com/o/throwaway.git ]] || return 1

  echo "== Scenario: 初めてのラベルで、ラベルと日時を持つ注釈つきの記録のタグを打つ"
  [[ "$(git -C "$bare" cat-file -t refs/tags/v0.2.5)" == tag ]] || { echo "注釈つきでない"; return 1; }
  [[ "$(git -C "$bare" rev-parse 'refs/tags/v0.2.5^{commit}')" == "$c5" ]] || { echo "別の commit を指す"; return 1; }
  git -C "$bare" tag -l --format='%(contents)' v0.2.5 | grep '^ashiato-label: beta ' >/dev/null || { echo "説明が違う"; return 1; }

  # 2 つ目のラベル（ベータ版 → 正式版）
  tagobj=$(git -C "$bare" rev-parse refs/tags/v0.2.5)
  : >"$calls"; : >"$pushes"; : >"$stubs"
  out=$(run_apply official 0.2.5) || { echo "$out"; return 1; }

  echo "== 前の公開鍵を main から外した後も、番号の commit にその公開鍵があれば、置いてある署名ファイルは通る"
  mkdir -p "$work/rotated-key"; "$ROOT/tools/release/label-key.sh" test "$work/rotated-key" >/dev/null
  (work="$work/rotated"; ROOT="$d"; mkdir -p "$work"
    mv "$d/tools/release/label-keys/20261212.pub" "$work/away.pub"; trap 'mv "$work/away.pub" "$d/tools/release/label-keys/20261212.pub"' EXIT
    check_placed_signature "$state/assets/v0.2.5/$(label_signature_name 0.2.5)" 0.2.5 "$c5" "$d/../rotated-key/label-test-key.pub" \
      "$state/assets/v0.2.5/ashiato-server-0.2.5-build-windows-x86_64.zip" "$state/assets/v0.2.5/ashiato-collector-windows-0.2.5-build-x86_64.zip") || return 1
  echo "== Scenario: 2 つ目のラベルでは、署名ファイルを作り直さない"
  echo "== Scenario: 2 つ目のラベルでは署名し直さず、配布物を置き直さない"
  ! called 'sign-apk.sh' || { cat "$stubs"; return 1; }
  ! grep -Eq '^release (upload|delete)' "$calls" || { cat "$calls"; return 1; }

  echo "== Scenario: 2 つ目のラベルでは、記録のタグを打ち直さない"
  [[ "$(git -C "$bare" rev-parse refs/tags/v0.2.5)" == "$tagobj" ]] || { echo "タグが変わった"; return 1; }
  [[ ! -s "$pushes" ]] || { cat "$pushes"; return 1; }
  git -C "$bare" tag -l --format='%(contents)' v0.2.5 | grep '^ashiato-label: beta ' >/dev/null || { echo "説明が変わった"; return 1; }

  echo "== Scenario: 正式版のラベルを付けると、通常のリリースにする"
  grep -q '^release edit v0.2.5 --prerelease=false' "$calls" || { cat "$calls"; return 1; }
  [[ "$(rel_field 0.2.5 '.isPrerelease')" == false ]] || return 1

  echo "== Scenario: git の配布元が渡したリポジトリと違えば、ラベルの操作は何もしない"
  reset_world; mkdraft 0.2.6 "$c6"
  : >"$pushes"; : >"$calls"
  if out=$(env -u GITHUB_STEP_SUMMARY -u GITHUB_REPOSITORY PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN=1 ASHIATO_NOW="$now_s" \
    "$ls" --repo o/other apply beta 0.2.6 2>&1); then echo "$out"; return 1; fi
  grep -q 'git の配布元' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1
  if out=$(env -u GITHUB_STEP_SUMMARY GITHUB_REPOSITORY=o/other PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN=1 ASHIATO_NOW="$now_s" \
    "$ls" plan move beta 0.2.6 2>&1); then echo "$out"; return 1; fi
  grep -q 'git の配布元' <<<"$out" || { echo "$out"; return 1; }
  no_writes || return 1

  echo "== Scenario: ラベルを付けても、番号の下書きとタグは消さない"
  reset_world; mkdraft 0.2.5 "$c5"; mkdraft 0.2.6 "$c6"
  run_apply official 0.2.5 >/dev/null || return 1
  run_apply official 0.2.6 >/dev/null || return 1
  ! grep -Eq '^release delete|^release (edit|upload) build-' "$calls" || { cat "$calls"; return 1; }
  ! grep -q 'build-' "$pushes" || { cat "$pushes"; return 1; }
  [[ -f "$state/rel/build-0.2.5.json" && -f "$state/rel/build-0.2.6.json" ]] || return 1
  [[ -n "$(git -C "$bare" tag -l 'build-0.2.5')" && -n "$(git -C "$bare" tag -l 'build-0.2.6')" ]] || return 1

  echo "== Scenario: ラベルを別の番号へ動かした後も、前の番号の記録のタグは残り、検査が数える"
  [[ -n "$(git -C "$bare" tag -l v0.2.5)" ]] || { echo "v0.2.5 が消えた"; return 1; }
  printf 'select 2;\n' >"$d/migrations/202601010000_first.sql"
  git -C "$d" commit -q -am "change a released migration"
  if out=$("$d/tools/check-released-migrations.real.sh" 2>&1); then echo "$out"; echo "変えた移行を検査が通した"; return 1; fi
  grep -q 'v0.2.5' <<<"$out" || { echo "$out"; return 1; }
  git -C "$d" reset -q --hard HEAD~1

  echo "== Scenario: ラベルを動かすと、前の公開リリースの行から外し、先の行に足す"
  reset_world; mkdraft 0.2.6 "$c6"; mkrelease 0.2.5 official; mkrelease 0.2.6 beta
  run_apply official 0.2.6 >/dev/null || return 1
  [[ "$(label_line 0.2.5)" == "ashiato-labels:" ]] || { label_line 0.2.5; return 1; }
  [[ "$(label_line 0.2.6)" == "ashiato-labels: official beta" ]] || { label_line 0.2.6; return 1; }

  echo "== Scenario: 正式版のラベルが去った公開リリースは、通常のリリースのまま"
  ! grep -Eq '^release edit v0.2.5 .*--prerelease(=true| |$)' "$calls" || { cat "$calls"; return 1; }
  [[ "$(rel_field 0.2.5 '.isPrerelease')" == false ]] || return 1

  echo "== Scenario: 正式版のラベルを前の番号へ戻せる"
  reset_world; mkdraft 0.2.3 "$c3"; mkrelease 0.2.5 official; mkrelease 0.2.3 ""
  run_apply official 0.2.3 >/dev/null || return 1
  [[ "$(label_line 0.2.3)" == "ashiato-labels: official" && "$(label_line 0.2.5)" == "ashiato-labels:" ]] || { label_line 0.2.3; label_line 0.2.5; return 1; }

  echo "== Scenario: 正式版がベータ版を追い越すと、ベータ版のラベルも同じ番号へ動く"
  reset_world; mkdraft 0.2.7 "$c7"; mkrelease 0.2.5 beta; mkrelease 0.2.3 official
  run_apply official 0.2.7 >/dev/null || return 1
  [[ "$(label_line 0.2.7)" == "ashiato-labels: official beta" && "$(label_line 0.2.5)" == "ashiato-labels:" && "$(label_line 0.2.3)" == "ashiato-labels:" ]] \
    || { label_line 0.2.7; label_line 0.2.5; label_line 0.2.3; return 1; }

  echo "== Scenario: 正式版がベータ版より前なら、ベータ版のラベルは動かない"
  reset_world; mkdraft 0.2.5 "$c5"; mkrelease 0.2.7 beta; mkrelease 0.2.3 official
  run_apply official 0.2.5 >/dev/null || return 1
  [[ "$(label_line 0.2.7)" == "ashiato-labels: beta" ]] || { label_line 0.2.7; return 1; }

  echo "== Scenario: ベータ版のラベルが無ければ、正式版を動かしてもベータ版は付かない"
  reset_world; mkdraft 0.2.5 "$c5"; mkrelease 0.2.3 official
  run_apply official 0.2.5 >/dev/null || return 1
  [[ "$(label_line 0.2.5)" == "ashiato-labels: official" ]] || { label_line 0.2.5; return 1; }

  echo "== 前の番号の一覧を読めなければ、そこで止まり、外せていないことを示す"
  reset_world; mkdraft 0.2.6 "$c6"; mkrelease 0.2.5 beta; mkrelease 0.2.6 ""
  if out=$(LABEL_FAKE_LIST_FAIL_AFTER_NOTES=1 run_apply beta 0.2.6); then echo "$out"; return 1; fi
  grep -q '前の番号から外せていない' <<<"$out" || { echo "$out"; return 1; }
  ! grep -q '^release edit v0.2.5' "$calls" || { cat "$calls"; return 1; }

  echo "== Scenario: 署名ファイルを置く前に落ちた番号は、走らせ直すと署名ファイルだけを足す"
  echo "== Scenario: 書く途中で落ちた後に走らせ直すと、足りない所だけを足す"
  reset_world; mkdraft 0.2.5 "$c5"; mkrelease 0.2.5 "" 0; record_tag_annotated 0.2.5 "$c5" beta
  : >"$pushes"; : >"$calls"
  run_apply beta 0.2.5 >/dev/null || return 1
  ! grep -Eq '^release (create|delete)' "$calls" || { cat "$calls"; return 1; }
  [[ "$(grep -c '^release upload' "$calls")" == 1 ]] || { cat "$calls"; return 1; }
  grep -Eq '^release upload v0\.2\.5 .*/ashiato-label-0\.2\.5-build\.sig$' "$calls" || { cat "$calls"; return 1; }
  grep -q '^release upload .*ashiato-label-0.2.5-build.sig' "$calls" || { cat "$calls"; return 1; }
  [[ ! -s "$pushes" ]] || { cat "$pushes"; return 1; }
  grep -q '^release edit v0.2.5 --draft=false' "$calls" && grep -q '^release edit v0.2.5 --notes' "$calls" || { cat "$calls"; return 1; }
  [[ "$(rel_field 0.2.5 '.isDraft')" == false && "$(label_line 0.2.5)" == "ashiato-labels: beta" ]] || return 1

  echo "== Scenario: 記録のタグが別の commit を指していれば、何も書かずに止まる"
  reset_world; mkdraft 0.2.5 "$c5"; record_tag_annotated 0.2.5 "$c3" beta
  : >"$pushes"; : >"$calls"
  if out=$(run_apply official 0.2.5); then echo "$out"; return 1; fi
  grep -q '別の commit' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1

  echo "== Scenario: 番号の commit が今の署名の鍵の公開鍵を持たなければ、何も書かずに止まる"
  local other_private; other_private="$($ROOT/tools/release/label-key.sh test "$work/other-key")"
  reset_world; mkdraft 0.2.5 "$c5"; : >"$pushes"; : >"$calls"
  if out=$(LABEL_TEST_LABEL_KEY="$(cat "$other_private")" run_apply beta 0.2.5); then echo "$out"; return 1; fi
  grep -q '今の署名の鍵を知らない' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1

  echo "== Scenario: 番号の commit に公開鍵が 1 つも無ければ、承認の前の判定が断る"
  git -C "$d" rm -q tools/release/label-keys/20261212.pub
  git -C "$d" commit -q -m 'remove label test key'
  git -C "$d" push -q origin main
  local c8; c8=$(git -C "$d" rev-parse HEAD)
  git -C "$d" tag build-0.2.8 "$c8"; git -C "$d" push -q origin refs/tags/build-0.2.8
  reset_world; mkdraft 0.2.8 "$c8"
  expect_fail '公開鍵が無い' -- plan move beta 0.2.8 || return 1
  no_writes || return 1

  echo "== Scenario: 承認の後の守りの確かめが落ちれば、鍵を使わず何も書かない"
  reset_world; mkdraft 0.2.5 "$c5"
  f="$state/api/$(printf '%s' 'repos/o/throwaway/rulesets/2' | tr '/?=&' '____')"
  jq 'del(.rules[] | select(.type == "creation"))' "$f" >"$f.new" && mv "$f.new" "$f"
  : >"$pushes"; : >"$calls"
  if out=$(run_apply official 0.2.5); then echo "$out"; return 1; fi
  grep -q '守りの確かめ' <<<"$out" || { echo "$out"; return 1; }
  ! called 'sign-apk.sh' || { cat "$stubs"; return 1; }
  no_remote_writes || return 1

  echo "== Scenario: 署名の鍵は、それを使う手順にだけ渡り、置いた python の部品は走らない"
  # 作業フォルダと台本の隣に、守りの確かめが使う部品と同じ名前の偽物を置く
  reset_world; mkdraft 0.2.5 "$c5"; rm -f "$leaks" "$work/planted-ran"
  printf 'open(%s, "a").write("ran\\n")\n' "'$work/planted-ran'" | tee "$d/json.py" >"$d/tools/json.py"
  (cd "$d" && python3 -c 'import json'); [[ -s "$work/planted-ran" ]] || { echo "偽の部品の試し方が効いていない"; return 1; }
  rm -f "$work/planted-ran"
  if ! out=$(cd "$d" && run_apply beta 0.2.5); then echo "$out"; return 1; fi
  rm -rf "$d/json.py" "$d/tools/json.py" "$d/__pycache__"
  called 'sign-apk.sh' || { echo "署名の手順を通っていない"; return 1; }
  [[ ! -e "$leaks" ]] || { echo "鍵を使わない手順に鍵が渡った:"; cat "$leaks"; return 1; }
  [[ ! -e "$work/planted-ran" ]] || { echo "置いた python の部品が走った"; return 1; }

  echo "== Scenario: 鍵が置き場に無ければ、署名しない APK を公開しない"
  reset_world; mkdraft 0.2.5 "$c5"
  : >"$pushes"; : >"$calls"
  if out=$(LABEL_TEST_KEYSTORE_B64= run_apply beta 0.2.5); then echo "$out"; return 1; fi
  grep -q '署名' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1
  [[ -z "$(ls -A "$state/assets" | grep '^v' || true)" ]] || { echo "公開リリースの置き場ができた"; return 1; }

  # ---- 取り下げと、ラベルの行の読み直し（D14・D6）----
  run_retract() {
    env -u GITHUB_STEP_SUMMARY -u GITHUB_REPOSITORY PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN="${RETRACT_OPEN:-1}" "$ls" --repo o/throwaway retract "$@" 2>&1
  }

  echo "== Scenario: 取り下げでは、署名ファイルを消さない"
  echo "== Scenario: ラベルの無い公開リリースを下書きへ戻し、記録のタグを残す"
  reset_world; mkdraft 0.2.5 "$c5"; mkrelease 0.2.5 ""; record_tag 0.2.5 "$c5"
  : >"$pushes"; : >"$calls"
  out=$(run_retract 0.2.5) || { echo "$out"; return 1; }
  grep -q '^release edit v0.2.5 --draft=true' "$calls" || { cat "$calls"; return 1; }
  ! grep -Eq '^release (delete|create|upload)|^api .*(DELETE|POST)' "$calls" || { cat "$calls"; return 1; }
  ! grep -Eq '^release edit .*(build-|--notes)' "$calls" || { cat "$calls"; return 1; }
  [[ ! -s "$pushes" ]] || { cat "$pushes"; return 1; }
  [[ "$(rel_field 0.2.5 '.isDraft')" == true && -f "$state/rel/build-0.2.5.json" ]] || return 1
  [[ -n "$(git -C "$bare" tag -l v0.2.5)" && -n "$(git -C "$bare" tag -l build-0.2.5)" ]] || { echo "タグが消えた"; return 1; }
  # 書いた後にラベルの数の決まりを読み直す（code.md R14）
  grep -q 'ラベルの数の決まりを確かめた' <<<"$out" || { echo "取り下げの後に読み直さない"; echo "$out"; return 1; }

  # 承認の後にも変数 ASHIATO_LABELS_OPEN を見直す（code.md R14）
  echo "== Scenario: 承認の後に変数が閉じていれば、取り下げは何も書かない"
  reset_world; mkdraft 0.2.5 "$c5"; mkrelease 0.2.5 ""; record_tag 0.2.5 "$c5"
  : >"$pushes"; : >"$calls"
  if out=$(RETRACT_OPEN=0 run_retract 0.2.5); then echo "$out"; return 1; fi
  grep -q '開いていない' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1
  [[ "$(rel_field 0.2.5 '.isDraft')" != true ]] || { echo "変数が閉じているのに下書きへ戻した"; return 1; }

  echo "== Scenario: ラベルの付いた公開リリースは取り下げない"
  reset_world; mkdraft 0.2.5 "$c5"; mkrelease 0.2.5 official; record_tag 0.2.5 "$c5"
  : >"$pushes"; : >"$calls"
  if out=$(run_retract 0.2.5); then echo "$out"; return 1; fi
  grep -q '先にラベルを別の番号へ動かす' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1
  ! grep -Eq '^api .*(DELETE|POST|PATCH)' "$calls" || { cat "$calls"; return 1; }

  echo "== Scenario: ベータ版だけを付けた後の読み直しは通る"
  reset_world; mkpublic 0.2.5 beta
  out=$(run_plan verify-labels) || { echo "$out"; return 1; }

  echo "== Scenario: 正式版のラベルが 2 つの公開リリースにあれば、読み直しで落ちる"
  reset_world; mkpublic 0.2.5 official; mkpublic 0.2.6 official
  if out=$(run_plan verify-labels); then echo "$out"; return 1; fi
  grep -q 'v0.2.5' <<<"$out" && grep -q 'v0.2.6' <<<"$out" || { echo "$out"; return 1; }

  echo "== Scenario: 正式版を付けた後に正式版のラベルがどこにも無ければ、読み直しで落ちる"
  reset_world; mkpublic 0.2.5 ""
  jq '.isPrerelease = false' "$state/rel/v0.2.5.json" >"$state/r.new" && mv "$state/r.new" "$state/rel/v0.2.5.json"
  if out=$(run_plan verify-labels); then echo "$out"; return 1; fi

  echo "== Scenario: 依存の脆弱性の検査に落ちる番号も、取り下げの判定は通る"
  reset_world; mkdraft 0.2.5 "$c5" "$(ago '120 days')" 1 0; mkrelease 0.2.5 ""; record_tag 0.2.5 "$c5"
  : >"$pushes"
  for s in tools/release/check-artifacts.sh tools/check-released-migrations.sh tools/check-contract-version.sh tools/check-vulns.sh; do
    out=$(LABEL_FAKE_FAIL="$s" run_plan plan retract official 0.2.5) || { echo "$s が落ちると取り下げの判定が通らない"; echo "$out"; return 1; }
  done
  grep -q '取り下げる番号: 0.2.5' <<<"$out" || { echo "$out"; return 1; }
  [[ ! -s "$stubs" ]] || { echo "取り下げの判定が配布物・凍結・脆弱性の検査を呼んだ"; cat "$stubs"; return 1; }
  ! grep -q '^release download' "$calls" || { cat "$calls"; return 1; }
  no_writes || return 1

  echo "== 取り下げの判定は、ラベルを持つ公開リリースと、無い公開リリースを断る"
  reset_world; mkrelease 0.2.5 official
  expect_fail '先にラベルを別の番号へ動かす' -- plan retract official 0.2.5 || return 1
  reset_world
  expect_fail '公開リリース v0.2.5 が無い' -- plan retract beta 0.2.5 || return 1
  no_writes || return 1
  reset_world; mkrelease 0.2.5 ""
  if out=$(PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" env -u ASHIATO_LABELS_OPEN -u GITHUB_STEP_SUMMARY "$ls" plan retract official 0.2.5 2>&1); then echo "$out"; return 1; fi
  grep -q '開いていない' <<<"$out" || { echo "$out"; return 1; }

  echo "== Scenario: 番号の commit の署名ファイルの形の版が違えば、何も書かずに止まる"
  mkdir -p "$d/tools/release/label-keys"
  cp "$work/label-test-key.pub" "$d/tools/release/label-keys/20261212.pub"
  printf '2\n' >"$d/tools/release/label-format"
  git -C "$d" add .; git -C "$d" commit -q -m 'change label format'
  git -C "$d" push -q origin main
  local c9; c9=$(git -C "$d" rev-parse HEAD)
  git -C "$d" tag build-0.2.9 "$c9"; git -C "$d" push -q origin refs/tags/build-0.2.9
  reset_world; mkdraft 0.2.9 "$c9"
  if out=$(run_apply beta 0.2.9); then echo "$out"; return 1; fi
  grep -q '形の版が違う' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1

  echo "== 番号の commit の公開鍵の置き場が記号のリンクなら、何も書かずに止まる"
  printf '1\n' >"$d/tools/release/label-format"; mv "$d/tools/release/label-keys" "$d/tools/release/keys-away"; ln -s keys-away "$d/tools/release/label-keys"
  git -C "$d" add .; git -C "$d" commit -q -m 'link label keys'; git -C "$d" push -q origin main
  c9=$(git -C "$d" rev-parse HEAD); git -C "$d" tag build-0.2.10 "$c9"; git -C "$d" push -q origin refs/tags/build-0.2.10
  reset_world; mkdraft 0.2.10 "$c9"; : >"$pushes"; : >"$calls"
  if out=$(run_apply beta 0.2.10); then echo "$out"; return 1; fi
  grep -q '記号のリンク' <<<"$out" || { echo "$out"; return 1; }
  no_remote_writes || return 1

  echo "== 判定の台本は、止まっても一時ファイルを残さない"
  [[ -z "$(ls -A "$work/tmp")" ]] || { echo "一時ファイルが残った:"; ls -A "$work/tmp"; return 1; }
  if [[ -n "$outer_tmp" ]]; then export TMPDIR="$outer_tmp"; else unset TMPDIR; fi

  echo "OK: ラベルの判定・承認の後の段・取り下げ・読み直しを確認した"
}

if [[ "${1:-}" == --repo ]]; then
  [[ $# -ge 2 ]] || usage
  export GH_REPO="$2"; shift 2
elif [[ -n "${GITHUB_REPOSITORY:-}" ]]; then
  export GH_REPO="$GITHUB_REPOSITORY"
fi
run_command() { case "${1:-}" in
  apply) [[ $# == 3 ]] || usage; apply "$2" "$3" ;;
  publish) [[ $# == 3 ]] || usage; publish "$2" "$3" ;;
  retract) [[ $# == 2 ]] || usage; retract "$2" ;;
  verify-labels) [[ $# == 1 ]] || usage; verify_labels ;;
  plan) [[ $# == 4 ]] || usage; plan "$2" "$3" "$4" ;;
  *) usage ;;
esac; }
if [[ "${1:-}" == --self-test ]]; then self_test; else with_safe_stderr run_command "$@"; fi
