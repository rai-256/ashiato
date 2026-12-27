// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { msg } from "./messages";
import { tokyoMinute } from "./OutageBand";

/** 画面が知っている種類と、その種類が属する領域。 */
const KINDS = ["backup_stale", "backup_chosen_unavailable", "backup_unreadable", "backup_off", "backup_off_long", "offsite_off", "offsite_off_long", "offsite_no_source", "restore_trial_due"] as const;
const DOMAINS: Record<(typeof KINDS)[number], "backup" | "offsite" | "restore_trial"> = {
  backup_stale: "backup",
  backup_chosen_unavailable: "backup",
  backup_unreadable: "backup",
  backup_off: "backup",
  backup_off_long: "backup",
  offsite_off: "offsite",
  offsite_off_long: "offsite",
  offsite_no_source: "offsite",
  restore_trial_due: "restore_trial",
};

/** 帯に出すサーバの異常の 1 件。 */
export type ServerAlertLine = { alertId: number; kind: (typeof KINDS)[number]; lastSuccessAt: string | null };

/**
 * `GET /server-alerts` の応答から、帯に出す件を取り出す（CH39 / design D10（仮））。
 * `ready` で知っている領域・種類の件が 1 件以上のときだけ値を返す。判定待ち・形が違う応答は `null`。
 * 知らない件と読めない件は飛ばし、残りは出す。時刻の欄が日時として読めない件は飛ばす
 * （「まだ一度も取れていません」と読み替えると嘘になる）。
 */
export function parseServerAlerts(body: unknown): ServerAlertLine[] | null {
  if (typeof body !== "object" || body === null) return null;
  const b = body as { status?: unknown; alerts?: unknown };
  if (b.status !== "ready" || !Array.isArray(b.alerts)) return null;
  const lines: ServerAlertLine[] = [];
  for (const a of b.alerts as unknown[]) {
    if (typeof a !== "object" || a === null) continue;
    const r = a as { alert_id?: unknown; domain?: unknown; kind?: unknown; last_success_at?: unknown };
    const kind = KINDS.find((k) => k === r.kind);
    if (typeof r.alert_id !== "number" || kind === undefined || r.domain !== DOMAINS[kind]) continue;
    const at = r.last_success_at;
    if (at !== null && (typeof at !== "string" || Number.isNaN(Date.parse(at)))) continue;
    lines.push({ alertId: r.alert_id, kind, lastSuccessAt: at });
  }
  return lines.length === 0 ? null : lines;
}

/** 帯の 1 行の文面「<題>（<本文>）」（D7（仮））。日時は `Asia/Tokyo`。 */
export function serverAlertText(line: ServerAlertLine): string {
  const m = msg("serverAlert");
  const words = m[line.kind];
  return m.line(words.title, words.body(line.lastSuccessAt === null ? null : tokyoMinute(line.lastSuccessAt)));
}
