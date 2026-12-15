import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { RunnerTable } from "./RunnerTable";
import { makeRunner } from "../test/factories";

const noop = () => {};

function renderTable(props: Partial<Parameters<typeof RunnerTable>[0]> = {}) {
  const defaultProps = {
    runners: [],
    onStart: noop,
    onStop: noop,
    onRestart: noop,
    onDelete: noop,
    onStartGroup: noop,
    onStopGroup: noop,
    onRestartGroup: noop,
    onDeleteGroup: noop,
    onScaleGroup: noop,
    ...props,
  };
  return render(
    <MemoryRouter>
      <RunnerTable {...defaultProps} />
    </MemoryRouter>,
  );
}

describe.each(["list", "cards"] as const)("RunnerTable (%s)", (layout) => {
  it("shows empty state when no runners", () => {
    renderTable({ layout, runners: [] });
    expect(screen.getByText("No runners yet.")).toBeInTheDocument();
  });

  it("renders a solo runner row with name and status", () => {
    renderTable({ layout,
      runners: [makeRunner({ name: "my-runner", state: "online" })],
    });
    expect(screen.getByText("my-runner")).toBeInTheDocument();
    expect(screen.getByText("Online")).toBeInTheDocument();
  });

  it("renders multiple solo runners sorted by name", () => {
    renderTable({ layout,
      runners: [makeRunner({ name: "z-runner" }), makeRunner({ name: "a-runner" })],
    });
    const a = screen.getByRole("button", { name: "a-runner" });
    const z = screen.getByRole("button", { name: "z-runner" });
    expect(a.compareDocumentPosition(z) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("groups runners with group_id by name prefix and repo", () => {
    const runners = [
      makeRunner({
        name: `batch-${layout}-1`,
        config: {
          id: "b1",
          name: `batch-${layout}-1`,
          repo_owner: "org",
          repo_name: "repo",
          labels: [],
          mode: "app",
          work_dir: "/tmp",
          group_id: "g1",
        },
      }),
      makeRunner({
        name: `batch-${layout}-2`,
        config: {
          id: "b2",
          name: `batch-${layout}-2`,
          repo_owner: "org",
          repo_name: "repo",
          labels: [],
          mode: "app",
          work_dir: "/tmp",
          group_id: "g1",
        },
      }),
    ];
    renderTable({ layout, runners });
    // Group header shows prefix and count
    expect(screen.getByText(`batch-${layout}`)).toBeInTheDocument();
    expect(screen.getByText("(2)")).toBeInTheDocument();
    // Individual runners hidden by default (group collapsed)
    expect(screen.queryByText(`batch-${layout}-1`)).not.toBeInTheDocument();
  });

  it("expands group on click to show individual runners", () => {
    const runners = [
      makeRunner({
        name: `batch-${layout}-1`,
        config: {
          id: "b1",
          name: `batch-${layout}-1`,
          repo_owner: "org",
          repo_name: "repo",
          labels: [],
          mode: "app",
          work_dir: "/tmp",
          group_id: "g1",
        },
      }),
      makeRunner({
        name: `batch-${layout}-2`,
        config: {
          id: "b2",
          name: `batch-${layout}-2`,
          repo_owner: "org",
          repo_name: "repo",
          labels: [],
          mode: "app",
          work_dir: "/tmp",
          group_id: "g1",
        },
      }),
    ];
    renderTable({ layout, runners });
    // Click the group row to expand
    fireEvent.click(screen.getByText(`batch-${layout}`));
    expect(screen.getByText(`batch-${layout}-1`)).toBeInTheDocument();
    expect(screen.getByText(`batch-${layout}-2`)).toBeInTheDocument();
  });

  it("hides actions in readOnly mode", () => {
    renderTable({ layout,
      runners: [makeRunner({ name: "r1", state: "offline" })],
      readOnly: true,
    });
    // RunnerActions returns null when readOnly, so no action buttons
    expect(screen.queryByTitle("Start")).not.toBeInTheDocument();
    expect(screen.queryByTitle("Delete")).not.toBeInTheDocument();
  });

  it("shows service badge for service mode runners", () => {
    renderTable({ layout,
      runners: [
        makeRunner({
          name: "svc-runner",
          config: {
            id: "svc1",
            name: "svc-runner",
            repo_owner: "org",
            repo_name: "repo",
            labels: [],
            mode: "service",
            work_dir: "/tmp",
          },
        }),
      ],
    });
    expect(screen.getByTitle("Service runner")).toBeInTheDocument();
  });

  it("applies loading state for pending actions", () => {
    const { container } = renderTable({ layout,
      runners: [makeRunner({ name: "r1" })],
      pendingActions: new Set(["r1"]),
    });
    const row = container.querySelector(layout === "cards" ? ".runner-card" : ".runner-row");
    expect(row).toHaveStyle({ opacity: "0.6" });
    expect(screen.getByRole("button", { name: "r1" })).toBeDisabled();
    expect(screen.getByTitle("Stop")).toBeDisabled();
  });
});

describe("Runner cards", () => {
  it("shows actual per-runner CPU and RAM and invokes the correct action", () => {
    const onStart = vi.fn();
    renderTable({ layout: "cards", runners: [makeRunner({name:"first",state:"offline"}),makeRunner({name:"second",state:"offline"})], metrics:new Map([["second",12.5]]), memory:new Map([["second",2147483648]]), onStart });
    const card = within(screen.getByRole("article",{name:"second"}));
    expect(card.getByText("12.5%")).toBeInTheDocument();
    expect(card.getByText("2.0 GB")).toBeInTheDocument();
    fireEvent.click(card.getByTitle("Start"));
    expect(onStart).toHaveBeenCalledWith("second");
  });
  it("keeps stale metrics and actions out of the live card",()=>{
    renderTable({layout:"cards",stale:true,runners:[makeRunner({name:"stale-runner",state:"busy",current_job:"build"})],metrics:new Map([["stale-runner",42]])});
    expect(screen.getByText("Last known: busy")).toBeInTheDocument();
    expect(screen.getByText("LAST KNOWN")).toBeInTheDocument();
    expect(screen.queryByText("42.0%")).not.toBeInTheDocument();
    expect(screen.queryByTitle("Stop")).not.toBeInTheDocument();
  });
});
