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
  "#/settings/pause",
  "#/feel",
  "#/feel/2026-13-45",
];

const nav = (page: Page) => page.getByRole("navigation", { name: "共通の行き先" });

async function open(page: Page, hash: string): Promise<void> {
  await page.goto(`/${hash}`);
  await page.reload();
  await expect(nav(page)).toBeVisible();
  // 通信は継続していて networkidle にならない。各画面が本文の高さを変える読み出しを
  // 終えてから 2 フレームを待つ。`data-ready` は気分画面だけの印なので共通条件にしない。
  if (hash.startsWith("#/day/")) await expect(page.getByTestId("day-loading")).toHaveCount(0);
  if (hash.startsWith("#/coverage")) {
    await expect(page.getByTestId("achievement-loading")).toHaveCount(0);
    await expect(page.getByTestId("coverage-loading")).toHaveCount(0);
  }
  if (hash === "#/master") await expect(page.getByTestId("master-loading")).toHaveCount(0);
  if (hash === "#/master/places") await expect(page.getByTestId("places-loading")).toHaveCount(0);
  // #/settings と #/settings/satellites は同じ設定画面。衛星の一覧は届いてから高さが変わり、
  // #/settings/satellites ではその後に節へ頭出し（scrollIntoView）するので、一覧が届いた印（data-list="ok"）まで待つ。
  if (hash.startsWith("#/settings")) {
    await expect(page.getByTestId("export-start")).toBeEnabled();
    await expect(page.getByTestId("satellites-section")).toHaveAttribute("data-list", "ok");
  }
  // 気分は #/feel（今日）・日付つき・不正な日付のどれも、読み込み中の表示が消えてから測る。
  if (hash.startsWith("#/feel")) {
    await expect(page.getByTestId("feel-loading")).toHaveCount(0);
    await expect(page.locator("[data-testid='feel-view'][data-ready='true'], [data-testid='feel-invalid']")).toHaveCount(1);
  }
  await page.evaluate(async () => {
    await new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  });
}

// Scenario: どの画面にも同じ 4 つの行き先が同じ順で並ぶ
test("ログイン済みの全画面で4つの行き先が同じ順に出る", async ({ page }) => {
  for (const hash of SCREENS) {
    await open(page, hash);
    await expect(nav(page).locator("a, span")).toHaveText(DESTINATIONS.map(([label]) => label));
    const outside = await page.locator(`a[href="#/day/"], a[href="#/coverage"], a[href="#/master"], a[href="#/settings"]`).evaluateAll((els) => els.filter((el) => el.closest("nav[aria-label='共通の行き先']") === null).length);
    expect(outside).toBe(0);
  }
});

// Scenario: PC の幅では、並びは帯の下・見出しの上の同じ位置にある
test("PCの並びは帯の下で画面ごとに同じ横位置にある", async ({ page }) => {
  // 帯が 1 つも無いと「帯の下」を比べられない。途切れの帯を必ず出す（review/code.md R36）
  await page.route("**/api/outages", (route) => route.fulfill({ json: { status: "ready", outages: [{ display_name: "歩数", last_alive_at: "2026-10-08T00:00:00Z" }] } }));
  await page.setViewportSize({ width: 1280, height: 800 });
  const lefts: number[] = [];
  for (const hash of SCREENS) {
    await open(page, hash);
    const box = await nav(page).boundingBox();
    expect(box).not.toBeNull();
    lefts.push(box?.x ?? -1);
    const bandBottoms = await page.locator("[data-testid='update-band'], [data-testid='outage-band'], [data-testid='approval-band']").evaluateAll((els) => els.map((el) => el.getBoundingClientRect().bottom));
    expect(bandBottoms.length, `${hash} に帯が無い`).toBeGreaterThan(0);
    const bandBottom = Math.max(...bandBottoms);
    const headingTop = await page.locator("main h1, main > :first-child").first().boundingBox();
    expect(box?.y ?? 0).toBeGreaterThanOrEqual(bandBottom);
    expect(box?.y ?? 0).toBeLessThan(headingTop?.y ?? Number.POSITIVE_INFINITY);
  }
  expect(Math.max(...lefts) - Math.min(...lefts)).toBe(0);
});

