# Buildverra 0.12 — station readiness

Goal: reliable daily use, not feature expansion.

- Isolate production credential file from Rust unit and integration test read/write/delete calls. Build script sets the test guard only in its child process environment. Do not recover deleted credentials or change live auth format. Expired/revoked credentials still require reauthorization; existing credential-at-rest storage remains unchanged.
- Suggest environment profile from authenticated GitHub repository root manifests, preserving manually selected profiles. Default branch root is a heuristic; nested/multi-language projects and workflow-required tool versions still need validation.
- Refresh known native tool paths on each App runner launch. Append existing common Go, Node, .NET, Cargo and .NET global tool directories to the runner process PATH, without replacing existing entries or changing the machine PATH. Windows services/containers and nonstandard paths need separate validation.
- Offer missing WiX in shared setup after explicit approval and explicit required version; use existing .NET SDK and verify version after install. Never upgrade detected WiX; no implicit SDK install. NuGet.org is added as a source; existing user NuGet configuration is respected.
- Acceptance: existing two runners; valid login survives local 0.12 self-build, update and restart; project suggestions; installed tool discovery and actual runner PATH; two independent successful builds with local package integrity checks. No extra feature work until accepted.
