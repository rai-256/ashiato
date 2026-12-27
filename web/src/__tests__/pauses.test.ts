// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { describe, expect, it } from "vitest";
import { hasStopMark, stopNotes, type DayCell } from "../coverage";
import { fromInput, momentText, parseOpenPauses, pauseLinkText, toInput, type OpenPause } from "../pauses";

const pause = (over: Partial<OpenPause> = {}): OpenPause => ({
  pause_id: "p",
  kinds: ["location"],
  state: "active",
  start_at: "2026-12-24T15:00:00Z",
  end_at: "2026-12-26T15:00:00Z",
  ...over,
});

const cell = (over: Partial<DayCell>): DayCell => ({
  day: "2026-12-27",
  state: "recorded",
  event_count: 1,
  attempts: null,
  successes: null,
  dropped_count: 0,
  dropped_ranges: [],
  gaps: [],
  ...over,
});

describe("止める時間の時刻", () => {
  it("入力の値は Asia/Tokyo で読み書きする", () => {
    expect(fromInput("2026-12-25T00:00")?.toISOString()).toBe("2026-12-24T15:00:00.000Z");
    expect(toInput(new Date("2026-12-24T15:00:00Z"))).toBe("2026-12-25T00:00");
    expect(fromInput("")).toBeNull();
    expect(fromInput("2026-13-40T00:00")).toBeNull();
  });

  it("0 時ちょうどの終わりは前の日の 24:00 と書く（始まりは 0:00 のまま）", () => {
    expect(momentText("2026-12-24T15:00:00Z")).toBe("12/25 00:00");
    expect(momentText("2026-12-26T15:00:00Z", true)).toBe("12/26 24:00");
    expect(momentText("2026-12-26T06:05:00Z", true)).toBe("12/26 15:05");
  });
});

describe("止めている種類の読み方", () => {
  it("形の違う応答を「何も止めていない」と読まない", () => {
    expect(parseOpenPauses({ open: [] })).toEqual([]);
    expect(parseOpenPauses({})).toBeNull();
    expect(parseOpenPauses(null)).toBeNull();
    expect(parseOpenPauses({ open: [{ ...pause(), end_at: "x" }] })).toBeNull();
  });

  it("見出しの横は、いま止めている種類だけを重ねずに並べる", () => {
    expect(pauseLinkText({ open: null, failed: false })).toBe("収集を止める");
    expect(pauseLinkText({ open: [pause({ state: "scheduled" })], failed: false })).toBe("収集を止める");
    expect(pauseLinkText({ open: [pause({ kinds: ["pc_window", "location"] }), pause()], failed: false })).toBe("Ⅱ 止めている: 位置、PC のウィンドウ");
    expect(pauseLinkText({ open: [], failed: true })).toBe("止めているかを読み出せませんでした");
  });
});

describe("格子の停止の印と文字", () => {
  it("一部だけ止めた日は印と時刻を持ち、丸ごとの日は印だけ（時刻は状態の名前が言う）", () => {
    const part = cell({ stopped_ranges: [{ from: "10:00", to: "13:00" }] });
    expect([hasStopMark(part), stopNotes(part)]).toEqual([true, ["意図的な停止（10:00〜13:00）"]]);
    const full = cell({ state: "stopped", stopped_ranges: [{ from: "00:00", to: "24:00" }] });
    expect([hasStopMark(full), stopNotes(full)]).toEqual([true, []]);
  });

  it("途絶の日と、欄を返さない古いサーバの日には印が無い", () => {
    expect(hasStopMark(cell({ state: "outage", stopped_ranges: [] }))).toBe(false);
    expect([hasStopMark(cell({})), stopNotes(cell({}))]).toEqual([false, []]);
  });
});
