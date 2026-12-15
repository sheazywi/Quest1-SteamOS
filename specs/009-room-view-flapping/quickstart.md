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

1. Start the logger: `timeout 120 sh tools/headset-dev/roomview-watch.sh /userdata/rv-run-N.log` (task T003). It
   writes, with the time of day: vrlink's "Room view ... telling host" lines, the shim's "submit flags" lines, the
   driver's "chaperone shown/hidden" lines, `/vrlink/steamvr/*` path changes, and the chroma key pid.
2. Freeze the stream: on the PC, `freeze 2000` into `lagvr.ctl` (lagvr running), or on the headset
   `echo "30 1500" > /tmp/q1-cutinject` as `steamos` with `vrlink-watch.patch` applied to a test build of the shim.
3. Toggle the room view while the picture is frozen, and once more exactly as it returns: the double-press, through
   `/tmp/quest1-ctrl-press` as `steamos` (control names in `controllers_xr.cpp`), or worn with the dashboard button.
4. Turn the head left and right for 60 s (worn), or play a recorded head motion with `fake-motion-monado.patch`
   (table).
5. Count: `grep -c "telling host" /userdata/rv-run-N.log` against the number of toggles. More lines than toggles = the
   flapping.

## A/B for H2 (prop 2500)

Same boot, same procedure, with the driver started with `QUEST1_CAMERA_FORCE=0` (a volatile drop-in for SteamVR's
unit under `/run`, removed afterwards).

## Undo

Remove the `zz-measure.conf` drop-in and any SteamVR drop-in, restart Monado then SteamVR through the lock, delete
`/tmp/q1-cutinject`, put back the shipped shim if a test build was installed, delete the logs once read (they stay on
the headset; copy out only the counted lines, never vrlink's command line).