// Scenario: 携帯の幅では、並びは画面の下に固定され、スクロールしても動かない
test("携帯の並びは下端に固定される", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  for (const hash of SCREENS) {
    await open(page, hash);
    const before = await nav(page).boundingBox();
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    const after = await nav(page).boundingBox();
    expect(before?.x).toBe(0);
    expect(before?.width).toBe(360);
    expect(Math.abs((before?.y ?? 0) + (before?.height ?? 0) - 640)).toBeLessThanOrEqual(1);
    expect(Math.abs((after?.y ?? 0) + (after?.height ?? 0) - 640)).toBeLessThanOrEqual(1);
    const links = await nav(page).locator("a, span").evaluateAll((els) => els.map((el) => {
      const b = el.getBoundingClientRect();
      return { width: b.width, height: b.height };
    }));
    expect(links).toHaveLength(4);
    expect(links.every(({ height }) => height >= 44)).toBe(true);
    expect(Math.max(...links.map(({ width }) => width)) - Math.min(...links.map(({ width }) => width))).toBeLessThanOrEqual(1);
  }
});

// Scenario: 並びの位置は幅 768 px を境に切り替わる
test("767pxは下、768pxは上に置く", async ({ page }) => {
  for (const width of [767, 768]) {
    await page.setViewportSize({ width, height: 640 });
    await open(page, "#/coverage");
    const box = await nav(page).boundingBox();
    expect(box).not.toBeNull();
    const before = box;
    const bandBottom = Math.max(...(await page.locator("[data-testid$='-band']").evaluateAll((els) => els.map((el) => el.getBoundingClientRect().bottom))));
    const headingTop = await page.locator("main h1, main > :first-child").first().boundingBox();
    if (width === 768) {
      expect(before?.y ?? 0).toBeGreaterThanOrEqual(bandBottom);
      expect(before?.y ?? 0).toBeLessThan(headingTop?.y ?? Number.POSITIVE_INFINITY);
    }
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    const after = await nav(page).boundingBox();
    if (width === 767) {
      expect(Math.abs((before?.y ?? 0) + (before?.height ?? 0) - 640)).toBeLessThanOrEqual(1);
      expect(Math.abs((after?.y ?? 0) + (after?.height ?? 0) - 640)).toBeLessThanOrEqual(1);
    } else {
      expect(Math.abs((after?.y ?? 0) + (after?.height ?? 0) - 640)).toBeGreaterThan(1);
    }
  }
});

// Scenario: 携帯の幅で、下の並びは中身を隠さない
test("携帯では本文末尾を下の並びが隠さない", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 640 });
  for (const hash of SCREENS) {
    await open(page, hash);
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
    const ends = await page.evaluate(() => {
      const n = document.querySelector("nav[aria-label='共通の行き先']")?.getBoundingClientRect();
      const main = document.querySelector("main");
      const last = main?.lastElementChild?.getBoundingClientRect();
      return { navTop: n?.top ?? 0, lastBottom: last?.bottom ?? 0 };
    });
    expect(ends.lastBottom, hash).toBeLessThan(ends.navTop);
  }
  await open(page, "#/settings");
  await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
  const result = await page.evaluate(() => {
    const n = document.querySelector("nav[aria-label='共通の行き先']")?.getBoundingClientRect();
    const main = document.querySelector("main");
    const last = main?.lastElementChild?.getBoundingClientRect();
    return { navTop: n?.top ?? 0, lastBottom: last?.bottom ?? 0 };
  });
  expect(result.lastBottom).toBeLessThan(result.navTop);
  await expect(page.getByTestId("export-start")).toBeEnabled();
  const focusable = page.locator("main button:not([disabled]), main a[href], main input, main textarea, main select");
  const last = focusable.last();
  await nav(page).getByRole("link").first().focus();
  for (let i = 0; i < 300 && !(await last.evaluate((el) => el === document.activeElement)); i++) await page.keyboard.press("Tab");
  await expect(last).toBeFocused();
  const settingsCovered = await last.evaluate((el) => {
    const r = el.getBoundingClientRect();
    const at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return at === el || at?.closest("main button, main a[href], main input, main textarea, main select") === el;
  });
  expect(settingsCovered).toBe(true);

  await open(page, "#/feel/2026-09-12");
  await page.route("**/api/ingest", (route) => route.fulfill({ status: 503, body: "unavailable" }));
  await page.getByTestId("valence-1").click();
  await expect(page.getByTestId("feel-resend")).toBeVisible();
  await page.getByTestId("feel-note").fill("確認");
  await page.getByTestId("feel-keep-note").click();
  await expect(page.getByTestId("feel-resend")).toBeVisible();
  for (const locator of [page.getByTestId("feel-note"), page.getByTestId("feel-resend"), page.getByTestId("feel-keep-note")]) {
    await locator.focus();
    const covered = await locator.evaluate((el) => {
      const r = el.getBoundingClientRect();
      const at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      return at === el || at?.contains(el) || el.contains(at);
    });
    expect(covered).toBe(true);
  }
  await page.getByTestId("feel-back-to-day").click();
  await expect(page.getByTestId("feel-leave-dialog")).toBeVisible();
  for (const locator of [page.getByTestId("feel-leave-stay"), page.getByTestId("feel-leave-discard")]) {
    await locator.focus();
    const covered = await locator.evaluate((el) => {
      const r = el.getBoundingClientRect();
      const at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      return at === el || at?.contains(el);
    });
    expect(covered).toBe(true);
  }
});

