// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { RestoreTrial } from "../RestoreTrial";
import type { RestoreTrialStatus } from "../backup";
import { parseServerAlerts, serverAlertText } from "../serverAlerts";

const never: RestoreTrialStatus = { ready: true, due: true, next_due: null, running_since: null, last_success: null, last_failure: null };
const success = { at: "2026-12-01T01:00:00Z", copy_taken_at: "2026-11-28T17:00:00Z", records: 12345 };
const state = (): string => screen.getByTestId("restore-trial-state").textContent ?? "";

afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

describe("戻せるかの試しの文面", () => {
  it("一度も試していない・まだ写しが無い・戻せた・また試す時期を言い分ける", () => {
    const { unmount } = render(<RestoreTrial initial={never} />);
    expect(state()).toBe("戻せるかの試し: まだ試していません");
    unmount();
    const noCopy = render(<RestoreTrial initial={{ ...never, ready: false }} />);
    expect(state()).toContain("まだ無いので、試せません");
    expect(screen.queryByRole("button")).toBeNull();
    noCopy.unmount();
    const done = render(<RestoreTrial initial={{ ...never, due: false, next_due: "2027-06-01T01:00:00Z", last_success: success }} />);
    expect(state()).toBe("戻せるかの試し: 2026/12/1 に戻せました（11/29 02:00 の写しに 12,345 件の記録）・次は 2027/6/1 から");
    done.unmount();
    render(<RestoreTrial initial={{ ...never, next_due: "2027-06-01T01:00:00Z", last_success: success }} />);
    expect(state()).toContain("・試す時期です");
  });

  it("空きが足りないときは、要る空きといまの空きを出す", () => {
    render(<RestoreTrial initial={{ ...never, last_failure: { at: "2026-12-01T01:00:00Z", reason: "no_space", needed_bytes: 50_000_000_001, free_bytes: 30_900_000_000 } }} />);
    expect(screen.getByTestId("restore-trial-failure").textContent).toContain("空きが足りません（要る空き 51 GB・いまの空き 30 GB）");
  });

  it("知らない理由でも、戻せなかったことは出す", () => {
    render(<RestoreTrial initial={{ ...never, last_failure: { at: "2026-12-01T01:00:00Z", reason: "new_reason", needed_bytes: null, free_bytes: null } }} />);
    expect(screen.getByTestId("restore-trial-failure").textContent).toContain("戻せませんでした");
    expect(state()).toBe("戻せるかの試し: まだ戻せていません");
  });

  it("始められなければ理由を出し、打った字は残さない", async () => {
    vi.stubGlobal("fetch", vi.fn((path: string) => Promise.resolve(path === "/api/backup-status"
      ? { ok: true, status: 200, json: () => Promise.resolve({ restore_trial: never }) }
      : { ok: false, status: 400, json: () => Promise.resolve({ error: "invalid_key" }) })));
    render(<RestoreTrial initial={never} />);
    const input = screen.getByLabelText<HTMLInputElement>("紙に書いた暗号化の鍵");
    fireEvent.change(input, { target: { value: "MADE-UP" } });
    fireEvent.click(screen.getByRole("button", { name: "戻せるか試す" }));
    await waitFor(() => expect(screen.getByText(/鍵の形が違います/)).toBeTruthy());
    expect(input.value).toBe("");
    expect(document.body.innerHTML).not.toContain("MADE-UP");
  });

  it("帯は、一度も試していないときと前に戻せたときを言い分ける", () => {
    const line = (at: string | null, standing?: string): string[] => (parseServerAlerts({ status: "ready", alerts: [{ alert_id: 1, domain: "restore_trial", kind: "restore_trial_due", last_success_at: at, trial_standing: standing }] }) ?? []).map(serverAlertText);
    expect(line(null)).toEqual(["バックアップから戻せるか、試す時期です（まだ一度も試していません。設定のバックアップから試せます）"]);
    expect(line(null, "failed")).toEqual(["バックアップから戻せるか、試す時期です（まだ戻せていません。設定のバックアップから試せます）"]);
    expect(line(null, "replaced")).toEqual(["バックアップから戻せるか、試す時期です（保管先か鍵を替えてから、まだ試していません。設定のバックアップから試せます）"]);
    expect(line(null, "later")).toEqual(line(null));
    expect(line("2026-06-01T01:00:00Z")).toEqual(["バックアップから戻せるか、試す時期です（前に戻せたのは 6/1 10:00 です。設定のバックアップから試せます）"]);
  });
});
