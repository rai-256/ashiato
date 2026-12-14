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
 * 実行ごとに、まだ使っていない日付（2500-01-01 から 1 日ずつ）に位置を `/ingest` で送って滞在を作る。
 *
 * **日付は seed の最初の気分（2026-09-05）より後に置く**（code.md R39）。この spec は気分も書くので、それより前の日に書くと
 * 「最初の記録の日」が前へ動き、`day-feeling.spec.ts`・`feel-parts.spec.ts` の「使い始める前」の日が「未記入」になる
 * （DB を作り直さない走らせ方や、ファイルの並び順が変わったときに落ちる）。今日より後の日は「これから」の日だが、
 * 気分の状態の文字をこの spec は見ず、印は記録から出る。ほかの spec の日（2100 年の feel.spec・2200 年から 3 日おきの feel-parts・2300 年の feel-ch01）と被らない。
 */

const USER = "00000000-0000-0000-0000-000000000000";
const FIRST_DAY = "2500-01-01";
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

/** 自分の日に `minutes` 分の滞在（10:00 から）を作り、その日付を返す。 */
async function makeStayDay(request: APIRequestContext, minutes = 13): Promise<string> {
  const date = await takeEmptyDay(request);
  const lat = Math.round((5 + Math.random() * 20) * 1e7) / 1e7;
  const lon = Math.round((100 + Math.random() * 25) * 1e7) / 1e7;
  const res = await request.post("/api/ingest", {
    headers: BEARER,
    data: Array.from({ length: minutes }, (_, i) => locationItem(date, 10 * 60 + i, lat, lon)),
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
  await expect(row.getByTestId("withhold-failed"), "確認を閉じたら失敗の文言も消える（code.md R23）").toHaveCount(0);
});

// Scenario: 印の付け外しに失敗するとボタンは元に戻る
test("時刻順の 1 件の外す求めが失敗した後で「やめる」を押すと、確認と失敗の文言が消える", async ({ page, request }) => {
  const date = await makeFoldDay(request);
  await callMark(request, "withhold", (await recordNamed(request, date, "窓 4")).id);
  const { items } = await openFold(page, date);
  const item = items.nth(2);
  await page.route("**/api/records/withhold/release", (route) => route.fulfill({ status: 500, body: "boom" }));
  await markButton(item).click();
  const confirm = item.getByTestId("record-withhold-confirm");
  await confirm.getByRole("button", { name: "外す" }).click();
  await expect(item.getByTestId("withhold-failed")).toBeVisible();

  await confirm.getByRole("button", { name: "やめる" }).click();
  await expect(confirm).toHaveCount(0);
  await expect(item.getByTestId("withhold-failed"), "確認を閉じたら失敗の文言も消える（code.md R23）").toHaveCount(0);
  await expect(markButton(item)).toHaveText("出さないを外す");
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

// ================================================================ Task 9: 時刻順の 1 件・畳んだ行のまとめ・気分

/** 10:00 からの分の時刻（`at` の第 2 引数）。 */
const TEN = 10 * 60;

function rawItem(source: string, device: string | null, origin: string, date: string, minute: number, body: Record<string, unknown>, extra: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    id: crypto.randomUUID(),
    user_id: USER,
    logical_source: source,
    external_id: null,
    device_id: device,
    origin,
    event_time: at(date, TEN + minute),
    tz_offset_min: 540,
    tz_id: "Asia/Tokyo",
    schema_version: 1,
    raw: JSON.stringify(body),
    payload: body,
    ...extra,
  };
}

/** PC のウィンドウの記録（10:00 から `minute` 分。同じアプリが続けば 1 つの畳んだ行になる）。 */
function windowItem(date: string, minute: number, title: string): Record<string, unknown> {
  const body = { kind: "foreground", at: at(date, TEN + minute), app_name: "Code", process_name: "code.exe", title };
  return rawItem("c02-window", `e2e-st24-pc-${TAG}`, "collected", date, minute, body);
}

/** マイアクティビティ（YouTube）の記録。`located` なら位置の欄を持つ（滞在の印の範囲に入る）。 */
function activityItem(date: string, minute: number, title: string, located: boolean): Record<string, unknown> {
  const body = { title, product: "YouTube", ...(located ? { locationInfos: [{ name: "自宅" }] } : {}) };
  return rawItem("c03-myactivity-youtube", `e2e-st24-arc-${TAG}`, "collected", date, minute, body);
}

async function ingestAll(request: APIRequestContext, items: Record<string, unknown>[]): Promise<void> {
  const res = await request.post("/api/ingest", { headers: BEARER, data: items });
  const body = (await res.json()) as { accepted: boolean }[];
  expect(body.filter((r) => !r.accepted), `取り込みが断られた（status ${res.status()}）`).toEqual([]);
}

interface Rec {
  id: string;
  kind?: string;
  title?: string;
  withheld?: boolean;
  withheld_by?: string | null;
}

async function recordsOf(request: APIRequestContext, date: string): Promise<Rec[]> {
  const res = await request.get(`/api/day/records?date=${date}`);
  expect(res.status(), `GET /day/records ${date}`).toBe(200);
  return (await res.json()) as Rec[];
}

async function recordNamed(request: APIRequestContext, date: string, title: string): Promise<Rec> {
  const found = (await recordsOf(request, date)).find((r) => r.title === title);
  expect(found, `記録 ${title}`).toBeDefined();
  return found as Rec;
}

/** 1 件の API を直に呼ぶ（画面を介さずに印を付ける・外す）。外した件数を返す。 */
async function callMark(request: APIRequestContext, path: "withhold" | "withhold/release", id: string): Promise<number> {
  const res = await request.post(`/api/records/${path}`, { data: path === "withhold" ? { id } : { id, confirmed: true } });
  expect(res.status(), `POST /records/${path}: ${await res.text()}`).toBe(200);
  const json = (await res.json()) as { withheld?: number; released?: number };
  return json.withheld ?? json.released ?? -1;
}

async function stayIdOf(request: APIRequestContext, date: string): Promise<string> {
  const stay = (await entriesOf(request, date)).find((e) => e.kind === "stay");
  expect(stay?.id, `${date} の滞在`).toBeDefined();
  return stay?.id as string;
}

/** 5 件の PC のウィンドウ（同じアプリ。10:02〜10:06）が 1 つの畳んだ行になる日を作る。 */
async function makeFoldDay(request: APIRequestContext): Promise<string> {
  const date = await makeStayDay(request);
  await ingestAll(request, [2, 3, 4, 5, 6].map((minute) => windowItem(date, minute, `窓 ${minute}`)));
  return date;
}

/** 日を開き、滞在の行を開いて、畳んだ行まで開く。 */
async function openFold(page: Page, date: string): Promise<{ row: Locator; fold: Locator; items: Locator }> {
  const row = await openStay(page, date);
  const records = row.getByTestId("records");
  await records.getByRole("button", { expanded: false }).first().click();
  const fold = records.getByTestId("fold-records");
  await expect(fold).toBeVisible();
  return { row, fold, items: fold.locator("> li") };
}

const markButton = (item: Locator): Locator => item.getByTestId("record-withhold-button");

// Scenario: 時刻順の 1 件に印を付けられる
test("畳んだ行の中の 1 件の「出さない」を押すと、その 1 件にだけ印が付く", async ({ page, request }) => {
  const date = await makeFoldDay(request);
  const { items } = await openFold(page, date);
  await expect(items).toHaveCount(5);
  await markButton(items.nth(1)).click();

  await expect(markButton(items.nth(1))).toHaveText("出さないを外す");
  for (const i of [0, 2, 3, 4]) await expect(markButton(items.nth(i))).toHaveText("出さない");
  const marked = (await recordsOf(request, date)).filter((r) => r.withheld === true).map((r) => r.title);
  expect(marked, "サーバで印が付いた記録").toEqual(["窓 3"]);
});

// Scenario: 畳んだ行の中の全件にまとめて印を付けられる
test("1 件に印のある畳んだ行で「まとめて衛星に出さない」を押すと、確認なしに 5 件の全部が印ありになる", async ({ page, request }) => {
  const date = await makeFoldDay(request);
  await callMark(request, "withhold", (await recordNamed(request, date, "窓 2")).id);
  const { fold, items } = await openFold(page, date);
  const bulk = fold.page().getByTestId("fold-withhold-button");
  await expect(bulk).toHaveText("まとめて衛星に出さない");
  await bulk.click();

  await expect(bulk).toHaveText("まとめて衛星に出さないを外す");
  await expect(page.getByTestId("fold-withhold-confirm"), "確認は出ない").toHaveCount(0);
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  for (let i = 0; i < 5; i += 1) await expect(markButton(items.nth(i))).toHaveText("出さないを外す");
  const server = await recordsOf(request, date);
  expect(server.filter((r) => r.withheld === true), "サーバで印が付いた記録の数").toHaveLength(5);
});

/** 5 件の全部に 1 件で印を付けた畳んだ行を開く。 */
async function openMarkedFold(page: Page, request: APIRequestContext): Promise<{ date: string; fold: Locator; items: Locator }> {
  const date = await makeFoldDay(request);
  for (const r of await recordsOf(request, date)) await callMark(request, "withhold", r.id);
  return { date, ...(await openFold(page, date)) };
}

// Scenario: まとめて外すときは 1 回だけ確かめる
test("全件に 1 件で付けた印の畳んだ行をまとめて外すと、確認は 1 回だけ出て、外すと 5 件の全部が印なしになる", async ({ page, request }) => {
  const { date, fold, items } = await openMarkedFold(page, request);
  await page.getByTestId("fold-withhold-button").click();

  const confirm = page.getByTestId("fold-withhold-confirm");
  await expect(confirm, "確認は 1 回だけ").toHaveCount(1);
  await expect(confirm).toContainText("5 件の印を外しますか。");
  await confirm.getByRole("button", { name: "外す" }).click();

  await expect(confirm).toHaveCount(0);
  await expect(page.getByTestId("fold-withhold-button")).toHaveText("まとめて衛星に出さない");
  for (let i = 0; i < 5; i += 1) await expect(markButton(items.nth(i))).toHaveText("出さない");
  await expect(fold.getByTestId("record-withheld")).toHaveCount(0);
  expect((await recordsOf(request, date)).filter((r) => r.withheld === true)).toHaveLength(0);
});

// Scenario: まとめて外す確認でやめると印は残る
test("まとめて外す確認で「やめる」を選ぶと、5 件の全部が印ありのままである", async ({ page, request }) => {
  const { date, items } = await openMarkedFold(page, request);
  await page.getByTestId("fold-withhold-button").click();
  await page.getByTestId("fold-withhold-confirm").getByRole("button", { name: "やめる" }).click();

  await expect(page.getByTestId("fold-withhold-confirm")).toHaveCount(0);
  for (let i = 0; i < 5; i += 1) await expect(markButton(items.nth(i))).toHaveText("出さないを外す");
  expect((await recordsOf(request, date)).filter((r) => r.withheld === true)).toHaveLength(5);
});

// Scenario: 時刻順の 1 件の印を外すときも短く確かめる
test("印のある 1 件の「出さないを外す」を押すと「この 1 件の印を外しますか。」が出て、外すと「出さない」に戻る", async ({ page, request }) => {
  const date = await makeFoldDay(request);
  await callMark(request, "withhold", (await recordNamed(request, date, "窓 4")).id);
  const { items } = await openFold(page, date);
  const item = items.nth(2);
  await expect(item.getByTestId("record-withheld"), "閉じた行の右に文字").toHaveText("出さない");
  await markButton(item).click();
  const confirm = item.getByTestId("record-withhold-confirm");
  await expect(confirm).toContainText("この 1 件の印を外しますか。");
  await confirm.getByRole("button", { name: "外す" }).click();

  await expect(markButton(item)).toHaveText("出さない");
  await expect(item.getByTestId("record-withheld")).toHaveCount(0);
  await expect(confirm).toHaveCount(0);
});

// Scenario: まとめて付ける途中で失敗すると、そこまでに付いた印は残る
test("3 件目の印の API が失敗すると、早い 2 件は印あり・残る 3 件は印なしで、失敗がその場に出る", async ({ page, request }) => {
  const date = await makeFoldDay(request);
  const { fold, items } = await openFold(page, date);
  let calls = 0;
  await page.route("**/api/records/withhold", async (route) => {
    calls += 1;
    if (calls === 3) await route.fulfill({ status: 500, body: "boom" });
    else await route.continue();
  });
  await page.getByTestId("fold-withhold-button").click();

  await expect(page.getByTestId("withhold-failed")).toBeVisible();
  await expect(page.getByTestId("withhold-failed")).toContainText("途中で止まりました");
  for (const i of [0, 1]) await expect(markButton(items.nth(i))).toHaveText("出さないを外す");
  for (const i of [2, 3, 4]) await expect(markButton(items.nth(i))).toHaveText("出さない");
  await expect(fold.getByTestId("record-withheld")).toHaveCount(2);
  expect(calls, "3 件目で止まり、4 件目以降は送らない").toBe(3);
  const titles = (await recordsOf(request, date)).filter((r) => r.withheld === true).map((r) => r.title);
  expect(titles.sort()).toEqual(["窓 2", "窓 3"]);
});

// Scenario: まとめて付けた後に届いた記録には印が付かない
test("まとめて付けた後に同じアプリの記録が 1 件届いて畳んだ行に入っても、その 1 件には印が付かない", async ({ page, request }) => {
  const date = await makeFoldDay(request);
  await openFold(page, date);
  await page.getByTestId("fold-withhold-button").click();
  await expect(page.getByTestId("fold-withhold-button")).toHaveText("まとめて衛星に出さないを外す");
  await ingestAll(request, [windowItem(date, 8, "窓 8")]);

  const reopened = await openFold(page, date);
  await expect(reopened.items).toHaveCount(6);
  for (let i = 0; i < 5; i += 1) await expect(markButton(reopened.items.nth(i))).toHaveText("出さないを外す");
  await expect(markButton(reopened.items.nth(5))).toHaveText("出さない");
  expect((await recordNamed(request, date, "窓 8")).withheld).toBe(false);
});

// Scenario: その日の気分に印を付けられる
test("その日の気分の欄の「衛星に出さない」を押すと、前と後の記録の全部に印が付き、欄に「出さない」が出る", async ({ page, request }) => {
  const date = await takeEmptyDay(request);
  await ingestAll(request, [feelingItem({ kind: "day", date }, `${date}T08:00:00+09:00`, 1), feelingItem({ kind: "day", date }, `${nextDate(date)}T09:00:00+09:00`, -1)]);
  await openDay(page, date);
  const head = page.getByTestId("day-feeling");
  await expect(head.getByTestId("day-feeling-withheld")).toHaveCount(0);
  await head.getByTestId("day-feeling-withhold-button").click();

  await expect(head.getByTestId("day-feeling-withheld")).toHaveText("出さない");
  await expect(head.getByTestId("day-feeling-withhold-button")).toHaveText("衛星に出さないを外す");
  const records = (await feelingsOf(request, date)).day.records;
  expect(records.map((r) => r.phase).sort(), "前と後の両方がある").toEqual(["after", "before"]);
  expect(records.every((r) => r.withheld === true), "全部に印").toBe(true);
});

// Scenario: 気分の印を外そうとするとその場で確認が出て、やめると外れない
test("印のあるその日の気分の「衛星に出さないを外す」を押すと確認が出て、やめても欄に「出さない」が残る", async ({ page, request }) => {
  const date = await takeEmptyDay(request);
  await ingestAll(request, [feelingItem({ kind: "day", date }, `${date}T08:00:00+09:00`, 1)]);
  const records = (await feelingsOf(request, date)).day.records;
  await callMark(request, "withhold", records[0].id);
  await openDay(page, date);
  const head = page.getByTestId("day-feeling");
  await expect(head.getByTestId("day-feeling-withheld")).toHaveText("出さない");
  await head.getByTestId("day-feeling-withhold-button").click();
  const confirm = page.getByTestId("day-feeling-withhold-release-confirm");
  await expect(confirm).toContainText("この日の気分の印を外しますか。");
  await confirm.getByRole("button", { name: "やめる" }).click();

  await expect(confirm).toHaveCount(0);
  await expect(head.getByTestId("day-feeling-withheld")).toHaveText("出さない");
  expect((await feelingsOf(request, date)).day.records.every((r) => r.withheld === true)).toBe(true);
});

// Scenario: 滞在の気分に印を付けられる
test("滞在の気分の「衛星に出さない」を押すと、その滞在の気分の記録の全部に印が付き、滞在そのものには付かない", async ({ page, request }) => {
  const date = await makeStayDay(request);
  const stay = (await entriesOf(request, date)).find((e) => e.kind === "stay") as Entry & { start: string; end: string };
  const target = { kind: "stay", stay: stay.id, start: stay.start, end: stay.end };
  await ingestAll(request, [feelingItem(target, at(date, TEN + 5), 1), feelingItem(target, at(date, TEN + 30), -1)]);
  const row = await openStay(page, date);
  const box = row.getByTestId("stay-feeling");
  await box.getByTestId("stay-feeling-withhold-button").click();

  await expect(box.getByTestId("stay-feeling-withhold-button")).toHaveText("衛星に出さないを外す");
  const bucket = (await feelingsOf(request, date)).stays.find((s) => s.stay === stay.id);
  expect(bucket?.records.length, "滞在の気分の記録").toBeGreaterThanOrEqual(2);
  expect(bucket?.records.every((r) => r.withheld === true), "全部に印").toBe(true);
  await expect(row.getByTestId("withhold-button"), "滞在そのものは印なし").toHaveText("衛星に出さない");
  const entry = (await entriesOf(request, date)).find((e) => e.kind === "stay") as Entry & { withheld?: boolean };
  expect(entry.withheld, "サーバの滞在に印は付かない").not.toBe(true);
});

function nextDate(date: string): string {
  return new Date(Date.parse(`${date}T12:00:00Z`) + 86_400_000).toISOString().slice(0, 10);
}

function feelingItem(target: Record<string, unknown>, writtenAt: string, valence: number): Record<string, unknown> {
  const id = crypto.randomUUID();
  const raw = JSON.stringify({
    feeling: id,
    nonce: Math.random().toString(36).slice(2).padEnd(22, "x"),
    target,
    written_at: writtenAt,
    written_tz: "Asia/Tokyo",
    scales: [{ id: "valence", version: 1, value: valence }],
    note: null,
  });
  const eventTime = target.kind === "day" ? `${target.date as string}T00:00:00+09:00` : (target.start as string);
  return {
    id,
    user_id: USER,
    logical_source: "s01-feeling",
    external_id: null,
    device_id: null,
    origin: "authored",
    event_time: eventTime,
    tz_offset_min: 540,
    tz_id: "Asia/Tokyo",
    schema_version: 1,
    raw,
    payload: {},
  };
}

interface FeelingRec {
  id: string;
  phase: string;
  withheld?: boolean;
}
interface FeelingsDay {
  date: string;
  day: { records: FeelingRec[] };
  stays: { stay: string; records: FeelingRec[] }[];
}

async function feelingsOf(request: APIRequestContext, date: string): Promise<FeelingsDay> {
  const res = await request.get(`/api/feelings?from=${date}&to=${date}`);
  expect(res.status(), "GET /feelings").toBe(200);
  const day = ((await res.json()) as { days: FeelingsDay[] }).days.find((d) => d.date === date);
  expect(day, `${date} の気分`).toBeDefined();
  return day as FeelingsDay;
}

/** 滞在（10:00 から 31 分）に印を付け、マイアクティビティの記録を置いた日を作る（記録は印より前に置く）。 */
async function makeArchiveDay(request: APIRequestContext, items: (date: string) => Record<string, unknown>[]): Promise<string> {
  const date = await makeStayDay(request, 31);
  await ingestAll(request, items(date));
  return date;
}

const SPAN_TEXT = "出さない（滞在の印）";

// Scenario: 滞在の印で付いた書庫の記録には外すボタンが出ない
test("滞在の印だけで付いた書庫の記録 3 件には、外すボタンが無く、文字「出さない（滞在の印）」が出て、まとめのボタンも無い", async ({ page, request }) => {
  const date = await makeArchiveDay(request, (d) => [5, 6, 7].map((minute) => activityItem(d, minute, `動画 ${minute}`, true)));
  await callMark(request, "withhold", await stayIdOf(request, date));
  const { fold, items } = await openFold(page, date);
  await expect(items).toHaveCount(3);

  await expect(fold.getByTestId("record-withhold-button"), "外すボタンは無い").toHaveCount(0);
  await expect(fold.getByRole("button", { name: "出さないを外す" })).toHaveCount(0);
  for (let i = 0; i < 3; i += 1) await expect(items.nth(i).getByTestId("record-by-span")).toHaveText(SPAN_TEXT);
  await expect(page.getByTestId("fold-withhold"), "まとめのボタンは無い").toHaveCount(0);
});

// Scenario: 畳まれていない書庫の記録も滞在の印なら外すボタンが出ない
test("畳まれない 1 件の書庫の記録も、滞在の印なら外すボタンが無く、文字「出さない（滞在の印）」が出る", async ({ page, request }) => {
  const date = await makeArchiveDay(request, (d) => [activityItem(d, 5, "動画 5", true)]);
  await callMark(request, "withhold", await stayIdOf(request, date));
  const row = await openStay(page, date);
  const item = row.getByTestId("records").locator("> li").first();

  await expect(item).toContainText("動画 5");
  await expect(item.getByTestId("record-withhold-button")).toHaveCount(0);
  await expect(item.getByTestId("record-by-span")).toHaveText(SPAN_TEXT);
});

// Scenario: 滞在の印が混ざった畳んだ行のまとめて外すは、1 件で付けた記録だけを数えて外す
test("まとめて外すは、1 件で付けた 2 件だけを数えて 2 件にだけ求めを送り、滞在の印の 3 件は変わらない", async ({ page, request }) => {
  const date = await makeArchiveDay(request, (d) => [
    activityItem(d, 5, "動画 5", false),
    activityItem(d, 10, "動画 10", true),
    activityItem(d, 15, "動画 15", true),
    activityItem(d, 20, "動画 20", true),
    activityItem(d, 25, "動画 25", true),
  ]);
  const first = await recordNamed(request, date, "動画 5");
  const second = await recordNamed(request, date, "動画 10");
  await callMark(request, "withhold", first.id);
  await callMark(request, "withhold", second.id);
  await callMark(request, "withhold", await stayIdOf(request, date));
  const sent: string[] = [];
  await page.route("**/api/records/withhold/release", async (route) => {
    sent.push((route.request().postDataJSON() as { id: string }).id);
    await route.continue();
  });
  const { items } = await openFold(page, date);
  await page.getByTestId("fold-withhold-button").click();
  const confirm = page.getByTestId("fold-withhold-confirm");
  await expect(confirm).toContainText("2 件の印を外しますか。");
  await confirm.getByRole("button", { name: "外す" }).click();

  await expect(confirm).toHaveCount(0);
  await expect(markButton(items.nth(0)), "10:05 は印なし").toHaveText("出さない");
  await expect(items.nth(0).getByTestId("record-by-span")).toHaveCount(0);
  await expect(items.nth(1).getByTestId("record-by-span"), "10:10 は滞在の印が残る").toHaveText(SPAN_TEXT);
  await expect(items.nth(1).getByTestId("record-withhold-button")).toHaveCount(0);
  for (const i of [2, 3, 4]) await expect(items.nth(i).getByTestId("record-by-span")).toHaveText(SPAN_TEXT);
  expect(sent.sort(), "外す求めを送った記録").toEqual([first.id, second.id].sort());
});

// Scenario: まとめて外す途中で滞在の印が残る記録があっても、後の記録の印が外れたことはその場で出る
test("まとめて外すとき、先頭の記録に滞在の印が残っても、後の 2 件はその場で「出さない」のボタンに戻る", async ({ page, request }) => {
  const date = await makeArchiveDay(request, (d) => [
    activityItem(d, 5, "動画 5", true),
    activityItem(d, 10, "動画 10", false),
    activityItem(d, 15, "動画 15", false),
  ]);
  for (const title of ["動画 5", "動画 10", "動画 15"]) await callMark(request, "withhold", (await recordNamed(request, date, title)).id);
  await callMark(request, "withhold", await stayIdOf(request, date));
  const { items } = await openFold(page, date);
  await expect(items).toHaveCount(3);
  await page.getByTestId("fold-withhold-button").click();
  const confirm = page.getByTestId("fold-withhold-confirm");
  await expect(confirm).toContainText("3 件の印を外しますか。");
  await confirm.getByRole("button", { name: "外す" }).click();

  await expect(confirm).toHaveCount(0);
  await expect(items.nth(0).getByTestId("record-by-span"), "10:05 は滞在の印が残る").toHaveText(SPAN_TEXT);
  await expect(markButton(items.nth(1)), "10:10 は印なし").toHaveText("出さない");
  await expect(markButton(items.nth(2)), "10:15 は印なし").toHaveText("出さない");
  const recs = await recordsOf(request, date);
  for (const title of ["動画 10", "動画 15"]) expect(recs.find((r) => r.title === title)?.withheld, title).not.toBe(true);
});

// Scenario: 外しても滞在の印が残る記録は、その場で滞在の印の表示に変わる
test("1 件で印を付けた書庫の記録を外しても滞在の印が残るなら、ボタンが消えて「出さない（滞在の印）」が出る", async ({ page, request }) => {
  const date = await makeArchiveDay(request, (d) => [activityItem(d, 20, "動画 20", true)]);
  await callMark(request, "withhold", (await recordNamed(request, date, "動画 20")).id);
  await callMark(request, "withhold", await stayIdOf(request, date));
  const row = await openStay(page, date);
  const item = row.getByTestId("records").locator("> li").first();
  await markButton(item).click();
  await item.getByTestId("record-withhold-confirm").getByRole("button", { name: "外す" }).click();

  await expect(item.getByTestId("record-by-span")).toHaveText(SPAN_TEXT);
  await expect(item.getByTestId("record-withhold-button")).toHaveCount(0);
});

// Scenario: 外した件数が 0 でも印が無ければ、印の無い表示に変わる
test("画面を読み込んだ後に別の求めで先に外された記録を外すと、応答は件数 0 で、ボタンは「出さない」に戻る", async ({ page, request }) => {
  const date = await makeFoldDay(request);
  const target = await recordNamed(request, date, "窓 4");
  await callMark(request, "withhold", target.id);
  const { items } = await openFold(page, date);
  const item = items.nth(2);
  await expect(markButton(item)).toHaveText("出さないを外す");
  expect(await callMark(request, "withhold/release", target.id), "先に外す").toBe(1);
  await markButton(item).click();
  const [released] = await Promise.all([
    page.waitForResponse((r) => r.url().endsWith("/api/records/withhold/release") && r.request().method() === "POST"),
    item.getByTestId("record-withhold-confirm").getByRole("button", { name: "外す" }).click(),
  ]);

  expect(((await released.json()) as { released: number }).released, "外す応答の件数").toBe(0);
  await expect(markButton(item)).toHaveText("出さない");
  await expect(item.getByTestId("record-by-span")).toHaveCount(0);
});

// ================================================================ 処置（settle。review/code.md R2・R5・R6・R8・R11）

async function stayWithFeelings(request: APIRequestContext, date: string): Promise<Entry & { start: string; end: string }> {
  const stay = (await entriesOf(request, date)).find((e) => e.kind === "stay") as Entry & { start: string; end: string };
  const target = { kind: "stay", stay: stay.id, start: stay.start, end: stay.end };
  await ingestAll(request, [feelingItem(target, at(date, TEN + 5), 1), feelingItem(target, at(date, TEN + 30), -1)]);
  return stay;
}

// 本人の決定（Q3・spec の <対象>「この滞在の気分」）: 滞在の気分の印を外すときも短く確かめる（R2）
test("印のある滞在の気分の「衛星に出さないを外す」を押すと「この滞在の気分の印を外しますか。」が出て、やめると残り、外すと全部が印なしになる", async ({ page, request }) => {
  const date = await makeStayDay(request);
  const stay = await stayWithFeelings(request, date);
  const bucket = async (): Promise<{ records: { id: string; withheld?: boolean }[] } | undefined> => (await feelingsOf(request, date)).stays.find((s) => s.stay === stay.id);
  await callMark(request, "withhold", (await bucket())?.records[0]?.id ?? "");
  expect((await bucket())?.records.every((r) => r.withheld === true), "前提: 全部に印").toBe(true);
  const row = await openStay(page, date);
  const box = row.getByTestId("stay-feeling");
  const button = box.getByTestId("stay-feeling-withhold-button");
  await expect(button).toHaveText("衛星に出さないを外す");

  await button.click();
  const confirm = box.getByTestId("stay-feeling-withhold-release-confirm");
  await expect(confirm).toContainText("この滞在の気分の印を外しますか。");
  await confirm.getByRole("button", { name: "やめる" }).click();
  await expect(confirm).toHaveCount(0);
  await expect(button).toHaveText("衛星に出さないを外す");
  expect((await bucket())?.records.every((r) => r.withheld === true), "やめると外れない").toBe(true);

  await button.click();
  await box.getByTestId("stay-feeling-withhold-release-confirm").getByRole("button", { name: "外す" }).click();
  await expect(button).toHaveText("衛星に出さない");
  await expect.poll(async () => (await bucket())?.records.every((r) => r.withheld !== true), { message: "外すと全部が印なし" }).toBe(true);
  await expect(row.getByTestId("withhold-button"), "滞在そのものは印なしのまま").toHaveText("衛星に出さない");
});

async function expectTarget24(target: Locator, what: string): Promise<void> {
  const box = await target.boundingBox();
  expect(box, `${what} の箱`).not.toBeNull();
  expect(box?.width ?? 0, `${what} の幅が 24 CSS px 未満`).toBeGreaterThanOrEqual(24);
  expect(box?.height ?? 0, `${what} の高さが 24 CSS px 未満`).toBeGreaterThanOrEqual(24);
}

// 本人の決定（Q3）: 操作対象は 24×24 px 以上 —— 滞在のほかのボタンも測る（R5）
test("時刻順の 1 件・まとめ・その日の気分・滞在の気分の印のボタンも 24 CSS px 以上ある", async ({ page, request }) => {
  const date = await makeFoldDay(request);
  await stayWithFeelings(request, date);
  await ingestAll(request, [feelingItem({ kind: "day", date }, `${date}T08:00:00+09:00`, 1)]);
  const { row, items } = await openFold(page, date);

  await expectTarget24(markButton(items.nth(0)), "時刻順の 1 件の「出さない」");
  await expectTarget24(page.getByTestId("fold-withhold-button"), "「まとめて衛星に出さない」");
  await expectTarget24(page.getByTestId("day-feeling-withhold-button"), "その日の気分の「衛星に出さない」");
  await expectTarget24(row.getByTestId("stay-feeling-withhold-button"), "滞在の気分の「衛星に出さない」");
  // 印のある形（文字が変わる）でも 24 px を下回らない
  await markButton(items.nth(0)).click();
  await expect(markButton(items.nth(0))).toHaveText("出さないを外す");
  await expectTarget24(markButton(items.nth(0)), "時刻順の 1 件の「出さないを外す」");
});

// 外した応答が件数 0（ほかの時間帯で滞在の印が残る）なら、外れたと見せない（R6）
test("滞在の印を外した応答が件数 0 なら、日を読み直して印のある形のまま出す", async ({ page, request }) => {
  const row = await openWithheldStay(page, request);
  // サーバは印を保ったまま件数 0 を返す（ほかの滞在の時間帯に重なって 'user:span' で残る回と同じ応答）
  await page.route("**/api/records/withhold/release", (route) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify({ released: 0 }) }));
  await row.getByTestId("withhold-button").click();
  const [reread] = await Promise.all([
    page.waitForResponse((r) => r.url().includes("/api/day?date=") && r.request().method() === "GET"),
    row.getByTestId("withhold-release-confirm").getByRole("button", { name: "外す" }).click(),
  ]);

  expect(reread.status(), "日を読み直す").toBe(200);
  await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さないを外す");
  await row.getByRole("button", { expanded: true }).first().click();
  await expect(row.getByTestId("row-withheld")).toHaveText("出さない");
});

