// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { msg } from "./messages";
import { tokyoMinute } from "./OutageBand";

/** 帯が一覧を読み直すための合図（ブラウザの中だけ）。戻せるかの試しが終わると、知らせが変わる（#610）。 */
export const SERVER_ALERTS_CHANGED = "ashiato:server-alerts-changed";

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

/** 原本の確かめ（#611）の種類と領域。 */
const ORIGINALS = {
  originals_mismatch: "originals",
  originals_unreadable: "originals_check",
  originals_check_stale: "originals_check",
} as const;
const ORIGINAL_KINDS = Object.keys(ORIGINALS) as (keyof typeof ORIGINALS)[];

type Kind = (typeof KINDS)[number] | keyof typeof ORIGINALS;
const DOMAIN_OF: Record<Kind, string> = { ...DOMAINS, ...ORIGINALS };

/** 試す時期の知らせで、まだ戻せていない訳（#610）。 */
const STANDINGS = ["never", "failed", "replaced"] as const;

/** 帯に出すサーバの異常の 1 件。 */
export type ServerAlertLine = { alertId: number; kind: Kind; lastSuccessAt: string | null; trialStanding?: (typeof STANDINGS)[number] };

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
    const r = a as { alert_id?: unknown; domain?: unknown; kind?: unknown; last_success_at?: unknown; trial_standing?: unknown };
    const kind = [...KINDS, ...ORIGINAL_KINDS].find((k) => k === r.kind);
    if (typeof r.alert_id !== "number" || kind === undefined || r.domain !== DOMAIN_OF[kind]) continue;
    const at = r.last_success_at;
    if (at !== null && (typeof at !== "string" || Number.isNaN(Date.parse(at)))) continue;
    const trialStanding = STANDINGS.find((standing) => standing === r.trial_standing);
    lines.push({ alertId: r.alert_id, kind, lastSuccessAt: at, ...(trialStanding === undefined ? {} : { trialStanding }) });
  }
  return lines.length === 0 ? null : lines;
}

/** 帯の 1 行の文面「<題>（<本文>）」（D7（仮））。日時は `Asia/Tokyo`。 */
export function serverAlertText(line: ServerAlertLine): string {
  const m = msg("serverAlert");
  const at = line.lastSuccessAt === null ? null : tokyoMinute(line.lastSuccessAt);
  if (line.kind === "restore_trial_due") return m.line(m.restore_trial_due.title, m.restore_trial_due.body(at, line.trialStanding));
  const words = m[line.kind];
  return m.line(words.title, words.body(at));
}
