import { render, screen, fireEvent } from "@testing-library/react";
import { describe, it, expect } from "vitest";
import { useState } from "react";
import { RunnerWorkspace, type RunnerWorkspaceTab } from "./RunnerWorkspace";

function Fixture() {
  const [active, setActive] = useState<RunnerWorkspaceTab>("history");
  return <RunnerWorkspace active={active} onChange={setActive} historyCount={3} packageCount={2} running={false}
    panels={{job:"Job content",history:"History content",logs:"Logs content",packages:"Package content",diagnostics:"Diagnostics content"}} />;
}
describe("runner workspace",()=>{
  it("uses a single visible panel and supports mouse and keyboard selection",()=>{
    render(<Fixture />);
    expect(screen.getByText("History content")).toBeTruthy();
    expect(screen.queryByText("Logs content")).toBeNull();
    fireEvent.click(screen.getByRole("tab",{name:"Runner logs"}));
    expect(screen.getByText("Logs content")).toBeTruthy();
    expect(screen.queryByText("History content")).toBeNull();
    fireEvent.keyDown(screen.getByRole("tab",{name:"Runner logs"}),{key:"ArrowRight"});
    expect(screen.getByText("Package content")).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("tab",{name:/Packages/}),{key:"End"});
    expect(screen.getByText("Diagnostics content")).toBeTruthy();
  });
});
