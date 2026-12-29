// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test as base, type APIRequestContext } from "@playwright/test";
import { readAuthHeaders } from "./auth";

declare const process: { env: Record<string, string | undefined> };
const BEARER = { Authorization: `Bearer ${process.env.API_TOKEN ?? "dev-token-0123456789abcdef"}` };
const NIL = "00000000-0000-0000-0000-000000000000";
const MINUTE = 60_000;
/** 停止の操作は、この機能ができた日より前の時刻では受けない */
const FIRST = Date.parse("2026-12-27T00:00:00+09:00");

/** 送る要求は API の合言葉、読む要求はログインの印（`st23-purge.spec.ts` と同じ） */
const test = base.extend({
  request: async ({ playwright, baseURL }, use) => {
    const ctx = await playwright.request.newContext({
      baseURL,
      storageState: { cookies: [], origins: [] },
      extraHTTPHeaders: readAuthHeaders(),
    });
    await use(ctx);
    await ctx.dispose();
  },
});

interface Entry {
  kind: string;
  start: string;
  end: string;
  id?: string;
}

const dateOf = (ms: number): string => new Date(ms + 9 * 60 * MINUTE).toISOString().slice(0, 10);
const clockOf = (ms: number): string => new Date(ms + 9 * 60 * MINUTE).toISOString().slice(11, 16).replace(/^0(\d):/, "$1:");

async function entries(request: APIRequestContext, date: string): Promise<Entry[]> {
  const res = await request.get(`/api/day?date=${date}`);
  expect(res.ok()).toBe(true);
  return ((await res.json()) as { entries: Entry[] }).entries;
}

/** 過ぎた時間のうち、前後 30 分を含めて何の記録も無い 40 分の始まり。DB はほかの spec と共有なので、空いた所だけを使う。 */
async function emptySlot(request: APIRequestContext): Promise<number> {
  for (let day = FIRST; day < Date.now(); day += 24 * 60 * MINUTE) {
    const used = (await entries(request, dateOf(day))).filter((e) => e.kind !== "no-record");
    for (let at = day + 60 * MINUTE; at < day + 22 * 60 * MINUTE && at + 90 * MINUTE < Date.now(); at += 60 * MINUTE) {
      if (used.every((e) => Date.parse(e.end) < at - 30 * MINUTE || Date.parse(e.start) > at + 70 * MINUTE)) return at;
    }
  }
  throw new Error("空いた時間が無い");
}

/** 携帯から後で届く停止の操作。 */
async function phoneOp(request: APIRequestContext, pause: string, action: "start" | "resume", at: number, end?: number): Promise<void> {
  const res = await request.post("/api/pauses", {
    headers: BEARER,
    data: [{
      id: crypto.randomUUID(), user_id: NIL, pause_id: pause, action, device_id: "e2e-purge",
      at: new Date(at).toISOString(), sent_at: new Date().toISOString(),
      ...(action === "start" ? { kinds: ["location"], end_at: new Date(end ?? at).toISOString() } : {}),
    }],
  });
  const [got] = (await res.json()) as { accepted: boolean }[];
  expect(got?.accepted, JSON.stringify(got)).toBe(true);
}

// Scenario: 確認に、一緒に消える止めた時間と件数が出る
// Scenario: 止めた時間の件数が変わって断られると、数え直した確認が出る
test("止めた時間の隣の滞在を本文ごと消す確認に、止めた時間・件数・戻せない事が出て、変われば出し直される", async ({ page, request }) => {
  const from = await emptySlot(request);
  const date = dateOf(from);
  const at = (minute: number): number => from + minute * MINUTE;
  const body = { lat: 5 + Math.random() * 20, lon: 100 + Math.random() * 25, acc_m: 10 };
  const sent = await request.post("/api/ingest", {
    headers: BEARER,
    data: Array.from({ length: 40 }, (_, n) => ({
      id: crypto.randomUUID(), user_id: NIL, logical_source: "c01-location", external_id: null, device_id: "e2e-purge",
      origin: "collected", event_time: new Date(at(n)).toISOString(), tz_offset_min: 540, tz_id: "Asia/Tokyo",
      schema_version: 1, raw: JSON.stringify(body), payload: body,
    })),
  });
  expect(((await sent.json()) as { accepted: boolean }[]).every((r) => r.accepted)).toBe(true);
  // 15〜20 分を止めていた事が後から届き、滞在が前後に分かれる
  const pause = crypto.randomUUID();
  await phoneOp(request, pause, "start", at(15), at(20));
  try {
    const mine = async (kind: string): Promise<Entry[]> =>
      (await entries(request, date)).filter((e) => e.kind === kind && Date.parse(e.start) >= at(0) && Date.parse(e.end) <= at(40));
    const stays = await mine("stay");
    expect(stays.map((e) => Date.parse(e.start))).toEqual([at(0), at(20)]);
    expect((await request.post("/api/stays/erase", { data: { stay_id: stays[0].id } })).ok()).toBe(true);

    await page.goto(`/#/day/${date}`);
    await expect(page.getByTestId("day-view")).toBeVisible();
    const row = page.getByTestId("row-erased").filter({ hasText: `${clockOf(at(0))} – ${clockOf(at(14))}` });
    await row.getByRole("button", { name: "本文ごと消す" }).click();
    const dialog = page.getByRole("alertdialog");
    const paused = dialog.getByTestId("purge-pause");
    await expect(paused).toHaveText(
      `止めた時間 ${clockOf(at(15))} – ${clockOf(at(20))} に隠れていた位置の記録 5 件も一緒に消えます。戻せません。`,
    );
    await expect(dialog.getByTestId("purge-counts")).toContainText("位置 20 件");

    // 確認を開いた後に、18 分で再開していた事が届く
    await phoneOp(request, pause, "resume", at(18));
    await dialog.getByRole("button", { name: "本文ごと消す" }).click();
    await expect(page.getByTestId("purge-changed")).toBeVisible();
    await expect(paused).toContainText(`${clockOf(at(15))} – ${clockOf(at(18))} に隠れていた位置の記録 3 件`);
    expect(await mine("erased"), "断られたのに消えた").toHaveLength(1);

    // 出し直した確認のとおりなら消える
    await dialog.getByRole("button", { name: "本文ごと消す" }).click();
    await expect(page.getByRole("alertdialog")).toHaveCount(0);
    await expect(page.getByTestId("row-purged").filter({ hasText: `${clockOf(at(0))} – ${clockOf(at(14))}` })).toBeVisible();
  } finally {
    // 止めた時間を残さない（始まりの時刻の再開は、停止を無くす）
    await phoneOp(request, pause, "resume", at(15));
  }
});
