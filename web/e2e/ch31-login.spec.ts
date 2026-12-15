// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Locator } from "@playwright/test";

declare const process: { env: Record<string, string | undefined> };

test.use({ storageState: { cookies: [], origins: [] } });

async function computedStyle(locator: Locator): Promise<{ backgroundColor: string; borderRadius: string }> {
  return locator.evaluate((element) => {
    const style = getComputedStyle(element);
    return { backgroundColor: style.backgroundColor, borderRadius: style.borderRadius };
  });
}

test("ログイン画面は携帯の幅でも PC の幅でも中央にある", async ({ page }) => {
  // Scenario: ログイン画面は携帯の幅でも PC の幅でも中央にある
  for (const viewport of [{ width: 360, height: 640 }, { width: 1280, height: 800 }]) {
    await page.setViewportSize(viewport);
    await page.goto("/");
    await expect(page.getByTestId("login")).toBeVisible();

    const frame = page.getByTestId("login").locator("form");
    const box = await frame.boundingBox();
    expect(box).not.toBeNull();
    expect(Math.abs((box?.x ?? 0) + (box?.width ?? 0) / 2 - viewport.width / 2)).toBeLessThanOrEqual(2);
    expect(Math.abs((box?.y ?? 0) + (box?.height ?? 0) / 2 - viewport.height / 2)).toBeLessThanOrEqual(2);
    expect(box?.width ?? Infinity).toBeLessThanOrEqual(360);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(viewport.width);
  }
});

test("ログイン画面に見出しがあり、入力欄とボタンは 44 px を下回らない", async ({ page }) => {
  // Scenario: ログイン画面に見出しがあり、入力欄とボタンは 44 px を下回らない
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1, name: "あしあと。" })).toBeVisible();

  const loginInput = page.getByLabel("合言葉");
  const loginButton = page.getByRole("button", { name: "ログイン" });
  expect(await loginInput.evaluate((element) => element.getBoundingClientRect().height)).toBeGreaterThanOrEqual(44);
  expect(await loginButton.evaluate((element) => element.getBoundingClientRect().height)).toBeGreaterThanOrEqual(44);
  const loginInputStyle = await computedStyle(loginInput);
  const loginButtonStyle = await computedStyle(loginButton);

  await loginInput.fill(process.env.WEB_PASSWORD ?? "");
  await loginButton.click();
  await page.goto("/#/settings");
  const settings = page.getByTestId("web-password-change-section");
  await expect(settings).toBeVisible();
  const settingsInput = settings.locator("input").first();
  const settingsButton = settings.getByRole("button", { name: "変える" });
  expect(await computedStyle(settingsInput)).toEqual(loginInputStyle);
  expect(await computedStyle(settingsButton)).toEqual(loginButtonStyle);
});
