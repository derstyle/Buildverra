# dampfrad-LABS — Focus UX Standard v1.0

Scope: Buildverra, Postverra, RenderFarm Studio, NOVA Trade, Callforge and Plasma Path. Use the same interaction principles, not identical layouts: each product owns its domain, visual identity and risk model. Buildverra 0.0.16 is the current reference for a compact, calm workstation.

## Product rules
- The main screen must answer: Where am I? What is happening? What is the next useful action? Did my last action actually succeed?
- Keep the primary task and its required inputs together. One clear primary action per task. Favor inline editing and immediate, truthful feedback. Show the authoritative result or link to it.
- Reveal secondary tools and diagnostics on demand. Move archives, setup and history out of the live workspace. Hide completed setup cards, but keep a small re-check entry. Never remove capabilities just to simplify the screen.
- Prefer sensible defaults, keyboard access, predictable focus, stable layouts, visible labels and responsive density. Use line icons with text or accessible names; never rely only on color. Honor reduced motion.
- Use honest states: requested, queued, running, verified, failed, stale and unknown. Never show success before the authoritative operation completes. Unknown progress uses activity indicators plus elapsed time and current step, not invented percentages.
- Avoid duplicated menus, repeated approvals and modal chains. Ask once in context for a meaningful or irreversible action. Preserve explicit approval for external publishing, financial trades, installations or destructive changes. Offer undo for reversible local edits.
- Keep notifications quiet by default. Escalate only actionable issues. Preserve operator control; thermal warnings do not stop builds.
- On reconnect, distinguish delayed responses from lost connectivity and confirmed process exit. Do not retry destructive operations or start duplicate processes automatically.
- Default to local, privacy-preserving measurement. Collect task completion, error and click counts only as necessary, without sensitive content; telemetry opt-in if external.
- Verify with real task walkthroughs. Compare task time, clicks, completion rate and errors against prior release. Include narrow and wide layouts, keyboard use, error recovery, accessibility and existing-function regression tests. No invented QA claims.

## Project applications
Buildverra: one hardware row (CPU/RAM and temperatures), compact runner controls, log visibility, current step and elapsed time, verified artifacts only when actionable; archive at bottom. Setup and diagnostics remain reachable. Two-runner failure recovery must be tested separately.

Postverra: one creator/workflow selection, media preview and editable time/caption/platform beside it; one explicit publication/scheduling approval; authoritative platform confirmation and direct calendar link. Distinguish locally planned, accepted, published and failed. Keep persona, trend radar, media production and platform setup accessible without competing with the daily posting flow. No additional confirmation unless the action changes or genuinely requires it.

RenderFarm: job and station state at a glance, obvious next action, resource routing and diagnostics on demand.
NOVA: understandable paper-trading cockpit, clear risk and live-money separation, no optimistic trade execution claims.
Callforge: quick activity entry, clear team status and relevant tasks.
Plasma Path: readable terminal style, uncluttered PvP and deck flows, context-specific controls without obstructive overlays.

