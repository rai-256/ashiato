// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useCallback, useEffect, useRef, useState } from "react";
import { msg } from "./messages";
import { APPROVALS_CHANGED, bandText, listSatellites } from "./satellites";
import { FOCUS_ATTR, useScheme } from "./scheme";
import { font, MIN_TARGET_PX, SCHEMES, SPACE, tone, TYPE } from "./tokens";

/**
 * 承認待ちの帯（ST38 / design D10）。承認待ちが 1 件以上あるあいだ、どの頁でも見出しの上に「衛星の承認待ち N」を出す。
 *
 * **読み直すのは、画面を開いたとき・頁を移るたび（`hashchange`）・承認と見送ると取り消しと衛星を外した後（`APPROVALS_CHANGED`）。**
 * 読めなかったときは帯を出さない（件数が分からないのに 0 とは言わないが、帯は設定の節にも件数があるので画面は止めない）。
 */
export function ApprovalBand(): React.ReactElement | null {
  const c = SCHEMES[useScheme()];
  const [total, setTotal] = useState(0);
  // 読み直しが重なったら、最後に出した求めの答えだけを使う（古い答えが後から着いても件数を戻さない。R14）
  const latest = useRef(0);

  const refresh = useCallback((): void => {
    const seq = ++latest.current;
    listSatellites()
      .then((l) => {
        if (seq === latest.current) setTotal(l.pending_total);
      })
      .catch(() => {
        if (seq === latest.current) setTotal(0);
      });
  }, []);

  useEffect(() => {
    refresh();
    window.addEventListener("hashchange", refresh);
    window.addEventListener(APPROVALS_CHANGED, refresh);
    return () => {
      window.removeEventListener("hashchange", refresh);
      window.removeEventListener(APPROVALS_CHANGED, refresh);
    };
  }, [refresh]);

  const text = bandText(total, msg("satellites").band);
  if (text === null) return null;
  return (
    <div
      role="status"
      data-testid="approval-band"
      style={{ background: tone(c.surface2), color: tone(c.text), font: font(TYPE.body, 600), padding: `${SPACE.rowY}px ${SPACE.page}px`, boxSizing: "border-box", width: "100%", overflowWrap: "anywhere" }}
    >
      <a
        href="#/settings/satellites"
        {...{ [FOCUS_ATTR]: "" }}
        style={{ color: "inherit", textDecoration: "underline", textUnderlineOffset: 3, display: "inline-flex", alignItems: "center", minHeight: MIN_TARGET_PX }}
      >
        {text}
      </a>
    </div>
  );
}
