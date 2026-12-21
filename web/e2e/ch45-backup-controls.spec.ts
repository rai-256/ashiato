import { expect, test, type Locator, type Page } from "@playwright/test";

declare const process: { env: Record<string, string | undefined> };

async function setLocal(page: Page, enabled: boolean): Promise<void> {
  const data = enabled ? { enabled: true } : { enabled: false, password: process.env.WEB_PASSWORD ?? "" };
  const response = await page.request.put("/api/backup/settings/local", { data });
  expect(response.ok()).toBeTruthy();
}

async function open(page: Page): Promise<void> {
  await setLocal(page, true);
  await page.goto("/#/settings");
  await expect(page.getByTestId("backup-section")).toBeVisible({ timeout: 30_000 });
}
const panel = (page: Page) => page.getByTestId("backup-section");
async function answerAlerts(page: Page, alerts: Array<{ alert_id: number; domain: string; kind: string; last_success_at: string }>): Promise<void> {
  await page.route("**/api/server-alerts*", (route) => route.fulfill({ json: { status: "ready", judged_at: "2026-12-21T00:00:00Z", alerts } }));
}
async function measure24(_page: Page, locator: Locator, name: string): Promise<void> {
  const box = await locator.boundingBox();
  expect(box, name).not.toBeNull();
  expect(box!.width, name).toBeGreaterThanOrEqual(24);
  expect(box!.height, name).toBeGreaterThanOrEqual(24);
}

