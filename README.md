<div align="center">
<img src="docs/brand.svg" alt="Buildverra" width="92">

# Buildverra

**Your hardware. Your builds.**

Free · Open source · Local first

[Developer website source](docs/index.html) · [Roadmap](#roadmap) · [MIT license](LICENSE)

</div>

> **Pre-release project.** The current repository contains the original HomeRun foundation and Buildverra project setup. The separate 0.01 developer source package has not yet been integrated into this branch or verified on Windows. There is no Buildverra installer available.

Buildverra aims to make self-hosted build infrastructure accessible to independent developers. Manage your own build machines, keep artifacts under your control, and understand the cost of local versus hosted builds.

## Foundation and development status

Based on [HomeRun 0.9.1](https://github.com/aGallea/homerun), upstream commit [64915ab](https://github.com/aGallea/homerun/commit/64915abdd2dc437edb8debc2785322394ba6a32d). The original Rust daemon, Tauri desktop application and terminal interface are retained in the foundation. The original documentation is [archived here](docs/HOMERUN-README.md).

The separate developer package includes draft branding, a cost estimator, local archive helper and Windows preflight/build scripts. These are not yet integrated or released.

## Roadmap

- [ ] Verify the upstream runner in a separate private, isolated lab.
- [ ] Integrate and review the Buildverra 0.01 source patch.
- [ ] Verify Windows builds, authentication, process isolation and installer behavior.
- [ ] Integrate build-tool detection, local artifact browsing and useful build history.
- [ ] Publish a tested first release and contributor documentation.

## Development and security

The inherited automated workflows are archived under `docs/upstream-workflows` and intentionally inactive. No persistent self-hosted runner should be registered to this public repository. Use a separate private test repository and disposable environment. Do not provide production credentials or host access to untrusted workflow code. See [the upstream security policy](SECURITY.md) for historical context; Buildverra's own reporting process is being established.

## License and credits

**Thank you, aGallea, for HomeRun.** Buildverra would not exist in this form without your Rust daemon, desktop UI and runner management foundation. We want our improvements to build on your work visibly, not hide its origins.

MIT. Original Copyright (c) 2026 aGallea. See [LICENSE](LICENSE). Buildverra is an independent fork, not an official GitHub or HomeRun product. Third-party dependencies and assets remain subject to their own terms.

Part of the emerging Verra software family.
