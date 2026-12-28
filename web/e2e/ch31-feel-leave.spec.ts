// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

test.use({ viewport: { width: 360, height: 740 }, colorScheme: "dark" });

async function open(page: Page, hash = "#/feel/2026-10-08"): Promise<void> {
  await page.goto(`/${hash}`);
  await expect(page.getByTestId("valence-1")).toBeVisible();
}

// Scenario: 気分を書く画面から、その日の 1 日の画面へ戻れる
test("戻るリンクは対象日の一覧へ移る", async ({ page }) => {
  await open(page);
  await expect(page.getByTestId("feel-back-to-day")).toHaveText("← 10 月 8 日の一覧へ戻る");
  await page.getByRole("link", { name: "← 10 月 8 日の一覧へ戻る" }).click();
  await expect(page).toHaveURL(/#\/day\/2026-10-08$/);
  await expect(page.getByTestId("day-view")).toBeVisible();
});

// Scenario: 日付を含まないアドレスで開いたときは、今日の 1 日の画面へ戻る
test("日付なしの戻る先は暦の今日", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-10-08T03:00:00Z") });
  await open(page, "#/feel");
  await page.getByTestId("feel-back-to-day").click();
  await expect(page).toHaveURL(/#\/day\/2026-10-08$/);
});

// Scenario: 戻るリンクは 24 px を下回らず、フォーカスが見える
test("戻るリンクの対象とフォーカスは 360 と 1,280 px で保たれる", async ({ page }) => {
  for (const width of [360, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    await open(page);
    const link = page.getByTestId("feel-back-to-day");
    const box = await link.boundingBox();
    expect(box?.width).toBeGreaterThanOrEqual(24);
    expect(box?.height).toBeGreaterThanOrEqual(24);
    await link.focus();
    const widths = await page.evaluate(() => ({ inner: window.innerWidth, scroll: document.documentElement.scrollWidth }));
    expect(widths.scroll).toBeLessThanOrEqual(widths.inner);
  }
});

// Scenario: 暦に無い日付の気分の画面には戻るリンクが無い
test("暦に無い日付には戻るリンクを置かない", async ({ page }) => {
  await page.goto("/#/feel/2026-13-45");
  await expect(page.getByTestId("feel-invalid")).toBeVisible();
  await expect(page.getByTestId("feel-back-to-day")).toHaveCount(0);
});

// Scenario: 快–不快を押す前に書いたひとことがあると、移る前に確かめる
test("快–不快前のひとことは移る前に確認する", async ({ page }) => {
  await open(page);
  await page.getByTestId("feel-note").fill("まだ送っていない");
  await page.getByTestId("feel-back-to-day").click();
  await expect(page.getByTestId("feel-leave-dialog")).toBeVisible();
});

// Scenario: 「このまま残る」と Escape では移らず、何も消えない
test("残ると Escape は画面に留まり、入力を保つ", async ({ page }) => {
  const day = new Date(Date.UTC(2100, 0, 1) + Math.floor(Math.random() * 3000) * 86_400_000).toISOString().slice(0, 10);
  await open(page, `#/feel/${day}`);
  await page.getByTestId("feel-note").fill("残す");
  await page.getByTestId("feel-back-to-day").click();
  await page.keyboard.press("Escape");
  await expect(page).toHaveURL(new RegExp(`#\\/feel/${day}$`));
  await expect(page.getByTestId("feel-note")).toHaveValue("残す");
  await page.getByTestId("feel-note").fill("残す2");
  await page.getByTestId("feel-back-to-day").click();
  await expect(page.getByTestId("feel-leave-stay")).toBeVisible();
  await expect(page.getByTestId("feel-leave-stay")).toHaveText("このまま残る");
  await page.getByTestId("feel-leave-stay").click();
  await expect(page).toHaveURL(new RegExp(`#\\/feel/${day}$`));
});

// Scenario: 「捨てて移る」を選ぶと移る
test("捨てて移ると一覧へ移る", async ({ page }) => {
  const day = new Date(Date.UTC(2100, 0, 1) + Math.floor(Math.random() * 3000) * 86_400_000).toISOString().slice(0, 10);
  await open(page, `#/feel/${day}`);
  await page.getByTestId("feel-note").fill("捨てる");
  await page.getByTestId("feel-back-to-day").click();
  await expect(page.getByTestId("feel-leave-discard")).toHaveText("捨てて移る");
  await page.getByTestId("feel-leave-discard").click();
  await expect(page).toHaveURL(new RegExp(`#\\/day/${day}$`));
});

// Scenario: 上限を超えたひとことがあると、移る前に確かめる
test("上限超過のひとことも移る前に確認する", async ({ page }) => {
  await open(page);
  await page.getByTestId("feel-note").fill("あ".repeat(2001));
  await page.getByTestId("feel-back-to-day").click();
  await expect(page.getByTestId("feel-leave-dialog")).toBeVisible();
});

// Scenario: 送り直しを待つ記録があると、移る前に確かめる
test("送り直しを待つ記録も移る前に確認する", async ({ page }) => {
  await page.route("**/api/ingest", (route) => route.abort("failed"));
  const leaveActions = [
    () => page.getByTestId("feel-prev").click(),
    () => page.getByTestId("feel-next").click(),
    () => page.getByTestId("cal-2026-10-07").click(),
    () => page.getByRole("button", { name: "ログアウト" }).click(),
  ];
  for (const leave of leaveActions) {
    await open(page);
    await page.getByTestId("valence-1").click();
    await expect(page.getByTestId("feel-resend")).toBeVisible();
    await leave();
    await expect(page.getByTestId("feel-leave-dialog")).toBeVisible();
    await expect(page.getByTestId("feel-leave-dialog")).toContainText("送り直しを待つ記録");
    await page.getByTestId("feel-leave-stay").click();
  }
});

// Scenario: 送っていない入力があると、タブを閉じる前にブラウザが確かめる
test("送っていない入力では beforeunload の確かめを登録する", async ({ page }) => {
  await open(page);
  await page.getByTestId("feel-note").fill("閉じない");
  const prevented = await page.evaluate(() => {
    const event = new Event("beforeunload", { cancelable: true }) as BeforeUnloadEvent;
    window.dispatchEvent(event);
    return event.defaultPrevented;
  });
  expect(prevented).toBe(true);
  await page.getByTestId("feel-note").fill("");
  const cleanPrevented = await page.evaluate(() => {
    const event = new Event("beforeunload", { cancelable: true }) as BeforeUnloadEvent;
    window.dispatchEvent(event);
    return event.defaultPrevented;
  });
  expect(cleanPrevented).toBe(false);
});

// Scenario: 送っている途中の記録が届けば、確かめを閉じて移る
test("送信中の記録が届くと確認を閉じて移る", async ({ page }) => {
  const day = new Date(Date.UTC(2100, 0, 1) + Math.floor(Math.random() * 3000) * 86_400_000).toISOString().slice(0, 10);
  let release!: () => void;
  await page.route("**/api/ingest", (route) => new Promise<void>((resolve) => { release = () => { void route.continue().then(resolve); }; }));
  await open(page, `#/feel/${day}`);
  await page.getByTestId("valence-1").click();
  await page.getByTestId("feel-back-to-day").click();
  await expect(page.getByTestId("feel-leave-dialog")).toBeVisible();
  release();
  await expect(page.getByTestId("feel-leave-dialog")).toHaveCount(0);
  await expect(page).toHaveURL(new RegExp(`#/day/${day}$`));
});

test("ひとことの送信中も並びから自動で移る", async ({ page }) => {
  const day = new Date(Date.UTC(2100, 0, 1) + Math.floor(Math.random() * 3000) * 86_400_000).toISOString().slice(0, 10);
  await open(page, `#/feel/${day}`);
  await page.getByTestId("valence-1").click();
  await expect(page.getByTestId("feel-notice")).toContainText("保存");
  let release!: () => void;
  await page.route("**/api/ingest", (route) => new Promise<void>((resolve) => { release = () => { void route.continue().then(resolve); }; }));
  await page.getByTestId("feel-note").fill("送信中のひとこと");
  await page.getByRole("link", { name: "マスタ管理" }).click();
  await expect(page.getByTestId("feel-leave-dialog")).toContainText("ひとこと");
  await expect(page.getByTestId("feel-leave-dialog")).not.toContainText("快–不快と元気さの値");
  release();
  await expect(page.getByTestId("feel-leave-dialog")).toHaveCount(0);
  await expect(page).toHaveURL(/#\/master$/);
});

test("途切れの帯から離れるときも確認する", async ({ page }) => {
  await page.route("**/api/outages", (route) => route.fulfill({ json: { status: "ready", outages: [{ display_name: "歩数", last_alive_at: "2026-10-08T00:00:00Z" }] } }));
  await open(page);
  await page.getByTestId("feel-note").fill("残す");
  await page.getByRole("link", { name: "稼働状況を見る" }).click();
  await expect(page.getByTestId("feel-leave-dialog")).toBeVisible();
});

test("値の送信中にひとことも送ると、確認に両方を出す", async ({ page }) => {
  const day = new Date(Date.UTC(2100, 0, 1) + Math.floor(Math.random() * 3000) * 86_400_000).toISOString().slice(0, 10);
  let release!: () => void;
  await page.route("**/api/ingest", (route) => new Promise<void>((resolve) => { release = () => { void route.continue().then(resolve); }; }));
  await open(page, `#/feel/${day}`);
  await page.getByTestId("valence-1").click();
  await expect(page.getByTestId("valence-1")).toHaveAttribute("aria-pressed", "true");
  await page.getByTestId("feel-note").fill("値も送信中");
  await page.getByTestId("feel-note").blur();
  await page.getByRole("link", { name: "マスタ管理" }).click();
  await expect(page.getByTestId("feel-leave-dialog")).toContainText("ひとこと、快–不快と元気さの値");
  release();
});

test("上限超過で保留した値をひとことと送る間は確認に両方を出す", async ({ page }) => {
  let release!: () => void;
  await page.route("**/api/ingest", (route) => new Promise<void>((resolve) => { release = () => { void route.continue().then(resolve); }; }));
  await open(page, `#/feel/${new Date(Date.UTC(2100, 0, 1) + Math.floor(Math.random() * 3000) * 86_400_000).toISOString().slice(0, 10)}`);
  await page.getByTestId("feel-note").fill("あ".repeat(2001));
  await page.getByTestId("valence-1").click();
  await page.getByTestId("feel-note").fill("値も送る");
  await page.getByTestId("feel-note").blur();
  await page.getByRole("link", { name: "マスタ管理" }).click();
  await expect(page.getByTestId("feel-leave-dialog")).toContainText("ひとこと、快–不快と元気さの値");
  release();
});

test("上限超過で値を保留したまま離れると、確認に値も出す", async ({ page }) => {
  // review/code.md R34: 保留した値はまだ送っていない。ひとことだけを並べると、値が黙って消える
  await open(page, `#/feel/${new Date(Date.UTC(2100, 0, 1) + Math.floor(Math.random() * 3000) * 86_400_000).toISOString().slice(0, 10)}`);
  await page.getByTestId("feel-note").fill("あ".repeat(2001));
  await page.getByTestId("valence-1").click();
  await expect(page.getByTestId("feel-notice-bad")).toBeVisible();
  await page.getByRole("link", { name: "マスタ管理" }).click();
  await expect(page.getByTestId("feel-leave-dialog")).toContainText("ひとこと、快–不快と元気さの値");
});

test("保存済みのひとことを直して元に戻したら、確かめずに移る", async ({ page }) => {
  // review/code.md R33: 比べる相手は開いたときに出したひとこと。戻した欄は送らないので、送っていない入力ではない
  const day = new Date(Date.UTC(2100, 0, 1) + Math.floor(Math.random() * 3000) * 86_400_000).toISOString().slice(0, 10);
  await open(page, `#/feel/${day}`);
  const valueSent = page.waitForResponse((res) => res.url().endsWith("/api/ingest"));
  await page.getByTestId("valence-1").click();
  expect((await valueSent).ok()).toBe(true);
  await page.getByTestId("feel-note").fill("保存済み");
  const noteSent = page.waitForResponse((res) => res.url().endsWith("/api/ingest"));
  await page.getByTestId("feel-note").blur();
  expect((await noteSent).ok()).toBe(true);
  await page.reload();
  await expect(page.getByTestId("feel-note")).toHaveValue("保存済み");
  await page.getByTestId("feel-note").fill("一度変えた");
  await page.getByTestId("feel-note").fill("保存済み");
  const prevented = await page.evaluate(() => {
    const event = new Event("beforeunload", { cancelable: true }) as BeforeUnloadEvent;
    window.dispatchEvent(event);
    return event.defaultPrevented;
  });
  expect(prevented).toBe(false);
  await page.getByRole("link", { name: "マスタ管理" }).click();
  await expect(page).toHaveURL(/#\/master$/);
  await expect(page.getByTestId("feel-leave-dialog")).toHaveCount(0);
});

// Scenario: 送っていない入力が無ければ、すぐ移る
test("入力が無ければすぐ一覧へ移る", async ({ page }) => {
  await open(page);
  await page.getByTestId("feel-back-to-day").click();
  await expect(page).toHaveURL(/#\/day\/2026-10-08$/);
});

// Scenario: 確かめの操作の大きさとフォーカス
test("確認の操作は捨てる 44 px・残る 24 px 以上で残るへフォーカスする", async ({ page }) => {
  for (const width of [360, 1280]) {
    await page.setViewportSize({ width, height: width === 360 ? 740 : 800 });
    await open(page, "#/feel/2300-01-31");
    await page.getByTestId("feel-note").fill("確認");
    await page.getByTestId("feel-back-to-day").click();
    await expect(page.locator("#feel-leave-title")).toBeVisible();
    const discard = await page.getByTestId("feel-leave-discard").boundingBox();
    const stay = await page.getByTestId("feel-leave-stay").boundingBox();
    expect(discard?.width).toBeGreaterThanOrEqual(44);
    expect(discard?.height).toBeGreaterThanOrEqual(44);
    expect(stay?.width).toBeGreaterThanOrEqual(24);
    expect(stay?.height).toBeGreaterThanOrEqual(24);
    await expect(page.getByTestId("feel-leave-stay")).toBeFocused();
    expect(await page.evaluate(() => document.activeElement?.getAttribute("data-testid"))).toBe("feel-leave-stay");
    await page.getByTestId("feel-leave-stay").click();
  }
});

test("確認の外へフォーカスが移っても Tab は確認に戻す", async ({ page }) => {
  await open(page, "#/feel/2300-01-31");
  await page.getByTestId("feel-note").fill("確認");
  await page.getByTestId("feel-back-to-day").click();
  await page.getByRole("navigation", { name: "共通の行き先" }).getByRole("link").first().focus();
  await page.keyboard.press("Tab");
  await expect(page.getByTestId("feel-leave-stay")).toBeFocused();
});
