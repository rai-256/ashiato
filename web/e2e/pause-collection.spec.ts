// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Locator, type Page } from "@playwright/test";

/**
 * 収集を種類と時刻を選んで止める（issue #612）。`tools/stack.sh` が立てた本物のサーバと DB へ、画面から操作する。
 *
 * DB はほかの spec と共有なので、**止めたままにしない**（止めた種類の記録が、ほかの spec で入らなくなる）。
 * 過ぎた日を止める操作は無いので、過去の週の格子は応答を差し替えて見る（描き方は本物の画面）。
 */

const NIL = "00000000-0000-0000-0000-000000000000";
const HOUR = 3_600_000;

type Open = { pause_id: string }[];

async function resumeAll(page: Page): Promise<void> {
  const { open } = (await (await page.request.get("/api/pauses")).json()) as { open: Open };
  for (const p of open) {
    await page.request.post("/api/pauses", {
      data: [{ id: crypto.randomUUID(), user_id: NIL, pause_id: p.pause_id, action: "resume" }],
    });
  }
}

test.beforeEach(({ page }) => resumeAll(page));
test.afterEach(({ page }) => resumeAll(page));

/** 収集アプリと同じ形の記録を 1 件送り、入ったか・止めていて入らなかったかを返す（どちらも受理される）。 */
async function send(page: Page, source: string, at: Date): Promise<"stored" | "paused"> {
  const payload = { kind: "foreground", nonce: crypto.randomUUID() };
  const res = await page.request.post("/api/ingest", {
    data: [{
      id: crypto.randomUUID(), user_id: NIL, logical_source: source, external_id: null, device_id: "e2e",
      origin: "collected", event_time: at.toISOString(), tz_offset_min: 540, tz_id: "Asia/Tokyo",
      schema_version: 1, raw: JSON.stringify(payload), payload,
    }],
  });
  const [result] = (await res.json()) as { accepted: boolean; id: string | null }[];
  expect(result?.accepted).toBe(true);
  return typeof result?.id === "string" ? "stored" : "paused";
}

const panel = (page: Page): Locator => page.getByTestId("pause-section");

async function stopNow(page: Page, kinds: string[], length: string): Promise<void> {
  await page.goto("/#/settings");
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
  for (const kind of kinds) await panel(page).getByRole("checkbox", { name: kind, exact: true }).check();
  await panel(page).getByLabel("長さ").selectOption({ label: length });
  await panel(page).getByRole("button", { name: "止める", exact: true }).click();
  await expect(panel(page).getByTestId("pause-open").getByRole("listitem")).toHaveCount(1);
}

// Scenario: 止める画面に、先に入っていた記録は隠れるだけと出る
test("止める前から、先に入っていた記録は隠れるだけで本文は残ると読める", async ({ page }) => {
  await page.goto("/#/settings/pause");
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
  await expect(panel(page)).toContainText("止めた事が届く前にサーバに入っていた記録は、隠れるだけで、本文は残ります。");
});

test("選んだ種類だけが止まり、延ばして、途中で再開すると入るようになる", async ({ page }) => {
  // 位置の記録はここでは入れない（途切れの帯の spec が、位置が途切れている DB を前提にしている）
  await stopNow(page, ["PC のウィンドウ", "位置"], "3 時間");
  const row = panel(page).getByTestId("pause-open").getByRole("listitem");
  await expect(row).toContainText("止めている: 位置、PC のウィンドウ");
  await expect(panel(page).getByRole("status")).toContainText("まで止めました");
  expect(await send(page, "c02-window", new Date())).toBe("paused");
  expect(await send(page, "c01-location", new Date())).toBe("paused");
  expect(await send(page, "c01-app-usage", new Date())).toBe("stored");
  // 止めたのは 3 時間。4 時間後の記録は入り、延ばした後は入らない
  const inFour = new Date(Date.now() + 4 * HOUR);
  expect(await send(page, "c02-window", inFour)).toBe("stored");
  const before = await row.textContent();
  await row.getByLabel("終わりを延ばす先").fill(await page.evaluate((ms) => {
    const at = new Date(ms + 9 * 3_600_000);
    return at.toISOString().slice(0, 16);
  }, Date.now() + 6 * HOUR));
  await row.getByRole("button", { name: /終わりを延ばす$/ }).click();
  await expect(panel(page).getByRole("status")).toContainText("まで延ばしました");
  expect(await row.textContent()).not.toBe(before);
  expect(await send(page, "c02-window", inFour)).toBe("paused");

  await page.reload();
  await row.getByRole("button", { name: /を再開する$/ }).click();
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
  expect(await send(page, "c02-window", new Date())).toBe("stored");
});

