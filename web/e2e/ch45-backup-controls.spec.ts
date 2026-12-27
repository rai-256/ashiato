// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Locator, type Page } from "@playwright/test";

declare const process: { env: Record<string, string | undefined> };

const panel = (page: Page) => page.getByTestId("backup-section");
const settings = {
  local: { enabled: true, off_since: null, frequency: "daily", hour: 2, full_weekday: "sun", encrypt: true, place: "default" },
  offsite: { enabled: true, off_since: null, url: "rest:https://backup.example/repo", password_set: true, key_fingerprint: "ab12cd34" },
  retained: [], settings_changeable: true,
};
const takingStatus = {
  local: { enabled: true, off_since: null, next_due: null, taking: "2026-12-21T02:00:00Z", now_pending: false },
  last_success: { at: "2026-12-20T02:00:00Z", kind: "incremental", place: "default" },
  offsite: { enabled: true, off_since: null, last_sent: null, sending: null, status: "ready", key_fingerprint: "ab12cd34" },
};
async function open(page: Page, givenSettings?: unknown): Promise<void> {
  if (givenSettings !== undefined) {
    await page.route("**/api/backup/settings", (route) => route.fulfill({ json: givenSettings }));
  }
  await page.goto("/#/settings");
  await expect(panel(page)).toBeVisible({ timeout: 30_000 });
}
async function measure24(locator: Locator, name: string): Promise<void> {
  const box = await locator.boundingBox();
  expect(box, name).not.toBeNull();
  expect(box!.width, name).toBeGreaterThanOrEqual(24);
  expect(box!.height, name).toBeGreaterThanOrEqual(24);
}
// 共有のサーバの拠点内は seed（tools/seed.d/ch45.sh）で切ってある。GET を偽にして PUT だけ本物へ送ると、サーバは
// 「今と同じ値」として切る値を落とし、パスワードを照らさない（2026-12-22 実測: 409 not_changeable）。
// パスワードを照らす Scenario は、本物のサーバの拠点内を入れて（入れるのにパスワードは要らない）から操作し、終わったら切り戻す
const WRONG_PASSWORD = "not-the-web-password";
function webPassword(): string { const value = process.env.WEB_PASSWORD; if (!value) throw new Error("WEB_PASSWORD が無い（. tools/agent-env.sh の後で走らせる）"); expect(value).not.toBe(WRONG_PASSWORD); return value; }
const OFF_LINE = (side: string): RegExp => new RegExp(`^${side ? `${side}: ` : ""}切っています（\\d{1,2}/\\d{1,2} \\d{2}:\\d{2} から）$`);
async function putLocal(page: Page, body: Record<string, unknown>): Promise<number> {
  return page.evaluate(async (sent) => (await fetch("/api/backup/settings/local", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify(sent) })).status, body);
}
async function savedLocal(page: Page): Promise<{ enabled: boolean; hour: number }> {
  return page.evaluate(async () => ((await (await fetch("/api/backup/settings")).json()) as { local: { enabled: boolean; hour: number } }).local);
}
async function withLocalOn(page: Page, body: () => Promise<void>): Promise<void> {
  await page.goto("/#/settings");
  expect(await putLocal(page, { enabled: true })).toBe(200);
  try {
    // 同じ文書の中の hash の移動では読み直されない。PUT の後で文書ごと読み直し、節が本物の今の値で組まれるのを待つ
    await page.reload();
    await expect(panel(page)).toBeVisible({ timeout: 30_000 });
    await expect(panel(page).getByLabel("拠点内のバックアップを入れる")).toBeChecked();
    await body();
  } finally {
    if ((await savedLocal(page)).enabled) expect(await putLocal(page, { enabled: false, password: webPassword() })).toBe(200);
  }
}
async function answerAlerts(page: Page, alerts: { alert_id: number; domain: string; kind: string; last_success_at: string }[]): Promise<void> {
  await page.route("**/api/server-alerts*", (route) => route.fulfill({ json: { status: "ready", judged_at: "2026-12-21T00:00:00Z", alerts } }));
}

