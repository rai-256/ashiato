// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 「衛星に出さない」の印の付け外し（ST24 / D15・D25（仮））。API は画面のログインでだけ通る（同じ origin の cookie）。
 *
 * - 付ける: `POST /api/records/withhold` `{id}` → `{withheld}`（確認なし）
 * - 外す: `POST /api/records/withhold/release` `{id, confirmed: true}` → `{released}`（確認は画面がその場で取る）
 *
 * 応答が返るまでの「押せない」と、失敗したときに元のまま出すことは呼ぶ側（`DayView.tsx`）が持つ。
 */

export type WithholdResult = { ok: true; count: number } | { ok: false; status: number };

async function post(path: string, body: Record<string, unknown>, key: "withheld" | "released"): Promise<WithholdResult> {
  try {
    const res = await fetch(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
    if (!res.ok) return { ok: false, status: res.status };
    const json: unknown = await res.json();
    const n = typeof json === "object" && json !== null ? (json as Record<string, unknown>)[key] : undefined;
    return typeof n === "number" ? { ok: true, count: n } : { ok: false, status: res.status };
  } catch {
    return { ok: false, status: 0 };
  }
}

export const withhold = (id: string): Promise<WithholdResult> => post("/api/records/withhold", { id }, "withheld");

export const release = (id: string): Promise<WithholdResult> => post("/api/records/withhold/release", { id, confirmed: true }, "released");
