// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

/**
 * 戻せるかの試し（#610）を本物のブラウザで確かめる。共有のサーバは拠点外を持たないので、バックアップの設定・状態・
 * 知らせの応答は `page.route` で差し替える。取り出して開くところはサーバの試験と Windows の配布の試験が持つ。
 * 打つ鍵は作り物。
 */
const TYPED = "0123-4567-89ab-cdef-ghjk-mnpq-rstv-wxyz";
const settings = {
  local: { enabled: true, off_since: null, frequency: "daily", hour: 2, full_weekday: "sun", encrypt: true, place: "default" },
  offsite: { enabled: true, off_since: null, url: "rest:https://backup.example/repo", password_set: true, key_fingerprint: "ab12cd34" },
  retained: [], settings_changeable: true,
};
const never = { ready: true, due: true, next_due: null, running_since: null, last_success: null, last_failure: null, standing: "never" };
const mismatch = { ...never, standing: "failed", last_failure: { at: "2026-12-01T01:00:00Z", reason: "key_mismatch", needed_bytes: null, free_bytes: null } };
const done = { ...never, standing: null, due: false, next_due: "2027-06-01T01:00:00Z", last_success: { at: "2026-12-01T01:00:00Z", copy_taken_at: "2026-11-28T17:00:00Z", records: 12345 } };
const alert = { alert_id: 1, domain: "restore_trial", kind: "restore_trial_due", since: "2026-11-29T00:00:00Z", last_success_at: null };
const trial = (page: Page) => page.getByTestId("restore-trial");
const band = (page: Page) => page.getByTestId("server-alert-band");

/** 差し替えた応答を返すサーバのつもりのもの。`state` を替えると次の問い合わせから変わる。 */
async function serve(page: Page): Promise<{ state: Record<string, unknown>; sent: { method: string; body: string | null }[] }> {
  const served = { state: never as Record<string, unknown>, sent: [] as { method: string; body: string | null }[] };
  await page.route("**/api/backup/settings", (route) => route.fulfill({ json: settings }));
  await page.route("**/api/backup-status", (route) => route.fulfill({ json: {
    local: { enabled: true, off_since: null, next_due: null, taking: null, now_pending: false }, last_success: null,
    offsite: { enabled: true, off_since: null, last_sent: { at: "2026-11-28T18:00:00Z", kind: "full" }, sending: null, status: "ok", key_fingerprint: "ab12cd34" },
    restore_trial: served.state,
  } }));
  await page.route("**/api/server-alerts*", (route) => route.fulfill({ json: { status: "ready", judged_at: "2026-12-01T00:00:00Z", alerts: served.state.due === true ? [{ ...alert, trial_standing: served.state.standing }] : [] } }));
  await page.route("**/api/backup/offsite/restore-trial", async (route) => {
    served.sent.push({ method: route.request().method(), body: route.request().postData() });
    served.state = route.request().method() === "DELETE"
      ? { ...never, standing: "failed", last_failure: { at: "2026-12-01T01:00:00Z", reason: "cancelled", needed_bytes: null, free_bytes: null } }
      : { ...never, running_since: "2026-12-01T01:00:00Z" };
    await route.fulfill({ status: 202, body: "" });
  });
  return served;
}

// Scenario: 試す時期になると、どの頁でも上に帯が出る
test("試す時期の帯", async ({ page }) => {
  await serve(page);
  for (const path of ["/#/day/", "/#/coverage", "/#/settings"]) {
    await page.goto(path);
    await expect(band(page)).toContainText("バックアップから戻せるか、試す時期です（まだ一度も試していません。設定のバックアップから試せます）");
  }
});

// Scenario: 紙の鍵を打って押すと試しが始まり、終わると件数と写しの日付が出て、帯が消える
test("鍵を打って試す", async ({ page }) => {
  const served = await serve(page);
  await page.goto("/#/settings");
  await expect(trial(page)).toContainText("戻せるかの試し: まだ試していません");
  const input = trial(page).getByLabel("紙に書いた暗号化の鍵");
  const start = trial(page).getByRole("button", { name: "戻せるか試す" });
  await expect(start).toBeDisabled();
  await input.fill(TYPED);
  await start.click();
  await expect(trial(page)).toContainText("試しています");
  await expect(input).toHaveCount(0);
  expect(served.sent).toEqual([{ method: "POST", body: JSON.stringify({ key: TYPED }) }]);

  served.state = done;
  await expect(trial(page)).toContainText("2026/12/1 に戻せました（11/29 02:00 の写しに 12,345 件の記録）・次は 2027/6/1 から", { timeout: 15_000 });
  await expect(input).toHaveValue("");
  await expect(band(page), "読み直さなくても消える").toHaveCount(0);
  await page.goto("/#/day/");
  await page.reload();
  await expect(page.locator("h1")).toBeVisible();
  await expect(band(page)).toHaveCount(0);
});

// Scenario: 打った鍵は伏せて出し、ブラウザの保管庫・住所・画面の控えに残さない
test("鍵の欄は伏せ、残さない", async ({ page }) => {
  await serve(page);
  await page.goto("/#/settings");
  const input = trial(page).getByLabel("紙に書いた暗号化の鍵");
  const hidden = () => input.evaluate((node) => getComputedStyle(node).getPropertyValue("-webkit-text-security"));
  await expect(input).toHaveAttribute("type", "text");
  await expect(input).toHaveAttribute("autocomplete", "off");
  await expect(input).toHaveAttribute("spellcheck", "false");
  expect(await hidden()).toBe("disc");
  await input.fill(TYPED);
  await trial(page).getByLabel("打った字を見せる").check();
  expect(await hidden()).toBe("none");
  await input.press("Enter");
  await expect(trial(page)).toContainText("試しています");
  const left = await page.evaluate(() => JSON.stringify([location.href, { ...localStorage }, { ...sessionStorage }, document.cookie, history.state, document.documentElement.outerHTML]));
  expect(left.toLowerCase()).not.toContain(TYPED);
});

