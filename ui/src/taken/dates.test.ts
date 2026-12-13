import { describe, expect, it } from "vitest";
import { changed, dayPattern, monthGrid, parseTime, readDay, secondsBetween, spanOf, writeDay } from "./dates";

describe("the date taken, changed", () => {
  it("moves and sets as the core does", () => {
    expect(changed({ kind: "shift", seconds: 86_400 + 60 }, "2024-05-21T14:30:12")).toBe("2024-05-22T14:31:12");
    expect(changed({ kind: "shift", seconds: -3600 }, "2024-01-01T00:30:00")).toBe("2023-12-31T23:30:00");
    expect(changed({ kind: "set", date: "2026-11-28", time: null }, "2024-05-21T14:30:12")).toBe("2026-11-28T14:30:12");
    expect(changed({ kind: "set", date: "2026-11-28", time: "16:42" }, "2024-05-21T14:30:12")).toBe("2026-11-28T16:42:00");
    expect(secondsBetween("2024-05-21T14:30:12", "2024-05-22T14:31:12")).toBe(86_460);
    expect(spanOf(-90_061)).toEqual({ days: 1, hours: 1, minutes: 1, seconds: 1 });
  });

  it("reads a time as people type it", () => {
    expect(parseTime("16:42")).toBe("16:42");
    expect(parseTime("9.05")).toBe("09:05");
    expect(parseTime("1642")).toBe("16:42");
    expect(parseTime("24:00")).toBeNull();
    expect(parseTime("noon")).toBeNull();
  });

  it("reads and writes a day in the region's order", () => {
    const british = dayPattern("en-GB");
    expect(writeDay("2026-11-28", british)).toBe("28/11/2026");
    expect(readDay("28.11.2026", british)).toBe("2026-11-28");
    expect(readDay("31/02/2026", british)).toBeNull();
    expect(readDay("28/11/26", british)).toBeNull();
    const american = dayPattern("en-US");
    expect(writeDay("2026-11-28", american)).toBe("11/28/2026");
    expect(readDay("11/28/2026", american)).toBe("2026-11-28");
    expect(writeDay("2026-11-28", dayPattern("de-DE"))).toBe("28.11.2026");
  });

  it("lays a month out from Monday", () => {
    const november = monthGrid(2026, 10);
    expect(november).toHaveLength(42);
    // 1 November 2026 is a Sunday: six days of October come first.
    expect(november[0]).toEqual({ day: "2026-10-26", inMonth: false });
    expect(november[6]).toEqual({ day: "2026-11-01", inMonth: true });
  });
});