// 滞在の印を付け外しすると、開いている時刻順の記録の滞在の印もその場で変わる（R8）
test("開いた滞在に印を付けると、中の書庫の記録がその場で「出さない（滞在の印）」になり、外すと「出さない」のボタンに戻る", async ({ page, request }) => {
  const date = await makeArchiveDay(request, (d) => [activityItem(d, 5, "動画 5", true)]);
  const row = await openStay(page, date);
  const item = row.getByTestId("records").locator("> li").first();
  await expect(item).toContainText("動画 5");
  await expect(markButton(item)).toHaveText("出さない");

  await row.getByTestId("withhold-button").click();
  await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さないを外す");
  await expect(item.getByTestId("record-by-span")).toHaveText(SPAN_TEXT);
  await expect(markButton(item)).toHaveCount(0);

  await row.getByTestId("withhold-button").click();
  await row.getByTestId("withhold-release-confirm").getByRole("button", { name: "外す" }).click();
  await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さない");
  await expect(item.getByTestId("record-by-span")).toHaveCount(0);
  await expect(markButton(item)).toHaveText("出さない");
});

// 画面が覚えた印の値は、読み直した値に勝たない（R11）
test("その日の気分に印を付けた後、別の求めで外されてから日を行き来すると、欄の「出さない」は消える", async ({ page, request }) => {
  const date = await takeEmptyDay(request);
  await ingestAll(request, [feelingItem({ kind: "day", date }, `${date}T08:00:00+09:00`, 1)]);
  await openDay(page, date);
  const head = page.getByTestId("day-feeling");
  await head.getByTestId("day-feeling-withhold-button").click();
  await expect(head.getByTestId("day-feeling-withheld")).toHaveText("出さない");
  const records = (await feelingsOf(request, date)).day.records;
  expect(await callMark(request, "withhold/release", records[0].id), "別の求めで外す").toBe(1);

  await page.getByRole("button", { name: "次の日" }).click();
  await expect(page).toHaveURL(new RegExp(`#/day/${nextDate(date)}$`));
  await page.getByRole("button", { name: "前の日" }).click();
  await expect(page).toHaveURL(new RegExp(`#/day/${date}$`));
  await expect(head.getByTestId("day-feeling-text")).not.toHaveText(/読み込み/);
  await expect(head.getByTestId("day-feeling-withhold-button")).toHaveText("衛星に出さない");
  await expect(head.getByTestId("day-feeling-withheld")).toHaveCount(0);
});

