// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { execFileSync, spawn } from "node:child_process";
import { expect, request as pwRequest, test, type APIRequestContext, type BrowserContext, type Locator, type Page } from "@playwright/test";

/**
 * 設定画面の衛星の承認・小節の畳み・種類の選び直しと、承認待ちの帯を本物のブラウザで確かめる
 * （ST38 / Task 9 / design D9・D10・D14・D22）。
 * アサートするのは数値と経路（実寸・可視・フォーカスの位置・行の有無・文言）。スクリーンショット比較は使わない。
 *
 * 全テストが同じ DB を見る。登録簿の行は消えない（外すのは印を付けるだけ）ので、各テストの前に外していない自前の衛星を
 * 全部外し、決まった形に積み直す。外すと承認も宣言も無い状態に戻り、同じ識別子で登録し直すと同じ行が戻る。
 * 衛星の宣言は、その衛星の資格情報で本物の口（`PUT /satellite/v1/declaration`）へ送る。
 */

declare const process: { env: Record<string, string | undefined> };

const STORAGE_STATE = "./e2e/.auth/state.json";
const TRIP = "dev.example.trip";
const BOOKLOG = "dev.example.booklog";
const KAKEIBO = "dev.example.kakeibo";
const MAP_SOURCE = "c03-myactivity-e2emap";
const REVOKE_NOTE = "承認を取り消しても、それまでに衛星が持ち出した写しは戻らない";
const WRONG = "wrong-password-for-test";

type Cred = { id: string; label: string };
type KindRow = { kind: string; direction: string; state: string };
type Sat = { id: string; identifier: string; name: string; builtin: boolean; removed_at: string | null; credentials: Cred[]; kinds: KindRow[] };
type Seed = {
  /** 旅行メモが宣言する読む・書く（`write` は `place` の本人が書いた）。 */
  trip?: { read: string[]; write: string[] } | null;
  /** 旅行メモが承認する読む種類。 */
  approved?: string[];
  booklog?: string[];
};

let ctx: BrowserContext;
let probe: Page;
let anon: APIRequestContext;

function password(): string {
  const value = process.env.WEB_PASSWORD;
  if (!value) throw new Error("WEB_PASSWORD が無い（playwright の起動が .env を読む）");
  return value;
}

/** 読み出しはログインの印つきの本物のブラウザの fetch でやる（`settings-satellites.spec.ts` と同じ事情）。 */
async function call(method: "GET" | "POST" | "DELETE", path: string, body?: unknown): Promise<{ ok: boolean; status: number; json: unknown }> {
  return probe.evaluate(
    async ({ method, path, body }) => {
      const res = await fetch(path, {
        method,
        headers: body === undefined ? {} : { "content-type": "application/json" },
        body: body === undefined ? undefined : JSON.stringify(body),
      });
      const json: unknown = await res.json().catch(() => null);
      return { ok: res.ok, status: res.status, json };
    },
    { method, path, body },
  );
}

async function must(method: "GET" | "POST" | "DELETE", path: string, body?: unknown): Promise<unknown> {
  const res = await call(method, path, body);
  expect(res.ok, `${method} ${path} は ${res.status}`).toBe(true);
  return res.json;
}

/**
 * 本体の DB へ 1 文を流す（`tools/stack.sh` と同じ環境で `docker compose exec`）。
 * `.env` は有るときだけ読む（stack.sh と同じ）—— CI の e2e には `.env` が無く、値は job の env で来る。
 */
function sql(statement: string): void {
  execFileSync(
    "bash",
    ["-c", 'cd .. && if [ -f .env ]; then set -a; . ./.env; set +a; fi && . tools/ports.sh && docker compose exec -T db psql -q -v ON_ERROR_STOP=1 -U ashiato -d ashiato -c "$1"', "sql", statement],
    { encoding: "utf8" },
  );
}

async function list(): Promise<{ pending_total: number; satellites: Sat[] }> {
  return (await must("GET", "/api/satellites")) as { pending_total: number; satellites: Sat[] };
}

async function issue(sat: Sat, label: string): Promise<string> {
  const out = (await must("POST", `/api/satellites/${sat.id}/credentials`, { label, password: password() })) as { value: string };
  return out.value;
}

async function declare(value: string, read: string[], write: string[]): Promise<void> {
  const res = await anon.put("/api/satellite/v1/declaration", {
    headers: { authorization: `Bearer ${value}` },
    data: { read, write: write.map((kind) => ({ kind, origin: "authored" })) },
  });
  expect(res.status(), "宣言").toBe(200);
}

