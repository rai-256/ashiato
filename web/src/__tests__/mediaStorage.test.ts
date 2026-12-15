// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { describe, expect, it } from "vitest";
import { daysLeftLabel, durationLabel, gbLabel, levelLabel, missingReasonLabel, sourceLabel, STORAGE_DOC, tooLargeLine } from "../mediaStorage";

describe("原本の置き場の文言", () => {
  it("量は 1024 の 3 乗の GB で小数 1 桁", () => {
    expect(gbLabel(1024 ** 3)).toBe("1.0 GB");
    expect(gbLabel(1.55 * 1024 ** 3)).toBe("1.6 GB");
    expect(gbLabel(0)).toBe("0.0 GB");
  });

  it("残り日数は整数の日数・見積もりのときだけ印が付く", () => {
    expect(daysLeftLabel(120, false)).toBe("あと 120 日");
    expect(daysLeftLabel(120, true)).toBe("あと 120 日（見積もり）");
  });

  it("減っていない・もう割っているは日数にしない", () => {
    expect(daysLeftLabel(null, true)).toBe("（減っていません）");
    expect(daysLeftLabel(0, true)).toBe("（もう割っています）");
  });

  it("レベルごとの文言があり、知らないレベルは名前を出す", () => {
    expect(levelLabel("ok")).toBe("空きに余裕があります");
    expect(levelLabel("refusing")).toContain("断っています");
    expect(levelLabel("backup_stopped")).toContain("バックアップ");
    expect(levelLabel("soon")).toContain("少なく");
    expect(levelLabel("zzz")).toContain("zzz");
  });

  it("欠けの理由は日本語・知らない理由はそのまま", () => {
    expect(missingReasonLabel("too_large")).toBe("大きすぎた");
    // spec の Scenario の語のまま（code.md R33）
    expect(missingReasonLabel("vanished")).toBe("端末から消えた");
    expect(missingReasonLabel("new_reason")).toBe("new_reason");
  });

  it("原本を持つ 4 つのソースはどれも日本語の名前で出る", () => {
    // 返すソースはサーバの ORIGINAL_SOURCES（media.rs）と同じ 4 つ（code.md R24）
    for (const s of ["c01-photo", "c01-screenshot", "c01-image", "c01-video"]) {
      expect(sourceLabel(s)).not.toBe(s);
    }
    expect(sourceLabel("c01-screenshot")).toBe("スクリーンショット");
    expect(sourceLabel("c01-image")).toBe("カメラ以外の画像");
    expect(sourceLabel("zzz")).toBe("zzz");
  });

  it("動画の長さと送れない動画の行", () => {
    expect(durationLabel(125_000)).toBe("2 分 5 秒");
    expect(durationLabel(null)).toBe("不明");
    expect(tooLargeLine({ captured_at: "2026-12-01T03:04:00Z", size_bytes: 2 * 1024 ** 3, duration_ms: 60_000 })).toBe(
      "2026-12-01 12:04 撮影 / 2.0 GB / 1 分 0 秒",
    );
  });

  it("手順の文書の名前", () => {
    expect(STORAGE_DOC).toBe("docs/storage.md");
  });
});
