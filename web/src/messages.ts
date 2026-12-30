// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 画面の文言（製造準備 A-2「日本語のみ。ただし文言をコードから分離し、後から言語を足せる形にする」）。
 *
 * **画面に出る文字はここにだけ書く。** 部品（`*.tsx`）と、表示の文を組む関数（`stays.ts` `coverage.ts`
 * `attributes.ts` の `*Label` / `*Message` など）は `msg("<画面>")` で引く。直書きは
 * `eslint.config.js` の `no-restricted-syntax`（JSX の地の文・日本語の文字列）が止める。
 *
 * 言語を足すときは、`Messages` の形を満たす別の表を作って `msg` の引き先を切り替える。
 * いまは日本語だけを持つ（i18n の仕組みは入れていない —— 製造準備の「やらないこと」）。
 */

import type { RefusalKind } from "./satellites";

/** 戻せるかの試しで、まだ戻せていない訳。帯と設定の行が同じ言葉で言う（携帯と PC の通知も同じ文。#610）。 */
const UNTRIED = {
  never: "まだ一度も試していません",
  failed: "まだ戻せていません",
  replaced: "保管先か鍵を替えてから、まだ試していません",
} as const;

const ja = {
  /** 数の書き方（`toLocaleString` / `Intl.DateTimeFormat`）に渡す地域。 */
  locale: "ja-JP",

  /** 共通の部品 */
  common: {
    loading: "読み込み中…",
    cancel: "やめる",
    details: "詳しく",
  },

  /** ログイン（session.tsx） */
  session: {
    title: "あしあと。",
    logout: "ログアウト",
    logoutFailed: "ログアウトできなかった。もう一度押してください。",
    password: "合言葉",
    login: "ログイン",
    refusal: {
      wrong: "合言葉が違います。",
      throttled: "試しすぎで、しばらく受け付けません。1 分ほど待ってからもう一度。",
      unreachable: "サーバに届かなかったか、サーバで失敗しました。もう一度試してください。",
    },
  },

  /** 画面の行き先（Root.tsx） */
  root: {
    invalidDate: (day: string): string => `アドレスの日付（${day}）を日付として読めません。`,
  },

  /** 共通の行き先（SiteNav.tsx。CH31 / design D1） */
  nav: {
    label: "共通の行き先",
    day: "今日",
    coverage: "稼働状況",
    master: "マスタ管理",
    settings: "設定",
  },

  /** 見出しの上の途切れの帯（OutageBand.tsx。CH35 / design D9（仮）・D11（仮）） */
  outage: {
    stopped: "途切れています",
    notSending: "送れていません",
    line: (name: string, at: string, reason: string): string => `${name}: ${at} から${reason}`,
    toCoverage: "稼働状況を見る",
  },

  /** 見出しの上のサーバの異常の帯（ServerAlertBand.tsx / serverAlerts.ts。CH39 / design D7（仮）・D10（仮））。携帯と PC の通知と同じ言葉 */
  serverAlert: {
    line: (title: string, body: string): string => `${title}（${body}）`,
    originals_mismatch: {
      title: "写真か動画の原本が、置いた場所に見つからないか、変わっています",
      body: (): string => "バックアップが残っているうちに戻せます。稼働状況の「原本の確かめ」に一覧があります",
    },
    originals_unreadable: {
      title: "写真と動画の原本の置き場を読めません",
      body: (): string => "原本が残っているかを確かめられません。置き場のドライブがつながっているか確かめてください",
    },
    originals_check_stale: {
      title: "写真と動画の原本が残っているかを、2 週間以上確かめられていません",
      body: (at: string | null): string => (at === null ? "まだ一度も確かめ終えていません" : `最後に確かめ終えたのは ${at} です`),
    },
    backup_stale: {
      title: "バックアップが取れていません",
      body: (at: string | null): string => (at === null ? "まだ一度も取れていません" : `最後に取れたのは ${at} です`),
    },
    backup_chosen_unavailable: {
      title: "選んだ置き場にバックアップが届いていません",
      body: (at: string | null): string =>
        at === null
          ? "選んだ置き場にはまだ一度も取れていません。いまは既定の置き場にだけ取っています"
          : `選んだ置き場に最後に取れたのは ${at} です。いまは既定の置き場にだけ取っています`,
    },
    backup_unreadable: {
      title: "バックアップの状態を読めません",
      body: (): string => "サーバのバックアップの設定か状態の記録を確かめてください",
    },
    backup_off: {
      title: "拠点内のバックアップを切っています",
      body: (at: string | null): string => `${at ?? ""} から取っていません。設定のバックアップで入れ直せます`,
    },
    backup_off_long: {
      title: "拠点内のバックアップを切っています",
      body: (at: string | null): string => `${at ?? ""} から取っていません。設定のバックアップで入れ直せます`,
    },
    offsite_off: {
      title: "拠点外へのバックアップを切っています",
      body: (at: string | null): string => `${at ?? ""} から送っていません。設定のバックアップで入れ直せます`,
    },
    offsite_off_long: {
      title: "拠点外へのバックアップを切っています",
      body: (at: string | null): string => `${at ?? ""} から送っていません。設定のバックアップで入れ直せます`,
    },
    offsite_no_source: {
      title: "拠点外へ送る新しい写しがありません",
      body: (at: string | null): string => `拠点内のバックアップを ${at ?? ""} から切っているので、拠点外へ送る写しが増えません`,
    },
    restore_trial_due: {
      title: "バックアップから戻せるか、試す時期です",
      body: (at: string | null, standing: "never" | "failed" | "replaced" = "never"): string =>
        `${at === null ? UNTRIED[standing] : `前に戻せたのは ${at} です`}。設定のバックアップから試せます`,
    },
  },

  /** S-7 設定（SettingsView.tsx。ST33 / design D13）。文面は仮（D13 の反転条件） */
  settings: {
    title: "設定",
    sectionTitle: "全記録の書き出し",
    lead: "集めた記録を、外の道具で読める形にして、この PC のフォルダに書き出します。",
    sourceRow: (name: string, count: string, first: string, last: string): string =>
      `${name}: ${count} 件（${first} 〜 ${last}）`,
    summaryFailed: "件数を読み出せませんでした。",
    excludedTitle: "入らないもの",
    excluded: [
      "本人が消した場面（削除の印の付いた記録と、消した滞在の時間に入る緯度経度を持つ記録。前の版を含む）",
      "削除と消去の台帳",
      "写真・動画の原本（D-02。記録のメタは入る）",
    ],
    start: "全記録を書き出す",
    running: (written: string, total: string): string => `書き出し中です（${written} / ${total} 行）。画面を離れても続きます。`,
    statusFailed: "書き出しの状態を読み出せませんでした。",
    lastTitle: "前回の書き出し",
    last: (at: string, rows: string, size: string): string => `${at}・${rows} 行・${size}`,
    lastFile: (file: string): string => `ファイル: ${file}`,
    lastNone: "まだ書き出していません。",
    erasedAfter: (n: string): string => `この書き出しの後に消した記録が ${n} 件あります。書き出したファイルの中には残っています。`,
    erasedUncountable:
      "この書き出しの後に消した記録の件数を数えられません（書き出しの記録が読めない形でした）。書き出したファイルの中には、その後に消した記録が残っているかもしれません。",
    failure: (kind: string): string => `書き出しに失敗しました（${kind}）`,
    interrupted: (at: string): string => `前の書き出しは途中で止まりました（${at}）`,
    interruptedFile: (at: string, file: string): string => `前の書き出しは途中で止まりました（${at}）。${file} が残っています。`,
    leftover: (file: string): string => `前の書き出しのファイルを消せませんでした（${file}）。次の書き出しでもう一度消します。`,
    refused: {
      export_running: "書き出しを始められませんでした（すでに書き出し中です）",
      password_too_short: "書き出しを始められませんでした（合言葉が短すぎます）",
      unreachable: "書き出しを始められませんでした（通信できませんでした）",
      other: "書き出しを始められませんでした",
    },
    confirmTitle: "書き出しの確認",
    confirmEstimate: (rows: string, size: string, seconds: string): string =>
      `約 ${rows} 行・約 ${size}・約 ${seconds} 秒。この PC のフォルダに、合言葉で暗号化した 1 つのファイルとして書き出します。`,
    confirmPassword: "合言葉は保存しません。忘れると開けません（書き出し直せば新しい合言葉で作れます）。7-Zip などの AES に対応した道具で開けます。",
    confirmReplace: "書き終えると前回の書き出しのファイルは消えます。",
    password: "合言葉",
    again: "もう一度",
    tooShort: (min: number): string => `合言葉は ${min} 文字以上にしてください。`,
    mismatch: "2 つの入力が一致していません。",
    ready: "合言葉が一致しています。",
    confirmGo: "書き出す",
    next: "ほかの設定は、ここに足していきます。",
    backup: {
      title: "バックアップ", loading: "バックアップの状態を読み込み中…", tabs: "バックアップの種類", local: "拠点内", offsite: "拠点外",
      localNever: "まだ取れていません", offsiteNever: "まだ送れていません", offsiteUnconfigured: "設定されていません", noSource: "拠点内を切っているので、送る新しい写しがありません",
      localLast: (at: string, kind: string): string => `最後に取れた ${at}（${kind}）`, offsiteLast: (at: string, kind: string): string => `最後に送れた ${at} の${kind}`, next: (at: string): string => `・次 ${at}`, taking: "・取っています", incremental: "増分", full: "完全",
      enabled: "入切", localEnabled: "拠点内のバックアップを入れる", offsiteEnabled: "拠点外へのバックアップを入れる", disabled: "切っています", disabledSince: (at: string): string => `切っています（${at} から）`,
      frequency: "増分の頻度", daily: "毎日", every12h: "12時間ごと", every6h: "6時間ごと", hour: "始まりの時刻", weekday: "完全の曜日", days: { sun: "日曜", mon: "月曜", tue: "火曜", wed: "水曜", thu: "木曜", fri: "金曜", sat: "土曜" }, encrypt: "暗号化",
      keyCommand: "拠点外へ送るには、PC で ashiato-setup.exe offsite-key new を走らせて暗号化の鍵を作ってください。", place: "置き場", defaultPlace: "既定の置き場", url: "保管先の URL", restPassword: "rest-server のパスワード", passwordSaved: "保存済み（変えるときだけ入れる）", keyFingerprint: (fingerprint: string): string => `暗号化の鍵の指紋: ${fingerprint}`,
      takeNow: "今すぐ取る", sendNow: "今すぐ送る", save: "保存", cancel: "やめる", passwordRequired: "この変更にはログインのパスワードが要ります", loginPassword: "ログインのパスワード", saved: "保存しました。次の回から効きます", wrongPassword: "パスワードが違います", invalidUrl: "送り先の形が違います", noKey: "暗号化の鍵がありません", notSaved: "保存できませんでした。設定は変わっていません", busy: "いまは別のバックアップを取っています", loadFailed: "バックアップの設定を読み込めませんでした", controlsUnreadable: "予定と入切の設定を読めません。いまは予定の回を取っていません。下は既定の値です。保存し直すと、拠点内・拠点外とも表示の値で書き直します", driveFilesystem: "権限を付けられないファイルシステム", driveNetwork: "ネットワークのドライブ", driveUnreadable: "読めません", waitAndRetry: "しばらく待ってから試してください",
      placeUnusable: (reason: string): string => {
        const reasons: Record<string, string> = { permissions: "権限を付けられません", not_empty: "ashiato のものでない中身があります", owner: "持ち主が違います", network: "ネットワークのドライブ", not_ready: "読めません", invalid: "置き場の指定が違います" };
        return `このドライブは置き場に使えません（${reasons[reason] ?? "理由が分かりません"}）`;
      },
      sameDrive: "同じドライブです。ドライブの故障は守りません", retainedPlace: (place: string): string => `前の置き場 ${place} に組が残っています。要らなければ手で消してください`, retainedRepository: (url: string): string => `元の保管庫 ${url} が残っています。要らなければ機器で手で消してください`, cleanup: "片付けた",
      statusLine: (label: string, line: string): string => `${label}: ${line}`, kindExternal: "・外付け", kindNetwork: "・ネットワーク",
      drive: (name: string, filesystem: string, free: number, total: number, kind: string): string => `${name}（${filesystem}・空き ${free} GB / ${total} GB${kind}）`,
    },
    /** 戻せるかの試し（RestoreTrial.tsx。#610） */
    restoreTrial: {
      line: (state: string): string => `戻せるかの試し: ${state}`,
      never: "まだ試していません", notYet: UNTRIED.failed, replaced: UNTRIED.replaced,
      noCopy: "拠点外へ送れた写しがまだ無いので、試せません",
      succeeded: (at: string, taken: string, records: string): string => `${at} に戻せました（${taken} の写しに ${records} 件の記録）`,
      next: (at: string): string => `・次は ${at} から`,
      dueNow: "・試す時期です",
      explain: "紙に書いた鍵で、拠点外の最新の写しを一時の場所に取り出して開き、記録の件数を数えます。いまの記録は変わりません。取り出した物は終わると消します。",
      key: "紙に書いた暗号化の鍵",
      show: "打った字を見せる",
      start: "戻せるか試す",
      running: (since: string): string => `試しています（${since} から）。画面を閉じても続きます`,
      cancel: "取りやめる",
      failed: (at: string, reason: string): string => `${at} の試しでは戻せませんでした。${reason}`,
      reasons: {
        key_mismatch: "鍵が合いません。紙の字を見直して、もう一度打ってください",
        unreachable: "写しを置いた機器に届きません。機器が動いているか確かめてください",
        auth_failed: "写しを置いた機器に断られました。rest-server のパスワードを確かめてください",
        no_copy: "写しを置いた機器に、完全の写しがありません",
        damaged: "写しが壊れています。「今すぐ送る」で新しい写しを送ってから、もう一度試してください",
        no_space: "この PC の空きが足りません",
        interrupted: "途中でサーバが止まりました。もう一度試してください",
        cancelled: "取りやめました",
        failed: "この PC の中で失敗しました。もう一度試してください",
      } as Record<string, string>,
      space: (needed: number, free: number): string => `（要る空き ${needed} GB・いまの空き ${free} GB）`,
      errors: {
        invalid_key: "鍵の形が違います。32 字あるか見直してください",
        busy: "いまは写しを送っているか、別の試しをしています。終わってから試してください",
        not_configured: "拠点外へのバックアップが設定されていません",
        no_copy: "拠点外へ送れた写しがまだありません",
      } as Record<string, string>,
      notStarted: "始められませんでした。もう一度試してください",
    },
    update: {
      title: "更新の確認",
      enabledAvailable: "有効・新しい版あり",
      enabledLatest: "有効・新しい版なし",
      disabled: "切ってある",
      notRunning: "動いていない",
      unreadable: "結果を読めない",
      pending: "まだ確かめていない",
      failed: "更新の確認を読み込めませんでした",
      enabledStale: "有効・7 日確かめられていない",
      installed: (version: string): string => `入っている版 ${version}`,
      latest: (version: string, found: string): string => `見つけた最新の版 ${version}（${found} に見つけた）`,
      checked: (at: string): string => `最後に確かめた ${at}`,
      reason: (reason: string): string => `理由 ${reason}`,
      missingDate: "—",
      available: (version: string, found: string): string => `更新あり ${version}（${found} に見つけた）`,
      stale: (last: string, reason: string): string => `更新を 7 日確かめられていない（最後に確かめた ${last}・${reason}）`,
      unknownReason: "更新係が動いていない",
      procedureTitle: "サーバの更新の手順",
      procedureSteps: [
        "配布元のリリースのページから新しい版のサーバの Windows の zip を落とす",
        "zip を開いて ashiato-setup.exe を走らせる",
        "管理者の確認を 1 回許す",
      ],
      rollbackNote: "移行が落ちたら自動で前の版に戻ります",
      releaseLink: (version: string): string => `版 ${version} のリリースのページ`,
      reasons: {
        unreachable: "配布元に届かない",
        timeout: "時間切れ",
        rate_limited: "問い合わせの上限",
        not_found: "配布元が見つからない",
        unreadable: "読めない答え",
        no_destination: "配布元が設定されていない",
        not_running: "更新係が動いていない",
      } as Record<string, string>,
      /** 最後の更新が入らなかった・戻した理由（update.ts の updateFailureReason。ST58） */
      failureReasons: {
        db_ahead: "DB に新しい版の知らない版がある",
        ledger_unreadable: "版の記録を読めない",
        channel_mismatch: "DB の系統が違う",
        db_not_loopback: "DB の接続先が手元でない",
        backup_failed: "移行の前の退避に失敗した",
        connect_failed: "DB に繋げない",
        server_not_listening: "新しい版のサーバが起きない",
        aborted: "移行が途中で終わった",
        pg_major_mismatch: "同梱の PostgreSQL の大きい版が違う",
      } as Record<string, string>,
      /** SQLSTATE の先頭 2 文字（類）ごとの言い換え */
      sqlstateClasses: { "23": "制約に反した", "42": "定義が当たらない", "53": "資源が足りない（空き・記憶）", "57": "止められた", "08": "繋がらない" } as Record<string, string>,
      dbError: "DB の誤り",
      sqlstate: (code: string, meaning: string): string => `${code}（${meaning}）`,
      previousVersion: "前の版",
      unknownVersion: "不明",
      rolledBack: (to: string, from: string): string => `更新 ${to} は移行が落ちたので、${from} に戻しました`,
      notApplied: (to: string, from: string): string => `更新 ${to} は入りませんでした。${from} のまま動いています`,
      rolledBackNotListening: (to: string, from: string, reason: string): string => `更新 ${to} は待ち受けを開かなかったので、${from} に戻しました（${reason}）`,
      rolledBackMigration: (to: string, from: string, failed: string, reason: string): string => `更新 ${to} は移行が落ちたので、${from} に戻しました（${failed}・${reason}）`,
      notAppliedReason: (to: string, from: string, reason: string): string => `更新 ${to} は入りませんでした（${reason}）。${from} のまま動いています`,
    },
  },

  /** S-7 設定の「収集アプリの設定」の節（CollectorSetupPanel.tsx。ST56 / design D8）。 */
  collectorSetup: {
    sectionTitle: "収集アプリの設定",
    lead: "携帯に入れるなら、携帯から開いているアドレス（Tailscale）でこの画面を開いてください。",
    password: "合言葉",
    show: "表示",
    valueLabel: "設定の文字列",
    copy: "値をコピー",
    copied: "コピーしました。",
    copyFailed: "コピーできませんでした。値を選んでコピーしてください。",
    wrongPassword: "合言葉が違います。",
    failed: "設定の文字列を表示できませんでした。",
  },

  /** S-7 設定の秘密変更（ST59 / design D11）。 */
  secretChange: {
    warning: "携帯を落としたときは両方を変える（画面の合言葉 → 収集アプリの値の順）",
    webTitle: "画面の合言葉を変える",
    tokenTitle: "収集アプリの値を変える",
    currentPassword: "今の合言葉",
    newPassword: "新しい合言葉",
    newPasswordAgain: "新しい合言葉（もう一度）",
    change: "変える",
    changedPassword: "合言葉を変えました。ほかの端末のログインは切れました",
    wrongPassword: "合言葉が違います",
    tooShort: "16 文字以上にしてください",
    placeholder: "change-me で始めないでください",
    sameAsApiToken: "収集アプリの値と同じにしないでください",
    sameAsSessionKey: "ログインの印の鍵と同じにしないでください",
    mismatch: "2 つの新しい合言葉が一致しません",
    notChangeable: "この形のサーバでは画面から変えられません。.env を書き換えて起動し直してください",
    notSavedPassword: "保存できませんでした。合言葉は変わっていません",
    notSavedToken: "保存できませんでした。値は変わっていません",
    throttled: "失敗が続いたので、しばらく待ってから試してください",
    failed: "変えられませんでした",
    credentialsTitle: "衛星の資格情報",
    credentialsLead: "パスワードを変えたので、衛星の資格情報も取り消すか選んでください（新しい順）",
    credentialsNone: "衛星の資格情報はありません",
    credentialRow: (satellite: string, label: string): string => `${satellite}・${label === "" ? "（名前なし）" : label}`,
    credentialRowMeta: (issued: string, lastUsed: string | null): string =>
      `発行 ${issued}・${lastUsed === null ? "まだ使われていない" : `最後に使われた ${lastUsed}`}`,
    credentialsRevoke: "選んだ資格情報を取り消す",
    credentialsLeft: "取り消せなかった資格情報があります",
    credentialsLoadFailed: "衛星の資格情報の一覧を読み出せませんでした",
    setupLead: "全部の収集アプリ（携帯と PC）にこの文字列を貼り直してください。携帯に入れる文字列は、携帯から開いた画面で『収集アプリの設定』から出してください",
    valueLabel: "設定の文字列",
    copy: "値をコピー",
    copied: "コピーしました。",
    copyFailed: "コピーできませんでした。値を選んでコピーしてください。",
  },

  /** S-7 設定の「衛星と資格情報」の節（SatellitesPanel.tsx。ST29 / design D12）。拒む種別は `satellites.ts` の `REFUSAL_KINDS` 全部 */
  satellites: {
    sectionTitle: "衛星と資格情報",
    lead: "衛星（AI を含む、本体の外のアプリ）ごとに資格情報を発行します。何を読ませるかは種類ごとに承認します。衛星は承認した種類の記録を読めます。読ませた記録は取り戻せません。記録を書くことは、まだできません。",
    issuePassword: "パスワード（画面の合言葉）",
    loading: "衛星の一覧を読み込み中…",
    loadFailed: "衛星の一覧を読み出せませんでした。",
    builtin: "最初から",
    noCredentials: "資格情報はまだありません",
    credentialLine: (label: string): string => (label === "" ? "（名前なし）" : label),
    credentialMeta: (issued: string, lastUsed: string | null): string =>
      `発行 ${issued}・${lastUsed === null ? "まだ使われていない" : `最後に使われた ${lastUsed}`}`,
    revoke: "取り消す",
    issue: "資格情報を発行",
    issueHeading: (satellite: string): string => `「${satellite}」の資格情報を発行する`,
    issueLabel: "資格情報の名前（どこに設定するか。任意）",
    issueGo: "発行する",
    revealWarn: "この値は今だけ表示します。閉じると二度と表示できません（本体は値を持っていません）。",
    revealOf: (satellite: string, label: string): string => `「${satellite}」の資格情報 — ${label === "" ? "（名前なし）" : label}`,
    copy: "値をコピー",
    copied: "コピーしました。",
    copyFailed: "コピーできませんでした。値を選んでコピーしてください。",
    closeReveal: "設定したので閉じる",
    remove: "外す",
    removeHeading: (satellite: string): string => `「${satellite}」を外しますか`,
    removeStops: (n: string): string => `資格情報 ${n} 本が今すぐ使えなくなります`,
    removeKeeps: "この衛星が書いた記録は消えずに残ります",
    removeAgain: (identifier: string): string =>
      `同じ識別子（${identifier}）で登録し直すと、この衛星の続きになります（承認は何も無い状態から）`,
    removeGo: "外す",
    register: "衛星を登録",
    registerHeading: "衛星を登録する",
    registerName: "名前（画面と資格情報に出る）",
    registerIdentifier: "識別子（衛星の説明書にあるもの。後から変えられない）",
    registerGo: "登録する",
    goneTitle: "外した衛星",
    goneLine: (name: string, identifier: string): string => `${name}（${identifier}）`,
    goneNote: "書いた記録は残っています。",
    actionFailed: "操作できませんでした。もう一度試してください。",
    unreachable: "サーバに届きませんでした。もう一度試してください。",
    refusal: {
      malformed:
        "識別子は、英小文字・数字・「-」の部分を「.」で 2 つ以上つないだ 64 文字までの形です（例: dev.example.booklog）",
      reserved: "「ashiato.」で始まる識別子は本体が使います",
      body_prefix: "「c03-」のような本体の名前の前置きで始まる識別子は使えません",
      name_invalid: "名前は 1〜40 文字です（前後の空白は数えません）",
      identifier_taken: "その識別子の衛星はもう登録してあります",
      name_taken: "同じ名前の衛星がもうあります（取り違えないよう別の名前にしてください）",
      builtin: "最初から登録されている衛星は外せません",
      removed: "その衛星はもう外してあります",
      wrong_password: "合言葉が違います",
      not_declared: "衛星がその向きで宣言していない種類です",
      unclassified: "未分類は承認できません",
      unknown_kind: "知らない種類です",
      not_reassignable: "その製品の種類は選び直せません",
      invalid_origin: "宣言の書き方が合っていません",
      invalid_body: "求めの形が合っていません",
      builtin_satellite: "最初から登録されている衛星は見送れません",
    } satisfies Record<RefusalKind, string>,
    labelInvalid: "資格情報の名前は 40 文字までです",
    /** 承認の欄（SatelliteApprovals.tsx。ST38 / design D9） */
    approvals: {
      title: "承認",
      pending: (n: string): string => `承認待ち ${n}`,
      revokeNote: "承認を取り消しても、それまでに衛星が持ち出した写しは戻らない",
      notDeclared: "宣言がまだ届いていません（資格情報を衛星に設定すると届きます）",
      noKinds: "宣言している種類はありません",
      read: "読む",
      write: "書く",
      writeWith: (origin: string): string => `書く（${origin}）`,
      origin: { collected: "収集した", authored: "本人が書いた", derived: "導き出した" } as Record<string, string>,
      state: { approved: "承認済み", pending: "承認待ち", dismissed: "見送り済み", not_approved: "承認していない" } as Record<string, string>,
      dismiss: "見送る",
      toggle: (kind: string, direction: string): string => `${kind} ${direction}`,
      confirmHeading: (kind: string, direction: string): string => `「${kind}」の${direction}を承認しますか`,
      password: "パスワード（画面の合言葉）",
      approve: "承認",
      sources: "含まれる論理ソース",
      noSources: "論理ソースはありません",
      fields: "含まれる欄",
      fieldLine: (source: string, part: string, path: string): string => `${source} の ${part} の ${path}`,
      foreign: {
        "photo-location": "撮影位置は「写真の位置」として扱います",
        location: "居た位置と URL の座標は「位置」として扱います",
      } as Record<string, string>,
    },
    /** マイアクティビティの製品の種類の欄（KindReassign.tsx。ST38 / design D9・D19） */
    reassign: {
      title: "マイアクティビティの製品の種類",
      lead: "製品ごとに今の種類を出します。未分類以外へ選び直すときは、承認と同じようにパスワードを入れ直します。",
      none: "製品はまだありません",
      choose: (product: string): string => `${product} の種類`,
      confirmHeading: (product: string, kind: string): string => `「${product}」を「${kind}」にしますか`,
      go: "決める",
      loadFailed: "種類の一覧を読み出せませんでした。",
    },
    /** 承認待ちの帯（ApprovalBand.tsx。ST38 / design D10） */
    band: (n: string): string => `衛星の承認待ち ${n}`,
  },

  /** 収集を種類と時刻を選んで止める（PausePanel.tsx / pauses.ts。issue #612） */
  pause: {
    title: "収集を止める",
    lead: "止めた時間の記録は残しません。再開した後にも入りません。ただし、止めた事が届く前にサーバに入っていた記録は、隠れるだけで、本文は残ります。",
    notes: [
      "写真と動画は携帯に残ります。Google の書き出しファイルから後で入る同じ種類の分も入りません。",
      "位置だけを止めても、写真に付いた撮影位置と、Google のほかの履歴（検索など）に付いた位置は、その記録と一緒に残ります。",
      "短く止めても丸ごと入らない物があります。アプリ利用の「1 日の集計」は止めた日の分が、週・月・年の集計は最後に使った時刻が止めた時間の中の分が、Google の書き出しファイルの訪問と移動は、止めた時間に少しでもかかる分が入りません。",
      "時間が来ると自動で再開します。過ぎた時間をさかのぼって止めることはできません。",
    ],
    kind: {
      location: "位置",
      media: "写真・動画・スクリーンショット",
      app_usage: "携帯のアプリ利用",
      pc_window: "PC のウィンドウ",
      pc_browser: "PC のブラウザ履歴",
    } as Record<string, string | undefined>,
    kindSeparator: "、",
    /** 止めた時間の印（稼働状況の格子と同じ形） */
    mark: "Ⅱ ",
    loadFailed: "止めている時間を読み出せませんでした。止めていないのではありません。",
    none: "いまは何も止めていません。",
    active: (kinds: string): string => `止めている: ${kinds}`,
    scheduled: (kinds: string): string => `これから止める: ${kinds}`,
    span: (from: string, to: string): string => `${from} 〜 ${to}`,
    /** 7 日を超える停止の一覧に添える */
    daysLeft: (days: number): string => `（あと約 ${days} 日）`,
    daysLong: (days: number): string => `（約 ${days} 日間）`,
    /** 7 日を超える停止を送る前の確かめ */
    longAsk: (kinds: string, to: string, days: number, left: number): string =>
      `${kinds}を、${to} まで、約 ${days} 日間止めます${left < 1 ? "" : `（終わりまで、あと約 ${left} 日）`}。その間の記録は残らず、再開した後にも戻りません。年と日付は合っていますか。`,
    longStop: "この長さで止める",
    longExtend: "この長さまで延ばす",
    longBack: "やめて直す",
    resume: "再開する",
    resumeOf: (kinds: string): string => `${kinds}を再開する`,
    resumed: (kinds: string): string => `再開しました: ${kinds}`,
    /** 別の停止がまだ続いている種類（再開した停止と重なっていた） */
    stillStopped: (done: string, kinds: string): string => `${done}。別の停止がまだ続いています: ${kinds}`,
    cancel: "取り消す",
    cancelOf: (kinds: string): string => `${kinds}の予定を取り消す`,
    cancelled: (kinds: string): string => `予定を取り消しました: ${kinds}`,
    extend: "延ばす",
    extendOf: (kinds: string): string => `${kinds}の終わりを延ばす`,
    extendTo: "終わりを延ばす先",
    extended: (kinds: string, to: string): string => `${to} まで延ばしました: ${kinds}`,
    what: "止める種類",
    when: "止める時間",
    fromNow: "今から",
    pickTimes: "日時を選ぶ",
    length: "長さ",
    hours: (n: number): string => `${n} 時間`,
    from: "始まり",
    to: "終わり",
    stop: "止める",
    chooseKind: "止める種類を選んでください",
    chooseTimes: "始まりと終わりを入れてください",
    endBeforeStart: "終わりは、始まりより後にしてください",
    started: (kinds: string, to: string): string => `${to} まで止めました: ${kinds}`,
    reserved: (kinds: string, from: string, to: string): string => `${from} 〜 ${to} に止めます: ${kinds}`,
    failed: "操作に失敗しました。もう一度お試しください。",
    refused: {
      clock_skew: "端末の時計がずれています。",
      past_start: "始まりが過ぎています。過ぎた時間はさかのぼって止められません。",
      invalid_range: "終わりは、始まりと今より後にしてください。",
      already_ended: "この停止はもう終わっています。",
      not_later: "今の終わりより後の時刻を選んでください。",
      unknown_pause: "この停止が見つかりません。",
    } as Record<string, string | undefined>,
    /** 稼働状況の見出しの横 */
    link: "収集を止める",
    linkUnknown: "止めているかを読み出せませんでした",
    linkActive: (kinds: string): string => `Ⅱ 止めている: ${kinds}`,
  },

  /** S-1 稼働状況（App.tsx） */
  coverage: {
    title: "収集が動いていたか",
    achievementFailed: "達成の読み出しに失敗しました。達成日数が 0 なのではありません。",
    coverageFailed: "稼働状況の読み出しに失敗しました。収集が止まったのではありません。",
    empty: "ソースが 1 本も返りませんでした。収集の状態は分かりません。",
    previousSource: "前のソース",
  },

  /** 成功条件 1 の達成（AchievementPanel.tsx） */
  achievement: {
    label: "成功条件 1 の達成",
    title: "収集が動いていた日数",
    met: "5 本すべてが対象の日の 95 % 以上",
    notMet: "対象の日の 95 % に届かないソースがある",
    separator: " — ",
    confirmed: "確定",
    provisional: "暫定",
    undecided: (notStarted: string[]): string =>
      `確定する日はまだ決まらない（収集を開始していないソースがある: ${notStarted.join("、")}）`,
    daysLeft: (days: number): string => `確定まであと ${days} 日`,
    colSource: "ソース",
    colAchieved: "動いていた日",
    colDenominator: "対象の日",
    colThreshold: "必要な日（95 %）",
    notStarted: "未開始",
    noTargetDays: "—",
  },

  /** 直近に置いた書庫の箱と、書庫のソースの最終日（LatestArchive.tsx / archives.ts。ST12） */
  archive: {
    title: "直近に置いた書庫",
    failed: "書庫の状態を読み出せませんでした（置いた書庫が無いのではありません）",
    loading: "書庫の状態を読み込み中…",
    reading: (file: string, inner: string, items: string, since: string): string =>
      `読んでいます: ${file} ${inner} ${items} 件まで（${since} から）`,
    place: {
      dedicated_inbox_unreadable: "専用のフォルダ",
      downloads_unreadable: "ダウンロードのフォルダ",
    } as Record<string, string>,
    anyPlace: "置き場",
    placeSeparator: "・",
    unreadablePlaces: (places: string): string => `${places} が読めません`,
    inboxNever: "取り込み器はまだ一度も動いていません",
    inboxStale: (days: number): string => `取り込み器の最後の確認: ${days} 日前`,
    pendingShape: (archives: number): string =>
      `形の確認を待っている書庫が ${archives} 冊あります`,
    pendingShapeHelpToggle: "どうすれば？",
    pendingShapeHelp:
      "新しい種類の書庫は、中身の形を本人が確かめるまで取り込みません。サーバの PC で tools/archive-shape.sh を走らせて形を見て、よければ tools/archive-shape.sh --confirm で印を置きます。",
    empty: "まだ書庫が置かれていません",
    unnamed: "名前の分からない書庫",
    unreadable: (name: string, seen: string, why: string): string => `${name}（${seen}）— 読めなかった書庫です（${why}）`,
    storeFailed: (name: string, seen: string): string =>
      `${name}（${seen}）— 格納に失敗しています（1 時間ごとに読み直します）`,
    alreadyRead: (name: string, seen: string, previously: string | null): string =>
      `${name}（${seen}）— 既に読んだ書庫です（${previously === null ? "前に読んだ時刻が分かりません" : `${previously} に読んだものと同じ中身`}）`,
    pendingLatest: (name: string, seen: string): string => `${name}（${seen}）— 形の確認を待っています`,
    read: (name: string, seen: string, inserted: number, duplicate: number, unreadable: number, paused: number): string =>
      `${name}（${seen}）— 入った ${inserted} · 既にあった ${duplicate} · 読めなかった ${unreadable}${paused > 0 ? ` · 止めていた時間なので入れなかった ${paused}` : ""}`,
    more: (hidden: number): string => `ほか ${hidden} 件`,
    /** 読めなかった理由の種別（design D7 の 4 つと、D8 の M8 が足した `file_unreadable` の 5 つ） */
    unreadableKind: {
      unsupported_format: "扱えない形式",
      broken_zip: "書庫が壊れている",
      file_unreadable: "ファイルを読み出せませんでした。置き直すか、ファイルの権限を確かめてください",
      html_only: "HTML しか入っていない",
      no_known_content: "読める中身が 1 つも無い",
    } as Record<string, string>,
    unknownReason: "理由は不明",
    notYet: "まだ無い",
    lastEvent: (day: string, days: number): string => `${day} まで（${days} 日前）`,
  },

  /** ソースごとの格子（CoverageGrid.tsx / coverage.ts） */
  grid: {
    succeeded: (named: string): string => ` — ${named} を引き継ぎ`,
    retired: (on: string | null): string => ` — ${on} に退役`,
    /** 書庫のソースの見出しに添える注記（ST12 / design D12） */
    archiveNote: (note: string): string => ` — ${note}`,
    /** 取り方と取得の間隔の添え書き（ST13 / design D10・D11）。見出しの `h2` の中に 1 つだけ置く */
    sourceNote: {
      every: (n: string, unit: string): string => `${n} ${unit}ごと`,
      unitSec: "秒",
      unitMin: "分",
      unitHour: "時間",
      trigger: {
        on_change: "変わったとき",
        authored: "本人が書いたとき",
        derived: "位置から導く",
        once: "始めたときに 1 回",
        manual: "手作業・2 か月ごと",
      } as Record<string, string | undefined>,
      /** 端末の位置が、収集アプリの休止の対象から外れていないとき、間隔の代わりに出す短い知らせ */
      pausable: "休止対象・アプリで外す",
      alertLeft: (days: string, on: string): string => `通知まで あと ${days} 日（最後の書庫 ${on} から）`,
      alertPassed: (on: string): string => `通知の日を過ぎた（最後の書庫 ${on} から）`,
      noArchive: "まだ書庫が無い",
      /** 見出しの名前の後ろに添える形（「 — 」で始め、2 つ以上は「 · 」で繋ぐ） */
      note: (...parts: string[]): string => ` — ${parts.join(" · ")}`,
    },
    collapse: "直近だけにする",
    showRetired: "退役したソースを見る",
    expand: "1 年ぶんを見る",
    week: (start: string): string => `${start} の週`,
    /** 8 状態の名前（FR-54）。週を選んだときにこの文字が出る */
    state: {
      recorded: "記録あり",
      alive_no_record: "動いていた・記録なし",
      alive_not_capturable: "動いていたが取れない状態だった",
      stopped: "意図的な停止",
      dropped: "破棄された期間",
      outage: "途絶",
      before_start: "導入前",
      retired: "退役",
    },
    /** 一部だけ止めた日の時間（issue #612）。丸ごと止めた日は状態の名前が言う */
    stoppedRange: (from: string, to: string): string => `意図的な停止（${from}〜${to}）`,
    droppedCount: (count: string): string => `— ${count} 件`,
    droppedRange: (count: string, from: string, to: string): string => `うち ${count} 件を破棄（${from}〜${to}）`,
    droppedRangeNoCount: (from: string, to: string): string => `破棄（${from}〜${to}）`,
    /** 取りこぼしの期間の理由ごとの文字（ST14 / design D23（仮））。1 日の画面（ST25）と同じ言葉 */
    gapReason: {
      retention: (span: string): string => `取得元に残っていない（${span}）`,
      clock_skew_abandoned: (span: string): string => `時計のずれで取れていない（${span}）`,
    } as Record<string, ((span: string) => string) | undefined>,
    /** 期間の書き方（破棄の `from〜to` と同じ区切り） */
    gapSpan: (from: string, to: string): string => `${from}〜${to}`,
    /** 知らない理由は理由の文字を付けない */
    gapUnknown: (span: string): string => `取りこぼし（${span}）`,
  },

  /** S-2 1 日の画面（DayView.tsx / stays.ts） */
  day: {
    /** 題は日付だけ（ST25。滞在だけの一覧ではなくなった） */
    title: (dateLabel: string): string => dateLabel,
    prev: "前の日",
    next: "次の日",
    pickDate: "日付を指定",
    failed: "1 日の並びの読み出しに失敗しました。滞在や記録が無いのではありません。",
    actionFailed: "操作に失敗しました。もう一度お試しください。",
    criteria: (radiusM: number, minMinutes: number): string =>
      `滞在は、半径 ${radiusM} m の中に ${minMinutes} 分以上とどまった時間です`,
    criteriaOthers: (labels: string[]): string => `（一部の滞在は ${labels.join("、")}で数えた）`,
    future: "まだ来ていない日です。",
    empty: "この日の滞在はありません。",
    listLabel: "1 日の並び",
    range: (start: string, end: string): string => `${start} – ${end}`,
    lengthAndRange: (long: string, range: string): string => `${long} ・ ${range}`,
    alsoRange: (range: string): string => ` ・ ${range}`,
    rowCriteria: (label: string): string => label,
    erased: (range: string): string => `消した ${range}`,
    restore: "戻す",
    /** 本文ごと消した区間の行（ST23 / design D12）。戻す操作も本文ごと消す操作も持たない */
    purged: (range: string): string => `本文ごと消した ${range}`,
    purgedLate: (n: number): string => `後から ${n} 件も本文ごと消した`,
    /** 本文ごと消した区間の下の消した行（CH08 / design D8） */
    nestedNoRestore: "本文ごと消した時間の中なので戻せません",
    notRestorable: "戻しても一覧に戻らないため、戻せません",
    purgeVisible: (n: number): string => `一覧に出ている重なる滞在 ${n} 件は残ります。後で作り直しで隠れたら、その本文も消えます`,
    purge: "本文ごと消す",
    purgeLoading: "消える件数を数えています…",
    purgeFailed: "消える件数を数えられませんでした。何も消していません。",
    purgeRefused: "消せませんでした。何も消していません。もう一度お試しください。",
    purgeChanged: "件数か止めた時間が変わりました。数え直した確認です。",
    purgeLabel: "本文ごと消す確認",
    purgeRange: (range: string): string => `${range} の本文を消します。戻せません。`,
    /** 止めた時間に隠れていて、一緒に消える記録（件数は `purgeCounts` に入っている） */
    purgePause: (range: string, p: { locations: number; histories: number; stays: number }): string =>
      `止めた時間 ${range} に隠れていた、位置 ${p.locations} 件・履歴 ${p.histories} 件・滞在 ${p.stays} 件も一緒に消えます。戻せません。`,
    /** 止めた時間に隠れたまま残る記録（件数は `purgeCounts` に入っていない） */
    purgeKept: (range: string, p: { locations: number; histories: number; stays: number }): string =>
      `止めた時間 ${range} に隠れている、位置 ${p.locations} 件・履歴 ${p.histories} 件・滞在 ${p.stays} 件は残ります。停止の反対側に滞在があれば、それも本文ごと消した時に、一緒に消えます。`,
    purgeCounts: (c: { stays: number; locations: number; archive_locations: number; archive_items: number; versions: number }): string =>
      `消えるもの: 滞在 ${c.stays} 件・位置 ${c.locations} 件・書庫の位置 ${c.archive_locations} 件・書庫の項目 ${c.archive_items} 件（前の版 ${c.versions} 件）。`,
    /** 消えずに残るもの（確認の `remains` の名前を引く。D16） */
    purgeRemainsLine: (kept: string[], trace: boolean): string =>
      `消えずに残るもの: ${kept.join("・")}。${trace ? "ディスクの痕跡は次の書き直し（毎晩 3:30）で消えます。" : ""}`,
    purgeRemains: {
      archive_copies: (copies: number): string => `書庫の写し ${copies} 個`,
      user_folder_archives: (): string => "本人のフォルダの書庫",
      export_files: (): string => "書き出したファイル",
    },
    move: (long: string): string => `移動 ${long}`,
    noRecord: (range: string): string => `記録なし ${range}`,
    /** どの行にも入らない時間の記録の行（ST25 / D19（仮）） */
    other: (range: string): string => `ほかの記録 ${range}`,
    /** 種類のしるし（線の輪の中の記号）。**文字に添えるだけ**で、読み上げには出さない（2026-10-12） */
    mark: { stay: "●", move: "➝", "no-record": "…", erased: "×", other: "◦" },
    /** ブラウザ履歴がまだ届いていない（ST25 / D10） */
    browserPending: (through: string): string => `ブラウザ 最後に届いたのは ${through}。それより後の訪問はまだ届いていない`,
    recordsLoading: "記録を読み込み中…",
    recordsFailed: "記録の読み出しに失敗しました。記録は失われていません。",
    recordsLabel: "開いた行の記録",
    /** 位置の記録の題（ST25 / D23（仮））。ソースの表示名（`携帯端末の位置`）ではなく「場所」と出す */
    locationTitle: "場所",
    detailLoading: "詳細を読み込み中…",
    detailFailed: "詳細の読み出しに失敗しました。滞在や記録は失われていません。",
    detailCount: (name: string, count: number): string => `${name} ${count} 件`,
    erase: "この滞在を消す",
    eraseConfirm: (count: number): string => `この滞在と一緒に消える位置の記録 ${count} 件です。消しますか？`,
    eraseYes: "消す",
    /** 「衛星に出さない」の印（ST24 / D15・D23（仮）・D25（仮））。衛星がまだ読むかどうかは書かない（D10） */
    withhold: "衛星に出さない",
    withholdRelease: "衛星に出さないを外す",
    withheldTag: "出さない",
    withholdReleaseConfirm: "この滞在とその時間の位置の印を外しますか。",
    withholdReleaseYes: "外す",
    withholdFailed: "印を付け外しできませんでした。印は元のままです。",
    /** 時刻順の記録 1 件・畳んだ行のまとめ・気分（ST24 Task 9 / D15・D31・D32・D33（仮））。外し方は書かない */
    withholdRecord: "出さない",
    withholdRecordRelease: "出さないを外す",
    withholdBySpan: "出さない（滞在の印）",
    withholdRecordConfirm: "この 1 件の印を外しますか。",
    withholdBulk: "まとめて衛星に出さない",
    /** まとめの途中で止まったとき。ここまでに付け外しできた分は残る（D31） */
    withholdBulkFailed: "途中で止まりました。ここまでに付け外しできた分は、そのまま残っています。",
    withholdBulkRelease: "まとめて衛星に出さないを外す",
    withholdBulkConfirm: (count: number): string => `${count} 件の印を外しますか。`,
    withholdDayFeelingConfirm: "この日の気分の印を外しますか。",
    withholdStayFeeling: "この滞在の気分",
    withholdStayFeelingConfirm: "この滞在の気分の印を外しますか。",
    /** 長さ（`3 時間 34 分` / `42 分`） */
    minutes: (m: number): string => `${m} 分`,
    hoursMinutes: (h: number, m: number): string => `${h} 時間 ${m} 分`,
    /** 基準（`半径 100 m・10 分`） */
    criteriaLabel: (radiusM: number, minMinutes: number): string => `半径 ${radiusM} m・${minMinutes} 分`,
    /** 日付（`2026 年 9 月 12 日`） */
    dateLabel: (y: number, mo: number, d: number): string => `${y} 年 ${mo} 月 ${d} 日`,
  },

  /** 1 日の画面の要約・取れていない時間・記録なしの事情・開いた中身（timeline.ts。ST25） */
  timeline: {
    /** 区切り */
    sep: " ・ ",
    topSep: " · ",
    lead: " — ",
    pc: "PC",
    phone: "スマホ",
    browser: "ブラウザ",
    archive: (name: string): string => `書庫: ${name}`,
    /** 要約のブラウザの行の頭（`ブラウザ 12 件`） */
    browserCount: (count: number): string => `ブラウザ ${count} 件`,
    archiveCount: (name: string, count: number): string => `書庫: ${name} ${count} 件`,
    reason: {
      before_start: "位置の収集を始める前",
      stopped: "止めていた",
      dropped: (n: number): string => `端末が破棄 ${n} 件`,
      archive: (n: number): string => `書庫に位置 ${n} 件`,
    },
    gap: {
      away: (range: string): string => `離席 ${range}`,
      stopped: (range: string): string => `PC 停止 ${range}`,
      excluded: (range: string, n: number): string => `除外 ${range}（${n} 件。本文なし）`,
      clockSkew: (range: string): string => `スマホ 時計のずれで取れていない ${range}`,
      retention: (range: string): string => `スマホ 取得元に残っていない ${range}`,
    },
    record: {
      away: "離席",
      stopped: "PC 停止",
      excluded: (n: number): string => `除外（${n} 件。本文なし）`,
      unavailable: (source: string): string => `${source} 取れていない`,
    },
    /** 地域の時刻（`（London 8:02）`） */
    region: (name: string, time: string): string => `（${name} ${time}）`,
    /** 畳んだ行の件数 */
    count: (n: number): string => `${n} 件`,
  },

  /** S-6 マスタ管理（MasterView.tsx / attributes.ts） */
  master: {
    title: "マスタ管理",
    tabAttributes: "個人属性",
    tabPlaces: "場所",
    failed: "個人属性を読み出せませんでした。個人属性は失われていません。",
    addKind: "種類を足す",
    rename: (name: string): string => `「${name}」の名前を変える`,
    stored: (name: string): string => `「${name}」に主張を積みました。`,
    notYet: "まだ書いていない",
    upcoming: (value: string, validFrom: string): string => `${value}（予定）・${validFrom}`,
    write: "書く",
    supersededCount: (n: number): string => `訂正で取り消した ${n} 件`,
    supersededMark: "（訂正で取り消し）",
    upcomingMark: "（予定）",
    note: (note: string): string => `補足: ${note}`,
    whatToWrite: "何を書くか",
    modeChange: "変わった",
    modeFix: "前の書き込みが間違っていた",
    whichToSupersede: "どの主張を取り消すか",
    supersedeTarget: "取り消す主張",
    claimOption: (value: string, validFrom: string): string => `${value} ／ ${validFrom}`,
    value: "値",
    none: "なし（その属性が終わった）",
    validFrom: "いつから",
    precision: { year: "年", month: "年月", day: "年月日", unknown: "分からない" },
    validFromYear: "いつから（年）",
    validFromMonth: "いつから（月）",
    validFromDay: "いつから（日）",
    noteField: "補足（任意）",
    noteLabel: "補足",
    noTarget: "取り消す主張を選んでください（この種類にはまだ主張がありません）",
    submit: "積む",
    decide: "決める",
    /** 「いつから」の読める文。精度を丸めない（深掘り C3） */
    validFromUnknown: "いつからかは分からない",
    validFromYearLabel: (y: number): string => `${y} 年から`,
    validFromMonthLabel: (y: number, m: number): string => `${y} 年 ${m} 月から`,
    validFromDayLabel: (y: number, m: number, d: number): string => `${y} 年 ${m} 月 ${d} 日から`,
    assertedAt: (at: string): string => `${at} に書いた`,
    /** 値の「なし」（その属性が終わった）。「まだ書いていない」と混ぜない */
    noneValue: "なし",
    rejection: {
      invalid_claim_value: "値が空です。値を入れるか「なし」を選んでください",
      invalid_valid_from: "「いつから」の日付が読めません",
      unknown_attribute_kind: "この種類が見つかりません。画面を読み直してください",
      invalid_supersedes: "取り消す主張が見つかりません。画面を読み直してください",
    },
    kindRejection: {
      empty_name: "名前を入れてください",
      duplicate_name: "その名前は、いまある種類と重なっています",
      unknown_kind: "この種類が見つかりません。画面を読み直してください",
    },
    /** 知らない種別で断られたときの文。種別の名前は文に入れず、添えた「詳しく」を開いたときだけ出す（CH31 R32） */
    rejectedOther: "受け付けられませんでした",
    unreachable: "サーバに届きませんでした。入力はそのまま残っています",
    /** 場所（ST21。PlacesView.tsx / PlaceForms.tsx / PlaceBand.tsx / places.ts） */
    places: {
      section: "場所",
      add: "場所を足す",
      failed: "場所を読み出せませんでした。場所は失われていません。",
      empty: "場所がまだありません。",
      changeName: "名前を変える",
      changeRadius: "広さを変える",
      changeCoord: "座標を変える",
      neverStayed: "まだ居たことが無い",
      lastDay: (day: string): string => `最後に居た日 ${day}`,
      radius: (m: number): string => `広さ ${m} m`,
      /** 1 行に並べる項目の区切り */
      sep: " · ",
      previous: (n: number, open: boolean): string => `前の名前・座標 ${n} ${open ? "▾" : "▸"}`,
      previousName: (name: string): string => `前の名前: ${name}`,
      band: "24 区分の帯（0 時台から 23 時台）",
      candidatesFailed: "居た所を読み出せませんでした。居た所は失われていません。",
      candidatesEmpty: "居た所がまだありません。",
      rest: (n: number): string => `残り ${n} か所`,
      radiusLegend: "広さ",
      meters: (m: number): string => `${m} m`,
      candidateMeta: (count: number, first: string, last: string): string => `${count} 件 · ${first} 〜 ${last}`,
      giveName: "名前を付ける",
      name: "名前",
      noteField: "補足（任意）",
      noteLabel: "補足",
      register: "登録する",
      change: "変える",
      newCoord: "新しい座標（名前の無い居た所から）",
      coordOption: (coord: string, total: string, last: string): string => `${coord} · ${total} · 最後に居た日 ${last}`,
      coordReason: "座標を変える理由",
      coordFix: "前の座標が間違っていた",
      coordMove: "この場所が移った",
      validFrom: "いつから",
      moveNote: (name: string): string => `前の座標で居た時間も「${name}」のまま`,
      hours: (n: number): string => `${n} 時間`,
      minutes: (n: number): string => `${n} 分`,
      fixed: "直した",
      upcoming: "予定",
      upcomingFrom: (date: string): string => `予定（${date} から）`,
      beforeMove: "移る前",
      beforeMoveUntil: (date: string): string => `移る前（〜${date}）`,
      rejection: {
        invalid_place_name: "名前が空です。名前を入れてください",
        invalid_radius: "広さが範囲の外です",
        invalid_valid_from: "「いつから」の日付が読めません",
        unknown_place: "この場所が見つかりません。画面を読み直してください",
        invalid_coord_supersedes: "直す座標が見つかりません。画面を読み直してください",
        invalid_coord_change: "この場所の座標の変え方が合いません。画面を読み直してください",
        invalid_coordinate: "座標が読めません",
        place_id_taken: "場所を作れませんでした。もう一度「登録する」を押してください",
      },
      /** 知らない種別で断られたときの文。種別の名前は文に入れず、添えた「詳しく」を開いたときだけ出す（CH31 R32） */
      rejectedOther: "受け付けられませんでした",
    },
  },

  /** 毎日の気分（feelings.ts / FeelView.tsx。ST17） */
  feel: {
    /** 快–不快の言葉（-2〜+2）。色で分けず、数値と言葉で出す（深掘り C1） */
    valenceWord: {
      "-2": "とても不快",
      "-1": "不快",
      "0": "どちらでもない",
      "1": "快",
      "2": "とても快",
    } as Record<string, string>,
    /** 暦の記入あり（日の記録が無く滞在にだけある日）/ 未記入の印 */
    markStayOnly: "滞",
    markMissing: "未",

    /** S-3 主観入力の画面（FeelView.tsx。design D12） */
    title: (dateLabel: string): string => dateLabel,
    backToDay: (month: number, day: number): string => `← ${month} 月 ${day} 日の一覧へ戻る`,
    leaveTitle: "送っていない入力があります。移ると、この画面から消えます。捨てて移りますか",
    leaveDetail: (parts: string[]): string => `送れていないもの: ${parts.join("、")}。`,
    /** 離れる前の確かめに並べる「送れていないもの」（CH31 R29） */
    leavePart: { note: "ひとこと", value: "快–不快と元気さの値", pending: "送り直しを待つ記録" },
    leaveDiscard: "捨てて移る",
    leaveStay: "このまま残る",
    prevMark: "‹",
    nextMark: "›",
    prevDay: "前の日へ",
    nextDay: "次の日へ",
    loading: "読み込み中…",
    loadFailed: "気分を読み出せませんでした（書いていない、という意味ではありません）",
    invalidDate: (raw: string): string => `日付が読めません（${raw}）。`,
    toToday: "今日の気分を書く",
    valenceQuestion: "この日はどう感じましたか（快–不快）",
    valenceGroup: "快–不快",
    valenceButton: (signed: string, word: string): string => `${signed} ${word}`,
    energyLabel: "元気さ（任意）",
    energyGroup: "元気さ",
    energyButton: (signed: string): string => `元気さ ${signed}`,
    noteLabel: "ひとこと（任意）",
    notePlaceholder: "例: 久しぶりに走った",
    keepNote: "ひとことを残す",
    noteOver: (n: string, max: string): string => `${n} / ${max} 文字 · 長すぎます`,
    resend: "もう一度送る",
    saved: (value: string, at: string, date: string): string => `保存しました: ${value} · 記入 ${at}（対象の日 ${date}）`,
    keptAsReview: "振り返りとして残しました",
    held: (max: string): string => `ひとことが長すぎるので保存していません（${max} 文字まで）`,
    unreachable: "サーバに届きませんでした。選んだ値とひとことはそのまま残っています",
    rejection: {
      invalid_note: (max: string): string => `ひとことが長すぎます（${max} 文字まで）`,
      invalid_note_control: "ひとことに使えない文字（制御文字）が入っています。その文字を消してください",
      invalid_feeling_target: "この日（滞在）には書けませんでした。画面を読み直してください",
    },
    /** 知らない種別で断られたときの文。種別の名前は文に入れず、添えた「詳しく」を開いたときだけ出す（CH31 R32） */
    rejectedOther: "受け付けられませんでした",
    otherSide: (phase: string, value: string): string => `${phase}に書いた: ${value}`,
    phaseWord: { before: "前", after: "後" } as Record<string, string>,
    history: (n: number): string => `書き直した履歴 ${n} 件`,
    historyRow: {
      energy: (signed: string): string => `元気さ ${signed}`,
      note: (note: string, cut: boolean): string => `「${note}${cut ? "…" : ""}」`,
      writtenAt: (at: string): string => `記入 ${at}`,
    },
    historySeparator: " · ",
    at: (mo: number, d: number, hm: string): string => `${mo} 月 ${d} 日 ${hm}`,

    /** 滞在の行（FeelParts.tsx。design D13） */
    staysHeading: "滞在ごとの気分",
    staysLoading: "滞在を読み込み中…",
    staysNone: "この日の滞在はありません",
    staysFailed: "滞在を読み出せませんでした（滞在が無い、という意味ではありません）",
    stayRange: (from: string, to: string): string => `${from} – ${to}`,
    stayGroup: (range: string): string => `滞在 ${range} の快–不快`,
    carriedFrom: "前の日から",
    hiddenStays: (n: number): string => `消した滞在の気分 ${n} 件（ここには出しません）`,
    savedStay: (value: string, at: string, range: string): string => `保存しました: ${value} · 記入 ${at}（滞在 ${range}）`,

    /** 1 日の画面（S-2）の頭の欄と滞在の行（DayFeeling.tsx。design D14 / D20） */
    dayLabel: (value: string): string => `気分 ${value}`,
    dayValue: (signed: string, word: string): string => `${signed} ${word}`,
    dayStays: (n: number): string => `滞在ごとに ${n} 件`,
    dayNoValence: "記入あり",
    dayMissing: "未記入",
    dayBeforeStart: "使い始める前",
    dayFuture: "これから",
    dayLoading: "読み込み中…",
    dayFailed: "気分を読み出せませんでした",
    dayWrite: "書く",

    /** 暦（design D14） */
    calendarHeading: "この 30 日",
    calendarFailed: "暦を読み出せませんでした（未記入、という意味ではありません）",
    weekdays: ["日", "月", "火", "水", "木", "金", "土"] as readonly string[],
    calendarDay: (date: string, state: string): string => (state === "" ? date : `${date} ${state}`),
    calendarState: {
      recorded: "記入あり",
      missing: "未記入",
      before_start: "使い始める前",
      future: "これから",
    } as Record<string, string>,

    /** 通知の時刻（design D10） */
    reminderHeading: "通知の時刻",
    reminderCurrent: (at: string): string => `いまの通知の時刻: ${at}`,
    reminderUnknown: "いまの通知の時刻を読み出せませんでした",
    reminderLabel: "時刻（時:分）",
    reminderSave: "通知の時刻を保存",
    reminderSaved: (at: string): string => `通知の時刻を ${at} にしました`,
    reminderNotSaved: "通知の時刻を保存できませんでした。入れた時刻はそのまま残っています",
  },

  /** 稼働状況の「原本の確かめ」の欄（OriginalsCheckPanel.tsx。#611） */
  originalsCheck: {
    title: "原本の確かめ",
    explain: "受け取った写真と動画の原本が、置いた時の中身のまま残っているかを毎週確かめます",
    loading: "原本の確かめの結果を読み込み中…",
    failed: "原本の確かめの結果を読み出せませんでした（問題が無いのではありません）",
    never: "まだ一度も確かめ終えていません",
    last: (at: string, checked: number): string => `最後に確かめ終えた時刻 ${at}（原本 ${checked} 件）`,
    unreadable: (since: string): string => `${since} から原本の置き場を読めません。置き場のドライブがつながっているか確かめてください。つながっているのに出るときは、置き場が別のフォルダになったか、原本が失われています（docs/storage.md）`,
    none: "食い違いはありません",
    found: (count: number): string => `食い違い ${count} 件。バックアップの写しから戻せます（写しは 30 日で消えます。手順は docs/storage.md）。戻すと 1 時間ほどで一覧から消えます`,
    more: (count: number): string => `ほか ${count} 件`,
    problem: { missing: "ありません", changed: "中身が変わっています", unreadable: "読めません" } as Record<string, string>,
    /** `hidden`: 収集を止めた時間の物なので、ほかの画面には出ない（issue #612） */
    item: (source: string, at: string, paths: string[], problem: string, hidden: boolean): string =>
      `${source}・${at} 撮影・${paths.join(" か ")}: ${problem}${hidden ? "（収集を止めた時間の物。記録は隠してあり、ほかの画面には出ません）" : ""}`,
  },

  /** 稼働状況の「原本の置き場」の欄（MediaStoragePanel.tsx / mediaStorage.ts。CH30 / design D10） */
  mediaStorage: {
    title: "原本の置き場",
    loading: "原本の置き場を読み込み中…",
    failed: "原本の置き場の状態を読み出せませんでした（問題が無いのではありません）",
    level: {
      ok: "空きに余裕があります",
      soon: "空きが少なくなってきました",
      backup_stopped: "バックアップが止まる下限を割っています",
      refusing: "空き不足で原本の受け取りを断っています",
    } as Record<string, string>,
    levelUnknown: (level: string): string => `空きの状態: ${level}`,
    procedure: (doc: string): string => `手順は ${doc} にあります`,
    refusing: (since: string, count: number): string =>
      `${since} から原本の受け取りを断っています（断った回数 ${count} 回。受け取り済みかの問い合わせと送り直しも数えます）。記録は受け取り続けています。断った原本は携帯に残り、空きが戻ったあとの送り直しで届きます`,
    noDrives: "監視しているドライブがありません",
    role: { original: "原本", backup: "バックアップ" } as Record<string, string>,
    roleSeparator: "・",
    drive: (name: string, roles: string, free: string, total: string): string =>
      `${name}（${roles}）空き ${free} / ${total}`,
    line: {
      original: "原本を断る下限",
      backup: "バックアップが止まる下限",
    } as Record<string, string>,
    lineText: (label: string, threshold: string, left: string): string => `${label} ${threshold} まで${left}`,
    notDecreasing: "（減っていません）",
    passed: "（もう割っています）",
    daysLeft: (days: number, estimated: boolean): string => `あと ${days} 日${estimated ? "（見積もり）" : ""}`,
    estimatedNote: "30 日ぶんの空きの記録がまだ無いので、置いた原本の量から見積もっています",
    growth: (yearly: string, guide: string): string => `年あたりの増え方 ${yearly}（目安: 年 ${guide}）`,
    sourcesHeading: "ソースごとの原本",
    sourceName: {
      "c01-photo": "写真",
      "c01-screenshot": "スクリーンショット",
      "c01-image": "カメラ以外の画像",
      "c01-video": "動画",
    } as Record<string, string>,
    source: (name: string, records: number, stored: string, waiting: number): string =>
      `${name}: 記録 ${records} 件 / 原本 ${stored} / 待ち ${waiting} 件`,
    sourceNoOriginal: (name: string, records: number): string => `${name}: 記録 ${records} 件`,
    stored: (count: number, bytes: string): string => `${count} 件 ${bytes}`,
    missingReason: {
      vanished: "端末から消えた",
      changed: "変わった",
      unreadable: "読めなかった",
      too_large: "大きすぎた",
      record_dropped: "記録が破棄された",
      record_rejected: "記録が断られた",
      record_missing: "記録が無い",
    } as Record<string, string>,
    missingItem: (reason: string, count: number): string => `${reason} ${count} 件`,
    /** 欠けの 1 行（見出しと、理由ごとの件数を「 / 」で並べたもの） */
    missingLine: (items: string[]): string => `欠け: ${items.join(" / ")}`,
    /** 動画の長さ（`m 分 s 秒`） */
    duration: (min: number, sec: number): string => `${min} 分 ${sec} 秒`,
    tooLargeHeading: (count: number): string => `1 GiB を超えて送れない動画 ${count} 件（携帯の中にだけあります）`,
    tooLargeNone: "1 GiB を超えて送れない動画はありません",
    tooLargeItem: (at: string, size: string, duration: string): string => `${at} 撮影 / ${size} / ${duration}`,
    unknownValue: "不明",
  },
};

/** 文言の表の形。言語を足すときはこの形を満たす表を作る。 */
export type Messages = typeof ja;

/** 画面ごとの文言を引く。 */
export function msg<K extends keyof Messages>(screen: K): Messages[K] {
  return ja[screen];
}
