// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { jstMoment } from "./archives";
import { msg } from "./messages";

/** `GET /media/storage` の応答（crates/server の `storage_watch.rs`。置き場のフォルダの場所は載らない）。 */
export type StorageLevel = "ok" | "soon" | "backup_stopped" | "refusing";

export type StorageLine = { kind: string; bytes: number; days_left: number | null };

export type StorageDrive = {
  name: string;
  roles: string[];
  total_bytes: number;
  free_bytes: number;
  lines: StorageLine[];
  daily_bytes: number;
  estimated: boolean;
  yearly_bytes: number;
};

export type TooLargeVideo = {
  captured_at: string | null;
  size_bytes: number | null;
  duration_ms: number | null;
};

export type StorageSource = {
  logical_source: string;
  records: number;
  record_bytes: number;
  originals_stored: { count: number; bytes: number } | null;
  originals_waiting: number | null;
  missing: { reason: string; count: number }[];
};

export type MediaStorage = {
  drives: StorageDrive[];
  yearly_guide_bytes: number;
  level: StorageLevel;
  refusing: { since: string; count: number } | null;
  too_large_videos: { count: number; items: TooLargeVideo[] };
  sources: StorageSource[];
};

/** 手順の文書の名前（レベルが `ok` でないときに出す）。 */
export const STORAGE_DOC = "docs/storage.md";

const GIB = 1024 ** 3;

/** GB（1024 の 3 乗。Windows の表示と同じ）で小数 1 桁。 */
export function gbLabel(bytes: number): string {
  return `${(bytes / GIB).toFixed(1)} GB`;
}

/** レベルの文言。知らないレベルは名前をそのまま出す（読み違えて「余裕」と言わない）。 */
export function levelLabel(level: string): string {
  const m = msg("mediaStorage");
  return m.level[level] ?? m.levelUnknown(level);
}

/** しきい値までの残り日数。`null` は減っていない・0 はもう割っている。見積もりのときは印を付ける。 */
export function daysLeftLabel(daysLeft: number | null, estimated: boolean): string {
  const m = msg("mediaStorage");
  if (daysLeft === null) return m.notDecreasing;
  if (daysLeft === 0) return m.passed;
  return m.daysLeft(daysLeft, estimated);
}

export function missingReasonLabel(reason: string): string {
  return msg("mediaStorage").missingReason[reason] ?? reason;
}

export function sourceLabel(logicalSource: string): string {
  return msg("mediaStorage").sourceName[logicalSource] ?? logicalSource;
}

/** 動画の長さ（`m 分 s 秒`）。 */
export function durationLabel(ms: number | null): string {
  if (ms === null) return msg("mediaStorage").unknownValue;
  const total = Math.round(ms / 1000);
  return msg("mediaStorage").duration(Math.floor(total / 60), total % 60);
}

/** 送れない大きい動画 1 本の行。 */
export function tooLargeLine(v: TooLargeVideo): string {
  const m = msg("mediaStorage");
  return m.tooLargeItem(
    v.captured_at === null ? m.unknownValue : jstMoment(v.captured_at),
    v.size_bytes === null ? m.unknownValue : gbLabel(v.size_bytes),
    durationLabel(v.duration_ms),
  );
}