// ================================================================ Task 11: 離席・停止・除外・取れていない区間の行（Q5。D34・D36（仮））

/** 内容を持たない 4 つの行（行の文字の目印と、行を作る記録の種類）。 */
const BLANK_ROWS = [
  { name: "PC の離席", text: "離席", kind: "away" },
  { name: "PC の停止", text: "PC 停止", kind: "stopped" },
  { name: "PC の除外の件数", text: "除外", kind: "excluded" },
  { name: "携帯の取れていない区間", text: "取れていない", kind: "unavailable" },
] as const;

/** 10:00 から 61 分の滞在の中に、離席（10:10〜10:20）・停止・除外の件数・携帯の取れていない区間がある日を作る。 */
async function makeBlankDay(request: APIRequestContext): Promise<string> {
  const date = await makeStayDay(request, 61);
  const pc = `e2e-st24-pc-${TAG}`;
  const span = (kind: string, from: number, to: number, extra: Record<string, unknown> = {}): Record<string, unknown> =>
    rawItem("c02-window", pc, "collected", date, from, { kind, at: at(date, TEN + from), range_end: at(date, TEN + to), ...extra });
  await ingestAll(request, [
    // 離席は「離席した」と「戻った」の対で届く（記録の時刻はどちらも離席の始まり）
    rawItem("c02-window", pc, "collected", date, 10, { kind: "idle", transition: "enter", at: at(date, TEN + 10) }),
    span("idle", 10, 20, { transition: "leave" }),
    span("powered-off", 22, 25),
    span("excluded", 30, 35, { excluded_count: 3 }),
    rawItem("c01-app-usage", `e2e-st24-ph-${TAG}`, "collected", date, 40, { kind: "gap", begin: at(date, TEN + 40), end: at(date, TEN + 45), reason: "retention" }),
  ]);
  return date;
}