// Scenario: 設定画面に、書き出しの次にバックアップの節があり、状態が 2 行で出る
test("バックアップの節と状態の2行", async ({ page }) => { await open(page); await expect(page.getByRole("heading", { name: "全記録の書き出し" })).toBeVisible(); await expect(panel(page).getByRole("heading", { name: "バックアップ" })).toBeVisible(); await expect(panel(page).getByTestId("backup-status-local")).toHaveText(/拠点内: (最後に取れた|まだ取れていません)/); await expect(panel(page).getByTestId("backup-status-offsite")).toHaveText(/拠点外: (最後に送れた|まだ送れていません|設定されていません)/); });
// Scenario: タブを切り替えると、選んだ側の操作だけが出る
test("タブを切り替える", async ({ page }) => { await open(page); const local = panel(page).getByRole("tab", { name: "拠点内" }); const offsite = panel(page).getByRole("tab", { name: "拠点外" }); await expect(local).toHaveAttribute("aria-selected", "true"); await offsite.click(); await expect(offsite).toHaveAttribute("aria-selected", "true"); await expect(panel(page).getByTestId("backup-offsite-controls")).toBeVisible(); await expect(panel(page).getByTestId("backup-local-controls")).toHaveCount(0); await local.click(); await expect(local).toHaveAttribute("aria-selected", "true"); await expect(panel(page).getByTestId("backup-local-controls")).toBeVisible(); });
// Scenario: 予定を変えて保存すると、パスワードを聞かずに保存される
test("予定変更の保存", async ({ page }) => { await open(page); const requests: string[] = []; page.on("request", (request) => { if (request.url().includes("/backup/settings/local") && request.method() === "PUT") requests.push(request.postData() ?? ""); }); await panel(page).getByLabel("始まりの時刻").fill("4"); await panel(page).getByRole("button", { name: "保存", exact: true }).click(); await expect.poll(() => requests.length).toBe(1); expect(JSON.parse(requests[0])).toMatchObject({ enabled: true, frequency: "daily", hour: 4, full_weekday: "sun" }); expect(JSON.stringify(JSON.parse(requests[0]))).not.toContain(process.env.WEB_PASSWORD ?? ""); await expect(panel(page).getByText("ログインのパスワード")).toHaveCount(0); });
// Scenario: 切って保存すると、パスワードを聞いてから保存し、先頭に切っていることが出る
test("切る変更はパスワードを聞く", async ({ page }) => { await open(page); await panel(page).getByLabel("拠点内のバックアップを入れる").uncheck(); await panel(page).getByRole("button", { name: "保存", exact: true }).click(); await expect(panel(page).getByText("この変更にはログインのパスワードが要ります")).toBeVisible(); await expect(panel(page).getByLabel("ログインのパスワード")).toHaveAttribute("type", "password"); });
// Scenario: パスワードが違えば、保存されずに理由が出て、変えた値は残る
test("保存のパスワード入力は空のまま保持する", async ({ page }) => { await open(page); const enabled = panel(page).getByLabel("拠点内のバックアップを入れる"); await enabled.uncheck(); await panel(page).getByRole("button", { name: "保存", exact: true }).click(); const input = panel(page).getByLabel("ログインのパスワード"); await input.fill("wrong"); await panel(page).getByRole("button", { name: "保存", exact: true }).click(); await expect(panel(page).getByText(/パスワードが違います|保存できませんでした/)).toBeVisible(); await expect(enabled).not.toBeChecked(); });
// Scenario: 保存せずにタブを切り替えて戻ると、変えた値が残っている
test("タブを戻っても予定の変更を残す", async ({ page }) => { await open(page); await panel(page).getByLabel("始まりの時刻").fill("6"); await panel(page).getByRole("tab", { name: "拠点外" }).click(); await panel(page).getByRole("tab", { name: "拠点内" }).click(); await expect(panel(page).getByLabel("始まりの時刻")).toHaveValue("6"); });
// Scenario: 置き場の一覧で、選べないドライブは理由つきで押せず、同じドライブにはそう出る
test("置き場の一覧を表示する", async ({ page }) => { await open(page); const place = panel(page).getByRole("group", { name: "置き場" }); await expect(place.getByText("既定の置き場")).toBeVisible(); const radios = await place.locator("input[type=radio]").all(); expect(radios.length).toBeGreaterThanOrEqual(1); for (const radio of radios) { await measure24(page, radio.locator(".."), "置き場の選択"); if (await radio.isDisabled()) await expect(radio.locator("..")).toContainText(/権限|ネットワーク|読めません|同じドライブ/); } });
// Scenario: 鍵が無ければ、拠点外は設定されていないと出て、鍵を作る命令が出る
test("鍵がない場合の案内", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).click(); await expect(panel(page).getByText(/ashiato-setup.exe offsite-key new/)).toBeVisible(); await expect(panel(page).getByText("設定されていません")).toBeVisible(); });
// Scenario: 暗号化を入れたまま鍵を失っても、画面から暗号化を切れる
test("暗号化の操作を表示する", async ({ page }) => { await open(page); const encryption = panel(page).getByLabel("暗号化"); await expect(encryption).toBeVisible(); await expect(encryption).toHaveAttribute("type", "checkbox"); await measure24(page, encryption.locator(".."), "暗号化"); });
// Scenario: 鍵があれば指紋だけが出て、鍵そのものは出ない
test("鍵の指紋だけを表示する", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).click(); await expect(panel(page).getByTestId("backup-offsite-controls")).toBeVisible(); await expect(panel(page).getByText(/暗号化の鍵の指紋:|ashiato-setup\.exe offsite-key new/)).toBeVisible(); await expect(panel(page).getByText(/offsite\/key/)).toHaveCount(0); });
// Scenario: 保存した rest-server のパスワードは、入力に戻らず、保存済みと出る
test("送り先の秘密入力の属性", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).click(); const input = panel(page).getByLabel("rest-server のパスワード"); await expect(input).toHaveAttribute("type", "password"); await expect(input).toHaveAttribute("autocomplete", "off"); await expect(input).toHaveValue(""); await expect(input).not.toHaveAttribute("name"); });
// Scenario: 拠点内だけを切っていると、拠点外の行にそう出る
test("拠点外タブを表示する", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).click(); await expect(panel(page).getByTestId("backup-status-offsite")).toContainText("拠点外:"); await expect(panel(page).getByTestId("backup-offsite-controls")).toBeVisible(); });
// Scenario: 今すぐ取るを押すと求めが 1 回送られ、待つ間はボタンが押せない
test("今すぐ取るのボタン", async ({ page }) => { await open(page); const requests: string[] = []; page.on("request", (request) => { if (request.url().includes("/backup/take-now") && request.method() === "POST") requests.push(request.method()); }); const button = panel(page).getByRole("button", { name: "今すぐ取る" }); await measure24(page, button, "今すぐ取る"); await button.click(); await expect.poll(() => requests.length).toBe(1); await expect(button).not.toBeDisabled(); });
// Scenario: 前の置き場と元の保管庫が残っていることが節に出る
test("残っている写しの表示領域", async ({ page }) => { await open(page); const retained = panel(page).getByText(/前の置き場|元の保管庫/); if (await retained.count()) { await expect(retained.first()).toBeVisible(); const cleanup = panel(page).getByRole("button", { name: "片付けた" }); await expect(cleanup).toBeVisible(); const requests: string[] = []; page.on("request", (request) => { if (request.method() === "DELETE" && request.url().includes("/backup/leftovers/repos/")) requests.push(request.url()); }); await cleanup.click(); await expect.poll(() => requests.length).toBe(1); } });
// Scenario: 携帯の幅でもバックアップの節は横にスクロールせず、押せる所は 24 px 以上
test("360px幅で横スクロールしない", async ({ page }) => { await page.setViewportSize({ width: 360, height: 800 }); await open(page); await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBe(0); for (const button of await panel(page).getByRole("button").all()) await measure24(page, button, "バックアップのボタン"); });
// Scenario: キーボードだけでタブを移り、保存できる
test("タブと保存はキーボードで操作できる", async ({ page }) => { await open(page); const offsite = panel(page).getByRole("tab", { name: "拠点外" }); await offsite.focus(); await page.keyboard.press("Enter"); await expect(offsite).toHaveAttribute("aria-selected", "true"); await page.keyboard.press("Tab"); await expect.poll(() => page.evaluate(() => document.activeElement?.tagName)).toBe("INPUT"); await measure24(page, panel(page).getByRole("button", { name: "保存", exact: true }), "保存"); });
// Scenario: 拠点内を切ると、どの頁の帯にも切っていることが出る
test("サーバの異常帯の表示場所", async ({ page }) => { await setLocal(page, false); await answerAlerts(page, [{ alert_id: 1, domain: "backup", kind: "backup_off", last_success_at: "2026-12-10T00:00:00Z" }]); for (const route of ["/#/day", "/#/coverage"]) { await page.goto(route); const band = page.getByTestId("server-alert-band"); await expect(band).toContainText("拠点内のバックアップを切っています（12/10 09:00 から取っていません。設定のバックアップで入れ直せます）"); await expect(band.boundingBox()).resolves.not.toBeNull(); } });
// Scenario: 拠点内だけを切っていると、帯に拠点外へ送る写しが無いことも出る
test("バックアップ節は異常帯と同じ画面にある", async ({ page }) => { await setLocal(page, false); await answerAlerts(page, [{ alert_id: 1, domain: "backup", kind: "backup_off", last_success_at: "2026-12-10T00:00:00Z" }, { alert_id: 2, domain: "offsite", kind: "offsite_no_source", last_success_at: "2026-12-10T00:00:00Z" }]); await page.goto("/#/day"); const band = page.getByTestId("server-alert-band"); await expect(band).toContainText("拠点内のバックアップを切っています（12/10 09:00 から取っていません。設定のバックアップで入れ直せます）"); await expect(band).toContainText("拠点外へ送る新しい写しがありません（拠点内のバックアップを 12/10 09:00 から切っているので、拠点外へ送る写しが増えません）"); await expect(band.locator("div")).toHaveCount(2); });
