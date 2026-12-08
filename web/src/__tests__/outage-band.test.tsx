// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 途切れの帯（CH35 / Task 11）の形の守りと文面の組み立て。画面の Scenario は `e2e/ch35-outage-band.spec.ts`（本物のブラウザ）が担保する。
 */
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { OutageBand, outageText, parseOutages, tokyoMinute } from "../OutageBand";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const ready = (outages: unknown[]): unknown => ({ status: "ready", judged_at: "2026-12-09T00:00:00Z", outages });
const item = (extra: Record<string, unknown>): Record<string, unknown> => ({ episode_id: 1, logical_source: "c01-location", display_name: "位置", last_alive_at: "2026-12-08T15:05:00Z", ...extra });

describe("途切れの帯の読み取り", () => {
  it("ready で 1 件以上のときだけ行を返す", () => {
    expect(parseOutages(ready([]))).toBeNull();
    expect(parseOutages({ status: "warming_up", judged_at: "2026-12-09T00:00:00Z" })).toBeNull();
    expect(parseOutages(null)).toBeNull();
    expect(parseOutages(ready([item({ reason: "not_sending" })]))).toEqual([{ displayName: "位置", at: "2026-12-08T15:05:00Z", reason: "not_sending" }]);
  });

  it("理由の欄が無い 1 件は stopped と読む", () => {
    expect(parseOutages(ready([item({})]))?.[0]?.reason).toBe("stopped");
  });

  it("読める行が無ければ帯を出さない", () => {
    expect(parseOutages(ready([{ display_name: 1 }]))).toBeNull();
    expect(parseOutages(ready([item({ last_alive_at: "" })]))).toBeNull();
  });

  it("読めない行は飛ばし、読める行は出す（review/code.md R14）", () => {
    const lines = parseOutages(ready([{ display_name: 1 }, null, item({ reason: "not_sending" })]));
    expect(lines).toEqual([{ displayName: "位置", at: "2026-12-08T15:05:00Z", reason: "not_sending" }]);
  });

  it("日時として読めない時刻の行は飛ばす（頁ごと落とさない。review/code.md R13）", () => {
    const lines = parseOutages(ready([item({ display_name: "ウィンドウ", last_alive_at: "not-a-date" }), item({})]));
    expect(lines?.map((l) => l.displayName)).toEqual(["位置"]);
    expect(() => lines?.map(outageText)).not.toThrow();
  });
});

describe("途切れの帯の文面", () => {
  it("日時は Asia/Tokyo の M/D HH:mm で、理由ごとの文言になる", () => {
    expect(tokyoMinute("2026-12-08T15:05:00Z")).toBe("12/9 00:05");
    expect(outageText({ displayName: "位置", at: "2026-12-08T15:05:00Z", reason: "stopped" })).toBe("位置: 12/9 00:05 から途切れています");
    expect(outageText({ displayName: "ウィンドウ", at: "2026-12-08T15:05:00Z", reason: "not_sending" })).toBe("ウィンドウ: 12/9 00:05 から送れていません");
  });
});

describe("途切れの帯の部品", () => {
  it("端末識別子なしで 1 回だけ問い合わせ、稼働状況へのリンクを持つ", async () => {
    const fetchMock = vi.fn(() => Promise.resolve({ ok: true, status: 200, json: () => Promise.resolve(ready([item({ reason: "stopped" })])) } as Response));
    vi.stubGlobal("fetch", fetchMock);
    render(<OutageBand />);
    await waitFor(() => expect(screen.getByTestId("outage-band")).toBeTruthy());
    expect(fetchMock.mock.calls).toEqual([["/api/outages"]]);
    expect(screen.getByRole("link").getAttribute("href")).toBe("#/coverage");
  });

  it("問い合わせに失敗したら出さない", async () => {
    const fetchMock = vi.fn(() => Promise.resolve({ ok: false, status: 500, json: () => Promise.resolve({}) } as Response));
    vi.stubGlobal("fetch", fetchMock);
    render(<OutageBand />);
    await waitFor(() => expect(fetchMock).toHaveBeenCalled());
    expect(screen.queryByTestId("outage-band")).toBeNull();
  });
});
