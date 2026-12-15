# Repository build plans (0.0.21 candidate)

Buildverra can read the existing repository manifests as suggestions. For a direct build action a trusted private repository with write access opts in via a .buildverra.json file on its default branch:

```json
{
  "workflow": "buildverra-local-review.yml",
  "runner_label": "project-review",
  "tools": ["git", "go", "node", "python", "pwsh", "wix"],
  "wix_version": "5.0.2",
  "performance_input": true
}
```

The workflow must exist in .github/workflows, support workflow_dispatch, use the same dedicated runs-on label, and accept a performance input if declared. The project owns its build commands, exact versions, tests and packaging; no generated shell commands or untrusted package identifiers are executed by discovery. Generic dispatch does not upload or install artifacts itself. The workflow can do so; inspect it first. GitHub controls final runner selection; label checks are snapshots, not atomic routing. Only use trusted private workflows on a native runner, preferably on an isolated station. Without opt-in, use GitHub's workflows directly. Public workflows are not directly dispatched by this native path.

Build tools remains visible when opened manually; close it explicitly. Repository requirements or manual inventory profiles can be selected. The existing allowlist supports installing absent Go, Git, PowerShell and exact WiX versions after approval, with all runners stopped; other tools retain official setup links. It does not upgrade existing packages or infer SDK version compatibility. Desktop inventory is not proof of actual runner PATH; workflow preflight remains authoritative. Restart the app/daemon if the installer changed PATH.

Postverra's opt-in is the existing private build-only review workflow. It retains issue #30 release hold and does not install or publish Postverra.

Acceptance: switch profiles while all tools are present; confirm the panel remains open, missing-tool action is visible; check explicit tool consent and offline guard; verify the manifest and remote runner label checks; run Postverra review on Balanced alongside a Buildverra build only after single-run acceptance. Source and tests are not a completed Windows build.
