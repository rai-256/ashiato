// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 承認待ちの帯（ST38 / design D10）の読み直しの順。読み直しが重なったとき、後から着いた古い答えで件数を戻さない（R14）。
 * jsdom は実寸を測らない —— 見るのは件数の文言だけ。
 */
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApprovalBand } from "../ApprovalBand";
import { APPROVALS_CHANGED } from "../satellites";

function res(body: unknown): Response {
  return { ok: true, status: 200, json: () => Promise.resolve(body) } as Response;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("承認待ちの帯", () => {
  it("先に出した読み直しの答えが後から着いても、後に出した読み直しの件数を残す（R14）", async () => {
    const pending: ((r: Response) => void)[] = [];
    vi.stubGlobal("fetch", () => new Promise<Response>((resolve) => pending.push(resolve)));
    render(<ApprovalBand />);
    // 開いたときの 1 本目と、承認の後の 2 本目を重ねて出す
    act(() => {
      window.dispatchEvent(new Event(APPROVALS_CHANGED));
    });
    await waitFor(() => expect(pending.length).toBe(2));
    // 新しい答え（0 件）が先に着き、古い答え（1 件）が後に着く
    await act(async () => {
      pending[1](res({ pending_total: 0, satellites: [] }));
      await Promise.resolve();
    });
    await act(async () => {
      pending[0](res({ pending_total: 1, satellites: [] }));
      await new Promise((r) => setTimeout(r, 0));
    });
    expect(screen.queryByTestId("approval-band")).toBeNull();
  });

  it("読み直しが読めなかったときは、前に読めた件数の帯を消さない（R23）", async () => {
    let fail = false;
    vi.stubGlobal("fetch", () => (fail ? Promise.reject(new Error("offline")) : Promise.resolve(res({ pending_total: 2, satellites: [] }))));
    render(<ApprovalBand />);
    await waitFor(() => expect(screen.getByTestId("approval-band")).toBeTruthy());
    const before = screen.getByTestId("approval-band").textContent;
    fail = true;
    await act(async () => {
      window.dispatchEvent(new Event(APPROVALS_CHANGED));
      await new Promise((r) => setTimeout(r, 0));
    });
    expect(screen.getByTestId("approval-band").textContent).toBe(before);
  });
});
