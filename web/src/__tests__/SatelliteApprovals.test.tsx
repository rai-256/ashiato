// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/** 承認の欄の、取り消し・見送るの失敗が画面に出ること（確認のフォームの外でも理由を出す）。 */
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SatelliteApprovals } from "../SatelliteApprovals";
import type { Kind } from "../kinds";
import type { Satellite } from "../satellites";
import { SCHEMES } from "../tokens";

const registry: Kind[] = [{ name: "place", display_name: "場所", field_only: false, sources: [], fields: [] }];
const satellite = (state: "approved" | "pending"): Satellite => ({
  id: "s1",
  identifier: "dev.example.x",
  name: "x",
  builtin: false,
  registered_at: "2026-10-01T00:00:00Z",
  removed_at: null,
  credentials: [],
  kinds: [{ kind: "place", direction: "read", state, origin: null }],
  declared: true,
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function show(state: "approved" | "pending"): void {
  vi.stubGlobal("fetch", () => Promise.resolve({ ok: false, status: 409, json: () => Promise.resolve({ error: "conflict" }) } as Response));
  render(<SatelliteApprovals satellite={satellite(state)} registry={registry} colors={SCHEMES.dark} busy={false} onWorking={() => undefined} onChanged={() => Promise.resolve()} />);
}

describe("承認の欄の失敗", () => {
  it("取り消しが失敗したら、確認の外に理由を出す", async () => {
    show("approved");
    fireEvent.click(screen.getByRole("switch"));
    await waitFor(() => expect(screen.getByRole("alert").textContent).not.toBe(""));
    expect(screen.queryByTestId("approval-confirm")).toBeNull();
  });

  it("見送るが失敗したら、確認の外に理由を出す", async () => {
    show("pending");
    fireEvent.click(screen.getAllByRole("button").find((b) => b.getAttribute("role") !== "switch" && b.getAttribute("aria-expanded") === null)!);
    await waitFor(() => expect(screen.getByRole("alert").textContent).not.toBe(""));
  });

  it("取り消しを送っている間は、親に送っていることを知らせ、終われば戻す（R23）", async () => {
    let release: (r: Response) => void = () => undefined;
    vi.stubGlobal("fetch", () => new Promise<Response>((resolve) => (release = resolve)));
    const working: boolean[] = [];
    render(<SatelliteApprovals satellite={satellite("approved")} registry={registry} colors={SCHEMES.dark} busy={false} onWorking={(w) => working.push(w)} onChanged={() => Promise.resolve()} />);
    fireEvent.click(screen.getByRole("switch"));
    await waitFor(() => expect(working).toEqual([true]));
    release({ ok: false, status: 409, json: () => Promise.resolve({ error: "conflict" }) } as Response);
    await waitFor(() => expect(working).toEqual([true, false]));
  });
});
