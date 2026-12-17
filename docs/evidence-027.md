# Buildverra 0.0.27 — internal Windows verification

**17 December 2026 — successful native self-build.**

- Tested source: [`891c4eb834908aefe2f560ae40bdce37bfef553c`](https://github.com/derstyle/Buildverra/tree/891c4eb834908aefe2f560ae40bdce37bfef553c).
- Test results in the actual internal workflow output: **476 Rust tests passed, 140 frontend tests passed**, 616 total, no reported failures. The frontend run reported 21 passing test files, including quick-switch and runner-workspace tests.
- The build produced a Windows x64 MSI named `Buildverra_0.0.27_x64_en-US.msi`; the local archive and SHA-256 verification steps succeeded. The workflow did not upload the installer to Actions artifacts.
- First job log timestamp to successful archive timestamp: approximately 16 minutes. This is a log span, not a controlled benchmark or an official job duration.
- The maintainer installed the resulting preview and supplied screenshots showing runner quick switching and the tabbed workspace.

## Original application captures

![Dashboard during self-build](bv-dashboard-027.webp)

Three runners online, one busy building 0.0.27. This capture is from version 0.0.26; cropped and internal repository identifiers obscured. The thermal warning is retained. It does not establish that three builds ran concurrently.

![Live workspace during self-build](bv-live-027.webp)

The live workspace displays the selected 0.0.27 build, elapsed time and observed steps.

## Separate earlier cache experiment

The [0.07 report](benchmark-007.md) documents a controlled same-source, same-hardware and same-configuration cold/warm cache experiment: 36:48 versus 9:22, a 74.5% reduction in elapsed time. Each run passed 571 tests. These results are not directly comparable to the later 0.0.27 source revision.

## Scope of verification

This is maintainer-reported verification of the private, trusted Windows Lab workflow, not an independent audit. Public source is pinned above; raw private logs and private project identifiers are not released. The public signed installer is not available. All features and third-party toolchains have not been independently validated. Untrusted public workflows require isolation; public native dispatch is blocked in this preview. 
