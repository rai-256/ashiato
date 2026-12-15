// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

/**
 * 録画専用（人間が後から動画で見る）。CH30 の稼働状況の「原本の置き場」の欄を 1 本の流れで撮る:
 * ドライブの空きと残り日数 → ソースごとの原本の量と欠け → 見積もりの印 → 断っている間 → 1 GiB を超えて送れない動画
 * → レベルが ok でなければ手順の文書 → 口が落ちても格子は出る。
 *
 * 録画の環境のサーバではドライブの空きもレベルも決められないので、`GET /api/media/storage` の答えだけを差し替える
 * （web/e2e/ch30-media-storage.spec.ts と同じ形。ほかの API は本物のサーバが答える）。既存 e2e の相対 import は
 * 録画の写し先では使えないので、応答の形はここに写す。アサーションは同じ spec の写しで、足したのは見るための停止（HOLD）だけ。
 */
declare const process: { env: Record<string, string | undefined> };

const HOLD = Number(process.env.REC_HOLD_MS ?? 1200);
const GIB = 1024 ** 3;

type Body = Record<string, unknown>;

function body(patch: Body = {}): Body {
  return {
    drives: [
      {
        name: "D:",
        roles: ["original", "backup"],
        total_bytes: 1000 * GIB,
        free_bytes: 400 * GIB,
        lines: [
          { kind: "original", bytes: 50 * GIB, days_left: 210 },
          { kind: "backup", bytes: 80 * GIB, days_left: 150 },
        ],
        daily_bytes: 1.5 * GIB,
        estimated: false,
        yearly_bytes: 100 * GIB,
      },
    ],
    yearly_guide_bytes: 100 * GIB,
    level: "ok",
    refusing: null,
    too_large_videos: { count: 0, items: [] },
    sources: [
      {
        logical_source: "c01-photo",
        records: 12,
        record_bytes: 3 * GIB,
        originals_stored: { count: 10, bytes: 3 * GIB },
        originals_waiting: 2,
        missing: [],
      },
      {
        logical_source: "c01-video",
        records: 5,
        record_bytes: 8 * GIB,
        originals_stored: { count: 2, bytes: 1.5 * GIB },
        originals_waiting: 1,
        missing: [
          { reason: "too_large", count: 2 },
          { reason: "vanished", count: 3 },
        ],
      },
    ],
    ...patch,
  };
}

test("CH30 録画: 稼働状況の原本の置き場の欄", async ({ page }) => {
  let current: Body | number = body();
  await page.route("**/api/media/storage**", (route) =>
    typeof current === "number"
      ? route.fulfill({ status: current, body: "x" })
      : route.fulfill({ json: current }),
  );
  const panel = page.getByTestId("media-storage");

  await test.step("1. ドライブの空きと、しきい値までの残り日数が出る", async () => {
    await page.goto("/#/coverage");
    await expect(panel).toBeVisible();
    await panel.scrollIntoViewIfNeeded();
    await expect(panel.getByTestId("storage-drive-D:")).toContainText("空き 400.0 GB / 1000.0 GB");
    await expect(panel.getByTestId("storage-line-D:-original")).toContainText("50.0 GB まであと 210 日");
    await expect(panel.getByTestId("storage-line-D:-backup")).toContainText("80.0 GB まであと 150 日");
    await expect(panel.getByTestId("storage-level")).toHaveText("空きに余裕があります");
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("2. 写真と動画の原本の量・待ち・欠けの理由がソースごとに出る", async () => {
    await expect(page.getByTestId("storage-source-c01-photo")).toBeVisible();
    const missing = page.getByTestId("storage-missing-c01-video");
    await expect(missing).toContainText("大きすぎた 2 件");
    await expect(missing).toContainText("端末から消えた 3 件");
    await missing.scrollIntoViewIfNeeded();
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("3. 30 日ぶん無いときは残り日数に見積もりの印が付く", async () => {
    const b = body();
    (b.drives as { estimated: boolean }[])[0]!.estimated = true;
    current = b;
    await page.reload();
    await expect(panel.getByTestId("storage-line-D:-original")).toContainText("あと 210 日（見積もり）");
    await expect(panel.getByTestId("storage-estimated-D:")).toBeVisible();
    await panel.scrollIntoViewIfNeeded();
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("4. 断っている間は、断っていることと携帯に残ることが出る", async () => {
    current = body({ level: "refusing", refusing: { since: "2026-12-01T03:04:00Z", count: 7 } });
    await page.reload();
    const refusing = page.getByTestId("storage-refusing");
    await expect(refusing).toContainText("2026-12-01 12:04 から原本の受け取りを断っています");
    await expect(refusing).toContainText("断った回数 7 回");
    await expect(refusing).toContainText("携帯に残り");
    await refusing.scrollIntoViewIfNeeded();
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("5. 1 GiB を超えて送れない動画が一覧に出る", async () => {
    current = body({
      too_large_videos: {
        count: 2,
        items: [
          { captured_at: "2026-12-01T03:04:00Z", size_bytes: 2 * GIB, duration_ms: 125000 },
          { captured_at: null, size_bytes: null, duration_ms: null },
        ],
      },
    });
    await page.reload();
    const box = page.getByTestId("storage-too-large");
    await expect(box).toContainText("1 GiB を超えて送れない動画 2 件");
    const items = box.getByTestId("storage-too-large-item");
    await expect(items).toHaveCount(2);
    await expect(items.nth(0)).toHaveText("2026-12-01 12:04 撮影 / 2.0 GB / 2 分 5 秒");
    await box.scrollIntoViewIfNeeded();
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("6. レベルが ok でなければ手順の文書の名前が出る", async () => {
    current = body({ level: "soon" });
    await page.reload();
    await expect(page.getByTestId("storage-procedure")).toContainText("docs/storage.md");
    await page.getByTestId("storage-procedure").scrollIntoViewIfNeeded();
    await page.waitForTimeout(HOLD * 2);
  });

  await test.step("7. 口が落ちても読み出せなかったと出て、格子は出る", async () => {
    current = 500;
    await page.reload();
    await expect(page.getByTestId("media-storage-failed")).toBeVisible();
    await expect(page.locator("[data-role=grid]").first()).toBeVisible();
    await page.waitForTimeout(HOLD * 2);
  });
});
