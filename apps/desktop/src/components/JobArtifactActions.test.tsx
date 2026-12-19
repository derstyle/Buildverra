import { describe, expect, it } from "vitest";
import { jobArtifactMatches, artifactInstallKind } from "./JobArtifactActions";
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

describe("project installation routing",()=>{
  const rf={...base,owner:"derstyle",repo:"RenderFarm-Studio",job_name:"renderfarm_0924",path:"RenderFarm_Studio_Windows_0.9.24.zip",review_only:true,package_kind:"zip" as const,local_preview_install:true};
  it("only exposes the verified local-preview action and never a source archive",()=>{
    expect(artifactInstallKind(rf)).toBe("preview");
    expect(artifactInstallKind({...rf,local_preview_install:false})).toBe("none");
    expect(artifactInstallKind({...rf,package_kind:"source"})).toBe("none");
    expect(artifactInstallKind({...base,repo:"Postverra",review_only:true})).toBe("held");
    expect(artifactInstallKind({...base,repo:"Other",review_only:false})).toBe("msi");
    expect(artifactInstallKind(base)).toBe("self");
  });
  it("matches the project execution repository rather than another runner",()=>{
    expect(jobArtifactMatches(rf,url,"renderfarm_0924","derstyle/Buildverra-Lab")).toBe(true);
    expect(jobArtifactMatches(rf,url,"renderfarm_0924","derstyle/Other")).toBe(false);
    expect(jobArtifactMatches(rf,url,"self_build_029","derstyle/Buildverra-Lab")).toBe(false);
  });
});