// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { SiteNav } from "../SiteNav";

const TODAY = "2026-09-15";

describe("SiteNav", () => {
  // Scenario: どの画面にも同じ 4 つの行き先が同じ順で並ぶ
  it("4つの行き先を指定された順で描く", () => {
    render(<SiteNav hash="#/feel" today={TODAY} />);
    const links = screen.getByRole("navigation").querySelectorAll("a");
    expect(Array.from(links).map((link) => [link.textContent, link.getAttribute("href")])).toEqual([
      ["今日", "#/day/"],
      ["稼働状況", "#/coverage"],
      ["マスタ管理", "#/master"],
      ["設定", "#/settings"],
    ]);
  });

  // Scenario: 今いる画面はリンクでなく、太字と下線で出る
  it.each([
    ["#/day/", "今日"],
    ["#/day/2026-09-15", "今日"],
    // Root が今日の 1 日の画面を出すアドレスは、どれも「今日」を現在地にする（review/code.md R35）
    ["#/day/2026-09-15/", "今日"],
    ["#/day/abc", "今日"],
    ["#/day", "今日"],
    ["#/", "今日"],
    ["", "今日"],
    ["#/coverage", "稼働状況"],
    ["#/master", "マスタ管理"],
    ["#/master/places", "マスタ管理"],
    ["#/settings", "設定"],
    ["#/settings/satellites", "設定"],
  ])("%sでは%sを現在地にする", (hash, label) => {
    render(<SiteNav hash={hash} today={TODAY} />);
    const current = screen.getByText(label, { selector: "span[aria-current='page']" });
    expect(current.getAttribute("style")).toContain("font: 600");
    expect(current.getAttribute("style")).toContain("text-decoration: underline");
    expect(screen.getByRole("navigation").querySelectorAll("a")).toHaveLength(3);
  });

  // Scenario: 過去の日を見ているときは「今日」で今日へ戻れる
  // Scenario: 暦に無い日付と気分を書く画面では 4 つともリンク
  it.each(["#/day/2026-09-14", "#/day/2026-13-45", "#/feel", "#/feel/2026-09-15"])(
    "%sでは4つともリンクにする",
    (hash) => {
      render(<SiteNav hash={hash} today={TODAY} />);
      expect(screen.getByRole("navigation").querySelectorAll("a")).toHaveLength(4);
    },
  );
});
