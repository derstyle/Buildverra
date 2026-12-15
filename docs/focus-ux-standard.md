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
