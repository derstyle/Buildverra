<div align="center">
<img src="docs/hero.svg" width="108" alt="Buildverra emblem">

# Buildverra

### Your PC. Your build station. Your next release.

Your hardware. Your builds. Your files.

**Free & open source · Built for indie developers and small teams · Windows x64**

[**Product website & Windows download status**](https://dampfrad-labs.dampfrad-labs.workers.dev/en/buildverra/#download) · [Deutsch](https://dampfrad-labs.dampfrad-labs.workers.dev/buildverra/) · [Windows releases](https://github.com/derstyle/Buildverra/releases) · [Developer source 0.0.20](https://github.com/derstyle/Buildverra/tree/a7684abff36de10f8ca5257ea42e3a65bec909e3)

</div>

**Looking for the app, not the code?** [Visit the Buildverra product page](https://dampfrad-labs.dampfrad-labs.workers.dev/buildverra/). The public Windows MSI is pending; GitHub releases will host the verified installer when approved. A source ZIP is not an installer.

> **15 December 2026 — Buildverra built its own successor.** Version 0.05 dispatched a native Windows build of version 0.06 on an ordinary eight-logical-processor development workstation. The resulting MSI was verified, archived locally and installed. This is a working developer preview, not a production-ready public release.

## 36:48 → 9:22. Same build, warm cache.

**74.5% less elapsed time · 3.93× speedup · 27m 26s saved**

Two successful local 0.07 builds on the same eight-logical-processor Windows workstation, same source revision, same Maximum profile and two Cargo jobs. Both passed 571 software tests and verified the MSI locally. No mandatory Actions artifact upload. [Read the measured build report](docs/benchmark-007.md).

Indie developers should be able to ship software without paying for compute they already own. Turn an existing PC into a build station, reuse compiler work, keep finished packages locally and spend your budget where it matters. Buildverra itself is MIT-licensed and free to use, including commercially. Hardware, electricity and any third-party services still have costs.

## Buildverra builds Buildverra — again and again.

**Latest documented internal milestone: 0.0.19, successful native Windows self-build in 19m 44s.**

| Developer preview | Observed local build time | Status |
| --- | ---: | --- |
| 0.0.14 | 9m 28s | Successful self-build |
| 0.0.16 | 17m 41s | Successful self-build and installed preview |
| 0.0.17 | 10m 02s | Successful self-build; compact resource and thermal workspace observed |
| 0.0.19 | 19m 44s | Successful self-build and installed internally; sensor integration still under test |
| 0.0.20 | — | [Current candidate source](https://github.com/derstyle/Buildverra/tree/a7684abff36de10f8ca5257ea42e3a65bec909e3); Windows acceptance pending |

Observed on 15 December 2026 in our internal Windows Lab. These are different source revisions, not a controlled performance comparison. Earlier 0.10 passed 578 tests in 9m 06s; our controlled 0.07 cold/warm-cache measurement remains separate.

**A workspace, not a wall of logs.** Follow the active build, see its steps and real elapsed time, keep CPU/RAM and hardware monitoring in view, and find the local installer without hunting through tabs. Thermal monitoring UI is present; actual sensor availability depends on the hardware and provider. 0.19 adds a pinned LibreHardwareMonitor integration, a compact live step summary and guarded update handoff as unverified candidate changes. Reliable simultaneous builds on two runners are the next acceptance milestone, not a completed claim.

[Explore 0.17 source](https://github.com/derstyle/Buildverra/tree/54022c3cf7a36aff9c1d41659bef579e364839f3) · [Follow development](https://github.com/derstyle/Buildverra) · [Project UX principles](https://github.com/derstyle/Buildverra/blob/0d6dc2f6d61edaa84b1617ec4c53319ec00d88aa/docs/focus-ux-standard.md)

## Give it a try

**Developer instructions:** [Download the tested 0.07 source ZIP](https://github.com/derstyle/Buildverra/archive/b9925b22746a772536430e10e7c0c6f14c33f1d0.zip)** or check [Windows releases](https://github.com/derstyle/Buildverra/releases). A native MSI has been built and installed in our Lab; the downloadable public MSI has not yet been published. The ZIP is source code, not an installer. To build it yourself, use an existing compatible Windows Rust/MSVC, Node/npm, Python, Git and PowerShell 7 environment. The build script requires a Git checkout (the source ZIP is for inspection):

```powershell
git clone https://github.com/derstyle/Buildverra.git
cd Buildverra
git checkout --detach b9925b22746a772536430e10e7c0c6f14c33f1d0
pwsh -NoProfile -File .\scripts\build-windows-foundation.ps1
```

[Version-specific build script](https://github.com/derstyle/Buildverra/blob/b9925b22746a772536430e10e7c0c6f14c33f1d0/scripts/build-windows-foundation.ps1). Use a trusted private repository and test station.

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
| [0.07 Self-Optimizing](https://github.com/derstyle/Buildverra/tree/dev/self-optimizing-007) | Installed and successful cold/warm self-builds; fixed-size CPU view, local timestamps, local cache, disk checks and resource presets |
| Integrated first-run tool setup | Planned |
| Warm-cache benchmark | Verified: 36:48 → 9:22 |
| [0.08 Job Results](https://github.com/derstyle/Buildverra/tree/dev/job-results-008) | Built and installed internally; package recognition incomplete |
| [0.09 Quality](https://github.com/derstyle/Buildverra/tree/dev/quality-performance-009) | Built in 11:10, 575 tests passed; installed internally |
| [0.10 Workflow](https://github.com/derstyle/Buildverra/tree/4b7e3ead16d5521739837cfb8c0d826b794f5cb4) | Built in 9:06, 578 tests passed; installation and live acceptance pending |
| 0.0.17 Focus UX | Local self-build succeeded in 10:02; resource and thermal panels observed |
| 0.0.18 / 0.0.19 | Internal previews; 0.0.19 self-build succeeded; update and sensor acceptance still open |
| [0.0.20 Runner Cockpit](https://github.com/derstyle/Buildverra/tree/a7684abff36de10f8ca5257ea42e3a65bec909e3) | Developer candidate, cards and local thermal bridge; acceptance pending |
| Two-runner stress test | Open: prior Postverra job failed; reliable parallel operation not yet established |
| Signed public distribution | Not available yet |

The default branch preserves the original HomeRun foundation and project documentation. Developer preview source changes live on the linked development branches, with the version-specific Windows build script applying the Buildverra patches. The locally verified MSI is not yet a public download. Do not confuse the original upstream installer with Buildverra.

## Development & trust

Use a private repository and a trusted, preferably isolated build machine. Never attach a persistent self-hosted runner to untrusted public workflows. The initial local test used a dedicated private Lab repository but a non-isolated workstation; the MSI is unsigned. A SHA-256 checksum verifies integrity against its manifest, not publisher identity. No credentials or private Lab logs are published here.

## License & credits

**Thank you, aGallea.** Buildverra stands on the shoulders of HomeRun. The original Rust daemon, Tauri desktop UI and self-hosted runner management gave us a real starting point. Our goal is to extend that work for independent developers, not to obscure where it came from. Visit and support the [original project](https://github.com/aGallea/homerun) and its [creator](https://github.com/aGallea).

An independent fork of [HomeRun 0.9.1](https://github.com/aGallea/homerun), upstream revision [64915ab](https://github.com/aGallea/homerun/commit/64915abdd2dc437edb8debc2785322394ba6a32d). Original copyright (c) 2026 aGallea and MIT license retained. [Original documentation](docs/HOMERUN-README.md). Not affiliated with GitHub or HomeRun.

Hardware monitoring credit: [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) (MPL-2.0 and upstream third-party terms). The 0.19 Windows candidate includes the unmodified upstream 0.9.6 distribution; sensor validation and redistribution review remain open before public release.

Built at **[dampfrad-LABS](https://dampfrad-labs.dampfrad-labs.workers.dev/buildverra/)** · independent development, part of the Verra family.
