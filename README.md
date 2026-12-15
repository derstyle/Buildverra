<div align="center">
<img src="docs/hero.svg" width="108" alt="Buildverra emblem">

# Buildverra

### Your hardware. Your builds. Your files.

**Open source · Local-first build infrastructure · Windows Developer Preview**

[Website (EN)](https://derstyle.github.io/Buildverra/) · [Deutsch](https://derstyle.github.io/Buildverra/de.html) · [Development source 0.06](https://github.com/derstyle/Buildverra/tree/dev/self-build-006) · [MIT license](LICENSE)

</div>

> **15 December 2026 — Buildverra built its own successor.** Version 0.05 dispatched a native Windows build of version 0.06 on an ordinary eight-logical-processor development workstation. The resulting MSI was verified, archived locally and installed. This is a working developer preview, not a production-ready public release.

## Real builds. Real numbers.

| First successful native self-build | Observed result |
| --- | ---: |
| Job wall time | **22m 50s** |
| Rust tests passed | **468** |
| Frontend tests passed | **103** |
| Actions artifact storage used for the installer | **0 MB** |
| Output | **Windows x64 MSI + SHA-256 manifest** |

One internal Lab run, 15 December 2026; source revision `bfd673cc1f208089739a4939829a89206e0c070d`. Figures are a documented observation from the private build log, not an independent benchmark or a speed/cost guarantee. The source branch and build script are public. GitHub still coordinates the job and hosts source code; dependencies can require internet access.

![Actual Buildverra job history: successful self-build, 15 December 2026](docs/buildverra-self-build-evidence.webp)

*Original application screenshot, cropped to the completed job history.*

## What actually works

- GitHub device authorization and repository discovery.
- Register, start, stop and monitor a native self-hosted Windows runner.
- Dispatch and track private Lab jobs; inspect job steps and history.
- CPU monitor separating estimated native Buildverra/build load, other system load and free capacity.
- Detect existing development tools before installing anything; official setup links for missing tools.
- Build, test and package software locally. Keep a verified MSI and its checksum on the build station rather than uploading it to Actions artifact storage.

## From a failed upload to our own installer

Our first Python package completed all seven tests and checksum verification, but the cloud artifact upload failed because its storage quota was exhausted. Instead of making another upload mandatory, we added a local archive path. The next milestone: Buildverra 0.05 dispatched the build of 0.06, and 0.06 was installed from the resulting local MSI.

**That is why this project exists:** fewer unnecessary steps between source and usable software.

## Follow development

| Stage | Status |
| --- | --- |
| 0.06 native self-build and install | Verified in the private Lab |
| [0.07 Self-Optimizing](https://github.com/derstyle/Buildverra/tree/dev/self-optimizing-007) | Candidate: fixed-size CPU view, local timestamps, local cache, disk checks and resource presets; validation pending |
| Integrated first-run tool setup | Planned |
| Warm-cache and two-runner stress tests | Planned, results not yet measured |
| Signed public distribution | Not available yet |

The default branch preserves the original HomeRun foundation and project documentation. Developer preview source changes live on the linked development branches, with the version-specific Windows build script applying the Buildverra patches. There is no verified public installer release yet. Do not confuse the original upstream installer with Buildverra.

## Development & trust

Use a private repository and a trusted, preferably isolated build machine. Never attach a persistent self-hosted runner to untrusted public workflows. The initial local test used a dedicated private Lab repository but a non-isolated workstation; the MSI is unsigned. A SHA-256 checksum verifies integrity against its manifest, not publisher identity. No credentials or private Lab logs are published here.

## License & credits

An independent fork of [HomeRun 0.9.1](https://github.com/aGallea/homerun), upstream revision [64915ab](https://github.com/aGallea/homerun/commit/64915abdd2dc437edb8debc2785322394ba6a32d). Original copyright (c) 2026 aGallea and MIT license retained. [Original documentation](docs/HOMERUN-README.md). Not affiliated with GitHub or HomeRun.

Built at **[dampfrad-LABS](https://dampfrad-labs.dampfrad-labs.workers.dev/buildverra/)** · independent development, part of the Verra family.
