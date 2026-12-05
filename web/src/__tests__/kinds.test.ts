// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 承認の欄の並べ方と、承認待ちの件数・帯の文（ST38 / tasks 9.1 / design D9・D10）。
 * jsdom は実寸を測らない —— ここは並べ方と勘定だけ。画面は `web/e2e/st38-approvals.spec.ts`。
 */
import { describe, expect, it } from "vitest";
import { arrangeKinds, foreignFieldKinds, pendingCount, type Kind } from "../kinds";
import { bandText, type KindState } from "../satellites";

const k = (name: string, sources: string[] = [], fields: { source: string }[] = []): Kind => ({
  name,
  display_name: name,
  field_only: false,
  sources: sources.map((s) => ({ logical_source: s, display_name: s, reassignable: false })),
  fields: fields.map((f) => ({ source: f.source, part: "raw", path: "x" })),
});
const REGISTRY = [k("location"), k("stay"), k("place")];
const row = (kind: string, direction: "read" | "write", state: KindState["state"]): KindState => ({
  kind,
  direction,
  state,
  origin: direction === "write" ? "authored" : null,
});

describe("承認の欄の並べ方", () => {
  it("承認待ちのある種類が頭に来て、中は登録簿の順、種類の中は読む → 書く", () => {
    const states = [row("location", "read", "approved"), row("place", "write", "pending"), row("stay", "read", "pending"), row("place", "read", "pending")];
    const g = arrangeKinds(states, REGISTRY);
    expect(g.map((x) => x.kind)).toEqual(["stay", "place", "location"]);
    expect(g[1]!.rows.map((r) => r.direction)).toEqual(["read", "write"]);
    expect(g.map((x) => x.pending)).toEqual([1, 2, 0]);
  });

  it("承認待ちが無ければ登録簿の順のまま、登録簿に無い名前は後ろ", () => {
    const g = arrangeKinds([row("zzz", "read", "approved"), row("place", "read", "approved"), row("location", "read", "dismissed")], REGISTRY);
    expect(g.map((x) => x.kind)).toEqual(["location", "place", "zzz"]);
  });

  it("承認待ちの件数は向きごとに数え、見送りと承認していないは数えない", () => {
    const states = [row("location", "read", "approved"), row("stay", "read", "pending"), row("place", "read", "pending"), row("place", "write", "pending"), row("stay", "write", "dismissed"), row("person", "read", "not_approved")];
    expect(pendingCount(states)).toBe(3);
  });
});

describe("承認待ちの帯の文", () => {
  it("1 件以上なら件数つきの文、0 件なら帯を出さない", () => {
    const label = (n: string): string => `帯 ${n}`;
    expect(bandText(2, label)).toBe("帯 2");
    expect(bandText(1, label)).toBe("帯 1");
    expect(bandText(0, label)).toBeNull();
  });
});

describe("種類の中身にある、別の種類の欄", () => {
  it("中身の論理ソースに当たる欄を持つ別の種類だけが出る（前置きの `*` も当たる）", () => {
    const search = k("search-watch", ["c03-myactivity-youtube", "c03-chrome-history"]);
    const location = k("location", ["c01-gps"], [{ source: "c03-myactivity-*" }, { source: "c03-chrome-history" }]);
    const photoLocation = k("photo-location", [], [{ source: "c01-photo" }]);
    expect(foreignFieldKinds(search, [search, location, photoLocation])).toEqual(["location"]);
    expect(foreignFieldKinds(location, [search, location, photoLocation])).toEqual([]);
  });
});
