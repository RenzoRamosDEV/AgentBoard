import { describe, expect, it } from "vitest";
import { todayRanges } from "../today";

describe("todayRanges", () => {
  it("hoy desde las 00:00 y ayer hasta la misma hora", () => {
    const now = new Date(2026, 8, 27, 14, 0, 0).getTime();
    const r = todayRanges(now);
    expect(new Date(r.today)).toEqual(new Date(2026, 8, 27));
    expect(new Date(r.yesterday)).toEqual(new Date(2026, 8, 26));
    expect(new Date(r.sameTimeYesterday)).toEqual(new Date(2026, 8, 26, 14, 0, 0));
  });
});
