// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

/** 録画用。CH39 のサーバの異常の帯を、日ごとの画面と稼働状況の画面で見せる。 */
declare const process: { env: Record<string, string | undefined> };

const HOLD = Number(process.env.REC_HOLD_MS ?? 1200);
const stale = {
  status: "ready",
  judged_at: "2026-12-11T02:00:00Z",
  alerts: [{ alert_id: 39, domain: "backup", kind: "backup_stale", since: "2026-12-09T17:00:00Z", last_success_at: "2026-12-08T17:00:00Z" }],
};

async function answer(page: Page): Promise<void> {
  await page.route("**/api/server-alerts*", (route) => route.fulfill({ json: stale }));
}

test("CH39 録画: サーバのバックアップ異常が日ごとの画面と稼働状況の上に帯で出る", async ({ page }) => {
  await answer(page);
  await test.step("1. 日ごとの画面を開くと、見出しの上にバックアップが取れていない帯が出る", async () => {
    await page.goto("/#/day/");
    const band = page.getByTestId("server-alert-band");
    await expect(band).toBeVisible();
    await expect(band).toContainText("バックアップが取れていません");
    await expect(band).toContainText("12/9 02:00");
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("2. 稼働状況を開いても、同じ帯が見出しの上に出る", async () => {
    await page.goto("/#/coverage");
    const band = page.getByTestId("server-alert-band");
    await expect(band).toContainText("バックアップが取れていません");
    const box = await band.boundingBox();
    const heading = await page.locator("h1").boundingBox();
    expect((box?.y ?? Infinity) + (box?.height ?? 0)).toBeLessThanOrEqual(heading?.y ?? -Infinity);
    await page.waitForTimeout(HOLD * 3);
  });
});
