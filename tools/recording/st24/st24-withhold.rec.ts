// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type APIRequestContext, type Locator, type Page } from "@playwright/test";

/**
 * 録画専用（人間が後から動画で見る）。ST24「衛星に出さない」を 1 本の流れで撮る:
 * 滞在の詳細のボタン（「この滞在を消す」のすぐ上）→ 押すと確認なしで付き、閉じた行に「出さない」
 * → 外すと確認が出て、やめると残る → 外すと消える → 畳んだ行の中の 1 件に付ける
 * → まとめて付ける（確認なし）→ まとめて外す（確認は 1 回）。
 *
 * 録画はハーネスの `scripts/record-run` が対象コミットの `web/e2e-recording/` へ写して走らせるので、
 * 既存 e2e の相対 import（`../e2e/auth` など）は使わず、helper はここに写す。
 * 手順とアサーションは `web/e2e/st24-withhold.spec.ts` の同名の Scenario の写し。足したのは見るための短い停止（HOLD）だけ。
 * 自分の日（2021-01-01 から空いている日）を作って行うので、偽データの滞在に印を残さない。
 */
declare const process: { env: Record<string, string | undefined> };

const HOLD = Number(process.env.REC_HOLD_MS ?? 1200);
const USER = "00000000-0000-0000-0000-000000000000";
const MINUTE_MS = 60_000;
const TEN = 10 * 60;
const TAG = Math.random().toString(36).slice(2, 8);

function bearer(): Record<string, string> {
  const token = process.env.API_TOKEN;
  if (!token) throw new Error("API_TOKEN が無い");
  return { Authorization: `Bearer ${token}` };
}

/** 画面のログインの印（Secure cookie は Node の request へ自動では付かないので明示する。web/e2e/auth.ts と同じ理由） */
async function cookieOf(page: Page): Promise<Record<string, string>> {
  const cookies = await page.context().cookies();
  if (cookies.length === 0) throw new Error("ログインの印が無い");
  return { cookie: cookies.map(({ name, value }) => `${name}=${value}`).join("; ") };
}

function at(date: string, minute: number): string {
  return new Date(Date.parse(`${date}T00:00:00+09:00`) + minute * MINUTE_MS).toISOString();
}

function rawItem(source: string, device: string, date: string, minute: number, body: Record<string, unknown>): Record<string, unknown> {
  return {
    id: crypto.randomUUID(),
    user_id: USER,
    logical_source: source,
    external_id: null,
    device_id: device,
    origin: "collected",
    event_time: at(date, minute),
    tz_offset_min: 540,
    tz_id: "Asia/Tokyo",
    schema_version: 1,
    raw: JSON.stringify(body),
    payload: body,
  };
}

interface Entry {
  kind: string;
}

interface Rec {
  id: string;
  title?: string;
  withheld?: boolean;
}

async function entriesOf(request: APIRequestContext, auth: Record<string, string>, date: string): Promise<Entry[]> {
  const res = await request.get(`/api/day?date=${date}`, { headers: auth });
  expect(res.status(), `GET /day ${date}`).toBe(200);
  return ((await res.json()) as { entries: Entry[] }).entries;
}

async function recordsOf(request: APIRequestContext, auth: Record<string, string>, date: string): Promise<Rec[]> {
  const res = await request.get(`/api/day/records?date=${date}`, { headers: auth });
  expect(res.status(), `GET /day/records ${date}`).toBe(200);
  return (await res.json()) as Rec[];
}

async function ingestAll(request: APIRequestContext, items: Record<string, unknown>[]): Promise<void> {
  const res = await request.post("/api/ingest", { headers: bearer(), data: items });
  const body = (await res.json()) as { accepted: boolean }[];
  expect(body.filter((r) => !r.accepted), `取り込みが断られた（status ${res.status()}）`).toEqual([]);
}

