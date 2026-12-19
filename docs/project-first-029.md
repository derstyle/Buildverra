# Project-first setup — 0.0.29 candidate

Select the actual source repository in Add Runner. Private source repositories keep their existing direct workflow recipe. Public sources need a reviewed private execution route; the wizard detects routes from existing runner execution repositories, or allows selecting a prepared private execution repo under Execution setup. The only required user inputs for a configured public project are runner name and explicit trust confirmation. Legacy public listeners must be stopped before creating their replacement; history is retained.

## Configure other public projects

Create a private coordinator repository under your control with review-only access and dedicated manually dispatched workflows that check out reviewed immutable source commits. In its default branch add `.buildverra-projects.json`, an array of independent route objects:

```json
[
  {
    "source": "your-account/your-project",
    "label": "your-project-local",
    "workflow": "your-project.yml",
    "catalog": "your-project-targets.json",
    "run_prefix": "Your project: ",
    "job_prefix": "your_project_",
    "performance": false
  }
]
```

Catalog: JSON array of target identifiers. Workflow must accept the four inputs target, performance, parallel_runners, upload_to_github; default false for upload. Set workflow_dispatch only, dedicated self-hosted Windows X64 project label, unique concurrency group, minimal permissions, and source commit pinned by target. Use the job prefix for job IDs and run name prefix for run history. Do not execute arbitrary caller-selected refs, pull requests, or unreviewed sources. The trust boundary is the controlled private repository and the reviewed workflow, not its label. Generic package receipts use the source repository and job ID in the source-scoped local archive. Source/route/account IDs are checked before managed start/dispatch; route changes require a new explicit setup. No generic automatic repo/workflow generation or cryptographic review of arbitrary third-party code yet. Keep the coordinator private and trusted.

The old Lab special cases continue to work without migration. The existing RenderFarm route is prepared in the Lab metadata; source selection is always RenderFarm-Studio. Existing Postverra remains unchanged. One managed runner per execution label, no fallback.

Refresh in Runner details reloads runner state/history, scoped catalog and archive without stopping jobs. Build catalog refreshes on window focus and a modest 60-second interval while visible. Last known data is retained on temporary catalog failure, and dispatch is disabled. Local runner list, logs and other diagnostics retain their existing polling. Windows compiler and real runner acceptance pending.
