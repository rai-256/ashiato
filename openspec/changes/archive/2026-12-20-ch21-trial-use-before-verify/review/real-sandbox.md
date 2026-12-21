# 本物の Sandbox で design D6 の反転条件に当たった（Task 8・2026-12-02）

Task 8.1 の本物の確かめが落ち続けた（証跡の FAIL）。手で切り分けた結果と、A として本人に返した問いと答えを残す。
宛先の実値（私設網・手元の網の番地）は書かない。

## 見たこと（この PC・Windows 11 25H2・Sandbox アプリ 0.8.114.0）

1. **Sandbox の係が応えない原因（design D36（仮））**: WSL のフォルダを作業フォルダにして `wsb` を呼ぶと、起きた `WindowsSandboxServer` が gRPC に応えず、約 14 分 25 秒後に `0xc00000fd`（スタックあふれ）で落ちる。
   Windows の記録（Application の 1000 番）に 11/22 から 10 回。クラッシュの控えのスタックは設定の見張り（`Microsoft.Extensions.FileProviders.Physical` → `Microsoft.Extensions.Primitives` の `ChangeToken`）の繰り返しだった。
   `/mnt/c` から呼ぶと、`list`・`start`・`exec`・`stop` が 1 回で通り、使った後の `list` も応えた（3 回起こして 3 回とも）。
2. **塞いでも届く（D6 の反転条件「私設網か手元の網に届く」）**: Sandbox の中には、起こすたびに Windows が足す許可の規則 `Container: allow outbound`（行き先・番号・プログラムを問わず外向きを通す。Sandbox の網の口だけに付く。永続の店（`PersistentStore`）の `Local`）がある。
   これが残ると、外向きの既定を「塞ぐ」にしても（`allow-external`）、全部塞いでも（`all`）、私設網の IPv4・手元の網・この PC のリンクローカルに届いた（塞いだ直後・15 秒後・`ExistingLogin` でも同じ）。
   これまでの 8.1 は、塞ぐ前の確かめで止まっていたので、何も入っていない（全部塞いでも届けば `UNAVAILABLE=` にする安全の側も効く形だった）。
3. **規則を切ると塞げる**: Sandbox の中でこの規則だけを切ると、私設網の IPv4・手元の網・リンクローカルは `AccessDenied`（10013。ファイアウォールの拒否）になり、`api.github.com` の名前は引けて HTTPS は 200、`wsb exec` の道も通った。規則を戻すとまた届いた。
4. **IPv6**: Sandbox の IPv6 はリンクローカルだけ（既定の道が無い）。私設網の IPv6 へは `NetworkUnreachable`（10051）で、外の IPv6 にも届かない。これまでの `tail6=error` は、確かめの台本が IPv4 の口で IPv6 へつないでいたため（推定。宛先と同じ型の口に直した後は 10051）。
   Sandbox の中にその宛先だけへの一時の道（この PC のリンクローカル経由）と一時の送り元の番地を足すと、塞ぐ前は時間切れ（外へ出る。この PC は中継しない）、塞いだ後は 10013 になった。
   Sandbox に IPv6 を通すには Windows 本体の中継と番地の変換を管理者で変える必要があり、公式の文書に Sandbox で IPv6 を有効にする設定は無い（`.wsb` の網は有効・無効・既定だけ）。
5. **Sandbox の中で外へつなぐ相手**: 配る形が外へつなぐのは GitHub（`api.github.com`・`github.com`・`release-assets.githubusercontent.com`・`objects.githubusercontent.com`）だけ。
   どれも GitHub の番地の表（`api.github.com/meta`）の `web` か `api` の範囲に入る（2026-12-02 に名前を引いて確かめた）。

## A として本人に返した問いと答え

- 問い 1: 私設網の IPv6 に届かないとき、どうするか（通す方法を探す・道が無いと確かめて進む・止める）
  - 答え: 「方法を調べてから進めて欲しい。基本的には通す方法だが、同じ事が行われるなら、道が無いと確かめて進む形でもよい」
  - 調べた結果（上の 4）: 通す方法は、Sandbox から私設網へ届く道を作ることになり採らない。一時の道を足してファイアウォールが名指しで拒むことまで見る形は、「同じ事」以上に確かめられるので、こちらにした（design D26（仮））
- 問い 2: 既定の許可の規則 `Container: allow outbound` を、Sandbox の中だけで切る形に塞ぎ方を直してよいか
  - 本人の問い直し: 「これは何のために追加されて、本当にこれでいいのか」。上の 2・3 と Microsoft の文書（Hyper-V で隔てたコンテナの既定は「中の Windows Firewall も外側も ALLOW ALL」）を示した
  - 答え: 「それでいい気がします。これってテスト用に設けたサンドボックスですよね？外部との不要な通信はするべきではない気がします」
- 問い 3（問い 2 の答えを受けて）: 外との線引きを、GitHub だけ（推奨）・網を切る・今のまま（私設網と手元の網以外は全部）のどれにするか
  - 答え: 「a で」（外は GitHub だけ）

## 直したもの

design D6・D26（仮）・D29（仮）・D36（仮）、spec の PC の Requirement と Scenario（verify-environment）、distribution の (3)、tasks の Global Constraints・7.1・8.1、
`tools/tsukau/env-hook.sh`・`pc.sh`・`pc/block.ps1`・`pc/probe.ps1`・`pc/listen.ps1`・`pc/route6.ps1`（新）。確かめは Task 8.1 の本物で行う。
