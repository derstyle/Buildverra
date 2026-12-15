import { describe, expect, it } from "vitest";
import { elapsedLabel, elapsedClock, elapsedDial } from "./ProcessActivity";
describe("runner activity elapsed time",()=>{
  it("reports actual elapsed time",()=>expect(elapsedLabel("2026-12-15T18:00:00Z",Date.parse("2026-12-15T18:01:06Z"))).toBe("1m 06s"));
  it("does not invent elapsed time if timestamp is missing or invalid",()=>{expect(elapsedLabel(null,0)).toBe("—");expect(elapsedLabel("invalid",0)).toBe("—");});
  it("handles clock skew",()=>expect(elapsedLabel("2026-12-15T18:00:00Z",0)).toBe("0m 00s"));
});

describe("prominent build clock",()=>{
 const start="2026-12-15T18:00:00Z";
 it("uses fixed-width minutes and seconds",()=>expect(elapsedClock(start,Date.parse("2026-12-15T18:08:00Z"))).toBe("08:00"));
 it("includes hours for long builds",()=>expect(elapsedClock(start,Date.parse("2026-12-15T19:02:09Z"))).toBe("01:02:09"));
 it("does not invent a time",()=>expect(elapsedClock(null,0)).toBe("—"));
});

describe("stopwatch elapsed hands",()=>{it("maps elapsed minutes and seconds without implying completion",()=>expect(elapsedDial("2026-12-15T18:00:00Z",Date.parse("2026-12-15T18:15:30Z"))).toEqual({minute:93,second:180}));it("has no dial for missing time",()=>expect(elapsedDial(null,0)).toBeNull());});
