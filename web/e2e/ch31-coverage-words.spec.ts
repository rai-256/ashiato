// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

const achievement = (overrides: Record<string, unknown> = {}) => ({
  sources: [
    ["c01-location", "携帯端末の位置", 90, 95, 90.25],
    ["c01-app-usage", "携帯端末のアプリ利用", 19, 20, 19],
    ["c01-photo", "端末に保存された写真", 100, 100, 95],
    ["c02-window", "PC のウィンドウ", 95, 100, 95],
    ["c02-browser-history", "PC のブラウザ履歴", 80, 100, 95],
  ].map(([logical_source, display_name, achieved_days, denominator, threshold]) => ({
    logical_source,
    named_source: logical_source,
    display_name,
    subject: "device",
    collection_started_on: "2026-01-01",
    achieved_days,
    denominator,
    threshold,
    met: Number(achieved_days) >= Number(threshold),
    window_closed: true,
    window_closes_on: "2027-01-01",
  })),
  verdict: false,
  failing: ["c02-browser-history"],
  confirmed: true,
  confirms_on: "2027-01-01",
  days_until_confirmed: 0,
  not_started: [],
  ...overrides,
});

async function openWithAchievement(page: Page, body: Record<string, unknown>) {
  await page.route("**/api/coverage/achievement", (route) => route.fulfill({ json: body }));
  await page.goto("/#/coverage");
  await expect(page.getByTestId("achievement")).toBeVisible();
}

// Scenario: 5 本の達成日数と合否が出る
test("5 本の達成日数と合否が出る", async ({ page }) => {
  await openWithAchievement(page, achievement());
  const panel = page.getByTestId("achievement");
  await expect(panel).toContainText("対象の日の 95 % に届かないソースがある");
  await expect(panel.locator("thead th")).toHaveText(["ソース", "動いていた日", "対象の日", "必要な日（95 %）"]);
  await expect(panel.locator("thead")).not.toContainText("分母");
  await expect(panel.locator("thead")).not.toContainText("線");
  const rows = [
    ["90", "95", "91"],
    ["19", "20", "19"],
    ["100", "100", "95"],
    ["95", "100", "95"],
    ["80", "100", "95"],
  ];
  for (const [index, values] of rows.entries()) {
    await expect(panel.locator("tbody tr").nth(index).locator("td")).toHaveText(values);
  }
  await expect(panel.locator("table")).toHaveAttribute("aria-label", "収集が動いていた日数");
  await expect(panel.getByTestId("confirmation")).toHaveText("確定");
});

// Scenario: 必要な日は線を切り上げた整数で出る
test("必要な日は線を切り上げた整数で出る", async ({ page }) => {
  await openWithAchievement(page, achievement());
  await expect(page.getByTestId("threshold-c01-location")).toHaveText("91");
  await expect(page.getByTestId("threshold-c01-app-usage")).toHaveText("19");
});

// Scenario: 対象の日が 0 のソースの必要な日は「—」
test("対象の日が 0 のソースの必要な日は「—」", async ({ page }) => {
  const body = achievement();
  const sources = body.sources as Record<string, unknown>[];
  sources[0] = { ...sources[0], denominator: 0, threshold: 0, achieved_days: 0 };
  sources[1] = { ...sources[1], collection_started_on: null };
  await openWithAchievement(page, body);
  await expect(page.getByTestId("threshold-c01-location")).toHaveText("—");
  await expect(page.getByTestId("threshold-c01-app-usage")).toHaveText("未開始");
  await expect(page.getByTestId("achievement")).not.toContainText("0.00");
});
