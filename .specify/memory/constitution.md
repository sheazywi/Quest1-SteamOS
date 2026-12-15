# Quest1-SteamOS Constitution

This constitution condenses the rules of [AGENTS.md](../../AGENTS.md) and [CONTRIBUTING.md](../../CONTRIBUTING.md)
into gates that every spec, plan and task list must pass. Where it and AGENTS.md differ, AGENTS.md wins and this file
is amended to match.

## Core Principles

### I. The headset comes first (NON-NEGOTIABLE)

There is one real headset and no spare. A plan or task MUST NOT:

- write any partition (`fastboot flash`, `erase`, `oem`), Meta's `persist` or calibration data; boot only with
  `fastboot boot` (the one exception, a full install, needs the owner's explicit go for that flash);
- touch the known hazards listed in AGENTS.md section 2 (modem restart within a boot, SyncBoss pairing or firmware
  calls, `timeline` in `qgl_config`, debugfs `adsprpc`, venus `trigger_ssr`, larger trace buffers, gdb on
  vrcompositor, an empty `MESA_EXTENSION_OVERRIDE`, `pkill -f` patterns matching the ssh command);
- run a bench without a hard time limit, or keep the OLED panels on unworn without minimum brightness;
- change two things on the headset in the same window, or restart outside the shared lock (`q1restart.sh`).

Memory is the first suspect of any freeze (4 GB): plans name what they restart and why, and avoid starting Steam and
SteamVR together.

### II. Find the cause, fix it once

A task list starts from a measured cause, not a symptom. A fix covers every path that shares the cause (for example
the HUD, the spectator and the stream are one mechanism with one test). Tuning a symptom that nobody can explain is
not accepted; if the cause is unknown, the first tasks are the measurements that find it.

### III. Measured on the headset, before and after (NON-NEGOTIABLE)

A build that compiles proves nothing. Every spec states its success criteria as measurements on the headset (frame
rate from the layer's `display:` lines, Monado late commits, GPU time, snapshot placement, memory, crash dumps), and
every task list ends with an A/B check on the same test, ideally on the same boot. What only a person wearing the
headset can judge is checked last, with one clear thing to look at. Each change says what was checked and what was
not. Image quality and dashboard behaviour are never traded for a number.

### IV. Our code only, nothing private

No Meta or Valve file goes into the repository or a release, and their binaries are never patched: fixes live in our
Vulkan layer, driver, shims, Monado patch, `device/` scripts or settings. No personal data anywhere (serials, Steam
IDs, account, Wi-Fi or host names, addresses, camera images, tracking maps, recordings, vrlink connection IDs), and
that includes specs, plans, issues, PRs and pasted logs. `private/` is off limits.

### V. The repository is the source of truth

A change made by hand on the headset ends up in a `device/` script or a `src/` tree, or it is lost; anything a fresh
image needs at the root is made by a `device/` script. Installs keep a copy of the old binary and are atomic
(`X.new` then `mv`). Test-only patches stay in `tools/headset-dev/*.patch` and no test knob (flag file, environment
switch, debug dump) is committed.

## Repository conventions

- Everything committed is in English. LF line endings, except `.bat`/`.cmd` (CRLF).
- Commits are small: subject `area: what changed`, a body with the cause, the fix and what was checked on the
  headset, and `Fixes #N` when it closes an issue.
- Docs move with the code: the area's `docs/` page gets a dated section (what, why, measured how). Comments say why,
  with the date and the measurement.
- Issues: title `type: what` (`fix`, `feat`, `perf`, `test`, `chore`, `refactor`), body
  `**Area:** ... · **Type:** ... · **Priority:** P1-P3` then `### What`, `### Done when`, `### Source`.
- Priority order of the backlog: Steam Link VR, then tracking, then stability.

## Spec Kit workflow for this repository

- One feature directory per GitHub issue: `specs/<NNN>-<short-name>/`, where the spec names the issue it answers and
  copies its "Done when" into the success criteria.
- The spec's "Source" is the `docs/` page that holds the measurements; the plan reads that page first and lists the
  approaches it already rules out.
- Tasks that need the headset are marked `[HEADSET]`; they are run by the person who has it, one at a time, through
  the shared lock. Tasks that can be done off the headset (code, cross-build, docs) are marked as such.
- A feature is done only when its `[HEADSET]` verification tasks are done and recorded in the docs page.

## Governance

This constitution follows AGENTS.md: an amendment to AGENTS.md's safety, legal or verification rules is mirrored here
in the same pull request. Versioning: MAJOR for a removed or redefined principle, MINOR for a new principle or
section, PATCH for wording. Every plan's "Constitution Check" lists principles I to V and states how the plan meets
each one; a plan that cannot meet one says why in its complexity table and needs the owner's approval.

**Version**: 1.0.0 | **Ratified**: 2026-12-15 | **Last Amended**: 2026-12-15
