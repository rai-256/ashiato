// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { useEffect, useState } from "react";
import { msg } from "./messages";
import { FOCUS_ATTR, useScheme } from "./scheme";
import { font, MIN_TARGET_PX, SCHEMES, SPACE, tone, TYPE } from "./tokens";
import { useLeave } from "./leave";

/** 途切れの 1 件。記録の中身は持たない（表示名・最後の時刻・理由だけ読む）。 */
export type OutageLine = { displayName: string; at: string; reason: "stopped" | "not_sending" };

/**
 * `GET /outages` の応答から、帯に出す件を取り出す（CH35 / design D9（仮））。
 * `ready` で読める件が 1 件以上のときだけ値を返す。判定を待っている間・形が違う応答は `null`。
 * 読めない 1 件（表示名か時刻が無い・時刻が日時として読めない）は飛ばし、残りの件は出す
 * （1 件のために全部を隠さない・読めない時刻で頁ごと落とさない。review/code.md R13・R14）。
 * 理由の欄が無い（古いサーバ）1 件は `stopped` と読む。
 */
export function parseOutages(body: unknown): OutageLine[] | null {
  if (typeof body !== "object" || body === null) return null;
  const b = body as { status?: unknown; outages?: unknown };
  if (b.status !== "ready" || !Array.isArray(b.outages)) return null;
  const lines: OutageLine[] = [];
  for (const o of b.outages as unknown[]) {
    if (typeof o !== "object" || o === null) continue;
    const r = o as { display_name?: unknown; last_alive_at?: unknown; reason?: unknown };
    if (typeof r.display_name !== "string" || typeof r.last_alive_at !== "string") continue;
    if (Number.isNaN(Date.parse(r.last_alive_at))) continue;
    lines.push({ displayName: r.display_name, at: r.last_alive_at, reason: r.reason === "not_sending" ? "not_sending" : "stopped" });
  }
  return lines.length === 0 ? null : lines;
}

/** `M/D HH:mm`（Asia/Tokyo）。 */
export function tokyoMinute(iso: string): string {
  const parts = new Intl.DateTimeFormat("en-GB", { timeZone: "Asia/Tokyo", month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit", hourCycle: "h23" }).formatToParts(new Date(iso));
  const get = (type: string): string => parts.find((p) => p.type === type)?.value ?? "";
  return `${Number(get("month"))}/${Number(get("day"))} ${get("hour")}:${get("minute")}`;
}

/** 帯の 1 行の文面（D11（仮））。 */
export function outageText(line: OutageLine): string {
  const m = msg("outage");
  return m.line(line.displayName, tokyoMinute(line.at), line.reason === "not_sending" ? m.notSending : m.stopped);
}

/**
 * 見出しの上の途切れの帯（CH35 / design D9（仮））。頁を開いたとき 1 回だけ問い合わせる。
 * 端末識別子を付けない（付けると「届けた」が台帳に残る）。失敗・判定待ちのときは出さない。
 */
export function OutageBand(): React.ReactElement | null {
  const c = SCHEMES[useScheme()];
  const { requestLeave } = useLeave();
  const [lines, setLines] = useState<OutageLine[] | null>(null);
  useEffect(() => {
    let alive = true;
    fetch("/api/outages")
      .then(async (response) => {
        if (!response.ok) throw new Error(`status_${response.status}`);
        const parsed = parseOutages(await response.json());
        if (alive) setLines(parsed);
      })
      .catch(() => {
        if (alive) setLines(null);
      });
    return () => {
      alive = false;
    };
  }, []);
  if (lines === null) return null;
  return (
    <div
      role="status"
      data-testid="outage-band"
      style={{ background: tone(c.surface2), color: tone(c.text), font: font(TYPE.body, 600), padding: `${SPACE.rowY}px ${SPACE.page}px`, boxSizing: "border-box", width: "100%", overflowWrap: "anywhere" }}
    >
      {lines.map((line) => (
        <div key={`${line.displayName}\n${line.at}`}>{outageText(line)}</div>
      ))}
      <a
        href="#/coverage"
        {...{ [FOCUS_ATTR]: "" }}
        // 帯の文字色を受け継ぎ、押せる高さの下限を保つ（NFR-18・NFR-19。review/code.md R30）
        style={{ color: "inherit", textDecoration: "underline", textUnderlineOffset: 3, display: "inline-flex", alignItems: "center", minHeight: MIN_TARGET_PX }}
        onClick={(event) => {
          if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey || event.button !== 0) return;
          event.preventDefault();
          requestLeave(() => { window.location.hash = "#/coverage"; });
        }}
      >
        {msg("outage").toCoverage}
      </a>
    </div>
  );
}
