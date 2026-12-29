<div align="center">
<img src="docs/hero.svg" width="108" alt="Buildverra emblem">

# Buildverra

### Your PC. Your build station. Your next release.

**Free & open source · Windows x64 developer preview · MIT**

[Product website](https://dampfrad-labs.de/en/buildverra/) · [Deutsch](https://dampfrad-labs.de/buildverra/) · [Latest tested source: 0.0.27](https://github.com/derstyle/Buildverra/tree/891c4eb834908aefe2f560ae40bdce37bfef553c) · [Release status](https://github.com/derstyle/Buildverra/releases) · [Contact](https://dampfrad-labs.de/en/contact/)

</div>

Buildverra turns the computer you already own into a desktop command center for trusted GitHub Actions builds. Manage runners, start configured workflows, follow jobs, inspect resources and keep finished packages on your own hardware. Built for independent developers and small teams.

![Actual runner dashboard: three online, one building the next Buildverra version](docs/bv-dashboard-027.webp)

*Actual 0.0.26 dashboard during the 0.0.27 self-build, 17 December 2026. Cropped; internal repository identifiers obscured. One active build, two idle runners. Thermal warnings are real, not simulated.*

## Built with Buildverra

| Internal evidence | Result |
| --- | --- |
| 0.0.27 Windows self-build | Successful |
| Rust tests | 476 passed |
| Frontend tests | 140 passed |
| Output | Local x64 MSI, SHA-256 verified |
| Installer upload in this workflow | None |
| Controlled 0.07 cold/warm cache experiment | 36:48 → 9:22 (74.5% less elapsed time) |

[Read the 0.0.27 verification report](docs/evidence-027.md) · [Measured cache experiment](docs/benchmark-007.md)

The cache result uses the same 0.07 revision, hardware and configuration; it is not a universal performance promise or a comparison against GitHub-hosted CI. The 0.0.27 build is a separate milestone. GitHub still coordinates jobs and hosts source, and hardware, electricity and third-party services can cost money.

## More than a runner list

| From source to package | What's in the preview |
| --- | --- |
| Manage | Register, start, stop and monitor native GitHub runners; dashboard with online, busy and offline status |
| Navigate | Quick switch between runners in 0.0.27; separate live job, history, logs, packages and diagnostics tabs |
| Build | Configured workflow targets, performance presets, tool detection and local cache |
| Observe | Real elapsed time, job steps, CPU/RAM estimates and available hardware sensors with thermal warnings |
| Deliver | Local package archive, verified checksums and installation actions subject to release/installation safeguards |

![Actual self-build in the live job workspace](docs/bv-live-027.webp)

*Actual 0.0.26 workspace building 0.0.27; live steps, build target and timer. No mockups.*

## Current source & installation

The [0.0.27 developer source](https://github.com/derstyle/Buildverra/tree/891c4eb834908aefe2f560ae40bdce37bfef553c) is publicly available on the [development branch](https://github.com/derstyle/Buildverra/tree/dev/runner-switch-027). The default branch preserves the upstream foundation and public documentation. See [the pinned Windows build script](https://github.com/derstyle/Buildverra/blob/891c4eb834908aefe2f560ae40bdce37bfef553c/scripts/build-windows-foundation.ps1) and use a Git checkout, not a source ZIP, on a trusted Windows Rust/MSVC, Node/npm, Python, Git and PowerShell 7 environment.

```powershell
git clone https://github.com/derstyle/Buildverra.git
cd Buildverra
git checkout --detach 891c4eb834908aefe2f560ae40bdce37bfef553c
pwsh -NoProfile -File .\scripts\build-windows-foundation.ps1
```

The current MSI was built and installed internally. **A signed public Windows MSI is not yet available.** Check [Releases](https://github.com/derstyle/Buildverra/releases) for distribution status. Source ZIPs are not installers.

## Development & trust

A public repository is not automatically a trusted execution boundary. For public-source builds, 0.0.27 directs users to a reviewed, pinned source build in a private coordinator or a separately isolated runner; direct native public dispatch is unavailable. Use private trusted workflows or isolation. Never attach a persistent workstation runner to untrusted public workflows.

Current Windows preview limitations: public installer acceptance and signing remain pending; public-source dispatch UX still differs from private targets; sensor support depends on hardware; simultaneous build stability is not established by the dashboard screenshot. No private source, credentials or raw private build logs are published.

## Why we build it

Our first successful package could not be uploaded because the artifact quota was exhausted. Buildverra adds a local archive path instead of making another cloud upload mandatory. Version 0.05 built 0.06, and successive previews have been used to build their successors. We develop it using real workloads at dampfrad-LABS.

[Report an issue](https://github.com/derstyle/Buildverra/issues) · [Follow the source](https://github.com/derstyle/Buildverra/tree/dev/runner-switch-027) · [Support development](https://github.com/sponsors/derstyle)

## The people and tools behind Buildverra

Buildverra is an independent, human-led open-source project developed at dampfrad-LABS with AI-assisted engineering and automation.

| Contributor / role | Contribution |
| --- | --- |
| [Tim (derstyle)](https://github.com/derstyle) | Founder, product direction, development and real-world testing |
| Chatty (ChatGPT / Codex) | AI-assisted software engineering, architecture, UX and testing support |
| Gitty | Our nickname for GitHub integration and build-automation assistance |
| [Asaf (aGallea)](https://github.com/aGallea) | Original creator of HomeRun, the upstream foundation of Buildverra |

AI assistance is acknowledged transparently; it does not represent additional human maintainers or imply an affiliation with OpenAI or GitHub. Tim remains responsible for product decisions and releases.

## License & credits

**Thank you, aGallea.** Buildverra stands on the shoulders of HomeRun. The original Rust daemon, Tauri desktop UI and self-hosted runner management gave us a real starting point. Our goal is to extend that work for independent developers, not to obscure where it came from. Visit and support the [original project](https://github.com/aGallea/homerun) and its [creator](https://github.com/aGallea).

An independent fork of [HomeRun 0.9.1](https://github.com/aGallea/homerun), upstream revision [64915ab](https://github.com/aGallea/homerun/commit/64915abdd2dc437edb8debc2785322394ba6a32d). Original copyright (c) 2026 aGallea and MIT license retained. [Original documentation](docs/HOMERUN-README.md). Not affiliated with GitHub or HomeRun.

Hardware monitoring credit: [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) (MPL-2.0 and upstream third-party terms). Hardware availability varies; redistribution review remains part of public release acceptance.

Built at **[dampfrad-LABS](https://dampfrad-labs.de/buildverra/)** · independent development, part of the Verra family.

## Contact & collaboration

For general enquiries, private support and partnerships: [Contact dampfrad-LABS](https://dampfrad-labs.de/en/contact/) · [Kontakt (DE)](https://dampfrad-labs.de/contact/). Please keep personal data and credentials out of public issues.