test("稼働状況の見出しと今日のセルに出て、週の文字に時刻が出る", async ({ page }) => {
  await page.goto("/#/coverage");
  await expect(page.getByTestId("to-pause")).toHaveText("収集を止める");
  const today = new Intl.DateTimeFormat("en-CA", { timeZone: "Asia/Tokyo" }).format(new Date());
  const marks = (source: string): Locator => page.locator(`section[data-source='${source}'] [data-day='${today}'] [data-stop-mark]`);
  // 止めた跡は再開しても残るので、選んでいない種類は「前と変わらない」で見る
  await expect(page.locator(`section[data-source='c02-window'] [data-day='${today}']`)).toHaveCount(1);
  const others = await marks("c02-window").count();
  await page.getByTestId("to-pause").click();
  await stopNow(page, ["位置"], "1 時間");
  await page.goto("/#/coverage");
  await page.reload();
  await expect(page.getByTestId("to-pause")).toHaveText("Ⅱ 止めている: 位置");
  const grid = page.locator("section[data-source='c01-location']");
  await expect(marks("c01-location")).toHaveCount(1);
  await grid.locator("button[data-week]").first().click();
  await expect(grid.getByTestId("week-detail")).toContainText(/意図的な停止（\d\d:\d\d〜\d\d:\d\d）/);
  await expect(marks("c02-window")).toHaveCount(others);
});

test("過ぎた週: 一部だけ止めた日と丸ごと止めた日に同じ印が付き、途絶の日には付かない", async ({ page }) => {
  const names: string[] = [];
  await page.route("**/api/coverage?from=*", async (route) => {
    const res = await route.fetch();
    const body = (await res.json()) as { logical_source: string; days: Record<string, unknown>[] }[];
    const days = body.find((s) => s.logical_source === "c01-location")?.days ?? [];
    const [part, full, dead] = days.slice(-14, -11);
    names.splice(0, 3, ...[part, full, dead].map((d) => String(d?.day)));
    Object.assign(part ?? {}, { state: "recorded", stopped_ranges: [{ from: "10:00", to: "13:00" }] });
    Object.assign(full ?? {}, { state: "stopped", stopped_ranges: [{ from: "00:00", to: "24:00" }] });
    Object.assign(dead ?? {}, { state: "outage", stopped_ranges: [] });
    await route.fulfill({ response: res, json: body });
  });
  await page.goto("/#/coverage");
  const grid = page.locator("section[data-source='c01-location']");
  await expect(grid).toBeVisible();
  const marks = names.map((day) => grid.locator(`[data-day='${day}'] [data-stop-mark]`));
  for (const [i, count] of [1, 1, 0].entries()) await expect(marks[i] as Locator).toHaveCount(count);
  const mark = await (marks[0] as Locator).boundingBox();
  expect(mark?.width).toBeGreaterThanOrEqual(8);
  expect(mark?.height).toBeGreaterThanOrEqual(10);
});

test.describe("ブラウザの時間帯が日本でないとき", () => {
  test.use({ timezoneId: "America/New_York" });
  test("日時を選んで予約し、日本の時刻で出て、取り消せる", async ({ page }) => {
    await page.goto("/#/settings");
    const stop = panel(page).getByRole("button", { name: "止める", exact: true });
    await expect(stop).toBeDisabled();
    await expect(panel(page).getByTestId("pause-reason")).toHaveText("止める種類を選んでください");
    await panel(page).getByRole("checkbox", { name: "写真・動画・スクリーンショット" }).check();
    await panel(page).getByRole("radio", { name: "日時を選ぶ" }).check();
    await panel(page).getByLabel("始まり").fill("2036-12-25T00:00");
    await panel(page).getByLabel("終わり", { exact: true }).fill("2036-12-24T00:00");
    await expect(panel(page).getByTestId("pause-reason")).toHaveText("終わりは、始まりより後にしてください");
    await panel(page).getByLabel("終わり", { exact: true }).fill("2036-12-27T00:00");
    await stop.click();
    const row = panel(page).getByTestId("pause-open").getByRole("listitem");
    await expect(row).toContainText("これから止める: 写真・動画・スクリーンショット");
    await expect(row).toContainText("2036/12/25 00:00 〜 2036/12/26 24:00");
    const got = (await (await page.request.get("/api/pauses")).json()) as { open: { start_at: string }[] };
    expect(got.open[0]?.start_at).toBe("2036-12-24T15:00:00Z");
    await row.getByRole("button", { name: /予定を取り消す$/ }).click();
    await expect(panel(page).getByTestId("pause-none")).toBeVisible();
  });
});

