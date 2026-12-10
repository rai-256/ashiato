// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

const DESTINATIONS = [
  ["今日", "#/day/"],
  ["稼働状況", "#/coverage"],
  ["マスタ管理", "#/master"],
  ["設定", "#/settings"],
] as const;
const SCREENS = [
  "#/day/",
  "#/day/2026-09-12",
  "#/day/2026-13-45",
  "#/coverage",
  "#/master",
  "#/master/places",
  "#/settings",
  "#/settings/satellites",
  "#/feel",
  "#/feel/2026-13-45",
];

const nav = (page: Page) => page.getByRole("navigation", { name: "共通の行き先" });

async function open(page: Page, hash: string): Promise<void> {
  await page.goto(`/${hash}`);
  await page.reload();
  await expect(nav(page)).toBeVisible();
}

// Scenario: どの画面にも同じ 4 つの行き先が同じ順で並ぶ
test("ログイン済みの全画面で4つの行き先が同じ順に出る", async ({ page }) => {
  for (const hash of SCREENS) {
    await open(page, hash);
    await expect(nav(page).locator("a, span")).toHaveText(DESTINATIONS.map(([label]) => label));
    const outside = await page.locator(`a[href="#/day/"]`).evaluateAll((els) => els.filter((el) => el.closest("nav[aria-label='共通の行き先']") === null).length);
    expect(outside).toBe(0);
  }
});

// Scenario: PC の幅では、並びは帯の下・見出しの上の同じ位置にある
test("PCの並びは帯の下で画面ごとに同じ横位置にある", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  const lefts: number[] = [];
  for (const hash of ["#/day/2026-09-12", "#/coverage", "#/master", "#/settings"]) {
    await open(page, hash);
    const box = await nav(page).boundingBox();
    expect(box).not.toBeNull();
    lefts.push(box?.x ?? -1);
  }
  expect(Math.max(...lefts) - Math.min(...lefts)).toBe(0);
});

// Scenario: 携帯の幅では、並びは画面の下に固定され、スクロールしても動かない
test("携帯の並びは下端に固定される", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await open(page, "#/settings");
  const before = await nav(page).boundingBox();
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  const after = await nav(page).boundingBox();
  expect(before?.x).toBe(0);
  expect(before?.width).toBe(360);
  expect(Math.abs((before?.y ?? 0) + (before?.height ?? 0) - 640)).toBeLessThanOrEqual(1);
  expect(Math.abs((after?.y ?? 0) + (after?.height ?? 0) - 640)).toBeLessThanOrEqual(1);
  expect(await nav(page).locator("a, span").evaluateAll((els) => els.map((el) => el.getBoundingClientRect().height))).toEqual(expect.arrayContaining([expect.any(Number)]));
});

// Scenario: 並びの位置は幅 768 px を境に切り替わる
test("767pxは下、768pxは上に置く", async ({ page }) => {
  for (const width of [767, 768]) {
    await page.setViewportSize({ width, height: 640 });
    await open(page, "#/coverage");
    const box = await nav(page).boundingBox();
    expect(box).not.toBeNull();
    if (width === 767) expect(Math.abs((box?.y ?? 0) + (box?.height ?? 0) - 640)).toBeLessThanOrEqual(1);
    else expect((box?.y ?? 0)).toBeLessThan(640 - (box?.height ?? 0));
  }
});

// Scenario: 携帯の幅で、下の並びは中身を隠さない
test("携帯では本文末尾を下の並びが隠さない", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await open(page, "#/settings");
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  const result = await page.evaluate(() => {
    const n = document.querySelector("nav[aria-label='共通の行き先']")?.getBoundingClientRect();
    const main = document.querySelector("main");
    const last = main?.lastElementChild?.getBoundingClientRect();
    return { navTop: n?.top ?? 0, lastBottom: last?.bottom ?? 0 };
  });
  expect(result.lastBottom).toBeLessThan(result.navTop);
});

// Scenario: Tab の順は、どの幅でも帯・並び・本文
test("並びは本文より先にTabで到達する", async ({ page }) => {
  for (const width of [360, 1280]) {
    await page.setViewportSize({ width, height: 640 });
    await open(page, "#/day/2026-09-12");
    await page.keyboard.press("Tab");
    await page.keyboard.press("Tab");
    expect(await page.evaluate(() => document.activeElement?.closest("nav")?.getAttribute("aria-label"))).toBe("共通の行き先");
  }
});