## Research basis
- Nielsen Norman Group: https://www.nngroup.com/articles/ten-usability-heuristics/
- NN/g complex applications: https://www.nngroup.com/articles/usability-heuristics-complex-applications/
- NN/g progressive disclosure: https://www.nngroup.com/articles/progressive-disclosure/
- Baymard Institute (primarily ecommerce research; adapt the evidence-based task-testing approach rather than copying checkout patterns): https://baymard.com/
- Mouseflow SaaS UX guide supplied by project owner (direct retrieval unavailable during this update; use the owner's supplied principles, do not claim independent verification): https://mouseflow.com/de/blog/saas-ux-design-best-practices/

## Release gate
A release candidate is not a passed release. Record source pin, test outcomes, actual installation and workflow acceptance. Keep existing installation path and desktop shortcut. Preserve previous working packages. 

## Runner overview acceptance — 0.0.18
Research-based heuristic review, not a Baymard audit: Baymard's testing methodology (https://baymard.com/research/methodology) and NN/g's complex application heuristics and long-wait guidance (https://www.nngroup.com/articles/usability-heuristics-complex-applications/ and https://www.nngroup.com/articles/designing-for-waits-and-interruptions/).
- A busy runner displays the same ProcessActivity component in overview and detail, with actual elapsed time and no estimated completion percentage. Idle and completed runners do not animate. Reduced motion is respected.
- Runner name is a direct keyboard-accessible entry to its workspace. Keep start/stop/restart/delete and group controls; show failed/passed outcomes explicitly.
- Hardware monitoring remains compact and inline. Do not fetch job details individually for all list rows simply to animate them.
- On Windows acceptance, check two simultaneous busy runners, narrow and wide viewport, keyboard navigation, failed job visibility, connection interruption, no duplicates, and existing actions. Record actual test outcomes; no UX certification claimed.

## 0.0.19 — One-click update acceptance
- One explicit Install now action verifies the local MSI and its SHA-256 manifest, then asks the daemon to reserve local starts and verify idle app runners locally and against GitHub before stopping them. Active, service, container, or uncertain states block the handoff. A failed check is actionable; no automatic retry.
- GitHub idle status is a snapshot, not an atomic drain. The current native Windows runner stop mechanism can force-stop a process tree. A new remote assignment racing the stop is not fully excluded; test only with an empty remote queue and no concurrent dispatch for this candidate. Do not claim production-safe zero-cancellation until a reliable drain is implemented and tested.
- The daemon exits only after cleanup; the update helper waits for desktop and daemon exit, verifies the package again and reopens the existing application path after MSI success. No forced reboot or policy bypass. Daemon startup is shared and serialized. A busy named pipe must not cause another process launch.
- Hide the installed package in live and history views; retain it in the archive. Tool inventory is available under Build Commander details; close its runner panel only when the selected required inventory is detected. Inventory does not guarantee runner toolchain compatibility.
- Show discovered step count, current and previous completed step near the build timer. Keep full steps and logs available. Analog/hybrid timer remains a separate UI enhancement, not implemented in this candidate.
- Required Windows acceptance: active job rejection, idle runner update with empty queue, inaccessible daemon, checksum mismatch, update restart and installation path/shortcut preservation, incomplete environment inventory, and no regression of previous 0.0.18 UX. Tests are not yet executed.

## 0.0.19 — hardware provider addendum
- Bundle the pinned upstream LibreHardwareMonitor 0.9.6 Windows distribution (SHA-256 published by upstream), MPL-2.0 text, original third-party notices and corresponding source links. Do not execute it on the build machine during packaging. On user request, copy the portable provider to versioned local user data and start it; use existing running providers instead. No forced elevation or automatic driver install. Separate provider directory avoids MSI file locks. Real sensor samples, driver requirements, redistribution notices and actual upgrade behavior still require Windows acceptance before public release.
- Windows daemon autostart is a logon registry entry, not a supervised SCM service. Keep that preference and allow the guarded update shutdown endpoint; do not require disabling logon autostart. Managed non-Windows service guard remains unchanged.
- Parallel test: confirm a successful single 0.19 build and install, verify actual sensor readings, then run one Buildverra and one Postverra job with separate work/cache directories and Balanced profile. Capture actual terminal states and failing step/exit reason. Do not claim parallel reliability from a single run.

## 0.0.20 — Runner cockpit
Individual runner cards are the default, with a persistent dense list option. Group controls stay in their existing full-width sections. Each card exposes repository, state, job result or active timer, runner CPU/RAM and direct actions. Unknown metrics remain unknown. Digital (default), analog and hybrid elapsed stopwatch views use the same real timestamps; the analog dial shows elapsed minutes/seconds, not completion. Keep the environment controls under Build Commander details and labels alongside runner identity. Check narrow/wide layouts, grouped and individual runners, keyboard access, stale states, timer preference persistence, and prior Windows acceptance. Source changes are not a completed test.

## 0.0.20 — Thermal bridge correction
LibreHardwareMonitor 0.9.6 no longer reliably exposes the former WMI namespace. The original 0.9.6 Logger.cs format is used locally instead: sensor IDs, header names and invariant-culture numeric rows. The explicitly started bundled portable copy enables 10-second daily CSV logging and disables its web server, preserving unrelated configuration. An already-running external or bundled monitor is not stopped or reconfigured; enable Options > Log Sensors and Logging Interval > 10s once in that monitor if necessary. Only recent, complete temperature records from running monitors are accepted (35-second freshness window); older WMI/storage support remains a fallback when no fresh CSV is found. Local daily logs may accumulate; disable logging in the provider if no longer needed. No web listener, driver install or elevation by Buildverra. Parser fixture tests are included in the Windows build; real hardware readings, warning behavior and update flow still require local acceptance. Source reference: https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitor/Utilities/Logger.cs

## 0.0.22 — Alignment and sensor diagnosis
Align card edges with a shared toolbar and consistent spacing. Approximate 62:38 columns where space permits; stack at narrow widths. Reference: https://www.nngroup.com/articles/golden-ratio-ui-design/ and https://baymard.com/. Keep secondary settings near their subject. Analog is dial-only, hybrid shows both, digital is numeric; exact elapsed time remains accessible in a tooltip. Diagnose missing, stale or invalid local CSV logs and offer a local log directory override. No live hardware acceptance is claimed. Preserve prior runner and update checks. Validate on Windows before release.
