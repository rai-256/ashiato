## 1.1 2026-12-22T10:11:25+00:00
- 壊したもの: `delete_generic` の先頭に `if !target.is_empty() { return Ok(()); }` を足し、資格情報を消さずに Ok を返すようにした（crates/winsvc/src/credential.rs:81 の関数。1.1 の「書く → 読む → 消す → 読むと None」の消すを潰す）。戻した後に `git status --porcelain` と `git diff` が壊す前と同じ（空）であることを確かめた
- 実行: ./tools/check-winsvc-credential-test.sh
- 結果: 落ちなかった

## 10.1 2026-12-22T17:51:15+00:00
- 壊したもの: .github/workflows/ci.yml:103 の Windows の job を走らせる旗の対象を `^(crates/|Cargo\.)` から `^(crates/(server|collector-windows|installer)/|Cargo\.)` に狭め、`crates/ai-satellite/**` と `crates/winsvc/**` だけを変えた PR では Windows の job が走らないようにした（10.1 の「job を走らせる旗の対象のパスに crates/ai-satellite/** と crates/winsvc/** を入れる」を潰す）。戻した後に `git status --porcelain` と `git diff` が壊す前と同じ（空）であることを確かめた
- 実行: tools/check-st27-task-10.sh
- 結果: 落ちなかった

## 11.1 2026-12-22T23:21:01+00:00
- 壊したもの: crates/ai-satellite/src/lib.rs:712 の `self.revoked = true;` を `self.revoked = false;` にし、動いている途中の 401 の後も本体へリクエストを出すようにした（workspace の試験が守る振る舞いの 1 つ）。戻した後に `git status --porcelain` と `git diff` が壊す前と同じ（空）であることを確かめた
- 実行: tools/check-workspace.sh
- 結果: 落ちた

## 1.1 2026-12-23T04:18:10+00:00
- 壊したもの: crates/winsvc/src/credential.rs:86 の `delete_generic` の先頭に `if !target.is_empty() { return Ok(()); }` を足し、資格情報を消さずに Ok を返すようにした（1.1 の「書く → 読む → 消す → 読むと None」の消すを潰す。前回の訂正で落ちなかったのと同じ壊し方）。rc=1、`st27_cred_generic_round_trip_and_delete` と `st27_cred_names_are_separate_and_offsite_key_keeps_its_name` の 2 本が `left: Some(..) right: None` で FAILED（0 passed; 2 failed）。戻した後に `git status --porcelain` と `git diff` が壊す前と同じであること、戻した後の rc=0 を確かめた
- 実行: ./tools/check-winsvc-credential.sh
- 結果: 落ちた

## 10.1 2026-12-23T04:18:24+00:00
- 壊したもの: .github/workflows/ci.yml:103 の旗 windows の対象を `^(crates/|Cargo\.)` から `^(crates/(server|collector-windows|installer)/|Cargo\.)` に狭め、`crates/ai-satellite/**` と `crates/winsvc/**` だけを変えた PR で Windows の job が走らないようにした（10.1 の「旗の対象のパスに 2 つの crate を入れる」を潰す。前回の訂正で落ちなかったのと同じ壊し方）。rc=1、「旗 windows が crates/ai-satellite/src/lib.rs だけの変更で立たない」「… crates/winsvc/src/credential.rs だけの変更で立たない」の 2 件。戻した後に `git status --porcelain` と `git diff` が壊す前と同じであること、戻した後の rc=0 を確かめた
- 実行: tools/check-ci-ai-satellite.py
- 結果: 落ちた
