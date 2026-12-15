# Feature Specification: Room view stays as the user left it after a stream freeze

**Feature Branch**: `009-room-view-flapping`
**Created**: 2026-12-15
**Status**: Draft
**Issue**: [#9 fix: room view toggles on and off at every head turn after a stream freeze](https://github.com/nicolas-riera/Quest1-SteamOS/issues/9)
**Area / Priority**: Streaming · Bug · P1 (backlog order: Steam Link VR first)
**Source**: `docs/todo.md` at dda4302 (Steam Link VR), `docs/streaming.md` (the keyed picture, "How the key reaches
the headset's compositor"), `docs/passthrough.md` (prop 2500), `src/steamvr-quest1/camera.cpp`

## Problem

Seen worn on 2026-12-06: the user toggled the room view (passthrough) during a Steam Link VR stream freeze, right as
the picture came back. From then on the room view switched itself on and off at each head turn, and the headset's
vrlink logged "Room view enabled/disabled, telling host" several times a second. Toggling the room view again during a
later freeze stopped it. Some piece of room view state went out of step while the stream was frozen and stays out of
step until the same race happens again.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The room view does what the user asked, freeze or not (Priority: P1)

A user streaming a PC game with Steam Link VR turns the room view on or off with the dashboard button or the
double-press while the stream is frozen or just coming back. The room view ends in the state they chose and stays
there while they look around.

**Why this priority**: it is the issue itself. Flapping passthrough in front of the eyes several times a second is
unusable and uncomfortable, and the only way out today is to repeat the race by luck.

**Independent Test**: on the headset, with a stream running, provoke a freeze, toggle the room view during it, then
turn the head left and right for 60 s. vrlink's log shows one "Room view ... telling host" line per user toggle and no
others; worn, the user sees no flapping.

**Acceptance Scenarios**:

1. **Given** a stream that freezes, **When** the user toggles the room view on during the freeze, **Then** after the
   picture returns the room view stays on through 60 s of head turns.
2. **Given** a stream that freezes, **When** the user toggles the room view off during the freeze, **Then** it stays
   off through 60 s of head turns.
3. **Given** a stream that freezes, **When** the user toggles it exactly as the picture returns (the 2026-12-06 case),
   **Then** the result is the same as 1 or 2.

---

### User Story 2 - The cause is written down and covered once (Priority: P2)

A developer reading `docs/streaming.md` finds which state went out of step, why a freeze exposes it, and how the fix
keeps every path in step (the dashboard button, the double-press, the forced room view outside the boundary, the PC's
keyed picture).

**Why this priority**: the constitution (II) asks for the cause, not a symptom filter; without it a debounce on the
"telling host" messages would hide the bug and break real toggles.

**Independent Test**: the docs page has a dated section naming the state, the measurement that showed it, and the A/B
result on the same boot.

---

### User Story 3 - The forced room view outside the boundary keeps working (Priority: P3)

When the user walks out of their boundary during a stream, the room view still turns on by itself (prop 2500) and
turns off again when they come back, with no flapping at the edge.

**Why this priority**: prop 2500 is one of the suspects; a fix must not remove the feature it gives.

**Independent Test**: worn, step out of the boundary and back twice during a stream; the room view follows once each
way.

### Edge Cases

- The freeze ends with the stream's own recovery (empty submits passed on after `EMPTY_PASS_NS`) rather than a
  picture.
- The toggle comes from the dashboard while the dashboard itself is open over a frozen stream.
- The PC keys its picture (room view on) and the layer holds a stale key-green frame (`QCP_HOLD_KEYED`).
- SteamVR restarted after Monado, or Steam restarted, between sessions: the state must start clean.
- No stream at all: toggling the room view in the headset's own dashboard is unchanged.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: After any user toggle of the room view, the room view state seen by vrcompositor, by the headset's
  vrlink (what it tells the host) and by the PC (the keyed picture) MUST agree within one second and stay in agreement
  until the next user toggle or a boundary crossing.
- **FR-002**: A stream freeze, its recovery, or empty submits MUST NOT change the room view state on their own.
- **FR-003**: Head motion alone (no toggle, no boundary crossing) MUST NOT change the room view state.
- **FR-004**: The forced room view outside the boundary (prop 2500) MUST keep working, or be replaced by a mechanism
  that gives the same result, decided by the plan's research.
- **FR-005**: The fix MUST live in our code (driver, layer, v4l2/vrlink shim, `device/` scripts or settings), never in a
  patched Valve binary.
- **FR-006**: No test knob stays in committed code; the reproduction tools live under `tools/headset-dev/`.

### Key Entities

- **User room view request**: the state the user last asked for (dashboard button, double-press,
  `camera.roomView`/`enableConstructRoomView`).
- **Forced room view**: vrcompositor's "head outside the chaperone" decision armed by prop 2500.
- **vrlink's reported state**: what the headset's vrlink reads from the chaperone client's shared byte and sends to the
  host ("Room view %s, telling host").
- **PC key state**: the host's frame header bits 11-13 and the submit's bit 19, as published to the layer through
  `quest1_views.h` (`submit_flags`).
- **Room view shown mark**: `/dev/shm/quest1-roomview.shown` (q1-ptprovider, read by the driver's `RoomviewShown`).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the reproduction (freeze, toggle during the freeze, 60 s of head turns), vrlink logs exactly one
  "Room view ... telling host" line per user toggle, measured over 10 runs on the same boot, before and after (before is
  expected to show the flapping in at least one run).
- **SC-002**: Worn: a VRChat session over Wi-Fi with at least three toggles during freezes and no flapping seen (the
  issue's "Done when").
- **SC-003**: Stepping out of the boundary and back still turns the room view on and off once each way (2 of 2
  crossings).
- **SC-004**: No change in the stream's frame rate (layer `display:` lines, 72 fps target) or in Monado's late commits
  with the room view off, A/B on the same boot.

## Assumptions

- The flapping needs a stream freeze plus a toggle; it has been seen once worn (2026-12-06) and is not yet reproduced
  on the table. The first plan tasks therefore build a reproduction; if it cannot be reproduced after the planned
  attempts, the feature stops at the instrumentation and an updated issue.
- SteamVR 2.19.3 on the headset (AGENTS.md section 8); offsets read from vrcompositor are for that version.
- All headset work is done by the person who has the headset, one change at a time, through `q1restart.sh`.
