// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { execFileSync, spawn } from "node:child_process";
import { expect, test, type Page } from "@playwright/test";

/**
 * 見出しの上の途切れの帯を本物のブラウザで確かめる（CH35 / Task 11 / design D9（仮））。
 * アサートするのは帯の有無・文字・リンクの行き先（URL の遷移）・問い合わせの回数・台帳の行の数（DB を読む）。
 *
 * 途切れの状態は DB で作る: 判定の対象の印（`outage_target`）を試験ごとに絞り、PC のウィンドウに「いま生きていて、
 * 古い未送信を持つ」生存信号を足す（生存信号は消せない行なので、毎回別の内容にして足す）。
 * 途切れを判定させる試験は、`OUTAGE_WARMUP_SEC=0` で起こした**この spec だけのサーバ**（同じ DB）を使う。
 * 共有のサーバ（playwright.config.ts）は待ちを 1 日にして e2e の間は判定させない —— 判定させると、既定の対象の位置が
 * 途切れに当たり、ほかの spec の全頁に帯が出る（review/code.md R16・R20。既定の 30 分でも e2e 全体がそれを超えれば出る）。
 * 「判定を待っている間」は既定の待ちで起こした別のサーバを使う。
 */

declare const process: { env: Record<string, string | undefined> };

const LOCATION = "c01-location";
const WINDOW = "c02-window";
const BROWSER = "c02-browser-history";

/** 本体の DB へ 1 文を流して結果（-At）を返す（`st38-approvals.spec.ts` と同じ道）。 */
function sql(statement: string): string {
  return execFileSync(
    "bash",
    ["-c", 'cd .. && if [ -f .env ]; then set -a; . ./.env; set +a; fi && . tools/ports.sh && docker compose exec -T db psql -q -At -v ON_ERROR_STOP=1 -U ashiato -d ashiato -c "$1"', "sql", statement],
    { encoding: "utf8" },
  ).trim();
}

let originalTargets: string[] = [];
let seq = 0;

/** 判定の対象をこの源だけにする。 */
function only(sources: string[]): void {
  const list = sources.map((s) => `'${s}'`).join(",") || "''";
  sql(`UPDATE core.source SET outage_target = (logical_source IN (${list}))`);
}

/** ウィンドウを「生きているが、2 日前から送れていない」状態にする。 */
function windowNotSending(): void {
  seq += 1;
  sql(`INSERT INTO core.heartbeat (id, user_id, logical_source, device_id, emitted_at, capturable, blockers, attempts, successes, content_hash, raw, unsent_records, unsent_oldest_enqueued_at)
       VALUES (gen_random_uuid(), '00000000-0000-0000-0000-000000000000', '${WINDOW}', 'ch35-e2e', now(), true, '{}', 1, 1, 'ch35-band-${Date.now()}-${seq}', '{}', 3, now() - interval '2 days')`);
}

const delivered = (source: string): number =>
  Number(sql(`SELECT count(*) FROM core.outage_ledger WHERE kind = 'delivered' AND logical_source = '${source}'`));

test.beforeAll(() => {
  originalTargets = sql("SELECT logical_source FROM core.source WHERE outage_target ORDER BY 1").split("\n").filter(Boolean);
});
test.afterAll(() => only(originalTargets));

// ---------------------------------------------------------------- この spec のサーバ（共有のサーバとは別に、同じ DB で起こす）

const ownPort = Number(execFileSync("bash", ["-c", ". ../tools/ports.sh; printf '%s' \"$ASHIATO_HTTP_PORT\""], { encoding: "utf8" })) + 1;
const OWN_BASE = `http://127.0.0.1:${ownPort}`;
const OWN_PASSWORD = "st59-test-password-012345";

/** 設定ファイルで動くサーバを起こす。`warmup` を渡すと `OUTAGE_WARMUP_SEC` に置き、渡さなければ既定の待ち（30 分）で起こす。 */
async function startServer(serverDir: string, warmup?: string): Promise<{ kill(): void }> {
  execFileSync("bash", ["../tools/settings-server.sh", "make", serverDir], { encoding: "utf8" });
  const env: Record<string, string | undefined> = { ...process.env, ASHIATO_SETTINGS_SERVER_PID_FILE: `${serverDir}/settings-server.pid` };
  if (warmup === undefined) delete env.OUTAGE_WARMUP_SEC;
  else env.OUTAGE_WARMUP_SEC = warmup;
  const proc = spawn("bash", ["tools/settings-server.sh", "up", `${serverDir}/settings/server.json`], { cwd: "..", env, stdio: "ignore" });
  for (let i = 0; i < 50; i++) {
    try {
      await fetch(`${OWN_BASE}/healthz`);
      return proc;
    } catch {
      await new Promise((r) => setTimeout(r, 200));
    }
  }
  throw new Error("この spec のサーバが起動しない");
}

