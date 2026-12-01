import { describe, expect, test } from "bun:test";
import { MAX_QUANTITY, parseQuantityInput, roundQuantity } from "./number.js";

describe("roundQuantity", () => {
  test("rounds integers and 6-decimal floats", () => {
    expect(roundQuantity(3.6, true)).toBe(4);
    expect(roundQuantity(1.2345678, false)).toBe(1.234568);
    expect(roundQuantity(0.1 + 0.2, false)).toBe(0.3);
  });
});

describe("parseQuantityInput", () => {
  test("treats blank text as empty without error", () => {
    expect(parseQuantityInput("")).toEqual({ value: null, error: "" });
    expect(parseQuantityInput("   ")).toEqual({ value: null, error: "" });
  });

  test("parses valid integers and rejects decimal/thousand separators in integer mode", () => {
    expect(parseQuantityInput("1000", { integer: true })).toEqual({ value: 1000, error: "" });
    expect(parseQuantityInput("1.000", { integer: true }).value).toBeNull();
    expect(parseQuantityInput("1.000", { integer: true }).error).not.toBe("");
    expect(parseQuantityInput("12,5", { integer: true }).value).toBeNull();
  });

  test("parses comma and dot decimals up to 6 places", () => {
    expect(parseQuantityInput("12,5")).toEqual({ value: 12.5, error: "" });
    expect(parseQuantityInput("0.123456")).toEqual({ value: 0.123456, error: "" });
    expect(parseQuantityInput("0.1234567").value).toBeNull();
    expect(parseQuantityInput("0.1234567").error).toContain("6");
  });

  test("enforces MAX_QUANTITY upper bound and rejects non-numeric strings", () => {
    expect(parseQuantityInput(String(MAX_QUANTITY))).toEqual({ value: MAX_QUANTITY, error: "" });
    expect(parseQuantityInput(String(MAX_QUANTITY + 1)).value).toBeNull();
    expect(parseQuantityInput("abc").value).toBeNull();
    expect(parseQuantityInput(".").value).toBeNull();
  });
});
