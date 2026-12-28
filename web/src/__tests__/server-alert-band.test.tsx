// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * サーバの異常の帯（CH39 / Task 10）の形の守りと文面の組み立て。画面の Scenario は
 * `e2e/ch39-server-alert-band.spec.ts`（本物のブラウザ）が担保する。応答の材料はサーバの試験が固定する形（design D15）。
 */
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import chosen from "../../../crates/server/tests/fixtures/server-alerts/ch39-chosen-unavailable.json";
import staleNever from "../../../crates/server/tests/fixtures/server-alerts/ch39-stale-never.json";
import stale from "../../../crates/server/tests/fixtures/server-alerts/ch39-stale.json";
import unknown from "../../../crates/server/tests/fixtures/server-alerts/ch39-unknown.json";
import unreadable from "../../../crates/server/tests/fixtures/server-alerts/ch39-unreadable.json";
import { ServerAlertBand } from "../ServerAlertBand";
import { parseServerAlerts, serverAlertText } from "../serverAlerts";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const texts = (body: unknown): string[] => (parseServerAlerts(body) ?? []).map(serverAlertText);
const ready = (alerts: unknown[]): unknown => ({ status: "ready", judged_at: "2026-12-11T03:00:00Z", alerts });

describe("サーバの異常の文面の組み立て", () => {
  it("種類ごとの「題（本文）」を Asia/Tokyo の日時で書く", () => {
    expect(texts(stale)).toEqual(["バックアップが取れていません（最後に取れたのは 12/9 02:00 です）"]);
    expect(texts(staleNever)).toEqual(["バックアップが取れていません（まだ一度も取れていません）"]);
    expect(texts(chosen)).toEqual(["選んだ置き場にバックアップが届いていません（選んだ置き場に最後に取れたのは 12/9 02:00 です。いまは既定の置き場にだけ取っています）"]);
    expect(texts(ready([{ ...chosen.alerts[0], last_success_at: null }]))).toEqual(["選んだ置き場にバックアップが届いていません（選んだ置き場にはまだ一度も取れていません。いまは既定の置き場にだけ取っています）"]);
    expect(texts(unreadable)).toEqual(["バックアップの状態を読めません（サーバのバックアップの設定か状態の記録を確かめてください）"]);
  });

  it("1 件ごとに 1 行を応答の順で返す", () => {
    expect(texts(ready([...stale.alerts, ...chosen.alerts]))).toHaveLength(2);
  });
});

describe("サーバの異常の応答の形の守り", () => {
  it("ready で知っている 1 件があるときだけ行を返す", () => {
    expect(parseServerAlerts(ready([]))).toBeNull();
    expect(parseServerAlerts({ status: "pending", judged_at: "2026-12-11T03:00:00Z" })).toBeNull();
    expect(parseServerAlerts({ ...stale, status: "pending" })).toBeNull();
    expect(parseServerAlerts(null)).toBeNull();
    expect(parseServerAlerts({ status: "ready" })).toBeNull();
  });

  it("知らない領域と知らない種類の 1 件は飛ばし、知っている件は出す", () => {
    expect(parseServerAlerts(unknown)).toBeNull();
    expect(parseServerAlerts(ready([{ ...stale.alerts[0], domain: "future" }]))).toBeNull();
    // 画面の言葉の表が持つ名前（toString など）を種類と読まない
    expect(parseServerAlerts(ready([{ ...stale.alerts[0], kind: "toString" }]))).toBeNull();
    expect(texts(ready([...unknown.alerts, ...stale.alerts]))).toHaveLength(1);
  });

  it("読めない 1 件は飛ばし、残りは出す（読めない時刻を「一度も取れていない」と書かない）", () => {
    const broken = [null, 1, { domain: "backup" }, { ...stale.alerts[0], last_success_at: "not-a-date" }, { ...stale.alerts[0], last_success_at: 1 }, { ...stale.alerts[0], alert_id: "101" }];
    expect(parseServerAlerts(ready(broken))).toBeNull();
    expect(texts(ready([...broken, ...unreadable.alerts]))).toHaveLength(1);
  });

  it("形の違う応答でも帯を出さず、頁を落とさない", async () => {
    const fetched = vi.fn(() => Promise.resolve({ ok: true, status: 200, json: () => Promise.reject(new Error("not_json")) } as Response));
    vi.stubGlobal("fetch", fetched);
    render(<ServerAlertBand />);
    await waitFor(() => expect(fetched).toHaveBeenCalled());
    expect(screen.queryByTestId("server-alert-band")).toBeNull();
  });
});