/** 前の試験の残りを片付けて、衛星 5 つ（最初の 2 つ + 旅行メモ・読書ログ・家計簿）に積む。 */
async function seed(spec: Seed = {}): Promise<void> {
  const trip = spec.trip === undefined ? { read: ["location", "stay", "place"], write: ["place"] } : spec.trip;
  const approved = spec.approved ?? ["location"];
  const booklog = spec.booklog ?? ["携帯"];
  for (const s of (await list()).satellites.filter((x) => x.removed_at === null && !x.builtin)) {
    await must("DELETE", `/api/satellites/${s.id}`);
  }
  const register = async (name: string, identifier: string): Promise<Sat> =>
    (await must("POST", "/api/satellites", { name, identifier })) as Sat;
  const tripSat = await register("旅行メモ", TRIP);
  const bookSat = await register("読書ログ", BOOKLOG);
  await register("家計簿", KAKEIBO);
  for (const label of booklog) await issue(bookSat, label);
  if (trip !== null) {
    const value = await issue(tripSat, "携帯");
    await declare(value, trip.read, trip.write);
    for (const kind of approved) {
      await must("POST", `/api/satellites/${tripSat.id}/approvals`, { kind, direction: "read", password: password() });
    }
  }
}

/** 種類をたくさん宣言した旅行メモ（種類 17 の状態の幅の確かめ用）。 */
const MANY = ["location", "stay", "place", "app-usage", "window", "browser-history", "health", "search-watch", "operation", "photo", "video", "screenshot", "subjective", "attribute", "person"];

test.beforeAll(async ({ browser, baseURL }) => {
  ctx = await browser.newContext({ baseURL, storageState: STORAGE_STATE });
  probe = await ctx.newPage();
  await probe.goto("/");
  anon = await pwRequest.newContext({ baseURL });
});

test.afterAll(async () => {
  // 位置に選び直した製品には、前に位置を止めた時間（issue #612）が写る。行を消す前に外す
  sql(`DELETE FROM core.coverage_span WHERE logical_source = '${MAP_SOURCE}'`);
  sql(`DELETE FROM core.source WHERE logical_source = '${MAP_SOURCE}'`);
  await anon.dispose();
  await ctx.close();
});

async function openSettings(page: Page): Promise<void> {
  await page.goto("/#/settings");
  await page.reload();
  await expect(page.getByTestId("settings-view")).toBeVisible();
  await expect(page.getByTestId("satellite")).toHaveCount(5);
}

const card = (page: Page, identifier: string): Locator => page.locator(`[data-testid=satellite][data-identifier="${identifier}"]`);
const sw = (scope: Locator, name: string): Locator => scope.getByRole("switch", { name });
const heading = (page: Page, identifier: string): Locator => card(page, identifier).getByTestId("satellite-heading");

async function stateOf(identifier: string, kind: string, direction: string): Promise<string | undefined> {
  const sat = (await list()).satellites.find((s) => s.identifier === identifier);
  return sat?.kinds.find((k) => k.kind === kind && k.direction === direction)?.state;
}

// ---------------------------------------------------------------- 承認の欄

// Scenario: 衛星の欄に宣言された種類が読む・書くで並び、承認待ちが頭に来る
test.describe("360 px の承認の欄", () => {
  test.use({ viewport: { width: 360, height: 800 } });

  test("Scenario 9.1: 見出しに承認待ち 3、stay と place が location より上、place は 2 つの切り替え、location の読むは承認済み", async ({ page }) => {
    await seed();
    await openSettings(page);
    const trip = card(page, TRIP);
    await expect(trip.getByTestId("approvals-pending")).toHaveText("承認待ち 3");
    const order = await trip.getByTestId("approval-kind").evaluateAll((els) => els.map((el) => el.getAttribute("data-kind")));
    expect(order.indexOf("stay"), "stay は location より上").toBeLessThan(order.indexOf("location"));
    expect(order.indexOf("place"), "place は location より上").toBeLessThan(order.indexOf("location"));
    await expect(trip.locator('[data-kind="place"]').getByRole("switch")).toHaveCount(2);
    await expect(sw(trip, "位置 読む")).toHaveAttribute("aria-checked", "true");
    await expect(sw(trip, "滞在 読む")).toHaveAttribute("aria-checked", "false");
  });
});

// Scenario: 承認の切り替えを押すとパスワードの確認が開き、正しいパスワードで承認される
test("Scenario 9.1: 切り替えを押すと確認が開き、正しいパスワードで確認が閉じ、切り替えが承認済みになり、承認待ちが 1 減る", async ({ page }) => {
  await seed();
  await openSettings(page);
  const trip = card(page, TRIP);
  await sw(trip, "滞在 読む").click();
  const confirm = trip.getByTestId("approval-confirm");
  await expect(confirm).toBeVisible();
  await expect(confirm).toContainText(REVOKE_NOTE);
  await confirm.getByLabel("パスワード").fill(password());
  await confirm.getByRole("button", { name: "承認" }).click();
  await expect(confirm).toHaveCount(0);
  await expect(sw(trip, "滞在 読む")).toHaveAttribute("aria-checked", "true");
  await expect(trip.getByTestId("approvals-pending")).toHaveText("承認待ち 2");
  expect(await stateOf(TRIP, "stay", "read")).toBe("approved");
});

