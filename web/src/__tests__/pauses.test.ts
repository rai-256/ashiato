// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { describe, expect, it } from "vitest";
import { hasStopMark, stopNotes, type DayCell } from "../coverage";
import { daysBetween, fromInput, isLong, momentText, parseOpenPauses, pauseLinkText, spanText, toInput, type OpenPause } from "../pauses";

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
    const now = new Date("2026-12-24T00:00:00Z");
    expect(momentText("2026-12-24T15:00:00Z", false, now)).toBe("12/25 00:00");
    expect(momentText("2026-12-26T15:00:00Z", true, now)).toBe("12/26 24:00");
    expect(momentText("2026-12-26T06:05:00Z", true, now)).toBe("12/26 15:05");
  });

  it("今年でない時刻には年を付ける。今年かどうかは日本の年で見る", () => {
    const now = new Date("2026-12-31T14:59:00Z"); // 日本の 2026-12-31 23:59
    expect(momentText("2037-01-03T01:00:00Z", true, now)).toBe("2037/1/3 10:00");
    expect(momentText("2026-12-31T15:00:00Z", false, now)).toBe("2027/1/1 00:00");
    // 大晦日の 24:00 は、まだ今年
    expect(momentText("2026-12-31T15:00:00Z", true, now)).toBe("12/31 24:00");
    expect(momentText("2026-12-31T14:00:00Z", true, new Date("2026-12-31T15:00:00Z"))).toBe("2026/12/31 23:00");
  });

  it("7 日を超える停止だけを長いとし、一覧に残りか長さの日数を添える", () => {
    const now = new Date("2026-12-28T00:00:00Z");
    const [from, day] = [now.getTime(), 86_400_000];
    expect([isLong(from, from + 7 * day), isLong(from, from + 7 * day + 60_000)]).toEqual([false, true]);
    expect(daysBetween(from, from + 9.4 * day)).toBe(9);
    const long = { start_at: "2026-12-27T00:00:00Z", end_at: "2037-01-03T01:00:00Z" };
    expect(spanText(pause(long), now)).toBe("12/27 09:00 〜 2037/1/3 10:00（あと約 3659 日）");
    expect(spanText(pause({ ...long, state: "scheduled" }), now)).toBe("12/27 09:00 〜 2037/1/3 10:00（約 3660 日間）");
    expect(spanText(pause(long), new Date("2037-01-02T20:00:00Z"))).toBe("2026/12/27 09:00 〜 1/3 10:00"); // 残り 5 時間
    expect(spanText(pause({ start_at: "2026-12-27T00:00:00Z", end_at: "2026-12-28T03:00:00Z" }), now)).toBe("12/27 09:00 〜 12/28 12:00");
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
