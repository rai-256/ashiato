// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
/**
 * 5 本の達成日数と分母、合否、確定か暫定か（tasks 8.6 / NFR-13 /
 * 深掘り 第 4 回 Q9, 第 5 回 Q18, 第 7 回 Q27）。
 */
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { AchievementPanel } from "../AchievementPanel";
import { achievement, FIVE } from "./fixtures";

describe("達成の表示", () => {
  // Scenario: 5 本の達成日数と合否が出る
  it("5 ソースそれぞれの達成日数と分母が数値で出る", () => {
    render(<AchievementPanel data={achievement()} />);
    const expected = [360, 355, 352, 351, 340];
    FIVE.forEach(([id], i) => {
      expect(screen.getByTestId(`achieved-${id}`).textContent).toBe(String(expected[i]));
      expect(screen.getByTestId(`denominator-${id}`).textContent).toBe("365");
    });
    expect(screen.getByRole("columnheader", { name: "動いていた日" })).toBeTruthy();
    expect(screen.getByRole("columnheader", { name: "対象の日" })).toBeTruthy();
    expect(screen.getByRole("columnheader", { name: "必要な日（95 %）" })).toBeTruthy();
    expect(screen.getByRole("table").getAttribute("aria-label")).toBe("収集が動いていた日数");
  });

  it("5 本すべてが対象の日の 95 % 以上かどうかが出る", () => {
    // 線は 346.75。340 が届かないので未達
    render(<AchievementPanel data={achievement()} />);
    expect(screen.getByTestId("verdict").getAttribute("data-verdict")).toBe("false");
    expect(screen.getByTestId("verdict").textContent).toContain("対象の日の 95 % に届かないソースがある");
    // 落ちたソースが分かる
    const failing = screen
      .getByTestId("achievement")
      .querySelector('[data-source="c02-browser-history"]');
    expect(failing?.getAttribute("data-met")).toBe("false");
  });

  it("必要な日はサーバの線を切り上げた整数で出る", () => {
    render(
      <AchievementPanel
        data={achievement({
          sources: achievement().sources.map((s, i) =>
            i === 0 ? { ...s, denominator: 95, threshold: 90.25 } : { ...s, denominator: 20, threshold: 19 },
          ),
        })}
      />,
    );
    expect(screen.getByTestId("threshold-c01-location").textContent).toBe("91");
    expect(screen.getByTestId("threshold-c01-app-usage").textContent).toBe("19");
  });

  it("対象の日が 0 のソースの必要な日はダッシュで出る", () => {
    const data = achievement();
    data.sources[0] = { ...data.sources[0], denominator: 0, threshold: 0 };
    render(<AchievementPanel data={data} />);
    expect(screen.getByTestId("threshold-c01-location").textContent).toBe("—");
    expect(screen.getByTestId("threshold-c01-location").textContent).not.toContain("0.00");
  });

  // Scenario: 全部の窓が閉じた日に確定する
  it("確定か暫定かが出る", () => {
    render(<AchievementPanel data={achievement()} />);
    expect(screen.getByTestId("confirmation").textContent).toBe("確定");
  });

  // Scenario: 暫定のときは確定までの残り日数が出る
  it("暫定のときは確定までの残り日数が出る", () => {
    render(
      <AchievementPanel data={achievement({ confirmed: false, days_until_confirmed: 65 })} />,
    );
    expect(screen.getByTestId("confirmation").textContent).toBe("暫定");
    expect(screen.getByTestId("until-confirmed").textContent).toContain("65");
  });

  // Scenario: 始まっていないソースがあると残り日数の代わりに理由が出る
  it("始まっていないソースがあると、残り日数の代わりに理由が出る", () => {
    render(
      <AchievementPanel
        data={achievement({
          confirmed: false,
          days_until_confirmed: null,
          confirms_on: null,
          not_started: ["c02-window", "c02-browser-history"],
        })}
      />,
    );
    const line = screen.getByTestId("until-confirmed").textContent ?? "";
    expect(line).not.toContain("あと");
    expect(line).toContain("収集を開始していない");
    expect(line).toContain("c02-window");
  });

  it("確定しているときは残り日数を出さない", () => {
    render(<AchievementPanel data={achievement()} />);
    expect(screen.queryByTestId("until-confirmed")).toBeNull();
  });
});