let nextDay = "2021-01-01";
/** 空いている日に 13 分の滞在（10:00 から）を作る。`windows` なら同じアプリの PC のウィンドウ 5 件（10:02〜10:06）も足す */
async function makeDay(request: APIRequestContext, auth: Record<string, string>, windows: boolean): Promise<string> {
  let date = nextDay;
  for (;;) {
    date = nextDay;
    nextDay = new Date(Date.parse(`${date}T12:00:00Z`) + 86_400_000).toISOString().slice(0, 10);
    if ((await entriesOf(request, auth, date)).every((e) => e.kind === "no-record")) break;
  }
  const lat = Math.round((5 + Math.random() * 20) * 1e7) / 1e7;
  const lon = Math.round((100 + Math.random() * 25) * 1e7) / 1e7;
  await ingestAll(request, Array.from({ length: 13 }, (_, i) => rawItem("c01-location", `rec-st24-${TAG}`, date, TEN + i, { lat, lon, acc_m: 10 })));
  expect((await entriesOf(request, auth, date)).filter((e) => e.kind === "stay"), `${date} の滞在`).toHaveLength(1);
  if (windows) {
    await ingestAll(request, [2, 3, 4, 5, 6].map((m) =>
      rawItem("c02-window", `rec-st24-pc-${TAG}`, date, TEN + m, { kind: "foreground", at: at(date, TEN + m), app_name: "Code", process_name: "code.exe", title: `窓 ${m}` })));
  }
  return date;
}

async function openStay(page: Page, date: string): Promise<Locator> {
  await page.goto(`/#/day/${date}`);
  await page.reload();
  await expect(page.getByTestId("day-view")).toBeVisible();
  await expect(page.getByTestId("day-loading")).toBeHidden({ timeout: 15_000 });
  const row = page.getByTestId("row-stay");
  await expect(row).toHaveCount(1);
  await row.getByRole("button", { expanded: false }).first().click();
  await expect(row.getByTestId("withhold-button")).toBeVisible();
  return row;
}

const markButton = (item: Locator): Locator => item.getByTestId("record-withhold-button");

