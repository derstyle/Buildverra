import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { EnvironmentManager } from "./EnvironmentManager";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
const call=vi.mocked(invoke);
const tool=(id:string,name:string,found:boolean)=>({id,name,paths:found?["C:/Tools/"+id+".exe"]:[],note:"",on_path:found});
beforeEach(()=>{
  localStorage.clear();call.mockReset();
  call.mockImplementation(async (command)=>{
    if(command==="inspect_build_environment")return [tool("git","Git",true),tool("go","Go",false),tool("python","Python",true)];
    if(command==="detect_project_profile")return {profile:"go"};
    if(command==="repository_build_plan")return {branch:"main",plan:{workflow:"local.yml",runner_label:"local-review",tools:["git","python"],wix_version:null,performance_input:false}};
    throw new Error("Unexpected command");
  });
});
describe("Build tools workspace",()=>{
  it("keeps a completed repository inventory visible and supports manual profile changes",async()=>{
    render(<EnvironmentManager scope="test" owner="owner" repo="repo"/>);
    await screen.findByText("Repository requirements");
    await waitFor(()=>expect(screen.getByText("2 / 2 tools detected")).toBeInTheDocument());
    const select=screen.getByRole("combobox");
    fireEvent.change(select,{target:{value:"custom"}});
    expect(screen.getByRole("heading",{name:"Build Environment Manager"})).toBeInTheDocument();
    expect(screen.getByRole("button",{name:"Install Go"})).toBeInTheDocument();
    expect(localStorage.getItem("buildverra.environment.profile.test")).toBe("custom");
  });
});