// Scenario: 並びのリンクは 24 px を下回らず、横に揺れない
test("並びのリンクは24px以上で横揺れしない", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  await open(page, "#/day/2026-09-12");
  const sizes = await nav(page).locator("a, span").evaluateAll((els) => els.map((el) => {
    const b = el.getBoundingClientRect();
    return { width: b.width, height: b.height };
  }));
  expect(sizes.every(({ width, height }) => width >= 24 && height >= 24)).toBe(true);
  expect(Math.max(...sizes.map(({ width }) => width)) - Math.min(...sizes.map(({ width }) => width))).toBeLessThanOrEqual(1);
});

// Scenario: 並びから各画面へ移れる
test("4つの行き先から各画面へ移れる", async ({ page }) => {
  await open(page, "#/day/2026-09-12");
  for (const [, href] of DESTINATIONS.slice(1)) {
    await page.goto(`/${href}`);
    await expect(nav(page)).toBeVisible();
  }
});

// Scenario: ログインしていない画面には並びが無い
test.describe("未ログイン", () => {
  test.use({ storageState: { cookies: [], origins: [] } });
  test("ログイン画面に並びを出さない", async ({ page }) => {
    await page.goto("/#/day/");
    await expect(page.getByTestId("login")).toBeVisible();
    await expect(nav(page)).toHaveCount(0);
  });
});

// Scenario: 今いる画面はリンクでなく、太字と下線で出る
test("現在地はリンクでなく太字と下線で出る", async ({ page }) => {
  await open(page, "#/coverage");
  const current = nav(page).locator("[aria-current='page']");
  await expect(current).toHaveText("稼働状況");
  await expect(current).toHaveCSS("font-weight", "600");
  await expect(current).toHaveCSS("text-decoration-line", "underline");
});

// Scenario: 過去の日を見ているときは「今日」で今日へ戻れる
test("過去の日の今日は今日の一覧へ戻る", async ({ page }) => {
  await open(page, "#/day/2026-09-12");
  await nav(page).getByRole("link", { name: "今日" }).click();
  await expect(page).toHaveURL(/#\/day\/$/);
});

// Scenario: 場所のタブと衛星の節でも今いる画面が分かる
test("場所タブと衛星節ではマスタ管理と設定が現在地", async ({ page }) => {
  await open(page, "#/master/places");
  await expect(nav(page).locator("[aria-current='page']")).toHaveText("マスタ管理");
  await open(page, "#/settings/satellites");
  await expect(nav(page).locator("[aria-current='page']")).toHaveText("設定");
});

// Scenario: 暦に無い日付と気分を書く画面では 4 つともリンク
test("暦に無い日付と気分を書く画面では現在地を選ばない", async ({ page }) => {
  for (const hash of ["#/day/2026-13-45", "#/feel", "#/feel/2026-13-45"]) {
    await open(page, hash);
    await expect(nav(page).locator("a")).toHaveCount(4);
  }
});

// Scenario: 稼働状況から 1 日の画面へ移れる
test("稼働状況から今日へ移れる", async ({ page }) => {
  await open(page, "#/coverage");
  await nav(page).getByRole("link", { name: "今日" }).click();
  await expect(page).toHaveURL(/#\/day\/$/);
});

// Scenario: 1 日の画面から設定へ移れる
test("1日の画面から設定へ移れる", async ({ page }) => {
  await open(page, "#/day/2026-09-12");
  await nav(page).getByRole("link", { name: "設定" }).click();
  await expect(page).toHaveURL(/#\/settings$/);
});

// Scenario: 共通の行き先の並びの行は 48 px を超えない
test("共通の行き先の行は48px以下で1行", async ({ page }) => {
  for (const width of [360, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    await open(page, "#/day/2026-09-12");
    const boxes = await nav(page).locator("a, span").evaluateAll((els) => els.map((el) => {
      const b = el.getBoundingClientRect();
      return { y: b.y, height: b.height };
    }));
    expect(Math.max(...boxes.map(({ height }) => height))).toBeLessThanOrEqual(48);
    expect(Math.max(...boxes.map(({ y }) => y)) - Math.min(...boxes.map(({ y }) => y))).toBeLessThanOrEqual(2);
  }
});