test("ST24 録画: 滞在と時刻順の記録に「衛星に出さない」を付け外しする", async ({ page }) => {
  test.setTimeout(180_000);
  const request = page.request;
  await page.goto("/#/coverage");
  const auth = await cookieOf(page);

  const stayDay = await makeDay(request, auth, false);
  let row!: Locator;
  await test.step("1. 滞在を開くと「衛星に出さない」が「この滞在を消す」のすぐ上にある", async () => {
    row = await openStay(page, stayDay);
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
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("2. 押すと確認なしで付き、閉じた行の右端に「出さない」が出る", async () => {
    await expect(row.getByTestId("row-withheld")).toHaveCount(0);
    await row.getByTestId("withhold-button").click();
    await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さないを外す");
    await expect(page.getByRole("alertdialog")).toHaveCount(0);
    await expect(row.getByTestId("withhold-release-confirm")).toHaveCount(0);
    // 添え書きを出さない: ボタンの文字だけ
    await expect(row.getByTestId("withhold-control")).toHaveText("衛星に出さないを外す");
    await page.waitForTimeout(HOLD);
    await row.getByRole("button", { expanded: true }).first().click();
    const tag = row.getByTestId("row-withheld");
    await expect(tag).toHaveText("出さない");
    const [r, t] = [await row.boundingBox(), await tag.boundingBox()];
    expect((t?.x ?? 0) + (t?.width ?? 0), "行の右端にある").toBeGreaterThan(((r?.x ?? 0) + (r?.width ?? 0)) * 0.9);
    await page.waitForTimeout(HOLD);
    // 読み直しても付いたまま
    row = await openStay(page, stayDay);
    await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さないを外す");
    await row.getByRole("button", { expanded: true }).first().click();
    await expect(row.getByTestId("row-withheld")).toHaveText("出さない");
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("3. 外そうとするとその場で確認が出て、やめると印は残る", async () => {
    await row.getByRole("button", { expanded: false }).first().click();
    await row.getByTestId("withhold-button").click();
    const confirm = row.getByTestId("withhold-release-confirm");
    await expect(confirm).toContainText("この滞在とその時間の位置の印を外しますか。");
    await expect(confirm.getByRole("button", { name: "外す" })).toBeVisible();
    await expect(confirm).not.toContainText("衛星が");
    await page.waitForTimeout(HOLD * 2);
    await confirm.getByRole("button", { name: "やめる" }).click();
    await expect(confirm).toHaveCount(0);
    await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さないを外す");
    await row.getByRole("button", { expanded: true }).first().click();
    await expect(row.getByTestId("row-withheld")).toHaveText("出さない");
    await page.waitForTimeout(HOLD);
    await row.getByRole("button", { expanded: false }).first().click();
  });

  await test.step("4. 確認で「外す」を選ぶと印が外れ、閉じた行の「出さない」が消える", async () => {
    await row.getByTestId("withhold-button").click();
    await row.getByTestId("withhold-release-confirm").getByRole("button", { name: "外す" }).click();
    await expect(row.getByTestId("withhold-button")).toHaveText("衛星に出さない");
    await expect(row.getByTestId("withhold-release-confirm")).toHaveCount(0);
    await row.getByRole("button", { expanded: true }).first().click();
    await expect(row.getByTestId("row-withheld")).toHaveCount(0);
    await page.waitForTimeout(HOLD * 2);
  });

  const foldDay = await makeDay(request, auth, true);
  let items!: Locator;
  await test.step("5. 畳んだ行の中の 1 件の「出さない」を押すと、その 1 件にだけ印が付く", async () => {
    const opened = await openStay(page, foldDay);
    const records = opened.getByTestId("records");
    await records.getByRole("button", { expanded: false }).first().click();
    const fold = records.getByTestId("fold-records");
    await expect(fold).toBeVisible();
    items = fold.locator("> li");
    await expect(items).toHaveCount(5);
    await page.waitForTimeout(HOLD);
    await markButton(items.nth(1)).click();
    await expect(markButton(items.nth(1))).toHaveText("出さないを外す");
    for (const i of [0, 2, 3, 4]) await expect(markButton(items.nth(i))).toHaveText("出さない");
    const marked = (await recordsOf(request, auth, foldDay)).filter((r) => r.withheld === true).map((r) => r.title);
    expect(marked, "サーバで印が付いた記録").toEqual(["窓 3"]);
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("6. 「まとめて衛星に出さない」を押すと、確認なしに 5 件の全部が印ありになる", async () => {
    const bulk = page.getByTestId("fold-withhold-button");
    await expect(bulk).toHaveText("まとめて衛星に出さない");
    await bulk.click();
    await expect(bulk).toHaveText("まとめて衛星に出さないを外す");
    await expect(page.getByTestId("fold-withhold-confirm"), "確認は出ない").toHaveCount(0);
    for (let i = 0; i < 5; i += 1) await expect(markButton(items.nth(i))).toHaveText("出さないを外す");
    expect((await recordsOf(request, auth, foldDay)).filter((r) => r.withheld === true), "サーバで印が付いた記録の数").toHaveLength(5);
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("7. まとめて外すと確認は 1 回だけ出て、外すと 5 件の全部が印なしになる", async () => {
    await page.getByTestId("fold-withhold-button").click();
    const confirm = page.getByTestId("fold-withhold-confirm");
    await expect(confirm, "確認は 1 回だけ").toHaveCount(1);
    await expect(confirm).toContainText("5 件の印を外しますか。");
    await page.waitForTimeout(HOLD * 2);
    await confirm.getByRole("button", { name: "外す" }).click();
    await expect(confirm).toHaveCount(0);
    await expect(page.getByTestId("fold-withhold-button")).toHaveText("まとめて衛星に出さない");
    for (let i = 0; i < 5; i += 1) await expect(markButton(items.nth(i))).toHaveText("出さない");
    expect((await recordsOf(request, auth, foldDay)).filter((r) => r.withheld === true)).toHaveLength(0);
    await page.waitForTimeout(HOLD * 2);
  });
});
