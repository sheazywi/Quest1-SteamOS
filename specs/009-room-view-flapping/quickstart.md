# Quickstart: reproduce and check the room view flapping (#9)

For the person with the headset. Read AGENTS.md section 2 first. Every step that restarts something goes through
`sh /root/q1restart.sh <who> "<what>" <command...>`; every bench runs under `timeout`.

## Setup (once per boot)

1. Boot SteamOS with `release/boot-quest1.sh` (`fastboot boot` only).
2. Panels on unworn, for the table runs only: the volatile drop-in
   `/run/systemd/system/monado.service.d/zz-measure.conf` with `Environment=QUEST1_IGNORE_PROX=1`, then restart Monado,
   then SteamVR (through the lock), and set the brightness to the minimum (`/tmp/quest1-brightness`, as `steamos`).
3. Start Steam Link VR from the PC and check a picture comes through (after `quest1-frame restart`,
   `systemctl restart steam` first).

## One run

1. Start the logger: `timeout 135 sh tools/headset-dev/roomview-watch.sh 120 /userdata/rv-run-N.log` (task T003). It
   writes, with the time of day: vrlink's "Room view ... telling host" lines, the shim's "submit flags" lines, the
   driver's "chaperone shown/hidden" lines, `/vrlink/steamvr/*` path changes, and the chroma key pid.
2. Freeze the stream: on the PC, `freeze 2000` into `lagvr.ctl` (lagvr running), or on the headset
   `echo "30 1500" > /tmp/q1-cutinject` as `steamos` with `vrlink-watch.patch` applied to a test build of the shim.
3. Toggle the room view while the picture is frozen, and once more exactly as it returns: the double-press, through
   `/tmp/quest1-ctrl-press` as `steamos` (control names in `controllers_xr.cpp`), or worn with the dashboard button.
4. Turn the head left and right for 60 s (worn), or, on the table, a synthetic yaw with a test build of Monado with
   `fake-motion-monado.patch` applied (`echo "40 0.5" > /tmp/q1-fake-yaw` as `steamos`). Delete `/tmp/q1-fake-yaw`
   at the end of each table run: the patched Monado reads it again and again, and a restart does not clear it.
5. Count: `grep -c ' vrlink .*telling host' /userdata/rv-run-N.log` against the number of toggles (the pattern leaves out the
   logger's own `done:` line). More lines than toggles = the flapping.

## A/B for H2 (prop 2500)

Same boot, same procedure, with the driver started with `QUEST1_CAMERA_FORCE=0` (a volatile drop-in for SteamVR's
unit under `/run`, removed afterwards).

## Undo

In this order:

1. Delete `/tmp/q1-cutinject` and `/tmp/q1-fake-yaw`.
2. Put back the shipped shim and the shipped Monado (`/opt/monado`) from the copies kept before the test builds, if
   test builds were installed (atomic: `X.new` then `mv`).
3. Remove the `zz-measure.conf` drop-in and any SteamVR drop-in under `/run`, then `systemctl daemon-reload`.
4. Restart Monado, then SteamVR, through the lock, so that the shipped builds run without the drop-ins.
5. Check that the head pose follows the head again before any worn check.
6. Delete the logs once read: they stay on the headset; copy out only the counted lines, never vrlink's command line.
