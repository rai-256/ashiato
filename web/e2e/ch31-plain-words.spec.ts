import { expect, test, type Page } from "@playwright/test";

const FORBIDDEN = [
  /tools\//,
  /\b[\w-]+\.sh\b/,
  /\bc\d{2}-[a-z]/,
  /\b[a-z][a-z0-9]*(_[a-z0-9]+)+\b/,
  /(?<![\d.])\d+\.\d{2}(?![\d.])/,
  /分母/,
  /登録簿/,
];

const SCREENS = [
  "#/day/2026-09-12",
  "#/day/2026-13-45",
  "#/coverage",
  "#/master",
  "#/master/places",
  "#/settings",
  "#/feel/2026-09-12",
];

async function visibleWords(page: Page): Promise<string> {
  return page.evaluate(() => {
    const clone = document.body.cloneNode(true) as HTMLElement;
    for (const selector of ["[data-testid='satellites-section']", "[data-user-content]"]) {
      clone.querySelectorAll(selector).forEach((element) => element.remove());
    }
    clone.querySelectorAll("details:not([open])").forEach((element) => element.remove());
    return clone.innerText;
  });
}

async function assertPlain(page: Page, label: string): Promise<void> {
  const text = await visibleWords(page);
  for (const pattern of FORBIDDEN) {
    expect(text, `${label} に ${pattern} が見つかりました: ${text}`).not.toMatch(pattern);
  }
}

async function open(page: Page, hash: string): Promise<void> {
  await page.setViewportSize({ width: 360, height: 640 });
  await page.goto(`/${hash}`);
  await expect(page.locator("main").first()).toBeVisible();
}

// Scenario: どの画面の見える文字にも作り手の言葉が出ない
test("全画面の見える文字を検査する", async ({ page }) => {
  for (const hash of SCREENS) {
    await open(page, hash);
    await assertPlain(page, hash);
  }
});

// Scenario: 読み出しに失敗しても、エラーの名前は開くまで出ない
test("読み出し失敗の原因は詳しく開いたときだけ見える", async ({ page }) => {
  for (const path of ["**/api/day*", "**/api/coverage*", "**/api/attributes", "**/api/places"]) {
    await page.route(path, (route) => route.fulfill({ status: 500, body: "unavailable" }));
  }
  for (const hash of ["#/day/2026-09-12", "#/coverage", "#/master", "#/master/places"]) {
    await open(page, hash);
    await expect(page.getByRole("alert").first()).toBeVisible();
    await assertPlain(page, hash);
    const details = page.locator("details").first();
    await expect(details).toBeVisible();
    await expect(details).not.toHaveAttribute("open", "");
    await details.locator("summary").click();
    await expect(details).toContainText("status_500");
  }
});

// Scenario: 操作に失敗しても、エラーの名前は開くまで出ない
test("操作失敗の原因は詳しく開いたときだけ見える", async ({ page }) => {
  await page.route("**/api/stays/purge/preview*", (route) => route.fulfill({ status: 500, body: "unavailable" }));
  await page.route("**/api/day*", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as { entries: Record<string, unknown>[]; [key: string]: unknown };
    const first = body.entries[0];
    body.entries = [{ kind: "erased", start: first?.start ?? "2026-09-07T01:00:00Z", end: first?.end ?? "2026-09-07T02:00:00Z", stay_ids: ["e2e-purge"] }];
    await route.fulfill({ response, json: body });
  });
  await open(page, "#/day/2026-09-07");
  const purge = page.getByTestId("row-erased").getByRole("button", { name: "本文ごと消す" }).first();
  await expect(purge).toBeVisible();
  await purge.click();
  const alert = page.getByTestId("purge-failed");
  await expect(alert).toBeVisible();
  await expect.poll(() => visibleWords(page)).not.toContain("status_500");
  await alert.locator("summary").click();
  await expect(alert).toContainText("status_500");
});

// Scenario: 引き継いだソースは表示名で出る
test("引き継ぎの添え書きは表示名で出る", async ({ page }) => {
  await page.route("**/api/coverage*", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as Record<string, unknown>[];
    if (body.length > 0) body[0] = { ...body[0], named_source: "c01-photo" };
    await route.fulfill({ response, json: body });
  });
  await page.route("**/api/sources", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as { sources: Record<string, unknown>[] };
    const sources = body.sources.some((source) => source.logical_source === "c01-photo")
      ? body.sources.map((source) => source.logical_source === "c01-photo" ? { ...source, display_name: "写真" } : source)
      : [...body.sources, { logical_source: "c01-photo", display_name: "写真", retired_on: null }];
    await route.fulfill({ response, json: { ...body, sources } });
  });
  await open(page, "#/coverage");
  await expect(page.getByText("写真 を引き継ぎ")).toBeVisible();
});

// Scenario: 引き継いだ元の表示名が分からなければ「前のソース」
test("引き継ぎ元が不明なら前のソースと出る", async ({ page }) => {
  await page.route("**/api/coverage*", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as Record<string, unknown>[];
    if (body.length > 0) body[0] = { ...body[0], named_source: "c01-photo" };
    await route.fulfill({ response, json: body });
  });
  await page.route("**/api/coverage*", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as Record<string, unknown>[];
    if (body.length > 0) body[0] = { ...body[0], named_source: "c01-photo" };
    await route.fulfill({ response, json: body });
  });
  await page.route("**/api/sources", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as { sources: { logical_source: string }[] };
    await route.fulfill({ response, json: { ...body, sources: body.sources.filter((source) => source.logical_source !== "c01-photo") } });
  });
  await open(page, "#/coverage");
  await expect(page.getByText(/前のソース.*を引き継ぎ/)).toBeVisible();
});

// 検査そのものが禁止語を検出することを確認する。
test("禁止語を差し込んだ頁は検査に落ちる", async ({ page }) => {
  await open(page, "#/day/2026-09-12");
  await page.evaluate(() => {
    const element = document.createElement("p");
    element.textContent = "status_500 tools/x.sh c01-photo 90.25 分母";
    document.body.append(element);
  });
  await expect(assertPlain(page, "差し込み")).rejects.toThrow(/見つかりました/);
});