// Scenario: 設定画面に、書き出しの次にバックアップの節があり、状態が 2 行で出る
test("バックアップの節と状態の2行", async ({ page }) => { await page.route("**/api/backup-status", (route) => route.fulfill({ json: takingStatus })); await open(page, settings); const exportHeading = page.getByRole("heading", { name: "全記録の書き出し" }); await expect(exportHeading).toBeVisible(); const p = panel(page); await expect(p.getByRole("heading", { name: "バックアップ" })).toBeVisible(); await expect(p.locator("[data-testid^=backup-status]")).toHaveCount(2); await expect(p.getByTestId("backup-status-local")).toContainText("拠点内:"); await expect(p.getByTestId("backup-status-local")).toContainText("・取っています"); await expect(p.getByTestId("backup-status-offsite")).toContainText("拠点外:"); expect(await exportHeading.evaluate((node) => Boolean(node.compareDocumentPosition(document.querySelector('[data-testid="backup-section"]')!) & 4))).toBe(true); });
// Scenario: タブを切り替えると、選んだ側の操作だけが出る
test("タブを切り替える", async ({ page }) => { await open(page, settings); const p = panel(page); const local = p.getByRole("tab", { name: "拠点内" }); const offsite = p.getByRole("tab", { name: "拠点外" }); await expect(local).toHaveAttribute("aria-selected", "true"); await offsite.click(); await expect(offsite).toHaveAttribute("aria-selected", "true"); await expect(p.getByTestId("backup-offsite-controls")).toBeVisible(); await expect(p.getByTestId("backup-local-controls")).toHaveCount(0); await local.click(); await expect(p.getByTestId("backup-local-controls")).toBeVisible(); });
// Scenario: 予定を変えて保存すると、パスワードを聞かずに保存される
test("予定変更の保存", async ({ page }) => { await open(page, settings); const p = panel(page); const request = page.waitForRequest((r) => r.url().includes("/backup/settings/local") && r.method() === "PUT"); await p.getByLabel("始まりの時刻").fill("4"); await p.getByRole("button", { name: "保存", exact: true }).click(); const sent = await request; const body = JSON.parse(sent.postData() ?? "{}") as Record<string, unknown>; expect(body).toMatchObject({ enabled: true, frequency: "daily", hour: 4, full_weekday: "sun" }); expect(body).not.toHaveProperty("password"); await expect(p.getByLabel("ログインのパスワード")).toHaveCount(0); });
// Scenario: 切って保存すると、パスワードを聞いてから保存し、先頭に切っていることが出る
test("切る変更はパスワードを聞く", async ({ page }) => { await withLocalOn(page, async () => { const p = panel(page); await expect(p.getByTestId("backup-status-local")).not.toContainText("切っています"); await p.getByLabel("拠点内のバックアップを入れる").uncheck(); await p.getByRole("button", { name: "保存", exact: true }).click(); await expect(p.getByText("この変更にはログインのパスワードが要ります")).toBeVisible(); const password = p.getByLabel("ログインのパスワード"); await expect(password).toHaveAttribute("type", "password"); await expect(password).toHaveAttribute("autocomplete", "off"); await password.fill(webPassword()); const puts: string[] = []; page.on("request", (r) => { if (r.url().includes("/backup/settings/local") && r.method() === "PUT") puts.push(r.postData() ?? ""); }); const response = page.waitForResponse((r) => r.url().includes("/backup/settings/local") && r.request().method() === "PUT"); await p.getByRole("button", { name: "保存", exact: true }).click(); expect((await response).status()).toBe(200); expect(puts).toHaveLength(1); expect(JSON.parse(puts[0])).toMatchObject({ enabled: false, password: webPassword() }); await expect(p.getByTestId("backup-status-local")).toHaveText(OFF_LINE("拠点内")); await expect(p.getByRole("status").filter({ hasText: "切っています" })).toHaveText(OFF_LINE("")); await expect(p.getByRole("button", { name: "今すぐ取る" })).toBeDisabled(); expect(await savedLocal(page)).toMatchObject({ enabled: false }); expect(puts).toHaveLength(1); }); });
// Scenario: パスワードが違えば、保存されずに理由が出て、変えた値は残る
test("保存のパスワード入力は空のまま保持する", async ({ page }) => { await withLocalOn(page, async () => { const p = panel(page); const enabled = p.getByLabel("拠点内のバックアップを入れる"); const hour = p.getByLabel("始まりの時刻"); const firstLine = await p.getByTestId("backup-status-local").textContent(); expect(firstLine).not.toContain("切っています"); await enabled.uncheck(); await hour.fill("5"); await p.getByRole("button", { name: "保存", exact: true }).click(); const input = p.getByLabel("ログインのパスワード"); await input.fill(WRONG_PASSWORD); const response = page.waitForResponse((r) => r.url().includes("/backup/settings/local") && r.request().method() === "PUT"); await p.getByRole("button", { name: "保存", exact: true }).click(); const answered = await response; expect(answered.status()).toBe(403); expect(await answered.json()).toEqual({ error: "wrong_password" }); await expect(p.getByText("パスワードが違います")).toBeVisible(); await expect(input).toHaveValue(""); await expect(enabled).not.toBeChecked(); await expect(hour).toHaveValue("5"); await expect(p.getByTestId("backup-status-local")).toHaveText(firstLine ?? ""); expect(await savedLocal(page)).toMatchObject({ enabled: true, hour: 2 }); }); });
// Scenario: 保存せずにタブを切り替えて戻ると、変えた値が残っている
test("タブを戻っても予定の変更を残す", async ({ page }) => { await open(page); const p = panel(page); await p.getByLabel("始まりの時刻").fill("6"); await p.getByRole("tab", { name: "拠点外" }).click(); await p.getByRole("tab", { name: "拠点内" }).click(); await expect(p.getByLabel("始まりの時刻")).toHaveValue("6"); });
// Scenario: 置き場の一覧で、選べないドライブは理由つきで押せず、同じドライブにはそう出る
test("置き場の一覧を表示する", async ({ page }) => { await page.route("**/api/backup/drives", (route) => route.fulfill({ json: [
  { name: "C:", filesystem: "NTFS", total_bytes: 100_000_000_000, free_bytes: 50_000_000_000, kind: "fixed", selectable: true, reason: null, place: null },
  { name: "E:", filesystem: "FAT32", total_bytes: 64_000_000_000, free_bytes: 12_000_000_000, kind: "external", selectable: false, reason: "no_permissions", place: null },
  { name: "N:", filesystem: "NTFS", total_bytes: 80_000_000_000, free_bytes: 10_000_000_000, kind: "network", selectable: false, reason: "network", place: null },
] })); await open(page, settings); const place = panel(page).getByRole("group", { name: "置き場" }); await expect(place.getByText("既定の置き場")).toBeVisible(); await expect(place.getByText(/E:（FAT32・空き 12 GB \/ 64 GB・外付け）/)).toBeVisible(); await expect(place.getByText(/権限を付けられないファイルシステム/)).toBeVisible(); await expect(place.getByText(/N:（NTFS・空き 10 GB \/ 80 GB・ネットワーク）/)).toBeVisible(); await expect(place.getByText("ネットワークのドライブ")).toBeVisible(); const e = place.locator('input[value="E:"]'); const n = place.locator('input[value="N:"]'); await expect(e).toBeDisabled(); await expect(n).toBeDisabled(); await measure24(e.locator(".."), "置き場の選択"); await measure24(n.locator(".."), "置き場の選択"); });
// D13: インストーラでフォルダまで選んだ置き場は、その場所ごと選んだ形で一番上に出る。ドライブが外れていても出る（review/code.md R24・R41）
test("選んだフォルダの置き場を一番上に選んだ形で出す", async ({ page }) => { const folder = "E:\\keep\\ashiato-backups\\sets"; const chosen = { ...settings, local: { ...settings.local, place: folder } }; const c = { name: "C:", filesystem: "NTFS", total_bytes: 100_000_000_000, free_bytes: 50_000_000_000, kind: "fixed", selectable: true, reason: "same_drive", place: null }; let drives: unknown[] = [c, { name: "E:", filesystem: "NTFS", total_bytes: 64_000_000_000, free_bytes: 12_000_000_000, kind: "external", selectable: true, reason: null, place: folder }]; await page.route("**/api/backup/drives", (route) => route.fulfill({ json: drives })); await open(page, chosen); const place = panel(page).getByRole("group", { name: "置き場" }); const first = place.locator("label").first(); await expect(first).toContainText("E:（NTFS・空き 12 GB / 64 GB・外付け）"); await expect(first).toContainText(folder); await expect(first.locator("input")).toBeChecked(); await expect(place.locator('input[value="default"]')).not.toBeChecked(); await expect(place.locator('input[value="C:"]')).not.toBeChecked(); drives = [c]; await page.reload(); await expect(panel(page)).toBeVisible({ timeout: 30_000 }); const unplugged = panel(page).getByRole("group", { name: "置き場" }).locator("label").first(); await expect(unplugged).toHaveText(folder); await expect(unplugged.locator("input")).toBeChecked(); await expect(panel(page).getByRole("group", { name: "置き場" }).locator('input[value="default"]')).not.toBeChecked(); });
// D13: 並びは保存した置き場で決まり、別の行を選んでも動かず、保存した場所の行は残って選び直せる（review/code.md R42）
test("置き場を選んでも並びが変わらない", async ({ page }) => { const folder = "E:\\keep\\ashiato-backups\\sets"; const chosen = { ...settings, local: { ...settings.local, place: folder } }; const c = { name: "C:", filesystem: "NTFS", total_bytes: 100_000_000_000, free_bytes: 50_000_000_000, kind: "fixed", selectable: true, reason: "same_drive", place: null }; const f = { name: "F:", filesystem: "NTFS", total_bytes: 32_000_000_000, free_bytes: 8_000_000_000, kind: "external", selectable: true, reason: null, place: null }; let drives: unknown[] = [c, { name: "E:", filesystem: "NTFS", total_bytes: 64_000_000_000, free_bytes: 12_000_000_000, kind: "external", selectable: true, reason: null, place: folder }, f]; await page.route("**/api/backup/drives", (route) => route.fulfill({ json: drives })); const order = async (): Promise<string[]> => panel(page).getByRole("group", { name: "置き場" }).locator("input").evaluateAll((inputs) => inputs.map((input) => (input as HTMLInputElement).value)); const checkedValue = async (): Promise<string[]> => panel(page).getByRole("group", { name: "置き場" }).locator("input:checked").evaluateAll((inputs) => inputs.map((input) => (input as HTMLInputElement).value));
  await open(page, chosen); const place = panel(page).getByRole("group", { name: "置き場" }); await expect(place.locator("input")).toHaveCount(4); const before = await order(); expect(before).toEqual(["E:", "default", "C:", "F:"]); await place.locator('input[value="F:"]').check(); expect(await order()).toEqual(before); expect(await checkedValue()).toEqual(["F:"]); await page.keyboard.press("ArrowUp"); expect(await order()).toEqual(before); expect(await checkedValue()).toEqual(["C:"]); await place.locator('input[value="E:"]').check(); expect(await checkedValue()).toEqual(["E:"]); await expect(place.locator("label").first()).toContainText(folder);
  const request = page.waitForRequest((r) => r.url().includes("/backup/settings/local") && r.method() === "PUT"); await page.route("**/api/backup/settings/local", (route) => route.fulfill({ status: 200, json: {} })); await panel(page).getByRole("button", { name: "保存", exact: true }).click(); expect(JSON.parse((await request).postData() ?? "{}")).toMatchObject({ place: folder });
  drives = [c, f]; await page.reload(); await expect(panel(page)).toBeVisible({ timeout: 30_000 }); await expect(place.locator("input")).toHaveCount(4); expect(await order()).toEqual([folder, "default", "C:", "F:"]); await place.locator('input[value="default"]').check(); expect(await order()).toEqual([folder, "default", "C:", "F:"]); expect(await checkedValue()).toEqual(["default"]); await place.locator("input").first().check(); expect(await checkedValue()).toEqual([folder]); });
