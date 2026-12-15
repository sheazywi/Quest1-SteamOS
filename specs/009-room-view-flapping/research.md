# Research: room view flapping after a stream freeze (#9)

Status: desk research only (2026-12-15), from the repository's code and docs. Nothing here was measured on the
headset; every hypothesis below is to be confirmed or ruled out by the tasks in `tasks.md`.

## What is known

- One worn sighting (2026-12-06, `docs/todo.md` at dda4302): toggle during a stream freeze, just as the picture came
  back → room view on/off at each head turn; vrlink logged "Room view enabled/disabled, telling host" several times a
  second; a toggle during a later freeze stopped it.
- vrlink's "Room view %s, telling host" comes from the chaperone client's shared byte (docs/streaming.md, "How the key
  reaches the headset's compositor"). The host then marks its frames (header bits 11-13) and vrlink submits with bit 19
  (alpha blend, room view under the stream). The shim publishes the submit flags to the layer (`quest1_views.h`,
  `submit_flags`), and logs them when they change ("vrlink: submit flags 0x...").
- vrcompositor 2.19.3 has two room view paths: the system layer's room view over scene apps, and the underlay under a
  keyed stream. Its button takes the underlay path only while `remote_scene_app_showing` is false, and puts the room
  view under the stream only while `chromakey_passthrough_client_pid` is the submitting app's pid (docs/streaming.md,
  "The PC's chroma key"; `tools/headset-dev/vrlinkpaths.c`, `chromapid.py`).
- The driver sets `Prop_Hmd_ForceRoomViewOutsideChaperone_Bool` (2500) in props mode (`camera.cpp`,
  `Quest1CameraAttach`, `QUEST1_CAMERA_FORCE`, default on): vrcompositor forces the room view on while the head is
  outside the chaperone.
- The driver hides the chaperone (collisionBounds alpha 0) after 4 s of "bad" map tracking and shows it again when it is
  good (`chaperone_frame.cpp`, `kBadHideS`, log lines "quest1: chaperone shown/hidden").
- During a freeze the shim swallows vrlink's empty submits for up to `EMPTY_PASS_NS` (`quest1_vrlink.c`), and the layer
  holds the last picture (`quest1_modifier_copy.c`, `qhold`), at most `QCP_HOLD_KEYED` frames for a key-green picture.

## Hypotheses, most likely first

### H1: the toggle lands in the wrong path while the stream is frozen

While the stream is frozen, vrcompositor may see the remote scene app as not showing (or the chroma key pid as
someone else), so the toggle is taken by the system layer path instead of the underlay path (or the other way). When
the picture comes back the two paths disagree: one says on, the other off, and each re-evaluation (which could run on
pose updates, hence "at each head turn") flips the shared byte that vrlink reports. A second toggle in the same
conditions brings both back in step, which matches "toggling during a later freeze stopped it".

- Evidence for: the documented dependence of the button on `remote_scene_app_showing` and on the chroma key pid; the
  cure being the same race again.
- Test: log `/vrlink/steamvr/*` paths (`vrlinkpaths`), the chroma key pid (`chromapid.py`), vrlink's "telling host"
  lines and the shim's submit flags, all with the time of day, through a freeze with a toggle.
- Fix direction if confirmed: keep the room view request in one place in our code and re-assert it when the stream
  comes back (for example the driver or the shim re-applying the user's last request once pictures resume), so both
  paths agree. To be designed only after the measurement.

### H2: the forced room view (prop 2500) flips at the boundary or with the chaperone hidden

If the freeze coincides with bad map tracking, the driver hides the chaperone; if the chaperone is hidden or its bounds
are re-read, vrcompositor's "head outside the chaperone" test could flip with head yaw near an edge. The user toggle
during the freeze would then be fighting the forced state.

- Evidence for: prop 2500 is the only automatic room view writer we set; head turns are the trigger.
- Evidence against: the flapping started with a toggle, not with tracking loss, and stopped with a toggle.
- Test: the same logs plus the driver's "chaperone shown/hidden" lines and the map state; repeat the reproduction with
  `QUEST1_CAMERA_FORCE=0` (A/B on the same boot) — if the flapping disappears only without 2500, H2 holds.

### H3: a feedback loop through the keyed picture

Room view on → vrlink tells the host → the host keys its picture → bit 19 → the layer composites the key. If something
in that loop reads the picture's content (for example a held stale key-green frame after a freeze), a head turn that
changes the picture could feed back into the reported state.

- Evidence against: nothing found in our code that writes the room view state from the picture; the layer only reads
  the flags. Kept because the flapping rate ("several times a second") is close to a loop's.
- Test: the shim's submit flags against vrlink's "telling host" lines; if the flags change before each "telling
  host", the loop runs through the host.

### H4: SteamVR's own bug, not ours

vrcompositor's or vrlink's state could go out of step on its own. Our code may still need to re-assert the state
(constitution IV: the fix goes in our code, never in a patched binary). If H1 to H3 are ruled out, file what was
measured in the issue and look for a re-assert point.

## Ruled out as fixes (constitution II)

- Debouncing or dropping vrlink's "telling host" messages: hides the symptom and breaks real toggles.
- Turning prop 2500 off for good: removes the boundary safety feature (spec FR-004) without a cause.

## Tools already in the repository

- Freezes: `lagvr.cpp` "freeze MS" one-shot (PC), `stallbench.sh`, `/tmp/q1-cutinject` with `vrlink-watch.patch`
  applied for the test (drops video datagrams for OUTAGE_MS every PERIOD_S).
- Toggles without wearing it: `/tmp/quest1-ctrl-press` (driver, as `steamos`), `src/camtap/trackedcam_test`
  (`PT_ROOMVIEW`).
- State: `vrlinkpaths.c`, `chromapid.py`, the shim's journal lines, the driver's log.