const blankRow = (row: Locator, text: string): Locator => row.getByTestId("records").locator("> li", { hasText: text });

async function openBlankDay(page: Page, request: APIRequestContext): Promise<{ date: string; row: Locator }> {
  const date = await makeBlankDay(request);
  const row = await openStay(page, date);
  for (const b of BLANK_ROWS) await expect(blankRow(row, b.text), `${b.name} の行`).toHaveCount(1);
  return { date, row };
}

async function markedKinds(request: APIRequestContext, date: string): Promise<string[]> {
  return (await recordsOf(request, date)).filter((r) => r.withheld === true && BLANK_ROWS.some((b) => b.kind === r.kind)).map((r) => r.kind as string).sort();
}

// Scenario: 離席・停止・除外・取れていない区間の行にも印を付けられる
test("離席・停止・除外の件数・取れていない区間の行の「出さない」を押すと、確認なしに印が付く", async ({ page, request }) => {
  const { date, row } = await openBlankDay(page, request);
  for (const b of BLANK_ROWS) {
    const item = blankRow(row, b.text);
    await expectTarget24(markButton(item), `${b.name} の「出さない」`);
    await markButton(item).click();
    await expect(item.getByTestId("record-withhold-confirm"), `${b.name}: 確認は出ない`).toHaveCount(0);
    await expect(item.getByTestId("record-withheld"), `${b.name}: 行の右の文字`).toHaveText("出さない");
    await expect(markButton(item), `${b.name}: ボタンの文字`).toHaveText("出さないを外す");
  }
  expect(await markedKinds(request, date), "サーバで印が付いた行").toEqual(["away", "excluded", "stopped", "unavailable"]);
});

