# Buildverra 0.11 – Runner readiness

Goal: use existing native Windows build environments for different repositories, without adding mandatory software or cloud artifact storage.

- Per-runner environment checklist: detect Go, WiX, .NET and existing tools in common locations and desktop PATH; no claim that the runner PATH or a tool version has been validated. Explicit WinGet setup for missing Go/Git/PowerShell only, after stopping runners; no upgrade, no hidden installs, no automatic retry. WiX and other version-sensitive components retain official setup links. Restart and recheck after setup.
- Ignore repeated lifecycle starts and completions when a job is already active or no active job remains. No destructive history migration. New failure diagnostics extract a known missing-tool name from a completed job log once, time-bounded; annotations remain fallback.
- Activity indicator uses current step and elapsed time, not guessed percentages. Maximum profile warns when another runner is busy. Self-build planner supports an explicit parallel runner budget; it is not a hard CPU/RAM governor.
- Next acceptance: install MSI, verify existing 0.10 credentials and archive, run two independent repositories with their own runners, check failures and actual runner toolchain. Generic workflow dispatch/profile integration and automatic version validation remain open.