// Scenario: Tab の順は、どの幅でも帯・並び・本文
test("並びは本文より先にTabで到達する", async ({ page }) => {
  for (const width of [360, 1280]) {
    await page.setViewportSize({ width, height: 640 });
    await open(page, "#/day/2026-09-12");
    const order: string[] = [];
    for (let i = 0; i < 80 && !order.includes("main"); i++) {
      await page.keyboard.press("Tab");
      const kind = await page.evaluate(() => {
        const el = document.activeElement;
        if (!el || el === document.body) return null;
        if (el.closest("nav[aria-label='共通の行き先']")) return "nav";
        if (el.closest("[data-testid$='-band']")) return "band";
        if (el.closest("main")) return "main";
        return null;
      });
      if (kind !== null && order.at(-1) !== kind) order.push(kind);
    }
    const band = order.indexOf("band");
    const siteNav = order.indexOf("nav");
    const main = order.indexOf("main");
    expect(siteNav).toBeGreaterThanOrEqual(0);
    if (band >= 0) expect(siteNav).toBeGreaterThan(band);
    expect(main).toBeGreaterThan(siteNav);
  }
});

// Scenario: 並びのリンクは 24 px を下回らず、横に揺れない
test("並びのリンクは24px以上で横揺れしない", async ({ page }) => {
  for (const hash of SCREENS) {
    await page.setViewportSize({ width: 360, height: 640 });
    await open(page, hash);
    for (const link of await nav(page).getByRole("link").all()) {
      const before = await link.boundingBox();
      await link.focus();
      const after = await link.boundingBox();
      expect(before?.width ?? 0).toBeGreaterThanOrEqual(24);
      expect(before?.height ?? 0).toBeGreaterThanOrEqual(24);
      expect(after).toEqual(before);
      expect(await link.evaluate((el) => getComputedStyle(el).outlineStyle)).not.toBe("none");
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), hash).toBeLessThanOrEqual(0);
  }
});

// Scenario: 並びから各画面へ移れる
test("4つの行き先から各画面へ移れる", async ({ page }) => {
  await open(page, "#/day/2026-09-12");
  for (const [label, href] of DESTINATIONS) {
    await nav(page).getByRole("link", { name: label }).click();
    await expect(page).toHaveURL(new RegExp(`${href.replace("#", "\\#")}$`));
    await expect(nav(page)).toBeVisible();
    await open(page, "#/day/2026-09-12");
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
    const navBox = await nav(page).boundingBox();
    const boxes = await nav(page).locator("a, span").evaluateAll((els) => els.map((el) => {
      const b = el.getBoundingClientRect();
      return { y: b.y, height: b.height };
    }));
    expect(navBox?.height ?? Number.POSITIVE_INFINITY).toBeLessThanOrEqual(48);
    expect(Math.max(...boxes.map(({ y }) => y)) - Math.min(...boxes.map(({ y }) => y))).toBeLessThanOrEqual(2);
  }
});
