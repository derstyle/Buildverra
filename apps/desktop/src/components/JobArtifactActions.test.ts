import { describe, it, expect } from "vitest";
import type { LogEntry } from "../api/types";
import { distinctRunnerLogs, jobArtifactMatches } from "./JobArtifactActions";

function log(line: string, timestamp: string, runner_id = "runner-1"): LogEntry {
  return { line, timestamp, runner_id, stream: "stdout" };
}
describe("mirrored runner lifecycle logs", () => {
  const started = "2026-12-15 09:20:01Z: Running job: self_build_007";
  it("collapses two copies within the diagnostic polling interval", () => {
    expect(distinctRunnerLogs([log(started,"2026-12-15T09:20:01Z"),log(started,"2026-12-15T09:20:02Z")])).toHaveLength(1);
  });
  it("preserves repeated compiler lines", () => {
    expect(distinctRunnerLogs([log("Compiling crate","2026-12-15T09:20:01Z"),log("Compiling crate","2026-12-15T09:20:02Z")])).toHaveLength(2);
  });
  it("does not merge runner IDs or distant events", () => {
    expect(distinctRunnerLogs([log(started,"2026-12-15T09:20:01Z"),log(started,"2026-12-15T09:20:02Z","runner-2"),log(started,"2026-12-15T09:20:10Z")])).toHaveLength(3);
  });
});

describe("repository package identity",()=>{
  const artifact={run_id:"123",attempt:"1",name:"Postverra 0.5.70-preview81",bytes:1,path:"C:/archive/Postverra.msi",owner:"derstyle",repo:"Postverra",job_name:"local-build",review_only:true};
  it("matches the exact repository, run and job",()=>{
    expect(jobArtifactMatches(artifact,"https://github.com/derstyle/Postverra/actions/runs/123","local-build")).toBe(true);
    expect(jobArtifactMatches(artifact,"https://github.com/derstyle/Postverra/actions/runs/124","local-build")).toBe(false);
    expect(jobArtifactMatches(artifact,"https://github.com/derstyle/Other/actions/runs/123","local-build")).toBe(false);
    expect(jobArtifactMatches(artifact,"https://github.com/derstyle/Postverra/actions/runs/123","other-job")).toBe(false);
  });
});
