// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Locator, type Page } from "@playwright/test";

/**
 * 録画専用・後半（人間が後から動画で見る）。CH37「異常終了の後の PC の収集アプリの起動を断らない」。
 * 前半（`ch37-desktop.ps1`）は Windows Sandbox の中で、収集アプリを手で起動 → フォルダ「CH37 落ちる前」→ 収集のプロセスを強制終了 →
 * すぐに起動し直す → フォルダ「CH37 起こし直した後」→ `stop` まで通し、積んだ記録を `tools/record-env.sh after-windows` がサーバへ送った。
 * ここでは、落ちる前と起こし直した後の両方の記録が今日の 1 日の画面に PC の記録として出ている（起こし直した後も記録が作られている）ところを見せる。
 *
 * 滞在は after-windows が前半の時間に置いた位置から作られる。1 日の画面は PC の記録を滞在の中に出すため。
 */
declare const process: { env: Record<string, string | undefined> };

const HOLD = Number(process.env.REC_HOLD_MS ?? 1200);
const TITLES = ["CH37 落ちる前", "CH37 起こし直した後"];

async function hold(page: Page, times = 1): Promise<void> {
  await page.waitForTimeout(HOLD * times);
}

/** 題名の行を出す。畳んだ束は 1 度に 1 つしか開かない作りなので、見えなければ束を 1 つずつ開いて探す。 */
async function reveal(stay: Locator, title: string): Promise<Locator> {
  const row = stay.getByTestId("stay-detail").getByText(title).first();
  if (await row.isVisible()) return row;
  const folds = stay.getByTestId("records").getByRole("button");
  const n = await folds.count();
  for (let i = 0; i < n; i++) {
    if ((await folds.nth(i).getAttribute("aria-expanded")) !== "true") await folds.nth(i).click();
    if (await row.isVisible()) return row;
  }
  return row;
}

test("CH37 録画: 落ちる前と起こし直した後の PC の記録が、1 日の画面に並ぶ", async ({ page }) => {
  test.setTimeout(120_000);

  await test.step("1. 今日の 1 日の画面を開く", async () => {
    await page.goto("/");
    await page.reload();
    await expect(page.getByTestId("day-loading")).toBeHidden({ timeout: 15_000 });
    await expect(page.getByTestId("day-error")).toHaveCount(0);
    await expect(page.getByTestId("day-view")).toBeVisible();
    await hold(page, 2);
  });

  const stay = page.getByTestId("row-stay").last();

  await test.step("2. 前半の時間の滞在を開く", async () => {
    await expect(page.getByTestId("row-stay")).not.toHaveCount(0, { timeout: 15_000 });
    await stay.scrollIntoViewIfNeeded();
    await stay.getByRole("button", { expanded: false }).first().click();
    await expect(stay.getByTestId("stay-detail")).toBeVisible();
    await expect(stay.getByText("記録を読み込み中…")).toHaveCount(0);
    await hold(page, 2);
  });

  await test.step("3. 落ちる前のフォルダと、起こし直した後のフォルダが、どちらも PC の記録として出ている", async () => {
    for (const title of TITLES) {
      const row = await reveal(stay, title);
      await expect(row, `「${title}」の記録が無い`).toBeVisible();
      await row.scrollIntoViewIfNeeded();
      await hold(page, 2);
    }
    await expect(stay.getByTestId("stay-detail").getByText(/^PC/).first()).toBeVisible();
    await hold(page, 2);
  });
});
