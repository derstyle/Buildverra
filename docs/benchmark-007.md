# Buildverra 0.07 — native Windows build report

15 December 2026 · internal dampfrad-LABS test · same source revision, same workstation and same compiler parallelism.

| Measurement | Cold cache | Warm cache |
|---|---:|---:|
| Job elapsed time (runner display) | 36m 48s | 9m 22s |
| Cargo parallel jobs | 2 | 2 |
| Logical processors | 8 | 8 |
| Available RAM at planning | 4.9 GiB | 5.2 GiB |
| Compiler cache | cold | present, same key |
| Rust tests passed | 468 | 468 |
| Frontend tests passed | 103 | 103 |
| MSI SHA-256 verification | passed | passed |
| Actions artifact uploads for MSI | none | none |

**27m 26s saved (74.5% less elapsed time; 3.93× speedup).** Two observations, not a statistical benchmark. Other workload and RAM availability were not controlled; the result is not a guarantee of savings on other projects. It is not a comparison with hosted GitHub runners.

Source revision: [`b9925b22746a772536430e10e7c0c6f14c33f1d0`](https://github.com/derstyle/Buildverra/commit/b9925b22746a772536430e10e7c0c6f14c33f1d0). Windows x64, Maximum profile, RAM-aware limit of two compiler jobs. The warm run was started from the installed Buildverra 0.07 desktop application. Both runs created and verified a local MSI. GitHub coordinated jobs and hosted source code. No finished MSI was uploaded to Actions storage.

Method: first build populated the persistent local compiler cache; repeat build used the same revision, runner and cache key. The logged planner reported cold/present respectively. Build scripts and tests are public. Private Lab logs are not published; the figures above are a redacted report of observed results, not independently audited.

[Build script](https://github.com/derstyle/Buildverra/blob/b9925b22746a772536430e10e7c0c6f14c33f1d0/scripts/build-windows-foundation.ps1) · [Local resource/cache planner](https://github.com/derstyle/Buildverra/blob/b9925b22746a772536430e10e7c0c6f14c33f1d0/scripts/local-build-plan.py)

Previous milestone: 0.05 built 0.06 in 22m 50s and the resulting installer was installed. 0.07 was also installed. 0.08 is a separate development candidate.
