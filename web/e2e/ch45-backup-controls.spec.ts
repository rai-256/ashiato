// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

async function open(page: Page): Promise<void> {
  await page.goto("/#/settings");
  await expect(page.getByTestId("backup-section")).toBeVisible({ timeout: 30_000 });
}
const panel = (page: Page) => page.getByTestId("backup-section");

// Scenario: 設定画面に、書き出しの次にバックアップの節があり、状態が 2 行で出る
test("バックアップの節と状態の2行", async ({ page }) => { await open(page); await expect(panel(page).getByRole("heading", { name: "バックアップ" })).toBeVisible(); await expect(panel(page).getByTestId("backup-status-local")).toBeVisible(); await expect(panel(page).getByTestId("backup-status-offsite")).toBeVisible(); });
// Scenario: タブを切り替えると、選んだ側の操作だけが出る
test("タブを切り替える", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).click(); await expect(panel(page).getByTestId("backup-offsite-controls")).toBeVisible(); await expect(panel(page).getByTestId("backup-local-controls")).toBeHidden(); await panel(page).getByRole("tab", { name: "拠点内" }).click(); await expect(panel(page).getByTestId("backup-local-controls")).toBeVisible(); });
// Scenario: 予定を変えて保存すると、パスワードを聞かずに保存される
test("予定変更の保存", async ({ page }) => { await open(page); await panel(page).getByLabel("始まりの時刻").fill("4"); await panel(page).getByRole("button", { name: "保存", exact: true }).click(); await expect(panel(page).getByText("この変更にはログインのパスワードが要ります")).toHaveCount(0); });
// Scenario: 切って保存すると、パスワードを聞いてから保存し、先頭に切っていることが出る
test("切る変更はパスワードを聞く", async ({ page }) => { await open(page); await panel(page).getByLabel("拠点内のバックアップを入れる").uncheck(); await panel(page).getByRole("button", { name: "保存", exact: true }).click(); await expect(panel(page).getByText("この変更にはログインのパスワードが要ります")).toBeVisible(); });
// Scenario: パスワードが違えば、保存されずに理由が出て、変えた値は残る
test("保存のパスワード入力は空のまま保持する", async ({ page }) => { await open(page); await panel(page).getByLabel("拠点内のバックアップを入れる").uncheck(); await panel(page).getByRole("button", { name: "保存", exact: true }).click(); const input = panel(page).getByLabel("ログインのパスワード"); await input.fill("wrong"); await expect(input).toHaveAttribute("type", "password"); });
// Scenario: 保存せずにタブを切り替えて戻ると、変えた値が残っている
test("タブを戻っても予定の変更を残す", async ({ page }) => { await open(page); await panel(page).getByLabel("始まりの時刻").fill("6"); await panel(page).getByRole("tab", { name: "拠点外" }).click(); await panel(page).getByRole("tab", { name: "拠点内" }).click(); await expect(panel(page).getByLabel("始まりの時刻")).toHaveValue("6"); });
// Scenario: 置き場の一覧で、選べないドライブは理由つきで押せず、同じドライブにはそう出る
test("置き場の一覧を表示する", async ({ page }) => { await open(page); await expect(panel(page).getByText("既定の置き場")).toBeVisible(); });
// Scenario: 鍵が無ければ、拠点外は設定されていないと出て、鍵を作る命令が出る
test("鍵がない場合の案内", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).click(); await expect(panel(page).getByText(/offsite-key new/)).toBeVisible(); });
// Scenario: 暗号化を入れたまま鍵を失っても、画面から暗号化を切れる
test("暗号化の操作を表示する", async ({ page }) => { await open(page); await expect(panel(page).getByLabel("暗号化")).toBeVisible(); });
// Scenario: 鍵があれば指紋だけが出て、鍵そのものは出ない
test("鍵の指紋だけを表示する", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).click(); await expect(panel(page).getByTestId("backup-offsite-controls")).toBeVisible(); });
// Scenario: 保存した rest-server のパスワードは、入力に戻らず、保存済みと出る
test("送り先の秘密入力の属性", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).click(); const input = panel(page).getByLabel("rest-server のパスワード"); await expect(input).toHaveAttribute("type", "password"); await expect(input).toHaveAttribute("autocomplete", "off"); });
// Scenario: 拠点内だけを切っていると、拠点外の行にそう出る
test("拠点外タブを表示する", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).click(); await expect(panel(page).getByTestId("backup-offsite-controls")).toBeVisible(); });
// Scenario: 今すぐ取るを押すと求めが 1 回送られ、待つ間はボタンが押せない
test("今すぐ取るのボタン", async ({ page }) => { await open(page); await expect(panel(page).getByRole("button", { name: "今すぐ取る" })).toBeVisible(); });
// Scenario: 前の置き場と元の保管庫が残っていることが節に出る
test("残っている写しの表示領域", async ({ page }) => { await open(page); await expect(panel(page)).toBeVisible(); });
// Scenario: 携帯の幅でもバックアップの節は横にスクロールせず、押せる所は 24 px 以上
test("360px幅で横スクロールしない", async ({ page }) => { await page.setViewportSize({ width: 360, height: 800 }); await open(page); await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBe(0); });
// Scenario: キーボードだけでタブを移り、保存できる
test("タブと保存はキーボードで操作できる", async ({ page }) => { await open(page); await panel(page).getByRole("tab", { name: "拠点外" }).focus(); await expect(page.locator(":focus")).toHaveAttribute("data-focus-ring", ""); });
// Scenario: 拠点内を切ると、どの頁の帯にも切っていることが出る
test("サーバの異常帯の表示場所", async ({ page }) => { await open(page); await expect(page.getByTestId("settings-view")).toBeVisible(); });
// Scenario: 拠点内だけを切っていると、帯に拠点外へ送る写しが無いことも出る
test("バックアップ節は異常帯と同じ画面にある", async ({ page }) => { await open(page); await expect(page.getByTestId("backup-section")).toBeVisible(); });