// Scenario: 違うパスワードでは切り替えが戻る
test("Scenario 9.1: 違うパスワードだと確認の中に「合言葉が違います」が出て、切り替えは承認していないまま、設定の画面に留まる", async ({ page }) => {
  await seed();
  await openSettings(page);
  const trip = card(page, TRIP);
  await sw(trip, "滞在 読む").click();
  const confirm = trip.getByTestId("approval-confirm");
  await confirm.getByLabel("パスワード").fill(WRONG);
  await confirm.getByRole("button", { name: "承認" }).click();
  await expect(confirm.getByTestId("approval-reason")).toHaveText("合言葉が違います");
  await expect(sw(trip, "滞在 読む")).toHaveAttribute("aria-checked", "false");
  await expect(page.getByTestId("settings-view")).toBeVisible();
  expect(page.url()).toContain("#/settings");
  expect(await stateOf(TRIP, "stay", "read")).toBe("pending");
});

// Scenario: 承認済みの切り替えを押すと確認なしで取り消される
test("Scenario 9.1: 承認済みの切り替えを押すと確認は開かず、切り替えは承認していない位置になり、一覧でも承認されていない", async ({ page }) => {
  await seed();
  await openSettings(page);
  const trip = card(page, TRIP);
  await sw(trip, "位置 読む").click();
  await expect(sw(trip, "位置 読む")).toHaveAttribute("aria-checked", "false");
  await expect(trip.getByTestId("approval-confirm")).toHaveCount(0);
  expect(await stateOf(TRIP, "location", "read")).not.toBe("approved");
});

// Scenario: 取り消しても戻らないことが承認の欄に出ている
test("Scenario 9.1: 承認の欄に「承認を取り消しても、それまでに衛星が持ち出した写しは戻らない」が見える", async ({ page }) => {
  await seed();
  await openSettings(page);
  const note = card(page, TRIP).getByTestId("approvals-revoke-note");
  await expect(note).toBeVisible();
  await expect(note).toHaveText(REVOKE_NOTE);
});

// Scenario: 種類を押すと中身が開く
test("Scenario 9.1: ローカル AI の検索・視聴の履歴を押すと論理ソースが並び、「位置」として扱う旨が出る", async ({ page }) => {
  await seed();
  await openSettings(page);
  const local = card(page, "ashiato.ai-local");
  await local.locator('[data-kind="search-watch"]').getByRole("button", { name: "検索・視聴の履歴" }).click();
  const details = local.locator('[data-kind="search-watch"]').getByTestId("approval-details");
  await expect(details).toBeVisible();
  for (const name of ["YouTube の視聴履歴", "YouTube の検索履歴", "Chrome の履歴"]) {
    await expect(details.getByText(name, { exact: true })).toBeVisible();
  }
  await expect(details).toContainText("居た位置と URL の座標は「位置」として扱います");
});

// Scenario: 見送ると承認待ちから外れる
test("Scenario 9.1: 見送ると承認待ちが 1 減り、切り替えは承認していないままで、頭の並びから外れる", async ({ page }) => {
  await seed();
  await openSettings(page);
  const trip = card(page, TRIP);
  await trip.locator('[data-kind="stay"]').getByRole("button", { name: "見送る" }).click();
  await expect(trip.getByTestId("approvals-pending")).toHaveText("承認待ち 2");
  await expect(sw(trip, "滞在 読む")).toHaveAttribute("aria-checked", "false");
  await expect(trip.locator('[data-kind="stay"] [data-testid=approval-row]')).toHaveAttribute("data-state", "dismissed");
  const order = await trip.getByTestId("approval-kind").evaluateAll((els) => els.map((el) => el.getAttribute("data-kind")));
  expect(order[0], "承認待ちの place が頭").toBe("place");
  expect(order.indexOf("stay"), "見送った stay は頭の並びの外").toBeGreaterThan(order.indexOf("place"));
});

// Scenario: 宣言がまだ届いていない衛星の欄には、そのことが出る
test("Scenario 9.1: 家計簿の欄に宣言が届いていない旨が出て、承認の切り替えは 1 つも無い", async ({ page }) => {
  await seed();
  await openSettings(page);
  const kakeibo = card(page, KAKEIBO);
  await expect(kakeibo).toContainText("宣言がまだ届いていません（資格情報を衛星に設定すると届きます）");
  await expect(kakeibo.getByRole("switch")).toHaveCount(0);
});

// Scenario: 画面で未分類の製品を位置に選び直すとパスワードの確認が開く
test("Scenario 9.1: 未分類の製品「マップ」を位置に選ぶと確認が開き、正しいパスワードで決まり、位置の論理ソースに並ぶ", async ({ page }) => {
  await seed();
  sql(
    `INSERT INTO core.source (logical_source, display_name, expected_gap_sec) VALUES ('${MAP_SOURCE}', 'マイアクティビティ: マップ', 5184000)
     ON CONFLICT (logical_source) DO UPDATE SET kind_id = (SELECT id FROM core.data_kind WHERE name = 'unclassified')`,
  );
  await openSettings(page);
  const product = page.locator(`[data-testid=reassign-product][data-source="${MAP_SOURCE}"]`);
  const select = product.getByRole("combobox");
  await expect(select).toHaveValue("unclassified");
  await select.selectOption({ label: "位置" });
  const confirm = product.getByTestId("reassign-confirm");
  await expect(confirm).toBeVisible();
  await confirm.getByLabel("パスワード").fill(password());
  await confirm.getByRole("button", { name: "決める" }).click();
  await expect(confirm).toHaveCount(0);
  await expect(select).toHaveValue("location");
  const kinds = (await must("GET", "/api/kinds")) as { kinds: { name: string; sources: { logical_source: string }[] }[] };
  const location = kinds.kinds.find((k) => k.name === "location");
  expect(location?.sources.map((s) => s.logical_source)).toContain(MAP_SOURCE);
});

