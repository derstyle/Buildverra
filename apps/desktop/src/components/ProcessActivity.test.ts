import { describe, expect, it } from "vitest";
import { elapsedLabel } from "./ProcessActivity";
describe("runner activity elapsed time",()=>{
  it("reports actual elapsed time",()=>expect(elapsedLabel("2026-12-15T18:00:00Z",Date.parse("2026-12-15T18:01:06Z"))).toBe("1m 06s"));
  it("does not invent elapsed time if timestamp is missing or invalid",()=>{expect(elapsedLabel(null,0)).toBe("—");expect(elapsedLabel("invalid",0)).toBe("—");});
  it("handles clock skew",()=>expect(elapsedLabel("2026-12-15T18:00:00Z",0)).toBe("0m 00s"));
});
