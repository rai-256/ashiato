// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, test, type Page } from "@playwright/test";

/**
 * 稼働状況の「原本の置き場」の欄を本物のブラウザで確かめる（CH30 / Task 10）。
 * 共有の stack ではドライブの空きもレベルも決められないので、`GET /api/media/storage` の応答を差し替えて値を決める
 * （サーバの側は Rust の試験が固定する）。アサートは文字・数値・可視だけで、スクリーンショットは比べない。
 */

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

async function open(page: Page, respond: Body | number): Promise<void> {
  await page.route("**/api/media/storage**", (route) =>
    typeof respond === "number"
      ? route.fulfill({ status: respond, body: "x" })
      : route.fulfill({ json: respond }),
  );
  await page.goto("/#/coverage");
}

// Scenario: 稼働状況の画面に原本の置き場の空きと残り日数が出る
test("ドライブの空きと、しきい値までの残り日数が出る", async ({ page }) => {
  await open(page, body());
  const panel = page.getByTestId("media-storage");
  await expect(panel).toBeVisible();
  const drive = panel.getByTestId("storage-drive-D:");
  await expect(drive).toContainText("空き 400.0 GB / 1000.0 GB");
  await expect(panel.getByTestId("storage-line-D:-original")).toContainText("50.0 GB まであと 210 日");
  await expect(panel.getByTestId("storage-line-D:-backup")).toContainText("80.0 GB まであと 150 日");
  await expect(drive).toContainText("年あたりの増え方 100.0 GB（目安: 年 100.0 GB）");
  await expect(panel.getByTestId("storage-level")).toHaveText("空きに余裕があります");
});

// Scenario: 見積もりの残り日数は見積もりと示される
test("30 日ぶん無いときは残り日数に見積もりの印が付く", async ({ page }) => {
  const b = body();
  (b.drives as { estimated: boolean }[])[0]!.estimated = true;
  await open(page, b);
  const panel = page.getByTestId("media-storage");
  await expect(panel.getByTestId("storage-line-D:-original")).toContainText("あと 210 日（見積もり）");
  await expect(panel.getByTestId("storage-estimated-D:")).toBeVisible();
});

// Scenario: 原本の量がソースごとに出る
test("写真と動画の原本の量と待ちの件数がソースごとに出る", async ({ page }) => {
  // spec の GIVEN の値（写真 1,068 件・2.9 GB、動画 17 件・0.79 GB、動画の待ち 2 件）。0.79 GB は小数 1 桁で 0.8 GB（code.md R6）
  await open(
    page,
    body({
      sources: [
        { logical_source: "c01-photo", records: 1068, record_bytes: 0, originals_stored: { count: 1068, bytes: 2.9 * GIB }, originals_waiting: 0, missing: [] },
        { logical_source: "c01-video", records: 19, record_bytes: 0, originals_stored: { count: 17, bytes: 0.79 * GIB }, originals_waiting: 2, missing: [] },
      ],
    }),
  );
  await expect(page.getByTestId("storage-source-c01-photo")).toContainText("原本 1068 件 2.9 GB");
  await expect(page.getByTestId("storage-source-c01-video")).toContainText("原本 17 件 0.8 GB / 待ち 2 件");
});

// Scenario: 原本の欠けの件数が理由ごとに出る
test("欠けの件数が理由ごとに出る", async ({ page }) => {
  await open(page, body());
  const missing = page.getByTestId("storage-missing-c01-video");
  await expect(missing).toContainText("大きすぎた 2 件");
  await expect(missing).toContainText("端末から消えた 3 件");
  await expect(page.getByTestId("storage-missing-c01-photo")).toHaveCount(0);
});

// Scenario: 断っている間は、断っていることと携帯に残ることが出る
test("断っている間は、断っていることと携帯に残ることが出る", async ({ page }) => {
  await open(page, body({ level: "refusing", refusing: { since: "2026-12-01T03:04:00Z", count: 7 } }));
  const refusing = page.getByTestId("storage-refusing");
  await expect(refusing).toBeVisible();
  await expect(refusing).toContainText("2026-12-01 12:04 から原本の受け取りを断っています");
  await expect(refusing).toContainText("断った回数 7 回");
  await expect(refusing).toContainText("携帯に残り");
});

// Scenario: 1 GiB を超えて送れない動画の一覧が出る
test("1 GiB を超えて送れない動画が一覧に出る", async ({ page }) => {
  await open(
    page,
    body({
      too_large_videos: {
        count: 2,
        items: [
          { captured_at: "2026-12-01T03:04:00Z", size_bytes: 2 * GIB, duration_ms: 125000 },
          { captured_at: null, size_bytes: null, duration_ms: null },
        ],
      },
    }),
  );
  const box = page.getByTestId("storage-too-large");
  await expect(box).toContainText("1 GiB を超えて送れない動画 2 件");
  const items = box.getByTestId("storage-too-large-item");
  await expect(items).toHaveCount(2);
  await expect(items.nth(0)).toHaveText("2026-12-01 12:04 撮影 / 2.0 GB / 2 分 5 秒");
});

// Scenario: レベルが ok でなければ手順の文書の名前が出る
test("レベルが ok でなければ手順の文書の名前が出て、ok なら出ない", async ({ page }) => {
  await open(page, body({ level: "soon" }));
  await expect(page.getByTestId("storage-procedure")).toContainText("docs/storage.md");
  await page.unroute("**/api/media/storage**");
  await page.route("**/api/media/storage**", (route) => route.fulfill({ json: body({ level: "ok" }) }));
  await page.reload();
  await expect(page.getByTestId("storage-level")).toHaveText("空きに余裕があります");
  await expect(page.getByTestId("storage-procedure")).toHaveCount(0);
});

// Scenario: GET /media/storage が落ちても格子は出る
test("口が落ちても読み出せなかったと出て、格子は出る", async ({ page }) => {
  await open(page, 500);
  await expect(page.getByTestId("media-storage-failed")).toBeVisible();
  await expect(page.locator("[data-role=grid]").first()).toBeVisible();
});

// 印なし（code.md R32。版がずれて欄が欠けた応答でも、パネルが落ちて App ごと消えない）
for (const missing of ["refusing", "too_large_videos"]) {
  test(`応答に ${missing} が無ければ読み出せなかったと出て、格子は出る`, async ({ page }) => {
    const errors: string[] = [];
    page.on("pageerror", (e) => errors.push(e.message));
    const b = Object.fromEntries(Object.entries(body()).filter(([k]) => k !== missing));
    await open(page, b);
    await expect(page.getByTestId("media-storage-failed")).toBeVisible();
    await expect(page.locator("[data-role=grid]").first()).toBeVisible();
    expect(errors).toEqual([]);
  });
}
