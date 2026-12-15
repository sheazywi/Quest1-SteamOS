# Implementation Plan: Room view stays as the user left it after a stream freeze

**Branch**: `009-room-view-flapping` | **Date**: 2026-12-15 | **Spec**: [spec.md](spec.md) | **Issue**: #9

## Summary

The room view flaps on and off at each head turn after it was toggled during a Steam Link VR stream freeze. The cause
is not known, so the plan is measure-first (constitution II): build a reproduction on the table, log every piece of
room view state with the time of day through it, pick the hypothesis the logs support (`research.md`, H1 to H4), and
only then write one fix in our code that keeps the state in step for every path, checked A/B on the same boot.

## Technical Context

**Language/Version**: C++17 (SteamVR driver, `src/steamvr-quest1`), C11 (v4l2/vrlink shim `src/v4l2shim`, Vulkan
layer `src/vklayer-steamvr`), Python 3 and C for the headset tools (`tools/headset-dev`)
**Primary Dependencies**: SteamVR 2.19.3 (vrcompositor, vrlink, vrclient: Valve's, read-only), OpenVR SDK v2.15.6
**Storage**: `/dev/shm` shared state, flag files in `/tmp` (created as `steamos`)
**Testing**: on the headset only (constitution III): logs with the time of day, reproduction scripts, worn check last
**Target Platform**: Quest 1 running SteamOS Holo arm64, Steam Link VR from a Windows PC over Wi-Fi
**Project Type**: embedded Linux system components (driver, shim, layer)
**Performance Goals**: no change to the stream's 72 fps or Monado's late commits with the room view off (SC-004)
**Constraints**: one change to the headset at a time, restarts through `q1restart.sh`, benches under `timeout`, panels at
minimum brightness when unworn, no Valve binary patched, no connection ID or personal data in logs that leave the
headset
**Scale/Scope**: one bug; expected fix size is small (a re-assert of the room view request, or a guard in one path)

## Constitution Check

*GATE: passed before Phase 0 research; re-check after the cause is known (task T014).*

| Principle | How this plan meets it |
| --- | --- |
| I. The headset comes first | Only `fastboot boot`; no modem, SyncBoss, gdb on vrcompositor. Freezes are made from the PC (`lagvr`) or with the test-only `vrlink-watch.patch`; every bench under `timeout`; panels at minimum brightness; restarts through `q1restart.sh`; one change at a time. |
| II. Find the cause, fix it once | Phases 1-2 are measurement only. Debounces and turning prop 2500 off are ruled out as fixes (`research.md`). The fix covers the dashboard button, the double-press and the forced room view together. |
| III. Measured before and after | SC-001 is a count of vrlink "telling host" lines over 10 runs before and after, same boot; SC-004 checks frame rate and late commits; the worn VRChat check (SC-002) is last. |
| IV. Our code only, nothing private | Fix in the driver, shim or layer. vrlink's logs are filtered to the "Room view" and submit flag lines before they leave the headset (its command line holds a connection ID). |
| V. Repository is the source of truth | Any setting change goes through a `device/` script; test patches stay in `tools/headset-dev/`; new logging tools are committed there, not left in shipped code. |

## Project Structure

### Documentation (this feature)

```text
specs/009-room-view-flapping/
├── spec.md          # what and why
├── research.md      # what is known, hypotheses H1-H4, tools
├── plan.md          # this file
├── quickstart.md    # the reproduction and the A/B check, step by step
└── tasks.md         # the task list ([HEADSET] marks)
```

### Source Code (repository root)

```text
tools/headset-dev/
├── roomview-watch.sh       # NEW: one timed log of every room view state source (wraps vrlinkpaths, chromapid.py,
│                           #      the journal filters); read-only, under timeout
└── README.md               # its entry

# Touched by the fix, depending on which hypothesis holds (decided in T014):
src/steamvr-quest1/camera.cpp          # H1/H2: prop 2500, room view request re-assert
src/steamvr-quest1/chaperone_frame.cpp # H2: the chaperone hide/show
src/v4l2shim/quest1_vrlink.c           # H1/H3: empty submits during a freeze, submit flags
src/vklayer-steamvr/quest1_modifier_copy.c # H3: held key-green frames

docs/streaming.md   # dated section: cause, fix, measurements
```

**Structure Decision**: no new component. One read-only tool under `tools/headset-dev/` for the measurement, then a
fix in whichever existing file owns the state that goes out of step.

## Phases

- **Phase 0 (done)**: desk research → `research.md`.
- **Phase 1, reproduce**: the procedure in `quickstart.md`; target: the flapping seen in at least one of 10 runs.
- **Phase 2, find the cause**: the timed logs through the reproduction; decide H1-H4 with the A/B on prop 2500.
- **Phase 3, fix**: the smallest change that keeps every room view state in step (FR-001 to FR-004).
- **Phase 4, verify and document**: SC-001 to SC-004, then `docs/streaming.md` and the issue.

If Phase 1 fails after the planned attempts, stop: commit the tool, write what was tried in `docs/streaming.md`, and
update issue #9 with it (spec Assumptions).

## Complexity Tracking

No constitution violation to justify.
