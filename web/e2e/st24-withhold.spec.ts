// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test as base, type APIRequestContext, type Locator, type Page } from "@playwright/test";
import { readAuthHeaders } from "./auth";

declare const process: { env: Record<string, string | undefined> };
const BEARER = { Authorization: `Bearer ${process.env.API_TOKEN ?? "dev-token-0123456789abcdef"}` };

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

/**
 * 滞在の詳細の「衛星に出さない」のボタン（ST24 Task 8 / design D15・D25（仮））を、本物のブラウザで確かめる。
 *
 * **印を付け外しする Scenario は、試験の中で自分の日を作って行う**（共有の偽データの滞在に印を残さない。st23-purge.spec.ts と同じ形）。
 * 実行ごとに、まだ使っていない日付（2021-01-01 から 1 日ずつ）に位置を `/ingest` で送って滞在を作る。
 */

const USER = "00000000-0000-0000-0000-000000000000";
const FIRST_DAY = "2021-01-01";
const MINUTE_MS = 60_000;
const TAG = Math.random().toString(36).slice(2, 8);

interface Entry {
  kind: string;
  id?: string;
}

async function entriesOf(request: APIRequestContext, date: string): Promise<Entry[]> {
  const res = await request.get(`/api/day?date=${date}`);
  expect(res.status(), `GET /day ${date}: ${await res.text()}`).toBe(200);
  return ((await res.json()) as { entries: Entry[] }).entries;
}

let nextDay = FIRST_DAY;
async function takeEmptyDay(request: APIRequestContext): Promise<string> {
  for (;;) {
    const date = nextDay;
    nextDay = new Date(Date.parse(`${date}T12:00:00Z`) + 86_400_000).toISOString().slice(0, 10);
    const entries = await entriesOf(request, date);
    if (entries.every((e) => e.kind === "no-record")) return date;
  }
}

function at(date: string, minute: number): string {
  return new Date(Date.parse(`${date}T00:00:00+09:00`) + minute * MINUTE_MS).toISOString();
}

function locationItem(date: string, minute: number, lat: number, lon: number): Record<string, unknown> {
  const body = { lat, lon, acc_m: 10 };
  return {
    id: crypto.randomUUID(),
    user_id: USER,
    logical_source: "c01-location",
    external_id: null,
    device_id: `e2e-st24-${TAG}`,
    origin: "collected",
    event_time: at(date, minute),
    tz_offset_min: 540,
    tz_id: "Asia/Tokyo",
    schema_version: 1,
    raw: JSON.stringify(body),
    payload: body,
  };
}

/** 自分の日に 13 分の滞在を作り、その日付を返す。 */
async function makeStayDay(request: APIRequestContext): Promise<string> {
  const date = await takeEmptyDay(request);
  const lat = Math.round((5 + Math.random() * 20) * 1e7) / 1e7;
  const lon = Math.round((100 + Math.random() * 25) * 1e7) / 1e7;
  const res = await request.post("/api/ingest", {
    headers: BEARER,
    data: Array.from({ length: 13 }, (_, i) => locationItem(date, 10 * 60 + i, lat, lon)),
  });
  const body = (await res.json()) as { accepted: boolean }[];
  expect(body.filter((r) => !r.accepted), `取り込みが断られた（status ${res.status()}）`).toEqual([]);
  const stays = (await entriesOf(request, date)).filter((e) => e.kind === "stay");
  expect(stays, `${date} の滞在`).toHaveLength(1);
  return date;
}

async function openDay(page: Page, date: string): Promise<void> {
  await page.goto(`/#/day/${date}`);
  await page.reload();
  await expect(page.getByTestId("day-view")).toBeVisible();
  await expect(page.getByTestId("day-loading")).toBeHidden();
}

/** 日を開き、滞在の行を開いて詳細（件数が読めたところ）まで出す。 */
async function openStay(page: Page, date: string): Promise<Locator> {
  await openDay(page, date);
  const row = page.getByTestId("row-stay");
  await expect(row).toHaveCount(1);
  await row.getByRole("button", { expanded: false }).first().click();
  await expect(row.getByTestId("withhold-button")).toBeVisible();
  return row;
}

