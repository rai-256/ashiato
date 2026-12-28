// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

/** 原本の確かめ（#611）の欄と帯。結果の決め方は Rust の試験が固定するので、応答を差し替える。 */

const found = {
  last_completed_at: "2026-12-12T18:20:00Z",
  checked: 1234,
  place_unreadable_since: null,
  mismatch_count: 201,
  mismatches: [
    { problem: "missing", logical_source: "c01-photo", captured_at: "2026-12-01T03:04:05Z", hidden: false, paths: ["2026/12/20261201-120405_a.jpg", "2026/12/20261201-120405_b.jpg"], found_at: "2026-12-12T18:20:00Z" },
    { problem: "changed", logical_source: "c01-video", captured_at: "2026-12-02T03:04:05Z", hidden: false, paths: ["2026/12/20261202-120405_v.mp4"], found_at: "2026-12-12T18:20:00Z" },
  ],
};

async function open(page: Page, respond: unknown, status = 200): Promise<void> {
  await page.route("**/api/media/originals-check**", (route) => route.fulfill({ status, json: respond }));
  await page.goto("/#/coverage");
}

// Scenario: 稼働状況の画面に、食い違いの一覧と戻し方が出る
test("食い違いの件数と、どのファイルかが出る", async ({ page }) => {
  await open(page, found);
  const panel = page.getByTestId("originals-check");
  await expect(panel).toContainText("最後に確かめ終えた時刻 2026-12-13 03:20（原本 1234 件）");
  await expect(panel).toContainText("食い違い 201 件");
  await expect(panel.getByTestId("originals-check-item")).toHaveText([
    /写真・.*・2026\/12\/20261201-120405_a\.jpg か 2026\/12\/20261201-120405_b\.jpg: ありません/,
    /動画・.*・2026\/12\/20261202-120405_v\.mp4: 中身が変わっています/,
  ]);
  await expect(panel).toContainText("ほか 199 件");
});

// Scenario: 停止で隠した記録の原本が一覧に出る時は、隠してある物だと分かる
test("停止で隠した記録の原本には、隠してある物だと添える", async ({ page }) => {
  const [shown, other] = found.mismatches;
  await open(page, { ...found, mismatch_count: 2, mismatches: [{ ...shown, hidden: true }, other] });
  const items = page.getByTestId("originals-check").getByTestId("originals-check-item");
  await expect(items.nth(0)).toContainText("ありません（収集を止めた時間の物。記録は隠してあり、ほかの画面には出ません）");
  await expect(items.nth(1)).not.toContainText("収集を止めた時間");
});

// Scenario: 確かめ終えていない・読み出せないときは、食い違いが無いとは言わない
test("確かめ終えていない間と読み出せないときは、無事と読める文を出さない", async ({ page }) => {
  await open(page, { ...found, last_completed_at: null, checked: null, mismatch_count: 0, mismatches: [] });
  const panel = page.getByTestId("originals-check");
  await expect(panel).toContainText("まだ一度も確かめ終えていません");
  await expect(panel).not.toContainText("食い違いはありません");
  await open(page, {}, 500);
  await page.reload();
  await expect(panel).toContainText("読み出せませんでした");
  await expect(panel).not.toContainText("食い違いはありません");
});

// Scenario: 原本の食い違いがあると、どの頁でも上の帯に出る
test("帯に原本の食い違いが出る", async ({ page }) => {
  await page.route("**/api/server-alerts", (route) =>
    route.fulfill({
      json: {
        status: "ready",
        judged_at: "2026-12-13T00:00:00Z",
        alerts: [{ alert_id: 1, domain: "originals", kind: "originals_mismatch", since: "2026-12-12T18:20:00Z", last_success_at: "2026-12-12T18:20:00Z" }],
      },
    }),
  );
  await page.goto("/");
  await expect(page.getByTestId("server-alert-band")).toContainText("写真か動画の原本が、置いた場所に見つからないか、変わっています");
});
