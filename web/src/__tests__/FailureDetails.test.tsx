import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { FailureDetails } from "../FailureDetails";

describe("FailureDetails", () => {
  it("keeps the user-facing message visible and hides the error name until details are opened", () => {
    render(<FailureDetails message="読み出せませんでした。失われていません。" why="status_500" />);

    expect(screen.getByText("読み出せませんでした。失われていません。").parentElement?.textContent).toContain("status_500");
    expect(screen.getByText("詳しく")).toBeTruthy();
    expect(screen.getByText("status_500")).toBeTruthy();
    expect(screen.getByText("詳しく").closest("details")?.open).toBe(false);
  });
});