// ---------------------------------------------------------------- 360 px

test.describe("360 px", () => {
  test.use({ viewport: { width: 360, height: 800 } });

  // Scenario: 承認の欄は触れる大きさと幅の下限を守る
  test("Scenario 9.1: 衛星 5 つ・種類 17 の状態で、操作は 24 px 以上、確認は 44 px 以上、横に揺れず、フォーカスの枠が見える", async ({ page }) => {
    await seed({ trip: { read: MANY, write: ["place"] }, approved: ["location", "stay"] });
    await openSettings(page);
    const trip = card(page, TRIP);
    await sw(trip, "場所 読む").click();
    const confirm = trip.getByTestId("approval-confirm");
    await expect(confirm).toBeVisible();

    const boxes = async (scope: Locator): Promise<{ what: string; w: number; h: number }[]> =>
      scope.locator("button, input, select, a").evaluateAll((els) =>
        els.map((el) => {
          const r = el.getBoundingClientRect();
          return { what: `${el.tagName.toLowerCase()} ${(el.textContent ?? "").trim()}`, w: r.width, h: r.height };
        }),
      );
    const all = await boxes(page.getByTestId("satellites-section"));
    expect(all.length, "承認の欄の操作の対象").toBeGreaterThan(40);
    for (const t of all) {
      expect(t.w, `${t.what} の幅`).toBeGreaterThanOrEqual(24);
      expect(t.h, `${t.what} の高さ`).toBeGreaterThanOrEqual(24);
    }
    const sure = await boxes(confirm);
    expect(sure.length, "確認の操作の対象（入力欄・承認・やめる）").toBe(3);
    for (const t of sure) {
      expect(t.w, `${t.what} の幅`).toBeGreaterThanOrEqual(44);
      expect(t.h, `${t.what} の高さ`).toBeGreaterThanOrEqual(44);
    }
    const fits = await page.evaluate(
      () =>
        document.documentElement.scrollWidth <= document.documentElement.clientWidth &&
        (() => {
          const s = document.querySelector("[data-testid=satellites-section]")!;
          return s.scrollWidth <= s.clientWidth;
        })(),
    );
    expect(fits, "横に揺れない").toBe(true);

    // キーボードで移ったフォーカスの枠（輪郭の幅）が見える
    await page.evaluate(() => {
      (document.activeElement as HTMLElement | null)?.blur();
      window.scrollTo(0, 0);
    });
    let seen = 0;
    for (let i = 0; i < 80 && seen < 10; i++) {
      await page.keyboard.press("Tab");
      const f = await page.evaluate(() => {
        const el = document.activeElement;
        const s = el === null ? null : getComputedStyle(el);
        return {
          inApprovals: el !== null && el.closest("[data-testid=approvals]") !== null,
          width: s === null ? 0 : parseFloat(s.outlineWidth),
          style: s?.outlineStyle ?? "none",
          what: el === null ? "" : `${el.tagName.toLowerCase()} ${(el.textContent ?? "").trim()}`,
        };
      });
      if (!f.inApprovals) continue;
      seen++;
      expect(f.style, `${f.what} の輪郭の種類`).not.toBe("none");
      expect(f.width, `${f.what} の輪郭の幅`).toBeGreaterThanOrEqual(2);
    }
    expect(seen, "Tab で承認の欄を移れた数").toBeGreaterThanOrEqual(10);
  });
});

// ---------------------------------------------------------------- 承認待ちの帯

// Scenario: 承認待ちがあると、日の画面にも帯が出て、押すと設定の衛星の節へ移る
test("Scenario 9.1: 日の画面に「衛星の承認待ち 2」の帯が出て、押すと設定の衛星と資格情報の節が見える", async ({ page }) => {
  await seed({ trip: { read: ["stay", "place"], write: [] }, approved: [] });
  await page.goto("/#/day/");
  await page.reload();
  const band = page.getByTestId("approval-band");
  await expect(band).toHaveText("衛星の承認待ち 2");
  await band.getByRole("link").click();
  await expect(page.getByTestId("satellites-section")).toBeInViewport();
  await expect(page.getByRole("heading", { level: 2, name: "衛星と資格情報" })).toBeVisible();
});

// Scenario: 承認待ちが無ければ帯は出ない
test("Scenario 9.1: 承認待ちが無いと、日の画面にも設定画面にも帯は無い", async ({ page }) => {
  await seed({ trip: null });
  expect((await list()).pending_total).toBe(0);
  await page.goto("/#/day/");
  await page.reload();
  await expect(page.getByTestId("day-view")).toBeVisible();
  await expect(page.getByTestId("approval-band")).toHaveCount(0);
  await page.goto("/#/settings");
  await expect(page.getByTestId("settings-view")).toBeVisible();
  await expect(page.getByTestId("satellite")).toHaveCount(5);
  await expect(page.getByTestId("approval-band")).toHaveCount(0);
});