// Scenario: 戻せなかったときは、理由と、もう一度打つ欄が出る
test("戻せなかった理由", async ({ page }) => {
  const served = await serve(page);
  served.state = mismatch;
  await page.goto("/#/settings");
  await expect(page.getByTestId("restore-trial-failure")).toContainText("12/1 10:00 の試しでは戻せませんでした。鍵が合いません");
  await expect(trial(page).getByLabel("紙に書いた暗号化の鍵")).toBeVisible();
  await expect(band(page)).toBeVisible();
});

// Scenario: 一度も戻せていなくて試しに失敗した事があれば、帯も「まだ戻せていません」と出る
test("戻せなかった後の帯", async ({ page }) => {
  const served = await serve(page);
  await page.goto("/#/settings");
  await expect(band(page)).toContainText("（まだ一度も試していません。設定のバックアップから試せます）");
  // 試して、終わるまで開いたまま（頁を読み直さない）
  await trial(page).getByLabel("紙に書いた暗号化の鍵").fill(TYPED);
  await trial(page).getByRole("button", { name: "戻せるか試す" }).click();
  await expect(trial(page)).toContainText("試しています");
  served.state = mismatch;
  await expect(trial(page)).toContainText("戻せるかの試し: まだ戻せていません", { timeout: 15_000 });
  for (const path of ["/#/settings", "/#/day/", "/#/coverage"]) {
    await page.goto(path);
    await expect(band(page)).toContainText("バックアップから戻せるか、試す時期です（まだ戻せていません。設定のバックアップから試せます）");
    await expect(band(page)).not.toContainText("一度も試していません");
  }
});

test("ほかの頁にいる間に試しが終わった後の帯", async ({ page }) => {
  const served = await serve(page);
  await page.goto("/#/settings");
  await trial(page).getByLabel("紙に書いた暗号化の鍵").fill(TYPED);
  await trial(page).getByRole("button", { name: "戻せるか試す" }).click();
  await expect(trial(page)).toContainText("試しています");
  await page.evaluate(() => { location.hash = "#/day/"; });
  await expect(trial(page)).toHaveCount(0);
  served.state = mismatch;
  await page.evaluate(() => { location.hash = "#/settings"; });
  await expect(trial(page)).toContainText("戻せるかの試し: まだ戻せていません");
  await expect(band(page)).toContainText("（まだ戻せていません。");
});

test("帯の読み直しに失敗しても、出ていた帯は残る", async ({ page }) => {
  const served = await serve(page);
  await page.goto("/#/settings");
  await expect(band(page)).toBeVisible();
  let failures = 0;
  await page.route("**/api/server-alerts*", (route) => { failures += 1; return route.fulfill({ status: 500, body: "" }); });
  await trial(page).getByLabel("紙に書いた暗号化の鍵").fill(TYPED);
  await trial(page).getByRole("button", { name: "戻せるか試す" }).click();
  await expect(trial(page)).toContainText("試しています");
  served.state = mismatch;
  await expect(trial(page)).toContainText("戻せるかの試し: まだ戻せていません", { timeout: 15_000 });
  await expect.poll(() => failures).toBe(1);
  await expect(band(page)).toBeVisible();
});

// Scenario: 保管先か鍵を替えると、帯と設定の行が、替えてからまだ試していないと言う
test("保管先か鍵を替えた後", async ({ page }) => {
  const served = await serve(page);
  served.state = done;
  await page.goto("/#/settings");
  await expect(trial(page)).toContainText("2026/12/1 に戻せました");
  await expect(band(page)).toHaveCount(0);

  // 替えて、まだ送れていない
  served.state = { ...never, ready: false, due: false, standing: "replaced" };
  await page.reload();
  await expect(trial(page)).toContainText("拠点外へ送れた写しがまだ無いので、試せません");
  await expect(trial(page)).not.toContainText("戻せました");
  await expect(band(page)).toHaveCount(0);

  // 新しい保管先へ送れた
  served.state = { ...never, standing: "replaced" };
  await page.reload();
  await expect(trial(page)).toContainText("戻せるかの試し: 保管先か鍵を替えてから、まだ試していません");
  await expect(trial(page).getByLabel("紙に書いた暗号化の鍵")).toBeVisible();
  await expect(band(page)).toContainText("バックアップから戻せるか、試す時期です（保管先か鍵を替えてから、まだ試していません。設定のバックアップから試せます）");
});

// Scenario: 試している間は取りやめられる
test("取りやめる", async ({ page }) => {
  const served = await serve(page);
  served.state = { ...never, running_since: "2026-12-01T01:00:00Z" };
  await page.goto("/#/settings");
  await trial(page).getByRole("button", { name: "取りやめる" }).click();
  await expect(page.getByTestId("restore-trial-failure")).toContainText("取りやめました");
  expect(served.sent).toEqual([{ method: "DELETE", body: null }]);
});

// Scenario: 携帯の幅でも、鍵の欄とボタンが画面からはみ出さず、押せる大きさがある
test("携帯の幅", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 });
  await serve(page);
  await page.goto("/#/settings");
  for (const node of [trial(page).getByLabel("紙に書いた暗号化の鍵"), trial(page).getByRole("button", { name: "戻せるか試す" }), trial(page).getByText("打った字を見せる")]) {
    const box = await node.boundingBox();
    expect(box).not.toBeNull();
    expect(box!.height).toBeGreaterThanOrEqual(24);
    expect(box!.x + box!.width).toBeLessThanOrEqual(360);
  }
});
