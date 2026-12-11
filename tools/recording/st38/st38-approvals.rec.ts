// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, request as pwRequest, test, type Locator, type Page } from "@playwright/test";

/**
 * 録画用に独立して置く ST38 の画面（衛星の承認の欄・承認待ちの帯・小節の畳み）。既存 e2e の相対 import は録画の写し先では使えない。
 * アサーションは web/e2e/st38-approvals.spec.ts の同名の Scenario の写し。衛星は本物の API で登録し、宣言はその衛星の資格情報で
 * 本物の口（`PUT /api/satellite/v1/declaration`）へ送る（応答の差し替えは使わない）。
 * 未分類の製品の選び直しは DB に未分類の論理ソースを直に置く必要があり、録画の環境（Windows 側の Playwright）から DB へ届かないので撮らない。
 * パスワードを変えた後の資格情報の一覧は、録画のサーバ（.env の開発の形）では合言葉を変えられないので撮らない（ST59 と同じ事情）。
 */
declare const process: { env: Record<string, string | undefined> };

const HOLD = Number(process.env.REC_HOLD_MS ?? 1200);
const TRIP = "dev.example.trip";
const BOOKLOG = "dev.example.booklog";
const KAKEIBO = "dev.example.kakeibo";
const REVOKE_NOTE = "承認を取り消しても、それまでに衛星が持ち出した写しは戻らない";
const WRONG = "wrong-password-for-recording";

type Sat = { id: string; identifier: string; builtin: boolean; removed_at: string | null };

function password(): string {
  const value = process.env.WEB_PASSWORD;
  if (!value) throw new Error("WEB_PASSWORD が無い");
  return value;
}

/** ログインの印つきの本物のブラウザの fetch で呼ぶ（web/e2e/st38-approvals.spec.ts と同じ）。 */
async function must(page: Page, method: "GET" | "POST" | "DELETE", path: string, body?: unknown): Promise<unknown> {
  const res = await page.evaluate(
    async ({ method, path, body }) => {
      const r = await fetch(path, {
        method,
        headers: body === undefined ? {} : { "content-type": "application/json" },
        body: body === undefined ? undefined : JSON.stringify(body),
      });
      return { ok: r.ok, status: r.status, json: (await r.json().catch(() => null)) as unknown };
    },
    { method, path, body },
  );
  expect(res.ok, `${method} ${path} は ${res.status}`).toBe(true);
  return res.json;
}

const card = (page: Page, identifier: string): Locator => page.locator(`[data-testid=satellite][data-identifier="${identifier}"]`);
const sw = (scope: Locator, name: string): Locator => scope.getByRole("switch", { name });
const heading = (page: Page, identifier: string): Locator => card(page, identifier).getByTestId("satellite-heading");

