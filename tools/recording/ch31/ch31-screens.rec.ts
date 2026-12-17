// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

/**
 * 録画専用（人間が後から動画で見る）。CH31 の画面をアドレスで順に開き、
 * 携帯と PC の両方で共通の行き先・マスタの 2 タブ・気分を書く画面を撮る。
 * アサーションは web/e2e/ch31-nav.spec.ts と ch31-feel-leave.spec.ts の写し。
 */
declare const process: { env: Record<string, string | undefined> };

const PHONE = { width: 360, height: 640 };
const DESKTOP = { width: 1280, height: 800 };
const HOLD = Number(process.env.REC_HOLD_MS ?? 1200);
const DESTINATIONS = ["今日", "稼働状況", "マスタ管理", "設定"];

test.use({ storageState: { cookies: [], origins: [] } });

async function hold(page: Page, times = 1): Promise<void> {
  await page.waitForTimeout(HOLD * times);
}

async function open(page: Page, hash: string): Promise<void> {
  await page.goto(`/${hash}`);
  await page.reload();
}

async function waitForScreen(page: Page, testId: string): Promise<void> {
  await expect(page.getByTestId(testId)).toBeVisible({ timeout: 15_000 });
}

async function login(page: Page): Promise<void> {
  const password = process.env.WEB_PASSWORD;
  expect(password, "WEB_PASSWORD が無い（tools/record-env.sh が渡す）").toBeTruthy();
  await page.getByLabel("合言葉").fill(password ?? "");
  await page.getByRole("button", { name: "ログイン" }).click();
  await waitForScreen(page, "day-view");
  await expect(page.getByTestId("coverage-error")).toHaveCount(0);
}

test("CH31 録画: 画面をまたぐ枠を携帯と PC で順に見る", async ({ page }) => {
  test.setTimeout(120_000);

  for (const [viewportName, viewport] of [["携帯", PHONE], ["PC", DESKTOP]] as const) {
    await page.setViewportSize(viewport);

    await test.step(`${viewportName} 1. ログイン画面`, async () => {
      await page.goto("/");
      await waitForScreen(page, "login");
      await page.screenshot({ fullPage: true });
      await hold(page, 2);
      await login(page);
    });

    await test.step(`${viewportName} 2. 1 日の画面`, async () => {
      await open(page, "#/day/2026-09-12");
      await waitForScreen(page, "day-view");
      const nav = page.getByRole("navigation", { name: "共通の行き先" });
      if (await nav.count() > 0) await expect(nav.locator("a, span")).toHaveText(DESTINATIONS);
      await page.screenshot({ fullPage: true });
      await hold(page, 2);
    });

    await test.step(`${viewportName} 3. 並びの「今日」で今日へ戻る`, async () => {
      const today = page.getByRole("navigation", { name: "共通の行き先" }).getByRole("link", { name: "今日" });
      if (await today.count() > 0) {
        await today.click();
        await expect(page).toHaveURL(/#\/day\/$/);
        await expect(page.getByTestId("day-view")).toBeVisible();
      }
      await hold(page);
    });

    for (const [step, hash, testId] of [
      ["4", "#/coverage", "coverage-loading"],
      ["5", "#/master", "master-view"],
      ["6", "#/master/places", "places-view"],
      ["7", "#/settings", "settings-view"],
    ] as const) {
      await test.step(`${viewportName} ${step}. ${hash}`, async () => {
        await open(page, hash);
        if (hash === "#/coverage") {
          await expect(page.getByTestId("coverage-loading")).toBeHidden({ timeout: 15_000 });
          await waitForScreen(page, "coverage-view");
        } else {
          await waitForScreen(page, testId);
        }
        if (hash === "#/master") {
          const tabs = page.getByRole("tab");
          if (await tabs.count() > 0) {
            await expect(tabs).toHaveText(["個人属性", "場所"]);
            await expect(tabs.nth(0)).toHaveAttribute("aria-selected", "true");
            await expect(tabs.nth(1)).toHaveAttribute("aria-selected", "false");
            await page.screenshot({ fullPage: true });
            await hold(page, 2);
            await tabs.nth(1).click();
            await expect(page).toHaveURL(/#\/master\/places$/);
            await expect(page.getByTestId("places-view")).toBeVisible();
          }
        }
        await page.screenshot({ fullPage: true });
        await hold(page, 2);
      });
    }

    await test.step(`${viewportName} 8. 気分を書く画面と書きかけの確かめ`, async () => {
      await open(page, "#/feel/2026-10-08");
      await waitForScreen(page, "feel-view");
      await expect(page.getByTestId("feel-view")).toHaveAttribute("data-ready", "true", {
        timeout: 15_000,
      });
      const valence = page.getByTestId("valence-1");
      if (await valence.count() === 0) {
        await page.screenshot({ fullPage: true });
        await hold(page, 2);
        return;
      }
      await waitForScreen(page, "valence-1");
      await page.screenshot({ fullPage: true });
      const back = page.getByTestId("feel-back-to-day");
      if (await back.count() === 0) {
        await hold(page, 2);
        return;
      }
      await page.getByTestId("feel-note").fill("まだ送っていない");
      await back.click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      await expect(page.getByTestId("feel-leave-stay")).toBeFocused();
      await page.getByTestId("feel-leave-stay").click();
      await expect(page).toHaveURL(/#\/feel\/2026-10-08$/);
      await expect(page.getByTestId("feel-note")).toHaveValue("まだ送っていない");
      await page.getByTestId("feel-note").fill("");
      await back.click();
      await expect(page).toHaveURL(/#\/day\/2026-10-08$/);
      await expect(page.getByTestId("day-view")).toBeVisible();
      await hold(page, 2);
    });

    if (viewportName === "携帯") {
      await page.context().clearCookies();
      await page.goto("/");
      await expect(page.getByLabel("合言葉")).toBeVisible();
    }
  }
});
