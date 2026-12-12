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

async function routeCoverageMaterials(page: Page): Promise<void> {
  await page.route("**/api/coverage/achievement", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as Record<string, unknown>;
    body.confirmed = false;
    body.days_until_confirmed = 12;
    // 対象の日 0 のソース（tasks 6.2。review/code.md R31）
    const sources = body.sources as Record<string, unknown>[];
    if (sources.length > 0) sources[0] = { ...sources[0], denominator: 0, threshold: 0, achieved_days: 0 };
    await route.fulfill({ response, json: body });
  });
  await page.route("**/api/coverage?*", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as Record<string, unknown>[];
    if (body.length > 0) body[0] = { ...body[0], days: [] };
    // `c01-photo` を引き継いだソース（tasks 6.2。review/code.md R31）
    if (body.length > 1) body[1] = { ...body[1], named_source: "c01-photo" };
    await route.fulfill({ response, json: body });
  });
  await page.route("**/api/archives/status", async (route) => {
    const response = await route.fetch();
    const body = (await response.json()) as Record<string, unknown>;
    body.pending_shape = { archives: 1, files: 1 };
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
}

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

/** 各画面が読み出しを終えるまで待つ（読み込み中の文字を検査しない。review/code.md R31。ch31-nav.spec.ts の open() と同じ印） */
async function waitLoaded(page: Page, hash: string): Promise<void> {
  if (hash.startsWith("#/day/")) {
    await expect(page.getByTestId("day-loading")).toHaveCount(0);
    await expect(page.locator("[data-testid='day-view'], [data-testid='day-invalid']")).toHaveCount(1);
  }
  if (hash.startsWith("#/coverage")) {
    await expect(page.getByTestId("achievement-loading")).toHaveCount(0);
    await expect(page.getByTestId("coverage-loading")).toHaveCount(0);
  }
  if (hash === "#/master") await expect(page.getByTestId("master-loading")).toHaveCount(0);
  if (hash === "#/master/places") await expect(page.getByTestId("places-loading")).toHaveCount(0);
  if (hash.startsWith("#/settings")) {
    await expect(page.getByTestId("export-start")).toBeEnabled();
    await expect(page.getByTestId("satellites-section")).toHaveAttribute("data-list", "ok");
  }
  if (hash.startsWith("#/feel")) {
    await expect(page.getByTestId("feel-loading")).toHaveCount(0);
    await expect(page.locator("[data-testid='feel-view'][data-ready='true'], [data-testid='feel-invalid']")).toHaveCount(1);
  }
}

// Scenario: どの画面の見える文字にも作り手の言葉が出ない
test("全画面の見える文字を検査する", async ({ page }) => {
  await routeCoverageMaterials(page);
  const loginPage = await page.context().newPage();
  await loginPage.route("**/api/session", (route) => route.fulfill({ status: 401, body: "" }));
  await open(loginPage, "#/coverage");
  await expect(loginPage.getByTestId("login")).toBeVisible();
  await assertPlain(loginPage, "ログイン");
  await loginPage.close();
  for (const hash of SCREENS) {
    await open(page, hash);
    await waitLoaded(page, hash);
    if (hash === "#/coverage") {
      // 材料が画面に届いていることを確かめてから検査する（材料が無いまま通らないように。review/code.md R31）
      await expect(page.getByText("写真 を引き継ぎ")).toBeVisible();
      await expect(page.locator("[data-testid^='threshold-']").filter({ hasText: "—" }).first()).toBeVisible();
    }
    await assertPlain(page, hash);
  }
  await page.unrouteAll({ behavior: "ignoreErrors" });
});

// Scenario: 読み出しに失敗しても、エラーの名前は開くまで出ない
test("読み出し失敗の原因は詳しく開いたときだけ見える", async ({ page }) => {
  for (const path of ["**/api/day?*", "**/api/coverage?*", "**/api/coverage/achievement", "**/api/attributes", "**/api/places"]) {
    await page.route(path, (route) => route.fulfill({ status: 500, body: "unavailable" }));
  }
  const cases = [
    ["#/day/2026-09-12", "1 日の並びの読み出しに失敗しました。滞在や記録が無いのではありません。"],
    ["#/master", "個人属性を読み出せませんでした。個人属性は失われていません。"],
    ["#/master/places", "場所を読み出せませんでした。場所は失われていません。"],
  ] as const;
  for (const [hash, message] of cases) {
    await open(page, hash);
    await expect(page.getByRole("alert").first()).toBeVisible();
    await expect(page.getByRole("alert").first()).toContainText(message);
    await assertPlain(page, hash);
    const details = page.locator("details").first();
    await expect(details).toBeVisible();
    await expect(details).not.toHaveAttribute("open", "");
    await details.locator("summary").click();
    await expect(details).toContainText("status_500");
  }
  await open(page, "#/coverage");
  await expect(page.getByTestId("achievement-error")).toContainText("達成の読み出しに失敗しました。達成日数が 0 なのではありません。");
  await expect(page.getByTestId("coverage-error")).toContainText("稼働状況の読み出しに失敗しました。収集が止まったのではありません。");
  await assertPlain(page, "#/coverage");
  const coverageDetails = page.locator("details").first();
  await coverageDetails.locator("summary").click();
  await expect(coverageDetails).toContainText("status_500");
});

// Scenario: 操作に失敗しても、エラーの名前は開くまで出ない
test("操作失敗の原因は詳しく開いたときだけ見える", async ({ page }) => {
  await page.route("**/api/stays/purge/preview*", (route) => route.fulfill({ status: 500, body: "unavailable" }));
  await page.route("**/api/day?*", async (route) => {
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
  await page.route("**/api/coverage?*", async (route) => {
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
  const inherited = page.getByText("写真 を引き継ぎ");
  await expect(inherited).toBeVisible();
  await expect(inherited.locator("xpath=..")).not.toContainText("c01-photo");
});

// Scenario: 引き継いだ元の表示名が分からなければ「前のソース」
test("引き継ぎ元が不明なら前のソースと出る", async ({ page }) => {
  await page.route("**/api/coverage?*", async (route) => {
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
  const inherited = page.getByText(/前のソース.*を引き継ぎ/);
  await expect(inherited).toBeVisible();
  await expect(inherited.locator("xpath=..")).not.toContainText("c01-photo");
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
