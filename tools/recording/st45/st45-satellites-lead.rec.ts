// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test } from "@playwright/test";

/**
 * 録画専用（人間が後から動画で見る）。ST45 が画面で変えたのは、設定の「衛星と資格情報」の節の頭の文だけ（design D10）:
 * 「今は読み書きできない」「承認しても渡らない」から、「承認した種類は衛星が読める・読ませた記録は取り戻せない・書くことはまだできない」へ。
 * アサーションは web/e2e/st38-approvals.spec.ts の Scenario 9.1 の写し。衛星が記録を読む口（GET /satellite/v1/records）は画面を持たない
 * （deep Q2: 台帳は書き出しに入れ、画面は後の Story）ので、録画では撮らない（crates/server の st45_*_tests が見る）。
 */
declare const process: { env: Record<string, string | undefined> };

const HOLD = Number(process.env.REC_HOLD_MS ?? 1200);

test("ST45 録画: 設定の衛星の節の頭に、承認した種類は衛星が読めて書き込みはまだできない旨が出る", async ({ page }) => {
  test.setTimeout(120_000);
  await test.step("1. 設定を開き、「衛星と資格情報」の節の頭の文を見る", async () => {
    await page.goto("/#/settings");
    await page.reload();
    await expect(page.getByTestId("settings-view")).toBeVisible();
    const section = page.getByTestId("satellites-section");
    await section.scrollIntoViewIfNeeded();
    await expect(section.getByRole("heading", { level: 2, name: "衛星と資格情報" })).toBeVisible();
    const lead = page.getByTestId("satellites-lead");
    await expect(lead).toContainText("衛星は承認した種類の記録を読めます。読ませた記録は取り戻せません。記録を書くことは、まだできません。");
    await expect(lead).not.toContainText("渡りません");
    await expect(lead).not.toContainText("承認しても");
    await lead.scrollIntoViewIfNeeded();
    await page.waitForTimeout(HOLD * 3);
  });
});
