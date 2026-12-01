import { describe, expect, test } from "bun:test";
import { searchHelpEntries } from "./help-index.js";

describe("searchHelpEntries", () => {
  test("returns empty for blank queries and matches accent-insensitively", () => {
    expect(searchHelpEntries("")).toEqual([]);
    expect(searchHelpEntries("   ")).toEqual([]);
    const hits = searchHelpEntries("configuracion respaldo");
    expect(hits.length).toBeGreaterThan(0);
    expect(hits.some((h) => h.section === "settings" || h.section === "faq")).toBe(true);
  });
});
