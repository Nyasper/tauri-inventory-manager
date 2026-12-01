import { describe, expect, test } from "bun:test";
import { normalizeSearch } from "./search.js";

describe("normalizeSearch", () => {
  test("strips diacritics, lowercases, and collapses whitespace", () => {
    expect(normalizeSearch("  Café   Molido  ")).toBe("cafe molido");
    expect(normalizeSearch("AZÚCAR ÁCIDO ÑANDÚ")).toBe("azucar acido nandu");
    expect(normalizeSearch("")).toBe("");
  });
});
