// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services

import { msg } from "./messages";

export type Frequency = "daily" | "every_12h" | "every_6h";
export type Weekday = "sun" | "mon" | "tue" | "wed" | "thu" | "fri" | "sat";

export type LocalBackupSettings = {
  enabled: boolean;
  off_since: string | null;
  frequency: Frequency;
  hour: number;
  full_weekday: Weekday;
  encrypt: boolean;
  place: string;
};
export type OffsiteBackupSettings = {
  enabled: boolean;
  off_since: string | null;
  url: string | null;
  password_set: boolean;
  key_fingerprint: string | null;
};
export type BackupSettings = {
  local: LocalBackupSettings;
  offsite: OffsiteBackupSettings;
  retained: { place: string; repository: string; unreachable?: boolean; notice?: string | null }[];
  settings_changeable: boolean;
  // 予定と入切の置き場を読めない（表示は既定の値。保存し直すとその値で書き直す。design D18）
  controls_unreadable?: boolean;
};
export type BackupDrive = {
  name: string;
  filesystem: string;
  total_bytes: number;
  free_bytes: number;
  kind: string;
  selectable: boolean;
  reason: string | null;
  place: string | null;
};
export type BackupStatus = {
  local: { enabled: boolean; off_since: string | null; next_due: string | null; taking: string | null; now_pending: boolean };
  last_success: { at: string; kind: "incremental" | "full"; place: "default" | "chosen" } | null;
  offsite: { enabled: boolean; off_since: string | null; last_sent: { at: string; kind: string } | null; sending: unknown; status: string; key_fingerprint: string | null };
  restore_trial?: RestoreTrialStatus;
};
export type RestoreTrialStatus = {
  ready: boolean;
  due: boolean;
  next_due: string | null;
  running_since: string | null;
  last_success: { at: string; copy_taken_at: string; records: number } | null;
  last_failure: { at: string; reason: string; needed_bytes: number | null; free_bytes: number | null } | null;
  /** まだ戻せていない訳。前の版のサーバは返さない。 */
  standing?: string | null;
};

export type SaveKind = "local" | "offsite";

export function needsPassword(kind: SaveKind, current: BackupSettings, draft: BackupSettings): boolean {
  if (kind === "local") {
    return (!draft.local.enabled && current.local.enabled) ||
      (!draft.local.encrypt && current.local.encrypt) ||
      draft.local.place !== current.local.place;
  }
  return (!draft.offsite.enabled && current.offsite.enabled) || draft.offsite.url !== current.offsite.url;
}

export function dateTime(value: string | null | undefined): string {
  if (value === null || value === undefined) return "";
  return new Intl.DateTimeFormat("ja-JP", { timeZone: "Asia/Tokyo", month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit", hour12: false }).format(new Date(value));
}

/** 年の入る日付（半年先など、年をまたぐ日に使う）。 */
export function dateWithYear(value: string): string {
  return new Intl.DateTimeFormat("ja-JP", { timeZone: "Asia/Tokyo", year: "numeric", month: "numeric", day: "numeric" }).format(new Date(value));
}

export function dateOnly(value: string | null | undefined): string {
  if (value === null || value === undefined) return "";
  return new Intl.DateTimeFormat("ja-JP", { timeZone: "Asia/Tokyo", month: "numeric", day: "numeric" }).format(new Date(value));
}

export function driveLabel(drive: BackupDrive): string {
  const free = Math.floor(drive.free_bytes / 1_000_000_000);
  const total = Math.floor(drive.total_bytes / 1_000_000_000);
  const m = msg("settings").backup;
  const kind = drive.kind === "external" ? m.kindExternal : drive.kind === "network" ? m.kindNetwork : "";
  return m.drive(drive.name, drive.filesystem, free, total, kind);
}
