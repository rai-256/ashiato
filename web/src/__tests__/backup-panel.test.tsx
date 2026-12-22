// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { BackupPanel } from "../BackupPanel";
import { needsPassword, type BackupSettings } from "../backup";
import { parseServerAlerts, serverAlertText } from "../serverAlerts";

const settings: BackupSettings = {
  local: { enabled: true, off_since: null, frequency: "daily", hour: 2, full_weekday: "sun", encrypt: true, place: "default" },
  offsite: { enabled: true, off_since: null, url: "rest:https://backup.example/repo", password_set: true, key_fingerprint: "ab12cd34" },
  retained: [],
  settings_changeable: true,
};
const status = {
  local: { enabled: true, off_since: null, schedule: null, next_due: "2026-12-16T17:00:00Z", taking: null, now_pending: false },
  last_success: { at: "2026-12-15T17:00:00Z", kind: "incremental", place: "default" },
  offsite: { enabled: true, off_since: null, last_sent: { at: "2026-12-14T02:00:00Z", kind: "full" }, sending: null, status: "ok", key_fingerprint: "ab12cd34" },
};

const response = (body: unknown): Response => ({ ok: true, status: 200, json: () => Promise.resolve(body) } as Response);

describe("設定のバックアップの節", () => {
  beforeEach(() => {
    vi.stubGlobal("fetch", vi.fn((path: string, init?: RequestInit) => {
      if (path === "/api/backup/settings") return Promise.resolve(response(settings));
      if (path === "/api/backup-status") return Promise.resolve(response(status));
      if (path === "/api/backup/drives") return Promise.resolve(response([]));
      if (init?.method === "PUT") return Promise.resolve(response({ ok: true }));
      return Promise.resolve(response({ ok: true }));
    }));
  });
  afterEach(() => vi.unstubAllGlobals());

  // Scenario: 設定画面に、書き出しの次にバックアップの節があり、状態が 2 行で出る
  it("状態を2行で表示する", async () => {
    render(<BackupPanel />);
    expect(await screen.findByRole("heading", { name: "バックアップ" })).toBeTruthy();
    expect(screen.getByTestId("backup-status-local").textContent).toContain("最後に取れた 12/16 02:00");
    expect(screen.getByTestId("backup-status-offsite").textContent).toContain("最後に送れた 12/14 の完全");
  });

  // Scenario: 予定を変えて保存すると、パスワードを聞かずに保存される
  it("予定だけの変更はパスワードを聞かず保存する", async () => {
    render(<BackupPanel />);
    await screen.findByRole("heading", { name: "バックアップ" });
    fireEvent.change(screen.getByLabelText("始まりの時刻"), { target: { value: "4" } });
    fireEvent.click(screen.getByRole("button", { name: "保存" }));
    await waitFor(() => expect(screen.getByText("保存しました。次の回から効きます")).toBeTruthy());
    expect(screen.queryByLabelText("ログインのパスワード")).toBeNull();
  });

  // Scenario: 切って保存すると、パスワードを聞いてから保存し、先頭に切っていることが出る
  it("切る変更はパスワードを求める", async () => {
    render(<BackupPanel />);
    await screen.findByRole("heading", { name: "バックアップ" });
    fireEvent.click(screen.getByLabelText("拠点内のバックアップを入れる"));
    fireEvent.click(screen.getByRole("button", { name: "保存" }));
    expect(screen.getByText("この変更にはログインのパスワードが要ります")).toBeTruthy();
    expect(screen.getByLabelText("ログインのパスワード").getAttribute("type")).toBe("password");
  });

  // 予定と入切の置き場が壊れていても節を出し、保存し直せば書き直すことを知らせる（design D18・code.md R3）
  it("予定と入切を読めないときは、既定の値で書き直すことを知らせる", async () => {
    vi.stubGlobal("fetch", vi.fn((path: string) => {
      if (path === "/api/backup/settings") return Promise.resolve(response({ ...settings, controls_unreadable: true }));
      if (path === "/api/backup-status") return Promise.resolve(response(status));
      return Promise.resolve(response([]));
    }));
    render(<BackupPanel />);
    expect((await screen.findByTestId("backup-controls-unreadable")).textContent).toContain("予定と入切の設定を読めません");
    expect(screen.getByRole("button", { name: "保存" })).toBeTruthy();
  });

  it("予定と入切を読めるときは、読めない知らせを出さない", async () => {
    render(<BackupPanel />);
    await screen.findByRole("heading", { name: "バックアップ" });
    expect(screen.queryByTestId("backup-controls-unreadable")).toBeNull();
  });

  it.each([
    ["local off", "local", { local: { enabled: false } }, true],
    ["local encryption off", "local", { local: { encrypt: false } }, true],
    ["local place changed", "local", { local: { place: "E:" } }, true],
    ["offsite off", "offsite", { offsite: { enabled: false } }, true],
    ["offsite url changed", "offsite", { offsite: { url: "rest:https://new.example/repo" } }, true],
    ["schedule changed", "local", { local: { hour: 4 } }, false],
    ["offsite password only", "offsite", { offsite: { password_set: true } }, false],
  ] as const)("%s の変更だけが needsPassword を %s にする", (_name, kind, change, expected) => {
    const next = structuredClone(settings);
    if (kind === "local") Object.assign(next.local, change.local);
    else Object.assign(next.offsite, change.offsite);
    expect(needsPassword(kind, settings, next)).toBe(expected);
  });

  it("サーバ異常帯の5種類の文言を組み立てる", () => {
    const kinds = ["backup_off", "backup_off_long", "offsite_off", "offsite_off_long", "offsite_no_source"] as const;
    const body = { status: "ready", alerts: kinds.map((kind, alert_id) => ({ alert_id, domain: kind.startsWith("offsite") ? "offsite" : "backup", kind, last_success_at: "2026-12-10T00:00:00Z" })) };
    expect((parseServerAlerts(body) ?? []).map(serverAlertText)).toEqual([
      "拠点内のバックアップを切っています（12/10 09:00 から取っていません。設定のバックアップで入れ直せます）",
      "拠点内のバックアップを切っています（12/10 09:00 から取っていません。設定のバックアップで入れ直せます）",
      "拠点外へのバックアップを切っています（12/10 09:00 から送っていません。設定のバックアップで入れ直せます）",
      "拠点外へのバックアップを切っています（12/10 09:00 から送っていません。設定のバックアップで入れ直せます）",
      "拠点外へ送る新しい写しがありません（拠点内のバックアップを 12/10 09:00 から切っているので、拠点外へ送る写しが増えません）",
    ]);
  });

  it("今すぐ取るが拒否されたら理由を表示し、もう一度押せる", async () => {
    vi.stubGlobal("fetch", vi.fn((path: string, init?: RequestInit) => {
      if (path === "/api/backup/settings") return Promise.resolve(response(settings));
      if (path === "/api/backup-status") return Promise.resolve(response(status));
      if (path === "/api/backup/drives") return Promise.resolve(response([]));
      if (path === "/api/backup/take-now" && init?.method === "POST") {
        return Promise.resolve({ ok: false, status: 409, json: () => Promise.resolve({ error: "busy" }) } as Response);
      }
      return Promise.resolve(response({ ok: true }));
    }));
    render(<BackupPanel />);
    const button = await screen.findByRole("button", { name: "今すぐ取る" });
    fireEvent.click(button);
    await waitFor(() => expect(screen.getByRole("status").textContent).toContain("いまは別のバックアップを取っています"));
    expect(button.hasAttribute("disabled")).toBe(false);
  });

  it("切っている側の状態の行は、保存した値から「切っています（<日時> から）」と出す", async () => {
    const off: BackupSettings = { ...settings, local: { ...settings.local, enabled: false, off_since: "2026-12-10T00:00:00Z" }, offsite: { ...settings.offsite, enabled: false, off_since: "2026-12-11T00:00:00Z" } };
    vi.stubGlobal("fetch", vi.fn((path: string) => {
      if (path === "/api/backup/settings") return Promise.resolve(response(off));
      if (path === "/api/backup-status") return Promise.resolve(response(status));
      return Promise.resolve(response([]));
    }));
    render(<BackupPanel />);
    await screen.findByRole("heading", { name: "バックアップ" });
    expect(screen.getByTestId("backup-status-local").textContent).toBe("拠点内: 切っています（12/10 09:00 から）");
    expect(screen.getByTestId("backup-status-offsite").textContent).toBe("拠点外: 切っています（12/11 09:00 から）");
  });

  it("拠点外は、鍵か保管先が無ければ切っていても「設定されていません」と出す", async () => {
    const noKey: BackupSettings = { ...settings, offsite: { ...settings.offsite, enabled: false, off_since: "2026-12-11T00:00:00Z", key_fingerprint: null } };
    vi.stubGlobal("fetch", vi.fn((path: string) => {
      if (path === "/api/backup/settings") return Promise.resolve(response(noKey));
      if (path === "/api/backup-status") return Promise.resolve(response(status));
      return Promise.resolve(response([]));
    }));
    render(<BackupPanel />);
    await screen.findByRole("heading", { name: "バックアップ" });
    expect(screen.getByTestId("backup-status-offsite").textContent).toBe("拠点外: 設定されていません");
  });

  it.each([
    [400, { error: "place_unusable", reason: "permissions" }, "このドライブは置き場に使えません（権限を付けられません）"],
    [400, { error: "place_unusable", reason: "not_empty" }, "このドライブは置き場に使えません（ashiato のものでない中身があります）"],
    [429, {}, "しばらく待ってから試してください"],
    [500, { error: "not_saved" }, "保存できませんでした。設定は変わっていません"],
  ])("保存が %i で断られたら、理由を 1 行で出す", async (code, body, text) => {
    vi.stubGlobal("fetch", vi.fn((path: string, init?: RequestInit) => {
      if (init?.method === "PUT") return Promise.resolve({ ok: false, status: code, json: () => Promise.resolve(body) } as Response);
      if (path === "/api/backup/settings") return Promise.resolve(response(settings));
      if (path === "/api/backup-status") return Promise.resolve(response(status));
      return Promise.resolve(response([]));
    }));
    render(<BackupPanel />);
    fireEvent.change(await screen.findByLabelText("始まりの時刻"), { target: { value: "5" } });
    fireEvent.click(screen.getByRole("button", { name: "保存" }));
    expect(await screen.findByText(text)).toBeTruthy();
  });

  it("初回の読み込みに失敗したら読み込み中のままにせず理由を表示する", async () => {
    vi.stubGlobal("fetch", vi.fn(() => Promise.resolve({ ok: false, status: 503, json: () => Promise.resolve({}) } as Response)));
    render(<BackupPanel />);
    await waitFor(() => expect(screen.getByRole("status").textContent).toContain("読み込めませんでした"));
    expect(screen.queryByText("読み込み中…")).toBeNull();
  });
});
