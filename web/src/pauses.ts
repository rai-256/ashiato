// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 収集を種類と時刻を選んで止める（issue #612）。形は `crates/server/src/pause.rs` が正典（契約は `docs/openapi.json`）。
 * 画面の時刻はどこでも `Asia/Tokyo`。入力欄（`datetime-local`）の値もブラウザの時間帯に依らずそう読む。
 */
import { msg } from "./messages";
import { DAY_TZ } from "./tokens";

const m = msg("pause");

export const PAUSE_KINDS = ["location", "media", "app_usage", "pc_window", "pc_browser"] as const;
export type PauseKind = (typeof PAUSE_KINDS)[number];

export type OpenPause = {
  pause_id: string;
  kinds: PauseKind[];
  state: "active" | "scheduled";
  start_at: string;
  end_at: string;
};

/** `GET /pauses` のうち画面が読む分。形が違えば `null`（「止めていない」と取り違えない）。 */
export function parseOpenPauses(body: unknown): OpenPause[] | null {
  const open = (body as { open?: unknown } | null)?.open;
  if (!Array.isArray(open)) return null;
  const ok = open.every((p: unknown) => {
    const x = p as Partial<OpenPause> | null;
    return (
      typeof x?.pause_id === "string" &&
      Array.isArray(x.kinds) &&
      (x.state === "active" || x.state === "scheduled") &&
      !Number.isNaN(Date.parse(x.start_at ?? "")) &&
      !Number.isNaN(Date.parse(x.end_at ?? ""))
    );
  });
  return ok ? (open as OpenPause[]) : null;
}

export async function readOpenPauses(): Promise<OpenPause[]> {
  const res = await fetch("/api/pauses");
  if (!res.ok) throw new Error(`status_${res.status}`);
  const open = parseOpenPauses(await res.json());
  if (open === null) throw new Error("shape");
  return open;
}

export type PauseOp =
  | { action: "start"; kinds: PauseKind[]; start_at: string | null; end_at: string }
  | { action: "extend"; end_at: string }
  | { action: "resume" };

/** 操作 1 回を送る。受け付けられれば `null`、断られたら画面に出す文。`id` は送り直しでも同じ値を渡す。 */
export async function sendPauseOp(op: PauseOp, pauseId: string, id: string): Promise<string | null> {
  try {
    const res = await fetch("/api/pauses", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify([{ id, user_id: "00000000-0000-0000-0000-000000000000", pause_id: pauseId, ...op }]),
    });
    const body = (await res.json()) as { accepted?: boolean; error?: string | null }[];
    const result = Array.isArray(body) ? body[0] : undefined;
    if (result?.accepted === true) return null;
    const why = result?.error ?? "";
    return Object.hasOwn(m.refused, why) ? (m.refused[why] ?? m.failed) : m.failed;
  } catch {
    return m.failed;
  }
}

function parts(at: Date): Record<string, string> {
  return Object.fromEntries(
    new Intl.DateTimeFormat("en-GB", {
      timeZone: DAY_TZ,
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      hourCycle: "h23",
    })
      .formatToParts(at)
      .map((p) => [p.type, p.value]),
  );
}

/** `datetime-local` の値（`YYYY-MM-DDTHH:MM`。`Asia/Tokyo`）。 */
export function toInput(at: Date): string {
  const p = parts(at);
  return `${p.year}-${p.month}-${p.day}T${p.hour}:${p.minute}`;
}

/** `datetime-local` の値を瞬間にする。空・読めない値は `null`。`Asia/Tokyo` は夏時間を持たない +9:00。 */
export function fromInput(value: string): Date | null {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/.test(value)) return null;
  const at = new Date(`${value.slice(0, 16)}:00+09:00`);
  return Number.isNaN(at.getTime()) ? null : at;
}

/** `12/27 15:00`。ちょうど 0 時の終わりは前の日の `24:00` と書く（`26 日まで止める` を `27 日 0:00` と読ませない）。 */
export function momentText(iso: string, end = false): string {
  const at = new Date(iso);
  const p = parts(at);
  if (end && p.hour === "00" && p.minute === "00") {
    const before = parts(new Date(at.getTime() - 60_000));
    return `${Number(before.month)}/${Number(before.day)} 24:00`;
  }
  return `${Number(p.month)}/${Number(p.day)} ${p.hour}:${p.minute}`;
}

export const kindNames = (kinds: PauseKind[]): string => kinds.map((k) => m.kind[k] ?? k).join(m.kindSeparator);

/** 稼働状況の見出しの横に出す 1 行。止めていなければ「収集を止める」。 */
export function pauseLinkText(open: OpenPause[] | null): string {
  const active = (open ?? []).filter((p) => p.state === "active");
  if (active.length === 0) return m.link;
  const kinds = PAUSE_KINDS.filter((k) => active.some((p) => p.kinds.includes(k)));
  return m.linkActive(kindNames(kinds));
}
