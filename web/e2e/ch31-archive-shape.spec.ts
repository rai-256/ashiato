// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

const BOX_MAX_PX = 160;

type Status = Record<string, unknown>;

async function openWithPendingShape(page: Page, crowded = false): Promise<void> {
  await page.route("**/api/archives/status**", async (route) => {
    const response = await route.fetch();
    const base = (await response.json()) as Status;
    const long = "takeout-20260913T041200Z-001-with-a-very-long-name-that-wraps.zip";
    await route.fulfill({
      response,
      json: {
        ...base,
        ...(crowded
          ? {
              reading: {
                file_name: long,
                inner_path: "Takeout/Location History/Records.json",
                items_read: 410_000,
                started_at: "2026-09-15T02:30:00Z",
              },
              inbox: {
                capturable: false,
                blockers: ["dedicated_inbox_unreadable", "downloads_unreadable"],
                emitted_at: new Date().toISOString(),
              },
              latest_archive: {
                file_name: long,
                first_seen_at: "2026-09-13T04:12:00Z",
                outcome: "unreadable",
                unreadable_kind: "broken_zip",
                inserted: 0,
                duplicate: 0,
                unreadable: 0,
                previously_read_at: null,
              },
            }
          : {}),
        pending_shape: { archives: 2, files: 3 },
      },
    });
  });
  await page.setViewportSize({ width: 360, height: 640 });
  await page.goto("/#/coverage");
  const box = page.getByTestId("latest-archive");
  await expect(box).toBeVisible();
  await expect(box.getByTestId("archive-row-loading")).toHaveCount(0);
  await expect(box.getByTestId("archive-row-failed")).toHaveCount(0);
  await expect(page.locator("[data-role=grid]").nth(4)).toBeVisible();
}

// Scenario: 形の確認を待つ知らせにコマンドの名前が出ない
test("形の確認を待つ知らせはコマンド名を隠す", async ({ page }) => {
  await openWithPendingShape(page);
  const box = page.getByTestId("latest-archive");
  await expect(box).toContainText("形の確認を待っている書庫が 2 冊あります");
  await expect(box).not.toContainText("tools/archive-shape.sh");
  await expect(page.getByRole("button", { name: "どうすれば？" })).toHaveAttribute("aria-expanded", "false");
  await expect(page.getByTestId("archive-shape-help")).toHaveCount(0);
});

// Scenario: 「どうすれば？」を押すと直し方が箱の下に出る
test("どうすればを押すと、箱の下に直し方が開閉する", async ({ page }) => {
  await openWithPendingShape(page);
  const box = page.getByTestId("latest-archive");
  const toggle = page.getByRole("button", { name: "どうすれば？" });
  const foldedBox = (await box.boundingBox())!;
  expect(foldedBox.height).toBeLessThanOrEqual(BOX_MAX_PX);
  const foldedToggle = (await toggle.boundingBox())!;
  expect(foldedToggle.width).toBeGreaterThanOrEqual(24);
  expect(foldedToggle.height).toBeGreaterThanOrEqual(24);
  await expect(toggle).toHaveAttribute("aria-expanded", "false");

  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
  const openBox = (await box.boundingBox())!;
  const help = page.getByTestId("archive-shape-help");
  await expect(help).toContainText("tools/archive-shape.sh");
  expect(await help.evaluate((element) => element.scrollWidth)).toBeLessThanOrEqual(
    await help.evaluate((element) => element.clientWidth),
  );
  const helpBox = (await help.boundingBox())!;
  expect(openBox.height).toBeLessThanOrEqual(BOX_MAX_PX);
  expect(helpBox.y).toBeGreaterThanOrEqual(openBox.y + openBox.height);
  expect(await toggle.boundingBox()).toMatchObject({ width: expect.any(Number), height: expect.any(Number) });
  const openToggle = (await toggle.boundingBox())!;
  expect(openToggle.width).toBeGreaterThanOrEqual(24);
  expect(openToggle.height).toBeGreaterThanOrEqual(24);

  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  const closedBox = (await box.boundingBox())!;
  expect(closedBox.height).toBeLessThanOrEqual(BOX_MAX_PX);
  await expect(help).toHaveCount(0);
});

// Scenario: 直し方を開いても、読めなかった書庫の知らせは省かれない
test("直し方を開いても、読めなかった書庫の知らせを残す", async ({ page }) => {
  await openWithPendingShape(page, true);
  const box = page.getByTestId("latest-archive");
  await expect(box).toContainText("読めなかった書庫です");
  await page.getByRole("button", { name: "どうすれば？" }).click();
  await expect(box).toContainText("読めなかった書庫です");
  await expect(box.getByTestId("archive-row-latest")).toBeVisible();
  expect((await box.boundingBox())!.height).toBeLessThanOrEqual(BOX_MAX_PX);
});