// Scenario: 設定画面で承認すると、帯の件数がその場で減る
test("Scenario 9.1: 設定画面で stay を承認すると、頁を移らずに帯が「衛星の承認待ち 1」になる", async ({ page }) => {
  await seed({ trip: { read: ["stay", "place"], write: [] }, approved: [] });
  await openSettings(page);
  await expect(page.getByTestId("approval-band")).toHaveText("衛星の承認待ち 2");
  const url = page.url();
  const trip = card(page, TRIP);
  await sw(trip, "滞在 読む").click();
  const confirm = trip.getByTestId("approval-confirm");
  await confirm.getByLabel("パスワード").fill(password());
  await confirm.getByRole("button", { name: "承認" }).click();
  await expect(page.getByTestId("approval-band")).toHaveText("衛星の承認待ち 1");
  expect(page.url()).toBe(url);
});

// ---------------------------------------------------------------- 発行のパスワード・節の頭

// Scenario: 画面で違うパスワードを入れると資格情報は発行されない
test("Scenario 9.1: 違うパスワードで発行すると「合言葉が違います」が出て、値は出ず、携帯の行は増えない", async ({ page }) => {
  await seed({ booklog: ["ノート PC"] });
  await openSettings(page);
  const book = card(page, BOOKLOG);
  await expect(book.getByTestId("credential")).toHaveCount(1);
  await book.getByRole("button", { name: "資格情報を発行" }).click();
  const form = book.getByTestId("satellite-issue-form");
  await form.getByLabel("資格情報の名前").fill("携帯");
  await form.getByLabel("パスワード").fill(WRONG);
  await form.getByRole("button", { name: "発行する" }).click();
  await expect(form.getByTestId("satellite-reason")).toHaveText("合言葉が違います");
  await expect(page.getByTestId("satellite-credential-value")).toHaveCount(0);
  await expect(book.getByTestId("credential")).toHaveCount(1);
  await expect(book.getByTestId("credential").filter({ hasText: "携帯" })).toHaveCount(0);
  expect(page.url()).toContain("#/settings");
});

// Scenario: 節の頭に、承認した種類は衛星が読めて、書き込みはまだできないことが出る
test("Scenario 9.1: 節の頭に、承認した種類は衛星が読めて、読んだ記録は戻らず、書き込みはまだできない旨が出る", async ({ page }) => {
  await seed();
  await openSettings(page);
  const lead = page.getByTestId("satellites-lead");
  await expect(lead).toContainText("衛星は承認した種類の記録を読めます。読ませた記録は取り戻せません。記録を書くことは、まだできません。");
  await expect(lead).not.toContainText("渡りません");
  await expect(lead).not.toContainText("承認しても");
});

// ---------------------------------------------------------------- 小節を畳む

// Scenario: 衛星の小節は見出しを押すと畳め、もう一度押すと開く
test("Scenario 9.1: 読書ログの見出しを押すと中身が隠れて見出しは残り、もう一度押すと開く（外部 AI は開いたまま）", async ({ page }) => {
  await seed();
  await openSettings(page);
  const book = card(page, BOOKLOG);
  const external = card(page, "ashiato.ai-external");
  const body = (): Locator[] => [book.getByTestId("credential"), book.getByRole("button", { name: "資格情報を発行" }), book.getByRole("button", { name: "外す" })];
  for (const l of body()) await expect(l).toBeVisible();
  await heading(page, BOOKLOG).click();
  for (const l of body()) await expect(l).toBeHidden();
  await expect(heading(page, BOOKLOG)).toContainText("読書ログ");
  await expect(heading(page, BOOKLOG)).toBeVisible();
  await expect(external.getByRole("button", { name: "資格情報を発行" })).toBeVisible();
  await heading(page, BOOKLOG).click();
  for (const l of body()) await expect(l).toBeVisible();
});

// Scenario: 畳んだ小節の見出しにも承認待ちの件数が出る
test("Scenario 9.1: 旅行メモを Enter で畳むと切り替えは見えず、見出しに「旅行メモ」と「承認待ち 2」が見える", async ({ page }) => {
  await seed({ trip: { read: ["stay", "place"], write: [] }, approved: [] });
  await openSettings(page);
  const trip = card(page, TRIP);
  await heading(page, TRIP).focus();
  await page.keyboard.press("Enter");
  // 畳んでも描画は外さない（隠すだけ）ので、切り替えは DOM に 2 つあるまま見えない
  await expect(trip.locator("[role=switch]")).toHaveCount(2);
  for (const s of await trip.locator("[role=switch]").all()) await expect(s).toBeHidden();
  await expect(heading(page, TRIP)).toContainText("旅行メモ");
  await expect(heading(page, TRIP).getByTestId("satellite-pending")).toHaveText("承認待ち 2");
  await expect(heading(page, TRIP)).toBeVisible();
});

