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

## Shared version selection and local packages (0.0.24)

Optionally add `.buildverra-targets.json` to the default branch: a JSON array of unique safe version identifiers (maximum 50). The workflow must declare a `target` workflow_dispatch input and map every choice to a fixed reviewed source revision. Do not select arbitrary refs from untrusted input. Repositories without a catalog retain their default workflow.

All opted-in repositories may use the same local archive contract, independent of language or build tools:

```
%USERPROFILE%/.buildverra/artifacts/repositories/<owner>/<repo>/run-<run_id>-attempt-<attempt>/<job_name>/
  <package>.msi
  SHA256SUMS.txt
  package.json
```

`package.json` fields: owner, repo, job_name, version, filename, release_status. Default to release_status "review". Only explicit release approval may use "approved"; keep RELEASE-HOLD.txt for blocked packages. Write the receipt last after verifying the package checksum. No unsigned or held external MSI may be installed from the app. Approved packages must also pass SHA-256 and Windows Authenticode validation immediately before Windows Installer runs. Buildverra's own existing self-update handoff remains separate. No silent installation, forced termination or policy override. The legacy Postverra local-build archive is recognized read-only and its security hold remains active.

The runner detail view matches package receipt to repository, GitHub run ID and job name. The archive is repository-scoped; each entry shows its attempt. Copy path and Open folder are available for review packages. Installer execution is an explicit action only for eligible packages. No local or remote package is inferred from a successful job without a receipt and checksum manifest.