test("過ぎた時刻からは止められず、理由が出る", async ({ page }) => {
  await page.goto("/#/settings");
  await panel(page).getByRole("checkbox", { name: "位置", exact: true }).check();
  await panel(page).getByRole("radio", { name: "日時を選ぶ" }).check();
  await panel(page).getByLabel("始まり").fill("2026-01-01T00:00");
  await panel(page).getByLabel("終わり", { exact: true }).fill("2036-01-01T00:00");
  await panel(page).getByRole("button", { name: "止める", exact: true }).click();
  await expect(panel(page).getByRole("status")).toContainText("さかのぼって止められません");
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
});

test("読み出せないときは「何も止めていない」と出さない", async ({ page }) => {
  await page.route("**/api/pauses", (route) => route.fulfill({ status: 500, body: "x" }));
  await page.goto("/#/settings");
  await expect(page.getByTestId("pause-failed")).toBeVisible();
  await expect(page.getByTestId("pause-none")).toHaveCount(0);
  await page.goto("/#/coverage");
  await expect(page.getByTestId("to-pause")).toHaveText("止めているかを読み出せませんでした");
});

test("重なる停止の片方を再開すると、まだ止まっている種類を言う", async ({ page }) => {
  await stopNow(page, ["位置", "PC のブラウザ履歴"], "1 時間");
  await panel(page).getByRole("checkbox", { name: "位置", exact: true }).check();
  await panel(page).getByLabel("長さ").selectOption({ label: "3 時間" });
  await panel(page).getByRole("button", { name: "止める", exact: true }).click();
  await expect(panel(page).getByTestId("pause-open").getByRole("listitem")).toHaveCount(2);
  await panel(page).getByRole("button", { name: "位置、PC のブラウザ履歴を再開する" }).click();
  await expect(panel(page).getByRole("status")).toContainText("別の停止がまだ続いています: 位置");
});

test("応答だけが失われても、止まった事を一覧から伝える", async ({ page }) => {
  await page.goto("/#/settings");
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
  let lose = true;
  await page.route("**/api/pauses", async (route) => {
    if (route.request().method() !== "POST" || !lose) return route.continue();
    lose = false;
    await route.fetch();
    await route.abort();
  });
  await panel(page).getByRole("checkbox", { name: "PC のブラウザ履歴" }).check();
  const stop = panel(page).getByRole("button", { name: "止める", exact: true });
  // 応答は失われたが、読み直した一覧に載っているので「止めた」と言う（失敗と言って押し直させない）
  await stop.click();
  await expect(panel(page).getByRole("status")).toContainText("まで止めました: PC のブラウザ履歴");
  await expect(panel(page).getByTestId("pause-open").getByRole("listitem")).toHaveCount(1);
});

test("サーバが操作を受けられなければ、止まったとは出さず、失敗したと言う", async ({ page }) => {
  await page.route("**/api/pauses", (route) =>
    route.request().method() === "POST" ? route.fulfill({ status: 500, body: "internal error" }) : route.continue());
  await page.goto("/#/settings");
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
  await panel(page).getByRole("checkbox", { name: "位置", exact: true }).check();
  await panel(page).getByRole("button", { name: "止める", exact: true }).click();
  await expect(panel(page).getByRole("status")).toContainText("操作に失敗しました");
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
  await expect(panel(page).getByTestId("pause-open")).toHaveCount(0);
  // 選んだ物は残り、そのまま押し直せる
  await page.unroute("**/api/pauses");
  await expect(panel(page).getByRole("checkbox", { name: "位置", exact: true })).toBeChecked();
  await panel(page).getByRole("button", { name: "止める", exact: true }).click();
  await expect(panel(page).getByRole("status")).toContainText("まで止めました");
});