function stopServer(serverDir: string, proc: { kill(): void } | undefined): void {
  execFileSync("bash", ["../tools/settings-server.sh", "down"], { encoding: "utf8", env: { ...process.env, ASHIATO_SETTINGS_SERVER_PID_FILE: `${serverDir}/settings-server.pid` } });
  proc?.kill();
}

/** この spec のサーバの頁を開いてログインする（共有のサーバのログインの印は使わない）。 */
async function open(page: Page, path: string): Promise<void> {
  await page.goto(`${OWN_BASE}${path}`);
  await page.getByLabel("合言葉").fill(OWN_PASSWORD);
  await page.getByRole("button", { name: "ログイン" }).click();
  await expect(page.locator("h1")).toBeVisible();
}

test.use({ storageState: { cookies: [], origins: [] } });

test.describe("途切れを判定するサーバ（判定の待ち 0）", () => {
  let serverDir = "";
  let serverProc: { kill(): void } | undefined;

  // eslint-disable-next-line no-empty-pattern
  test.beforeAll(async ({}, testInfo) => {
    serverDir = `${testInfo.outputDir}/judging-server`;
    serverProc = await startServer(serverDir, "0");
  });

  test.afterAll(() => stopServer(serverDir, serverProc));

  async function bandAboveHeading(page: Page): Promise<void> {
    const band = await page.getByTestId("outage-band").boundingBox();
    const h1 = await page.locator("h1").boundingBox();
    expect((band?.y ?? 0) + (band?.height ?? 0)).toBeLessThanOrEqual(h1?.y ?? 0);
  }

  // Scenario: 途切れがあると 1 日の画面の上に帯が出る
  test("途切れがあると 1 日の画面の上に帯が出る", async ({ page }) => {
    only([LOCATION, WINDOW]);
    windowNotSending();
    await open(page, "/#/day/");
    const band = page.getByTestId("outage-band");
    await expect(band).toBeVisible();
    await expect(band).toContainText("PC のウィンドウ");
    await expect(band).toContainText("送れていません");
    await expect(band).toContainText("携帯端末の位置");
    await expect(band).toContainText("途切れています");
    await bandAboveHeading(page);
    await band.getByRole("link", { name: "稼働状況を見る" }).click();
    await expect(page).toHaveURL(/#\/coverage$/);
  });

  // Scenario: 途切れの帯は稼働状況の頁にも出る
  test("途切れの帯は稼働状況の頁にも出る", async ({ page }) => {
    only([LOCATION]);
    await open(page, "/#/coverage");
    await expect(page.locator("h1")).toBeVisible();
    await expect(page.getByTestId("outage-band")).toContainText("携帯端末の位置");
    await bandAboveHeading(page);
  });

  // Scenario: 途切れが無ければ帯は出ない
  test("途切れが無ければ帯は出ない", async ({ page }) => {
    only([]);
    // ログインの前に断られた問い合わせ（あれば）は数えない
    const answered = page.waitForResponse((r) => new URL(r.url()).pathname === "/api/outages" && r.ok());
    await open(page, "/#/day/");
    await expect(page.locator("h1")).toBeVisible();
    // 応答が届いた後で不在を言う（届く前に 0 件で合格しない）。応答は ready で、途切れが 0 件
    const body = (await (await answered).json()) as { status: string; outages: unknown[] };
    expect(body.status).toBe("ready");
    expect(body.outages).toHaveLength(0);
    await expect(page.getByTestId("outage-band")).toHaveCount(0);
  });

  // Scenario: 画面の問い合わせは届けたことを台帳に残さない
  test("画面の問い合わせは届けたことを台帳に残さない", async ({ page }) => {
    only([LOCATION]);
    const before = delivered(LOCATION);
    await open(page, "/#/day/");
    await expect(page.getByTestId("outage-band")).toContainText("携帯端末の位置");
    expect(delivered(LOCATION)).toBe(before);
  });

  // Scenario: 途切れの問い合わせに失敗したら帯は出ない
  test("途切れの問い合わせに失敗したら帯は出ない", async ({ page }) => {
    only([LOCATION]);
    await page.route("**/api/outages*", (route) => route.fulfill({ status: 500, body: "failed" }));
    await open(page, "/#/day/");
    await expect(page.locator("h1")).toBeVisible();
    await expect(page.getByTestId("outage-band")).toHaveCount(0);
  });

  // Scenario: 帯は頁を開いたときに 1 回だけ問い合わせる
  test("帯は頁を開いたときに 1 回だけ問い合わせる", async ({ page }) => {
    only([LOCATION]);
    const requests: string[] = [];
    // ログインの前に断られた問い合わせ（あれば）は頁を開いた問い合わせに数えない
    page.on("response", (r) => {
      if (new URL(r.url()).pathname === "/api/outages" && r.status() !== 401) requests.push(r.url());
    });
    await open(page, "/#/day/");
    await expect(page.getByTestId("outage-band")).toBeVisible();
    // timing-ok: 「1 分間そのまま置く」が Scenario の条件。増えないことを見るので、長くなる側へだけ外れる
    await page.waitForTimeout(60_000);
    expect(requests).toHaveLength(1);
  });

  // Scenario: 理由の欄の無い 1 件は帯に「途切れています」で出る
  test("理由の欄の無い 1 件は帯に「途切れています」で出る", async ({ page }) => {
    only([LOCATION]);
    await page.route("**/api/outages*", async (route) => {
      const response = await route.fetch();
      const body = (await response.json()) as { outages: Record<string, unknown>[] };
      for (const o of body.outages) delete o.reason;
      await route.fulfill({ response, json: body });
    });
    await open(page, "/#/day/");
    await expect(page.getByTestId("outage-band")).toContainText("携帯端末の位置");
    await expect(page.getByTestId("outage-band")).toContainText("途切れています");
    await expect(page.getByTestId("outage-band")).not.toContainText("送れていません");
  });

  // Scenario: 帯に記録の中身が出ない
  test("帯に記録の中身が出ない", async ({ page }) => {
    only([LOCATION, WINDOW, BROWSER]);
    windowNotSending();
    const title = sql(`SELECT payload->>'title' FROM core.event WHERE logical_source = '${BROWSER}' AND payload ? 'title' ORDER BY event_time DESC LIMIT 1`);
    const url = sql(`SELECT payload->>'url' FROM core.event WHERE logical_source = '${BROWSER}' AND payload ? 'url' ORDER BY event_time DESC LIMIT 1`);
    const lat = sql(`SELECT payload->>'lat' FROM core.event WHERE logical_source = '${LOCATION}' AND payload ? 'lat' ORDER BY event_time DESC LIMIT 1`);
    expect([title, url, lat].every((v) => v.length > 0)).toBe(true);
    await open(page, "/#/day/");
    const band = page.getByTestId("outage-band");
    await expect(band).toContainText("携帯端末の位置");
    await expect(band).toContainText("PC のウィンドウ");
    await expect(band).toContainText("PC のブラウザ履歴");
    const text = (await band.innerText()) + (await band.innerHTML());
    for (const secret of [title, url, lat]) expect(text).not.toContain(secret);
  });
});

// ---------------------------------------------------------------- 判定を待っている間（既定の待ちで起こした別のサーバ）

test.describe("判定を待っている間", () => {
  let serverDir = "";
  let serverProc: { kill(): void } | undefined;

  // eslint-disable-next-line no-empty-pattern
  test.beforeEach(async ({}, testInfo) => {
    serverDir = `${testInfo.outputDir}/waiting-server`;
    serverProc = await startServer(serverDir); // 既定の待ち（30 分）で起こす
  });

  test.afterEach(() => stopServer(serverDir, serverProc));

  // Scenario: 判定を待っている間は帯が出ない
  test("判定を待っている間は帯が出ない", async ({ page }) => {
    only([LOCATION]);
    await open(page, "/#/day/");
    await expect(page.getByTestId("login")).toHaveCount(0);
    const body = await page.evaluate(async () => (await fetch("/api/outages")).json() as Promise<{ status: string }>);
    expect(body.status).toBe("warming_up");
    await expect(page.getByTestId("outage-band")).toHaveCount(0);
  });
});
