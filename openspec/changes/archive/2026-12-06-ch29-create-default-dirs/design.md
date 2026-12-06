# CH29 設計

## Context

インストールした形のサーバは、Windows のサービスの口（`main.rs` → `service::prepare_service` → `apply_settings_for_service`）で設定を環境へ入れ、
設定に無い 3 つの置き場（書き出し・原本・書庫の写し）を、状態の置き場（`server.json` の 2 つ上。本番では `C:\ProgramData\ashiato`）の下で補う（ST55）。
その後の起動（`lib.rs` の `MediaConfig::from_env` → `prepare`）は、`ASHIATO_MEDIA_DIR` から来た場所を設定された置き場と読み、作らない。
`prepare` が作るのは `LOCALAPPDATA` などから決めた既定の置き場（開発の形）だけ。原本の受け口は置き場そのものを作らない（`.incoming` だけを作る）。

書き出しは `write_zip` の `ensure_dir`（recursive）、書庫の写しは `copy_known_file_reporting` の `create_dir_all` で、書く直前に置き場を作る
（設定された置き場でも作る。正典 data-durability の「まだ無い置き場を指定して書き出し」の Scenario もそれを前提にしている）。

## Goals / Non-Goals

- Goals: インストールした形で置き場の設定が無いとき、原本が `C:\ProgramData\ashiato\media` の下に置かれる（起動時に原本の既定の置き場を作る）
- Non-Goals: 本人が設定で指定した置き場の扱いを変えない（原本は作らずに 503、書き出しと書庫の写しは書く直前に作る —— どれも今のまま）。
  開発の形（サービスの口でない起動）の既定の置き場の決め方と作り方を変えない。権限（ACL・Unix の mode の既存の扱い）を変えない。インストーラに触れない

## Decisions

### D1. 補った原本の既定の置き場は、サービスの起動の準備で作る

`apply_settings_for_service`（`service.rs`）が `ASHIATO_MEDIA_DIR` を補ったとき（設定に無いか空のとき）、その場所が無ければ作る（親も含めて）。
設定にあった値（空でない値）は作らない。書き出しと書庫の写しの置き場は、ここでは作らない（review/spec.md R1）。

- **なぜここか**: 「既定を補った」ことを知っているのはこの関数だけ。`MediaConfig::from_env` は環境変数しか見ず、補った値と本人の設定を区別できない。
  `media.rs` に「状態の置き場から計算した既定と同じなら既定とみなす」比べを足す案もあるが、`ASHIATO_SETTINGS_PATH` の読みと場所の比べ（大文字小文字・区切り）を
  もう 1 か所に持つことになる。補った所で作れば、作る対象は補った鍵だけに限られ、本人の設定が混ざらない
- **起動時**: 正典は「WHEN S-01 が起動する THE SYSTEM SHALL 既定の置き場が無ければ作る」。`prepare_service` は main.rs のサービスの口が起動のたびに呼ぶ。
  起動の後に誰かが `media` を消した場合は今どおり `dir_missing`（起こし直せば作る）
- **原本だけ**: 正典が起動時に作ると言っているのは原本の置き場（D-02）だけ。書き出し（`write_zip` → `ensure_dir`）と書庫の写し（`copy_known_file_reporting` → `create_dir_all`）は
  書く直前に置き場を作るので、依頼の「起動時（または書く直前）に作る」を既に満たしている。起動時にも作ると正典に無い振る舞いを足すことになるので、足さない
- **設定のファイルの場所が絶対の場所のときだけ作る**（R5）: `installed_default_directories` は親が無い場所で `.` に倒れる。相対の場所・親の無い場所では作らない
  （その起動は後の検査で断られる。サービスの作業フォルダの下にフォルダを作らない）。
  状態の置き場（設定のファイルの 2 つ上）がドライブやファイルシステムの根（`C:\settings\server.json` の `C:\`）のときも作らない ——
  根の直下に `media` を作らない。値は今どおり補い、無ければ受け口が 503 `dir_missing` を返す（review/code.md R3）。
  相対の場所で補った値は相対のままで、後の `MediaConfig::from_env` が相対の場所として起動を断る。これは意図どおりで、補う規則は変えない（review/code.md R7）
- **作れなかったとき**（R3・R6）: 起動を止めない（`prepare_service` の返り値を変えない。`Err` を返すと main.rs が `SETTINGS_REFUSED` を立て、サーバ全体が起きない）。
  理由をサーバのログ（`log_settings_refusal` と同じ、状態の置き場の `logs\server`）に 1 行残す: 種別（例 `kind=media_dir_create`）と io の理由の種別だけで、場所の値は出さない。
  原本の受け口は今どおり 503 `dir_missing` を返して直近の失敗に残す。
  そのログも書けない（状態の置き場が読み取りのみなど）ときは、`log_startup_refusal` と同じく同じ種別を tracing の error に出す（review/code.md R4）
- **権限**: 作るときに ACL を書き換えない（Windows は状態の置き場から継承する）。Unix では `media.rs` の既定の置き場と同じく 0700 にする（サービスの口は Windows だけで、Unix は試験の中だけ）
- 試験: 直す前に落ちる試験は、今ある関数だけで組む（`prepare_service` → `MediaConfig::from_env` → `prepare` → 原本の PUT）。新しい関数を呼ぶ試験は、直す前の木でコンパイルが落ちて「直す前に落ちた」の証跡にならない

## Risks / Trade-offs

- 既定の置き場をサービスの口の準備で作るため、試験で `prepare_service` / `apply_settings_for_service` を呼ぶと、渡した設定の場所の 2 つ上（tempdir の中）に `media` ができる。
  今ある `st55_` の試験は tempdir を使っているので、外に書かない（`st55_place_defaults_are_under_the_service_state_directory` は `installed_default_directories` だけを呼び、作らない）
- 状態の置き場そのもの（`C:\ProgramData\ashiato`）が無い場合も親ごと作る。インストーラが作る場所で、サービスはその下の `settings\server.json` を読めた後にしか来ないので、実際には既にある