test("幅 360 px でも横にあふれず、操作する所の大きさが足りる", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 });
  await stopNow(page, ["位置", "写真・動画・スクリーンショット", "PC のブラウザ履歴"], "8 時間");
  await panel(page).getByRole("radio", { name: "日時を選ぶ" }).check();
  const width = await page.evaluate(() => document.documentElement.scrollWidth);
  expect(width).toBeLessThanOrEqual(360);
  for (const target of await panel(page).locator("button, input, select").all()) {
    const box = await target.boundingBox();
    expect(Math.min(box?.width ?? 0, box?.height ?? 0)).toBeGreaterThanOrEqual(24);
    expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(360);
  }
  // 止めた分は後から取り戻せないので、止める・延ばすは 44 px 以上（NFR-20）
  for (const name of [/^止める$/, /終わりを延ばす$/]) {
    const box = await panel(page).getByRole("button", { name }).boundingBox();
    expect(Math.min(box?.width ?? 0, box?.height ?? 0)).toBeGreaterThanOrEqual(44);
  }
});

/** 日本の時刻の入力欄の値（`YYYY-MM-DDTHH:MM`）。 */
const jst = (at: number): string => new Date(at + 9 * HOUR).toISOString().slice(0, 16);
/** 入力欄の値を、年を付けた画面の書き方にする（`2037-01-03T10:00` → `2037/1/3 10:00`）。 */
const shown = (value: string): string => {
  const [year, month, day] = value.slice(0, 10).split("-").map(Number);
  return `${year}/${month}/${day} ${value.slice(11)}`;
};

/** 日時を選んで「止める」を押すところまで。 */
async function pickRange(page: Page, from: string, to: string): Promise<void> {
  await page.goto("/#/settings");
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
  await panel(page).getByRole("checkbox", { name: "PC のウィンドウ" }).check();
  await panel(page).getByRole("radio", { name: "日時を選ぶ" }).check();
  await panel(page).getByLabel("始まり").fill(from);
  await panel(page).getByLabel("終わり", { exact: true }).fill(to);
  await panel(page).getByRole("button", { name: "止める", exact: true }).click();
}

// Scenario: 終わりの年を打ち間違えた停止は、送る前に年と日数が出る
test("終わりの年を 10 年先に打ち間違えると、年と日数を見せて確かめるまで止めない", async ({ page }) => {
  const from = jst(Date.now() + HOUR);
  const wrong = `${Number(from.slice(0, 4)) + 10}-01-20T10:00`;
  await pickRange(page, from, wrong);
  const ask = panel(page).getByTestId("pause-long");
  await expect(ask).toContainText(`${shown(wrong)} まで`);
  await expect(ask).toContainText(/約 3[3-6]\d\d 日間止めます（終わりまで、あと約 3[3-6]\d\d 日）/);
  const stop = panel(page).getByRole("button", { name: "止める", exact: true });
  await expect(stop).toBeDisabled(); // 二度押しで通り抜けない
  const open = async (): Promise<unknown[]> => ((await (await page.request.get("/api/pauses")).json()) as { open: unknown[] }).open;
  expect(await open()).toEqual([]);

  // 直して 2 時間の停止にすると、確かめは消え、そのまま止まる
  await panel(page).getByLabel("終わり", { exact: true }).fill(jst(Date.now() + 3 * HOUR));
  await expect(ask).toHaveCount(0);
  await stop.click();
  await expect(panel(page).getByRole("status")).toContainText("に止めます: PC のウィンドウ");
  expect(await open()).toHaveLength(1);
});

