#!/usr/bin/env bash
# CH46 D6: 確認バッチの準備（tools/verify-prep.sh）が手順書の冒頭に置く、まっさらな Windows の試験の行を作る。
# verify-prep.sh が source して `sandbox_prs_note <tag> [<PR 番号…>]` を呼ぶ。試験が落ちても走らなくても、
# 起こせなくても、行を 1 つ以上返して rc=0（確認バッチの準備を止めない）。
# 確認バッチの PR の番号は、引数 → VERIFY_BATCH_PRS → 統合の木の「verify: #<番号> …」の commit の件名の順に読む。
# 読めなければ sandbox-prs.sh が「走らなかった（確認バッチの PR の番号を読めない）」と書いて受け皿に置く
# （黙って「配る物を変える PR が無い」にしない。review/code.md R9）。

verify_batch_prs() {
  local prs=("$@")
  if [ "${#prs[@]}" -eq 0 ] && [ -n "${VERIFY_BATCH_PRS:-}" ]; then
    read -r -a prs <<<"$VERIFY_BATCH_PRS"
  fi
  if [ "${#prs[@]}" -eq 0 ]; then
    # harness2 の verify_batch.sh は tag だけを渡すため、同じ統合木に残る「verify: #<番号> …」の merge commit を読む
    mapfile -t prs < <(git log --format='%s' origin/main..HEAD 2>/dev/null \
      | sed -n 's/^verify: #\([0-9][0-9]*\) .*/\1/p')
  fi
  [ "${#prs[@]}" -eq 0 ] || printf '%s\n' "${prs[@]}"
}

sandbox_prs_note() {
  local tag=$1 script note rc=0 prs=()
  shift
  script=${RUNTIME_TESTS_SANDBOX_PRS:-tools/runtime-tests/sandbox-prs.sh}
  mapfile -t prs < <(verify_batch_prs "$@")
  if [ ! -x "$script" ]; then
    echo "まっさらな Windows の試験: 起こせなかった（sandbox-prs.sh が無い）"
    return 0
  fi
  # 標準エラー（gh などの進み具合）は手順書に混ぜず、呼んだ側の標準エラーへ流す（review/code.md R30）
  note=$("$script" "$tag" "${prs[@]}") || rc=$?
  if [ "$rc" -ne 0 ] || [ -z "$note" ]; then
    note="まっさらな Windows の試験: 起こせなかった（sandbox-prs.sh rc=$rc）"
  fi
  printf '%s\n' "$note"
}

verify_prep_note_self_test() (
  set -Eeuo pipefail
  local here t fake out
  here=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
  t=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-verify-prep-note.XXXXXX")
  trap 'rm -rf "$t"' EXIT
  fake=$t/sandbox-prs
  cat >"$fake" <<'EOF'
#!/usr/bin/env bash
printf 'args:%s\n' "$*"
echo 'gh の進み具合' >&2
exit "${FAKE_RC:-0}"
EOF
  chmod +x "$fake"
  echo '== Scenario: 配る物を変えた PR が入った確認バッチの準備では、まっさらな Windows の試験が走る'
  # PR の番号は統合の木の「verify: #<番号> …」の件名から読む
  git -C "$t" init -q repo
  g() { git -C "$t/repo" -c user.name=t -c user.email=t@example.invalid -c core.hooksPath=/dev/null "$@"; }
  g commit -q --allow-empty -m base
  g update-ref refs/remotes/origin/main HEAD
  g commit -q --allow-empty -m 'verify: #523 feat: ひとつめ'
  g commit -q --allow-empty -m 'chore: 関係ない'
  g commit -q --allow-empty -m 'verify: #528 fix: ふたつめ'
  out=$(cd "$t/repo" && RUNTIME_TESTS_SANDBOX_PRS="$fake" sandbox_prs_note tag-1 2>/dev/null)
  [ "$out" = 'args:tag-1 528 523' ] || { echo "NG: 件名の PR の番号を渡さない: $out" >&2; exit 1; }
  out=$(cd "$t/repo" && VERIFY_BATCH_PRS='7 8' RUNTIME_TESTS_SANDBOX_PRS="$fake" sandbox_prs_note tag-1)
  [ "$out" = 'args:tag-1 7 8' ] || { echo "NG: VERIFY_BATCH_PRS を渡さない: $out" >&2; exit 1; }
  out=$(cd "$t/repo" && RUNTIME_TESTS_SANDBOX_PRS="$fake" sandbox_prs_note tag-1 9)
  [ "$out" = 'args:tag-1 9' ] || { echo "NG: 引数の PR の番号を渡さない: $out" >&2; exit 1; }
  # 番号を読めない（件名が変わった）ときも、そのまま sandbox-prs.sh に任せる（走らなかったと書いて受け皿に置く）
  g update-ref refs/remotes/origin/main HEAD
  out=$(cd "$t/repo" && RUNTIME_TESTS_SANDBOX_PRS="$fake" sandbox_prs_note tag-1)
  [ "$out" = 'args:tag-1' ] || { echo "NG: 番号の無いときの呼び方: $out" >&2; exit 1; }
  echo '== Scenario: まっさらな Windows の試験を起こせなくても、確認バッチの準備は続く'
  out=$(cd "$t/repo" && FAKE_RC=3 RUNTIME_TESTS_SANDBOX_PRS="$fake" sandbox_prs_note tag-1 9)
  [ "$out" = 'まっさらな Windows の試験: 起こせなかった（sandbox-prs.sh rc=3）' ] || { echo "NG: 起こせなかった行: $out" >&2; exit 1; }
  out=$(cd "$t/repo" && RUNTIME_TESTS_SANDBOX_PRS="$t/absent" sandbox_prs_note tag-1 9)
  [ "$out" = 'まっさらな Windows の試験: 起こせなかった（sandbox-prs.sh が無い）' ] || { echo "NG: 無いときの行: $out" >&2; exit 1; }
  # verify-prep.sh はこの部品を呼び、行を手順書（manifest.md）の冒頭に置く
  local prep=$here/tools/verify-prep.sh
  grep -Fq '. tools/runtime-tests/verify-prep-note.sh' "$prep" || { echo 'NG: verify-prep.sh がこの部品を読まない' >&2; exit 1; }
  grep -Fq 'sandbox_prs_note=$(sandbox_prs_note "$tag" "$@")' "$prep" || { echo 'NG: verify-prep.sh が行を作らない' >&2; exit 1; }
  [ "$(sed -n '/^cat > "$out\/manifest.md" <<EOF$/{n;p;q}' "$prep")" = '$sandbox_prs_note' ] \
    || { echo 'NG: 手順書の冒頭が まっさらな Windows の試験の行でない' >&2; exit 1; }
  echo 'OK: verify-prep-note self-test'
)

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  if [[ "${1:-}" == --self-test && $# == 1 ]]; then
    verify_prep_note_self_test
  else
    echo "使い方: $0 --self-test（verify-prep.sh から source して使う）" >&2
    exit 2
  fi
fi
