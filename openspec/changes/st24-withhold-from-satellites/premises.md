# ST24 の前提

外の形式に依る決定なし。

（この Story の決定は、他サービスの書き出し・OS や端末の振る舞い・外の API の値に依らない。依るのは repo の中の仕様とコードだけで、
問いの `context` に出所（`file:line`・正典の spec）を書いた。主なもの:
衛星の資格情報ではまだどの口も通らない（`openspec/specs/satellite-platform/spec.md` の「衛星の資格情報では、まだどの口も通らない」。
衛星が記録を読むのは ST45）／記録の感度の列は `core.event.sensitivity`（`migrations/202609081618_envelope.sql:28`）で、
書き込み時の既定は `crates/server/src/lib.rs:1218` の `default_sensitivity()`／履歴の版は親の値を束ねたビュー越しに読む
（`migrations/202609120943_version_and_ledger.sql:90`）。）