test("長い停止も、確かめれば止まり、一覧に年と日数が出る。やめると何も送らない", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 });
  const from = jst(Date.now() + HOUR);
  const to = `${Number(from.slice(0, 4)) + 10}-01-20T10:00`;
  await pickRange(page, from, to);
  const ask = panel(page).getByTestId("pause-long");
  await ask.getByRole("button", { name: "やめて直す" }).click();
  await expect(ask).toHaveCount(0);
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
  await expect(panel(page).getByLabel("終わり", { exact: true })).toHaveValue(to); // 入れた物は残る
  await panel(page).getByRole("button", { name: "止める", exact: true }).click();
  const go = ask.getByRole("button", { name: "この長さで止める" });
  const box = await go.boundingBox();
  expect(Math.min(box?.width ?? 0, box?.height ?? 0)).toBeGreaterThanOrEqual(44);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(360);
  await go.click();
  const row = panel(page).getByTestId("pause-open").getByRole("listitem");
  await expect(row).toContainText(`〜 ${shown(to)}（約 3`);
  await expect(panel(page).getByRole("status")).toContainText(`〜 ${shown(to)} に止めます`);
});

test("延ばす先の年を打ち間違えても、確かめるまで延ばさない", async ({ page }) => {
  await stopNow(page, ["PC のウィンドウ"], "3 時間");
  const row = panel(page).getByTestId("pause-open").getByRole("listitem");
  const field = row.getByLabel("終わりを延ばす先");
  const wrong = `${Number(jst(Date.now()).slice(0, 4)) + 10}-01-20T10:00`;
  await field.fill(wrong);
  await row.getByRole("button", { name: /終わりを延ばす$/ }).click();
  const ask = row.getByTestId("pause-long");
  await expect(ask).toContainText(shown(wrong));
  expect(await send(page, "c02-window", new Date(Date.now() + 5 * HOUR))).toBe("stored");
  await ask.getByRole("button", { name: "この長さまで延ばす" }).click();
  await expect(row).toContainText(`〜 ${shown(wrong)}（あと約 3`);
  await expect(panel(page).getByRole("status")).toContainText(`${shown(wrong)} まで延ばしました`);
});

test("確かめを読む間に始まりが過ぎても、今から止まる", async ({ page }) => {
  await pickRange(page, jst(Date.now()), jst(Date.now() + 9 * 24 * HOUR));
  const go = panel(page).getByRole("button", { name: "この長さで止める" });
  await expect(go).toBeVisible();
  // 画面の時計だけでなく、サーバの猶予（1 分）も本当に過ぎるまで待つ
  await page.waitForTimeout(61_000);
  await go.click();
  await expect(panel(page).getByRole("status")).toContainText("まで止めました: PC のウィンドウ");
  await expect(panel(page).getByTestId("pause-open").getByRole("listitem")).toContainText("止めている: PC のウィンドウ");
});

test("送れなかった長い停止を、始まりが過ぎてから押し直すと、同じ番号で今から止まる", async ({ page }) => {
  await page.clock.install();
  await pickRange(page, jst(Date.now() + 3 * 60_000), jst(Date.now() + 9 * 24 * HOUR));
  const sent: { id: string; start_at: string | null }[] = [];
  let down = true;
  await page.route("**/api/pauses", async (route) => {
    if (route.request().method() === "POST") sent.push((route.request().postDataJSON() as typeof sent)[0] as (typeof sent)[0]);
    return down ? route.abort() : route.continue();
  });
  const go = panel(page).getByRole("button", { name: "この長さで止める" });
  await go.click();
  await expect(panel(page).getByRole("status")).toContainText("操作に失敗しました");
  await panel(page).getByRole("button", { name: "止める", exact: true }).click();
  await expect(go).toBeVisible();
  down = false;
  await page.clock.fastForward(5 * 60_000);
  await go.click();
  await expect(panel(page).getByRole("status")).toContainText("まで止めました: PC のウィンドウ");
  expect(sent.map((op) => op.start_at === null)).toEqual([false, true]);
  expect(sent[1]?.id).toBe(sent[0]?.id);
});

test("過ぎた時刻からの短い停止は、サーバが断った理由が出る", async ({ page }) => {
  await pickRange(page, jst(Date.now() - 2 * HOUR), jst(Date.now() + HOUR));
  await expect(panel(page).getByRole("status")).toContainText("さかのぼって止められません");
  await expect(panel(page).getByTestId("pause-none")).toBeVisible();
});

test("止める前に読める所に、丸ごと入らなくなる物が書いてある", async ({ page }) => {
  await page.goto("/#/settings");
  await expect(panel(page)).toContainText("「1 日の集計」は止めた日の分が");
});
