import { describe, it, expect } from "vitest";
import { queueSummary } from "./PendingLabJobs";
describe("private Lab queue", () => {
  it("distinguishes queued jobs, running jobs and approval gates", () => {
    const result = queueSummary([
      {id:1,status:"queued"}, {id:2,status:"pending"}, {id:3,status:"in_progress"},
      {id:4,status:"waiting"}, {id:5,status:"completed"}, {id:6,status:"requested"},
      {id:7,status:"unexpected"}
    ]);
    expect(result.queued.map(r=>r.id)).toEqual([1,2,6]);
    expect(result.active.map(r=>r.id)).toEqual([3]);
    expect(result.waiting.map(r=>r.id)).toEqual([4]);
    expect(result.other.map(r=>r.id)).toEqual([7]);
  });
});

import { labProject, projectSource, matchesLabProjectJob } from "./PendingLabJobs";
import type { RunnerInfo } from "../api/types";
const bound = (repo:string, labels:string[]) => ({config:{repo_owner:"derstyle",repo_name:repo,mode:"app",labels}} as RunnerInfo);
describe("exclusive project binding",()=>{
  it("binds only the dedicated private executor to its source project",()=>{
    expect(projectSource(bound("Buildverra-Lab",["buildverra-lab"]))).toEqual({owner:"derstyle",repo:"Buildverra"});
    expect(projectSource(bound("Buildverra-Lab",["renderfarm-local"]))).toEqual({owner:"derstyle",repo:"RenderFarm-Studio"});
    expect(labProject(bound("RenderFarm-Studio",["renderfarm-local"]))).toBeNull();
    expect(labProject(bound("Buildverra-Lab",["renderfarm-local","buildverra-lab"]))).toBeNull();
  });
  it("does not display historical jobs from another project",()=>{
    expect(matchesLabProjectJob("buildverra","self_build_027")).toBe(true);
    expect(matchesLabProjectJob("buildverra","renderfarm_0923")).toBe(false);
    expect(matchesLabProjectJob("renderfarm","self_build_028")).toBe(false);
    expect(matchesLabProjectJob("renderfarm","renderfarm_0923")).toBe(true);
  });
});