test("ST38 録画: 衛星の承認の欄・承認待ちの帯・小節の畳み", async ({ page, baseURL }) => {
  test.setTimeout(240_000); // 見せるための停止と slowMo で既定の 30 秒を超える
  await test.step("0. 衛星 3 つ（旅行メモ・読書ログ・家計簿）を登録し、旅行メモが位置・滞在・場所を読む・場所を書くと宣言する", async () => {
    await page.goto("/#/coverage");
    const listed = (await must(page, "GET", "/api/satellites")) as { satellites: Sat[] };
    for (const s of listed.satellites.filter((x) => x.removed_at === null && !x.builtin)) await must(page, "DELETE", `/api/satellites/${s.id}`);
    const register = async (name: string, identifier: string): Promise<Sat> =>
      (await must(page, "POST", "/api/satellites", { name, identifier })) as Sat;
    const trip = await register("旅行メモ", TRIP);
    const book = await register("読書ログ", BOOKLOG);
    await register("家計簿", KAKEIBO);
    await must(page, "POST", `/api/satellites/${book.id}/credentials`, { label: "携帯", password: password() });
    const { value } = (await must(page, "POST", `/api/satellites/${trip.id}/credentials`, { label: "携帯", password: password() })) as { value: string };
    const anon = await pwRequest.newContext({ baseURL });
    const res = await anon.put("/api/satellite/v1/declaration", {
      headers: { authorization: `Bearer ${value}` },
      data: { read: ["location", "stay", "place"], write: [{ kind: "place", origin: "authored" }] },
    });
    expect(res.status(), "宣言").toBe(200);
    await anon.dispose();
  });

  await test.step("1. 日の画面に「衛星の承認待ち 4」の帯が出て、押すと設定の「衛星と資格情報」の節へ移る", async () => {
    await page.goto("/#/day/");
    await page.reload();
    const band = page.getByTestId("approval-band");
    await expect(band).toHaveText("衛星の承認待ち 4");
    await page.waitForTimeout(HOLD);
    await band.getByRole("link").click();
    await expect(page.getByTestId("satellites-section")).toBeInViewport();
    await expect(page.getByRole("heading", { level: 2, name: "衛星と資格情報" })).toBeVisible();
    await expect(page.getByTestId("satellites-lead")).toContainText("承認した種類の記録を読めます。読ませた記録は取り戻せません。記録を書くことは、まだできません。");
    await page.waitForTimeout(HOLD);
  });

  await test.step("2. 旅行メモの欄: 承認待ちが頭に並び、場所は読む・書くの 2 つの切り替え、取り消しても写しは戻らない旨が見える", async () => {
    const trip = card(page, TRIP);
    await trip.scrollIntoViewIfNeeded();
    await expect(trip.getByTestId("approvals-pending")).toHaveText("承認待ち 4");
    await expect(trip.locator('[data-kind="place"]').getByRole("switch")).toHaveCount(2);
    await expect(trip.getByTestId("approvals-revoke-note")).toHaveText(REVOKE_NOTE);
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("3. 位置の読むを押すと確認が開き、違うパスワードでは「合言葉が違います」で承認していないまま", async () => {
    const trip = card(page, TRIP);
    await sw(trip, "位置 読む").click();
    const confirm = trip.getByTestId("approval-confirm");
    await expect(confirm).toBeVisible();
    await expect(confirm).toContainText(REVOKE_NOTE);
    await confirm.getByLabel("パスワード").fill(WRONG);
    await confirm.getByRole("button", { name: "承認" }).click();
    await expect(confirm.getByTestId("approval-reason")).toHaveText("合言葉が違います");
    await expect(sw(trip, "位置 読む")).toHaveAttribute("aria-checked", "false");
    expect(page.url()).toContain("#/settings");
    await page.waitForTimeout(HOLD);
  });

  await test.step("4. 正しいパスワードで承認すると確認が閉じ、承認済みになり、承認待ちと帯が 1 減る", async () => {
    const trip = card(page, TRIP);
    const confirm = trip.getByTestId("approval-confirm");
    await confirm.getByLabel("パスワード").fill(password());
    await confirm.getByRole("button", { name: "承認" }).click();
    await expect(confirm).toHaveCount(0);
    await expect(sw(trip, "位置 読む")).toHaveAttribute("aria-checked", "true");
    await expect(trip.getByTestId("approvals-pending")).toHaveText("承認待ち 3");
    await expect(page.getByTestId("approval-band")).toHaveText("衛星の承認待ち 3");
    await page.waitForTimeout(HOLD);
  });

  await test.step("5. 滞在を見送ると承認待ちから外れ、承認していないまま頭の並びの外へ移る", async () => {
    const trip = card(page, TRIP);
    await trip.locator('[data-kind="stay"]').getByRole("button", { name: "見送る" }).click();
    await expect(trip.getByTestId("approvals-pending")).toHaveText("承認待ち 2");
    await expect(sw(trip, "滞在 読む")).toHaveAttribute("aria-checked", "false");
    await expect(trip.locator('[data-kind="stay"] [data-testid=approval-row]')).toHaveAttribute("data-state", "dismissed");
    await page.waitForTimeout(HOLD);
  });

  await test.step("6. 承認済みの位置の読むを押すと、確認なしで取り消され、承認待ちには戻らない（見送ったものとして扱う）", async () => {
    const trip = card(page, TRIP);
    await sw(trip, "位置 読む").click();
    await expect(sw(trip, "位置 読む")).toHaveAttribute("aria-checked", "false");
    await expect(trip.getByTestId("approval-confirm")).toHaveCount(0);
    await expect(trip.getByTestId("approvals-pending")).toHaveText("承認待ち 2");
    await page.waitForTimeout(HOLD);
  });

  await test.step("7. 家計簿の欄には宣言が届いていない旨が出て、切り替えは無い", async () => {
    const kakeibo = card(page, KAKEIBO);
    await kakeibo.scrollIntoViewIfNeeded();
    await expect(kakeibo).toContainText("宣言がまだ届いていません（資格情報を衛星に設定すると届きます）");
    await expect(kakeibo.getByRole("switch")).toHaveCount(0);
    await page.waitForTimeout(HOLD);
  });

  await test.step("8. ローカル AI の検索・視聴の履歴を押すと論理ソースが並び、「位置」として扱う旨が出る", async () => {
    const local = card(page, "ashiato.ai-local");
    await local.scrollIntoViewIfNeeded();
    await local.locator('[data-kind="search-watch"]').getByRole("button", { name: "検索・視聴の履歴" }).click();
    const details = local.locator('[data-kind="search-watch"]').getByTestId("approval-details");
    await expect(details).toBeVisible();
    for (const name of ["YouTube の視聴履歴", "YouTube の検索履歴", "Chrome の履歴"]) {
      await expect(details.getByText(name, { exact: true })).toBeVisible();
    }
    await expect(details).toContainText("居た位置と URL の座標は「位置」として扱います");
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("9. 旅行メモの見出しを Enter で畳むと切り替えは隠れ、見出しに「承認待ち 2」が残る。もう一度押すと開く", async () => {
    const trip = card(page, TRIP);
    await heading(page, TRIP).scrollIntoViewIfNeeded();
    await heading(page, TRIP).focus();
    await page.keyboard.press("Enter");
    for (const s of await trip.locator("[role=switch]").all()) await expect(s).toBeHidden();
    await expect(heading(page, TRIP)).toContainText("旅行メモ");
    await expect(heading(page, TRIP).getByTestId("satellite-pending")).toHaveText("承認待ち 2");
    await page.waitForTimeout(HOLD * 2);
    await heading(page, TRIP).click();
    await expect(sw(trip, "位置 読む")).toBeVisible();
    await page.waitForTimeout(HOLD);
  });

  await test.step("10. 幅 360 px・ダークでも承認の欄は横にはみ出さない", async () => {
    await page.setViewportSize({ width: 360, height: 800 });
    await page.emulateMedia({ colorScheme: "dark" });
    await card(page, TRIP).scrollIntoViewIfNeeded();
    const fits = await page.evaluate(
      () =>
        document.documentElement.scrollWidth <= document.documentElement.clientWidth &&
        (() => {
          const s = document.querySelector("[data-testid=satellites-section]")!;
          return s.scrollWidth <= s.clientWidth;
        })(),
    );
    expect(fits, "横に揺れない").toBe(true);
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("後始末: 登録した衛星を外す", async () => {
    const listed = (await must(page, "GET", "/api/satellites")) as { satellites: Sat[] };
    for (const s of listed.satellites.filter((x) => x.removed_at === null && !x.builtin)) await must(page, "DELETE", `/api/satellites/${s.id}`);
  });
});