// Scenario: ボタンは「この滞在を消す」のすぐ上にあり 24 px を下回らない
test("「衛星に出さない」は「この滞在を消す」のすぐ上にあり、24 CSS px 以上ある", async ({ page, request }) => {
  const row = await openStay(page, await makeStayDay(request));
  const mark = await row.getByRole("button", { name: "衛星に出さない", exact: true }).boundingBox();
  const erase = await row.getByRole("button", { name: "この滞在を消す" }).boundingBox();
  expect(mark, "衛星に出さないの箱").not.toBeNull();
  expect(erase, "この滞在を消すの箱").not.toBeNull();
  expect(mark?.width ?? 0, "幅が 24 CSS px 未満").toBeGreaterThanOrEqual(24);
  expect(mark?.height ?? 0, "高さが 24 CSS px 未満").toBeGreaterThanOrEqual(24);
  expect(erase?.height ?? 0, "この滞在を消すは 44 px のまま").toBeGreaterThanOrEqual(44);
  const markBottom = (mark?.y ?? 0) + (mark?.height ?? 0);
  expect(markBottom, "ボタンが「この滞在を消す」より上にある").toBeLessThanOrEqual(erase?.y ?? 0);
  expect((erase?.y ?? 0) - markBottom, "間にほかの部品が挟まらない").toBeLessThanOrEqual(24);
});

// Scenario: 押すと確認なしで印が付き、閉じた行に「出さない」が出る
test("押すと確認なしで付き、文字が「衛星に出さないを外す」に変わり、閉じた行の右端に「出さない」が出る", async ({ page, request }) => {
  const date = await makeStayDay(request);
  const row = await openStay(page, date);
  await expect(row.getByTestId("row-withheld")).toHaveCount(0);
  await row.getByTestId("withhold-button").click();

  await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さないを外す");
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await expect(row.getByTestId("withhold-release-confirm")).toHaveCount(0);
  // 添え書きを出さない: ボタンの文字だけ
  await expect(row.getByTestId("withhold-control")).toHaveText("衛星に出さないを外す");

  await row.getByRole("button", { expanded: true }).first().click();
  const tag = row.getByTestId("row-withheld");
  await expect(tag).toHaveText("出さない");
  const [r, t] = [await row.boundingBox(), await tag.boundingBox()];
  expect((t?.x ?? 0) + (t?.width ?? 0), "行の右端にある").toBeGreaterThan(((r?.x ?? 0) + (r?.width ?? 0)) * 0.9);
  // 読み直しても付いたまま
  await openDay(page, date);
  await expect(page.getByTestId("row-withheld")).toHaveText("出さない");
});

/** 印を付けた滞在の詳細まで開く。 */
async function openWithheldStay(page: Page, request: APIRequestContext): Promise<Locator> {
  const row = await openStay(page, await makeStayDay(request));
  await row.getByTestId("withhold-button").click();
  await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さないを外す");
  return row;
}

// Scenario: 外そうとするとその場で確認が出て、やめると外れない
test("印のある滞在の外すを押すと、その場に確認が出て、やめると印は外れない", async ({ page, request }) => {
  const row = await openWithheldStay(page, request);
  await row.getByTestId("withhold-button").click();
  const confirm = row.getByTestId("withhold-release-confirm");
  await expect(confirm).toContainText("この滞在とその時間の位置の印を外しますか。");
  await expect(confirm.getByRole("button", { name: "外す" })).toBeVisible();
  await expect(confirm).not.toContainText("衛星が");
  await confirm.getByRole("button", { name: "やめる" }).click();

  await expect(confirm).toHaveCount(0);
  await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さないを外す");
  await row.getByRole("button", { expanded: true }).first().click();
  await expect(row.getByTestId("row-withheld")).toHaveText("出さない");
});

// Scenario: 確認で外すを選ぶと印が外れる
test("確認で「外す」を選ぶと印が外れ、ボタンは「衛星に出さない」に戻り、閉じた行の「出さない」が消える", async ({ page, request }) => {
  const row = await openWithheldStay(page, request);
  await row.getByTestId("withhold-button").click();
  await row.getByTestId("withhold-release-confirm").getByRole("button", { name: "外す" }).click();

  await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さない");
  await expect(row.getByTestId("withhold-release-confirm")).toHaveCount(0);
  await row.getByRole("button", { expanded: true }).first().click();
  await expect(row.getByTestId("row-withheld")).toHaveCount(0);
});

