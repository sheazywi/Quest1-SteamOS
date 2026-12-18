# The PC controller (q1-control)

Written 2026-12-17. The standalone controller for the Quest 1 on the PC: one small window that
polls the headset's status, sends actions and manages the wireless pairing. It is separate from the
installer app (`app/`, back to the original installer) and from the headset's own dashboard
(`src/dashboard`, q1-dashboard): this one runs on the PC and talks to the headset only over SSH.

## What it is

| Part | Where | Does |
| --- | --- | --- |
| The window (Rust, gpui) | `src/controller/src/main.rs` | the panels, the polling loop, the buttons and their confirms |
| The headset side (Rust) | `src/controller/src/headset.rs` | one `tools/qsh.py` invocation per request, the pure parses, the unit tests |
| The headset probes (shell) | `src/controller/scripts/` | `status.sh`, `health.sh`, `update-info.sh`: read-only, piped over SSH |
| The bundled driver | `tools/qsh.py`, `device/q1-discovery.sh`, `device/orbit-recovery.sh` | embedded into the binary (`include_str!`) and unpacked into a temporary folder at startup; the folder is removed when the last handle to it is dropped (2026-12-17, see below) |

Resource-first, as everywhere else in this repository: the binary carries no SSH library, no daemon
and no credentials of its own. Every request is one `tools/qsh.py` subprocess call (pinned Ed25519
host key, USB telnet rescue, the mDNS address cache), so the pairing state lives in `~/.ssh/quest1`
exactly as the command line does. Dependencies: gpui 0.3.0, gpui_platform (x11), serde_json.

## How it talks to the headset

qsh.py decides the transport itself: with `~/.ssh/quest1` holding the known host and the private key
(or `QHOST` set) it uses paired SSH over Wi-Fi; with no pairing state it first tries an automatic
first connect (a rate-limited SSH sweep of the local /24, the host key pinned on first use —
2026-12-17, see [wireless](wireless.md)), and otherwise falls back to the USB telnet (192.168.77.1:23).
The app handles every path through the same call, so it works before pairing and after.

- The window probes the pairing state once at startup (`--status`, in the background), so the
  WIRELESS panel shows the real state after a restart instead of "unknown", and a headset flashed by
  this PC may connect on its own through qsh.py's first-use auto-connect (2026-12-17).
- The status panel polls every 2 s (`status.sh`: battery, charging, /proc/stat counters, memory,
  GPU, SoC temperature, panel state and fps). The CPU load is the delta between two consecutive
  samples, with checked arithmetic: it shows "—" until a second sample exists and 0 % when the
  counters did not move. A failed poll leaves a message on the status line; when the headset answers
  again that stale message is cleared (2026-12-17).
- The health and update panels refresh every 15th sample (`health.sh`, `update-info.sh`).
- The bundle's temporary folder outlives every request (2026-12-17): it was removed by each clone's
  drop, so the startup pairing probe's clone finished first and deleted `/tmp/q1-control-<pid>`,
  and every later qsh.py call failed with "can't open file …/tools/qsh.py". The folder is now
  reference-counted (`Arc`): it is removed only when the last clone is dropped. Verified on the
  running window: the folder and its qsh.py survive the probe's completion.

## The panels

- **WIRELESS**: Pair over USB (`--pair`), Check connection (`--status`), Enable discovery
  (`--enable-discovery`), Unpair (`--unpair`, press twice to confirm). Pairing needs the USB cable
  once; after that the headset and the PC stay on one network ([wireless](wireless.md)).
- **HEADSET**: the tracked services (`quest1-home`, `q1-qam`, `steam`, `monado`) with their systemd
  state; only the first two (quest.py's restartable units) offer Restart. "Enable crash reports"
  installs the crash-report drop-in.
- **UPDATES**: the updater's state, then Check (`q1-update check`), Install and Roll back
  (`q1-update`, through systemd-run, as quest.py gates them). Install and Roll back need a full
  install, no pending updater job and an idle job; Roll back additionally needs a backup. Unpair,
  Install and Roll back each ask for a second press before they run.

Every action runs in the background; the status line shows the first line of the result, and the
buttons stay disabled while a request is in flight.

## Building and running

On any PC with Rust and cargo (Linux, the x11 backend), Python 3 and OpenSSH:

```sh
cd src/controller
cargo build --release
./target/release/q1-control
```

Pair first with the USB cable (the button, or `python3 tools/qsh.py --pair`); the app then keeps
the address through mDNS. The headset is real hardware: one change at a time, and the restarts go
through the headset's own rules (AGENTS.md section 2).

## What is checked, and what is not

Checked off the headset (2026-12-17): the crate builds and its seven unit tests pass (the CPU-load
semantics, the key-value parses, the stats/health/update parsers — all pure — and the bundle's
folder surviving a clone's drop); `tests/test_q1_control.py`
checks that every embedded file exists and parses (qsh.py compiles, the shell scripts pass `sh -n`);
`tests/test_qsh.py` covers qsh.py's discovery and first-use auto-connect offline (mDNS packet
parsing, the resolution order, the scan rate limit, the first-use flow, all with fake sockets and
probes); the window was smoke-launched on the PC (it ran until closed, no crash).

Not yet checked — it needs the headset: the SSH round-trips themselves, the pairing flow end to end,
the first-use auto-connect on a flashed headset, the service restarts, the update check/install/rollback,
and the metrics' values against the headset's real numbers. Those are the AGENTS.md section 6
measurements, still to do.