// Scenario: 離席の行の印を外すときは 1 件と同じに確かめる
test("印を付けた離席の行の「出さないを外す」を押すと、印は外れずに確認が出る", async ({ page, request }) => {
  const { date, row } = await openBlankDay(page, request);
  const item = blankRow(row, "離席");
  await markButton(item).click();
  await expect(markButton(item)).toHaveText("出さないを外す");
  await markButton(item).click();

  const confirm = item.getByTestId("record-withhold-confirm");
  await expect(confirm).toContainText("この 1 件の印を外しますか。");
  await expect(confirm.getByRole("button", { name: "外す" })).toBeVisible();
  await expect(confirm.getByRole("button", { name: "やめる" })).toBeVisible();
  await expect(item.getByTestId("record-withheld")).toHaveText("出さない");
  expect(await markedKinds(request, date), "まだ印は付いたまま").toEqual(["away"]);
});

// Scenario: 離席・停止・除外・取れていない区間の行も、確認で外すを選ぶと印が外れる
test("4 つの行のそれぞれで、確認で「外す」を選ぶと印が外れる", async ({ page, request }) => {
  const { date, row } = await openBlankDay(page, request);
  for (const b of BLANK_ROWS) {
    const item = blankRow(row, b.text);
    await markButton(item).click();
    await expect(markButton(item), `${b.name}: 印を付け終えた`).toHaveText("出さないを外す");
  }
  expect((await markedKinds(request, date)).length, "4 行に付いた").toBe(4);

  for (const b of BLANK_ROWS) {
    const item = blankRow(row, b.text);
    await markButton(item).click();
    await expect(item.getByTestId("record-withhold-confirm"), `${b.name}: 確認の文`).toContainText("この 1 件の印を外しますか。");
    await item.getByTestId("record-withhold-confirm").getByRole("button", { name: "外す" }).click();
    await expect(item.getByTestId("record-withheld"), `${b.name}: 「出さない」の文字が消える`).toHaveCount(0);
    await expect(markButton(item), `${b.name}: ボタンの文字`).toHaveText("出さない");
  }
  expect(await markedKinds(request, date), "サーバで印が外れた").toEqual([]);
});

// Scenario: 滞在に印を付けた時間の中の離席の行は、印の無いまま 1 件で付けられる
test("滞在に印を付けた時間の中の離席の行には印が無く、「出さない」を押すと確認なしに印が付く", async ({ page, request }) => {
  const date = await makeBlankDay(request);
  await callMark(request, "withhold", await stayIdOf(request, date));
  const row = await openStay(page, date);
  const item = blankRow(row, "離席");

  await expect(item.getByTestId("record-withheld"), "印は無い").toHaveCount(0);
  await expect(markButton(item), "「出さない」のボタンが出る").toHaveText("出さない");
  await expect(item.getByTestId("record-by-span"), "「出さない（滞在の印）」は出ない").toHaveCount(0);
  await expect(item, "文字「出さない（滞在の印）」は無い").not.toContainText(SPAN_TEXT);
  expect(await markedKinds(request, date), "押す前は印なし").toEqual([]);

  await markButton(item).click();
  await expect(item.getByTestId("record-withhold-confirm"), "確認なし").toHaveCount(0);
  await expect(item.getByTestId("record-withheld")).toHaveText("出さない");
  expect(await markedKinds(request, date), "押すと印が付く").toEqual(["away"]);
});
