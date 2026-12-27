// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { expect, it } from "vitest";
import { parseServerAlerts, serverAlertText } from "../serverAlerts";

const alert = (kind: string, domain: string, at: string | null = null): unknown => ({
  status: "ready",
  alerts: [{ alert_id: 1, domain, kind, since: "2026-12-12T18:00:00Z", last_success_at: at }],
});
const texts = (body: unknown): string[] => (parseServerAlerts(body) ?? []).map(serverAlertText);

it("原本の確かめの異常を帯の文にし、領域の違う件は飛ばす", () => {
  expect(texts(alert("originals_mismatch", "originals"))[0]).toContain("「原本の確かめ」に一覧");
  expect(texts(alert("originals_unreadable", "originals_check"))[0]).toContain("置き場を読めません");
  expect(texts(alert("originals_check_stale", "originals_check", "2026-12-12T18:00:00Z"))[0]).toContain("12/13 03:00");
  expect(texts(alert("originals_mismatch", "backup"))).toEqual([]);
});
