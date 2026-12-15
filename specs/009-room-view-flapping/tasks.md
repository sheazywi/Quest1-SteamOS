# Tasks: Room view stays as the user left it after a stream freeze (#9)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [quickstart.md](quickstart.md)

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency)
- **[US1..3]**: the user story in spec.md
- **[HEADSET]**: needs the headset; done by the person who has it, one at a time, through `q1restart.sh`
- **[DESK]**: can be done without the headset (code, cross-build, docs)

## Phase 1: Setup

- [ ] T001 [DESK] Read docs/streaming.md sections "The PC's chroma key", "How the key reaches the headset's compositor"
  and "The picture composited by Monado", and docs/passthrough.md on prop 2500; add anything they rule out to
  research.md
- [ ] T002 [DESK] [P] Read `tools/headset-dev/vrlinkpaths.c` and `chromapid.py`; confirm they still match SteamVR 2.19.3
  (shared state size 0xef3dc, path names) or note what to re-check on the headset
- [x] T003 [DESK] Write `tools/headset-dev/roomview-watch.sh`: one read-only, time-limited log (argument: seconds, output
  file on /userdata) that runs `vrlinkpaths` and `chromapid.py` by PID with their own `timeout`, and follows the journal
  and the driver's log filtered to "Room view", "submit flags", "chaperone shown|hidden" and "no new picture"; never
  prints vrlink's command line; waits for its children by PID. Add its entry to `tools/headset-dev/README.md`

## Phase 2: Foundational (reproduction) — blocks everything after

- [ ] T004 [HEADSET] Build `vrlinkpaths` on the headset and run `roomview-watch.sh` for 30 s with no stream: check every
  source writes lines (toggle the room view twice in the headset's own dashboard)
- [ ] T005 [HEADSET] Baseline with a stream, no freeze: 3 toggles, 60 s of head turns; expected 3 "telling host" lines
- [ ] T006 [HEADSET] Reproduction attempts per quickstart.md "One run": 10 runs on the same boot (freeze, toggle during
  it, toggle as it returns, 60 s of head turns); record the count of "telling host" lines against toggles for each run
- [ ] T007 [HEADSET] If T006 never shows the flapping: 5 worn runs in VRChat over Wi-Fi with natural freezes. If still
  none, stop here and go to T020 (document and update the issue)

**Checkpoint**: the flapping is reproduced and logged (SC-001 "before" value known)

## Phase 3: User Story 2 - find the cause (Priority: P2, needed before US1's fix)

- [ ] T008 [DESK] From the T006 logs, order the events around the first extra "telling host" line: which source
  changed first (path, pid, submit flags, chaperone, forced room view)
- [ ] T009 [HEADSET] A/B for H2 on the same boot: 10 runs with `QUEST1_CAMERA_FORCE=0` (quickstart.md)
- [ ] T010 [DESK] Decide H1, H2, H3 or H4 from T008-T009 and write the cause, with the log lines that show it, in
  research.md ("Result")
- [ ] T011 [DESK] Design the fix: the one place that owns the user's room view request and the point where it is
  re-asserted or guarded; check it covers the dashboard button, the double-press and the forced room view (plan.md
  "Touched by the fix")

## Phase 4: User Story 1 - the room view does what the user asked (Priority: P1) 🎯 MVP

- [ ] T012 [DESK] Implement the fix in the file T011 names, with a dated comment saying why and what was measured
- [ ] T013 [DESK] Cross-build in WSL (`build.sh` of the driver or the layer, or the shim's gcc line on the headset);
  no test knob left in the code
- [ ] T014 [DESK] Re-check the Constitution Check in plan.md against the actual change
- [ ] T015 [HEADSET] Install atomically (copy of the old binary kept, `X.new` then `mv`), restart only what the change
  needs through the lock
- [ ] T016 [HEADSET] The same 10 runs as T006 on the same boot as a run of the old binary: one "telling host" line per
  toggle in every run (SC-001)

## Phase 5: User Story 3 - the forced room view still works (Priority: P3)

- [ ] T017 [HEADSET] Worn, during a stream: step out of the boundary and back twice; the room view follows once each
  way, no flapping at the edge (SC-003)
- [ ] T018 [HEADSET] [P] Room view off, stream running: the layer's `display:` lines and Monado's late commits over
  60 s, old against new binary on the same boot (SC-004)

## Phase 6: Polish

- [ ] T019 [HEADSET] Worn VRChat session over Wi-Fi, at least three toggles during freezes, no flapping (SC-002); the
  user is given that one thing to look at
- [ ] T020 [DESK] `docs/streaming.md`: a dated section (what, why, measured how), including the runs that did not
  reproduce if any
- [ ] T021 [DESK] Commit `area: what changed` with the cause, the fix and what was checked on the headset, and
  `Fixes #9` in the body; or, if the cause was not found, update issue #9 with what was measured
- [ ] T022 [DESK] Undo everything from quickstart.md "Undo"; delete the logs on the headset

## Dependencies & Execution Order

- Phase 1 → Phase 2 (T003 is needed by every [HEADSET] task) → Phase 3 → Phase 4 → Phases 5-6.
- T007 can end the feature early (no reproduction) and jump to T020-T021.
- [HEADSET] tasks never run in parallel with each other (one change to the headset at a time); [P] marks only
  [DESK] work or read-only measurement.

## Implementation Strategy

MVP is Phase 4 (US1) on top of a known cause. Phases 1 and 3's [DESK] tasks can be done ahead of time by anyone; the
headset phases need one session of about two hours for T004-T009 and one for T015-T019.
