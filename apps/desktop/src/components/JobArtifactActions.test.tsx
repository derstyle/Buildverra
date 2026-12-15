import { describe, expect, it } from "vitest";
import { jobArtifactMatches } from "./JobArtifactActions";
const base = {run_id:"123",attempt:"1",name:"Buildverra",bytes:42,path:"C:\\archive\\Buildverra_0.0.10_x64_en-US.msi"};
const url = "https://github.com/derstyle/Buildverra-Lab/actions/runs/123/job/99";
describe("job artifact matching",()=>{
  it("recognizes 0.09 and future self-build versions",()=>{
    expect(jobArtifactMatches(base,url,"self_build_010")).toBe(true);
    expect(jobArtifactMatches({...base,path:"Buildverra_0.0.9_x64_en-US.msi"},url,"self_build_009")).toBe(true);
    expect(jobArtifactMatches({...base,path:"Buildverra_0.0.100_x64_en-US.msi"},url,"self_build_100")).toBe(true);
  });
  it("rejects other runs, versions, repositories and executable extensions",()=>{
    expect(jobArtifactMatches({...base,run_id:"124"},url,"self_build_010")).toBe(false);
    expect(jobArtifactMatches(base,url,"self_build_009")).toBe(false);
    expect(jobArtifactMatches(base,url.replace("derstyle/Buildverra-Lab","other/project"),"self_build_010")).toBe(false);
    expect(jobArtifactMatches({...base,path:base.path+".exe"},url,"self_build_010")).toBe(false);
  });
});