// Scenario: 発行した値を開いたまま畳んでも、もう一度開くと値は残っている
test("Scenario 9.1: 発行した値が出ている間に畳むと値は見えず、開くと同じ値と閉じる操作が出ている", async ({ page }) => {
  await seed();
  await openSettings(page);
  const book = card(page, BOOKLOG);
  await book.getByRole("button", { name: "資格情報を発行" }).click();
  const form = book.getByTestId("satellite-issue-form");
  await form.getByLabel("パスワード").fill(password());
  await form.getByRole("button", { name: "発行する" }).click();
  const value = book.getByTestId("satellite-credential-value");
  await expect(value).toBeVisible();
  const shown = await value.textContent();
  expect(shown ?? "").toContain("ashsat_");
  await heading(page, BOOKLOG).click();
  await expect(value).toBeHidden();
  await heading(page, BOOKLOG).click();
  await expect(value).toBeVisible();
  await expect(value).toHaveText(shown ?? "");
  await expect(book.getByRole("button", { name: "設定したので閉じる" })).toBeVisible();
});

// Scenario: 承認の確認を開いたまま Space で畳んでも、もう一度開くと確認は残っている
test("Scenario 9.1: 確認に値を入れかけたまま Space で畳み、もう一度 Space で開くと確認と値が残り、aria-expanded が切り替わる", async ({ page }) => {
  await seed();
  await openSettings(page);
  const trip = card(page, TRIP);
  await sw(trip, "滞在 読む").click();
  const confirm = trip.getByTestId("approval-confirm");
  await confirm.getByLabel("パスワード").fill("abc");
  await heading(page, TRIP).focus();
  await page.keyboard.press("Space");
  await expect(confirm).toBeHidden();
  await expect(heading(page, TRIP)).toHaveAttribute("aria-expanded", "false");
  await page.keyboard.press("Space");
  await expect(confirm).toBeVisible();
  await expect(confirm.getByLabel("パスワード")).toHaveValue("abc");
  await expect(heading(page, TRIP)).toHaveAttribute("aria-expanded", "true");
  expect(await stateOf(TRIP, "stay", "read")).toBe("pending");
});

// Scenario: 畳んだ小節は、設定画面を読み込み直しても、ほかの頁から戻っても開いている
test("Scenario 9.1: 畳んで読み込み直しても、日の画面から設定へ戻っても、小節は開いている", async ({ page }) => {
  await seed();
  await openSettings(page);
  const visible = async (): Promise<void> => {
    await expect(card(page, BOOKLOG).getByTestId("credential")).toBeVisible();
    await expect(card(page, BOOKLOG).getByRole("button", { name: "資格情報を発行" })).toBeVisible();
    await expect(card(page, "ashiato.ai-external").getByRole("button", { name: "資格情報を発行" })).toBeVisible();
  };
  await heading(page, BOOKLOG).click();
  await heading(page, "ashiato.ai-external").click();
  await expect(card(page, BOOKLOG).getByTestId("credential")).toBeHidden();
  await page.reload();
  await expect(page.getByTestId("satellite")).toHaveCount(5);
  await visible();
  await heading(page, BOOKLOG).click();
  await heading(page, "ashiato.ai-external").click();
  await expect(card(page, BOOKLOG).getByTestId("credential")).toBeHidden();
  await page.goto("/#/day/");
  await expect(page.getByTestId("day-view")).toBeVisible();
  await page.goto("/#/settings");
  await expect(page.getByTestId("satellite")).toHaveCount(5);
  await visible();
});

// ---------------------------------------------------------------- パスワードを変えた後の資格情報の一覧（D12）
//
// パスワードを変える口は設定ファイルを指したサーバだけが開ける。ST59 の e2e と同じ作り方で、同じ DB を指す
// 設定ファイル型のサーバを立て、そのサーバの上で衛星と資格情報を積む（本体の衛星・資格情報は試験ごとに片付ける）。

const SETTINGS_PASSWORD = "st59-test-password-012345";
const SETTINGS_NEW_PASSWORD = "st59-new-password-012345";
const settingsPort = Number(execFileSync("bash", ["-c", ". ../tools/ports.sh; printf '%s' \"$ASHIATO_HTTP_PORT\""], { encoding: "utf8" })) + 1;
const SETTINGS_BASE = `http://127.0.0.1:${settingsPort}`;
const EXTERNAL_AI = "ashiato.ai-external";

