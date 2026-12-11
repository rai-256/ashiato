// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

const day = (criteria: Array<Record<string, number>>, entries: Array<Record<string, unknown>>) => ({
  date: "2026-07-11",
  criteria,
  entries,
});

async function openDay(page: Page, body: Record<string, unknown>) {
  await page.route("**/api/day?date=2026-07-11", (route) => route.fulfill({ json: body }));
  await page.goto("/#/day/2026-07-11");
  await expect(page.getByTestId("day-view")).toBeVisible();
  await expect(page.getByTestId("day-loading")).toBeHidden();
}

// Scenario: 基準を変えて作り直すと一覧の基準の表示が変わる
test("基準を変えて作り直すと一覧の基準の表示が変わる", async ({ page }) => {
  await openDay(page, day(
    [{ criteria_id: 1, radius_m: 50, min_minutes: 10 }],
    [{ kind: "stay", start: "2026-07-11T00:00:00Z", end: "2026-07-11T01:00:00Z", id: "stay", criteria_id: 1 }],
  ));

  const criteria = page.getByTestId("criteria");
  await expect(criteria).toHaveText("滞在は、半径 50 m の中に 10 分以上とどまった時間です");
  await expect(criteria).not.toContainText("で作った");
});

// Scenario: 基準の違う滞在が混ざると行に基準が添えられる
test("基準の違う滞在が混ざると行に基準が添えられる", async ({ page }) => {
  await openDay(page, day(
    [
      { criteria_id: 2, radius_m: 100, min_minutes: 10 },
      { criteria_id: 1, radius_m: 50, min_minutes: 10 },
    ],
    [
      { kind: "stay", start: "2026-07-11T00:00:00Z", end: "2026-07-11T01:00:00Z", id: "main", criteria_id: 2 },
      { kind: "stay", start: "2026-07-11T02:00:00Z", end: "2026-07-11T03:00:00Z", id: "other", criteria_id: 1 },
    ],
  ));

  await expect(page.getByTestId("criteria")).toHaveText(
    "滞在は、半径 100 m の中に 10 分以上とどまった時間です（一部の滞在は 半径 50 m・10 分で数えた）",
  );
  await expect(page.getByTestId("row-stay").nth(1).getByTestId("row-criteria")).toHaveText("半径 50 m・10 分");
  await expect(page.getByTestId("criteria")).not.toContainText("で作った");
});