/** Tab だけで対象に焦点を移す（上限つき）。 */
async function tabUntilFocused(page: Page, target: Locator): Promise<void> {
  for (let i = 0; i < 40; i += 1) {
    await page.keyboard.press("Tab");
    if (await target.evaluate((el) => el === document.activeElement)) return;
  }
  await expect(target).toBeFocused();
}

// Scenario: キーボードだけで印を付けられる
test("キーボードだけで印を付けられる", async ({ page, request }) => {
  const date = await makeStayDay(request);
  await openDay(page, date);
  const row = page.getByTestId("row-stay");
  await expect(row).toHaveCount(1);
  // 行を開くのも、ボタンへ移るのも Tab だけ（焦点を直に置かない）
  const expander = row.getByRole("button", { expanded: false }).first();
  await tabUntilFocused(page, expander);
  await page.keyboard.press("Enter");
  const button = row.getByTestId("withhold-button");
  await expect(button).toBeVisible();
  await tabUntilFocused(page, button);
  await page.keyboard.press("Enter");
  await expect(button).toHaveText("衛星に出さないを外す");
  const marked = (await entriesOf(request, date)).filter((e) => e.kind === "stay");
  expect(JSON.stringify(marked), "サーバの日に印が付いた").toMatch(/"withheld":\s*true/);
  // 外す側も Space で確認まで進める
  await page.keyboard.press("Space");
  await expect(row.getByTestId("withhold-release-confirm")).toBeVisible();
});

// Scenario: 印の付け外しに失敗するとボタンは元に戻る
test("付ける求めが失敗すると、ボタンは元のまま失敗がその場に出る", async ({ page, request }) => {
  const row = await openStay(page, await makeStayDay(request));
  await page.route("**/api/records/withhold", (route) => route.fulfill({ status: 500, body: "boom" }));
  const button = row.getByTestId("withhold-button");
  await button.click();

  await expect(row.getByTestId("withhold-failed")).toBeVisible();
  await expect(button).toHaveText("衛星に出さない");
  await expect(button).toBeEnabled();
  await row.getByRole("button", { expanded: true }).first().click();
  await expect(row.getByTestId("row-withheld")).toHaveCount(0);
});

// Scenario: 印の付け外しに失敗するとボタンは元に戻る
test("外す求めが失敗すると、印は付いたまま失敗がその場に出る", async ({ page, request }) => {
  const row = await openWithheldStay(page, request);
  await page.route("**/api/records/withhold/release", (route) => route.fulfill({ status: 500, body: "boom" }));
  await row.getByTestId("withhold-button").click();
  await row.getByTestId("withhold-release-confirm").getByRole("button", { name: "外す" }).click();

  await expect(row.getByTestId("withhold-failed")).toBeVisible();
  await expect(row.getByTestId("withhold-release-confirm").getByRole("button", { name: "外す" })).toBeEnabled();
  await row.getByTestId("withhold-release-confirm").getByRole("button", { name: "やめる" }).click();
  await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さないを外す");
});

// Scenario: 応答を待つ間はボタンを押せない
test("応答を待つ間はボタンが押せず、求めは 1 回しか送られない", async ({ page, request }) => {
  const row = await openStay(page, await makeStayDay(request));
  let sent = 0;
  let proceed: () => void = () => {};
  const gate = new Promise<void>((resolve) => {
    proceed = resolve;
  });
  await page.route("**/api/records/withhold", async (route) => {
    sent += 1;
    await gate;
    await route.continue();
  });
  const button = row.getByTestId("withhold-button");
  await button.click();
  await expect(button).toBeDisabled();
  await button.click({ force: true }).catch(() => undefined);
  await page.keyboard.press("Enter");
  expect(sent, "待つ間に送った回数").toBe(1);

  proceed();
  await expect(button).toHaveText("衛星に出さないを外す");
  await expect(button).toBeEnabled();
  expect(sent, "送った回数").toBe(1);
});