test.describe("パスワードを変えた後の資格情報の一覧", () => {
  test.use({ storageState: { cookies: [], origins: [] } });
  let serverDir = "";
  let serverProc: { kill(): void } | undefined;

  // Playwright は第 1 引数に分割代入の形を求める。使う fixture が無いので空の形にする（R1・R7）
  // eslint-disable-next-line no-empty-pattern
  test.beforeEach(async ({}, testInfo) => {
    serverDir = `${testInfo.outputDir}/settings-server`;
    execFileSync("bash", ["../tools/settings-server.sh", "make", serverDir], { encoding: "utf8" });
    serverProc = spawn("bash", ["tools/settings-server.sh", "up", `${serverDir}/settings/server.json`], {
      cwd: "..",
      env: { ...process.env, ASHIATO_SETTINGS_SERVER_PID_FILE: `${serverDir}/settings-server.pid` },
      stdio: "ignore",
    });
    for (let i = 0; i < 50; i++) {
      try { await fetch(`${SETTINGS_BASE}/healthz`); return; } catch { await new Promise((r) => setTimeout(r, 200)); }
    }
    throw new Error("設定ファイル型サーバが起動しない");
  });

  test.afterEach(() => {
    execFileSync("bash", ["../tools/settings-server.sh", "down"], { encoding: "utf8", env: { ...process.env, ASHIATO_SETTINGS_SERVER_PID_FILE: `${serverDir}/settings-server.pid` } });
    serverProc?.kill();
    });

  async function loginSettings(page: Page, value = SETTINGS_PASSWORD): Promise<void> {
    await page.goto(`${SETTINGS_BASE}/#/coverage`);
    await page.getByLabel("合言葉").fill(value);
    await page.getByRole("button", { name: "ログイン" }).click();
    await expect(page.getByRole("link", { name: "設定" })).toBeVisible();
  }

  /** ログインした頁の fetch で設定ファイル型サーバの口を呼ぶ。 */
  async function api(page: Page, method: "GET" | "POST" | "DELETE", path: string, body?: unknown): Promise<{ ok: boolean; status: number; json: unknown }> {
    return page.evaluate(
      async ({ method, path, body }) => {
        const res = await fetch(path, { method, headers: body === undefined ? {} : { "content-type": "application/json" }, body: body === undefined ? undefined : JSON.stringify(body) });
        const json: unknown = await res.json().catch(() => null);
        return { ok: res.ok, status: res.status, json };
      },
      { method, path, body },
    );
  }
  const okJson = async (page: Page, method: "GET" | "POST" | "DELETE", path: string, body?: unknown): Promise<unknown> => {
    const res = await api(page, method, path, body);
    expect(res.ok, `${method} ${path} は ${res.status}`).toBe(true);
    return res.json;
  };

  /** 取り消していない資格情報と自前の衛星を全部外す（前の試験の残りと、次の試験への持ち越しを断つ）。 */
  async function clean(page: Page): Promise<void> {
    const out = (await okJson(page, "GET", "/api/satellites")) as { satellites: Sat[] };
    for (const s of out.satellites) {
      for (const c of s.credentials) await okJson(page, "DELETE", `/api/satellites/${s.id}/credentials/${c.id}`);
      if (!s.builtin && s.removed_at === null) await okJson(page, "DELETE", `/api/satellites/${s.id}`);
    }
  }

  /** 「外部 AI」に「Claude」、「読書ログ」に「携帯」を、この順に発行する。発行した値を返す。 */
  async function seedTwo(page: Page): Promise<{ claude: string; keitai: string; claudeId: string; keitaiId: string; aiId: string; bookId: string }> {
    await clean(page);
    const sats = ((await okJson(page, "GET", "/api/satellites")) as { satellites: Sat[] }).satellites;
    const ai = sats.find((s) => s.identifier === EXTERNAL_AI);
    if (ai === undefined) throw new Error("外部 AI が無い");
    const book = (await okJson(page, "POST", "/api/satellites", { name: "読書ログ", identifier: BOOKLOG })) as Sat;
    const c1 = (await okJson(page, "POST", `/api/satellites/${ai.id}/credentials`, { label: "Claude", password: SETTINGS_PASSWORD })) as { id: string; value: string };
    const c2 = (await okJson(page, "POST", `/api/satellites/${book.id}/credentials`, { label: "携帯", password: SETTINGS_PASSWORD })) as { id: string; value: string };
    return { claude: c1.value, keitai: c2.value, claudeId: c1.id, keitaiId: c2.id, aiId: ai.id, bookId: book.id };
  }

  async function changePassword(page: Page): Promise<Locator> {
    const summary = page.waitForResponse((r) => r.url().includes("/api/export/summary"));
    await page.goto(`${SETTINGS_BASE}/#/settings`);
    await summary;
    // 設定の画面の読み出しが全部済むのを待ってから変える。読み出しの途中で合言葉を変えると、古い印の Set-Cookie が
    // 新しい印を上書きして次の読み出しが 401 になり、ログインの入力欄へ戻される
    await expect(page.getByTestId("settings-view")).toBeVisible();
    await expect(page.getByTestId("satellite").first()).toBeVisible();
    const section = page.getByTestId("web-password-change-section");
    await section.getByLabel("今の合言葉").fill(SETTINGS_PASSWORD);
    await section.getByLabel("新しい合言葉", { exact: true }).fill(SETTINGS_NEW_PASSWORD);
    await section.getByLabel("新しい合言葉（もう一度）").fill(SETTINGS_NEW_PASSWORD);
    await section.getByRole("button", { name: "変える" }).click();
    await expect(section.getByRole("status")).toContainText("合言葉を変えました");
    return section;
  }

  const meStatus = async (value: string): Promise<number> => {
    const res = await anon.get(`${SETTINGS_BASE}/api/satellite/v1/me`, { headers: { authorization: `Bearer ${value}` } });
    return res.status();
  };

  // Scenario: パスワードを変えると、衛星の資格情報の一覧が新しい順に出る
  test("Scenario 10.1: 変えた後に「読書ログ」の「携帯」が上、「外部 AI」の「Claude」が下で、発行の日時と最後に使われた時刻つきで、どの行も選ばれていない", async ({ page }) => {
    await loginSettings(page);
    await seedTwo(page);
    const section = await changePassword(page);
    const rows = section.getByTestId("web-password-credential");
    await expect(rows).toHaveCount(2);
    await expect(rows.nth(0)).toContainText("読書ログ・携帯");
    await expect(rows.nth(1)).toContainText("外部 AI・Claude");
    for (const i of [0, 1]) {
      await expect(rows.nth(i)).toContainText(/発行 \d{4}\/\d{1,2}\/\d{1,2} \d{2}:\d{2}・まだ使われていない/);
      await expect(rows.nth(i).getByRole("checkbox")).not.toBeChecked();
    }
    await clean(page);
  });

  // Scenario: 選んだ資格情報だけが取り消される
  test("Scenario 10.1: 「携帯」だけを選んで取り消すと、確認は開かず、一覧から「携帯」が消え、「携帯」は 401・「Claude」は 200", async ({ page }) => {
    await loginSettings(page);
    const seeded = await seedTwo(page);
    expect(await meStatus(seeded.keitai)).toBe(200);
    const section = await changePassword(page);
    const rows = section.getByTestId("web-password-credential");
    await rows.filter({ hasText: "読書ログ・携帯" }).getByRole("checkbox").check();
    await section.getByRole("button", { name: "選んだ資格情報を取り消す" }).click();
    await expect(rows).toHaveCount(1);
    await expect(section.getByText("読書ログ・携帯")).toHaveCount(0);
    await expect(rows.first()).toContainText("外部 AI・Claude");
    await expect(page.getByTestId("approval-confirm")).toHaveCount(0);
    await expect(page.getByLabel("パスワード")).toHaveCount(0);
    expect(await meStatus(seeded.keitai)).toBe(401);
    expect(await meStatus(seeded.claude)).toBe(200);
    await clean(page);
  });

  // Scenario: 衛星の資格情報が無ければ、無いことが出る
  test("Scenario 10.1: 取り消していない資格情報が無いと、変えた後に「衛星の資格情報はありません」が出る", async ({ page }) => {
    await loginSettings(page);
    await clean(page);
    const section = await changePassword(page);
    await expect(section.getByText("衛星の資格情報はありません")).toBeVisible();
    await expect(section.getByTestId("web-password-credential")).toHaveCount(0);
  });

  // Scenario: 取り消せなかった資格情報は一覧に残る
  test("Scenario 10.1: 「携帯」の取り消しの求めだけ届かないと、「Claude」は消え、「携帯」は残り、「取り消せなかった資格情報があります」が出る", async ({ page }) => {
    await loginSettings(page);
    const seeded = await seedTwo(page);
    const section = await changePassword(page);
    await page.route(`**/api/satellites/${seeded.bookId}/credentials/${seeded.keitaiId}`, (route) => route.abort());
    const rows = section.getByTestId("web-password-credential");
    await expect(rows).toHaveCount(2);
    await rows.nth(0).getByRole("checkbox").check();
    await rows.nth(1).getByRole("checkbox").check();
    await section.getByRole("button", { name: "選んだ資格情報を取り消す" }).click();
    await expect(section.getByText("取り消せなかった資格情報があります")).toBeVisible();
    await expect(rows).toHaveCount(1);
    await expect(rows.first()).toContainText("読書ログ・携帯");
    await expect(section.getByText("外部 AI・Claude")).toHaveCount(0);
    expect(await meStatus(seeded.claude)).toBe(401);
    await page.unroute(`**/api/satellites/${seeded.bookId}/credentials/${seeded.keitaiId}`);
    await clean(page);
  });

  // Scenario: 別の画面へ移ると一覧は出ない
  test("Scenario 10.1: 日の画面へ移って設定へ戻ると、パスワードの節に一覧は無く、「衛星と資格情報」の節に「携帯」の行がある", async ({ page }) => {
    await loginSettings(page);
    await seedTwo(page);
    const section = await changePassword(page);
    await expect(section.getByTestId("web-password-credential")).toHaveCount(2);
    await page.goto(`${SETTINGS_BASE}/#/day/`);
    await expect(page.getByTestId("day-view")).toBeVisible();
    await page.goto(`${SETTINGS_BASE}/#/settings`);
    await expect(page.getByTestId("settings-view")).toBeVisible();
    await expect(page.getByTestId("web-password-credentials")).toHaveCount(0);
    await expect(page.getByTestId("web-password-credential")).toHaveCount(0);
    await expect(card(page, BOOKLOG).getByTestId("credential")).toContainText("携帯");
    await clean(page);
  });
});
