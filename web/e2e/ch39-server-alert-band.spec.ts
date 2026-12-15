// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";

/**
 * 見出しの上のサーバの異常の帯を本物のブラウザで確かめる（CH39 / Task 10 / design D10（仮）・D12（仮））。
 * アサートするのは帯の有無・文字・問い合わせの回数と URL。
 *
 * 共有のサーバはバックアップを切って起きるので異常を作れない。応答は `page.route` で差し替え、差し替える中身は
 * サーバの試験が形を固定する材料を写さずに読む（D15）。どの状態で何を返すかはサーバの試験が持つ。
 */

type Alert = { alert_id: number; domain: string; kind: string; since: string; last_success_at: string | null };
type Body = { status: string; judged_at: string; alerts?: Alert[] };

const material = (name: string): Body =>
  JSON.parse(readFileSync(`../crates/server/tests/fixtures/server-alerts/ch39-${name}.json`, "utf8")) as Body;

async function answer(page: Page, body: Body): Promise<void> {
  await page.route("**/api/server-alerts*", (route) => route.fulfill({ json: body }));
}

const isAlerts = (url: string): boolean => new URL(url).pathname === "/api/server-alerts";

/** 頁を開き、問い合わせの答えが画面に届き終わるまで待つ（届く前の「帯が無い」で合格しない）。 */
async function openAnswered(page: Page, path: string): Promise<void> {
  const answered = page.waitForResponse((r) => isAlerts(r.url()));
  await page.goto(path);
  await (await answered).finished();
  await expect(page.locator("h1")).toBeVisible();
  // timing-ok: 本文を読んで描くまでの間。短すぎても「帯が無い」側へ緩むだけで、落ちはしない
  await page.waitForTimeout(500);
}

const band = (page: Page) => page.getByTestId("server-alert-band");

async function bandAboveHeading(page: Page): Promise<void> {
  const b = await band(page).boundingBox();
  const h1 = await page.locator("h1").boundingBox();
  expect((b?.y ?? 0) + (b?.height ?? 0)).toBeLessThanOrEqual(h1?.y ?? 0);
}

// Scenario: サーバの異常があると 1 日の画面の上に帯が出る
test("サーバの異常があると 1 日の画面の上に帯が出る", async ({ page }) => {
  await answer(page, material("stale"));
  await page.goto("/#/day/");
  await expect(band(page)).toBeVisible();
  await expect(band(page)).toContainText("バックアップが取れていません");
  await expect(band(page)).toContainText("12/9 02:00");
  await bandAboveHeading(page);
});

// Scenario: サーバの異常の帯は稼働状況の頁にも出る
test("サーバの異常の帯は稼働状況の頁にも出る", async ({ page }) => {
  await answer(page, material("stale"));
  await page.goto("/#/coverage");
  await expect(band(page)).toContainText("バックアップが取れていません");
  await bandAboveHeading(page);
});

// Scenario: サーバの異常が無ければ帯は出ない
test("サーバの異常が無ければ帯は出ない", async ({ page }) => {
  await answer(page, { ...material("stale"), alerts: [] });
  await openAnswered(page, "/#/day/");
  await expect(band(page)).toHaveCount(0);
});

// Scenario: 判定を待っている間はサーバの異常の帯が出ない
test("判定を待っている間はサーバの異常の帯が出ない", async ({ page }) => {
  const { judged_at } = material("stale");
  await answer(page, { status: "pending", judged_at });
  await openAnswered(page, "/#/day/");
  await expect(band(page)).toHaveCount(0);
});

// Scenario: サーバの異常の問い合わせに失敗したら帯は出ない
test("サーバの異常の問い合わせに失敗したら帯は出ない", async ({ page }) => {
  await page.route("**/api/server-alerts*", (route) => route.fulfill({ status: 500, body: "failed" }));
  await openAnswered(page, "/#/day/");
  await expect(band(page)).toHaveCount(0);
  await expect(page.getByTestId("day-title")).toBeVisible();
});

// Scenario: サーバの異常の帯は頁を開いたときに 1 回だけ問い合わせる
test("サーバの異常の帯は頁を開いたときに 1 回だけ問い合わせる", async ({ page }) => {
  await answer(page, material("stale"));
  const requests: string[] = [];
  page.on("request", (r) => {
    if (isAlerts(r.url())) requests.push(r.url());
  });
  await page.goto("/#/day/");
  await expect(band(page)).toBeVisible();
  // timing-ok: 「1 分間そのまま置く」が Scenario の条件。増えないことを見るので、長くなる側へだけ外れる
  await page.waitForTimeout(60_000);
  expect(requests).toHaveLength(1);
});

// Scenario: 知らない種類の 1 件は帯に出ない
test("知らない種類の 1 件は帯に出ない", async ({ page }) => {
  const body = material("unknown");
  const alerts = (body.alerts ?? []).filter((a) => a.domain === "backup");
  expect(alerts).toHaveLength(1);
  await answer(page, { ...body, alerts });
  await openAnswered(page, "/#/day/");
  await expect(band(page)).toHaveCount(0);
});

// Scenario: 画面はサーバの異常の一覧を端末識別子を添えずに問い合わせる
test("画面はサーバの異常の一覧を端末識別子を添えずに問い合わせる", async ({ page }) => {
  const sent = page.waitForRequest((r) => isAlerts(r.url()));
  await page.goto("/#/day/");
  expect(new URL((await sent).url()).searchParams.has("device_id")).toBe(false);
});
