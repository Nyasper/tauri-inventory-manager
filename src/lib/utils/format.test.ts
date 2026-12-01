import { describe, expect, test } from "bun:test";
import { formatDateTime, formatDay, formatNumber } from "./format.js";

describe("format helpers", () => {
  test("formats numbers and handles empty/invalid dates safely", () => {
    expect(formatNumber(0)).toBe("0");
    expect(formatDateTime(null)).toBe("—");
    expect(formatDateTime("not-a-date")).toBe("not-a-date");
    expect(formatDateTime("2026-05-10 14:30:00")).not.toBe("—");
    expect(formatDay("")).toBe("—");
    expect(formatDay("2026-05-10")).not.toBe("—");
  });
});
