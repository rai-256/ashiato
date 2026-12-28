// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect, useState } from "react";
import { useScheme } from "./scheme";
import { parseServerAlerts, SERVER_ALERTS_CHANGED, serverAlertText, type ServerAlertLine } from "./serverAlerts";
import { font, SCHEMES, SPACE, tone, TYPE } from "./tokens";

/**
 * 見出しの上のサーバの異常の帯（CH39 / design D10（仮））。頁を開いたとき 1 回だけ問い合わせる
 * （戻せるかの試しが終わったときだけ、もう一度。設定の行と食い違わないように。#610）。
 * 端末識別子を付けない（付けると「届けた」が台帳に残る）。判定待ちと、初めの 1 回の失敗では出さない。読み直しの失敗では前の表示を残す。
 * リンクは置かない（画面にバックアップの状態の頁が無い）。
 */
export function ServerAlertBand(): React.ReactElement | null {
  const c = SCHEMES[useScheme()];
  const [lines, setLines] = useState<ServerAlertLine[] | null>(null);
  useEffect(() => {
    let latest = 0;
    const load = (): void => {
      const seq = ++latest;
      fetch("/api/server-alerts")
        .then(async (response) => {
          if (!response.ok) throw new Error(`status_${response.status}`);
          const parsed = parseServerAlerts(await response.json());
          if (seq === latest) setLines(parsed);
        })
        .catch(() => {
          // 読めなければ前の表示を残す（初めの 1 回なら出さない）。読み直しの失敗で、出ている異常を消さない
        });
    };
    load();
    window.addEventListener(SERVER_ALERTS_CHANGED, load);
    return () => {
      latest = -1;
      window.removeEventListener(SERVER_ALERTS_CHANGED, load);
    };
  }, []);
  if (lines === null) return null;
  return (
    <div
      role="status"
      data-testid="server-alert-band"
      style={{ background: tone(c.surface2), color: tone(c.text), font: font(TYPE.body, 600), padding: `${SPACE.rowY}px ${SPACE.page}px`, boxSizing: "border-box", width: "100%", overflowWrap: "anywhere" }}
    >
      {lines.map((line) => (
        <div key={line.alertId}>{serverAlertText(line)}</div>
      ))}
    </div>
  );
}
