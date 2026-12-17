import { render, screen, fireEvent, cleanup } from "@testing-library/react";
import { afterEach, describe, it, expect } from "vitest";
import { MemoryRouter, useLocation } from "react-router-dom";
import type { RunnerInfo, RunnerState } from "../api/types";
import { RunnerQuickSwitcher } from "./RunnerQuickSwitcher";

const runner=(id:string,name:string,state:RunnerState):RunnerInfo=>({
  config:{id,name,repo_owner:"test",repo_name:name,labels:[],mode:"app",work_dir:"test"},
  state,pid:null,uptime_secs:null,jobs_completed:0,jobs_failed:0
});
const runners=[runner("a","Buildverra","offline"),runner("b","Postverra","busy"),runner("c","RenderFarm","online"),runner("d","Other","offline")];
function Location(){return <output aria-label="Route">{useLocation().pathname}</output>}
function fixture(stale=false){return render(<MemoryRouter initialEntries={["/runners/a"]}><RunnerQuickSwitcher runners={runners} activeId="a" stale={stale}/><Location/></MemoryRouter>);}
afterEach(cleanup);
describe("runner quick switch",()=>{
  it("keeps the selected offline runner visible alongside running runners and switches routes",()=>{
    fixture();
    expect(screen.getByRole("link",{name:/Buildverra/}).getAttribute("aria-current")).toBe("page");
    expect(screen.getByRole("link",{name:/Postverra/}).getAttribute("aria-label")).toContain("busy");
    fireEvent.click(screen.getByRole("link",{name:/RenderFarm/}));
    expect(screen.getByLabelText("Route").textContent).toBe("/runners/c");
    fireEvent.change(screen.getByRole("combobox",{name:"Other offline runners"}),{target:{value:"d"}});
    expect(screen.getByLabelText("Route").textContent).toBe("/runners/d");
  });
  it("marks cached runner status as last known when daemon is disconnected",()=>{
    fixture(true);
    expect(screen.getByRole("link",{name:"Postverra · Last known: busy"})).toBeTruthy();
  });
});
