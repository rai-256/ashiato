// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 滞在の気分の欄の印の有無は、欄の記録の全部に印があるかで見る（ST24 / design D37（仮）・code.md R21）。
 * 印を付けた後に別の滞在が吸収されると、印の無い気分が同じ欄に入る。そのとき「出さない」と出さない。
 */
import { describe, expect, it } from "vitest";
import { stayFeelingMark, type DayFeelingLoad } from "../DayFeeling";
import type { Feeling, FeelingsDay } from "../feelings";

const feeling = (id: string, written_at: string, withheld: boolean, target_stay: string): Feeling => ({
  id,
  scales: [],
  note: null,
  written_at,
  ingested_at: written_at,
  phase: "after",
  target_stay,
  withheld,
  withheld_by: withheld ? "user" : null,
});

const load = (records: Feeling[]): DayFeelingLoad => {
  const day: FeelingsDay = {
    date: "2026-10-07",
    status: "recorded",
    day: { latest: { before: null, after: null }, records: [] },
    stays: [{ stay: "b", latest: { before: null, after: records[0] ?? null }, records }],
    stays_with_records: 1,
    hidden_stay_records: 0,
  };
  return { at: "ok", date: "2026-10-07", day, days: [day] };
};

describe("stayFeelingMark", () => {
  it("欄の全部に印があれば印ありで、新しい 1 件の識別子を返す", () => {
    const got = stayFeelingMark(load([feeling("new", "2026-10-07T16:00:00+09:00", true, "b"), feeling("old", "2026-10-07T12:00:00+09:00", true, "a")]), "b");
    expect(got).toEqual({ id: "new", withheld: true });
  });

  it("吸収された滞在の印の無い気分が混ざると、印ありと出さない", () => {
    const got = stayFeelingMark(load([feeling("new", "2026-10-07T16:00:00+09:00", false, "b"), feeling("old", "2026-10-07T12:00:00+09:00", true, "a")]), "b");
    expect(got).toEqual({ id: "new", withheld: false });
  });
});
