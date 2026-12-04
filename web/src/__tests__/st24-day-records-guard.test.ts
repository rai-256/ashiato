// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * `GET /day/records` の型の守りが、出さない印の 2 列の型も確かめる（ST24 / code.md R25）。
 */
import { describe, expect, it } from "vitest";
import { isDayRecords } from "../timeline";

const base = { id: "r1", kind: "foreground", source: "pc", start: "2026-09-07T10:00:00+09:00", tz_id: "Asia/Tokyo" };

describe("isDayRecords の印の列", () => {
  it("印の列が無い・真偽と既知の値・null なら通す", () => {
    expect(isDayRecords([base])).toBe(true);
    expect(isDayRecords([{ ...base, withheld: true, withheld_by: "user" }])).toBe(true);
    expect(isDayRecords([{ ...base, withheld: true, withheld_by: "user:span" }])).toBe(true);
    expect(isDayRecords([{ ...base, withheld: false, withheld_by: null }])).toBe(true);
  });

  it("withheld が真偽でなければ落とす", () => {
    expect(isDayRecords([{ ...base, withheld: "true" }])).toBe(false);
    expect(isDayRecords([{ ...base, withheld: 1 }])).toBe(false);
  });

  it("withheld_by が null でも既知の値でもなければ落とす", () => {
    expect(isDayRecords([{ ...base, withheld: true, withheld_by: "system" }])).toBe(false);
    expect(isDayRecords([{ ...base, withheld: true, withheld_by: 1 }])).toBe(false);
  });
});
