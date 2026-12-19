# Project Isolation — 0.0.28 candidate

Build targets must belong to the selected runner's source project. A private executor can have a different execution repository from its reviewed source repository. The application shows the source project, while Diagnostics identifies the execution repository. The private Lab routes are bound to an exact local runner ID, separate catalog, separate workflow file and mutually exclusive registration labels. Dispatch requires GitHub to confirm exactly one matching, idle repository runner with that name. Historical mixed jobs remain in Diagnostics; rerun through the current project catalog instead of rerunning old workflow runs.

## One-time RenderFarm migration

1. Stop the old publicly registered RenderFarm runner. Keep its saved history.
2. Add one App runner (e.g. RenderFarm-Local) to the controlled private coordinator, with the dedicated label `renderfarm-local` only (standard GitHub OS/architecture labels are fine). Do not assign `buildverra-lab` to it. Keep the existing Buildverra executor with `buildverra-lab`.
3. Start the new project runner. Select RenderFarm Studio in its Build Commander and start the pinned source build. The official source repository remains public. Existing private project recipes, including Postverra, remain separate.
4. Verify the queue, live job, history and archive are shown for the correct runner. The RenderFarm ZIP is a local review archive, not an MSI; open its containing folder to review. No automatic installation.

The dedicated labels are routing, not a security boundary. Do not register persistent trusted native runners to public repositories. This candidate implements the two existing private Lab scopes, not a general-purpose public-repository trust or workflow review system. The native Windows build and acceptance tests must pass before publishing a release.