// Scenario: 鍵が無ければ、拠点外は設定されていないと出て、鍵を作る命令が出る
test("鍵がない場合の案内", async ({ page }) => { const noKey = { ...settings, offsite: { ...settings.offsite, enabled: false, key_fingerprint: null, password_set: false, url: null } }; await open(page, noKey); const p = panel(page); await p.getByRole("tab", { name: "拠点外" }).click(); await expect(p.getByText("拠点外へ送るには、PC で ashiato-setup.exe offsite-key new を走らせて暗号化の鍵を作ってください。")).toBeVisible(); await expect(p.getByText("設定されていません")).toBeVisible(); });
// Scenario: 暗号化を入れたまま鍵を失っても、画面から暗号化を切れる
test("暗号化の操作を表示する", async ({ page }) => { const keyPresent = { ...settings, local: { ...settings.local, encrypt: true }, offsite: { ...settings.offsite, key_fingerprint: "ab12cd34" } }; await open(page, keyPresent); const encryption = panel(page).getByLabel("暗号化"); await expect(encryption).toBeVisible(); await expect(encryption).toHaveAttribute("type", "checkbox"); await expect(encryption).toBeChecked(); await measure24(encryption.locator(".."), "暗号化"); await encryption.uncheck(); await expect(encryption).not.toBeChecked(); });
// Scenario: 鍵があれば指紋だけが出て、鍵そのものは出ない
test("鍵の指紋だけを表示する", async ({ page }) => { const keyPresent = { ...settings, offsite: { ...settings.offsite, key_fingerprint: "ab12cd34" } }; await open(page, keyPresent); const p = panel(page); await p.getByRole("tab", { name: "拠点外" }).click(); await expect(p.getByTestId("backup-offsite-controls")).toBeVisible(); await expect(p.getByText("暗号化の鍵の指紋: ab12cd34")).toBeVisible(); await expect(p.getByText("拠点外へ送るには、PC で ashiato-setup.exe offsite-key new を走らせて暗号化の鍵を作ってください。")).toHaveCount(0); });
// Scenario: 保存した rest-server のパスワードは、入力に戻らず、保存済みと出る
test("送り先の秘密入力の属性", async ({ page }) => {
  // WHEN のとおり URL とパスワードを入れ、ログインのパスワードを入れて保存する。保存の前はパスワードが無い（password_set: false）
  // サーバで、保存が通ると password_set: true を返す。入力が空に戻ることと「保存済み」を、保存の後で観る（review/code.md R2）
  let saved = false; const puts: Record<string, unknown>[] = [];
  await page.route("**/api/backup/settings", (route) => route.fulfill({ json: { ...settings, offsite: { ...settings.offsite, url: null, password_set: saved } } }));
  await page.route("**/api/backup/settings/offsite", async (route) => { puts.push(JSON.parse(route.request().postData() ?? "{}") as Record<string, unknown>); saved = true; await route.fulfill({ status: 200, json: {} }); });
  await open(page); const p = panel(page); await p.getByRole("tab", { name: "拠点外" }).click();
  const input = p.getByLabel("rest-server のパスワード"); await expect(input).toHaveAttribute("type", "password"); await expect(input).toHaveAttribute("autocomplete", "off"); await expect(input).not.toHaveAttribute("name");
  await expect(p.getByText("保存済み（変えるときだけ入れる）")).toHaveCount(0);
  await p.getByLabel("保管先の URL").fill("rest:https://backup.example/repo"); await input.fill("rest-secret"); await expect(input).toHaveValue("rest-secret");
  await p.getByRole("button", { name: "保存", exact: true }).click();
  const confirm = p.getByTestId("backup-password-confirm"); await expect(confirm).toBeVisible();
  // 同じ形の中にログインの名前の欄は無い: 聞く欄はパスワードの 1 つだけで、節の中に名前を入れる欄も無い
  await expect(confirm.locator("input")).toHaveCount(1); await expect(confirm.locator("input")).toHaveAttribute("type", "password");
  await expect(p.locator('input[autocomplete="username"], input[type="email"]')).toHaveCount(0);
  await p.getByLabel("ログインのパスワード").fill(webPassword()); await confirm.getByRole("button", { name: "保存", exact: true }).click();
  await expect(p.getByText("保存しました。次の回から効きます")).toBeVisible();
  expect(puts).toHaveLength(1); expect(puts[0]).toMatchObject({ url: "rest:https://backup.example/repo", password: "rest-secret", login_password: webPassword() });
  await expect(input).toHaveValue(""); await expect(input).toHaveAttribute("type", "password"); await expect(input).toHaveAttribute("autocomplete", "off");
  await expect(p.getByText("保存済み（変えるときだけ入れる）")).toBeVisible();
});
// Scenario: 拠点内だけを切っていると、拠点外の行にそう出る
test("拠点外タブを表示する", async ({ page }) => { const localOff = { ...settings, local: { ...settings.local, enabled: false, off_since: "2026-12-10T00:00:00Z" } }; await open(page, localOff); const p = panel(page); await p.getByRole("tab", { name: "拠点外" }).click(); await expect(p.getByTestId("backup-status-offsite")).toContainText("拠点外: 拠点内を切っているので、送る新しい写しがありません"); await expect(p.getByTestId("backup-offsite-controls")).toBeVisible(); });
// Scenario: 今すぐ取るを押すと求めが 1 回送られ、待つ間はボタンが押せない
test("今すぐ取るのボタン", async ({ page }) => { await open(page, settings); let release!: () => void; let calls = 0; const held = new Promise<void>((resolve) => { release = resolve; }); await page.route("**/api/backup/take-now", async (route) => { calls += 1; await held; await route.fulfill({ status: 409, json: { error: "busy" } }); }); const p = panel(page); const button = p.getByRole("button", { name: "今すぐ取る" }); const send = p.getByRole("button", { name: "今すぐ送る" }); await p.getByRole("tab", { name: "拠点外" }).click(); await expect(send).toBeEnabled(); await p.getByRole("tab", { name: "拠点内" }).click(); await measure24(button, "今すぐ取る"); const request = page.waitForRequest((r) => r.url().includes("/backup/take-now") && r.method() === "POST"); await button.click(); const sent = await request; expect(sent.headers()["content-type"]).toContain("application/json"); expect(sent.postData()).toBe("{}"); await expect(button).toBeDisabled(); await button.click({ force: true }); await p.getByRole("tab", { name: "拠点外" }).click(); await expect(send).toBeDisabled(); await p.getByRole("tab", { name: "拠点内" }).click(); await expect(button).toBeDisabled(); await page.waitForTimeout(100); expect(calls).toBe(1); release(); await expect(button).not.toBeDisabled(); await expect(p.getByRole("status")).toContainText("いまは別のバックアップを取っています"); });
// Scenario: 前の置き場と元の保管庫が残っていることが節に出る
test("残っている写しの表示領域", async ({ page }) => { let first = true; await page.route("**/api/backup/settings", async (route) => { const response = await route.fetch(); const body = await response.json() as { retained?: unknown[] }; if (first) { first = false; body.retained = [{ place: "E:\\ashiato-backups\\sets", repository: "" }, { place: "", repository: "rest:https://old.example/repo" }]; } else { body.retained = []; } await route.fulfill({ response, json: body }); }); await open(page); const p = panel(page); await expect(p.getByText("前の置き場 E:\\ashiato-backups\\sets に組が残っています。要らなければ手で消してください")).toBeVisible(); const retained = p.getByText("元の保管庫 rest:https://old.example/repo が残っています。要らなければ機器で手で消してください"); await expect(retained).toHaveCount(1); await expect(retained).toBeVisible(); const request = page.waitForRequest((r) => r.method() === "DELETE" && r.url().includes("/backup/leftovers/repos/1")); await p.getByRole("button", { name: "片付けた" }).click(); await request; await expect(p.getByText(/前の置き場|元の保管庫/)).toHaveCount(0); });
// Scenario: 携帯の幅でもバックアップの節は横にスクロールせず、押せる所は 24 px 以上
test("360px幅で横スクロールしない", async ({ page }) => { await page.setViewportSize({ width: 360, height: 800 }); await open(page); const p = panel(page); await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBe(0); await p.getByRole("tab", { name: "拠点外" }).click(); await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBe(0); for (const button of await p.getByRole("button").all()) await measure24(button, "バックアップのボタン"); });
// Scenario: キーボードだけでタブを移り、保存できる
test("タブと保存はキーボードで操作できる", async ({ page }) => { await open(page, settings); const p = panel(page); const offsite = p.getByRole("tab", { name: "拠点外" }); await offsite.focus(); await page.keyboard.press("Enter"); await expect(offsite).toHaveAttribute("aria-selected", "true"); await page.keyboard.press("Tab"); await expect(p.getByLabel("拠点外へのバックアップを入れる")).toBeFocused(); await page.keyboard.press("Tab"); await expect(p.getByLabel("保管先の URL")).toBeFocused(); await measure24(p.getByRole("button", { name: "保存", exact: true }), "保存"); const request = page.waitForRequest((r) => r.url().includes("/backup/settings/offsite") && r.method() === "PUT"); await p.getByRole("button", { name: "保存", exact: true }).press("Enter"); const sent = await request; expect(JSON.parse(sent.postData() ?? "{}")).toMatchObject({ enabled: true, url: settings.offsite.url }); });
// Scenario: 拠点内を切ると、どの頁の帯にも切っていることが出る
test("サーバの異常帯の表示場所", async ({ page }) => { await answerAlerts(page, [{ alert_id: 1, domain: "backup", kind: "backup_off", last_success_at: "2026-12-10T00:00:00Z" }]); for (const route of ["/#/day", "/#/coverage"]) { await page.goto(route); const band = page.getByTestId("server-alert-band"); const heading = page.locator("h1"); await expect(band).toContainText("拠点内のバックアップを切っています（12/10 09:00 から取っていません。設定のバックアップで入れ直せます）"); await expect(band.locator("div")).toHaveCount(1); const b = await band.boundingBox(); const h = await heading.boundingBox(); expect(b).not.toBeNull(); expect(h).not.toBeNull(); expect(b!.y + b!.height).toBeLessThanOrEqual(h!.y); } });
// Scenario: 拠点内だけを切っていると、帯に拠点外へ送る写しが無いことも出る
test("バックアップ節は異常帯と同じ画面にある", async ({ page }) => { await answerAlerts(page, [{ alert_id: 1, domain: "backup", kind: "backup_off", last_success_at: "2026-12-10T00:00:00Z" }, { alert_id: 2, domain: "offsite", kind: "offsite_no_source", last_success_at: "2026-12-10T00:00:00Z" }]); await page.goto("/#/day"); const band = page.getByTestId("server-alert-band"); await expect(band).toContainText("拠点内のバックアップを切っています（12/10 09:00 から取っていません。設定のバックアップで入れ直せます）"); await expect(band).toContainText("拠点外へ送る新しい写しがありません（拠点内のバックアップを 12/10 09:00 から切っているので、拠点外へ送る写しが増えません）"); await expect(band.locator("div")).toHaveCount(2); });
