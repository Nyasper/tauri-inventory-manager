import { describe, expect, test } from "bun:test";
import { getStockStatus, resolveProductStockStatus } from "./stock.js";

describe("stock status helpers", () => {
  test("classifies stock boundaries accurately", () => {
    expect(getStockStatus(0, 5, 20)).toBe("out");
    expect(getStockStatus(-1, 5, 20)).toBe("out");
    expect(getStockStatus(1, 5, 20)).toBe("low");
    expect(getStockStatus(5, 5, 20)).toBe("low");
    expect(getStockStatus(6, 5, 20)).toBe("medium");
    expect(getStockStatus(20, 5, 20)).toBe("medium");
    expect(getStockStatus(21, 5, 20)).toBe("high");
  });

  test("prefers per-product thresholds over global defaults", () => {
    expect(
      resolveProductStockStatus(
        { stock: 8, stock_low_threshold: 10, stock_medium_threshold: 30 },
        5,
        20,
      ),
    ).toBe("low");

    expect(
      resolveProductStockStatus(
        { stock: 8, stock_low_threshold: null, stock_medium_threshold: null },
        5,
        20,
      ),
    ).toBe("medium");
  });
});
