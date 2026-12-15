import { describe, expect, it } from "vitest";
import type { RunnerInfo } from "../api/types";
import { canInstallUpdate } from "./JobArtifactActions";
const runner=(state:RunnerInfo["state"], pid:number|null, mode="app", current_job:string|null=null):RunnerInfo=>({
  config:{id:"test",name:"test",repo_owner:"owner",repo_name:"repo",labels:[],mode,work_dir:"test"},
  state,pid,uptime_secs:0,jobs_completed:0,jobs_failed:0,current_job,
});
describe("one-click update",()=>{
  it("allows stopped or idle app runners",()=>expect(canInstallUpdate([runner("offline",null),runner("online",42)],null)).toBe(true));
  it("rejects busy and inconsistent state",()=>{
    expect(canInstallUpdate([runner("busy",42,"app","build")],null)).toBe(false);
    expect(canInstallUpdate([runner("online",42,"app","build")],null)).toBe(false);
    expect(canInstallUpdate([runner("offline",42)],null)).toBe(false);
  });
  it("rejects active service runners or lost daemon connection",()=>{
    expect(canInstallUpdate([runner("online",42,"service")],null)).toBe(false);
    expect(canInstallUpdate([],"connection unavailable")).toBe(false);
  });
});
